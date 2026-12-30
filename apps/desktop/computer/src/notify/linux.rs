//! The service of the desktop, `org.freedesktop.Notifications`, over the person's own D-Bus. What it can do it says
//! itself: some show buttons, one takes an answer in place, and a desktop may have no such service. The number on the
//! icon is a signal that the docks of Ubuntu and of KDE hear; nothing says whether one does.
//!
//! The specification: <https://specifications.freedesktop.org/notification-spec/latest/>.

use super::{Allowed, Answer, Done, Heard, Note, Settings, System, Told};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use zbus::{Connection, Proxy, Variant, block_on, names::BusName};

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
        Self::on(block_on(Connection::session()).ok(), name, heard)
    }
    fn on(bus: Option<Connection>, name: String, heard: Heard) -> Self {
        // Asking starts a service that waits for the first who needs it. Without an answer there is none.
        let ask = async |bus| {
            let service = Proxy::new(bus, SERVICE, PLACE, SERVICE).await?;
            let abilities: Vec<String> = service.call("GetCapabilities", &()).await?;
            zbus::Result::Ok((service, abilities))
        };
        let found = bus.as_ref().and_then(|bus| block_on(ask(bus)).ok());
        let (service, abilities) = found.unzip();
        let stand = Stand::default();
        if let Some(service) = service.clone() {
            let stand = stand.clone();
            let thread = std::thread::Builder::new().name("notifications-heard".into());
            let _ = thread.spawn(move || listen(&service, &stand, &heard));
        }
        Self {
            name,
            bus,
            service,
            abilities: abilities.unwrap_or_default(),
            stand,
        }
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
            actions.extend(["default", note.open.as_str()]);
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
            ("desktop-entry", Variant::from(ENTRY)),
            ("category", Variant::from("im.received")),
        ]);
        if note.sounds {
            hints.insert("sound-name", Variant::from("message-new-instant"));
        } else {
            hints.insert("suppress-sound", Variant::from(true));
        }
        if let Some(reply) = &note.reply {
            hints.insert(
                "x-kde-reply-placeholder-text",
                Variant::from(reply.hint.as_str()),
            );
            hints.insert(
                "x-kde-reply-submit-button-text",
                Variant::from(reply.send.as_str()),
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
        let said = (
            self.name.as_str(),
            before,
            ENTRY,
            note.title.as_str(),
            body.as_str(),
            actions,
            hints,
            -1i32,
        );
        let number: u32 = block_on(service.call("Notify", &said))?;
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
                let _: zbus::Result<()> = block_on(service.call("CloseNotification", &number));
            }
        }
    }
}

