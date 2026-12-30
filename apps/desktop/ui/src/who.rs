//! The card of a person, an agent or a group, wherever one is named: `platform/client-core/src/people/PersonCard.tsx`
//! of the page. It opens under a pointer that rests on a face or a name, for a press and for the keyboard, says who
//! that is and offers how to reach them. Names in a card have cards themselves, and a department opens beside it.
//!
//! A place shows it with [`known`] around the face or the name, or with `Avatar::known` and [`Knows::knows`] where a
//! press does something of its own. Both the client's window and one that was taken out draw the [`layer`] they stand
//! on.

mod acts;
mod card;
mod detail;
mod draw;

pub use card::{Card, Kind, Link, Member};

use crate::{look::Paints, sides::Sides, texts::Given, workspace::Hub};
use draw::Shown;
pub use draw::source;
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, DispatchPhase, Div, ElementId, Entity,
    FocusHandle, Global, HitboxBehavior, IntoElement, MouseDownEvent, MouseMoveEvent, Pixels,
    Point, Render, RenderOnce, Role, ScrollEvent, SharedString, Size, Subscription, Task, Window,
    WindowId, anchored, canvas, deferred, div, point, prelude::*, px,
};
use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

/// The page's: a pointer that only passes opens nothing, and one that goes over to the card finds it there still.
const OPENS: Duration = Duration::from_millis(400);
const CLOSES: Duration = Duration::from_millis(200);
/// How wide a card is, how far it stands from the name, from what opened beside it, and from the window's edge.
const WIDE: f32 = 320.;
const UNDER: f32 = 4.;
const APART: f32 = 8.;
/// It stands over every dialog and what is open in one: only what is said, and a hint, lie over it.
const OVER: usize = usize::MAX / 3;

type Then = Rc<dyn Fn(&mut Window, &mut App)>;
/// Where something was drawn, kept for what has to stand by it.
pub type Place = Rc<Cell<Bounds<Pixels>>>;
/// What a card opens at.
#[derive(Clone, Copy)]
struct At {
    name: Bounds<Pixels>,
    /// The list that the name is in, where the card must not lie over it.
    list: Option<Bounds<Pixels>>,
    /// The name says each time it is drawn that it is there, as [`region`] does. Its card goes with it.
    told: bool,
}
impl At {
    /// Where a card of this size stands: under the name, over it where there is no room, or beside the list.
    fn place(&self, card: Size<Pixels>, room: Size<Pixels>) -> Point<Pixels> {
        let (edge, gap) = (px(APART), px(UNDER));
        let lowest = (room.height - card.height - edge).max(edge);
        let furthest = (room.width - card.width - edge).max(edge);
        if let Some(list) = self.list {
            let (left, right) = (list.left() - gap - card.width, list.right() + gap);
            let x = Some(left).filter(|left| *left >= edge);
            if let Some(x) = x.or(Some(right).filter(|right| *right <= furthest)) {
                return point(x, self.name.top().clamp(edge, lowest));
            }
        }
        let x = self.name.left().clamp(edge, furthest);
        let (under, over) = (
            self.name.bottom() + gap,
            self.name.top() - card.height - gap,
        );
        let y = if under <= lowest {
            under
        } else if over >= edge {
            over.min(lowest)
        } else {
            lowest
        };
        point(x, y)
    }
}

/// A face or a name that opens the card: under the pointer, for a press, and for the keyboard.
pub fn known(id: impl Into<ElementId>, card: Card, shown: impl IntoElement) -> Known {
    Known {
        id: id.into(),
        card,
        shown: shown.into_any_element(),
        label: None,
        list: None,
        then: None,
        under: Under::Own,
    }
}
/// The same for a name in the text's own look, which is underlined under the pointer.
pub fn name(id: impl Into<ElementId>, card: Card, cx: &App) -> Known {
    let called = card.called(crate::Words::language(cx));
    Known {
        under: Under::Words,
        ..known(id, card, div().min_w_0().truncate().says(called))
    }
}

/// A face and the name behind it in one, as the page's `PersonChip`: 13 and medium, on a ground of its own under the
/// pointer. The face begins 2 behind the edge.
pub fn chip(id: impl Into<ElementId>, card: Card, size: f32, cx: &App) -> Known {
    let called = card.called(crate::Words::language(cx));
    let shown = crate::parts::row()
        .min_w_0()
        .min_h(px(24.))
        .py(px(2.))
        .ps(px(2.))
        .pe(px(8.))
        .gap(px(6.))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(crate::MEDIUM)
        .child(card.face(size, cx))
        .child(div().min_w_0().child(crate::cut::cut(called)));
    Known {
        under: Under::Pill,
        ..known(id, card, shown)
    }
}

