//! The system's own notifications, and the number on the client's icon: one interface, and a file for each system.
//!
//! - **macOS** (`mac.rs`): the notification center, which asks the person the first time. A banner stands at the top
//!   right, is grouped by [`Note::group`] and may be answered in place. What the person did not press is there after the
//!   client has ended, and a click then starts it.
//! - **Windows** (`windows.rs`): toasts at the bottom right, which stay in the notification center. They belong to the
//!   client that runs: they go when it ends, since nothing would hear a click then.
//! - **Linux** (`linux.rs`): the service of the desktop over D-Bus. Where a note stands is the desktop's to say, and so
//!   is what it can do; a desktop without the service has no notifications.
//!
//! Every system answers over another process, which may take its time. A thread of its own speaks to it, so nothing here
//! makes the caller wait. What the person does with a note comes back through [`Heard`], on a thread of the system's.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(windows, test))]
mod toast;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use mac as system;
#[cfg(windows)]
use windows as system;

use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};

/// One notification of the system.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    /// The same id again takes the place of the one that is there.
    pub id: String,
    /// What belongs together, as the messages of one conversation.
    pub group: String,
    pub title: String,
    pub body: String,
    /// Where a click leads.
    pub link: String,
    /// The word for that click, for a desktop on Linux that makes a button of it.
    pub open: String,
    /// Whose it is: a click on a note of another workspace, or of who was signed in before, leads nowhere.
    pub of: String,
    pub sounds: bool,
    /// The words of the button that says it was read. Without words there is no such button.
    pub read: Option<String>,
    pub reply: Option<Reply>,
}
/// The words of a field in the note for an answer. Where the system has no such field there is none.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reply {
    pub label: String,
    pub hint: String,
    pub send: String,
}

/// What the person did with a note.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub id: String,
    pub link: String,
    pub of: String,
    pub done: Done,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Opened,
    Read,
    Replied(String),
}

/// Whether the system shows the client's notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// The person has not been asked.
    Unasked,
    Yes,
    No,
}

pub type Heard = Arc<dyn Fn(Answer) + Send + Sync>;
type Told = Box<dyn FnOnce(Allowed) + Send>;

/// What a system does with notes. It is called on one thread, one thing after the other.
trait System {
    /// Answers now or later, on any thread.
    fn allowed(&mut self, told: Told);
    /// Asks the person, where the system does so, and answers what they said.
    fn ask(&mut self, told: Told) {
        self.allowed(told);
    }
    fn show(&mut self, note: Note);
    fn remove(&mut self, ids: &[String]);
    /// Takes out all that stand, except these.
    fn keep(&mut self, ids: &[String]);
    /// The number for the client's icon, where the system hears it on this thread.
    fn count(&mut self, _count: usize) {}
    /// The client ends.
    fn end(&mut self) {}
}

enum Order {
    Allowed(Told),
    Ask(Told),
    Show(Box<Note>),
    Remove(Vec<String>),
    Keep(Vec<String>),
    Count(usize),
    End(Sender<()>),
}

#[derive(Clone)]
pub struct Center(Sender<Order>);

impl Center {
    /// On the main thread, before the system has said why the client was started: a click may be the reason. `None`
    /// where the program has no notifications at all, as one that runs outside of an application on a Mac.
    pub fn open(id: &str, name: &str, heard: Heard) -> Option<Self> {
        let system = system::prepare(id, name, heard)?;
        let (orders, ordered) = channel();
        let run = move || work(system(), ordered);
        let thread = std::thread::Builder::new().name("notifications".into());
        thread.spawn(run).ok()?;
        Some(Self(orders))
    }
    fn order(&self, order: Order) {
        // The thread ends with the client alone.
        let _ = self.0.send(order);
    }

    pub fn allowed(&self, told: impl FnOnce(Allowed) + Send + 'static) {
        self.order(Order::Allowed(Box::new(told)));
    }
    /// Asks the person, where they were not asked before. The system puts the question.
    pub fn ask(&self, told: impl FnOnce(Allowed) + Send + 'static) {
        self.order(Order::Ask(Box::new(told)));
    }
    pub fn show(&self, note: Note) {
        self.order(Order::Show(Box::new(note)));
    }
    pub fn remove(&self, ids: Vec<String>) {
        if !ids.is_empty() {
            self.order(Order::Remove(ids));
        }
    }
    /// Takes out all that stand, except these: what was read elsewhere while the client was not there to hear it.
    pub fn keep(&self, ids: Vec<String>) {
        self.order(Order::Keep(ids));
    }
    /// Puts the number of what is unread on the client's icon, and takes it off at zero. On the main thread; `window`
    /// is the handle of the client's window on Windows, whose button on the taskbar carries the number.
    pub fn count(&self, count: usize, window: Option<isize>) {
        system::count(count, window);
        self.order(Order::Count(count));
    }
    /// The client ends: takes out what nobody would answer any more. It waits a moment for it.
    pub fn end(&self) {
        let (done, ended) = channel();
        self.order(Order::End(done));
        let _ = ended.recv_timeout(std::time::Duration::from_millis(500));
    }
}

