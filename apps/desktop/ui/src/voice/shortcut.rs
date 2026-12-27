//! The key that is held to talk to one's agent, as the page's settings keep it (`platform/core/src/voice.ts` and
//! `modules/copilot/client/voice-shortcut.ts`): a modifier alone, a function key, or a key with modifiers.

/// The one everybody has until they choose another, and none at all.
pub const DEFAULT: &str = "AltRight";
pub const OFF: &str = "off";
/// What the settings offer.
pub const PRESETS: [&str; 5] = [DEFAULT, "ShiftRight", "Alt+Space", "Control+Period", OFF];

const MODIFIERS: [&str; 4] = ["Control", "Alt", "Shift", "Meta"];
/// What may be held by itself, besides a modifier: nobody writes with it.
const ALONE: [&str; 4] = ["Backquote", "Pause", "Insert", "ScrollLock"];
/// What may be held with a modifier, besides letters, digits and function keys, and how it is written.
const WITH: [(&str, &str); 12] = [
    ("Space", "Space"),
    ("Period", "."),
    ("Comma", ","),
    ("Slash", "/"),
    ("Semicolon", ";"),
    ("Quote", "'"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Backslash", "\\"),
    ("Minus", "-"),
    ("Equal", "="),
    ("Backquote", "`"),
];

/// A key that goes down or up. It is named by its place on the keyboard, as a browser names it. A modifier whose side
/// the system does not say is named without one, as `Alt`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub code: String,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    /// Whether it is still held, and only said again.
    pub again: bool,
}
impl Key {
    fn holds(&self) -> [bool; 4] {
        [self.control, self.alt, self.shift, self.meta]
    }
    /// Which modifier it is.
    fn modifier(&self) -> Option<usize> {
        let (name, _) = sided(&self.code)?;
        MODIFIERS.iter().position(|one| *one == name)
    }
    pub fn is_modifier(&self) -> bool {
        self.modifier().is_some()
    }
    pub(super) fn is_enter(&self) -> bool {
        self.holds() == [false; 4] && matches!(&*self.code, "Enter" | "NumpadEnter")
    }
}

/// The modifier that a code names, and its side where it says one.
fn sided(code: &str) -> Option<(&str, Option<&str>)> {
    let side = ["Left", "Right"]
        .into_iter()
        .find(|side| code.ends_with(side));
    let name = side.map_or(code, |side| &code[..code.len() - side.len()]);
    MODIFIERS.contains(&name).then_some((name, side))
}
fn is_function(code: &str) -> bool {
    let number = code
        .strip_prefix('F')
        .and_then(|rest| rest.parse::<u8>().ok());
    number.is_some_and(|number| (1..=12).contains(&number) && code == format!("F{number}"))
}
fn is_letter_or_digit(code: &str) -> bool {
    let one = |start: &str, is: fn(&u8) -> bool| {
        let rest = code.strip_prefix(start).map(str::as_bytes);
        rest.is_some_and(|rest| rest.len() == 1 && is(&rest[0]))
    };
    one("Key", u8::is_ascii_uppercase) || one("Digit", u8::is_ascii_digit)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    code: String,
    /// Which modifiers it takes, in the order of [`MODIFIERS`]: the one it is, where it is one alone.
    with: [bool; 4],
    is_modifier: bool,
}
impl Shortcut {
    /// The one these words name. Nothing for `off`, and for what would be in the way of writing.
    pub fn of(text: &str) -> Option<Self> {
        let mut parts: Vec<_> = text.split('+').map(str::trim).collect();
        let code = parts.pop()?.to_owned();
        if parts.is_empty() {
            let modifier = sided(&code).filter(|(_, side)| side.is_some());
            let modifier = modifier.map(|(name, _)| name);
            let is_one = modifier.is_some() || ALONE.contains(&&*code) || is_function(&code);
            let (with, is_modifier) = (
                MODIFIERS.map(|one| Some(one) == modifier),
                modifier.is_some(),
            );
            return is_one.then_some(Self {
                code,
                with,
                is_modifier,
            });
        }
        let with = MODIFIERS.map(|one| parts.contains(&one));
        let known = with.iter().filter(|one| **one).count();
        let is_key = WITH.iter().any(|(one, _)| *one == code)
            || is_function(&code)
            || is_letter_or_digit(&code);
        (known == parts.len() && is_key).then_some(Self {
            code,
            with,
            is_modifier: false,
        })
    }

