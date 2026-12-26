//! The service of the desktop, `org.freedesktop.Notifications`, over the person's own D-Bus. What it can do it says
//! itself: some show buttons, one takes an answer in place, and a desktop may have no such service. The number on the
//! icon is a signal that the docks of Ubuntu and of KDE hear; nothing says whether one does.
//!
//! The specification: <https://specifications.freedesktop.org/notification-spec/latest/>.

use super::{Allowed, Answer, Done, Heard, Note, Settings, System, Told};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use zbus::{
    blocking::{Connection, Proxy},
    names::BusName,
    zvariant::Value,
};

/// The name of the client's entry, which says its name and its picture (`package/open-workspace.desktop`).
const ENTRY: &str = "open-workspace";
const SERVICE: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";

/// What stands, by the number the service gave it.
type Stand = Arc<Mutex<HashMap<u32, Note>>>;

pub fn prepare(
    _: &str,
    name: &str,
    heard: Heard,
) -> Option<impl FnOnce() -> Desktop + Send + use<>> {
    let name = name.to_owned();
    Some(move || Desktop::open(name, heard))
}
/// The service hears it on the thread that speaks to it.
pub fn count(_: usize, _: Option<isize>) {}

pub fn settings(_: &str) -> Option<Settings> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let is = |name: &str| {
        desktop
            .split(':')
            .any(|part| part.eq_ignore_ascii_case(name))
    };
    if is("GNOME") {
        Some(Settings::Program(
            "gnome-control-center",
            &["notifications"],
        ))
    } else if is("KDE") {
        Some(Settings::Program("systemsettings", &["kcm_notifications"]))
    } else {
        None
    }
}

pub struct Desktop {
    name: String,
    bus: Option<Connection>,
    service: Option<Proxy<'static>>,
    abilities: Vec<String>,
    stand: Stand,
}

impl Desktop {
    fn open(name: String, heard: Heard) -> Self {
        let bus = Connection::session().ok();
        let service = bus.as_ref();
        let service = service.and_then(|bus| Proxy::new(bus, SERVICE, PLACE, SERVICE).ok());
        let mut this = Self {
            name,
            bus,
            service,
            abilities: vec![],
            stand: Stand::default(),
        };
        // Asking starts a service that waits for the first who needs it. Without an answer there is none.
        let abilities = this.service.as_ref();
        match abilities.map(|service| service.call("GetCapabilities", &())) {
            Some(Ok(abilities)) => this.abilities = abilities,
            _ => this.service = None,
        }
        if let Some(service) = this.service.clone() {
            let stand = this.stand.clone();
            let thread = std::thread::Builder::new().name("notifications-heard".into());
            let _ = thread.spawn(move || listen(&service, &stand, &heard));
        }
        this
    }
    fn can(&self, ability: &str) -> bool {
        self.abilities.iter().any(|known| known == ability)
    }

    fn put(&self, note: Note) -> zbus::Result<()> {
        let Some(service) = &self.service else {
            return Ok(());
        };
        let mut actions: Vec<&str> = vec![];
        if self.can("actions") {
            actions.extend(["default", ""]);
            if let Some(reply) = &note.reply
                && self.can("inline-reply")
            {
                actions.extend(["inline-reply", reply.label.as_str()]);
            }
            if let Some(read) = &note.read {
                actions.extend(["read", read.as_str()]);
            }
        }
        let mut hints = HashMap::from([
            ("desktop-entry", Value::from(ENTRY)),
            ("category", Value::from("im.received")),
        ]);
        if note.sounds {
            hints.insert("sound-name", Value::from("message-new-instant"));
        } else {
            hints.insert("suppress-sound", Value::from(true));
        }
        if let Some(reply) = &note.reply {
            hints.insert(
                "x-kde-reply-placeholder-text",
                Value::from(reply.hint.as_str()),
            );
            hints.insert(
                "x-kde-reply-submit-button-text",
                Value::from(reply.send.as_str()),
            );
        }
        // Where the body may carry marks, words that look like one are not.
        let body = if self.can("body-markup") {
            note.body
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        } else {
            note.body.clone()
        };
        // The one that is there under this id gives its place.
        let before = {
            let stand = self.stand.lock().unwrap_or_else(|held| held.into_inner());
            let known = stand.iter().find(|(_, known)| known.id == note.id);
            known.map_or(0, |(number, _)| *number)
        };
        // -1 leaves it to the desktop how long it stands.
        let number: u32 = service.call(
            "Notify",
            &(
                self.name.as_str(),
                before,
                ENTRY,
                note.title.as_str(),
                body.as_str(),
                actions,
                hints,
                -1i32,
            ),
        )?;
        let mut stand = self.stand.lock().unwrap_or_else(|held| held.into_inner());
        stand.insert(number, note);
        Ok(())
    }

