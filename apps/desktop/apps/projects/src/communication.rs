//! What was said about the project: passages quoted from chats, letters and comments, and the chats and meetings that
//! belong to it.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, menu::DropdownMenu};
use ows_api::projects::{
    project_advisor_list::Anchor,
    project_get::{Binding, Project},
};
use ows_ui::{
    Named, Paints, Route, Sides, Words,
    cut::cut,
    open,
    parts::{
        Pressed, Worded, bare, column, glyph, icon_button, measured, menu_item, quiet, row,
        small_button, symbol, waiting_rows,
    },
};

use crate::{
    bits::{again, counted, section_head, small, told, tool, when, whose},
    brief::Brief,
    goal::{Goal, Record, name_of},
    link,
    sources::{Kind, Row, ms},
    threads::Threads,
};

pub struct Communication {
    goal: Entity<Goal>,
    brief: Entity<Brief>,
    threads: Entity<Threads>,
    /// Whether the rooms are unfolded where they stand above what was said.
    shows_rooms: bool,
    /// How wide the section is, as it was drawn last.
    room: f32,
    _heard: Subscription,
}

/// Where a quoted passage stands.
pub fn origin(source: &Anchor) -> Option<Route> {
    let (at, id) = (&source.anchor, source.resource.id.as_str());
    match at.kind.as_str() {
        "message" => {
            let room = at.conversation.as_deref()?;
            Some(match &at.thread {
                Some(thread) => Route::of(["chat", "c", room, "t", thread.as_str(), "m", id]),
                None => Route::of(["chat", "c", room, "m", id]),
            })
        }
        "mailPart" => {
            let mut route = Route::of(["mail", "message", at.message_id.as_deref()?]);
            if let Some(mailbox) = &at.mailbox_id {
                route = route.with("mailbox", mailbox);
            }
            let part = at.mime_part.clone().unwrap_or_default();
            let offset = at.start_offset.unwrap_or(0).max(0).to_string();
            Some(route.with("part", part).with("offset", offset))
        }
        "comment" => {
            let mut route = Route::of(["file", id]).with("anchorKind", "comment");
            let named = [
                ("subUnit", &at.sub_unit_id),
                ("thread", &at.thread_id),
                ("comment", &at.comment_id),
            ];
            for (name, value) in named {
                if let Some(value) = value {
                    route = route.with(name, value);
                }
            }
            Some(route)
        }
        _ => None,
    }
}

