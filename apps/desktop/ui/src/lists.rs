//! The lists of an app: its groups at the left, and beside what was opened out of them the list of the group that is
//! chosen. What is open stands at the right of both and is drawn by the shell (`apart::Alone`), which has the edge
//! between the two. The edge between the groups and the list is drawn here. Each is as wide as the person draws it
//! between a least and a most, two clicks on an edge take it back, and the groups can be put away. How they stand is
//! kept on this computer.
//!
//! An app has one of these, answers `Page::beside` with [`Lists::beside`], and draws itself with [`Lists::draw`]: the
//! whole content where nothing is open, and otherwise [`Lists::lines`] under a [`Lists::head`].

use crate::{
    Named, Paints, Words, Workspace,
    cut::cut,
    edge::{GRIP, Limits, Moved, Side, edge},
    parts::{column, heading, icon_button, main_head, row},
    pieces::finder,
    sides::{self, Sides},
    workspace::Neighbor,
};
use gpui::{
    AnyElement, App, Context, Div, DragMoveEvent, ElementId, Entity, IntoElement, KeyDownEvent,
    Pixels, Role, ScrollStrategy, SharedString, Stateful, UniformListScrollHandle, Window, div,
    prelude::*, px, uniform_list,
};
use gpui_component::{input::InputState, scroll::ScrollableElement};
use serde::{Deserialize, Serialize};

/// How narrow and how wide the groups and the list are drawn, and what they are at first.
const GROUPS: Limits = Limits {
    least: px(160.),
    most: px(320.),
};
const LIST: Limits = Limits {
    least: px(240.),
    most: px(520.),
};
const USUAL: (f32, f32) = (220., 300.);

/// How they stand, as it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    groups: f32,
    list: f32,
    /// The groups were put away.
    away: bool,
}
impl Default for Kept {
    fn default() -> Self {
        Self {
            groups: USUAL.0,
            list: USUAL.1,
            away: false,
        }
    }
}

/// How they stand beside what is open.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stands {
    /// None where they were put away, or have no room.
    groups: Option<Pixels>,
    list: Pixels,
    /// There is room for the groups.
    fits: bool,
}

pub struct Lists {
    id: &'static str,
    /// What the open one wants to be shown in before the groups have room as well.
    content: Pixels,
    kept: Kept,
    stands: Option<Stands>,
    /// How wide the person drew both together, as the shell said it last.
    drawn: Option<Pixels>,
    /// Without room beside the list the groups lie over it, until one is chosen.
    over: bool,
    scroll: UniformListScrollHandle,
}