/// A sentence with somebody in it, such as "Requested by Ada": `who` stands where the text `id` has what it calls
/// `name`. `more` is what else it is given. Where there is no room it goes on in the next line.
pub fn told(
    id: &str,
    name: &str,
    who: impl IntoElement,
    more: Vec<(&str, Given)>,
    cx: &App,
) -> Div {
    const PLACE: &str = "\u{1}";
    let mut given = vec![(name, Given::from(PLACE))];
    given.extend(more);
    let said = crate::Words::text_with(cx, id, &given);
    let (before, after) = said.split_once(PLACE).unwrap_or((&said, ""));
    let words = |words: &str| {
        let words = words.trim().to_owned();
        (!words.is_empty()).then(|| div().min_w_0().says(words))
    };
    crate::parts::row()
        .min_w_0()
        .flex_wrap()
        .gap_x(px(4.))
        .children(words(before))
        .child(who)
        .children(words(after))
}

/// The line around what the keyboard is on, which moves nothing.
fn ring(cx: &App) -> Vec<BoxShadow> {
    let ring = BoxShadow::new(px(0.), px(0.), cx.paint().focus_ring);
    let mut ring = ring.spread_radius(px(2.));
    // One outside would fill the ground under what has none.
    ring.inset = true;
    vec![ring]
}

#[derive(IntoElement)]
pub struct Known {
    id: ElementId,
    card: Card,
    shown: AnyElement,
    label: Option<SharedString>,
    list: Option<Place>,
    then: Option<Then>,
    under: Under,
}
/// What the pointer changes of somebody who is named.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    /// Nothing: what stands there has a look of its own.
    Own,
    Words,
    Pill,
}
impl Known {
    /// Keep the other names visible when a list entry opens a card.
    pub(crate) fn beside(mut self, list: Place) -> Self {
        self.list = Some(list);
        self
    }

    /// What is read aloud, where it is not the name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// A press does this, and the card opens under the pointer alone.
    pub fn then(mut self, then: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.then = Some(Rc::new(then));
        self
    }
}
impl RenderOnce for Known {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let called = self.card.called(crate::Words::language(cx));
        let (ring, hover) = (ring(cx), cx.paint().state_hover);
        let place = Place::default();
        let (card, then) = (Rc::new(self.card), self.then);
        let rests = region(
            card.clone(),
            place.clone(),
            then.is_none(),
            self.list.clone(),
        );
        div()
            .id(self.id)
            .relative()
            .along()
            .min_w_0()
            .max_w_full()
            .rounded(px(if self.under == Under::Pill { 99. } else { 4. }))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(self.label.unwrap_or(called))
            .tab_index(0)
            .focus_visible(|name| name.shadow(ring))
            .map(|name| match self.under {
                Under::Own => name,
                Under::Words => name.hover(Styled::underline),
                Under::Pill => name.hover(|name| name.bg(hover)),
            })
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                if let Some(then) = &then {
                    leave(window, cx);
                    return then(window, cx);
                }
                let at = At {
                    name: place.get(),
                    list: self.list.as_ref().map(|list| list.get()),
                    told: true,
                };
                press_at(&card, at, event.is_keyboard(), window, cx);
            })
            .child(self.shown)
            .child(rests)
    }
}

/// What has a press of its own and names somebody, such as a row of a list: the card opens under the pointer that
/// rests on it. It has to be `.relative()`.
pub trait Knows: ParentElement + Sized {
    fn knows(self, card: Card) -> Self {
        self.child(rests(card))
    }
}
impl<E: ParentElement> Knows for E {}

