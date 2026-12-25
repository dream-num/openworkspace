//! One recording, from the devices to the look at it before it is kept: they are opened, three are counted, it is
//! recorded, and it is seen again. There is one at a time in the whole client. A recording of the screen goes on while
//! the person is in another application: a small window stays on top, with the time and what ends it.

use super::{
    Devices, Made, Over, Rolling, Show, Stage, Trouble, Wish, capture,
    film::{Player, silence},
    in_call,
    live::{Live, Way},
};
use crate::{
    Named, Words,
    parts::{glyph, row},
    when,
};
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Global, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Subscription, Task, Window, WindowBounds,
    WindowKind, WindowOptions, div, point, prelude::*, px, rgb, rgba, size,
};
use gpui_component::{Root, tooltip::Tooltip};
use std::{sync::Arc, time::Duration};

/// How often it is looked at how far it is.
const TURN: Duration = Duration::from_millis(250);
const COUNT: u8 = 3;
/// The small window, and how far it is from the top of the screen.
const BAR: (f32, f32) = (292., 48.);
const ABOVE: f32 = 64.;

pub enum Step {
    /// The devices are opened, or the person chooses in the system's own window.
    Opening,
    /// The person sees themselves, and nothing is recorded.
    Ready,
    Counting(u8),
    Rolling {
        paused: bool,
    },
    /// The file is being finished.
    Ending,
    Review(Review),
    Failed(Trouble),
}
pub struct Review {
    pub made: Made,
    pub film: Entity<Player>,
    /// What ended it, unless the person did.
    pub ended: Ended,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    ByHand,
    AtLimit,
    /// What it showed went away, or a call began.
    Gone,
}

pub struct Roll {
    pub wish: Wish,
    /// Whoever asked for it, such as a conversation: it is looked at there.
    pub owner: SharedString,
    pub step: Step,
    /// What the camera shows.
    pub live: Option<Entity<Live>>,
    pub devices: Devices,
    stage: Option<Arc<dyn Stage>>,
    /// The window that asked for it.
    pub from: AnyWindowHandle,
    bar: Option<AnyWindowHandle>,
    work: Task<()>,
}

/// The recording there is, for whoever shows it or has to know.
#[derive(Default)]
pub struct Rolls {
    now: Option<Entity<Roll>>,
    _told: Option<Subscription>,
}
struct Used(Entity<Rolls>);
impl Global for Used {}
pub fn rolls(cx: &mut App) -> Entity<Rolls> {
    if let Some(used) = cx.try_global::<Used>() {
        return used.0.clone();
    }
    let rolls = cx.new(|_| Rolls::default());
    cx.set_global(Used(rolls.clone()));
    rolls
}
/// The recording that goes on, or waits to be looked at.
pub fn now(cx: &App) -> Option<Entity<Roll>> {
    cx.try_global::<Used>()?.0.read(cx).now.clone()
}

/// Begins a recording. One that is there is thrown away: whoever asks has made sure that there is none.
pub fn start(
    wish: Wish,
    owner: impl Into<SharedString>,
    window: &Window,
    cx: &mut App,
) -> Entity<Roll> {
    silence(cx);
    let (owner, from) = (owner.into(), window.window_handle());
    discard(cx);
    let roll = cx.new(|cx| {
        let mut roll = Roll {
            wish,
            owner,
            step: Step::Opening,
            live: None,
            devices: Devices::default(),
            stage: None,
            from,
            bar: None,
            work: Task::ready(()),
        };
        roll.open(cx);
        roll
    });
    rolls(cx).update(cx, |rolls, cx| {
        rolls._told = Some(cx.observe(&roll, |_, _, cx| cx.notify()));
        rolls.now = Some(roll.clone());
        cx.notify();
    });
    roll
}
/// Ends the recording there is, and throws it away.
pub fn discard(cx: &mut App) {
    if let Some(roll) = now(cx) {
        roll.update(cx, Roll::close);
        rolls(cx).update(cx, |rolls, cx| {
            (rolls.now, rolls._told) = (None, None);
            cx.notify();
        });
    }
}
/// The finished recording, which is the caller's from now on.
pub fn take(cx: &mut App) -> Option<Made> {
    let roll = now(cx)?;
    let Step::Review(Review { made, .. }) = &roll.read(cx).step else {
        return None;
    };
    let made = made.clone();
    discard(cx);
    Some(made)
}

