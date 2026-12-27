//! What the widgets of the Workbench's desk are made of (decision 0141). An app says its widgets when it starts, and draws
//! them; the desk owns what is around each: its place, its size, its card, its menu and its handles. The server says
//! which there are, for whom, and in which sizes. The page's side of it is `platform/client-core/src/desk.tsx` and
//! `widget-kit.tsx`.
//!
//! A widget reads its own data as its person, follows its own events, and shows its own waiting, empty and failed
//! states. Every measure in it is a [`u`], and never `px`: the desk's dialogs show whole desks smaller, and what is
//! drawn in `u` becomes smaller with them.

mod figure;
mod grid;
mod kit;
mod pretty;
mod rings;
mod tint;
mod write;

pub use crate::parts::shade;
pub use figure::{figure, figure_beside};
pub use grid::{
    Grid, Put, Spot, Step, moved, order_at, place, place_all, reordered, resized, step,
};
pub use kit::{
    Act, Actions, act, body, card, check, does, edge, empty, ground, head, icon_act, kicker, line,
    note, problem, round, says, text, title, waits,
};
pub use rings::{rings, rings_apart};
pub use tint::{Tints, mixed, shaded, turned};
pub use write::{Write, Wrote};

use crate::look::hsla;
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Element, ElementId, Entity, EntityId,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, Pixels, Rems, Render,
    SharedString, Window, px, rems,
};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, PoisonError};

/// A measure of the page, in its pixels.
pub fn u(pixels: f32) -> Rems {
    rems(pixels / 16.)
}

/// The sizes a widget can offer, smallest first, as the server names them.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    /// One place of the grid.
    Icon,
    /// Two by two.
    Small,
    /// Four by two.
    Medium,
    /// Four by four.
    Large,
    /// Six by four, and four by six where there are only four columns.
    Xlarge,
}

/// Where a widget is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub size: Size,
    /// Six, or four where the page is narrow.
    pub columns: usize,
    /// The small square places of a very narrow page: less room around, and smaller words.
    pub compact: bool,
    /// In the dialogs it is shown with made-up content, as on the page. It asks for nothing and does nothing.
    pub sample: bool,
    /// How large the card is, in `u`.
    pub width: f32,
    pub height: f32,
    /// The color of its app.
    pub color: Hsla,
}
impl Frame {
    /// The room inside of the card.
    pub fn room(&self) -> (f32, f32) {
        let (x, y) = self.pad();
        (self.width - 2. * x, self.height - 2. * y)
    }
    /// How far the content is from the edge of the card, at the sides and above and below.
    pub fn pad(&self) -> (f32, f32) {
        if self.compact { (14., 13.) } else { (20., 18.) }
    }
    pub fn tints(&self, cx: &App) -> Tints {
        Tints {
            sample: self.sample,
            ..Tints::plain(self.color, cx)
        }
    }
    /// For the one thing that waits or is under way: the app's color is the card.
    pub fn solid(&self, cx: &App) -> Tints {
        Tints {
            sample: self.sample,
            ..Tints::solid(self.color, cx)
        }
    }
}

/// A widget, as a view of its app.
pub trait Tile: Render + Sized {
    fn new(frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> Self;
    /// It has another size, or the desk another width. It keeps what it has read.
    fn frame(&mut self, frame: Frame, window: &mut Window, cx: &mut Context<Self>);
    /// Nothing to show, and nothing to do here either: the next widget takes the place, except while the desk is
    /// arranged.
    fn is_empty(&self) -> bool {
        false
    }
    /// One short sentence for the top of the desk. The first widget that has one says it.
    fn headline(&self, _: &App) -> Option<SharedString> {
        None
    }
    /// The person comes back to a desk that was left for two minutes or more: read again.
    fn back(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

/// A widget as the desk holds it.
pub trait Laid {
    fn view(&self) -> AnyView;
    fn id(&self) -> EntityId;
    fn frame(&self, frame: Frame, window: &mut Window, cx: &mut App);
    fn is_empty(&self, cx: &App) -> bool;
    fn headline(&self, cx: &App) -> Option<SharedString>;
    fn back(&self, window: &mut Window, cx: &mut App);
    /// Calls `then` whenever the widget changed.
    fn watch(&self, then: Box<dyn Fn(&mut App)>, cx: &mut App) -> gpui::Subscription;
}
impl<T: Tile> Laid for Entity<T> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn id(&self) -> EntityId {
        self.entity_id()
    }
    fn frame(&self, frame: Frame, window: &mut Window, cx: &mut App) {
        self.update(cx, |tile, cx| {
            tile.frame(frame, window, cx);
            cx.notify();
        });
    }
    fn is_empty(&self, cx: &App) -> bool {
        self.read(cx).is_empty()
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        self.read(cx).headline(cx)
    }
    fn back(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |tile, cx| tile.back(window, cx));
    }
    fn watch(&self, then: Box<dyn Fn(&mut App)>, cx: &mut App) -> gpui::Subscription {
        cx.observe(self, move |_, cx| then(cx))
    }
}

/// A widget of an app.
#[derive(Clone, Copy)]
pub struct Widget {
    /// `<module>.<name>`, as the server declares it: `calendar.agenda`.
    pub id: &'static str,
    /// The app of the page it belongs to, which has to be on.
    pub app: &'static str,
    /// The page's icon for it: its own, or that of its app as the page draws it among words.
    pub icon: &'static str,
    /// The color of the page's manifest, `0x1967d2ff`.
    pub color: u32,
    /// The text ids of its name and of what it shows.
    pub label: &'static str,
    pub about: &'static str,
    pub view: fn(Frame, &mut Window, &mut App) -> Box<dyn Laid>,
}
impl Widget {
    pub fn color(&self) -> Hsla {
        hsla(self.color)
    }
}
static WIDGETS: Mutex<Vec<Widget>> = Mutex::new(vec![]);

/// Offers widgets to the desk. An app does it once, in its `entry`.
pub fn offer(widgets: &[Widget]) {
    let mut all = WIDGETS.lock().unwrap_or_else(PoisonError::into_inner);
    for widget in widgets {
        if all.iter().all(|known| known.id != widget.id) {
            all.push(*widget);
        }
    }
}
/// The widget the client draws for one of the server's.
pub fn widget(id: &str) -> Option<Widget> {
    let all = WIDGETS.lock().unwrap_or_else(PoisonError::into_inner);
    all.iter().find(|widget| widget.id == id).copied()
}

/// `Widget::view` for a view that is a [`Tile`].
#[macro_export]
macro_rules! tile {
    ($tile:ty) => {
        |frame, window, cx| {
            Box::new(gpui::AppContext::new(cx, |cx| {
                <$tile as $crate::desk::Tile>::new(frame, window, cx)
            }))
        }
    };
}

/// Shows what is in it at another size: everything in it that is measured in [`u`] is that much smaller.
pub struct Scaled {
    scale: f32,
    child: AnyElement,
}
pub fn scaled(scale: f32, child: impl IntoElement) -> Scaled {
    Scaled {
        scale,
        child: child.into_any_element(),
    }
}
impl Scaled {
    fn within<R>(
        &mut self,
        window: &mut Window,
        then: impl FnOnce(&mut AnyElement, &mut Window) -> R,
    ) -> R {
        let size = px(16. * self.scale);
        window.with_rem_size(Some(size), |window| then(&mut self.child, window))
    }
}
impl Element for Scaled {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            self.within(window, |child, window| child.request_layout(window, cx)),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.within(window, |child, window| child.prepaint(window, cx));
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.within(window, |child, window| child.paint(window, cx));
    }
}