/// The region that hears the pointer, over all of what it stands in.
pub fn rests(card: Card) -> impl IntoElement {
    region(Rc::new(card), Place::default(), false, None)
}
/// The same for a line of a list that is open over the rest, such as those who read a message: the card stands beside
/// all of the list, whose place `list` keeps, and hides nobody else in it.
pub fn rests_beside(card: Card, list: Place) -> impl IntoElement {
    region(Rc::new(card), Place::default(), false, Some(list))
}
fn region(card: Rc<Card>, place: Place, pressed: bool, list: Option<Place>) -> impl IntoElement {
    let here = card.clone();
    canvas(
        move |bounds, window, cx| {
            place.set(bounds);
            if let Some(layer) = known_layer(window, cx) {
                layer.read(cx).is_there(&here, bounds, cx);
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        },
        move |bounds, hitbox, window, _| {
            let over = hitbox.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let rests = phase == DispatchPhase::Bubble && event.pressed_button.is_none();
                if rests && over.is_hovered(window) {
                    let at = At {
                        name: bounds,
                        list: list.as_ref().map(|list| list.get()),
                        told: true,
                    };
                    rest(&card, at, window, cx);
                }
            });
            if !pressed {
                // The place does something of its own, and the card would be in its way.
                window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                        leave(window, cx);
                    }
                });
            }
        },
    )
    .absolute()
    .inset_0()
}

/// The pointer rests on somebody who is named at `at`: their card opens in a moment, if it stays there.
pub fn over(card: &Card, at: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    rest(
        card,
        At {
            name: at,
            list: None,
            told: false,
        },
        window,
        cx,
    );
}
fn rest(card: &Card, at: At, window: &mut Window, cx: &mut App) {
    if card.key().is_none() {
        return;
    }
    let layer = Layer::of(window, cx);
    layer.update(cx, |layer, cx| layer.rest(card, at, window, cx));
}
/// Opens the card of somebody who is named at `at`, to stay until a press elsewhere, or closes it again.
pub fn press(card: &Card, at: Bounds<Pixels>, keyboard: bool, window: &mut Window, cx: &mut App) {
    let at = At {
        name: at,
        list: None,
        told: false,
    };
    press_at(card, at, keyboard, window, cx);
}
fn press_at(card: &Card, at: At, keyboard: bool, window: &mut Window, cx: &mut App) {
    if card.key().is_none() {
        return;
    }
    let layer = Layer::of(window, cx);
    layer.update(cx, |layer, cx| layer.press(card, at, keyboard, window, cx));
}
/// The cards of the window, where one was opened in it before.
fn known_layer(window: &Window, cx: &App) -> Option<Entity<Layer>> {
    let layers = cx.try_global::<Layers>()?;
    let here = window.window_handle().window_id();
    layers.0.get(&here).cloned()
}
/// Closes all cards of the window, as before something else opens.
pub fn leave(window: &mut Window, cx: &mut App) {
    if let Some(layer) = known_layer(window, cx) {
        layer.update(cx, |layer, cx| layer.close(0, window, cx));
    }
}
/// Whether a card is open in the window.
pub fn is_open(window: &Window, cx: &App) -> bool {
    known_layer(window, cx).is_some_and(|layer| !layer.read(cx).open.is_empty())
}
/// Whether the pointer is on a card. What closes for a press elsewhere, as a list that is open, asks this first: a card
/// of somebody in it is a part of it.
pub fn is_on(window: &Window, cx: &App) -> bool {
    let at = window.mouse_position();
    known_layer(window, cx)
        .is_some_and(|layer| layer.read(cx).open.iter().any(|open| open.holds(at, cx)))
}
/// Where the cards of a window are drawn: once in it, over all else.
pub fn layer(window: &Window, cx: &mut App) -> Entity<Layer> {
    Layer::of(window, cx)
}

#[derive(Default)]
struct Layers(HashMap<WindowId, Entity<Layer>>);
impl Global for Layers {}

/// The cards that are open in one window: the first, and one of a name in it, and so on.
pub struct Layer {
    open: Vec<Open>,
    /// Whose card opens next, at which name, and when.
    next: Option<(Card, At, Task<()>)>,
    /// From which card on they close, and when.
    going: Option<(usize, Task<()>)>,
    /// What had the focus before a card took it.
    before: Option<FocusHandle>,
    _keys: Option<Subscription>,
}
struct Open {
    at: At,
    shown: Entity<Shown>,
    /// Where the card was drawn, and what opened beside it.
    card: Place,
    beside: Place,
    /// It was pressed for, or pressed on: the pointer may go anywhere.
    stays: bool,
    /// The name was drawn since the last look.
    there: Cell<bool>,
}
impl Open {
    fn holds(&self, at: Point<Pixels>, cx: &App) -> bool {
        let beside = self.shown.read(cx).beside().is_some();
        self.card.get().contains(&at) || beside && self.beside.get().contains(&at)
    }
}