impl Communication {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&goal, |_, _, cx| cx.notify());
        Self {
            brief: cx.new(|cx| Brief::of_talks(goal.clone(), cx)),
            threads: cx.new(|cx| Threads::new(goal.clone(), window, cx)),
            goal,
            shows_rooms: false,
            room: 0.,
            _heard: heard,
        }
    }
    /// What else can be done with something that is linked.
    fn more(&self, binding: &Binding, name: &str, cx: &App) -> AnyElement {
        let label = cx.text_with(
            "projects.communication.actions",
            &[("title", name.to_owned().into())],
        );
        let id = SharedString::from(format!("more {}", binding.id));
        let words = cx.text_with(
            "projects.panel.unlinkItem",
            &[("title", name.to_owned().into())],
        );
        let (goal, binding) = (self.goal.clone(), binding.clone());
        let named = format!("unlink {name}");
        let menu = icon_button(id, "more_vert", label).dropdown_menu(move |menu, _, cx| {
            let (goal, binding) = (goal.clone(), binding.clone());
            let is_busy = goal.read(cx).busy;
            let unlink = menu_item(named.clone(), "", words.clone())
                .disabled(is_busy)
                .on_click(move |_, window, cx| {
                    goal.update(cx, |goal, cx| goal.unlink(&binding, window, cx));
                });
            menu.item(unlink)
        });
        let menu = div()
            .relative()
            .flex_none()
            .child(menu)
            .named(format!("more {name}"));
        menu.into_any_element()
    }
    fn draw_quote(
        &self,
        goal: &Project,
        (at, binding): (usize, &Binding),
        edits: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let paint = cx.paint();
        let source = binding.communication.as_ref()?;
        let kind = source.anchor.kind.as_str();
        let icon = match kind {
            "message" | "comment" => "chat",
            "mailPart" => "mail",
            _ => return None,
        };
        let who = goal.person(&binding.added_by).map(name_of);
        let who = who.unwrap_or_else(|| cx.text("projects.summary.member").to_string());
        let quote = source.anchor.quote.as_ref();
        let quote = quote.map(|quote| quote.exact.clone()).unwrap_or_default();
        let when = ms(&binding.added_at)
            .map(|at| when(at, cx))
            .unwrap_or_default();
        let title = cx.text(&format!("projects.communication.kind.{kind}"));
        let who = whose(
            SharedString::from(format!("by {}", binding.id)),
            (&binding.added_by, &who),
            None,
            20.,
            cx,
        );
        let by = told(who, "projects.communication.addedBy", &[], cx)
            .text_size(px(13.))
            .text_color(paint.on_surface_variant);
        let is_narrow = self.is_narrow();
        let see = match origin(source) {
            Some(to) => {
                let id = SharedString::from(format!("origin {}", binding.id));
                let button = bare(small_button(id), cx)
                    .when(is_narrow, |button| button.ms(px(-10.)))
                    .worded(cx.text("projects.communication.open"))
                    .child(glyph("open_in_new").size(px(16.)))
                    .on_click(move |_, window, cx| open(to.clone(), window, cx));
                button.named(format!("origin {quote}")).into_any_element()
            }
            None => quiet(cx.text("projects.panel.unavailable"), cx).into_any_element(),
        };
        let menu = edits.then(|| self.more(binding, &title, cx));
        let about = row()
            .flex_wrap()
            .gap_x(px(12.))
            .gap_y(px(4.))
            .child(div().font_weight(FontWeight::SEMIBOLD).says(title))
            .child(by)
            .child(small(when, false, cx));
        let words = div()
            .mt(px(8.))
            .ps(px(10.))
            .border_s(px(3.))
            .border_color(paint.outline_variant)
            .line_height(px(22.))
            .says(quote);
        let said = column().flex_1().min_w_0().child(about).child(words);
        let line = row().items_start().gap(px(12.)).py(px(16.));
        let line = if is_narrow {
            // What leads to the passage goes below it.
            let below = row().child(see);
            line.py(px(10.))
                .child(said.gap(px(4.)).child(below))
                .children(menu)
        } else {
            let sign = div()
                .flex()
                .flex_none()
                .size(px(34.))
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .bg(paint.surface_tonal)
                .text_color(paint.primary)
                .child(symbol(icon).size(px(18.)));
            line.child(sign)
                .child(said)
                .child(row().flex_none().child(see).children(menu))
        };
        let line = line.when(at > 0, |line| {
            line.border_t_1().border_color(paint.outline_variant)
        });
        Some(line.into_any_element())
    }
    fn draw_room(&self, at: usize, one: &Row, edits: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let label = cx.text(&format!("projects.panel.kind.{}", one.kind.id()));
        let title = match &one.item {
            Some(item) if !item.title.is_empty() => item.title.clone(),
            _ => label.to_string(),
        };
        let about = match &one.item {
            Some(item) => {
                let start = item.start.map(|at| small(when(at, cx), false, cx));
                column()
                    .child(div().truncate().child(cut(title.clone())))
                    .children(start)
            }
            None => column().child(quiet(cx.text("projects.panel.unavailable"), cx)),
        };
        let words = if one.kind == Kind::Meeting {
            "projects.communication.viewMeeting"
        } else {
            "projects.communication.openChat"
        };
        let to = one.item.as_ref().and_then(|item| item.route.clone());
        let way = to.map(|to| {
            let id = SharedString::from(format!("channel {}", one.binding.id));
            bare(small_button(id), cx)
                .worded(cx.text(words))
                .child(glyph("chevron_right").size(px(16.)))
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("channel {title}"))
        });
        let menu = edits.then(|| self.more(&one.binding, &title, cx));
        row()
            .gap(px(10.))
            .py(px(12.))
            .when(at > 0, |line| {
                line.border_t_1().border_color(paint.outline_variant)
            })
            .child(
                symbol(one.kind.icon())
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.primary),
            )
            .child(about.flex_1().min_w_0())
            .children(way)
            .children(menu)
            .into_any_element()
    }
    /// Whether the rooms have no place beside what was said. Before it is measured the section is as wide as it can be.
    fn is_folded(&self) -> bool {
        self.room > 0. && self.room <= BESIDE
    }
    fn is_narrow(&self) -> bool {
        self.room > 0. && self.room <= NARROW
    }
    /// The chats and meetings of the project, beside what was said or folded above it.
    fn draw_rooms(&self, edits: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let is_read = self.goal.read(cx).rows.ready().is_some();
        let rows = self.goal.read(cx).all();
        let rooms = rows
            .iter()
            .filter(|row| matches!(row.kind, Kind::Conversation | Kind::Meeting));
        let rooms = rooms.collect::<Vec<_>>();
        let is_folded = self.is_folded();
        let title = cx.text("projects.communication.rooms");
        let head = counted(title.clone(), is_read.then_some(rooms.len()), cx);
        let head = if is_folded {
            let icon = if self.shows_rooms {
                "keyboard_arrow_up"
            } else {
                "keyboard_arrow_down"
            };
            row()
                .id("show-rooms")
                .aria_label(title.clone())
                .aria_expanded(self.shows_rooms)
                .relative()
                .min_h(px(36.))
                .justify_between()
                .rounded(px(8.))
                .pressed(paint.focus_ring)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.shows_rooms = !this.shows_rooms;
                    cx.notify();
                }))
                .child(head)
                .child(symbol(icon).size(px(18.)))
                .named("show-rooms")
                .into_any_element()
        } else {
            head.into_any_element()
        };
        let panel = column()
            .relative()
            .rounded(px(12.))
            .bg(paint.surface_tonal)
            .child(head);
        if is_folded && !self.shows_rooms {
            return panel.px(px(14.)).py(px(6.)).named("rooms");
        }
        let none = rooms.is_empty().then(|| {
            if is_read {
                quiet(cx.text("projects.communication.noRooms"), cx).py(px(6.))
            } else {
                waiting_rows(2)
            }
        });
        let link = edits.then(|| {
            let act = |id: &'static str, kind: Kind, cx: &App| {
                let goal = self.goal.clone();
                let words = cx.text(&format!("projects.panel.add.{}", kind.id()));
                tool(id, "link", words, cx)
                    .disabled(self.goal.read(cx).busy)
                    .on_click(move |_, window, cx| link::open(&goal, kind, window, cx))
                    .named(id)
            };
            row()
                .flex_wrap()
                .gap(px(4.))
                .pt(px(8.))
                .when(!rooms.is_empty(), |line| {
                    line.border_t_1().border_color(paint.outline_variant)
                })
                .child(act("link-chat", Kind::Conversation, cx))
                .child(act("link-meeting", Kind::Meeting, cx))
        });
        let lines = rooms.iter().enumerate();
        let lines = lines.map(|(at, one)| self.draw_room(at, one, edits, cx));
        let lines = lines.collect::<Vec<_>>();
        let panel = if is_folded {
            panel.px(px(14.)).py(px(8.))
        } else {
            let wide = (self.room * 0.3).max(320.);
            panel
                .flex_none()
                .w(px(wide))
                .px(px(20.))
                .pt(px(18.))
                .pb(px(10.))
        };
        panel
            .children(none)
            .children(lines)
            .children(link)
            .named("rooms")
    }
    fn draw_said(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let (edits, held) = (goal.editable(), goal.keeps() == Some(true));
        let quotes = goal.bindings.iter();
        let quotes = quotes.filter(|binding| binding.communication.is_some());
        let mut quotes = quotes.cloned().collect::<Vec<_>>();
        quotes.sort_by(|a, b| b.added_at.cmp(&a.added_at));
        let count = quotes.len();
        let lines = quotes.iter().enumerate();
        let lines = lines.filter_map(|one| self.draw_quote(goal, one, edits && !held, cx));
        let lines = lines.collect::<Vec<_>>();
        let title = cx.text("projects.communication.excerpts");
        let held = (edits && held && count > 0)
            .then(|| quiet(cx.text("projects.head.protected"), cx).mt(px(6.)));
        let none = (count == 0)
            .then(|| quiet(cx.text("projects.panel.empty.communication"), cx).mt(px(6.)));
        column()
            .relative()
            .child(counted(title, Some(count), cx))
            .children(held)
            .children(none)
            .children(lines)
            .named("passages")
    }
}
/// Up to which width the rooms are folded above what was said, and up to which the passages leave their signs away.
const BESIDE: f32 = 800.;
const NARROW: f32 = 600.;