/// The edge that is dragged, by whose it is.
struct Grip(&'static str);

impl Lists {
    /// `id` names the app, and `content` is what its content wants to be shown in before the groups have room as well.
    pub fn kept(id: &'static str, content: f32, cx: &App) -> Self {
        let kept = Workspace::of(cx).store.choice(&key(id));
        Self {
            id,
            content: px(content),
            kept: kept.unwrap_or_default(),
            stands: None,
            drawn: None,
            over: false,
            scroll: UniformListScrollHandle::new(),
        }
    }
    fn keep(&self, cx: &App) {
        Workspace::of(cx).store.choose(&key(self.id), &self.kept);
    }

    /// Whether something is open at their right.
    pub fn is_beside(&self) -> bool {
        self.stands.is_some()
    }
    /// What `Page::beside` answers: how wide both are together, and how wide they can be drawn.
    pub fn beside(&mut self, other: Option<&Neighbor>, cx: &App) -> Option<(Pixels, Limits)> {
        let Some(other) = other else {
            (self.stands, self.over) = (None, false);
            return None;
        };
        let before = self.stands.and_then(|stands| stands.groups);
        if self.stands.is_some() && self.drawn != other.drawn {
            // The edge at the right moves the list: the groups have one of their own.
            let list = other.drawn.map(|both| both - before.unwrap_or_default());
            self.kept.list = list.map_or(USUAL.1, |list| LIST.hold(list).into());
            self.keep(cx);
        }
        self.drawn = other.drawn;
        let (stands, limits) = self.kept.take(other.room, other.most, self.content);
        self.over &= !stands.fits;
        self.stands = Some(stands);
        Some((stands.groups.unwrap_or_default() + stands.list, limits))
    }

    /// One of the groups was chosen, whose list begins at its top.
    pub fn chose(&mut self) {
        self.over = false;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Brings a line of the list into sight: the one of what was opened.
    pub fn sees(&self, line: usize) {
        self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
    }

    /// The head of the list: the group that is chosen, and `acts` such as a new one.
    pub fn head<V: 'static>(
        &self,
        of: fn(&mut V) -> &mut Lists,
        title: impl Into<SharedString>,
        acts: impl IntoElement,
        cx: &mut Context<V>,
    ) -> Div {
        main_head(cx)
            .ps(px(10.))
            .pe(px(10.))
            .gap(px(6.))
            .children(self.turner(of, cx))
            .child(div().flex_1().min_w_0().child(heading(title)))
            .child(acts)
    }

    /// The lines of the list, as many as `count`: only those that are seen are drawn, each an [`item`]. The arrows go
    /// from one to the next.
    pub fn lines<V: 'static>(
        &self,
        count: usize,
        line: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) -> AnyElement + 'static,
        cx: &mut Context<V>,
    ) -> Div {
        let lines = cx.processor(move |view, range: std::ops::Range<usize>, window, cx| {
            range
                .map(|at| {
                    // A margin of its own means nothing to the list, which measures the first line for all of them.
                    div()
                        .w_full()
                        .h(px(ITEM))
                        .px(px(8.))
                        .child(line(view, at, window, cx))
                })
                .collect::<Vec<_>>()
        });
        let list = uniform_list("lines", count, lines)
            .track_scroll(&self.scroll)
            .size_full()
            .py(px(6.));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list)
            .vertical_scrollbar(&self.scroll)
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "down" => window.focus_next(cx),
                    "up" => window.focus_prev(cx),
                    _ => return,
                }
                cx.stop_propagation();
            })
    }

    /// The button that puts the groups away and brings them back.
    fn turner<V: 'static>(
        &self,
        of: fn(&mut V) -> &mut Lists,
        cx: &mut Context<V>,
    ) -> Option<AnyElement> {
        let stands = self.stands?;
        let (icon, label) = if stands.groups.is_some() {
            ("left_panel_close", "ui.lists.hide")
        } else {
            ("left_panel_open", "ui.lists.show")
        };
        let turn = icon_button("toggle-groups", icon, cx.text(label))
            .on_click(cx.listener(move |view, _, _, cx| {
                let lists = of(view);
                if stands.fits {
                    lists.kept.away = !lists.kept.away;
                    lists.keep(cx);
                } else {
                    lists.over = !lists.over;
                }
                cx.notify();
            }))
            .named("toggle-groups");
        Some(turn.into_any_element())
    }

    /// The groups, which `side` draws, and at their right the list or the whole content.
    pub fn draw<V: 'static>(
        &self,
        of: fn(&mut V) -> &mut Lists,
        side: impl FnOnce(&mut Context<V>) -> Div,
        content: impl IntoElement,
        cx: &mut Context<V>,
    ) -> Div {
        let paint = cx.paint();
        let id = self.id;
        let groups = match self.stands {
            Some(stands) => stands.groups,
            None => Some(GROUPS.hold(px(self.kept.groups))),
        };
        let mut side = Some(side);
        let shown = groups.and_then(|wide| Some(side.take()?(cx).w(wide)));
        let over = self.over && self.stands.is_some() && groups.is_none();
        let over = over.then(|| side.take()).flatten().map(|side| {
            side(cx)
                .w(px(self.kept.groups))
                .absolute()
                .top_0()
                .at_start()
                .bottom_0()
                .occlude()
                .border_e_1()
                .border_color(paint.outline_variant)
                .shadow_lg()
                .on_mouse_down_out(cx.listener(move |view, _, _, cx| {
                    of(view).over = false;
                    cx.notify();
                }))
        });
        let edge = groups.map(|wide| {
            self.grip(of, wide, cx)
                .starts_at(wide - px(GRIP / 2.))
                .named("groups-grip")
        });
        row()
            .relative()
            .size_full()
            .items_stretch()
            .children(shown)
            .child(div().flex_1().min_w_0().h_full().child(content))
            .children(edge)
            .children(over)
            .on_drag_move(cx.listener(move |view, drag: &DragMoveEvent<Grip>, _, cx| {
                if drag.drag(cx).0 == id {
                    let at = sides::after_start(drag.event.position.x, drag.bounds);
                    of(view).kept.groups = GROUPS.hold(at).into();
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |view, grip: &Grip, _, cx| {
                if grip.0 == id {
                    of(view).keep(cx);
                }
            }))
    }

    fn grip<V: 'static>(
        &self,
        of: fn(&mut V) -> &mut Lists,
        wide: Pixels,
        cx: &mut Context<V>,
    ) -> Stateful<Div> {
        let view = cx.entity();
        let moved = move |moved, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                let lists = of(view);
                lists.kept.groups = match moved {
                    Moved::To(wide) => wide.into(),
                    Moved::Back => USUAL.0,
                };
                lists.keep(cx);
                cx.notify();
            });
        };
        let drawn = (wide, GROUPS, Side::Before);
        let (label, ink) = (cx.text("ui.lists.groups"), cx.paint().primary);
        edge("groups-grip", label, drawn, ink, Grip(self.id), moved, cx)
    }
}