    /// As it is kept.
    pub fn text(&self) -> String {
        let names = MODIFIERS.iter().zip(self.with);
        let names = names.filter(|(_, on)| *on && !self.is_modifier);
        let names = names.map(|(name, _)| *name).chain([&*self.code]);
        names.collect::<Vec<_>>().join("+")
    }

    /// As it is shown to somebody who holds it on a Mac, or on another computer.
    pub fn label(&self, on_mac: bool) -> String {
        let names = match on_mac {
            true => ["\u{2303}", "\u{2325}", "\u{21e7}", "\u{2318}"],
            false => ["Ctrl", "Alt", "Shift", "Win"],
        };
        if self.is_modifier {
            let side = sided(&self.code).and_then(|(_, side)| side);
            let name = names.iter().zip(self.with).find(|(_, on)| *on);
            return format!(
                "{} {}",
                side.unwrap_or_default(),
                name.map_or("", |name| name.0)
            );
        }
        let written = WITH.iter().find(|(one, _)| *one == self.code);
        let written = written.map(|(_, written)| *written);
        let key = written
            .or_else(|| self.code.strip_prefix("Key"))
            .or_else(|| self.code.strip_prefix("Digit"))
            .unwrap_or(&self.code);
        let with = names.into_iter().zip(self.with).filter(|(_, on)| *on);
        let all: Vec<_> = with.map(|(name, _)| name).chain([key]).collect();
        all.join(" + ")
    }

    pub fn is_modifier(&self) -> bool {
        self.is_modifier
    }
    pub(super) fn is_space(&self) -> bool {
        self.code == "Space"
    }
    /// Whether it is this key, where the side of a modifier counts as far as it is known.
    pub(super) fn is(&self, key: &Key) -> bool {
        self.code == key.code
            || self.is_modifier
                && sided(&key.code) == sided(&self.code).map(|(name, _)| (name, None))
    }
    /// Whether this key, going down, begins it: with no other modifier than its own.
    pub(super) fn begins(&self, key: &Key) -> bool {
        let holds = key.holds();
        let fits = match self.is_modifier {
            // The key's own modifier may be said to be down already, or not yet.
            true => holds.iter().zip(self.with).all(|(held, own)| own || !held),
            false => holds == self.with,
        };
        self.is(key) && fits
    }
    /// Whether this key, going up, ends it: its own, or a modifier that belongs to it.
    pub(super) fn ends(&self, key: &Key) -> bool {
        self.is(key) || !self.is_modifier && key.modifier().is_some_and(|one| self.with[one])
    }
}

