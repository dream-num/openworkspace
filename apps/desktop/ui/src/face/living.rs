//! A face that lives: it blinks, looks around and at the pointer, shows what its agent does, and has ribbons fly around
//! it at work and under the pointer (`face.tsx`, `face-live.ts` and `face-ribbons.ts` of the page).
//!
//! The framework draws a window as a whole, so a face costs what its window does. All faces step together, thirty times
//! a second at most, and one at rest only as often as somebody can see that it moves. One that is out of sight, or in a
//! window that nobody sees, does not step at all.

use super::{
    animator::{Animator, toward},
    color::{self, Palette, Rgb},
    eyes::{Mark, polygon},
    frame::{Drawn, Matrix, frame},
    motion::{Moment, State, calm},
    shapes::{self, Outline, Point as At, Shape, Step},
};
use crate::people::Face;
use gpui::{
    AnyElement, App, Background, Bounds, Element, ElementId, FillOptions, FillRule, Global,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId,
    MouseExitEvent, MouseMoveEvent, PathBuilder, PathStyle, Pixels, Rgba, SharedString, Style,
    Task, Window, linear_color_stop, linear_gradient, point, px, relative, size,
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// The steps that all faces take together, in a second.
const STEPS: f64 = 30.;

/// When a face moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Moves {
    #[default]
    Always,
    /// While its agent is at something, or under the pointer: among many of them, and where somebody reads.
    Rests,
    Never,
}
/// Whose face it is and what they do.
#[derive(Clone, Debug)]
pub(crate) struct Living {
    pub who: SharedString,
    pub face: Face,
    pub state: State,
    pub happy: bool,
    pub moves: Moves,
}
impl Living {
    /// The face at this size, with its picture for as long as it rests. The picture alone where nothing may move, and
    /// for a shape that this client does not know.
    pub fn draw(self, size: f32, picture: AnyElement, cx: &App) -> AnyElement {
        let colors = color::read(&self.face.color).zip(color::read(&self.face.eyes));
        let known = shapes::shape(&self.face.shape).zip(colors);
        match known.filter(|_| self.moves != Moves::Never && !cx.reduce_motion()) {
            Some((shape, (body, eyes))) => Drawing {
                living: self,
                shape,
                body,
                eyes,
                size,
                picture: Some(picture),
            }
            .into_any_element(),
            None => picture,
        }
    }
}

/// When the first face came, which all of them count from.
struct Began(Instant);
impl Global for Began {}

#[derive(Default)]
struct Kept {
    animator: Animator,
    palette: Option<(Rgb, Palette)>,
    /// The pointer moved onto it, and whether the window knew then that the pointer is in it.
    under: Rc<Cell<Option<bool>>>,
    /// It is drawn, and not its picture.
    lives: bool,
    wakes: Option<(Instant, Task<()>)>,
}

struct Drawing {
    living: Living,
    shape: &'static Shape,
    body: Rgb,
    eyes: Rgb,
    size: f32,
    picture: Option<AnyElement>,
}
impl Element for Drawing {
    /// The picture, while it rests.
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(format!("face {}", self.living.who).into()))
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let at_rest = matches!(self.living.state, State::Idle | State::Done);
        let lives = window.with_element_state(id.expect("it has an id"), |kept, _| {
            let mut kept: Kept = kept.unwrap_or_default();
            let moves =
                self.living.moves == Moves::Always || !at_rest || kept.under.get().is_some();
            // It comes to rest before its picture takes over.
            kept.lives = moves || (kept.lives && kept.animator.eases());
            if !kept.lives {
                kept.animator = Animator::default();
                kept.wakes = None;
            }
            (kept.lives, kept)
        });
        let mut picture = self.picture.take().filter(|_| !lives);
        let children = picture.as_mut().map(|it| it.request_layout(window, cx));
        let style = Style {
            size: size(relative(1.).into(), relative(1.).into()),
            ..Style::default()
        };
        (window.request_layout(style, children, cx), picture)
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        picture: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        if let Some(picture) = picture {
            picture.prepaint(window, cx);
        }
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        picture: &mut Self::RequestLayoutState,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let now = cx.background_executor().now();
        if !cx.has_global::<Began>() {
            cx.set_global(Began(now));
        }
        let time = now.saturating_duration_since(cx.global::<Began>().0);
        let seen = window.content_mask().bounds.intersects(&bounds);
        let under = window.with_element_state(id.expect("it has an id"), |kept, window| {
            let mut kept: Kept = kept.unwrap_or_default();
            // On Windows no event tells that the pointer left, only the window's state: its last place stays on the face.
            let left = kept.under.get() == Some(true) && !window.is_window_hovered();
            if left || !hitbox.is_hovered(window) {
                kept.under.set(None);
            }
            if kept.lives && seen {
                let after = self.step(&mut kept, bounds, time.as_secs_f64(), window);
                kept.wake(now, time, after, window, cx);
            }
            (kept.under.clone(), kept)
        });
        if let Some(picture) = picture {
            picture.paint(window, cx);
        }
        let (hitbox, view) = (hitbox.clone(), window.current_view());
        let left = under.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            let now = hitbox.is_hovered(window);
            let now = now.then(|| window.is_window_hovered());
            if phase.bubble() && now.is_some() != under.replace(now).is_some() {
                cx.notify(view);
            }
        });
        // The pointer can leave the window from the face, and no move says so.
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase.bubble() && left.take().is_some() {
                cx.notify(view);
            }
        });
    }
}