impl Kept {
    /// How they share what they may take: `most` of `room`. The groups are there where `content` has room as well.
    fn take(self, room: Pixels, most: Pixels, content: Pixels) -> (Stands, Limits) {
        let groups = GROUPS.hold(px(self.groups));
        let least = groups + LIST.least;
        let fits = most >= least && room - content >= least;
        let shown = (fits && !self.away).then_some(groups);
        let beside = shown.unwrap_or_default();
        let list = Limits {
            most: LIST.most.min(most - beside).max(LIST.least),
            ..LIST
        };
        let limits = Limits {
            least: beside + list.least,
            most: beside + list.most,
        };
        let stands = Stands {
            groups: shown,
            list: list.hold(px(self.list)),
            fits,
        };
        (stands, limits)
    }
}
fn key(id: &str) -> String {
    format!("{id}.lists")
}

/// A line of the list beside what is open: two lines of words after a sign. A click opens it at the right.
pub fn item(id: impl Into<ElementId>, open: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        // Its name: who calls this gives it.
        .role(Role::Button)
        .tab_index(0)
        .aria_selected(open)
        .relative()
        .w_full()
        .h(px(ITEM - 2.))
        .px(px(8.))
        .gap(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .map(|item| {
            if open {
                item.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            } else {
                item.hover(|item| item.bg(paint.state_hover))
            }
        })
        .focus_visible(|item| item.bg(paint.state_hover))
}
/// How high one is with the space under it.
const ITEM: f32 = 54.;

/// The two lines of words of an [`item`]: what it is, and what matters of it.
pub fn words(name: impl Into<SharedString>, lead: impl Into<SharedString>, cx: &App) -> Div {
    let title = div().line_height(px(20.)).font_weight(crate::MEDIUM);
    let lead = div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .child(cut(lead));
    column()
        .flex_1()
        .min_w_0()
        .child(title.truncate().child(cut(name)))
        .child(lead.truncate())
}

/// The field that searches in the list, under its head.
pub fn search(state: &Entity<InputState>, cx: &App) -> Div {
    div()
        .relative()
        .flex_none()
        .pt(px(10.))
        .pb(px(4.))
        .px(px(10.))
        .child(finder(state, cx).w_full())
        .named("search")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENT: Pixels = px(640.);

    fn take(kept: Kept, room: f32) -> (Option<Pixels>, Pixels, bool) {
        let (stands, limits) = kept.take(px(room), px(room - 440.), CONTENT);
        let both = stands.groups.unwrap_or_default() + stands.list;
        assert_eq!(limits.hold(both), both);
        (stands.groups, stands.list, stands.fits)
    }

    #[test]
    fn the_groups_are_there_where_the_content_has_room_as_well() {
        let kept = Kept::default();
        assert_eq!(take(kept, 1400.), (Some(px(220.)), px(300.), true));
        assert_eq!(take(kept, 1100.), (Some(px(220.)), px(300.), true));
        assert_eq!(take(kept, 1099.), (None, px(300.), false));
        assert_eq!(take(kept, 700.), (None, px(260.), false));
        let away = Kept { away: true, ..kept };
        assert_eq!(take(away, 1400.), (None, px(300.), true));
    }

    #[test]
    fn both_keep_between_their_least_and_their_most() {
        let kept = Kept {
            groups: 20.,
            list: 2000.,
            away: false,
        };
        assert_eq!(take(kept, 2400.), (Some(px(160.)), px(520.), true));
    }
}