/// What the settings hear while a shortcut is chosen by pressing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// This one, as it is kept.
    Is(String),
    /// A key that nobody may hold: it would be in the way of writing.
    Refused,
    Ended,
}
/// Hears it. A modifier alone counts once it is let go with no other key in between.
#[derive(Default)]
pub(super) struct Recording {
    other: bool,
}
impl Recording {
    pub fn hears(&mut self, key: &Key, down: bool) -> Option<Recorded> {
        if key.again {
            return None;
        }
        let modifier = key.modifier();
        if !down {
            // Where the side is not known it is the right one, which writes nothing on most keyboards.
            let name = modifier.filter(|_| !self.other).map(|one| MODIFIERS[one])?;
            let side = sided(&key.code).and_then(|(_, side)| side);
            return Some(Recorded::Is(format!("{name}{}", side.unwrap_or("Right"))));
        }
        if key.code == "Escape" {
            return Some(Recorded::Ended);
        }
        if modifier.is_some() {
            return None;
        }
        self.other = true;
        let held = MODIFIERS.iter().zip(key.holds()).filter(|(_, held)| *held);
        let all: Vec<_> = held.map(|(name, _)| *name).chain([&*key.code]).collect();
        let shortcut = Shortcut::of(&all.join("+"));
        Some(shortcut.map_or(Recorded::Refused, |one| Recorded::Is(one.text())))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// `Alt+Space` is the space bar with Alt down, and `AltRight` that key by itself.
    pub fn key(text: &str) -> Key {
        let mut parts: Vec<_> = text.split('+').collect();
        let code = parts.pop().unwrap().to_owned();
        let [control, alt, shift, meta] = MODIFIERS.map(|one| parts.contains(&one));
        Key {
            code,
            control,
            alt,
            shift,
            meta,
            again: false,
        }
    }

    #[test]
    fn a_shortcut_is_shown_as_the_computer_writes_it() {
        for (text, mac, other) in [
            ("AltRight", "Right \u{2325}", "Right Alt"),
            ("AltLeft", "Left \u{2325}", "Left Alt"),
            ("ShiftRight", "Right \u{21e7}", "Right Shift"),
            ("ControlLeft", "Left \u{2303}", "Left Ctrl"),
            ("MetaRight", "Right \u{2318}", "Right Win"),
            ("Alt+Space", "\u{2325} + Space", "Alt + Space"),
            ("Control+Period", "\u{2303} + .", "Ctrl + ."),
            (
                "Control+Shift+KeyK",
                "\u{2303} + \u{21e7} + K",
                "Ctrl + Shift + K",
            ),
            ("F8", "F8", "F8"),
        ] {
            let shortcut = Shortcut::of(text).unwrap();
            assert_eq!(shortcut.label(true), mac);
            assert_eq!(shortcut.label(false), other);
            assert_eq!(shortcut.text(), text);
        }
        assert_eq!(Shortcut::of(OFF), None);
    }

    #[test]
    fn what_would_be_in_the_way_of_writing_is_no_shortcut() {
        for text in [
            "",
            "KeyA",
            "Space",
            "Escape",
            "Alt",
            "Alt+Alt+KeyA",
            "Alt+Enter",
            "F13",
            "Hyper+KeyA",
        ] {
            assert_eq!(Shortcut::of(text), None, "{text}");
        }
        assert_eq!(
            Shortcut::of("Shift + Control+KeyA").unwrap().text(),
            "Control+Shift+KeyA"
        );
    }

    #[test]
    fn a_shortcut_is_chosen_by_pressing_it() {
        let hears = |keys: &[(&str, bool)]| {
            let mut recording = Recording::default();
            let heard = keys
                .iter()
                .filter_map(|(text, down)| recording.hears(&key(text), *down));
            heard.collect::<Vec<_>>()
        };
        let is = |text: &str| vec![Recorded::Is(text.into())];
        assert_eq!(hears(&[("AltRight", true)]), vec![]);
        assert_eq!(
            hears(&[("AltRight", true), ("AltRight", false)]),
            is("AltRight")
        );
        assert_eq!(hears(&[("Alt", true), ("Alt", false)]), is("AltRight"));
        assert_eq!(hears(&[("Alt+Space", true)]), is("Alt+Space"));
        assert_eq!(hears(&[("F8", true)]), is("F8"));
        assert_eq!(hears(&[("KeyA", true)]), vec![Recorded::Refused]);
        assert_eq!(hears(&[("Space", true)]), vec![Recorded::Refused]);
        assert_eq!(hears(&[("Escape", true)]), vec![Recorded::Ended]);
        // A modifier that was let go after another key was no choice.
        let other = [("AltRight", true), ("Alt+Enter", true), ("AltRight", false)];
        assert_eq!(hears(&other), vec![Recorded::Refused]);
    }

    #[test]
    fn either_key_counts_where_the_side_is_not_known() {
        let right = Shortcut::of("AltRight").unwrap();
        assert!(right.begins(&key("Alt")) && right.begins(&key("AltRight")));
        assert!(right.begins(&key("Alt+AltRight")));
        assert!(!right.begins(&key("AltLeft")) && !right.begins(&key("Shift")));
        assert!(!right.begins(&key("Control+AltRight")));
        let both = Shortcut::of("Alt+Space").unwrap();
        assert!(
            both.ends(&key("AltLeft")) && both.ends(&key("Space")) && !both.ends(&key("ShiftLeft"))
        );
    }
}
