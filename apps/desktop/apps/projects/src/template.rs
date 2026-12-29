//! The layout of another project for a new one: its stages, fields and views, and its milestones moved to another end.
//! What it holds, whose it is and what it is filtered by stay its own. The page's side is `ProjectTemplate.tsx`.

use std::{sync::Arc, time::Duration};

use gpui::{
    App, Context, Div, Entity, EventEmitter, Render, SharedString, Subscription, Task, Window, div,
    prelude::*, px,
};
use gpui_component::{
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState},
};
use jiff::civil::Date;
use ows_api::projects::{
    self as api,
    project_get::{Field, Milestone, Plan, Project, View, Work},
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words,
    loading::Bar,
    parts::{column, field, input, row},
    pick::{Day, choice_field, date_field},
    texts::grouped,
    written::seeks,
};

use crate::{
    bits::plain_day,
    focus::{fold, small},
    work::tone::dot,
};

/// Whoever types is waited for this long before the workspace is asked.
const TYPING: Duration = Duration::from_millis(150);

/// The plan a new project begins with: the last milestone falls on `end`, and the others keep their distance from it.
pub fn plan_of(plan: &Plan, end: Option<Date>) -> Plan {
    let day = |mark: &Milestone| mark.date.parse::<Date>().ok();
    let last = plan.milestones.iter().filter_map(day).max();
    let moved = last.zip(end).and_then(|(last, end)| last.until(end).ok());
    let milestones = plan.milestones.iter().map(|mark| {
        let date = day(mark)
            .zip(moved)
            .and_then(|(date, moved)| date.checked_add(moved).ok());
        Milestone {
            date: date.map_or_else(|| mark.date.clone(), |date| date.to_string()),
            done: false,
            task_ids: vec![],
            ..mark.clone()
        }
    });
    let work = plan.work.as_ref().map(|work| Work {
        stages: work.stages.clone(),
        default_view: work.default_view.clone(),
        rows: vec![],
        fields: work
            .fields
            .iter()
            .map(|field| Field {
                defaults: None,
                required: None,
                ..field.clone()
            })
            .collect(),
        views: work
            .views
            .iter()
            .map(|view| View {
                filters: vec![],
                query: String::new(),
                hidden: vec![],
                ..view.clone()
            })
            .collect(),
        ..Work::default()
    });
    Plan {
        milestones: milestones.collect(),
        work,
        ..Plan::default()
    }
}

/// Said when what is chosen changed, or is still to come.
pub struct Chosen;

