//! A film that is played where it stands: its picture, play and pause, how far it is, and its length.

use super::{
    Film, Made, Scrap, Trouble, capture,
    live::{Live, Way},
};
use crate::{
    Named, Paints, Words,
    parts::{icon_button, large, measured, row},
    sides::Sides,
    voice, when,
};
use gpui::{
    App, AppContext, Bounds, Context, Entity, Global, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, Size, Styled,
    Task, WeakEntity, Window, canvas, div, prelude::*, px, relative, rgb, rgba,
};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

/// How often it is drawn how far it is.
const TURN: Duration = Duration::from_millis(100);
/// How far an arrow goes.
const PACE: Duration = Duration::from_secs(5);

/// The one that plays: one is heard at a time.
struct Plays(WeakEntity<Player>);
impl Global for Plays {}

/// Plays a film from its file, which it keeps for as long as it is there.
pub struct Player {
    film: Option<Arc<dyn Film>>,
    live: Option<Entity<Live>>,
    trouble: Option<Trouble>,
    _file: Option<Arc<Scrap>>,
    /// Played as soon as it is open.
    eager: bool,
    /// It takes all the room there is, which was this when it was drawn last.
    fills: bool,
    room: Size<Pixels>,
    /// Where the line is that says how far it is, and whether the pointer holds it.
    line: Rc<Cell<Bounds<Pixels>>>,
    held: bool,
    focus: gpui::FocusHandle,
    _opens: Task<()>,
    turn: Task<()>,
}

/// Pauses whatever is heard, as before something is recorded.
pub fn silence(cx: &mut App) {
    voice::silence(cx);
    if let Some(player) = cx.try_global::<Plays>().and_then(|it| it.0.upgrade()) {
        player.update(cx, |player, cx| player.pause(cx));
    }
}

