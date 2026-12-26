//! The columns before the conversation: the groups, and the list of the group that is chosen. Each is as wide as one
//! draws it between a least and a most, and as it was after two clicks on its edge. The groups can be put away. How the
//! columns stand is kept on this computer.

use crate::{Chat, place::Group};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, DragMoveEvent, EmptyView, IntoElement,
    ParentElement, Pixels, SharedString, Styled, div, prelude::*, px,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Paints, Words, Workspace,
    parts::{column, empty, heading, icon_button, main_head, row},
};
use serde::{Deserialize, Serialize};

/// Under which name the client keeps how the columns stand.
const KEPT: &str = "chat.columns";
/// The least a conversation can be read in.
pub const LEAST: Pixels = px(360.);
/// How wide the edge of a column is where one takes it.
const GRIP: f32 = 8.;

/// How the columns stand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    groups: f32,
    list: f32,
    /// The groups were put away.
    away: bool,
}
impl Default for Columns {
    fn default() -> Self {
        Self {
            groups: Column::Groups.usual(),
            list: Column::List.usual(),
            away: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Groups,
    List,
}
impl Column {
    fn usual(self) -> f32 {
        match self {
            Self::Groups => 200.,
            Self::List => 340.,
        }
    }
    /// The least and the most it can be drawn to.
    fn bounds(self) -> (f32, f32) {
        match self {
            Self::Groups => (160., 300.),
            Self::List => (280., 520.),
        }
    }
    fn within(self, wide: f32) -> f32 {
        let (least, most) = self.bounds();
        wide.clamp(least, most)
    }
}

/// What the columns take of a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken {
    /// None where they were put away, or where there is no room for them.
    pub groups: Option<Pixels>,
    pub list: Pixels,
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
    fn wide(&mut self, column: Column) -> &mut f32 {
        match column {
            Column::Groups => &mut self.groups,
            Column::List => &mut self.list,
        }
    }
    /// How the columns share `room` with what needs at least `rest` of it: the list gives way first, down to its least,
    /// and then the groups.
    pub fn take(self, room: Pixels, rest: Pixels) -> Taken {
        let groups = px(Column::Groups.within(self.groups));
        let list = px(Column::List.within(self.list));
        let least = px(Column::List.bounds().0);
        let fits = room >= groups + least + rest;
        let shown = (fits && !self.away).then_some(groups);
        let left = room - shown.unwrap_or_default() - rest;
        Taken {
            groups: shown,
            list: list.min(left).max(least),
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

    fn grip(&self, column: Column, at: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let hint = cx.text("chat.sections.resize");
        let name = match column {
            Column::Groups => "groups-grip",
            Column::List => "list-grip",
        };
        div()
            .id(name)
            .absolute()
            .top_0()
            .bottom_0()
            .left(at - px(GRIP / 2.))
            .w(px(GRIP))
            .cursor_col_resize()
            .hover(|grip| grip.bg(paint.primary.opacity(0.4)))
            .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
            .on_drag(Grip(column), |_, _, _, cx| cx.new(|_| EmptyView))
            .on_click(cx.listener(move |this, click: &ClickEvent, _, cx| {
                if click.click_count() == 2 {
                    *this.columns.wide(column) = column.usual();
                }
                this.columns.keep(cx);
                cx.notify();
            }))
            .named(name)
            .into_any_element()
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
            .border_r_1()
            .border_color(paint.outline_variant)
            .child(self.list(taken, cx));
        let over = (self.over && taken.groups.is_none()).then(|| {
            self.side(cx)
                .w(px(self.columns.groups))
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .occlude()
                .border_r_1()
                .border_color(paint.outline_variant)
                .shadow_lg()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.over = false;
                    cx.notify();
                }))
        });
        let drawn = |this: &mut Self, drag: &DragMoveEvent<Grip>, cx: &mut Context<Self>| {
            let column = drag.drag(cx).0;
            let mut at = drag.event.position.x - drag.bounds.left();
            if column == Column::List {
                at -= this.taken.groups.unwrap_or_default();
            }
            *this.columns.wide(column) = column.within(at.into());
            cx.notify();
        };
        let edges = taken.groups.map(|wide| self.grip(Column::Groups, wide, cx));
        let edge = self.grip(Column::List, from + taken.list, cx);
        row()
            .relative()
            .items_start()
            .size_full()
            .on_drag_move(
                cx.listener(move |this, drag: &DragMoveEvent<Grip>, _, cx| drawn(this, drag, cx)),
            )
            .on_drop(cx.listener(|this, _: &Grip, _, cx| this.columns.keep(cx)))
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
        let new = icon_button("new-chat", "add_comment", cx.text("chat.newChat"))
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                this.new_menu(event.position(), window, cx);
            }))
            .named("new-chat");
        let absent = self.book.read(cx).absent;
        let head = main_head(cx)
            .pl(px(10.))
            .pr(px(10.))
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

    fn taken(groups: Option<f32>, list: f32, fits: bool) -> Taken {
        Taken {
            groups: groups.map(px),
            list: px(list),
            fits,
        }
    }

    #[test]
    fn the_list_gives_way_before_the_groups() {
        let columns = Columns::default();
        assert_eq!(
            columns.take(px(1200.), LEAST),
            taken(Some(200.), 340., true)
        );
        assert_eq!(columns.take(px(870.), LEAST), taken(Some(200.), 310., true));
        assert_eq!(columns.take(px(840.), LEAST), taken(Some(200.), 280., true));
        assert_eq!(columns.take(px(839.), LEAST), taken(None, 340., false));
        assert_eq!(columns.take(px(660.), LEAST), taken(None, 300., false));
        assert_eq!(columns.take(px(600.), LEAST), taken(None, 280., false));
    }

    #[test]
    fn a_column_keeps_between_its_least_and_its_most() {
        let columns = Columns {
            groups: 20.,
            list: 2000.,
            away: false,
        };
        assert_eq!(
            columns.take(px(2000.), LEAST),
            taken(Some(160.), 520., true)
        );
        let away = Columns {
            away: true,
            ..columns
        };
        assert_eq!(away.take(px(2000.), LEAST), taken(None, 520., true));
    }
}
