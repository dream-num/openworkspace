//! Pictures of the screen and recordings in the composer: the buttons, and where a recording is chosen, watched and
//! looked at. One button takes a picture at once, since that is what people do most, and its arrow has the rest. While
//! a recording runs, the button is how it is ended.

use super::Composer;
use crate::{
    capture::{self, Offer, dock, video},
    marks,
};
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Pixels, SharedString, Styled, WeakEntity,
    Window, div, px,
};
use gpui_component::{
    Disableable, Selectable, Sizable,
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    annotator::annotate,
    capture::{
        Made, Picture, Show, Trouble, Wish, capture as computer, in_call, region,
        roll::{self, Ended, Review, Roll, Step},
        sources,
    },
    checkbox::Checkbox,
    parts::{button, column, glyph, icon_button, menu_choice, menu_item, quiet, row, toast_note},
    tip::Tip,
    when, work,
};

/// Under which names the client keeps what the person chose last.
const WITHOUT_US: &str = "chat-capture-without-us";
const NARRATED: &str = "chat-capture-narrated";
const SOUND: &str = "chat-capture-sound";

/// What a recording of the screen is to have, while the person chooses.
#[derive(Clone, Copy)]
pub struct Options {
    narrated: bool,
    sound: bool,
}

/// Where a picture goes that is made elsewhere in the client, such as in the viewer: the field that was used last.
pub struct Latest(pub WeakEntity<Composer>);
impl gpui::Global for Latest {}
impl Latest {
    pub fn of(cx: &App) -> Option<gpui::Entity<Composer>> {
        let composer = cx.try_global::<Self>()?.0.upgrade()?;
        let takes = {
            let composer = composer.read(cx);
            composer.room.allows("post") && composer.room.allows("shareFiles")
        };
        takes.then_some(composer)
    }
    /// How much of the foot of a conversation its field takes.
    pub fn height(cx: &App) -> Pixels {
        let composer = cx
            .try_global::<Self>()
            .and_then(|latest| latest.0.upgrade());
        composer.map_or(px(0.), |composer| composer.read(cx).height.get())
    }
}

impl Composer {
    pub(super) fn offer_of_captures(&self, cx: &App) -> Offer {
        if self.is_editing() {
            return Offer::default();
        }
        Offer::of(&self.room, cx)
    }
    fn owner(&self) -> SharedString {
        capture::owner(&self.room.id, self.thread.as_deref())
    }
    /// The recording of the screen that is made for this field.
    fn roll(&self, cx: &App) -> Option<gpui::Entity<Roll>> {
        let owner = self.owner();
        roll::now(cx).filter(|roll| {
            let roll = roll.read(cx);
            roll.is_screen() && roll.owner == owner
        })
    }
    /// Why no recording can begin now.
    fn why_no_recording(&self, cx: &mut App) -> Option<SharedString> {
        if in_call(cx) {
            return Some(cx.text("chat.capture.inCall"));
        }
        let elsewhere = roll::now(cx).is_some() && self.roll(cx).is_none();
        elsewhere.then(|| cx.text("chat.capture.elsewhere"))
    }

    pub(super) fn capture_buttons(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offer = self.offer_of_captures(cx);
        let capture = self.capture_button(offer, cx);
        let video = offer.video.map(|limit| {
            let refused = in_call(cx) || roll::now(cx).is_some();
            let label = if in_call(cx) {
                "chat.video.inCall"
            } else if refused {
                "chat.capture.elsewhere"
            } else {
                "chat.video.record"
            };
            icon_button("video-message", "videocam", cx.text(label))
                .disabled(refused)
                .on_click(cx.listener(move |_, _, window, cx| {
                    video::record(&cx.entity(), limit, window, cx);
                }))
                .named("video-message")
        });
        let there = capture.is_some() || video.is_some();
        there.then(|| row().children(capture).children(video).into_any_element())
    }