impl Player {
    pub fn of(made: &Made, cx: &mut Context<Self>) -> Self {
        Self::new(
            made.file.path().to_owned(),
            Some(made.file.clone()),
            false,
            cx,
        )
    }
    /// `eager` plays it at once.
    pub fn new(
        path: PathBuf,
        file: Option<Arc<Scrap>>,
        eager: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            film: None,
            live: None,
            trouble: None,
            _file: file,
            eager,
            fills: false,
            room: Size::default(),
            line: Rc::default(),
            held: false,
            focus: cx.focus_handle(),
            _opens: Task::ready(()),
            turn: Task::ready(()),
        };
        let Some(capture) = capture(cx) else {
            this.trouble = Some(Trouble::Unsupported);
            return this;
        };
        let (sink, way) = Way::new();
        this.live = Some(cx.new(|cx| Live::new(way, false, cx)));
        let opened = capture.film(path, sink);
        this._opens = cx.spawn(async move |this, cx| {
            let opened = opened.await.unwrap_or(Err(Trouble::Unsupported));
            let _ = this.update(cx, |this, cx| {
                match opened {
                    Ok(film) => {
                        this.film = Some(film);
                        if this.eager {
                            this.play(cx);
                        }
                    }
                    Err(trouble) => {
                        eprintln!("a film cannot be played: {trouble:?}");
                        this.trouble = Some(trouble);
                    }
                }
                cx.notify();
            });
        });
        this
    }

    /// It takes all the room it is given, with its picture as large as it is or as fits.
    pub fn filling(mut self) -> Self {
        self.fills = true;
        self
    }

    /// Whether it can be played by now.
    pub fn is_open(&self) -> bool {
        self.film.is_some()
    }
    /// Whether it is open and has no picture.
    pub fn is_sound(&self) -> bool {
        self.film.as_ref().is_some_and(|film| film.size().0 == 0)
    }
    /// Why it cannot be played here.
    pub fn trouble(&self) -> Option<&Trouble> {
        self.trouble.as_ref()
    }
    pub fn plays(&self) -> bool {
        self.film.as_ref().is_some_and(|film| film.plays())
    }
    pub fn play(&mut self, cx: &mut Context<Self>) {
        let Some(film) = self.film.clone() else {
            return;
        };
        // Whoever plays now may be this one, which is borrowed here and silent.
        let own = cx.entity_id();
        let before = cx.try_global::<Plays>().map(|it| it.0.clone());
        voice::silence(cx);
        if let Some(before) = before
            .filter(|it| it.entity_id() != own)
            .and_then(|it| it.upgrade())
        {
            before.update(cx, |player, cx| player.pause(cx));
        }
        cx.set_global(Plays(cx.weak_entity()));
        film.play();
        self.turn = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TURN).await;
                let plays = this.update(cx, |this, cx| {
                    cx.notify();
                    this.plays()
                });
                if !plays.unwrap_or(false) {
                    break;
                }
            }
        });
        cx.notify();
    }
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if let Some(film) = &self.film {
            film.pause();
            cx.notify();
        }
    }
    fn turn(&mut self, cx: &mut Context<Self>) {
        if self.plays() {
            self.pause(cx);
        } else {
            self.play(cx);
        }
    }
    /// Goes to where the pointer is on the line.
    fn point(&mut self, pointer: Pixels, cx: &mut Context<Self>) {
        let line = self.line.get();
        if let Some(film) = self.film.as_ref().filter(|_| line.size.width > px(0.)) {
            let part = ((pointer - line.left()) / line.size.width).clamp(0., 1.);
            film.seek(film.length().mul_f32(part));
            cx.notify();
        }
    }
    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(film) = self.film.clone() else {
            return;
        };
        match event.keystroke.key.as_str() {
            "space" => self.turn(cx),
            "left" => film.seek(film.at().saturating_sub(PACE)),
            "right" => film.seek(film.at() + PACE),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn foot(&self, film: &dyn Film, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (at, length) = (film.at(), film.length());
        let part = at.as_secs_f32() / length.as_secs_f32().max(0.001);
        let whole = when::length(length.as_secs_f64().round() as i64);
        let clock = format!("{} / {whole}", when::length(at.as_secs() as i64));
        let (icon, label) = if film.plays() {
            ("pause", "ui.film.pause")
        } else {
            ("play_arrow", "ui.film.play")
        };
        let play = icon_button("film-play", icon, cx.text(label));
        let line = self.line.clone();
        let view = cx.entity();
        // It listens before the line is held as well: a tap lets go before the next frame.
        let hears = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moving = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && moving.read(cx).held {
                        moving.update(cx, |this, cx| this.point(event.position.x, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        view.update(cx, |this, _| this.held = false);
                    }
                });
            },
        );
        let accent = cx.paint().primary;
        row()
            .w_full()
            .h(px(FOOT))
            .px(px(6.))
            .gap(px(8.))
            .child(
                play.on_click(cx.listener(|this, _, _, cx| this.turn(cx)))
                    .named("film-play"),
            )
            .child(
                div()
                    .id("film-line")
                    .relative()
                    .flex_1()
                    .h(px(16.))
                    .along()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        canvas(move |bounds, _, _| line.set(bounds), |_, _, _, _| {})
                            .absolute()
                            .inset_0()
                            .size_full(),
                    )
                    .child(hears.absolute().inset_0().size_full())
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(4.))
                            .rounded_full()
                            .bg(cx.paint().line())
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(part.clamp(0., 1.)))
                                    .rounded_full()
                                    .bg(accent),
                            ),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.held = true;
                            this.point(event.position.x, cx);
                        }),
                    )
                    .named("film-line"),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(cx.paint().on_surface_variant)
                    .child(clock),
            )
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let film = self.film.clone();
        let (wide, high) = film.as_ref().map_or((1280, 720), |film| film.size());
        let stands = film.as_ref().is_some_and(|film| !film.plays());
        let big = div()
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(48.))
                    .rounded_full()
                    .bg(rgba(0x000000a6))
                    .text_color(rgb(0xffffff))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(large("play_arrow").size(px(28.))),
            );
        let problem = self.trouble.is_some().then(|| {
            div()
                .absolute()
                .inset_0()
                .size_full()
                .p(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .text_center()
                .text_color(rgb(0xffffff))
                .says(cx.text("ui.film.cannotPlay"))
        });
        let picture = div()
            .id("film-picture")
            .relative()
            .rounded(px(super::live::ROUND))
            .overflow_hidden()
            .bg(rgb(0x000000))
            .children(self.live.clone())
            .children(stands.then_some(big))
            .children(problem)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.turn(cx);
            }));
        let foot = film.map(|film| self.foot(film.as_ref(), cx).into_any_element());
        // A sound has no picture.
        let picture = (wide > 0).then_some(picture);
        let whole = div()
            .id("film")
            .relative()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key));
        if self.fills {
            let (wide, high) = fits((wide, high), self.room);
            let measured = measured(
                |this: &mut Self, room, cx| {
                    if std::mem::replace(&mut this.room, room) != room {
                        cx.notify();
                    }
                },
                cx,
            );
            return whole
                .size_full()
                .items_center()
                .justify_center()
                .child(measured)
                .children(picture.map(|it| it.w(px(wide)).h(px(high)).named("film-picture")))
                .child(
                    div()
                        .map(|line| match wide > 0. {
                            true => line.w(px(wide.max(LEAST))).max_w_full(),
                            // The line of a sound is all there is.
                            false => line.w_full(),
                        })
                        .children(foot),
                )
                .named("film");
        }
        let share = wide as f32 / high.max(1) as f32;
        whole
            .w_full()
            .children(picture.map(|it| {
                let picture = it.w_full().aspect_ratio(share).max_h(px(420.));
                picture.named("film-picture")
            }))
            .children(foot)
            .named("film")
    }
}

