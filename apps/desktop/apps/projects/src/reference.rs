//! What an earlier project had, as a list to prepare the next one by. It only says who was there and how much of each
//! there was: nothing of it comes along.

use gpui::{App, Div, SharedString, div, prelude::*, px};
use ows_api::projects::project_get::Project;
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    parts::{column, quiet, row},
};

use crate::{
    bits::whose,
    goal::{Record, name_of},
    sources::Kind,
};

/// The parts of the list, in the order the page has them.
pub const PARTS: [(&str, &str); 7] = [
    ("people", "group"),
    ("files", "description"),
    ("meetings", "videocam"),
    ("groups", "chat"),
    ("tasks", "checklist"),
    ("approvals", "assignment"),
    ("flows", "flowchart"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts(pub [usize; 7]);
impl Counts {
    pub fn of(goal: &Project) -> Self {
        let mut people = goal
            .participants
            .iter()
            .map(|person| person.user_id.as_str())
            .chain([goal.owner_id.as_str()])
            .collect::<Vec<_>>();
        people.sort_unstable();
        people.dedup();
        Self([
            people.len(),
            goal.files().len(),
            goal.of(Kind::Meeting).len(),
            goal.of(Kind::Conversation).len(),
            goal.of(Kind::Task).len(),
            goal.requests().len(),
            goal.of(Kind::Flow).len(),
        ])
    }
}

/// What stands of it under its name in the form of a new project: who was there, and how much of each it had.
pub fn checklist(goal: &Project, cx: &App) -> Div {
    let paint = cx.paint();
    let people = goal.participants.iter().map(|person| {
        let (id, name) = (&person.user_id, name_of(person));
        let at = SharedString::from(format!("then {id}"));
        whose(at, (id, &name), None, 20., cx)
    });
    let people = (!goal.participants.is_empty()).then(|| {
        row()
            .flex_wrap()
            .gap_x(px(16.))
            .gap_y(px(10.))
            .pt(px(4.))
            .pb(px(8.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(paint.on_surface_variant)
            .says(cx.text("projects.links.historyPeople"))
            .children(people)
    });
    let counts = PARTS.iter().zip(Counts::of(goal).0);
    let lines = counts
        .filter(|(_, count)| *count > 0)
        .map(|((id, _), count)| {
            column()
                .py(px(10.))
                .gap(px(3.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .says(cx.text(&format!("projects.panel.check.{id}")))
                .child(quiet(
                    cx.text_with("projects.panel.precedent", &[("count", count.into())]),
                    cx,
                ))
        });
    let title = cx.text_with(
        "projects.panel.plan",
        &[("title", goal.title.clone().into())],
    );
    column()
        .relative()
        .p(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(MEDIUM)
                .says(title),
        )
        .children(people)
        .children(lines)
        .child(
            quiet(cx.text("projects.panel.noCopy"), cx)
                .pt(px(14.))
                .text_size(px(14.))
                .line_height(px(22.)),
        )
        .named("learned")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::projects::project_get::Participant;

    #[test]
    fn the_owner_is_counted_once() {
        let mut goal = Project {
            owner_id: "ada".into(),
            ..Project::default()
        };
        assert_eq!(Counts::of(&goal).0[0], 1);
        for id in ["ada", "grace"] {
            goal.participants.push(Participant {
                user_id: id.into(),
                ..Participant::default()
            });
        }
        assert_eq!(Counts::of(&goal).0[0], 2);
    }
}