impl Layer {
    fn of(window: &Window, cx: &mut App) -> Entity<Self> {
        let here = window.window_handle().window_id();
        if let Some(layer) = cx.default_global::<Layers>().0.get(&here) {
            return layer.clone();
        }
        let open: Vec<_> = cx.windows().iter().map(|one| one.window_id()).collect();
        let layer = cx.new(|_| Self {
            open: vec![],
            next: None,
            going: None,
            before: None,
            _keys: None,
        });
        let layers = &mut cx.default_global::<Layers>().0;
        layers.retain(|window, _| open.contains(window));
        layers.insert(here, layer.clone());
        layer
    }

    /// Whose card a name at `at` opens over: none, or the one the name stands in.
    fn depth(&self, at: At, cx: &App) -> usize {
        let holds = |open: &Open| open.holds(at.name.center(), cx);
        self.open.iter().rposition(holds).map_or(0, |at| at + 1)
    }
    fn is_shown(&self, depth: usize, card: &Card, at: At, cx: &App) -> bool {
        self.open.get(depth).is_some_and(|open| {
            // A list may have moved by a little since.
            open.shown.read(cx).is_of(card) && open.at.name.intersects(&at.name)
        })
    }

    /// Whose name was just drawn, and where: a list may name them too, at another place, and a new message moves all
    /// names by a little.
    fn is_there(&self, card: &Card, at: Bounds<Pixels>, cx: &App) {
        for open in &self.open {
            let apart = at.origin - open.at.name.origin;
            let near = apart.x.abs() < px(48.) && apart.y.abs() < px(240.);
            if near && !open.there.get() && open.shown.read(cx).is_of(card) {
                open.there.set(true);
            }
        }
    }
    /// The first card whose name was not drawn again, as after a page or a dialog gave its place to another.
    fn alone(&self) -> Option<usize> {
        let gone = |open: &Open| open.at.told && !open.there.replace(false);
        let gone: Vec<_> = self.open.iter().map(gone).collect();
        gone.into_iter().position(|gone| gone)
    }

