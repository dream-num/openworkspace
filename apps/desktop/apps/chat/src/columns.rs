//! The columns around the conversation: the groups and the list of the group that is chosen before it, and a thread or
//! one of its tools behind it. Each is as wide as one draws it between a least and a most, and as it was after two
//! clicks on its edge. The groups can be put away. How the columns stand is kept on this computer.

use crate::{Chat, menus::trigger, place::Group};
use gpui::{
    AnyElement, App, Context, Div, DragMoveEvent, IntoElement, ParentElement, Pixels, SharedString,
    Stateful, Styled, Window, div, prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    edge::{GRIP, Limits, Moved, Side, edge},
    parts::{column, empty, heading, icon_button, main_head, row},
    sides,
};
use serde::{Deserialize, Serialize};

/// Under which name the client keeps how the columns stand.
const KEPT: &str = "chat.columns";
/// The least a conversation can be read in.
pub const LEAST: Pixels = px(360.);
/// The least a thread or a tool of the conversation is read in, and the most it takes.
pub const PANE: f32 = 320.;
const WIDEST: Pixels = px(800.);

/// How the columns stand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    groups: f32,
    list: f32,
    /// None before anyone drew it: then it follows the room there is.
    pane: Option<f32>,
    /// The groups were put away.
    away: bool,
}
impl Default for Columns {
    fn default() -> Self {
        Self {
            groups: 200.,
            list: 340.,
            pane: None,
            away: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Groups,
    List,
    Pane,
}
/// How narrow and how wide the groups and the list can be drawn.
const GROUPS: Limits = Limits {
    least: px(160.),
    most: px(300.),
};
const LIST: Limits = Limits {
    least: px(280.),
    most: px(520.),
};

/// What the columns take of a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken {
    /// None where they were put away, or where there is no room for them.
    pub groups: Option<Pixels>,
    pub list: Pixels,
    /// How wide the list can be drawn there.
    pub limits: Limits,
    /// The room has space for the groups.
    pub fits: bool,
}
impl Columns {
    pub fn kept(cx: &App) -> Self {
        Workspace::of(cx).store.choice(KEPT).unwrap_or_default()
    }
    fn keep(self, cx: &App) {
        Workspace::of(cx).store.choose(KEPT, &self);
    }
    fn draw(&mut self, column: Column, wide: Pixels) {
        match column {
            Column::Groups => self.groups = wide.into(),
            Column::List => self.list = wide.into(),
            Column::Pane => self.pane = Some(wide.into()),
        }
    }
    fn draw_back(&mut self, column: Column) {
        let usual = Self::default();
        match column {
            Column::Groups => self.groups = usual.groups,
            Column::List => self.list = usual.list,
            Column::Pane => self.pane = usual.pane,
        }
    }
    /// How wide what stands beside the conversation is where both have `room`, and how wide it can be drawn there.
    pub fn pane(self, room: Pixels) -> (Pixels, Limits) {
        let limits = Limits::new(PANE, WIDEST.min(room - LEAST));
        let usual = (room * 0.43).clamp(px(PANE), px(400.));
        (limits.hold(self.pane.map_or(usual, px)), limits)
    }
    /// How the columns share `room` with what needs at least `rest` of it: the list gives way first, down to its least,
    /// and then the groups.
    pub fn take(self, room: Pixels, rest: Pixels) -> Taken {
        let groups = GROUPS.hold(px(self.groups));
        let fits = room >= groups + LIST.least + rest;
        let shown = (fits && !self.away).then_some(groups);
        let left = room - shown.unwrap_or_default() - rest;
        let limits = Limits {
            most: LIST.most.min(left).max(LIST.least),
            ..LIST
        };
        Taken {
            groups: shown,
            list: limits.hold(px(self.list)),
            limits,
            fits,
        }
    }
}

/// The edge of a column that is drawn.
struct Grip(Column);

impl Chat {
    /// Puts the groups away, or brings them back. Where there is no room for them they lie over the list until one is
    /// chosen.
    fn turn_groups(&mut self, fits: bool, cx: &mut Context<Self>) {
        if fits {
            self.columns.away = !self.columns.away;
            self.columns.keep(cx);
        } else {
            self.over = !self.over;
        }
        cx.notify();
    }

