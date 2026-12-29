//! The panel of a Linux desktop, over D-Bus: `org.kde.StatusNotifierItem`, which KDE has, Ubuntu's GNOME, and most
//! others but a bare GNOME, with its menu as `com.canonical.dbusmenu`. A desktop that has no place for it, or gets one
//! later, is waited for.
//!
//! The specification: <https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/>.

use super::{Heard, Line, OPENED, Shown, Sign};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};
use zbus::{
    Connection, ObjectPath, OwnedVariant, Proxy, Variant, block_on, interface, names::BusName,
};

const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// One picture: how wide and high, and its points.
type Picture = (i32, i32, Vec<u8>);
type Fields = HashMap<String, OwnedVariant>;
/// A line of the menu, or the menu itself with its lines.
type Entry = (i32, Fields, Vec<OwnedVariant>);

#[derive(Clone)]
struct Stands {
    name: String,
    shown: Arc<Mutex<Shown>>,
    heard: Heard,
}
impl Stands {
    fn shown(&self) -> Shown {
        let shown = self.shown.lock();
        shown.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub struct Tray {
    bus: Connection,
    stands: Stands,
}

impl Tray {
    pub fn new(name: &str, shown: &Shown, heard: Heard) -> Option<Self> {
        let bus = block_on(Connection::session()).ok()?;
        let this = Self::on(bus, name, shown, heard).ok()?;
        let bus = this.bus.clone();
        let thread = std::thread::Builder::new().name("tray".into());
        thread.spawn(move || block_on(stand(&bus))).ok()?;
        Some(this)
    }

    fn on(bus: Connection, name: &str, shown: &Shown, heard: Heard) -> zbus::Result<Self> {
        let stands = Stands {
            name: name.into(),
            shown: Arc::new(Mutex::new(shown.clone())),
            heard,
        };
        block_on(async {
            let server = bus.object_server();
            server.at(ITEM, Item(stands.clone())).await?;
            server.at(MENU, Menu(stands.clone())).await
        })?;
        Ok(Self { bus, stands })
    }

    pub fn show(&self, shown: &Shown) {
        let before = self.stands.shown();
        *self
            .stands
            .shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = shown.clone();
        // The desktop is told what changed, and asks for it. One that does not hear it shows what it had.
        let tell = |place: &str, of: &str, what: &str| {
            let nobody = None::<BusName<'_>>;
            let _ = block_on(self.bus.emit_signal(nobody, place, of, what, &()));
        };
        if before.sign != shown.sign {
            tell(ITEM, "org.kde.StatusNotifierItem", "NewIcon");
        }
        if before.words != shown.words {
            tell(ITEM, "org.kde.StatusNotifierItem", "NewToolTip");
        }
        if before.lines != shown.lines {
            let nobody = None::<BusName<'_>>;
            // All of it, from the menu itself on. The number only has to be another one, which nobody compares.
            let all = (0u32, 0i32);
            let of = "com.canonical.dbusmenu";
            let _ = block_on(
                self.bus
                    .emit_signal(nobody, MENU, of, "LayoutUpdated", &all),
            );
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // The panel takes the sign away when what stands behind it is gone from the bus.
        let _ = block_on(self.bus.clone().close());
    }
}

/// Puts the sign up wherever a panel comes, for as long as the bus is there.
async fn stand(bus: &Connection) -> zbus::Result<()> {
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    bus.request_name(name.as_str()).await?;
    let watcher = Proxy::new(bus, WATCHER, "/StatusNotifierWatcher", WATCHER).await?;
    let mut owners = watcher.receive_owner_changed().await?;
    let register = async || {
        let _: zbus::Result<()> = watcher.call("RegisterStatusNotifierItem", &name).await;
    };
    register().await;
    while let Some(owner) = owners.next().await {
        if owner.is_some() {
            register().await;
        }
    }
    Ok(())
}

struct Item(Stands);

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "open-workspace"
    }
    #[zbus(property)]
    fn title(&self) -> String {
        self.0.name.clone()
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Picture> {
        vec![picture(self.0.shown().sign)]
    }
    #[zbus(property)]
    fn overlay_icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn attention_icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Picture>, String, String) {
        let words = self.0.shown().words;
        (String::new(), vec![], self.0.name.clone(), words)
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'_> {
        ObjectPath::from_static_str_unchecked(MENU)
    }
    fn activate(&self, _x: i32, _y: i32) {
        (self.0.heard)(OPENED);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        if self
            .0
            .shown()
            .lines
            .iter()
            .any(|line| matches!(line, Line::Does("unread", _)))
        {
            (self.0.heard)("unread");
        }
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: String) {}
}

struct Menu(Stands);

impl Menu {
    /// One of the lines, by its number: the menu itself is 0, and its lines follow.
    fn fields(&self, id: i32) -> Fields {
        let lines = self.0.shown().lines;
        let line = usize::try_from(id)
            .ok()
            .and_then(|id| lines.get(id.checked_sub(1)?));
        let said: Vec<(&str, Variant<'_>)> = match line {
            None if id == 0 => vec![("children-display", "submenu".into())],
            None => vec![],
            Some(Line::Apart) => vec![("type", "separator".into())],
            // One underscore marks the letter one may press for a line.
            Some(Line::Does(_, words)) => vec![("label", words.replace('_', "__").into())],
        };
        let said = said.into_iter();
        let own = |(name, value): (&str, Variant<'_>)| Some((name.into(), value.try_into().ok()?));
        said.filter_map(own).collect()
    }
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec![]
    }
    fn get_layout(&self, parent: i32, depth: i32, _names: Vec<String>) -> (u32, Entry) {
        let count = match (parent, depth) {
            (0, depth) if depth != 0 => self.0.shown().lines.len() as i32,
            _ => 0,
        };
        let line = |id: i32| {
            let line = (id, self.fields(id), Vec::<OwnedVariant>::new());
            Variant::new(line).try_into().ok()
        };
        let lines = (1..=count).filter_map(line).collect();
        (1, (parent, self.fields(parent), lines))
    }
    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Fields)> {
        let ids = if ids.is_empty() {
            (0..=self.0.shown().lines.len() as i32).collect()
        } else {
            ids
        };
        ids.into_iter().map(|id| (id, self.fields(id))).collect()
    }
    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedVariant> {
        let found = self.fields(id).remove(&name);
        found.ok_or_else(|| zbus::fdo::Error::InvalidArgs(name))
    }
    fn event(&self, id: i32, event: String, _data: OwnedVariant, _at: u32) {
        let line = usize::try_from(id).ok().and_then(|id| id.checked_sub(1));
        let lines = self.0.shown().lines;
        if let (true, Some(Line::Does(name, _))) =
            (event == "clicked", line.and_then(|line| lines.get(line)))
        {
            (self.0.heard)(name);
        }
    }
    fn event_group(&self, events: Vec<(i32, String, OwnedVariant, u32)>) -> Vec<i32> {
        for (id, event, data, at) in events {
            self.event(id, event, data, at);
        }
        vec![]
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (vec![], vec![])
    }
}

