//! A panel beside an app's content: the details of what is chosen at its right, or at its left the list out of which
//! the content was opened. It is as wide as the person draws it between a least and a most, and as it was after two
//! clicks on its edge. Its width is kept on this computer. Where there is no room for both, details stand in the
//! content's place until they are closed, and a list gives way to what was opened.

use crate::{
    Named, Paints, Words, Workspace, clear,
    edge::{GRIP, Limits, Moved, Side, edge},
    parts::{measured, row},
    sides::{self, Sides},
};
use gpui::{
    AnyElement, App, Context, Div, DragMoveEvent, IntoElement, Pixels, Window, div, prelude::*, px,
};

/// What a panel needs, and what is left to the content beside it.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub least: f32,
    /// Before anyone drew it.
    pub usual: f32,
    pub most: f32,
    /// The least the content is read in.
    pub content: f32,
}
impl Room {
    /// The details of one thing.
    pub const DETAILS: Self = Self {
        least: 300.,
        usual: 380.,
        most: 720.,
        content: 320.,
    };
    /// A list beside what was opened out of it.
    pub const LIST: Self = Self {
        least: 260.,
        usual: 340.,
        most: 560.,
        content: 420.,
    };
}

pub struct Pane {
    id: &'static str,
    /// On which side of its edge it stands.
    side: Side,
    needs: Room,
    drawn: Option<f32>,
    /// What both have. None before they were drawn once.
    room: Option<Pixels>,
}

/// The edge that is dragged, by whose it is.
struct Grip(&'static str);

impl Pane {
    /// `id` names the panel among all of the client.
    pub fn kept(id: &'static str, needs: Room, cx: &App) -> Self {
        Self {
            id,
            side: Side::After,
            needs,
            drawn: Workspace::of(cx).store.choice(&key(id)).flatten(),
            room: None,
        }
    }
    /// The panel stands at the left of the content.
    pub fn at_left(self) -> Self {
        Self {
            side: Side::Before,
            ..self
        }
    }
    /// Whether there is no room for the panel and the content.
    pub fn is_alone(&self) -> bool {
        self.take().is_none()
    }
    /// How wide the panel is where it stands beside the content.
    pub fn wide(&self) -> Option<Pixels> {
        self.take().map(|(wide, _)| wide)
    }
    /// The room that both have, once they were drawn.
    pub fn room(&self) -> Option<Pixels> {
        self.room
    }
    fn draw_to(&mut self, wide: Option<Pixels>, cx: &App) {
        self.drawn = wide.map(Into::into);
        self.keep(cx);
    }
    fn keep(&self, cx: &App) {
        Workspace::of(cx).store.choose(&key(self.id), &self.drawn);
    }

    /// How wide it is, and how wide it can be drawn. None where it has the room of both.
    fn take(&self) -> Option<(Pixels, Limits)> {
        let needs = self.needs;
        let most = self.room.map_or(px(needs.most), |room| {
            px(needs.most).min(room - px(needs.content))
        });
        let limits = Limits::new(needs.least, most);
        let wide = limits.hold(px(self.drawn.unwrap_or(needs.usual)));
        (most >= px(needs.least)).then_some((wide, limits))
    }

    /// The content, and the panel beside it where one is open.
    pub fn draw<V: 'static>(
        &self,
        of: fn(&mut V) -> &mut Pane,
        content: impl IntoElement,
        panel: Option<AnyElement>,
        cx: &mut Context<V>,
    ) -> Div {
        let (id, side, line) = (self.id, self.side, cx.paint().outline_variant);
        let limits = self.take();
        // The one of both that matters more has all the room.
        let panel = panel.filter(|_| limits.is_some() || side == Side::After);
        let alone = panel.is_some() && limits.is_none();
        let content = (!alone).then(|| div().flex_1().min_w_0().h_full().child(content));
        let edge = panel.as_ref().zip(limits).map(|(_, (wide, limits))| {
            let view = cx.entity();
            let moved = move |moved, _: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| {
                    let wide = match moved {
                        Moved::To(wide) => Some(wide),
                        Moved::Back => None,
                    };
                    of(view).draw_to(wide, cx);
                    cx.notify();
                });
            };
            let (label, ink) = (cx.text("ui.pane.width"), cx.paint().primary);
            let at = wide - px(GRIP / 2.);
            let edge = edge(id, label, (wide, limits, side), ink, Grip(id), moved, cx);
            match side {
                Side::Before => edge.starts_at(at),
                Side::After => edge.ends_at(at),
            }
            .named("pane-grip")
        });
        let panel = panel.map(|panel| {
            let place = div().h_full().child(panel);
            match limits {
                Some((wide, _)) => match side {
                    Side::Before => place.border_e_1(),
                    Side::After => place.relative().border_s_1().child(clear::side()),
                }
                .flex_none()
                .w(wide)
                .border_color(line),
                None => place.flex_1().min_w_0(),
            }
        });
        let (first, second) = match side {
            Side::Before => (panel, content),
            Side::After => (content, panel),
        };
        row()
            .relative()
            .size_full()
            .items_stretch()
            .child(measured(
                move |view: &mut V, room, cx| {
                    let pane = of(view);
                    if pane.room != Some(room.width) {
                        pane.room = Some(room.width);
                        cx.notify();
                    }
                },
                cx,
            ))
            .children(first)
            .children(second)
            .children(edge)
            .on_drag_move(cx.listener(move |view, drag: &DragMoveEvent<Grip>, _, cx| {
                let pane = of(view);
                let limits = pane.take().filter(|_| drag.drag(cx).0 == id);
                if let Some((_, limits)) = limits {
                    let at = drag.event.position.x;
                    let wide = match pane.side {
                        Side::Before => sides::after_start(at, drag.bounds),
                        Side::After => sides::before_end(at, drag.bounds),
                    };
                    pane.drawn = Some(limits.hold(wide).into());
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |view, grip: &Grip, _, cx| {
                if grip.0 == id {
                    of(view).keep(cx);
                }
            }))
    }
}
fn key(id: &str) -> String {
    format!("{id}.pane")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(drawn: Option<f32>, room: f32) -> Option<Pixels> {
        let pane = Pane {
            id: "",
            side: Side::After,
            needs: Room::DETAILS,
            drawn,
            room: Some(px(room)),
        };
        pane.take().map(|(wide, _)| wide)
    }

    #[test]
    fn a_panel_leaves_the_content_its_least() {
        assert_eq!(wide(None, 1200.), Some(px(380.)));
        assert_eq!(wide(Some(600.), 1200.), Some(px(600.)));
        assert_eq!(wide(Some(600.), 800.), Some(px(480.)));
        assert_eq!(wide(Some(100.), 1200.), Some(px(300.)));
        // Without room for both it stands alone.
        assert_eq!(wide(None, 600.), None);
    }
}
