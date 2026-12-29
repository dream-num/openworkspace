//! What the agent proposes for the projects of its latest notice: times for their tasks, files made of them, and a
//! question about them. Nothing is in the calendar, in Drive or asked before the person says so.

use crate::{
    material::{material, time},
    notices::{Noticed, Notices, link, task},
    panel::{detail, wrong},
    sources,
};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div,
    prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::copilot::{
    AgentConversationGet, AgentConversationGetInput,
    agent_conversation_get::{AgendaItem, Project},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{button, column, row, toast, tonal},
};
use serde_json::json;
use std::collections::HashSet;

/// Where it is said that a proposed time no longer holds.
const AGENDA: &str = "agenda";

/// The projects in the order their tasks should be done, those without a proposed time last. Each is there once, as the
/// last notice that names it has it.
pub fn ordered<'a>(
    projects: impl DoubleEndedIterator<Item = &'a Project>,
    agenda: &[AgendaItem],
) -> Vec<Project> {
    let mut seen = HashSet::new();
    let projects = projects.rev().filter(|project| seen.insert(&project.id));
    let mut projects: Vec<_> = projects.cloned().collect();
    projects.reverse();
    projects.sort_by_key(|project| {
        let place = agenda.iter().position(|slot| slot.project_id == project.id);
        place.unwrap_or(agenda.len())
    });
    projects
}

/// Leads to a question about projects, which the person looks over before they ask it.
pub fn question(projects: Vec<Project>, cx: &mut Context<Notices>) {
    let question = match projects.len() {
        1 => "copilot.projectAlert.prompt",
        _ => "copilot.projectAlert.comparePrompt",
    };
    let question = cx.text(question);
    cx.emit(Noticed::Ask(projects, question));
}

/// How many of the proposed times are shown at once.
const FIRST: usize = 2;

impl Notices {
    /// What can be done about all the projects the notices name, under the latest of them: times for their tasks, files made of them, a question.
    pub fn proposed(
        &mut self,
        notice: &str,
        projects: Vec<Project>,
        agenda: &[AgendaItem],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut parts = vec![];
        if !agenda.is_empty() {
            parts.push(self.agenda(notice, &projects, agenda, cx));
        }
        if projects.iter().all(|project| project.steps.is_none()) {
            parts.extend(material(self, &projects, agenda, cx));
        }
        if (2..=sources::MOST).contains(&projects.len()) {
            let words = cx.text("copilot.projectAlert.compare");
            let compare = tonal(button("compare").label(words), cx)
                .on_click(cx.listener(move |_, _, _, cx| question(projects.clone(), cx)));
            parts.push(row().child(compare.named("compare")).into_any_element());
        }
        parts
    }

    /// The times the agent suggests for tasks. Nothing is in the calendar before the person adds it.
    fn agenda(
        &mut self,
        notice: &str,
        projects: &[Project],
        agenda: &[AgendaItem],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let zones = agenda.iter().filter_map(|slot| slot.block.as_ref());
        let zones: HashSet<_> = zones.map(|block| block.time_zone.clone()).collect();
        let many = zones.len() > 1;
        let mut slots = agenda.iter().enumerate();
        let mut slot = |(at, slot): (usize, &AgendaItem)| {
            let project = projects
                .iter()
                .find(|project| project.id == slot.project_id);
            self.slot(at, slot, project, many, cx)
        };
        let shown: Vec<_> = slots.by_ref().take(FIRST).map(&mut slot).collect();
        let rest: Vec<_> = slots.map(&mut slot).collect();
        let more = (!rest.is_empty()).then(|| {
            let count = [("count", rest.len().into())];
            let words = cx.text_with("copilot.projectAlert.more", &count);
            self.unfold(format!("agenda {notice}"), words, cx)
        });
        let open = more.as_ref().is_some_and(|(open, _)| *open);
        let zone = zones.into_iter().next().filter(|_| !many);
        let head = row()
            .flex_wrap()
            .justify_between()
            .gap_x(px(12.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .says(cx.text("copilot.projectAlert.agenda")),
            )
            .children(zone.map(|zone| detail(zone, cx)));
        let changed = self.wrong.contains_key(AGENDA);
        let changed = changed.then(|| wrong(cx.text("copilot.projectAlert.changed"), cx));
        column()
            .gap(px(6.))
            .py(px(12.))
            .border_t_1()
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(head)
            .child(detail(cx.text("copilot.projectAlert.preview"), cx))
            .children(shown)
            .children(more.map(|(_, line)| line))
            .children(rest.into_iter().filter(|_| open))
            .children(changed)
            .into_any_element()
    }
    fn slot(
        &self,
        at: usize,
        slot: &AgendaItem,
        project: Option<&Project>,
        zone: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let when = time(slot, zone, cx);
        let named = format!("schedule {}", slot.title);
        let add = slot.block.clone().map(|block| {
            let (slot, times) = (slot.clone(), when.clone());
            let add = button(("schedule", at))
                .ghost()
                .label(cx.text("copilot.projectAlert.schedule"))
                .text_color(paint.primary)
                .disabled(self.doing.is_some());
            add.on_click(cx.listener(move |this, _, window, cx| {
                let given = [("title", (&slot.title).into()), ("time", (&times).into())];
                let said = cx.text_with("copilot.projectAlert.scheduled", &given);
                let (slot, block) = (slot.clone(), block.clone());
                this.act(
                    AGENDA,
                    window,
                    cx,
                    move |api| {
                        // The time is taken only while the agent still proposes just that one.
                        let input = AgentConversationGetInput::default();
                        let now = api.call::<AgentConversationGet>(&input)?;
                        let mut now = now
                            .notices
                            .iter()
                            .flat_map(|one| one.agenda.iter().flatten());
                        if !now.any(|one| *one == slot) {
                            return Ok(false);
                        }
                        let input = json!({
                            "item": slot.task_id, "expectedVersion": slot.version,
                            "start": block.start, "end": block.end,
                            "timeZone": block.time_zone, "onlyIfFree": true,
                        });
                        api.call_value("todos.item.schedule", &input)?;
                        Ok(true)
                    },
                    move |this, added, window, cx| match added {
                        true => toast(said, window, cx),
                        false => {
                            let why = cx.text("copilot.projectAlert.changed");
                            this.wrong.insert(AGENDA.to_owned(), why);
                        }
                    },
                );
            }))
            .named(named)
        });
        let title = link(format!("slot-{at}"), &slot.title, task(&slot.task_id), cx);
        let of = project.map(|project| {
            div()
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(SharedString::from(&project.title))
        });
        let words = column()
            .flex_1()
            .min_w_0()
            .child(row().flex_wrap().gap_x(px(8.)).child(title).children(of))
            .child(div().text_color(paint.on_surface_variant).says(when));
        row()
            .id(("slot", at))
            .py(px(4.))
            .gap(px(12.))
            .child(words)
            .children(add)
            .into_any_element()
    }
}