impl Roll {
    pub fn is_screen(&self) -> bool {
        matches!(self.wish.show, Show::Screen(_))
    }
    /// Whether something is recorded, or about to be.
    pub fn runs(&self) -> bool {
        matches!(
            self.step,
            Step::Counting(_) | Step::Rolling { .. } | Step::Ending
        )
    }
    /// Whether the person is heard. The system may have refused the microphone.
    pub fn narrated(&self) -> bool {
        self.stage.as_ref().is_some_and(|stage| stage.narrated())
    }
    pub fn far(&self) -> Duration {
        self.stage
            .as_ref()
            .map(|stage| stage.far())
            .unwrap_or_default()
    }
    /// How far it is and how far it may go: `0:12 / 3:00`.
    pub fn clock(&self) -> SharedString {
        let limit = when::length(self.wish.limit.as_secs() as i64);
        format!("{} / {limit}", when::length(self.far().as_secs() as i64)).into()
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        (self.stage, self.live) = (None, None);
        self.work = Task::ready(());
        self.close_bar(cx);
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        self.close(cx);
        self.step = Step::Opening;
        cx.notify();
        let Some(capture) = capture(cx) else {
            self.step = Step::Failed(Trouble::Unsupported);
            return;
        };
        let opened = capture.open(self.wish.clone());
        self.work = cx.spawn(async move |this, cx| {
            let opened = opened.await.unwrap_or(Err(Trouble::Unsupported));
            let known = this.update(cx, |this, cx| this.opened(opened, cx));
            if known.is_err() {
                return;
            }
            // Only now, since a system tells the names of its devices once it was asked for one of them.
            if let Ok(Ok(devices)) = capture.devices().await {
                let _ = this.update(cx, |this, cx| {
                    this.devices = devices;
                    cx.notify();
                });
            }
        });
    }
    fn opened(&mut self, opened: Result<Arc<dyn Stage>, Trouble>, cx: &mut Context<Self>) {
        match opened {
            Ok(stage) => {
                // The screen is before the person's eyes anyway.
                self.live = (!self.is_screen()).then(|| {
                    let (sink, way) = Way::new();
                    let live = cx.new(|cx| Live::new(way, true, cx));
                    live.update(cx, |live, _| live.hold(stage.watch(1280, sink)));
                    live
                });
                self.stage = Some(stage);
                self.step = Step::Ready;
                // Whoever chose a screen is done with choosing.
                if self.is_screen() {
                    self.begin(cx);
                }
            }
            // Whoever closes the system's own picker has said enough.
            Err(Trouble::Dismissed) => cx.defer(discard),
            Err(trouble) => self.step = Step::Failed(trouble),
        }
        cx.notify();
    }
    /// Opens other devices.
    pub fn change(&mut self, wish: Wish, cx: &mut Context<Self>) {
        self.wish = wish;
        self.open(cx);
    }
    /// Throws away what was recorded and begins anew.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.open(cx);
    }

    /// Counts to three and records.
    pub fn begin(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Counting(COUNT);
        if self.is_screen() {
            self.open_bar(cx);
        }
        self.work = cx.spawn(async move |this, cx| {
            for left in (0..COUNT).rev() {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let went = this.update(cx, |this, cx| {
                    cx.notify();
                    if left > 0 {
                        this.step = Step::Counting(left);
                        return true;
                    }
                    let begun = this.stage.as_ref().map(|stage| stage.begin());
                    match begun.unwrap_or(Err(Trouble::Missing)) {
                        Ok(()) => this.step = Step::Rolling { paused: false },
                        Err(trouble) => this.fail(trouble, cx),
                    }
                    matches!(this.step, Step::Rolling { .. })
                });
                if !went.unwrap_or(false) {
                    return;
                }
            }
            loop {
                cx.background_executor().timer(TURN).await;
                if !this.update(cx, Self::turn).unwrap_or(false) {
                    return;
                }
            }
        });
        cx.notify();
    }
    /// Counts no further. The person still sees themselves, and can begin again.
    pub fn wait(&mut self, cx: &mut Context<Self>) {
        if matches!(self.step, Step::Counting(_)) {
            self.work = Task::ready(());
            self.step = Step::Ready;
            cx.notify();
        }
    }
    /// Looks at how it goes, and answers whether it goes on.
    fn turn(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let state = self
            .stage
            .as_ref()
            .map_or(Rolling::Gone, |stage| stage.state());
        match state {
            // A call has its own recording, which everybody is told of.
            Rolling::On if in_call(cx) => self.end(Ended::Gone, cx),
            Rolling::On => return matches!(self.step, Step::Rolling { .. }),
            Rolling::Limit => self.end(Ended::AtLimit, cx),
            Rolling::Gone => self.end(Ended::Gone, cx),
            Rolling::Failed(why) => self.fail(Trouble::Other(why), cx),
        }
        false
    }
    pub fn pause(&mut self, paused: bool, cx: &mut Context<Self>) {
        if let (Step::Rolling { paused: now }, Some(stage)) = (&mut self.step, &self.stage) {
            *now = paused;
            stage.pause(paused);
            cx.notify();
        }
    }
    /// Ends the recording by hand. While three are counted there is none yet, and it is given up.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        match self.step {
            Step::Rolling { .. } => self.end(Ended::ByHand, cx),
            Step::Counting(_) => cx.defer(discard),
            _ => {}
        }
    }
    fn end(&mut self, ended: Ended, cx: &mut Context<Self>) {
        let Some(stage) = self.stage.clone() else {
            return;
        };
        self.step = Step::Ending;
        let made = stage.finish();
        // The task that found out that it is over runs right now, and goes when it is done.
        let work = cx.spawn(async move |this, cx| {
            let made = made.await.unwrap_or(Err(Trouble::Missing));
            // The devices are closed on whatever thread is left, and here that takes no time.
            drop(stage);
            let _ = this.update(cx, |this, cx| {
                match made {
                    Ok(made) => {
                        let film = cx.new(|cx| Player::of(&made, cx));
                        this.close(cx);
                        this.step = Step::Review(Review { made, film, ended });
                    }
                    Err(trouble) => this.fail(trouble, cx),
                }
                this.come_back(cx);
                cx.notify();
            });
        });
        std::mem::replace(&mut self.work, work).detach();
        cx.notify();
    }
    fn fail(&mut self, trouble: Trouble, cx: &mut Context<Self>) {
        (self.stage, self.live) = (None, None);
        self.close_bar(cx);
        self.step = Step::Failed(trouble);
        self.come_back(cx);
        cx.notify();
    }
    /// The client comes to the front with what was recorded.
    fn come_back(&mut self, cx: &mut Context<Self>) {
        if !self.is_screen() {
            return;
        }
        let from = self.from;
        cx.defer(move |cx| {
            let _ = from.update(cx, |_, window, _| window.activate_window());
        });
    }

    fn open_bar(&mut self, cx: &mut Context<Self>) {
        let display = cx.primary_display().map(|display| display.bounds());
        let wide = size(px(BAR.0), px(BAR.1));
        let at = display.map_or(point(px(40.), px(40.)), |display| {
            let middle = display.center().x - wide.width / 2.;
            point(middle, display.top() + px(ABOVE))
        });
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(at, wide))),
            titlebar: None,
            // The person is about to go on in another application.
            focus: false,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            window_background: gpui::WindowBackgroundAppearance::Transparent,
            ..WindowOptions::default()
        };
        let roll = cx.entity();
        cx.defer(move |cx| {
            let shown = roll.clone();
            let opened = cx.open_window(options, move |window, cx| {
                if let Some(capture) = capture(cx) {
                    capture.place(Over::Recording, window);
                }
                let handle = window.window_handle();
                shown.update(cx, |roll, _| {
                    // It may be over before the system has the window.
                    if roll.runs() {
                        roll.bar = Some(handle);
                    } else {
                        window.remove_window();
                    }
                });
                let bar = cx.new(|cx| Bar {
                    _told: cx.observe(&shown, |_, _, cx| cx.notify()),
                    roll: shown,
                });
                cx.new(|cx| Root::new(bar, window, cx).bg(gpui::transparent_black()))
            });
            cx.spawn(async move |_| {
                // It can be ended in the client as well.
                if let Err(error) = opened.await {
                    eprintln!("no window for the recording: {error}");
                }
            })
            .detach();
        });
    }
    fn close_bar(&mut self, cx: &mut Context<Self>) {
        if let Some(bar) = self.bar.take() {
            // It may be the window whose button ended the recording.
            cx.defer(move |cx| {
                let _ = bar.update(cx, |_, window, _| window.remove_window());
            });
        }
    }
}