impl Render for Communication {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let subject = goal.title.clone();
        let words = cx.text("projects.panel.mail");
        let mail = tool("search-mail", "mail", words, cx)
            .on_click(move |_, window, cx| {
                let to = Route::of(["mail", "", "search", subject.as_str()]);
                open(to, window, cx);
            })
            .named("search-mail");
        let tools = row().gap(px(2.)).child(mail).child(again(&self.goal, cx));
        let said = column()
            .flex_1()
            .min_w_0()
            .child(self.threads.clone())
            .child(self.draw_said(&goal, cx));
        let rooms = self.draw_rooms(goal.editable(), cx);
        let both = if self.is_folded() {
            column().gap(px(16.)).child(rooms).child(said)
        } else {
            row().items_start().gap(px(28.)).child(said).child(rooms)
        };
        let measure = measured(
            |this: &mut Self, room, cx| {
                let now = f32::from(room.width);
                if std::mem::replace(&mut this.room, now) != now {
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .gap(px(14.))
            .child(measure)
            .child(section_head(
                cx.text("projects.panel.title.communication"),
                tools,
            ))
            .child(self.brief.clone())
            .child(both.mt(px(8.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_leads_back_to_where_it_stands() {
        let mut source = Anchor::default();
        source.resource.id = "m-1".into();
        source.anchor.kind = "message".into();
        source.anchor.conversation = Some("room".into());
        let shown = |source: &Anchor| origin(source).map(|route| route.to_string());
        assert_eq!(shown(&source).as_deref(), Some("#/chat/c/room/m/m-1"));
        source.anchor.thread = Some("t".into());
        assert_eq!(shown(&source).as_deref(), Some("#/chat/c/room/t/t/m/m-1"));
        source.anchor.kind = "cell".into();
        assert_eq!(shown(&source), None);
    }
}
