//! What is known of the project beside its work, folded away under the rest: what was linked last, who takes part, where
//! its people talk and meet, and the projects it was made after.

use gpui::{AnyElement, App, Context, Div, FontWeight, IntoElement, SharedString, prelude::*, px};
use ows_api::projects::project_get::Project;
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    parts::{column, row, symbol, waiting},
};

use super::{Overview, heading, ruled, sign, to_section};
use crate::{
    bits::{fold, leads, line, small, told, when, whose},
    facts::requests,
    goal::{people_of, role_text},
    sources::{Item, Kind, ms},
    talk,
};

impl Overview {
    pub(super) fn draw_records(
        &self,
        goal: &Project,
        events: &[Item],
        cx: &mut Context<Self>,
    ) -> Div {
        let label = cx.text("projects.summary.records");
        let toggle = fold("records", label, self.records, cx)
            .text_color(cx.paint().on_surface_variant)
            .on_click(cx.listener(|this, _, _, cx| {
                this.records = !this.records;
                cx.notify();
            }))
            .named("records");
        let whole = column().gap(px(16.)).child(row().child(toggle));
        if !self.records {
            return whole;
        }
        let checks = (goal.open_findings_count == 0).then(|| self.checks.clone());
        let rows = self.goal.read(cx).all();
        let past = rows.iter().filter(|row| row.kind == Kind::Reference);
        let past = past.filter_map(|row| row.item.as_ref());
        let past = past.enumerate().map(|(at, item)| {
            line(
                format!("past {}", item.title),
                sign("folder_special", at + 1, cx),
                item.title.clone(),
                None,
                Some(symbol("chevron_right").size(px(16.)).into_any_element()),
                item.route.clone(),
                cx,
            )
        });
        let past = past.collect::<Vec<_>>();
        let past = (!past.is_empty()).then(|| {
            let title = cx.text("projects.nav.reference");
            ruled(cx).child(heading(title, row())).children(past)
        });
        whole
            .children(checks)
            .children(self.draw_changes(goal, cx))
            .child(draw_people(goal, cx))
            .child(self.draw_space(goal, events, cx))
            .children(past)
    }
    /// What was linked last, and by whom.
    fn draw_changes(&self, goal: &Project, cx: &App) -> Option<Div> {
        let shown = self.goal.read(cx);
        let (rows, files) = (
            shown.all(),
            shown.files.ready().cloned().unwrap_or_default(),
        );
        let all = goal.bindings.iter().filter_map(|binding| {
            let row = rows.iter().find(|row| row.binding.id == binding.id);
            let title = row
                .and_then(|row| row.item.as_ref().map(|item| item.title.clone()))
                .or_else(|| {
                    files
                        .get(&binding.resource.id)
                        .map(|file| file.name.clone())
                })?;
            Some((title, binding, ms(&binding.added_at)?))
        });
        let mut all = all.collect::<Vec<_>>();
        all.sort_by_key(|one| std::cmp::Reverse(one.2));
        let people = people_of(goal);
        let lines = all.iter().take(3).map(|(title, binding, at)| {
            let who = people.iter().find(|one| one.id == binding.added_by);
            let who = who
                .map(|one| one.name.clone())
                .filter(|name| !name.is_empty());
            let who = who.unwrap_or_else(|| cx.text("projects.summary.member").to_string());
            let key = SharedString::from(format!("by {}", binding.id));
            let who = whose(key, (&binding.added_by, &who), None, 20., cx);
            let words = told(who, "projects.summary.linked", &[("title", title)], cx);
            row()
                .id(SharedString::from(binding.id.clone()))
                .relative()
                .py(px(8.))
                .gap(px(10.))
                .ms(px(-2.))
                .child(words.flex_1().min_w_0())
                .child(small(when(*at, cx), false, cx).flex_none())
                .named(format!("change {title}"))
        });
        let lines = lines.collect::<Vec<_>>();
        let title = cx.text("projects.summary.recent");
        (!lines.is_empty()).then(|| ruled(cx).child(heading(title, row())).children(lines))
    }
    /// The rooms of the project and what else happens in it, each with a word about how it stands.
    fn draw_space(&self, goal: &Project, events: &[Item], cx: &App) -> Div {
        let shown = self.goal.read(cx);
        let (rows, is_read) = (shown.all(), shown.rows.ready().is_some());
        let told = |is_read: bool, is_hidden: bool, words: SharedString| {
            if !is_read {
                cx.text("projects.loading")
            } else if is_hidden {
                cx.text("projects.panel.unavailable")
            } else {
                words
            }
        };
        // The one whose last words stand beside this is not told of twice.
        let beside = talk::room_of(goal, &rows).filter(|_| Workspace::of(cx).has("chat"));
        let rooms = rows
            .iter()
            .filter(|row| row.kind == Kind::Conversation)
            .filter_map(|row| row.item.as_ref())
            .filter(|room| beside.as_ref().is_none_or(|beside| beside.id != room.id));
        let rooms = rooms.take(3).enumerate().map(|(at, room)| {
            let kind = small(cx.text("projects.panel.kind.conversation"), false, cx);
            line(
                format!("room {}", room.title),
                sign("chat", at + 1, cx),
                room.title.clone(),
                Some(kind.into_any_element()),
                Some(symbol("chevron_right").size(px(16.)).into_any_element()),
                room.route.clone(),
                cx,
            )
        });
        let rooms: Vec<AnyElement> = rooms.collect();
        let first = rooms.len();
        let hides = |kinds: &[Kind]| {
            let these = rows.iter().filter(|row| kinds.contains(&row.kind));
            these.clone().any(|row| row.item.is_none())
        };
        let talks = goal.bindings.iter().filter(|one| {
            let kind = Kind::of(one);
            one.communication.is_some() || matches!(kind, Some(Kind::Meeting | Kind::Conversation))
        });
        let meetings = rows.iter().filter(|row| row.kind == Kind::Meeting).count();
        let meetings = [("count", meetings.into())];
        let meetings = cx.text_with("projects.summary.channelCount", &meetings);
        let meetings = told(is_read, hides(&[Kind::Meeting]), meetings);
        let activity = cx.text("projects.summary.activity");
        let activity = format!("{activity} \u{b7} {}", talks.count());
        let planned = if events.is_empty() {
            cx.text("projects.summary.noSchedule")
        } else {
            let count = [("count", events.len().into())];
            cx.text_with("projects.summary.eventCount", &count)
        };
        let dated = [Kind::Meeting, Kind::Event, Kind::Calendar];
        let planned = told(is_read, hides(&dated), planned);
        let asked = shown.asked.ready();
        let known = asked.cloned().unwrap_or_default();
        let approved = requests(&known);
        let approved = approved.iter().filter(|one| one.status == "approved");
        let approved = [("count", approved.count().into())];
        let approved = cx.text_with("projects.summary.approvalCount", &approved);
        let hidden = known.iter().any(|one| one.request.is_none());
        let approved = told(asked.is_some(), hidden, approved);
        let lines = [
            (("communication", "chat"), activity.into(), meetings),
            (
                ("progress", "calendar_month"),
                cx.text("projects.summary.manageSchedule"),
                planned,
            ),
            (
                ("approvals", "assignment"),
                cx.text("projects.nav.approvals"),
                approved,
            ),
        ];
        let lines = lines
            .into_iter()
            .enumerate()
            .map(|(at, (way, title, under))| {
                to_section(goal, way, title, under, first + at + 1, cx)
            });
        let title = cx.text("projects.summary.space");
        ruled(cx)
            .child(heading(title, row()))
            .children(rooms)
            .children(lines.collect::<Vec<_>>())
            .children((!is_read).then(|| gpui::div().h(px(3.)).child(waiting(cx))))
    }
}
/// The first of those who take part, its owner before all.
fn draw_people(goal: &Project, cx: &App) -> Div {
    let mut all = people_of(goal);
    let count = all.len();
    all.sort_by_key(|one| one.id != goal.owner_id);
    let lines = all.iter().take(4).map(|one| {
        let name = if one.name.is_empty() {
            cx.text("projects.summary.member").to_string()
        } else {
            one.name.clone()
        };
        let words = match &one.role {
            Some(role) => {
                let role = role_text(role, cx);
                let duty = one.duty.as_ref();
                duty.map_or(role.to_string(), |duty| format!("{role} \u{b7} {duty}"))
            }
            None => cx.text("projects.collab.team").to_string(),
        };
        let key = |part: &str| SharedString::from(format!("{part} {}", one.id));
        row()
            .id(key("member"))
            .relative()
            .py(px(6.))
            .ms(px(-2.))
            .gap(px(10.))
            .justify_between()
            .child(whose(key("face"), (&one.id, &name), None, 32., cx))
            .child(
                small(words, false, cx)
                    .min_w_0()
                    .font_weight(FontWeight::NORMAL),
            )
            .named(format!("member {name}"))
    });
    let title = format!("{} \u{b7} {count}", cx.text("projects.summary.people"));
    ruled(cx)
        .child(heading(
            title,
            leads(&goal.id, "people", "projects.summary.roles", cx),
        ))
        .children(lines.collect::<Vec<_>>())
}