/// How high the line under a picture is, and how wide it has to be.
const FOOT: f32 = 40.;
const LEAST: f32 = 280.;

/// How large a film of this size is drawn in this room, with its line under it: never larger than it is.
fn fits((wide, high): (u32, u32), room: Size<Pixels>) -> (f32, f32) {
    let (wide, high) = (wide as f32, high as f32);
    let across = f32::from(room.width).max(1.) / wide.max(1.);
    let down = (f32::from(room.height) - FOOT).max(1.) / high.max(1.);
    let share = across.min(down).min(1.);
    (wide * share, high * share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, PlatformInput, TestAppContext, point, size};
    use std::sync::Mutex;

    /// A film of ten seconds that only stands somewhere.
    #[derive(Default)]
    struct Stands(Mutex<Duration>);
    impl Film for Stands {
        fn length(&self) -> Duration {
            Duration::from_secs(10)
        }
        fn size(&self) -> (u32, u32) {
            (0, 0)
        }
        fn at(&self) -> Duration {
            *self.0.lock().unwrap()
        }
        fn plays(&self) -> bool {
            false
        }
        fn play(&self) {}
        fn pause(&self) {}
        fn seek(&self, to: Duration) {
            *self.0.lock().unwrap() = to;
        }
    }

    /// A tap on a touchpad lets go before the window is drawn again.
    #[gpui::test]
    fn a_tap_on_the_line_holds_nothing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::Look::parse("clear:light").unwrap().apply(cx);
        });
        let film = Arc::new(Stands::default());
        let shown: Arc<dyn Film> = film.clone();
        let (player, cx) = cx.add_window_view(|_, cx| {
            let mut player = Player::new(PathBuf::new(), None, false, cx);
            (player.film, player.trouble) = (Some(shown), None);
            player
        });
        cx.run_until_parked();
        let line = player.read_with(cx, |player, _| player.line.get());
        let at = |part: f32| point(line.left() + line.size.width * part, line.center().y);
        cx.update(|window, cx| {
            let position = at(0.25);
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..MouseDownEvent::default()
            };
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..MouseUpEvent::default()
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
        cx.simulate_mouse_move(at(0.75), None, Modifiers::default());
        assert_eq!(film.at().as_secs_f32().round(), 3.);
        assert!(!player.read_with(cx, |player, _| player.held));
    }

    #[test]
    fn a_film_fits_its_room_and_is_not_made_larger() {
        let room = size(px(800.), px(490.));
        assert_eq!(fits((1600, 900), room), (800., 450.));
        assert_eq!(fits((900, 1800), room), (225., 450.));
        assert_eq!(fits((320, 180), room), (320., 180.));
    }
}
