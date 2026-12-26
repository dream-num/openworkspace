//! Holding a widget to move it, or its corner to size it, and how a widget goes to its place. Escape puts it back. The
//! page's side is `modules/workbench/client/desk/useDrag.ts`.

use super::Desk;
use gpui::{
    AnyElement, Context, MouseMoveEvent, MouseUpEvent, Pixels, Point, canvas, point, prelude::*, px,
};
use ows_ui::desk::{Grid, Put, order_at, place_all, resized, size_at};
use std::time::{Duration, Instant};

/// So near the edge of the page a held widget scrolls it.
const EDGE: f32 = 64.;
/// As far as a press may go and still be a click.
const STILL: f64 = 5.;
const FRAME: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hand {
    Move,
    Size,
}
/// A widget in the person's hand.
#[derive(Clone, Debug)]
pub struct Held {
    pub id: String,
    pub hand: Hand,
    /// Where on it the pointer took it, and where in the window that was.
    grab: Point<Pixels>,
    from: Point<Pixels>,
    pointer: Point<Pixels>,
    /// It was moved, and is no mere click any more.
    pub begun: bool,
    /// Where it is drawn, from the grid's corner. Absent while its corner is held.
    pub at: Option<(f32, f32)>,
    before: Vec<Put>,
    pub order: Vec<Put>,
}

impl Desk {
    pub(super) fn take(&mut self, id: &str, hand: Hand, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.editing || self.held.is_some() {
            return;
        }
        let Some(tile) = self.tiles.iter().find(|tile| tile.id == id) else {
            return;
        };
        let [x, y, ..] = tile.motion.at(Instant::now());
        let corner = self.board.get().origin + point(px(x), px(y));
        let order = self.order();
        self.held = Some(Held {
            id: id.to_owned(),
            hand,
            grab: at - corner,
            from: at,
            pointer: at,
            begun: false,
            at: None,
            before: order.clone(),
            order,
        });
        cx.notify();
    }

    /// The held one stands under the pointer, and the others make room for it.
    fn follow_pointer(&mut self) {
        let grid = self.grid();
        let board = self.board.get().origin;
        let sizes = self.held.as_ref().map(|held| self.sizes(&held.id));
        let (Some(held), Some(sizes)) = (&mut self.held, sizes) else {
            return;
        };
        let (across, down) = (grid.cell + grid.gap, grid.row + grid.gap);
        let to = held.pointer - board;
        match held.hand {
            Hand::Size => {
                let Some(index) = held.order.iter().position(|(id, _)| *id == held.id) else {
                    return;
                };
                let spot = place_all(&held.order, grid.columns).0[index];
                let wide = (f32::from(to.x) - spot.x as f32 * across + grid.gap) / across;
                let high = (f32::from(to.y) - spot.y as f32 * down + grid.gap) / down;
                if let Some(size) = size_at(&sizes, wide, high, grid.columns) {
                    held.order = resized(&held.order, &held.id, size);
                }
            }
            Hand::Move => {
                let at = to - held.grab;
                let (x, y) = (f32::from(at.x), f32::from(at.y));
                held.order = order_at(&held.order, &held.id, x / across, y / down, grid.columns);
                held.at = Some((x, y));
            }
        }
    }

    fn pull(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(held) = &mut self.held else {
            return;
        };
        held.pointer = event.position;
        if !held.begun {
            if (event.position - held.from).magnitude() <= STILL {
                return;
            }
            held.begun = true;
            self.hold(true, cx);
            Self::scroll_at_edge(cx);
        }
        self.follow_pointer();
        cx.notify();
    }

    pub(super) fn let_go(&mut self, keep: bool, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else {
            return;
        };
        if held.begun {
            // It goes on from where the hand left it.
            if let (Some((x, y)), Some(tile)) = (
                held.at,
                self.tiles.iter_mut().find(|tile| tile.id == held.id),
            ) {
                tile.motion.is_at(x, y);
            }
            if keep && held.order != held.before {
                self.change(held.order, window, cx);
            }
            self.hold(false, cx);
        }
        cx.notify();
    }