    fn capture_button(&self, offer: Offer, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(roll) = self.roll(cx).filter(|roll| roll.read(cx).runs()) {
            return Some(self.chip(roll.read(cx), cx));
        }
        let refused = offer.recording.and_then(|_| self.why_no_recording(cx));
        let records = self.recording.is_some() || self.roll(cx).is_some();
        if !offer.screenshots {
            // With one of the two turned off, the button is the other and has no arrow.
            offer.recording?;
            let label = refused.clone();
            let label = label.unwrap_or_else(|| cx.text("chat.capture.recording"));
            let button = icon_button("screen-recording", "screen_record", label)
                .disabled(refused.is_some())
                .selected(records)
                .on_click(cx.listener(|this, _, _, cx| this.ask_recording(cx)));
            return Some(button.named("screen-recording").into_any_element());
        }
        let label = cx.text("chat.capture.screenshot");
        let picture = icon_button("screenshot", marks::SCREENSHOT, label)
            .on_click(cx.listener(|this, _, window, cx| this.screenshot(window, cx)))
            .named("screenshot");
        let view = cx.entity();
        let more = icon_button(
            "capture-more",
            "keyboard_arrow_down",
            cx.text("chat.capture.more"),
        );
        let more = more.small().selected(records);
        let more = more.dropdown_menu_with_anchor(gpui::Anchor::BottomLeft, move |menu, _, cx| {
            let without_us = without_us(cx);
            let (shoots, films, hides) = (view.clone(), view.clone(), without_us);
            let label = cx.text("chat.capture.screenshot");
            let picture = menu_item("capture-screenshot", marks::SCREENSHOT, label);
            let picture = picture.on_click(move |_, window, cx| {
                shoots.update(cx, |this, cx| this.screenshot(window, cx));
            });
            let mut menu = menu.item(picture);
            if offer.recording.is_some() {
                let refused = view.update(cx, |this, cx| this.why_no_recording(cx));
                let label = match &refused {
                    Some(why) => format!("{} \u{b7} {why}", cx.text("chat.capture.recording")),
                    None => cx.text("chat.capture.recording").into(),
                };
                let item = menu_item("capture-recording", "screen_record", label);
                let item = item.disabled(refused.is_some()).on_click(move |_, _, cx| {
                    films.update(cx, |this, cx| this.ask_recording(cx));
                });
                menu = menu.item(item);
            }
            let hide = menu_choice("capture-without-us", cx.text("chat.capture.hideUs"), hides);
            menu.separator().item(hide.on_click(move |_, _, cx| {
                Workspace::of(cx).store.choose(WITHOUT_US, &!hides);
            }))
        });
        let more = div().relative().child(more).named("capture-more");
        Some(row().child(picture).child(more).into_any_element())
    }

