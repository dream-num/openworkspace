//! Pictures and recordings made for a message: a picture of the screen, a recording of it, and a video message. What
//! takes them is `ows_ui::capture`. Here is what a conversation offers, and what is said when it does not work.

pub mod dock;
pub mod draw;
pub mod film;
pub mod video;

use crate::{place::RoomPlace, wire::Room};
use gpui::{AnyElement, App, IntoElement, SharedString, Window};
use ows_api::chat;
use ows_ui::{
    Named, When, Words,
    capture::{Permission, Trouble, capture},
    parts::{Ask, button, toast_note},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// How wide the picture of a film is that goes with it, as the page has it: for the message before it plays, and for
/// Drive.
pub const POSTER: u32 = 416;

/// What a conversation takes. Without the devices nothing is offered.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offer {
    pub screenshots: bool,
    /// How long a recording of the screen may be, where there may be one.
    pub recording: Option<Duration>,
    pub video: Option<Duration>,
}
impl Offer {
    pub fn of(room: &Room, cx: &App) -> Self {
        let takes = room.allows("post") && room.allows("shareFiles");
        let settings = room.0.capture.as_ref();
        let settings = settings.filter(|_| takes && room.kind() != "ephemeral");
        settings
            .filter(|_| capture(cx).is_some())
            .map(Self::read)
            .unwrap_or_default()
    }
    fn read(settings: &chat::conversation_list::Capture) -> Self {
        let long = |seconds: i64| Duration::from_secs(seconds.max(1) as u64);
        let video = settings.video_message == Some(true);
        Self {
            screenshots: settings.screenshots,
            recording: settings
                .screen_recording
                .then(|| long(settings.screen_recording_seconds)),
            // As long as a server says that does not say how long.
            video: video.then(|| long(settings.video_message_seconds.unwrap_or(180))),
        }
    }
}

/// How a video that was recorded for a message is, for the message.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub seconds: f64,
    pub width: i64,
    pub height: i64,
}
impl Clip {
    /// Whole seconds, and never none, as the page counts them.
    pub fn new(length: Duration, (width, height): (u32, u32)) -> Self {
        Self {
            seconds: length.as_secs_f64().round().max(1.),
            width: i64::from(width),
            height: i64::from(height),
        }
    }
    pub fn sent(self) -> chat::message_send::Clip {
        chat::message_send::Clip {
            kind: "video".into(),
            seconds: self.seconds,
            width: self.width,
            height: self.height,
        }
    }
}

/// The address of the conversation or thread a recording is made for.
pub fn owner(room: &str, thread: Option<&str>) -> SharedString {
    let place = RoomPlace::of(room).thread(thread);
    place.route().to_string().into()
}

/// `Screenshot 2026-12-10 14.50.07.png`, as the page names them.
pub fn file_name(kind: &str, ending: &str, cx: &App) -> String {
    let stamp = cx.clock().now().strftime("%Y-%m-%d %H.%M.%S");
    format!("{} {stamp}.{ending}", cx.text(kind))
}

/// Why a recording of the screen or of the person did not work.
pub fn why(trouble: &Trouble, screen: bool, cx: &App) -> SharedString {
    cx.text(match trouble {
        Trouble::Denied(Permission::Screen) => "chat.capture.problem.denied",
        Trouble::Denied(Permission::Camera) => "chat.video.noAccess.camera",
        Trouble::Denied(Permission::Microphone) => "chat.video.noAccess.microphone",
        Trouble::Missing if !screen => "chat.video.noCamera",
        Trouble::Busy if !screen => "chat.video.busy",
        Trouble::Unsupported if screen => "chat.capture.problem.notHere",
        _ if screen => "chat.capture.problem.failed",
        _ => "chat.video.failed",
    })
}
/// Where in the system's settings the person can allow what was refused.
fn settings(trouble: &Trouble, cx: &App) -> Option<&'static str> {
    let Trouble::Denied(of) = trouble else {
        return None;
    };
    capture(cx)?.settings(*of)
}
/// The way there, where there is one.
pub fn settings_button(trouble: &Trouble, cx: &App) -> Option<AnyElement> {
    let address = settings(trouble, cx)?;
    let button = button("system-settings").label(cx.text("chat.capture.openSettings"));
    let button = button.on_click(move |_, _, cx| cx.open_url(address));
    Some(button.named("system-settings").into_any_element())
}

/// Tells that no picture of the screen came, and leads to the settings where that helps.
pub fn tell(trouble: &Trouble, window: &mut Window, cx: &mut App) {
    let words = why(trouble, true, cx);
    if let Trouble::Other(why) = trouble {
        eprintln!("no picture of the screen: {why}");
    }
    let Some(address) = settings(trouble, cx) else {
        return toast_note(words, window, cx);
    };
    let title = cx.text("chat.capture.problem.title");
    let ask = Ask::new(title, cx.text("chat.capture.openSettings")).width(440.);
    ask.open(
        move |_, _| words.clone().into_any_element(),
        move |_, cx| {
            cx.open_url(address);
            true
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_says_what_it_takes_and_how_long() {
        let settings = chat::conversation_list::Capture {
            screenshots: true,
            screen_recording: true,
            screen_recording_seconds: 90,
            video_message: Some(true),
            video_message_seconds: None,
        };
        let offer = Offer::read(&settings);
        assert!(offer.screenshots);
        assert_eq!(offer.recording, Some(Duration::from_secs(90)));
        assert_eq!(offer.video, Some(Duration::from_secs(180)));
        let none = chat::conversation_list::Capture::default();
        assert_eq!(Offer::read(&none), Offer::default());
    }

    #[test]
    fn a_clip_is_never_nothing() {
        let clip = Clip::new(Duration::from_millis(300), (1280, 720));
        assert_eq!((clip.seconds, clip.width, clip.height), (1., 1280, 720));
        let longer = Clip::new(Duration::from_millis(2600), (1280, 720));
        assert_eq!(longer.seconds, 3.);
    }
}
