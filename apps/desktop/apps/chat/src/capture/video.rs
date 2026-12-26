//! A video message: the person sees themselves as in a mirror, chooses their camera and microphone, records, looks at
//! what was recorded, and sends it. Nothing is sent before they say so.

use super::{POSTER, file_name, settings_button, why};
use crate::{
    capture::dock,
    composer::{Composer, disc},
    draft::File,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, px, rgb,
};
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenu},
};
use ows_api::chat;
use ows_client::transfer::{self, Destination, media_type};
use ows_ui::{
    Answer, CallError, Named, Paints, Words, Workspace,
    capture::{
        Device, Made, Show, Wish,
        roll::{self, Ended, Review, Roll, Step, rolls},
    },
    parts::{Worded, button, framed, glyph, menu_item, quiet, row, small_button, waiting},
    when, work,
};
use std::time::Duration;

/// Under which names the client keeps the devices the person chose.
const CAMERA: &str = "chat-video-camera";
const MICROPHONE: &str = "chat-video-microphone";
const WIDE: f32 = 640.;
/// A longer name of a device is cut: two of them stand beside the buttons.
const DEVICE: f32 = 172.;

/// Opens the camera and the dialog around it.
pub fn record(composer: &Entity<Composer>, limit: Duration, window: &mut Window, cx: &mut App) {
    let store = &Workspace::of(cx).store;
    let wish = Wish {
        show: Show::Camera(store.choice(CAMERA)),
        narrated: true,
        microphone: store.choice(MICROPHONE),
        computer: false,
        limit,
    };
    let roll = roll::start(wish, "video", window, cx);
    let composer = composer.downgrade();
    let view = cx.new(|cx| {
        // However the dialog is closed, the camera is, too, and what was not sent is thrown away.
        cx.on_release(|this: &mut Video, cx| {
            if roll::now(cx).as_ref() == Some(&this.roll) {
                roll::discard(cx);
            }
        })
        .detach();
        let rolls = rolls(cx);
        Video {
            composer,
            roll,
            sending: false,
            problem: None,
            _told: cx.observe(&rolls, |_, _, cx| cx.notify()),
        }
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let sends = view.read(cx).sending;
        framed(dialog, cx.text("chat.video.title"), WIDE)
            .child(view.clone())
            // What is recorded would be lost to a click beside the dialog.
            .overlay_closable(false)
            .on_cancel(move |_, _, _| !sends)
    });
}

struct Video {
    composer: gpui::WeakEntity<Composer>,
    roll: Entity<Roll>,
    sending: bool,
    problem: Option<SharedString>,
    _told: Subscription,
}