/// The small window that stays on top.
struct Bar {
    roll: Entity<Roll>,
    _told: Subscription,
}
impl Render for Bar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let roll = self.roll.read(cx);
        let (paused, counts) = match roll.step {
            Step::Rolling { paused } => (paused, None),
            Step::Counting(left) => (false, Some(left)),
            _ => (false, None),
        };
        let button = |name: &'static str, icon: &str, label: SharedString| {
            div()
                .id(name)
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|button| button.bg(rgba(0xffffff1f)))
                .aria_label(label.clone())
                .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                .child(glyph(icon))
                // A press on it does not take hold of the window.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let says: SharedString = match counts {
            Some(left) => cx.text_with(
                "ui.capture.bar.counts",
                &[("count", i64::from(left).into())],
            ),
            None => roll.clock(),
        };
        let dot =
            div()
                .size(px(10.))
                .rounded_full()
                .bg(rgb(if paused { 0x9aa0a6 } else { 0xf28b82 }));
        let pause = if paused {
            button(
                "capture-resume",
                "play_arrow",
                cx.text("ui.capture.bar.resume"),
            )
        } else {
            button("capture-pause", "pause", cx.text("ui.capture.bar.pause"))
        };
        let pause = pause.on_click(cx.listener(move |this, _, _, cx| {
            this.roll.update(cx, |roll, cx| roll.pause(!paused, cx));
        }));
        let stop = button("capture-stop", "stop", cx.text("ui.capture.bar.stop"))
            .bg(rgb(0xd93025))
            .on_click(cx.listener(|this, _, _, cx| this.roll.update(cx, Roll::stop)));
        let discard_ = button(
            "capture-discard",
            "delete",
            cx.text("ui.capture.bar.discard"),
        )
        .on_click(|_, _, cx| cx.defer(discard));
        div().size_full().p(px(1.)).child(
            row()
                .id("capture-bar")
                .size_full()
                .pl(px(16.))
                .pr(px(8.))
                .gap(px(6.))
                .rounded(px(14.))
                .bg(rgb(0x1e1f20))
                .border_1()
                .border_color(rgb(0x444746))
                .text_color(rgb(0xffffff))
                .text_size(px(14.))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                .child(dot)
                .child(div().flex_1().whitespace_nowrap().child(says))
                .when(counts.is_none(), |bar| {
                    bar.child(pause.named("capture-pause"))
                })
                .child(stop.named("capture-stop"))
                .child(discard_.named("capture-discard"))
                .named("capture-bar"),
        )
    }
}