    fn grip(&self, column: Column, cx: &mut Context<Self>) -> Stateful<Div> {
        let (name, label) = match column {
            Column::Groups => ("groups-grip", "chat.columns.groups"),
            Column::List => ("list-grip", "chat.columns.list"),
            Column::Pane => ("pane-grip", "chat.columns.pane"),
        };
        let taken = self.taken;
        let drawn = match column {
            Column::Groups => (taken.groups.unwrap_or_default(), GROUPS, Side::Before),
            Column::List => (taken.list, taken.limits, Side::Before),
            Column::Pane => (self.aside.0, self.aside.1, Side::After),
        };
        let chat = cx.entity();
        let moved = move |moved, _: &mut Window, cx: &mut App| {
            chat.update(cx, |this, cx| {
                match moved {
                    Moved::To(wide) => this.columns.draw(column, wide),
                    Moved::Back => this.columns.draw_back(column),
                }
                this.columns.keep(cx);
                cx.notify();
            });
        };
        let ink = cx.paint().primary;
        edge(name, cx.text(label), drawn, ink, Grip(column), moved, cx)
    }
    /// The edge of what stands beside the conversation, which it is drawn wider by.
    pub fn pane_grip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let grip = self.grip(Column::Pane, cx);
        grip.starts_at(px(-GRIP / 2.)).named("pane-grip")
    }
    /// Hears over the whole of Chat how a column is drawn wider.
    pub fn with_grips(whole: Div, cx: &mut Context<Self>) -> Div {
        whole
            .on_drag_move(cx.listener(|this, drag: &DragMoveEvent<Grip>, _, cx| {
                let (at, column) = (drag.event.position.x, drag.drag(cx).0);
                let before = sides::after_start(at, drag.bounds);
                let wide = match column {
                    Column::Groups => GROUPS.hold(before),
                    Column::List => {
                        let groups = this.taken.groups.unwrap_or_default();
                        this.taken.limits.hold(before - groups)
                    }
                    Column::Pane => this.aside.1.hold(sides::before_end(at, drag.bounds)),
                };
                this.columns.draw(column, wide);
                cx.notify();
            }))
            .on_drop(cx.listener(|this, _: &Grip, _, cx| this.columns.keep(cx)))
    }