    /// Scrolls for as long as something is held near the edge of the page.
    fn scroll_at_edge(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let goes_on = this.update(cx, |this, cx| {
                    let Some(held) = this.held.as_ref().filter(|held| held.begun) else {
                        return false;
                    };
                    let view = this.scroll.bounds();
                    let (top, bottom) = (f32::from(view.top()), f32::from(view.bottom()));
                    let y = f32::from(held.pointer.y);
                    let speed = if y < top + EDGE {
                        y - top - EDGE
                    } else if y > bottom - EDGE {
                        y - bottom + EDGE
                    } else {
                        return true;
                    };
                    let mut to = this.scroll.offset();
                    let most = this.scroll.max_offset().y;
                    let by = px(speed.clamp(-EDGE, EDGE) / 5.);
                    let y = (to.y - by).clamp(-most, px(0.));
                    if y != to.y {
                        // The board is where it was drawn last, which is before this.
                        let mut board = this.board.get();
                        board.origin.y += y - to.y;
                        this.board.set(board);
                        to.y = y;
                        this.scroll.set_offset(to);
                        this.follow_pointer();
                        cx.notify();
                    }
                    true
                });
                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Hears the pointer wherever it goes while something is held.
    pub(super) fn hears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.held.as_ref()?;
        let this = cx.entity();
        let heard = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moving = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        moving.update(cx, |this, cx| this.pull(event, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase.capture() {
                        this.update(cx, |this, cx| this.let_go(true, window, cx));
                    }
                });
            },
        );
        Some(heard.absolute().inset_0().size_full().into_any_element())
    }
}

/// Where a card is, on its way to where it belongs.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    from: [f32; 4],
    to: [f32; 4],
    since: Instant,
}
const TAKES: f32 = 0.34;
impl Motion {
    pub fn new(at: [f32; 4]) -> Self {
        Self {
            from: at,
            to: at,
            since: Instant::now(),
        }
    }
    pub fn at(&self, now: Instant) -> [f32; 4] {
        let way = eased(now.duration_since(self.since).as_secs_f32() / TAKES);
        std::array::from_fn(|at| self.from[at] + (self.to[at] - self.from[at]) * way)
    }
    pub fn rests(&self, now: Instant) -> bool {
        self.from == self.to || now.duration_since(self.since).as_secs_f32() >= TAKES
    }
    /// It has a new place. `at_once` where the page itself changed its width: what grows with a window goes with it.
    pub fn go(&mut self, to: [f32; 4], at_once: bool) {
        if at_once {
            *self = Self::new(to);
        } else if self.to != to {
            let now = Instant::now();
            *self = Self {
                from: self.at(now),
                to,
                since: now,
            };
        }
    }
    fn is_at(&mut self, x: f32, y: f32) {
        let [_, _, width, height] = self.at(Instant::now());
        *self = Self {
            from: [x, y, width, height],
            to: self.to,
            since: Instant::now(),
        };
    }
}
/// The pack's `motion.easing`: `cubic-bezier(0.2, 0, 0, 1)`.
fn eased(time: f32) -> f32 {
    if time >= 1. {
        return 1.;
    }
    // The curve runs over a parameter of its own. Its time only rises, so halving finds the one that is meant.
    let along = |at: f32, one: f32, two: f32| {
        let rest = 1. - at;
        3. * rest * rest * at * one + 3. * rest * at * at * two + at * at * at
    };
    let (mut low, mut high) = (0f32, 1f32);
    for _ in 0..16 {
        let middle = f32::midpoint(low, high);
        if along(middle, 0.2, 0.) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    along(low, 0., 1.)
}

/// How far a page keeps its content from its edges, in a window of this width.
pub fn margin(window: f32) -> f32 {
    (window * 0.022).clamp(12., 48.)
}
/// The grid of a page of this width, between the margins that its window gives it.
pub fn grid_of(room: f32, window: f32) -> Grid {
    Grid::of((room - 2. * margin(window)).max(280.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_starts_fast_and_arrives_where_it_belongs() {
        assert!(eased(0.) < 0.01);
        assert_eq!(eased(1.), 1.);
        assert!(eased(0.3) > 0.6, "{}", eased(0.3));
        let steps: Vec<_> = (0..=20).map(|at| eased(at as f32 / 20.)).collect();
        assert!(steps.is_sorted(), "{steps:?}");
    }

    #[test]
    fn a_new_place_is_reached_from_where_it_is() {
        let mut motion = Motion::new([0., 0., 100., 50.]);
        assert!(motion.rests(Instant::now()));
        motion.go([200., 0., 100., 50.], false);
        assert!(!motion.rests(Instant::now()));
        let later = motion.since + Duration::from_secs(1);
        assert_eq!(motion.at(later), [200., 0., 100., 50.]);
        motion.go([0., 300., 100., 50.], true);
        assert_eq!(motion.at(Instant::now()), [0., 300., 100., 50.]);
    }
}