fn picture(sign: Sign) -> Picture {
    let points: &[u8] = match sign {
        Sign::Chat => include_bytes!("../../tray/chat.argb"),
        Sign::Even => include_bytes!("../../tray/even.argb"),
        Sign::Works => include_bytes!("../../tray/works.argb"),
        Sign::Paused => include_bytes!("../../tray/paused.argb"),
        Sign::Troubled => include_bytes!("../../tray/troubled.argb"),
    };
    (32, 32, points.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::unix::net::UnixStream,
        sync::mpsc::{Receiver, channel},
    };
    use zbus::{Guid, connection::Builder};

    /// The desktop's end of the bus, the sign, and what was pressed on it.
    fn stand() -> (Connection, Tray, Receiver<&'static str>) {
        let (own, theirs) = UnixStream::pair().unwrap();
        let guid = Guid::generate();
        let own = Builder::unix_stream(own).server(guid).p2p();
        let theirs = Builder::unix_stream(theirs).p2p();
        let (own, theirs) =
            block_on(async { futures_util::try_join!(own.build(), theirs.build()) }).unwrap();
        let (tell, told) = channel();
        let heard: Heard = Arc::new(move |name| tell.send(name).unwrap());
        let tray = Tray::on(own, "Open Workspace", &shown(Sign::Even, "Pause"), heard).unwrap();
        (theirs, tray, told)
    }
    fn shown(sign: Sign, second: &str) -> Shown {
        Shown {
            sign,
            preview: false,
            words: "Everything is up to date".into(),
            lines: vec![
                Line::Does("state", "Up to date".into()),
                Line::Does("pause", second.into()),
                Line::Apart,
                Line::Does("quit", "Quit".into()),
            ],
        }
    }
    fn proxy(bus: &Connection, place: &'static str, of: &'static str) -> Proxy<'static> {
        // Between two ends without a bus nobody has a name.
        let made = zbus::proxy::Builder::new(bus)
            .path(place)
            .interface(of)
            .destination("org.example.Any")
            .cache_properties(zbus::proxy::CacheProperties::No);
        block_on(made.build()).unwrap()
    }

    #[test]
    fn the_panel_reads_the_sign_and_presses_its_lines() {
        let (bus, tray, told) = stand();
        let item = proxy(&bus, ITEM, "org.kde.StatusNotifierItem");
        let pictures: Vec<Picture> = block_on(item.get_property("IconPixmap")).unwrap();
        assert_eq!(pictures, [picture(Sign::Even)]);
        assert_eq!(pictures[0].2.len(), 32 * 32 * 4);
        block_on(item.call::<_, _, ()>("Activate", &(0i32, 0i32))).unwrap();
        assert_eq!(told.recv().unwrap(), OPENED);

        let menu = proxy(&bus, MENU, "com.canonical.dbusmenu");
        let read = || {
            let asked = (0i32, -1i32, Vec::<String>::new());
            let (_, (id, _, lines)): (u32, Entry) =
                block_on(menu.call("GetLayout", &asked)).unwrap();
            assert_eq!((id, lines.len()), (0, 4));
            let (id, fields, _): Entry = lines[1].clone().try_into().unwrap();
            assert_eq!(id, 2);
            String::try_from(fields["label"].clone()).unwrap()
        };
        assert_eq!(read(), "Pause");
        tray.show(&shown(Sign::Paused, "Go on"));
        assert_eq!(read(), "Go on");
        let nothing = Variant::from(0i32);
        for id in [3i32, 4, 2] {
            block_on(menu.call::<_, _, ()>("Event", &(id, "clicked", &nothing, 0u32))).unwrap();
        }
        // A line between the others is not pressed.
        assert_eq!(told.recv().unwrap(), "quit");
        assert_eq!(told.recv().unwrap(), "pause");

        let secondary =
            || block_on(item.call::<_, _, ()>("SecondaryActivate", &(0i32, 0i32))).unwrap();
        secondary();
        assert!(told.try_recv().is_err());
        let mut chat = shown(Sign::Chat, "Pause");
        chat.lines = vec![Line::Does("unread", "Unread".into())];
        tray.show(&chat);
        let pictures: Vec<Picture> = block_on(item.get_property("IconPixmap")).unwrap();
        assert_eq!(pictures, [picture(Sign::Chat)]);
        assert_eq!(pictures[0].2.len(), 32 * 32 * 4);
        secondary();
        assert_eq!(told.recv().unwrap(), "unread");
    }
}