    fn rest(&mut self, card: &Card, at: At, window: &Window, cx: &mut Context<Self>) {
        // A face stands in the row of whose it is: the larger of the two counts.
        if let Some((next, place, _)) = &mut self.next
            && next.key() == card.key()
            && place.name.intersects(&at.name)
        {
            if at.name.size.width > place.name.size.width {
                *place = at;
            }
            return;
        }
        let depth = self.depth(at, cx);
        if self.is_shown(depth, card, at, cx) {
            return;
        }
        let opens = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(OPENS).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some((card, at, task)) = this.next.take() else {
                    return;
                };
                // The task ends by itself: it is not dropped from within.
                task.detach();
                let rests = at.name.contains(&window.mouse_position());
                if rests && !this.open.get(depth).is_some_and(|open| open.stays) {
                    this.show(depth, &card, at, window, cx);
                }
            });
        });
        self.next = Some((card.clone(), at, opens));
    }

    fn press(
        &mut self,
        card: &Card,
        at: At,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.next = None;
        let depth = self.depth(at, cx);
        if self.is_shown(depth, card, at, cx) {
            let open = &mut self.open[depth];
            if std::mem::replace(&mut open.stays, true) {
                self.close(depth, window, cx);
            }
            return;
        }
        self.show(depth, card, at, window, cx);
        self.open[depth].stays = true;
        if keyboard {
            let focus = self.open[depth].shown.read(cx).focus.clone();
            if self.before.is_none() {
                self.before = window.focused(cx);
            }
            window.focus(&focus, cx);
        }
    }

    fn show(
        &mut self,
        depth: usize,
        card: &Card,
        at: At,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.going = None;
        self.open.truncate(depth);
        let shown = cx.new(|cx| Shown::new(card.clone(), window, cx));
        cx.observe(&shown, |_, _, cx| cx.notify()).detach();
        self.open.push(Open {
            at,
            shown,
            card: Place::default(),
            beside: Place::default(),
            stays: false,
            there: Cell::new(true),
        });
        if self._keys.is_none() {
            self._keys = Some(self.listen(window, cx));
        }
        cx.notify();
    }

    /// Escape closes the card before the dialog or the field under it hears of it.
    fn listen(&self, window: &Window, cx: &mut Context<Self>) -> Subscription {
        let (layer, here) = (cx.weak_entity(), window.window_handle().window_id());
        cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" || window.window_handle().window_id() != here {
                return;
            }
            let _ = layer.update(cx, |layer, cx| {
                let Some(last) = layer.open.last() else {
                    return;
                };
                cx.stop_propagation();
                if !last.shown.update(cx, Shown::back) {
                    layer.close(layer.open.len() - 1, window, cx);
                }
            });
        })
    }

    /// Closes the cards from this one on.
    fn close(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.next = None;
        if from >= self.open.len() {
            return;
        }
        let held = self.open[from..].iter().any(|open| {
            let focus = &open.shown.read(cx).focus;
            focus.contains_focused(window, cx)
        });
        self.open.truncate(from);
        self.going = None;
        if self.open.is_empty() {
            self._keys = None;
            if let Some(before) = self.before.take().filter(|_| held) {
                window.focus(&before, cx);
            }
        }
        cx.notify();
    }

    /// Follows the pointer: a card closes when it is neither on it nor on what opened from it, nor on its name.
    fn moved(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let keeps = |open: &Open| open.stays || open.at.name.contains(&at) || open.holds(at, cx);
        let kept = self.open.iter().rposition(keeps).map_or(0, |last| last + 1);
        if kept == self.open.len() {
            self.going = None;
            return;
        }
        if self.going.as_ref().is_some_and(|(from, _)| *from == kept) {
            return;
        }
        let closes = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(CLOSES).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some((from, task)) = this.going.take() else {
                    return;
                };
                // The task ends by itself: it is not dropped from within.
                task.detach();
                // The pointer may rest on somebody else by now, whose card still comes.
                let next = this.next.take();
                this.close(from, window, cx);
                this.next = next;
            });
        });
        self.going = Some((kept, closes));
    }

    /// A press on a card keeps it. One elsewhere closes all, unless it is on the name, which hears it itself.
    fn pressed(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.next = None;
        let on = self.open.iter().rposition(|open| open.holds(at, cx));
        let from = match on {
            Some(on) => {
                self.open[..=on]
                    .iter_mut()
                    .for_each(|open| open.stays = true);
                on + 1
            }
            None => 0,
        };
        if !self
            .open
            .get(from)
            .is_some_and(|open| open.at.name.contains(&at))
        {
            self.close(from, window, cx);
        }
    }

    /// Where what opens beside a card stands: at its right, else at its left, else in its place.
    fn beside(card: Bounds<Pixels>, high: Pixels, room: Size<Pixels>) -> Option<Point<Pixels>> {
        let (wide, apart) = (px(WIDE), px(APART));
        let (right, left) = (card.right() + apart, card.left() - wide - apart);
        let x = if right + wide <= room.width - apart {
            right
        } else if left >= apart {
            left
        } else {
            return None;
        };
        let lowest = room.height - high - apart;
        Some(point(x, card.top().min(lowest).max(apart)))
    }
}

impl Render for Layer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.open.is_empty() {
            return div().absolute();
        }
        let room = window.viewport_size();
        let layer = cx.weak_entity();
        let hears = canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                // Everything of the frame was laid out by now, in dialogs too.
                let gone = layer.read_with(cx, |layer, _| layer.alone());
                if let Ok(Some(from)) = gone {
                    let layer = layer.clone();
                    window.defer(cx, move |window, cx| {
                        let _ = layer.update(cx, |layer, cx| layer.close(from, window, cx));
                    });
                }
                let (moves, scrolls, presses) = (layer.clone(), layer.clone(), layer);
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ =
                            moves.update(cx, |layer, cx| layer.moved(event.position, window, cx));
                    }
                });
                // What is scrolled takes the name away from its card.
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    let _ = scrolls.update(cx, |layer, cx| {
                        let on = layer.open.iter().any(|open| open.holds(event.position, cx));
                        if phase == DispatchPhase::Capture && !on {
                            layer.close(0, window, cx);
                        }
                    });
                });
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = presses
                            .update(cx, |layer, cx| layer.pressed(event.position, window, cx));
                    }
                });
            },
        );
        let paint = cx.paint();
        // In the dark a shadow is not seen: a line and a lighter ground tell the card from what is under it.
        let (ground, edge) = if cx.global::<crate::Look>().dark {
            (paint.surface_tonal, Some(paint.divider_soft))
        } else {
            (paint.surface, None)
        };
        let mut drawn = vec![];
        for (depth, open) in self.open.iter().enumerate() {
            let known = open.card.get();
            let high = open.beside.get().size.height;
            let has = open.shown.read(cx).beside().is_some() && known.size.width > px(0.);
            let place = has.then(|| Self::beside(known, high, room)).flatten();
            let within = has && place.is_none();
            let (card, beside) = open
                .shown
                .update(cx, |shown, cx| shown.draw(within, window, cx));
            let frame = |name: &'static str, most: Pixels, kept: &Place, part: AnyElement| {
                div()
                    .relative()
                    .occlude()
                    .w(px(WIDE).min(room.width - px(2. * APART)))
                    .rounded(px(16.))
                    .when_some(edge, |card, edge| card.border_1().border_color(edge))
                    .bg(ground)
                    .text_color(paint.on_surface)
                    .shadow(crate::parts::lifted())
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .id((name, depth))
                            .max_h(most)
                            .overflow_y_scroll()
                            .child(part),
                    )
                    .child(self::keep(kept.clone(), cx.entity()))
            };
            let whole = room.height - px(2. * APART);
            let card = frame("card", whole, &open.card, card);
            // How high it is shows once it was drawn: until then it is not seen.
            let card = card.when(known.size.width == px(0.), |card| card.opacity(0.));
            let card = anchored()
                .position(open.at.place(known.size, room))
                .child(card);
            drawn.push(
                deferred(card)
                    .with_priority(OVER + 2 * depth)
                    .into_any_element(),
            );
            if let (Some(place), Some(beside)) = (place, beside) {
                let most = room.height - known.top().max(px(APART)) - px(APART);
                let beside = frame("beside", most, &open.beside, beside);
                let beside = anchored().position(place).child(beside);
                drawn.push(
                    deferred(beside)
                        .with_priority(OVER + 2 * depth + 1)
                        .into_any_element(),
                );
            }
        }
        div().absolute().child(hears).children(drawn)
    }
}