fn work(mut system: impl System, ordered: Receiver<Order>) {
    for order in ordered {
        match order {
            Order::Allowed(told) => system.allowed(told),
            Order::Ask(told) => system.ask(told),
            Order::Show(note) => system.show(*note),
            Order::Remove(ids) => system.remove(&ids),
            Order::Keep(ids) => system.keep(&ids),
            Order::Count(count) => system.count(count),
            Order::End(done) => {
                system.end();
                let _ = done.send(());
            }
        }
    }
}

/// A pretended system for a walk: what it was told is read from it, and what a person would do with a note is said to
/// the client's side by the walk itself.
#[cfg(feature = "testing")]
pub mod testing {
    use super::{Allowed, Center, Note, System, Told, channel, work};
    use std::sync::{Arc, Mutex, MutexGuard};

    #[derive(Debug, Default)]
    pub struct Board {
        pub notes: Vec<Note>,
        pub count: usize,
        pub allowed: Option<Allowed>,
        /// What the person says once they are asked.
        pub says: Option<Allowed>,
    }
    #[derive(Clone, Default)]
    pub struct Pretended(Arc<Mutex<Board>>);

    impl Pretended {
        pub fn new(allowed: Allowed) -> (Center, Self) {
            let system = Self::default();
            system.board().allowed = Some(allowed);
            let (orders, ordered) = channel();
            let own = system.clone();
            std::thread::spawn(move || work(own, ordered));
            (Center(orders), system)
        }
        pub fn board(&self) -> MutexGuard<'_, Board> {
            self.0.lock().expect("the walk ended")
        }
    }
    impl System for Pretended {
        fn allowed(&mut self, told: Told) {
            let allowed = self.board().allowed;
            told(allowed.unwrap_or(Allowed::Yes));
        }
        fn ask(&mut self, told: Told) {
            let said = self.board().says.unwrap_or(Allowed::Yes);
            self.board().allowed = Some(said);
            told(said);
        }
        fn show(&mut self, note: Note) {
            let mut board = self.board();
            board.notes.retain(|known| known.id != note.id);
            board.notes.push(note);
        }
        fn remove(&mut self, ids: &[String]) {
            self.board().notes.retain(|note| !ids.contains(&note.id));
        }
        fn keep(&mut self, ids: &[String]) {
            self.board().notes.retain(|note| ids.contains(&note.id));
        }
        fn count(&mut self, count: usize) {
            self.board().count = count;
        }
    }
}

/// Where the person changes what the client may show them, for `open` of the system: an address, or a program with what
/// it is told. `None` where the desktop has no such place that is known.
pub fn settings(id: &str) -> Option<Settings> {
    system::settings(id)
}
#[derive(Clone, Debug, PartialEq)]
pub enum Settings {
    Address(String),
    Program(&'static str, &'static [&'static str]),
}

/// The number as it is written on an icon.
#[cfg(any(target_os = "macos", test))]
fn written(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..100 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Clone, Default)]
    struct Written(Arc<Mutex<Vec<String>>>);
    impl Written {
        fn add(&self, line: String) {
            self.0.lock().unwrap().push(line);
        }
    }
    impl System for Written {
        fn allowed(&mut self, told: Told) {
            told(Allowed::Unasked);
        }
        fn ask(&mut self, told: Told) {
            told(Allowed::Yes);
        }
        fn show(&mut self, note: Note) {
            self.add(format!("show {}", note.id));
        }
        fn remove(&mut self, ids: &[String]) {
            self.add(format!("remove {}", ids.join(" ")));
        }
        fn keep(&mut self, ids: &[String]) {
            self.add(format!("keep {}", ids.join(" ")));
        }
        fn count(&mut self, count: usize) {
            self.add(format!("count {count}"));
        }
        fn end(&mut self) {
            self.add("end".into());
        }
    }

    #[test]
    fn orders_are_followed_one_after_the_other() {
        let system = Written::default();
        let (orders, ordered) = channel();
        let center = Center(orders);
        let own = system.clone();
        let thread = std::thread::spawn(move || work(own, ordered));
        let (tell, told) = channel();
        let again = tell.clone();
        center.allowed(move |allowed| tell.send(allowed).unwrap());
        center.ask(move |allowed| again.send(allowed).unwrap());
        center.show(Note {
            id: "one".into(),
            ..Note::default()
        });
        // Nothing to take out is no order.
        center.remove(vec![]);
        center.remove(vec!["one".into(), "two".into()]);
        center.keep(vec!["three".into()]);
        center.order(Order::Count(3));
        center.end();
        drop(center);
        thread.join().unwrap();
        assert_eq!(
            told.iter().collect::<Vec<_>>(),
            [Allowed::Unasked, Allowed::Yes]
        );
        let written = system.0.lock().unwrap().clone();
        assert_eq!(
            written,
            ["show one", "remove one two", "keep three", "count 3", "end"]
        );
    }

    #[test]
    fn a_number_goes_at_zero_and_stays_short() {
        let of = |count| written(count).unwrap_or_default();
        assert_eq!([of(0), of(7), of(99), of(100)], ["", "7", "99", "99+"]);
    }
}