impl Drawing {
    /// Draws the face as it is at `time`, and says how long it can stay so.
    fn step(&self, kept: &mut Kept, bounds: Bounds<Pixels>, time: f64, window: &mut Window) -> f64 {
        let under = kept.under.get().is_some();
        // What is done rests, so that a page is quiet after an answer. The pointer has it celebrate again.
        let state = match self.living.state {
            State::Idle | State::Done if under => State::Done,
            State::Done => State::Idle,
            state => state,
        };
        let happy = self.living.happy;
        let mouse = window.mouse_position();
        let here = window.is_window_hovered()
            && Bounds::new(point(px(0.), px(0.)), window.viewport_size()).contains(&mouse);
        let pair = |at: gpui::Point<Pixels>| (f64::from(at.x), f64::from(at.y));
        let [left, right] = self.shape.eyes;
        let eyes = (
            f64::midpoint(left.0, right.0) / 100.,
            f64::midpoint(left.1, right.1) / 100.,
        );
        let wide = f64::from(self.size);
        let target = here.then(|| toward(pair(mouse), pair(bounds.origin), wide, eyes));
        let step = kept.animator.step(time, (state, happy), target, false);
        let moment = Moment {
            time,
            state,
            happy,
            age: step.age,
            gaze: step.gaze,
            still: false,
            blend: step.blend,
        };
        if kept.palette.as_ref().is_none_or(|(of, _)| *of != self.body) {
            kept.palette = Some((self.body, Palette::of(self.body, self.shape.seed)));
        }
        if let Some((_, palette)) = &kept.palette {
            let paper = Paper {
                corner: pair(bounds.origin),
                scale: wide / 100.,
            };
            for part in frame(self.shape, &moment, wide, palette) {
                paper.paint(part, self.body, self.eyes, window);
            }
        }
        if state != State::Idle || happy || kept.animator.eases() {
            return 1. / STEPS;
        }
        // At rest it only breathes, slower than a small face can show at every step.
        let steps = (wide * 0.375).clamp(12., STEPS);
        calm(self.shape.seed, &moment).min(1. / steps)
    }
}
impl Kept {
    /// Has the view drawn again once `after` seconds are over, at a step that all faces take.
    fn wake(&mut self, now: Instant, time: Duration, after: f64, window: &Window, cx: &App) {
        // A frame comes a little after the step it was asked for: the next one counts from the step.
        // It is never the same step again, which a time rounded down a little would ask for.
        let taken = (time.as_secs_f64() * STEPS + 0.01).floor();
        let step = taken + (after * STEPS + 0.01).floor().max(1.);
        let due = now + Duration::from_secs_f64(step / STEPS).saturating_sub(time);
        if (self.wakes.as_ref()).is_some_and(|(at, _)| *at > now && *at <= due) {
            return;
        }
        let view = window.current_view();
        let task = window.spawn(cx, async move |cx| {
            loop {
                let left = due.saturating_duration_since(cx.background_executor().now());
                if left.is_zero() {
                    break;
                }
                cx.background_executor().timer(left).await;
            }
            let _ = cx.update(|_, cx| cx.notify(view));
        });
        self.wakes = Some((due, task));
    }
}