impl Video {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let made = match &self.roll.read(cx).step {
            Step::Review(Review { made, .. }) => made.clone(),
            _ => return,
        };
        let Some(composer) = self.composer.upgrade() else {
            return;
        };
        (self.sending, self.problem) = (true, None);
        let name = file_name("chat.video.fileName", "mp4", cx);
        let room = composer.read(cx).room.id.clone();
        let api = Workspace::of(cx).api.clone();
        let (sent, title) = (made.clone(), name.clone());
        let job = work::apart(move || -> Answer<Option<String>> {
            let input = chat::UploadPrepareInput { conversation: room };
            let folder = api.call::<chat::UploadPrepare>(&input)?.folder;
            let to = Destination {
                media_type: media_type(&title).map(str::to_owned),
                name: Some(title),
                folder: Some(folder),
                ..Destination::default()
            };
            let poster = sent.poster.address(POSTER);
            transfer::upload_shown(&api, sent.file.path(), &to, poster.as_deref(), |_, _| true)
        });
        cx.spawn_in(window, async move |this, cx| {
            let answer = job.await;
            let nothing = || Err(CallError::Unreadable(String::new()));
            let answer = answer.unwrap_or_else(|_| nothing());
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Some(id)) => {
                    let file = File {
                        id,
                        name,
                        ..File::default()
                    };
                    this.arrived(file, &made, window, cx)
                }
                other => {
                    this.sending = false;
                    let error = other.err();
                    this.problem = Some(match error {
                        Some(error) => cx.problem(&error),
                        None => cx.text("chat.video.failed"),
                    });
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
    fn arrived(&mut self, file: File, made: &Made, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        let (composer, made) = (self.composer.clone(), made.clone());
        // The question who can open it comes after this dialog.
        window.defer(cx, move |window, cx| {
            let _ = composer.update(cx, |composer, cx| {
                composer.send_clip(file, &made, window, cx);
            });
        });
    }

    /// The camera and the microphone, each as a button with a menu of them.
    fn devices(&self, cx: &App) -> AnyElement {
        let roll = self.roll.read(cx);
        let camera = match &roll.wish.show {
            Show::Camera(id) => id.clone(),
            Show::Screen(_) => None,
        };
        let cameras = self.device(
            ("video-camera", "videocam", "chat.video.camera.choose"),
            &roll.devices.cameras,
            camera,
            |wish, id, cx| {
                Workspace::of(cx).store.choose(CAMERA, &id);
                wish.show = Show::Camera(id);
            },
            cx,
        );
        let roll = self.roll.read(cx);
        let microphones = self.device(
            ("video-microphone", "mic", "chat.video.microphone.choose"),
            &roll.devices.microphones,
            roll.wish.microphone.clone(),
            |wish, id, cx| {
                Workspace::of(cx).store.choose(MICROPHONE, &id);
                wish.microphone = id;
            },
            cx,
        );
        row()
            .gap(px(8.))
            .min_w_0()
            .child(cameras)
            .child(microphones)
            .into_any_element()
    }
    fn device(
        &self,
        (name, icon, title): (&'static str, &'static str, &str),
        there: &[Device],
        now: Option<String>,
        set: fn(&mut Wish, Option<String>, &mut App),
        cx: &App,
    ) -> impl IntoElement + use<> {
        let system = cx.text("chat.video.system");
        let chosen = there.iter().find(|one| Some(&one.id) == now.as_ref());
        let label = chosen.map_or(system.clone(), |one| one.name.clone().into());
        let all: Vec<(Option<String>, SharedString)> = std::iter::once((None, system))
            .chain(
                there
                    .iter()
                    .map(|one| (Some(one.id.clone()), one.name.clone().into())),
            )
            .collect();
        let button = small_button(name)
            .ghost()
            .max_w(px(DEVICE))
            .icon(glyph(icon))
            .worded(label)
            .accessibility_label(cx.text(title))
            .tooltip(cx.text(title))
            .dropdown_caret(true);
        let roll = self.roll.clone();
        let menu = Button::dropdown_menu(button, move |menu: PopupMenu, _, _| {
            all.iter().fold(menu, |menu, (id, label)| {
                let (roll, chosen) = (roll.clone(), id.clone());
                let tick = if *id == now { "check" } else { "" };
                let item = menu_item(format!("device {label}"), tick, label.clone());
                menu.item(item.on_click(move |_, _, cx| {
                    let mut wish = roll.read(cx).wish.clone();
                    set(&mut wish, chosen.clone(), cx);
                    roll.update(cx, |roll, cx| roll.change(wish, cx));
                }))
            })
        });
        div().relative().child(menu).named(name)
    }

    fn frame(&self, cx: &App) -> AnyElement {
        let roll = self.roll.read(cx);
        let over = || {
            div()
                .absolute()
                .inset_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
        };
        let place = div()
            .relative()
            .w_full()
            .aspect_ratio(16. / 9.)
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(0x000000));
        let place = match &roll.step {
            Step::Review(Review { film, .. }) => {
                return div().w_full().child(film.clone()).into_any_element();
            }
            Step::Opening => place.child(over().child(waiting(cx).text_color(rgb(0xffffff)))),
            Step::Failed(trouble) => {
                let words = why(trouble, false, cx);
                let words = div().w_full().p(px(24.)).text_center().child(words);
                place.child(over().text_color(rgb(0xffffff)).child(words))
            }
            Step::Counting(left) => place
                .children(roll.live.clone())
                .child(over().child(disc(*left, 64., cx))),
            _ => place.children(roll.live.clone()),
        };
        place.named("video-frame").into_any_element()
    }

    /// How it goes, and what can be done now.
    fn foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let roll = self.roll.read(cx);
        let cancel = |label: &str| {
            button("video-cancel")
                .ghost()
                .label(cx.text(label))
                .disabled(self.sending)
                .on_click(|_, window, cx| window.close_dialog(cx))
                .named("video-cancel")
        };
        let again = |label: &str| {
            let roll = self.roll.clone();
            button("video-again")
                .label(cx.text(label))
                .disabled(self.sending)
                .on_click(move |_, _, cx| roll.update(cx, Roll::again))
                .named("video-again")
        };
        let line = row().w_full().min_h(px(36.)).gap(px(8.));
        let grow = || div().flex_1();
        let small = |words: SharedString| quiet(words, cx).text_size(px(12.));
        match &roll.step {
            Step::Opening => line
                .child(quiet(cx.text("chat.video.opening"), cx))
                .child(grow())
                .child(cancel("chat.capture.cancel")),
            Step::Ready => {
                let roll = self.roll.clone();
                let start = button("video-start")
                    .primary()
                    .label(cx.text("chat.video.start"))
                    .on_click(move |_, _, cx| roll.update(cx, Roll::begin))
                    .named("video-start");
                line.child(self.devices(cx))
                    .child(grow())
                    .child(cancel("chat.capture.cancel"))
                    .child(start)
            }
            Step::Counting(left) => {
                let given = [("seconds", i64::from(*left).into())];
                let roll = self.roll.clone();
                let wait = button("video-wait")
                    .ghost()
                    .label(cx.text("chat.capture.cancel"))
                    .on_click(move |_, _, cx| roll.update(cx, Roll::wait));
                line.child(cx.text_with("chat.capture.countdown", &given))
                    .child(grow())
                    .child(wait.named("video-wait"))
            }
            Step::Rolling { .. } | Step::Ending => {
                let paused = matches!(roll.step, Step::Rolling { paused: true });
                let ends = matches!(roll.step, Step::Ending);
                let stop = button("video-stop")
                    .danger()
                    .icon(glyph("stop_circle"))
                    .label(cx.text("chat.capture.stop"))
                    .disabled(ends)
                    .on_click(|_, _, cx| dock::stop(cx))
                    .named("video-stop");
                line.child(dock::dot(paused || ends, cx))
                    .child(roll.clock())
                    .child(grow())
                    .children((!ends).then(|| dock::pause_button(paused, cx)))
                    .child(stop)
            }
            Step::Review(Review { made, ended, .. }) => {
                let time = when::length(made.length.as_secs_f64().round() as i64);
                let limit = [("limit", (&time).into())];
                let words = match (&self.problem, ended) {
                    (Some(problem), _) => small(problem.clone()).text_color(cx.paint().error),
                    (None, Ended::AtLimit) => small(cx.text_with("chat.capture.atLimit", &limit)),
                    (None, Ended::Gone) => small(cx.text("chat.capture.ended")),
                    (None, Ended::ByHand) => small(time.clone().into()),
                };
                let send = if self.sending {
                    "chat.video.sending"
                } else {
                    "chat.video.send"
                };
                let send = button("video-send")
                    .primary()
                    .label(cx.text(send))
                    .loading(self.sending)
                    .disabled(self.sending)
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .named("video-send");
                line.child(words.flex_1().min_w_0())
                    .child(cancel("chat.capture.discard"))
                    .child(again("chat.capture.rerecord"))
                    .child(send)
            }
            Step::Failed(trouble) => line
                .child(grow())
                .child(cancel("chat.capture.cancel"))
                .children(settings_button(trouble, cx))
                .child(again("chat.video.tryAgain")),
        }
    }
}

impl Render for Video {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.frame(cx))
            .child(self.foot(cx))
            .named("video-message")
    }
}