/// Keeps where a card stands, and draws again what stands beside it when that is another place.
fn keep(place: Place, layer: Entity<Layer>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if place.replace(bounds) != bounds {
                window.on_next_frame(move |_, cx| layer.update(cx, |_, cx| cx.notify()));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Whether the cards that are kept are of the workspace that is open.
fn hub(cx: &App) -> gpui::EntityId {
    let hub: Entity<Hub> = crate::Workspace::hub(cx);
    hub.entity_id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn a_card_stands_by_the_name() {
        let room = size(px(1200.), px(700.));
        let name = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(80.), px(20.)));
        let at = |x: f32, y: f32, high: f32| {
            let at = At {
                name: name(x, y),
                list: None,
                told: false,
            };
            at.place(size(px(WIDE), px(high)), room)
        };
        assert_eq!(at(100., 80., 300.), point(px(100.), px(104.)));
        assert_eq!(
            at(1100., 80., 300.),
            point(px(872.), px(104.)),
            "in the window"
        );
        assert_eq!(at(100., 500., 300.), point(px(100.), px(196.)), "over it");
        assert_eq!(at(100., 300., 500.), point(px(100.), px(192.)), "no room");
    }

    #[test]
    fn a_card_hides_nobody_in_an_open_list() {
        let room = size(px(1200.), px(700.));
        let at = |left: f32, top: f32| {
            let list = Bounds::new(point(px(left), px(200.)), size(px(300.), px(400.)));
            let name = Bounds::new(point(px(left + 8.), px(top)), size(px(284.), px(44.)));
            let at = At {
                name,
                list: Some(list),
                told: false,
            };
            at.place(size(px(WIDE), px(300.)), room)
        };
        assert_eq!(at(700., 260.), point(px(376.), px(260.)), "before it");
        assert_eq!(at(100., 260.), point(px(404.), px(260.)), "behind it");
        assert_eq!(at(700., 540.), point(px(376.), px(392.)), "in the window");
    }

    #[test]
    fn what_opens_beside_a_card_stays_in_the_window() {
        let room = size(px(1200.), px(700.));
        let card = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(WIDE), px(300.)));
        let at = |x: f32, y: f32, high: f32| Layer::beside(card(x, y), px(high), room);
        assert_eq!(at(100., 80., 200.), Some(point(px(428.), px(80.))));
        assert_eq!(
            at(800., 80., 200.),
            Some(point(px(472.), px(80.))),
            "at its left"
        );
        assert_eq!(
            at(100., 600., 200.),
            Some(point(px(428.), px(492.))),
            "not under the edge"
        );
        assert_eq!(at(100., 600., 900.), Some(point(px(428.), px(8.))));
        let narrow = size(px(640.), px(700.));
        assert_eq!(Layer::beside(card(160., 80.), px(200.), narrow), None);
    }
}