/// The part of the form that chooses it. It is closed until somebody wants it.
pub struct Template {
    is_open: bool,
    find: Entity<InputState>,
    choices: Vec<(String, SharedString)>,
    /// The project that was chosen, and what was read of it.
    source: Option<String>,
    goal: Option<Arc<Project>>,
    end: Entity<DatePickerState>,
    error: Option<SharedString>,
    pause: Option<Task<()>>,
    turn: usize,
    _heard: [Subscription; 2],
}
impl EventEmitter<Chosen> for Template {}
impl Template {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let end = date_field(None, window, cx);
        let heard = [
            cx.subscribe(&find, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.look(cx);
                }
            }),
            cx.subscribe(&end, |_, _, _: &DatePickerEvent, cx| cx.notify()),
        ];
        Self {
            is_open: false,
            find,
            choices: vec![],
            source: None,
            goal: None,
            end,
            error: None,
            pause: None,
            turn: 0,
            _heard: heard,
        }
    }
    /// Whether the layout that was chosen is still being read.
    pub fn waits(&self) -> bool {
        self.source.is_some() && self.goal.is_none()
    }
    pub fn plan(&self, cx: &App) -> Option<Plan> {
        let plan = self.goal.as_ref()?.plan.as_ref()?;
        Some(plan_of(plan, self.end.read(cx).date().start()))
    }
    fn look(&mut self, cx: &mut Context<Self>) {
        self.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING).await;
            let _ = this.update(cx, |this, cx| {
                let wanted = this.find.read(cx).value().trim().to_owned();
                let input = api::ProjectListInput {
                    state: Some("active".into()),
                    scope: Some("all".into()),
                    cards: Some(true),
                    limit: Some(50),
                    query: Some(wanted).filter(|wanted| !wanted.is_empty()),
                    ..Default::default()
                };
                cx.call::<api::ProjectList>(input, |this, answer, cx| {
                    match answer {
                        Ok(answer) => {
                            let cards = answer.cards.unwrap_or_default().into_iter();
                            let cards = cards.map(|card| (card.id, card.title.into()));
                            this.choices = cards.collect();
                        }
                        Err(error) => this.error = Some(cx.problem(&error)),
                    }
                    cx.notify();
                });
            });
        }));
    }
    fn choose(&mut self, source: Option<String>, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        (self.source, self.goal, self.error) = (source.clone(), None, None);
        cx.emit(Chosen);
        cx.notify();
        let Some(source) = source else { return };
        let input = api::ProjectGetInput {
            project_id: source,
            ..Default::default()
        };
        cx.call::<api::ProjectGet>(input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            match answer {
                Ok(goal) => this.goal = Some(Arc::new(goal)),
                Err(error) => {
                    this.source = None;
                    this.error = Some(cx.problem(&error));
                }
            }
            cx.emit(Chosen);
            cx.notify();
        });
    }

    fn draw_choice(&self, cx: &mut Context<Self>) -> Div {
        let mut choices = vec![(None, cx.text("projects.pulse.blank"))];
        // What was searched for since does not take away what was chosen.
        if let Some(goal) = &self.goal
            && !self.choices.iter().any(|(id, _)| *id == goal.id)
        {
            choices.push((Some(goal.id.clone()), goal.title.clone().into()));
        }
        let found = self.choices.iter().cloned();
        choices.extend(found.map(|(id, title)| (Some(id), title)));
        let view = cx.weak_entity();
        choice_field(
            "template",
            &self.source,
            choices,
            move |source, _, cx: &mut App| {
                let _ = view.update(cx, |this, cx| this.choose(source, cx));
            },
        )
    }
    /// What the new project will have of it.
    fn draw_plan(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let none = (plan.work.is_none() && plan.milestones.is_empty())
            .then(|| small(cx.text("projects.pulse.noPlan"), cx));
        let work = plan.work.as_ref().map(|work| {
            let words = format!(
                "{} \u{b7} {} / {} \u{b7} {}",
                cx.text("projects.work.fields"),
                grouped(work.fields.len() as i64),
                cx.text("projects.work.views"),
                grouped(work.views.len() as i64)
            );
            let stages = work.stages.iter().map(|stage| {
                row()
                    .gap(px(5.))
                    .child(dot(&stage.color, cx))
                    .says(stage.name.clone())
            });
            column()
                .relative()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(words)
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(10.))
                        .pt(px(8.))
                        .children(stages.collect::<Vec<_>>()),
                )
                .named("template-work")
        });
        let marks = plan.milestones.iter().map(|mark| {
            let day = plain_day(&mark.date, cx);
            row()
                .relative()
                .justify_between()
                .gap(px(12.))
                .text_size(px(13.))
                .line_height(px(20.))
                .child(div().min_w_0().says(mark.title.clone()))
                .child(div().flex_none().says(day))
                .named(format!("template mark {} {}", mark.title, mark.date))
        });
        let marks = marks.collect::<Vec<_>>();
        let end = (!marks.is_empty()).then(|| {
            let end = div()
                .relative()
                .child(Day::new(&self.end).cleanable(true))
                .named("template-end");
            field(cx.text("projects.pulse.relative"), end, cx)
        });
        column()
            .gap(px(14.))
            .children(none)
            .children(work)
            .children(end)
            .children(marks)
    }
}
impl Render for Template {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let label = cx.text("projects.pulse.structure");
        let label = match &self.goal {
            Some(goal) => format!("{label} \u{b7} {}", goal.title).into(),
            None => label,
        };
        let turn = fold("template-fold", label, self.is_open, cx)
            .font_weight(MEDIUM)
            .on_click(cx.listener(|this, _, _, cx| {
                this.is_open = !this.is_open;
                if this.is_open {
                    this.look(cx);
                }
                cx.notify();
            }))
            .named("template-fold");
        let body = self.is_open.then(|| {
            let error = self
                .error
                .clone()
                .map(|error| small(error, cx).text_color(cx.paint().error));
            let plan = self
                .goal
                .is_some()
                .then(|| self.plan(cx).unwrap_or_default());
            let plan = plan.map(|plan| self.draw_plan(&plan, cx));
            let waits = self
                .waits()
                .then(|| div().relative().h(px(4.)).child(Bar::default()));
            column()
                .gap(px(14.))
                .pt(px(12.))
                .child(small(cx.text("projects.pulse.structureHelp"), cx))
                .child(
                    div()
                        .relative()
                        .child(input(seeks(&self.find, cx), cx))
                        .named("find-template"),
                )
                .child(self.draw_choice(cx))
                .children(error)
                .children(waits)
                .children(plan)
        });
        column()
            .py(px(10.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(row().child(turn))
            .children(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use ows_api::projects::project_get::{Filter, Stage};

    fn plan() -> Plan {
        let mark = |title: &str, date: &str| Milestone {
            title: title.into(),
            date: date.into(),
            done: true,
            task_ids: vec!["a".into()],
            ..Milestone::default()
        };
        Plan {
            objective: Some("What it was for".into()),
            milestones: vec![mark("Live", "2026-03-31"), mark("Trial", "2026-02-27")],
            work: Some(Work {
                stages: vec![Stage::default()],
                fields: vec![Field {
                    required: Some(true),
                    defaults: Some(vec!["high".into()]),
                    ..Field::default()
                }],
                views: vec![View {
                    query: "ada".into(),
                    filters: vec![Filter::default()],
                    hidden: vec!["due".into()],
                    ..View::default()
                }],
                ..Work::default()
            }),
            ..Plan::default()
        }
    }

    #[test]
    fn milestones_keep_their_distance_from_the_end() {
        let dates = |plan: Plan| {
            let marks = plan.milestones.into_iter();
            marks.map(|mark| mark.date).collect::<Vec<_>>()
        };
        let moved = plan_of(&plan(), Some(date(2027, 1, 31)));
        assert!(
            moved
                .milestones
                .iter()
                .all(|mark| !mark.done && mark.task_ids.is_empty())
        );
        // 32 days are between them, whatever the months have.
        assert_eq!(dates(moved), ["2027-01-31", "2026-12-30"]);
        assert_eq!(dates(plan_of(&plan(), None)), ["2026-03-31", "2026-02-27"]);
    }

    #[test]
    fn what_a_project_is_filtered_by_stays_its_own() {
        let next = plan_of(&plan(), None);
        assert_eq!(next.objective, None);
        let work = next.work.expect("a layout");
        assert_eq!(work.stages.len(), 1);
        assert_eq!(
            (&work.fields[0].required, &work.fields[0].defaults),
            (&None, &None)
        );
        let view = &work.views[0];
        assert!(view.query.is_empty() && view.filters.is_empty() && view.hidden.is_empty());
    }
}