/// Hears what the person does with a note, for as long as the bus is there.
fn listen(service: &Proxy<'_>, stand: &Stand, heard: &Heard) {
    let Ok(mut signals) = block_on(service.receive_all_signals()) else {
        return;
    };
    // Each is waited for by itself, so that what hears of it may speak to the bus.
    while let Some(signal) = block_on(signals.next()) {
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
            ("count", Variant::from(count as i64)),
            ("count-visible", Variant::from(count > 0)),
        ]);
        let told = (format!("application://{ENTRY}.desktop"), told);
        let _ = block_on(bus.emit_signal(
            None::<BusName<'_>>,
            "/io/openworkspace/desktop",
            "com.canonical.Unity.LauncherEntry",
            "Update",
            &told,
        ));
    }
    /// Nobody would hear a click any more. The number goes too, since a dock keeps the last one.
    fn end(&mut self) {
        self.take(|_| true);
        self.count(0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Reply;
    use super::*;
    use std::{
        os::unix::net::UnixStream,
        sync::mpsc::{Receiver, Sender, channel},
        time::Duration,
    };
    use zbus::{Guid, OwnedVariant, connection::Builder};

    #[derive(Debug)]
    enum Asked {
        Notify {
            before: u32,
            title: String,
            body: String,
            actions: Vec<String>,
            hints: HashMap<String, OwnedVariant>,
        },
        Close(u32),
    }
    /// The service of a desktop that can do everything, and that gives every note the number 7.
    struct Service(Mutex<Sender<Asked>>);
    impl Service {
        fn asked(&self, what: Asked) {
            self.0.lock().unwrap().send(what).unwrap();
        }
    }
    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Service {
        fn get_capabilities(&self) -> Vec<String> {
            ["actions", "inline-reply", "body-markup"]
                .map(String::from)
                .into()
        }
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            _name: String,
            before: u32,
            _icon: String,
            title: String,
            body: String,
            actions: Vec<String>,
            hints: HashMap<String, OwnedVariant>,
            _stands: i32,
        ) -> u32 {
            self.asked(Asked::Notify {
                before,
                title,
                body,
                actions,
                hints,
            });
            7
        }
        fn close_notification(&self, number: u32) {
            self.asked(Asked::Close(number));
        }
    }

    /// The service's end of the bus, what it was asked, the client's part and what that heard.
    fn desktop() -> (Connection, Receiver<Asked>, Desktop, Receiver<Answer>) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (asks, asked) = channel();
        let service = std::thread::spawn(move || {
            block_on(async {
                Builder::unix_stream(theirs)
                    .server(Guid::generate())
                    .p2p()
                    .serve_at(PLACE, Service(Mutex::new(asks)))
                    .build()
                    .await
                    .unwrap()
            })
        });
        let bus = block_on(Builder::unix_stream(ours).p2p().build()).unwrap();
        let service = service.join().unwrap();
        let (hears, heard) = channel();
        let hears = Mutex::new(hears);
        let hears: Heard = Arc::new(move |answer| {
            let _ = hears.lock().unwrap().send(answer);
        });
        let desktop = Desktop::on(Some(bus), "Open Workspace".into(), hears);
        (service, asked, desktop, heard)
    }
    fn note() -> Note {
        Note {
            id: "one".into(),
            title: "Ada".into(),
            body: "2 < 3 & more".into(),
            link: "#/chat/one".into(),
            open: "Open".into(),
            read: Some("Mark as read".into()),
            reply: Some(Reply {
                label: "Reply".into(),
                hint: "Write a message".into(),
                send: "Send".into(),
            }),
            ..Note::default()
        }
    }
    const SOON: Duration = Duration::from_secs(10);

    #[test]
    fn a_note_is_put_up_changed_and_taken_down() {
        let (_service, asked, mut desktop, _heard) = desktop();
        desktop.show(note());
        desktop.show(note());
        for place in [0, 7] {
            let Ok(Asked::Notify {
                before,
                title,
                body,
                actions,
                hints,
            }) = asked.recv_timeout(SOON)
            else {
                panic!("the service was not asked for a note");
            };
            assert_eq!(before, place, "the second takes the first one's place");
            assert_eq!(
                (title.as_str(), body.as_str()),
                ("Ada", "2 &lt; 3 &amp; more")
            );
            let buttons = [
                "default",
                "Open",
                "inline-reply",
                "Reply",
                "read",
                "Mark as read",
            ];
            assert_eq!(actions, buttons);
            let said = |hint: &str| Variant::from(hints[hint].clone());
            assert_eq!(said("desktop-entry"), Variant::from(ENTRY));
            assert_eq!(said("suppress-sound"), Variant::from(true));
            assert_eq!(
                said("x-kde-reply-submit-button-text"),
                Variant::from("Send")
            );
        }
        desktop.keep(&["one".into()]);
        desktop.remove(&["one".into()]);
        assert!(matches!(asked.recv_timeout(SOON), Ok(Asked::Close(7))));
    }

    #[test]
    fn what_a_person_does_with_a_note_is_heard() {
        let (service, asked, mut desktop, heard) = desktop();
        desktop.show(note());
        asked.recv_timeout(SOON).unwrap();
        let tell = |signal: &str, number: u32, what: &str| {
            let told = (number, what);
            block_on(service.emit_signal(None::<BusName<'_>>, PLACE, SERVICE, signal, &told))
                .unwrap();
        };
        // The part that listens begins on a thread of its own, and nothing says when it does.
        let first = (0..100).find_map(|_| {
            tell("ActionInvoked", 7, "default");
            heard.recv_timeout(Duration::from_millis(100)).ok()
        });
        let first = first.expect("a press is heard");
        assert_eq!(
            (first.link.as_str(), first.done),
            ("#/chat/one", Done::Opened)
        );
        while heard.recv_timeout(Duration::from_millis(200)).is_ok() {}

        tell("ActionInvoked", 8, "default");
        tell("ActionInvoked", 7, "read");
        tell("NotificationReplied", 7, "On my way");
        let done = || heard.recv_timeout(SOON).unwrap().done;
        assert_eq!(done(), Done::Read, "another program's note is not ours");
        assert_eq!(done(), Done::Replied("On my way".into()));
    }

    #[test]
    fn without_a_bus_there_are_no_notifications() {
        let mut desktop = Desktop::on(None, "Open Workspace".into(), Arc::new(|_| {}));
        let (told, allowed) = channel();
        desktop.allowed(Box::new(move |answer| told.send(answer).unwrap()));
        assert_eq!(allowed.recv().unwrap(), Allowed::No);
        desktop.show(note());
        desktop.end();
    }
}
