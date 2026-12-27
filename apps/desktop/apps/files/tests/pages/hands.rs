//! Keys with all that may be held beside them and double clicks, for the window of a walk. As a `Stage` does it,
//! every event is made in this process and given to this window alone.

use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSView, NSWindow,
};
use objc2_foundation::{MainThreadMarker, NSDefaultRunLoopMode, NSPoint, NSProcessInfo, NSString};
use ows_web::testing::{OnPage, Stage};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Duration;

/// Where each key lies on the keyboard, which is what an editor goes by.
const KEYS: &[(&str, &str, u16)] = &[
    ("a", "A", 0),
    ("b", "B", 11),
    ("c", "C", 8),
    ("d", "D", 2),
    ("e", "E", 14),
    ("f", "F", 3),
    ("g", "G", 5),
    ("h", "H", 4),
    ("i", "I", 34),
    ("k", "K", 40),
    ("l", "L", 37),
    ("m", "M", 46),
    ("o", "O", 31),
    ("p", "P", 35),
    ("r", "R", 15),
    ("t", "T", 17),
    ("u", "U", 32),
    ("v", "V", 9),
    ("x", "X", 7),
    ("y", "Y", 16),
    ("z", "Z", 6),
    ("1", "!", 18),
    ("4", "$", 21),
    ("5", "%", 23),
    ("8", "*", 28),
    ("9", "(", 25),
    (".", ">", 47),
    (",", "<", 43),
    ("/", "?", 44),
    ("\\", "|", 42),
    ("[", "{", 33),
    ("]", "}", 30),
    ("enter", "\r", 36),
    ("tab", "\t", 48),
    ("escape", "\u{1b}", 53),
    ("backspace", "\u{7f}", 51),
    ("left", "\u{f702}", 123),
    ("right", "\u{f703}", 124),
    ("down", "\u{f701}", 125),
    ("up", "\u{f700}", 126),
    ("f2", "\u{f705}", 120),
    ("f11", "\u{f70e}", 103),
];

fn window(stage: &Stage) -> Retained<NSWindow> {
    stage.update(|window, _| {
        let handle = HasWindowHandle::window_handle(window).expect("the window has a handle");
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            panic!("the window is not AppKit's");
        };
        // SAFETY: The handle names the window's live view, and this is the main thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.window().expect("the view is in a window")
    })
}
/// Lets an event through this process's own queue, as the application takes one of the system's.
fn post(event: &NSEvent) {
    let application = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    application.postEvent_atStart(event, true);
    // SAFETY: The mode is a constant of Foundation.
    let next = unsafe {
        application.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::from_type(event.r#type()),
            None,
            NSDefaultRunLoopMode,
            true,
        )
    };
    if let Some(event) = next {
        application.sendEvent(&event);
    }
}
async fn settle(stage: &Stage) {
    stage.draws_after(Duration::from_millis(40)).await;
    stage.pass(Duration::from_millis(60)).await;
}

/// Presses a key as `cmd-shift-x`, `alt-/` or `shift-left`.
pub(crate) async fn key(stage: &Stage, name: &str) {
    let window = window(stage);
    let mut held = NSEventModifierFlags::empty();
    let mut rest = name;
    while let Some((before, after)) = rest.split_once('-') {
        held |= match before {
            "cmd" => NSEventModifierFlags::Command,
            "ctrl" => NSEventModifierFlags::Control,
            "alt" => NSEventModifierFlags::Option,
            "shift" => NSEventModifierFlags::Shift,
            _ => break,
        };
        rest = after;
    }
    let key = KEYS.iter().find(|(key, ..)| *key == rest);
    let (plain, shifted, code) = key.unwrap_or_else(|| panic!("{rest} has no code here"));
    let is_shifted = held.contains(NSEventModifierFlags::Shift) || plain.len() > 1;
    let letters = NSString::from_str(if is_shifted { shifted } else { plain });
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::new(0., 0.),
            held,
            NSProcessInfo::processInfo().systemUptime(),
            window.windowNumber(),
            None,
            &letters,
            &letters,
            false,
            *code,
        );
        let event = event.expect("an event");
        let is_command = NSEventModifierFlags::Command | NSEventModifierFlags::Control;
        if held.intersects(is_command) {
            post(&event);
        } else {
            window.sendEvent(&event);
        }
    }
    settle(stage).await;
}

/// The mouse at a place of the window, whose `count` is 2 for the second press of a double click.
fn event(
    window: &NSWindow,
    kind: NSEventType,
    (x, y): (f32, f32),
    held: NSEventModifierFlags,
    count: isize,
) -> Retained<NSEvent> {
    let height = window
        .contentView()
        .map_or(0., |view| view.frame().size.height);
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        NSPoint::new(x.into(), height - f64::from(y)),
        held,
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        count,
        1.,
    );
    event.expect("an event")
}
fn mouse(window: &NSWindow, kind: NSEventType, at: (f32, f32), count: isize) {
    let held = NSEventModifierFlags::empty();
    post(&event(window, kind, at, held, count));
}
fn at(page: &OnPage<'_>, x: f32, y: f32) -> (f32, f32) {
    let origin = page.place().origin;
    (x + f32::from(origin.x), y + f32::from(origin.y))
}

/// Brings the pointer to a point of a page, a moment before it presses there. The system tells whatever lies under the
/// pointer of its way, where a move that is made here goes to who has the keyboard: right after a menu of the client's
/// that is not the page, and an editor takes a press for what the pointer was over last.
async fn point(stage: &Stage, page: &OnPage<'_>, x: f32, y: f32) {
    let place = at(page, x, y);
    let window = window(stage);
    let kind = NSEventType::MouseMoved;
    let moved = event(&window, kind, place, NSEventModifierFlags::empty(), 0);
    let content = window.contentView().expect("the window has a content");
    if let Some(view) = content.hitTest(moved.locationInWindow()) {
        view.mouseMoved(&moved);
    }
    stage.pass(Duration::from_millis(120)).await;
}
/// One click on a point of a page.
pub(crate) async fn click(stage: &Stage, page: &OnPage<'_>, x: f32, y: f32) {
    point(stage, page, x, y).await;
    page.click_at(x, y).await;
}
/// Two clicks on a point of a page.
pub(crate) async fn double_click(stage: &Stage, page: &OnPage<'_>, x: f32, y: f32) {
    click(stage, page, x, y).await;
    let window = window(stage);
    for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
        mouse(&window, kind, at(page, x, y), 2);
    }
    settle(stage).await;
}
