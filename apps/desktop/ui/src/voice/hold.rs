//! Whether somebody talks to their agent: what the shortcut and the star come to while they are held. It knows no
//! window and no clock, as the page's `createVoiceHoldController`, whose tests it passes.

use super::shortcut::{Key, Shortcut};

/// How long something is held before it counts: a tap is none.
pub const LONG: std::time::Duration = std::time::Duration::from_millis(220);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    /// The key is down, and not yet for long enough.
    Arming,
    Listening,
    /// It listens on with nothing held.
    Locked,
}
/// What is to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The key went down for this time: it counts where [`Hold::due`] is told the same after [`LONG`].
    Arm(usize),
    Start,
    Lock,
    Finish,
    Cancel,
}
/// Whether a key was heard, and whether nobody else is to hear it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub heard: bool,
    pub taken: bool,
}
const HEARD: Answer = Answer {
    heard: true,
    taken: false,
};
const TAKEN: Answer = Answer {
    heard: true,
    taken: true,
};

/// What is so while a key goes down.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub shortcut: Option<&'a Shortcut>,
    pub can_start: bool,
}

#[derive(Default)]
pub struct Hold {
    state: State,
    /// The shortcut that is held. The star has none.
    held: Option<Shortcut>,
    turn: usize,
}
impl Hold {
    pub fn state(&self) -> State {
        self.state
    }
    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.held = None;
        self.turn += 1;
    }
    fn ends(&mut self, act: Act, acts: &mut Vec<Act>) {
        self.reset();
        acts.push(act);
    }
    pub fn lock(&mut self, acts: &mut Vec<Act>) {
        if self.state == State::Listening {
            self.state = State::Locked;
            acts.push(Act::Lock);
        }
    }

    /// The star was held for long enough. The keys lock and end that too.
    pub fn pointer(&mut self, now: Now, acts: &mut Vec<Act>) {
        if self.state == State::Idle && now.can_start {
            self.state = State::Listening;
            acts.push(Act::Start);
        }
    }
    pub fn pointer_ends(&mut self, act: Act, acts: &mut Vec<Act>) {
        if self.held.is_none() && self.state == State::Listening {
            self.ends(act, acts);
        }
    }

    pub fn down(&mut self, key: &Key, now: Now, acts: &mut Vec<Act>) -> Answer {
        let held = self.held.as_ref().is_some_and(|held| held.begins(key));
        // A modifier alone is left to whoever else wants it. A key would write something, or do it.
        let own = Answer {
            heard: true,
            taken: self.held.as_ref().is_some_and(|held| !held.is_modifier()),
        };
        let begins = now.shortcut.filter(|one| !key.again && one.begins(key));
        match self.state {
            State::Arming if key.code == "Escape" => {
                self.reset();
                TAKEN
            }
            State::Listening | State::Locked if key.code == "Escape" => {
                self.ends(Act::Cancel, acts);
                TAKEN
            }
            State::Locked => {
                let again = held && !key.again || self.held.is_none() && begins.is_some();
                if !again && !key.is_enter() {
                    return Answer::default();
                }
                self.ends(Act::Finish, acts);
                TAKEN
            }
            State::Arming | State::Listening if held => own,
            State::Listening => {
                let is_own = self.held.as_ref().is_some_and(Shortcut::is_space);
                if key.code != "Space" || key.again || is_own {
                    return Answer::default();
                }
                self.lock(acts);
                TAKEN
            }
            // Another key: it was the beginning of something else.
            State::Arming => {
                self.reset();
                Answer::default()
            }
            State::Idle => {
                let Some(shortcut) = begins.filter(|_| now.can_start) else {
                    return Answer::default();
                };
                self.state = State::Arming;
                self.held = Some(shortcut.clone());
                self.turn += 1;
                acts.push(Act::Arm(self.turn));
                if shortcut.is_modifier() { HEARD } else { TAKEN }
            }
        }
    }
    pub fn up(&mut self, key: &Key, acts: &mut Vec<Act>) -> Answer {
        if !self.held.as_ref().is_some_and(|held| held.ends(key)) {
            return Answer::default();
        }
        match self.state {
            State::Arming => {
                self.reset();
                HEARD
            }
            State::Listening => {
                self.ends(Act::Finish, acts);
                TAKEN
            }
            State::Idle | State::Locked => Answer::default(),
        }
    }
    /// The key that went down at `turn` was held for long enough, if nothing happened since.
    pub fn due(&mut self, turn: usize, now: Now, acts: &mut Vec<Act>) {
        if self.state != State::Arming || self.turn != turn {
            return;
        }
        if !now.can_start {
            return self.reset();
        }
        self.state = State::Listening;
        acts.push(Act::Start);
    }

    /// The window lost the focus. That is no letting go: what was said is dropped. Only the system's question for the
    /// microphone may take it, while the microphone `opens`.
    pub fn blur(&mut self, opens: bool, acts: &mut Vec<Act>) {
        match self.state {
            State::Arming => self.reset(),
            State::Listening if opens => self.lock(acts),
            State::Listening => self.ends(Act::Cancel, acts),
            State::Idle | State::Locked => {}
        }
    }
    /// The window is not seen any more: nobody is listened to behind their back.
    pub fn hidden(&mut self, acts: &mut Vec<Act>) {
        match self.state {
            State::Idle => {}
            State::Arming => self.reset(),
            State::Listening | State::Locked => self.ends(Act::Cancel, acts),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::shortcut::tests::key, *};

    /// A machine with its shortcut, and what it said to do.
    struct Try {
        hold: Hold,
        shortcut: Option<Shortcut>,
        can: bool,
        acts: Vec<Act>,
        armed: Option<usize>,
    }
    impl Try {
        fn with(shortcut: &str) -> Self {
            Self {
                hold: Hold::default(),
                shortcut: Shortcut::of(shortcut),
                can: true,
                acts: vec![],
                armed: None,
            }
        }
        fn does<T>(&mut self, act: impl FnOnce(&mut Hold, Now, &mut Vec<Act>) -> T) -> T {
            let now = Now {
                shortcut: self.shortcut.as_ref(),
                can_start: self.can,
            };
            let mut acts = vec![];
            let answer = act(&mut self.hold, now, &mut acts);
            for act in acts {
                match act {
                    Act::Arm(turn) => self.armed = Some(turn),
                    act => self.acts.push(act),
                }
            }
            answer
        }
        fn down(&mut self, text: &str) -> Answer {
            self.does(|hold, now, acts| hold.down(&key(text), now, acts))
        }
        fn up(&mut self, text: &str) -> Answer {
            self.does(|hold, _, acts| hold.up(&key(text), acts))
        }
        /// The time is over.
        fn fires(&mut self) {
            let turn = self.armed.take().unwrap();
            self.does(|hold, now, acts| hold.due(turn, now, acts));
        }
    }

    #[test]
    fn a_tap_and_another_shortcut_are_nothing_and_letting_go_sends() {
        let mut one = Try::with("AltRight");
        one.down("AltRight");
        assert_eq!(one.hold.state(), State::Arming);
        one.up("AltRight");
        assert_eq!((one.hold.state(), &*one.acts), (State::Idle, &[][..]));
        // The time of a tap comes too late.
        one.fires();
        assert_eq!(one.hold.state(), State::Idle);

        one.down("AltRight");
        assert_eq!(one.down("Alt+ArrowLeft"), Answer::default());
        assert_eq!(one.hold.state(), State::Idle);
        one.fires();
        assert_eq!(one.acts, []);

        assert_eq!(one.down("AltRight"), HEARD);
        one.fires();
        assert_eq!(
            (one.hold.state(), &*one.acts),
            (State::Listening, &[Act::Start][..])
        );
        assert_eq!(one.up("AltRight"), TAKEN);
        assert_eq!(one.hold.state(), State::Idle);
        assert_eq!(one.acts, [Act::Start, Act::Finish]);
    }

    #[test]
    fn space_locks_enter_sends_escape_ends_and_nothing_starts_without_a_model() {
        let mut one = Try::with("AltRight");
        one.can = false;
        assert_eq!(one.down("AltRight"), Answer::default());
        assert_eq!(one.hold.state(), State::Idle);

        one.can = true;
        one.down("AltRight");
        one.fires();
        assert_eq!(one.down("Alt+Space"), TAKEN);
        assert_eq!(one.hold.state(), State::Locked);
        one.up("AltRight");
        assert_eq!(one.hold.state(), State::Locked);
        one.down("Enter");
        assert_eq!(one.hold.state(), State::Idle);
        assert_eq!(one.acts, [Act::Start, Act::Lock, Act::Finish]);

        // The system asks for the microphone, and takes the focus for that.
        one.acts.clear();
        one.down("AltRight");
        one.fires();
        one.does(|hold, _, acts| hold.blur(true, acts));
        assert_eq!(one.hold.state(), State::Locked);
        one.down("Escape");
        assert_eq!(one.hold.state(), State::Idle);
        assert_eq!(one.acts, [Act::Start, Act::Lock, Act::Cancel]);
    }

    #[test]
    fn the_shortcut_again_sends_what_was_locked() {
        let mut one = Try::with("AltRight");
        one.down("AltRight");
        one.fires();
        one.down("Alt+Space");
        one.up("AltRight");
        // What is held is said again and again, and is no press.
        let again = Key {
            again: true,
            ..key("AltRight")
        };
        one.does(|hold, now, acts| hold.down(&again, now, acts));
        assert_eq!(one.hold.state(), State::Locked);
        assert_eq!(one.down("AltRight"), TAKEN);
        assert_eq!(one.acts, [Act::Start, Act::Lock, Act::Finish]);
    }

    #[test]
    fn a_key_with_a_modifier_is_taken_and_off_is_off() {
        let mut one = Try::with("Alt+Space");
        assert_eq!(one.down("Alt+Space"), TAKEN);
        one.fires();
        assert_eq!(one.hold.state(), State::Listening);
        // Its own space does not lock it.
        assert_eq!(one.down("Alt+Space"), TAKEN);
        assert_eq!(one.hold.state(), State::Listening);
        one.up("Alt+Space");
        assert_eq!(one.acts, [Act::Start, Act::Finish]);

        let mut none = Try::with("off");
        assert!(!none.down("Alt+Space").heard);
    }

    #[test]
    fn the_star_ends_when_the_focus_goes_and_is_never_sent_twice() {
        let mut one = Try::with("off");
        one.does(Hold::pointer);
        one.does(|hold, _, acts| hold.blur(false, acts));
        one.does(|hold, _, acts| hold.pointer_ends(Act::Finish, acts));
        one.does(Hold::pointer);
        one.down("Space");
        one.does(|hold, _, acts| hold.pointer_ends(Act::Finish, acts));
        one.down("Enter");
        assert_eq!(
            one.acts,
            [Act::Start, Act::Cancel, Act::Start, Act::Lock, Act::Finish]
        );
    }

    #[test]
    fn a_hidden_window_hears_nobody() {
        let mut one = Try::with("AltRight");
        one.does(Hold::pointer);
        one.does(|hold, _, acts| hold.lock(acts));
        one.does(|hold, _, acts| hold.blur(false, acts));
        assert_eq!(one.hold.state(), State::Locked);
        one.does(|hold, _, acts| hold.hidden(acts));
        assert_eq!(one.acts, [Act::Start, Act::Lock, Act::Cancel]);
    }
}