/// Where the face lies in the window.
struct Paper {
    corner: At,
    scale: f64,
}
#[expect(
    clippy::cast_possible_truncation,
    reason = "a screen has no finer places"
)]
fn dots(length: f64) -> Pixels {
    px(length as f32)
}
fn shade(color: Rgb) -> Rgba {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a color has no finer steps"
    )]
    let [r, g, b] = color.map(|part| (part / 255.) as f32);
    Rgba { r, g, b, a: 1. }
}
impl Paper {
    fn at(&self, (x, y): At) -> gpui::Point<Pixels> {
        point(
            dots(self.corner.0 + x * self.scale),
            dots(self.corner.1 + y * self.scale),
        )
    }
    fn paint(&self, part: Drawn, body: Rgb, eyes: Rgb, window: &mut Window) {
        match part {
            Drawn::Section(Outline { even_odd, steps }, matrix) => {
                self.fill(steps, matrix, *even_odd, shade(body), window);
            }
            Drawn::Part((x, y), matrix) => {
                let mark = Mark::Pill {
                    corner: (-x, -y),
                    size: (2. * x, 2. * y),
                };
                self.fill(&mark.steps(), matrix, false, shade(body), window);
            }
            Drawn::Eye(mark, matrix) => {
                self.fill(&mark.steps(), matrix, false, shade(eyes), window);
            }
            Drawn::Ribbon {
                around,
                from,
                to,
                colors: [tail, _, head],
            } => {
                let along = gradient(&around, (from, shade(tail)), (to, shade(head)));
                let steps = polygon(&around);
                self.fill(&steps, Matrix::SAME, false, along, window);
            }
        }
    }
    fn fill(
        &self,
        steps: &[Step],
        matrix: Matrix,
        even_odd: bool,
        color: impl Into<Background>,
        window: &mut Window,
    ) {
        let fill_rule = if even_odd {
            FillRule::EvenOdd
        } else {
            FillRule::NonZero
        };
        let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule }));
        let at = |place: At| self.at(matrix.at(place));
        for step in steps {
            match *step {
                Step::Move(to) => path.move_to(at(to)),
                Step::Line(to) => path.line_to(at(to)),
                Step::Quadratic(over, to) => path.curve_to(at(to), at(over)),
                Step::Cubic(over, under, to) => {
                    path.cubic_bezier_to(at(to), at(over), at(under));
                }
                Step::Close => path.close(),
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

/// The colors from one place of a ribbon to another. The framework runs a gradient through the whole box of a shape, at
/// an angle that it bends for a box that is no square: this is the angle, and the shares of the box, that come to it.
fn gradient(around: &[At], (from, tail): (At, Rgba), (to, head): (At, Rgba)) -> Background {
    let ends = |of: fn(&At) -> f64| {
        let all = around.iter().map(of);
        all.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    };
    let ((left, right), (top, bottom)) = (ends(|at| at.0), ends(|at| at.1));
    let (wide, high) = ((right - left).max(1e-6), (bottom - top).max(1e-6));
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let long = x.hypot(y).max(1e-6);
    let (x, y) = (x / long, y / long);
    let (across, down) = if wide > high {
        (x, y * wide / high)
    } else {
        (x * high / wide, y)
    };
    let extent = if x.abs() > y.abs() { wide } else { high };
    let middle = (f64::midpoint(left, right), f64::midpoint(top, bottom));
    let begins = 0.5 - ((middle.0 - from.0) * x + (middle.1 - from.1) * y) / extent;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a gradient has no finer places"
    )]
    let [angle, begins, ends] = [
        (down.atan2(across).to_degrees() + 90.).rem_euclid(360.),
        begins,
        begins + long / extent,
    ]
    .map(|number| number as f32);
    linear_gradient(
        angle,
        linear_color_stop(tail, begins),
        linear_color_stop(head, ends),
    )
}