    fn take(&self, gone: impl Fn(&str) -> bool) {
        let numbers: Vec<u32> = {
            let mut stand = self.stand.lock().unwrap_or_else(|held| held.into_inner());
            stand
                .extract_if(|_, note| gone(&note.id))
                .map(|(number, _)| number)
                .collect()
        };
        if let Some(service) = &self.service {
            for number in numbers {
                let _: zbus::Result<()> = service.call("CloseNotification", &number);
            }
        }
    }
}

/// Hears what the person does with a note, for as long as the bus is there.
fn listen(service: &Proxy<'_>, stand: &Stand, heard: &Heard) {
    let Ok(signals) = service.receive_all_signals() else {
        return;
    };
    for signal in signals {
        let header = signal.header();
        let Some(member) = header.member().map(|member| member.as_str().to_owned()) else {
            continue;
        };
        let body = signal.body();
        let done = match member.as_str() {
            "ActionInvoked" => {
                body.deserialize::<(u32, String)>()
                    .ok()
                    .and_then(|(number, action)| match action.as_str() {
                        "default" => Some((number, Done::Opened)),
                        "read" => Some((number, Done::Read)),
                        _ => None,
                    })
            }
            "NotificationReplied" => {
                let told = body.deserialize::<(u32, String)>().ok();
                told.map(|(number, words)| (number, Done::Replied(words)))
            }
            "NotificationClosed" => {
                if let Ok((number, _)) = body.deserialize::<(u32, u32)>() {
                    let mut stand = stand.lock().unwrap_or_else(|held| held.into_inner());
                    stand.remove(&number);
                }
                None
            }
            _ => None,
        };
        // The service tells every client of every press: only the client's own numbers are known here.
        let answer = done.and_then(|(number, done)| {
            let stand = stand.lock().unwrap_or_else(|held| held.into_inner());
            let note = stand.get(&number)?;
            Some(Answer {
                id: note.id.clone(),
                link: note.link.clone(),
                of: note.of.clone(),
                done,
            })
        });
        if let Some(answer) = answer {
            heard(answer);
        }
    }
}

impl System for Desktop {
    fn allowed(&mut self, told: Told) {
        // A desktop asks nobody, and does not say when the person has turned the client's off.
        told(if self.service.is_some() {
            Allowed::Yes
        } else {
            Allowed::No
        });
    }
    fn show(&mut self, note: Note) {
        // One that is refused is in the list of the client all the same.
        let _ = self.put(note);
    }
    fn remove(&mut self, ids: &[String]) {
        self.take(|id| ids.iter().any(|gone| gone == id));
    }
    fn keep(&mut self, ids: &[String]) {
        self.take(|id| !ids.iter().any(|kept| kept == id));
    }
    fn count(&mut self, count: usize) {
        let Some(bus) = &self.bus else { return };
        let told = HashMap::from([
            ("count", Value::from(count as i64)),
            ("count-visible", Value::from(count > 0)),
        ]);
        let _ = bus.emit_signal(
            None::<BusName<'_>>,
            "/io/openworkspace/desktop",
            "com.canonical.Unity.LauncherEntry",
            "Update",
            &(format!("application://{ENTRY}.desktop"), told),
        );
    }
    /// Nobody would hear a click any more. The number goes too, since a dock keeps the last one.
    fn end(&mut self) {
        self.take(|_| true);
        self.count(0);
    }
}