    /// The groups and the list, before `rest`.
    pub fn beside_lists(
        &self,
        rest: impl IntoElement,
        taken: Taken,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let groups = taken.groups.map(|wide| self.side(cx).w(wide));
        let from = taken.groups.unwrap_or_default();
        let list = div()
            .w(taken.list)
            .flex_none()
            .h_full()
            .bg(paint.surface)
            .border_e_1()
            .border_color(paint.outline_variant)
            .child(self.list(taken, cx));
        let over = (self.over && taken.groups.is_none()).then(|| {
            self.side(cx)
                .w(px(self.columns.groups))
                .absolute()
                .top_0()
                .at_start()
                .bottom_0()
                .occlude()
                .border_e_1()
                .border_color(paint.outline_variant)
                .shadow_lg()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.over = false;
                    cx.notify();
                }))
        });
        let place =
            |grip: Stateful<Div>, at: Pixels, name| grip.starts_at(at - px(GRIP / 2.)).named(name);
        let edges = taken
            .groups
            .map(|wide| place(self.grip(Column::Groups, cx), wide, "groups-grip"));
        let edge = place(self.grip(Column::List, cx), from + taken.list, "list-grip");
        row()
            .relative()
            .items_start()
            .size_full()
            .children(groups)
            .child(list)
            .child(rest)
            .children(edges)
            .child(edge)
            .children(over)
            .into_any_element()
    }

    /// The list of the group that is chosen, under its name.
    fn list(&self, taken: Taken, cx: &mut Context<Self>) -> AnyElement {
        let passing = matches!(self.group, Group::Search | Group::Browse);
        let lead = if passing {
            icon_button("leave-list", "arrow_back", cx.text("ui.back"))
                .on_click(cx.listener(|this, _, window, cx| {
                    let to = this.from.clone();
                    this.turn_to(to, window, cx);
                }))
                .named("leave-list")
        } else {
            let away = taken.groups.is_none();
            let (icon, label) = if away {
                ("left_panel_open", "chat.sections.show")
            } else {
                ("left_panel_close", "chat.sections.hide")
            };
            let fits = taken.fits;
            icon_button("toggle-groups", icon, cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| this.turn_groups(fits, cx)))
                .named("toggle-groups")
        };
        let search = (self.group != Group::Search).then(|| {
            icon_button("search-chat", "search", cx.text("chat.search"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.turn_to(Group::Search, window, cx);
                }))
                .named("go search")
        });
        // They have their place above the groups while those are there.
        let settings = taken.groups.is_none().then(|| {
            let settings = cx.text("chat.settings.title");
            icon_button("chat-settings", "settings", settings)
                .on_click(cx.listener(|this, _, window, cx| this.settings(window, cx)))
                .named("chat-settings")
        });
        let (measure, at) = trigger();
        let new = icon_button("new-chat", "add_comment", cx.text("chat.newChat"))
            .child(measure)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.new_menu(at(), window, cx);
            }))
            .named("new-chat");
        let absent = self.book.read(cx).absent;
        let head = main_head(cx)
            .ps(px(10.))
            .pe(px(10.))
            .gap(px(4.))
            .child(lead)
            .child(heading(self.group_name(&self.group, cx)).flex_1())
            .when(!absent, |head| head.children(search))
            .children(settings)
            .when(!absent, |head| head.child(new));
        let body = match &self.group {
            Group::Apps => self.apps(cx),
            _ if absent => {
                let (title, lead) = ("chat.notSetUp", "chat.notSetUpHint");
                let words = empty("comment", cx.text(title), Some(cx.text(lead)), cx);
                words.named("not-set-up").into_any_element()
            }
            Group::Home | Group::Section(_) => self.home.clone().into_any_element(),
            _ => {
                let found = self.found.clone();
                div().size_full().children(found).into_any_element()
            }
        };
        column()
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().w_full().child(body))
            .into_any_element()
    }

    /// What a group is called.
    pub fn group_name(&self, group: &Group, cx: &App) -> SharedString {
        let known = match group {
            Group::Home => "chat.home",
            Group::Mentions => "chat.mentions",
            Group::Starred => "chat.starred",
            Group::Apps => "chat.apps",
            Group::Browse => "chat.browseSpaces",
            Group::Search => "chat.search",
            Group::Section(id) if id == "direct" => "chat.directMessages",
            Group::Section(id) if id == "spaces" => "chat.spaces",
            Group::Section(id) => {
                let own = &self.book.read(cx).sections;
                let own = own.iter().find(|section| section.id == *id);
                return own.map(|own| own.name.clone()).unwrap_or_default().into();
            }
        };
        cx.text(known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(groups: Option<f32>, list: f32, fits: bool) -> (Option<Pixels>, Pixels, bool) {
        (groups.map(px), px(list), fits)
    }
    fn take(columns: Columns, room: f32) -> (Option<Pixels>, Pixels, bool) {
        let taken = columns.take(px(room), LEAST);
        (taken.groups, taken.list, taken.fits)
    }

    #[test]
    fn the_list_gives_way_before_the_groups() {
        let columns = Columns::default();
        assert_eq!(take(columns, 1200.), taken(Some(200.), 340., true));
        assert_eq!(take(columns, 870.), taken(Some(200.), 310., true));
        assert_eq!(take(columns, 840.), taken(Some(200.), 280., true));
        assert_eq!(take(columns, 839.), taken(None, 340., false));
        assert_eq!(take(columns, 660.), taken(None, 300., false));
        assert_eq!(take(columns, 600.), taken(None, 280., false));
    }

    #[test]
    fn a_column_keeps_between_its_least_and_its_most() {
        let columns = Columns {
            groups: 20.,
            list: 2000.,
            ..Columns::default()
        };
        assert_eq!(take(columns, 2000.), taken(Some(160.), 520., true));
        let away = Columns {
            away: true,
            ..columns
        };
        assert_eq!(take(away, 2000.), taken(None, 520., true));
    }

    #[test]
    fn the_conversation_keeps_its_least_beside_a_panel() {
        let mut columns = Columns::default();
        assert_eq!(columns.pane(px(800.)).0, px(344.));
        assert_eq!(columns.pane(px(2000.)).0, px(400.));
        columns.draw(Column::Pane, px(700.));
        assert_eq!(columns.pane(px(2000.)).0, px(700.));
        // In a smaller window it gives way, and comes back with the room.
        assert_eq!(columns.pane(px(900.)).0, px(540.));
        assert_eq!(columns.pane(px(500.)).0, px(PANE));
        columns.draw_back(Column::Pane);
        assert_eq!(columns.pane(px(2000.)).0, px(400.));
    }
}