    /// While a recording runs: how far it is, and a click ends it.
    fn chip(&self, roll: &Roll, cx: &App) -> AnyElement {
        let paused = matches!(roll.step, Step::Rolling { paused: true });
        let time = when::length(roll.far().as_secs() as i64);
        let label = cx.text_with("chat.capture.stopRecording", &[("time", (&time).into())]);
        let paint = cx.paint();
        Button::new("recording-chip")
            .ghost()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(14.))
            .bg(paint.error_container)
            .text_color(paint.on_error_container)
            .accessibility_label(label.clone())
            .tip(label)
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .child(dock::dot(paused, cx))
                    .says(time),
            )
            .on_click(|_, _, cx| dock::stop(cx))
            .named("recording-chip")
            .into_any_element()
    }

    /// Takes a picture of the screen, lets the person draw on it, and puts it into the message.
    pub fn screenshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.offer_of_captures(cx).screenshots {
            return;
        }
        let view = cx.weak_entity();
        let without_us = without_us(cx);
        region::choose(
            without_us,
            move |chosen, window, cx| match chosen {
                Ok(picture) => draw_on(picture, view, window, cx),
                Err(Trouble::Dismissed) => {}
                Err(trouble) => capture::tell(&trouble, window, cx),
            },
            window,
            cx,
        );
    }
    /// Puts a picture into the message, and on the clipboard for wherever else it is needed.
    pub fn add_picture(&mut self, picture: Picture, window: &mut Window, cx: &mut Context<Self>) {
        let name = capture::file_name("chat.capture.screenshotName", "png", cx);
        self.add_named(name, picture, window, cx);
    }
    pub fn add_named(
        &mut self,
        name: String,
        picture: Picture,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let written = work::apart(move || picture.png());
        cx.spawn_in(window, async move |this, cx| {
            let written = written.await.ok().flatten();
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(bytes) = written else {
                    return toast_note(cx.text("chat.capture.problem.failed"), window, cx);
                };
                if this.attach_bytes(name, &bytes, true, window, cx) {
                    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&image));
                    this.say_of_last("chat.capture.pictureCopied", cx);
                }
            });
        })
        .detach();
    }

    /// Asks what a recording is to have. A second click thinks better of it.
    fn ask_recording(&mut self, cx: &mut Context<Self>) {
        if self.roll(cx).is_some() || self.why_no_recording(cx).is_some() {
            return;
        }
        let store = &Workspace::of(cx).store;
        let options = Options {
            narrated: store.choice(NARRATED).unwrap_or(true),
            sound: store.choice(SOUND).unwrap_or(true),
        };
        self.recording = self.recording.is_none().then_some(options);
        cx.notify();
    }
    fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offer = self.offer_of_captures(cx);
        let (Some(options), Some(limit)) = (self.recording.take(), offer.recording) else {
            return;
        };
        let store = &Workspace::of(cx).store;
        store.choose(NARRATED, &options.narrated);
        store.choose(SOUND, &options.sound);
        let hears = computer(cx).is_some_and(|computer| computer.hears_computer());
        let wish = Wish {
            show: Show::Screen(None),
            narrated: options.narrated,
            microphone: None,
            computer: options.sound && hears,
            limit,
        };
        self.choose_source(wish, window, cx);
    }
    /// Where the system has no window of its own to choose in, the client shows what there is.
    fn choose_source(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        let Some(computer) = computer(cx) else {
            return;
        };
        let owner = self.owner();
        let sources = computer.sources();
        cx.spawn_in(window, async move |_, cx| {
            let sources = sources.await.unwrap_or(Err(Trouble::Unsupported));
            let _ = cx.update(|window, cx| match sources {
                // The system asks by itself.
                Ok(sources) if sources.is_empty() => {
                    roll::start(wish, owner, window, cx);
                }
                Ok(sources) => sources::choose(
                    sources,
                    move |source, window, cx| {
                        let mut wish = wish.clone();
                        wish.show = Show::Screen(Some(source));
                        roll::start(wish, owner.clone(), window, cx);
                    },
                    window,
                    cx,
                ),
                Err(trouble) => capture::tell(&trouble, window, cx),
            });
        })
        .detach();
        cx.notify();
    }

    /// What stands over the buttons while a recording is chosen, runs, or waits to be looked at.
    pub(super) fn recording_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(roll) = self.roll(cx) else {
            return self.recording.map(|options| self.options(options, cx));
        };
        let roll = roll.read(cx);
        let paint = cx.paint();
        let time = |id: &str, name: &str, seconds: i64| {
            cx.text_with(id, &[(name, (&when::length(seconds)).into())])
        };
        let give_up = |label| {
            let button = button("recording-discard").ghost().label(cx.text(label));
            button
                .on_click(|_, _, cx| roll::discard(cx))
                .named("recording-discard")
        };
        let again = || {
            button("recording-again")
                .label(cx.text("chat.capture.rerecord"))
                .on_click(|_, _, cx| {
                    if let Some(roll) = roll::now(cx) {
                        roll.update(cx, Roll::again);
                    }
                })
                .named("recording-again")
        };
        let grow = || div().flex_1();
        let content = match &roll.step {
            Step::Opening | Step::Ready => row()
                .gap(px(12.))
                .child(glyph("screen_record"))
                .says(cx.text("chat.capture.pickScreen"))
                .child(grow())
                .child(give_up("chat.capture.cancel")),
            Step::Counting(left) => row()
                .gap(px(12.))
                .child(disc(*left, 32., cx))
                .says(cx.text_with(
                    "chat.capture.countdown",
                    &[("seconds", i64::from(*left).into())],
                ))
                .child(grow())
                .child(give_up("chat.capture.cancel")),
            Step::Rolling { .. } | Step::Ending => {
                let paused = matches!(roll.step, Step::Rolling { paused: true });
                let ends = matches!(roll.step, Step::Ending);
                let silent = (!roll.narrated() && !ends)
                    .then(|| quiet(cx.text("chat.capture.silent"), cx).text_size(px(12.)));
                let discard = icon_button(
                    "recording-discard",
                    "delete",
                    cx.text("chat.capture.discard"),
                )
                .on_click(|_, _, cx| roll::discard(cx))
                .named("recording-discard");
                let stop = button("recording-stop")
                    .danger()
                    .icon(glyph("stop_circle"))
                    .label(cx.text("chat.capture.stop"))
                    .disabled(ends)
                    .on_click(|_, _, cx| dock::stop(cx))
                    .named("recording-stop");
                row()
                    .gap(px(8.))
                    .child(dock::dot(paused || ends, cx))
                    .child(roll.clock())
                    .children(silent)
                    .child(grow())
                    .children((!ends).then(|| dock::pause_button(paused, cx)))
                    .child(discard)
                    .child(stop)
            }
            Step::Failed(trouble) => row()
                .gap(px(8.))
                .child(glyph("error").text_color(paint.error))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(capture::why(trouble, true, cx)),
                )
                .child(give_up("chat.capture.cancel"))
                .children(capture::settings_button(trouble, cx))
                .child(again()),
            Step::Review(Review { made, film, ended }) => {
                let seconds = made.length.as_secs_f64().round() as i64;
                let (wide, high) = made.size;
                let about = format!("{} \u{b7} {wide} \u{d7} {high}", when::length(seconds));
                let ended = match ended {
                    Ended::ByHand => None,
                    Ended::AtLimit => Some(time("chat.capture.atLimit", "limit", seconds)),
                    Ended::Gone => Some(cx.text("chat.capture.ended")),
                };
                let add = button("recording-add")
                    .primary()
                    .label(cx.text("chat.capture.addToMessage"))
                    .on_click(cx.listener(|this, _, window, cx| this.add_recording(window, cx)))
                    .named("recording-add");
                let said = column()
                    .flex_1()
                    .min_w(px(160.))
                    .gap(px(4.))
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text("chat.capture.review")),
                    )
                    .child(quiet(about, cx).text_size(px(12.)))
                    .children(ended.map(|ended| quiet(ended, cx).text_size(px(12.))))
                    .child(
                        row()
                            .flex_wrap()
                            .gap(px(8.))
                            .mt(px(8.))
                            .child(add)
                            .child(again())
                            .child(give_up("chat.capture.discard")),
                    );
                let film = div()
                    .w(px(280.))
                    .flex_none()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(paint.outline_variant)
                    .child(film.clone());
                // Beside a panel there is no room for both, and the words go below the film.
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(16.))
                    .child(film)
                    .child(said)
            }
        };
        Some(
            framed(content, cx)
                .named("recording-panel")
                .into_any_element(),
        )
    }

    fn options(&self, options: Options, cx: &mut Context<Self>) -> AnyElement {
        let hears = computer(cx).is_some_and(|computer| computer.hears_computer());
        let view = cx.entity();
        let option = |name: &'static str, label: &str, on: bool, set: fn(&mut Options, bool)| {
            let view = view.clone();
            let check = Checkbox::new(name).label(cx.text(label)).checked(on);
            let check = check.on_click(move |on, _, cx| {
                view.update(cx, |this, cx| {
                    if let Some(options) = &mut this.recording {
                        set(options, *on);
                        cx.notify();
                    }
                });
            });
            div().relative().child(check).named(name)
        };
        let choices = column()
            .gap(px(8.))
            .child(option(
                "recording-narrated",
                "chat.capture.narrate",
                options.narrated,
                |options, on| options.narrated = on,
            ))
            .children(hears.then(|| {
                option(
                    "recording-sound",
                    "chat.capture.computerSound",
                    options.sound,
                    |options, on| options.sound = on,
                )
            }));
        let cancel = button("recording-cancel")
            .ghost()
            .label(cx.text("chat.capture.cancel"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.recording = None;
                cx.notify();
            }));
        let start = button("recording-start")
            .primary()
            .label(cx.text("chat.capture.start"))
            .on_click(cx.listener(|this, _, window, cx| this.start_recording(window, cx)));
        let content = row()
            .flex_wrap()
            .gap(px(12.))
            .child(glyph("screen_record"))
            .child(choices)
            .child(
                row()
                    .ms_auto()
                    .gap(px(12.))
                    .child(cancel.named("recording-cancel"))
                    .child(start.named("recording-start")),
            );
        framed(content, cx)
            .named("recording-options")
            .into_any_element()
    }

    fn add_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(made) = roll::take(cx) else {
            return;
        };
        let name = capture::file_name("chat.capture.recordingName", "mp4", cx);
        self.attach_recording(name, made, window, cx);
    }

    /// Sends a video message, which is a message of its own: what is written here and attached stays. The message it
    /// answers goes with it.
    pub fn send_clip(
        &mut self,
        file: crate::draft::File,
        made: &Made,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = crate::draft::Draft {
            files: vec![file],
            quote: self.quote.clone(),
            clip: Some(capture::Clip::new(made.length, made.size)),
            ..Default::default()
        };
        self.check(draft, None, window, cx);
    }
}

fn without_us(cx: &App) -> bool {
    let kept: Option<bool> = Workspace::of(cx).store.choice(WITHOUT_US);
    kept.unwrap_or(false)
}
/// Draws on a picture of the screen, which then goes into the message.
fn draw_on(picture: Picture, to: WeakEntity<Composer>, window: &mut Window, cx: &mut App) {
    let action = cx.text("chat.capture.addToMessage");
    let done = move |picture, window: &mut Window, cx: &mut App| {
        let _ = to.update(cx, |this, cx| this.add_picture(picture, window, cx));
    };
    annotate(picture, action, done, window, cx);
}

/// An outlined card in the field, over its buttons.
fn framed(content: gpui::Div, cx: &App) -> gpui::Div {
    let paint = cx.paint();
    div()
        .relative()
        .w_full()
        .px(px(16.))
        .py(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .child(content)
}
/// How many seconds are left, on a red disc.
pub fn disc(left: u8, size: f32, cx: &App) -> gpui::Div {
    let paint = cx.paint();
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(paint.error)
        .text_color(paint.on_error)
        .text_size(px(size / 2.))
        .line_height(px(size))
        .font_weight(ows_ui::MEDIUM)
        .says(left.to_string())
}
