//! The keys of the client's own windows for `ows_ui::voice::summon`, where the system says more of them than the
//! framework: on a Mac which of two modifiers is pressed, and what goes to a web view; on Windows the first alone.
//! Nothing here hears another program, and no permission is asked for.

use ows_ui::voice::summon::{Keys, Summon};
use std::{any::Any, sync::Arc};

pub fn keys() -> Arc<dyn Keys> {
    Arc::new(Keyboard)
}

struct Keyboard;
impl Keys for Keyboard {
    fn hear(&self, summon: Summon) -> Option<Box<dyn Any>> {
        #[cfg(target_os = "macos")]
        return mac::hear(summon);
        #[cfg(not(target_os = "macos"))]
        {
            drop(summon);
            None
        }
    }
    #[cfg(windows)]
    fn side(&self, modifier: &str) -> Option<&'static str> {
        windows::side(modifier)
    }
    fn knows_sides(&self) -> bool {
        cfg!(any(target_os = "macos", windows))
    }
}

#[cfg(windows)]
mod windows {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyState(key: i32) -> i16;
    }

    pub fn side(modifier: &str) -> Option<&'static str> {
        // The left and the right one of each, as Windows numbers its keys.
        let sides = match modifier {
            "Shift" => [0xa0, 0xa1],
            "Control" => [0xa2, 0xa3],
            "Alt" => [0xa4, 0xa5],
            "Meta" => [0x5b, 0x5c],
            _ => return None,
        };
        // SAFETY: it takes any number, and answers what this thread knows of that key.
        let is_down = |key: i32| unsafe { GetKeyState(key) } < 0;
        match sides.map(is_down) {
            [_, true] => Some("Right"),
            [true, false] => Some("Left"),
            [false, false] => None,
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::{
        class, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject},
        sel,
    };
    use ows_ui::voice::{shortcut::Key, summon::Summon};
    use std::{any::Any, ptr};

    /// `NSEventTypeKeyDown`, `…KeyUp` and `…FlagsChanged`. The mask of each is the bit of its number.
    const DOWN: usize = 10;
    const UP: usize = 11;
    const MODIFIERS: usize = 12;
    const ALL: u64 = 1 << DOWN | 1 << UP | 1 << MODIFIERS;

    /// Each modifier key: its number, its place, the bit of the key itself, and the bit of either one.
    const SIDED: [(u16, &str, usize, usize); 8] = [
        (54, "MetaRight", 0x10, 1 << 20),
        (55, "MetaLeft", 0x8, 1 << 20),
        (56, "ShiftLeft", 0x2, 1 << 17),
        (60, "ShiftRight", 0x4, 1 << 17),
        (58, "AltLeft", 0x20, 1 << 19),
        (61, "AltRight", 0x40, 1 << 19),
        (59, "ControlLeft", 0x1, 1 << 18),
        (62, "ControlRight", 0x2000, 1 << 18),
    ];
    /// Whether the modifier key of this number is down, and which one it is.
    pub fn modifier(number: u16, flags: usize) -> Option<(&'static str, bool)> {
        let (_, place, own, either) = SIDED.into_iter().find(|(one, ..)| *one == number)?;
        let both = SIDED.iter().filter(|(.., one)| *one == either);
        let both = both.fold(0, |both, (.., own, _)| both | own);
        // A program that presses keys for somebody may say no side at all.
        let down = match flags & both {
            0 => flags & either != 0,
            sides => sides & own != 0,
        };
        Some((place, down))
    }

    /// The places of the keys on the keyboard, by the number the system gives them.
    pub fn place(number: u16) -> Option<String> {
        const LETTERS: &[u8] = b"ASDFHGZXCV.BQWERYT.............OU.IP.LJ.K....NM";
        const DIGITS: [(u16, u8); 10] = [
            (18, 1),
            (19, 2),
            (20, 3),
            (21, 4),
            (23, 5),
            (22, 6),
            (26, 7),
            (28, 8),
            (25, 9),
            (29, 0),
        ];
        const FUNCTIONS: [u16; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
        let name = match number {
            24 => "Equal",
            27 => "Minus",
            30 => "BracketRight",
            33 => "BracketLeft",
            36 => "Enter",
            39 => "Quote",
            41 => "Semicolon",
            42 => "Backslash",
            43 => "Comma",
            44 => "Slash",
            47 => "Period",
            49 => "Space",
            50 => "Backquote",
            53 => "Escape",
            76 => "NumpadEnter",
            114 => "Insert",
            _ => {
                if let Some((_, digit)) = DIGITS.iter().find(|(one, _)| *one == number) {
                    return Some(format!("Digit{digit}"));
                }
                if let Some(at) = FUNCTIONS.iter().position(|one| *one == number) {
                    return Some(format!("F{}", at + 1));
                }
                let letter = LETTERS
                    .get(usize::from(number))
                    .filter(|one| **one != b'.')?;
                return Some(format!("Key{}", char::from(*letter)));
            }
        };
        Some(name.into())
    }

    /// Ends the hearing when it is dropped.
    struct Heard(Retained<AnyObject>);
    impl Drop for Heard {
        fn drop(&mut self) {
            // SAFETY: it is what the system gave for this, on the main thread.
            let () = unsafe { msg_send![class!(NSEvent), removeMonitor: &*self.0] };
        }
    }

    /// Hears the keys before the client's windows do. The system calls this for the client's own events alone.
    pub fn hear(summon: Summon) -> Option<Box<dyn Any>> {
        let hears = RcBlock::new(move |event: *mut AnyObject| -> *mut AnyObject {
            // SAFETY: the system gives an event that lives for the time of this call, on the main thread.
            match unsafe { event.as_ref() }.is_some_and(|event| takes(event, &summon)) {
                true => ptr::null_mut(),
                false => event,
            }
        });
        // SAFETY: the block takes an event and answers one or nothing, as this asks for. The system keeps a copy.
        let heard: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                class!(NSEvent),
                addLocalMonitorForEventsMatchingMask: ALL,
                handler: &*hears
            ]
        };
        heard.map(|heard| Box::new(Heard(heard)) as Box<dyn Any>)
    }

    /// Tells one key. Says whether nobody else is to hear it.
    fn takes(event: &AnyObject, summon: &Summon) -> bool {
        // SAFETY: these are properties of every key event. `isARepeat` is one of keys that are no modifiers alone.
        let (kind, number, flags): (usize, u16, usize) = unsafe {
            (
                msg_send![event, type],
                msg_send![event, keyCode],
                msg_send![event, modifierFlags],
            )
        };
        let (code, down) = match kind {
            MODIFIERS => match modifier(number, flags) {
                Some((place, down)) => (place.to_owned(), down),
                None => return false,
            },
            _ => {
                let other = || format!("Other{number}");
                (place(number).unwrap_or_else(other), kind == DOWN)
            }
        };
        let (composes, in_page) = focus(event);
        // What is written letter by letter, as Chinese is, has these keys for itself.
        if composes && down {
            return false;
        }
        let holds = |bit: usize| flags & (1 << bit) != 0;
        let key = Key {
            code,
            shift: holds(17),
            control: holds(18),
            alt: holds(19),
            meta: holds(20),
            // SAFETY: as above.
            again: kind == DOWN && unsafe { msg_send![event, isARepeat] },
        };
        summon.hears(&key, down, in_page)
    }

    /// Whether the place the event goes to puts letters together, and whether it is a page.
    fn focus(event: &AnyObject) -> (bool, bool) {
        // SAFETY: a window and its first responder are asked for on the main thread, and only what every object
        // answers, or what this one says it does.
        unsafe {
            let window: Option<Retained<AnyObject>> = msg_send![event, window];
            let Some(window) = window else {
                return (false, false);
            };
            let first: Option<Retained<AnyObject>> = msg_send![&*window, firstResponder];
            let Some(first) = first else {
                return (false, false);
            };
            let writes: bool = msg_send![&*first, respondsToSelector: sel!(hasMarkedText)];
            let composes = writes && msg_send![&*first, hasMarkedText];
            let page = AnyClass::get(c"WKWebView");
            let in_page = page.is_some_and(|page| msg_send![&*first, isKindOfClass: page]);
            (composes, in_page)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn left_and_right_are_told_apart() {
            // What a keyboard says for the right option key, the left one, and both.
            assert_eq!(modifier(61, 0x8_0140), Some(("AltRight", true)));
            assert_eq!(modifier(58, 0x8_0120), Some(("AltLeft", true)));
            assert_eq!(modifier(61, 0x8_0160), Some(("AltRight", true)));
            // The right one goes up while the left one stays.
            assert_eq!(modifier(61, 0x8_0120), Some(("AltRight", false)));
            assert_eq!(modifier(61, 0x100), Some(("AltRight", false)));
            // Without a side it goes by the key's number.
            assert_eq!(modifier(60, 1 << 17), Some(("ShiftRight", true)));
            assert_eq!(modifier(0, 0), None);
        }

        #[test]
        fn keys_have_their_places() {
            for (number, name) in [
                (0, "KeyA"),
                (11, "KeyB"),
                (31, "KeyO"),
                (35, "KeyP"),
                (46, "KeyM"),
                (45, "KeyN"),
                (40, "KeyK"),
                (18, "Digit1"),
                (29, "Digit0"),
                (49, "Space"),
                (47, "Period"),
                (100, "F8"),
                (111, "F12"),
            ] {
                assert_eq!(place(number).as_deref(), Some(name));
            }
            assert_eq!(place(48), None);
        }
    }
}
