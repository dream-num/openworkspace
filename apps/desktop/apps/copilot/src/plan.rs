//! The form of a new action, in the card it is made in: what is done, when, and what may be read for it. The next times
//! stand under it as soon as they can be known.

use crate::scheduled::{HALF, TOOLS, cron_of, runs, times, zone_here, zones};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    Role, SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState, TextareaState},
};
use ows_api::{
    automation::{SchedulePreview, SchedulePreviewInput, schedule_preview},
    copilot::{ScheduleCreate, ScheduleCreateInput, schedule_create},
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words,
    board::{press, press_first},
    checkbox::Checkbox,
    fields::problem,
    form::Form,
    parts::{Waits, area, bare, column, field, input, row, symbol},
    pick::choice_field,
};
use std::collections::BTreeSet;

/// How long a name and a task may be.
const NAME_MOST: usize = 120;
const PROMPT_MOST: usize = 4000;

pub enum Ends {
    Made,
    Left,
}

/// What is chosen from a list, by the name of its field.
#[derive(Clone, PartialEq)]
struct Chosen {
    recurrence: String,
    weekday: String,
    day: String,
    time: String,
    skipped: String,
    repeated: String,
    expired: String,
}

pub struct Plan {
    name: Entity<InputState>,
    prompt: Entity<TextareaState>,
    cron: Entity<InputState>,
    /// The time zone alone: there are hundreds, and this field finds one.
    zone: Entity<Form>,
    zone_name: String,
    /// Reading that field makes it speak once more.
    reads_zone: bool,
    chosen: Chosen,
    tools: BTreeSet<&'static str>,
    advanced: bool,
    preview: Option<Result<(String, Vec<String>), SharedString>>,
    /// What the preview was asked for last.
    asked: (String, String, String, String),
    busy: bool,
    problem: Option<SharedString>,
}
impl EventEmitter<Ends> for Plan {}

type Sets = fn(&mut Chosen) -> &mut String;

impl Plan {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let hint = cx.text("copilot.scheduled.namePlaceholder");
            let name = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
            let hint = cx.text("copilot.scheduled.promptPlaceholder");
            let prompt = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(3, 10)
                    .placeholder(hint)
            });
            let cron = cx.new(|cx| InputState::new(window, cx).default_value("0 9 * * 1-5"));
            let zone_name = zone_here(cx);
            let zone = Form::new(window, cx, |form| {
                let zone = zone_here(form.app());
                form.pick("zone", "copilot.scheduled.timeZone", &zone, zones(&zone));
            });
            cx.subscribe(&name, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            cx.subscribe(&prompt, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            cx.subscribe(&cron, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.ask(cx);
                }
            })
            .detach();
            cx.observe(&zone, |this: &mut Self, zone, cx| {
                this.reads_zone = !this.reads_zone;
                if this.reads_zone {
                    let given = zone.update(cx, |zone, cx| zone.given(cx));
                    this.zone_name = given.map_or_else(String::new, |given| given.text("zone"));
                    this.ask(cx);
                }
            })
            .detach();
            name.update(cx, |name, cx| name.focus(window, cx));
            let mut plan = Self {
                name,
                prompt,
                cron,
                zone,
                zone_name,
                reads_zone: false,
                chosen: Chosen {
                    recurrence: "weekdays".into(),
                    weekday: "1".into(),
                    day: "1".into(),
                    time: "09:00".into(),
                    skipped: "skip".into(),
                    repeated: "earlier".into(),
                    expired: "cancel".into(),
                },
                tools: BTreeSet::new(),
                advanced: false,
                preview: None,
                asked: Default::default(),
                busy: false,
                problem: None,
            };
            plan.ask(cx);
            plan
        })
    }

    fn rule(&self, cx: &App) -> String {
        let one = &self.chosen;
        match one.recurrence.as_str() {
            "custom" => self.cron.read(cx).value().trim().to_owned(),
            recurrence => cron_of(recurrence, &one.time, &one.weekday, &one.day),
        }
    }

    /// Asks for the next times, where something they come from is another than before.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let one = &self.chosen;
        let (rule, zone) = (self.rule(cx), self.zone_name.clone());
        let asked = (rule, zone, one.skipped.clone(), one.repeated.clone());
        if self.asked == asked {
            return;
        }
        self.asked = asked.clone();
        self.preview = None;
        cx.notify();
        if asked.0.is_empty() {
            return;
        }
        let (cron, zone, skipped, repeated) = asked.clone();
        let input = SchedulePreviewInput {
            cron,
            time_zone: Some(zone),
            dst: Some(schedule_preview::Dst { skipped, repeated }),
            count: Some(3),
            ..Default::default()
        };
        cx.call::<SchedulePreview>(input, move |this, answer, cx| {
            if this.asked != asked {
                return;
            }
            this.preview = Some(match answer {
                Ok(preview) => Ok((preview.time_zone.clone(), runs(&preview, cx))),
                Err(error) => Err(cx.problem(&error)),
            });
            cx.notify();
        });
    }

    fn is_whole(&self, cx: &App) -> bool {
        let fits = |text: &str, most: usize| {
            let long = text.trim().chars().count();
            long > 0 && long <= most
        };
        fits(&self.name.read(cx).value(), NAME_MOST)
            && fits(&self.prompt.read(cx).value(), PROMPT_MOST)
            && !self.rule(cx).is_empty()
    }
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || !self.is_whole(cx) {
            return;
        }
        let one = self.chosen.clone();
        let input = ScheduleCreateInput {
            name: self.name.read(cx).value().trim().to_owned(),
            prompt: self.prompt.read(cx).value().trim().to_owned(),
            cron: self.rule(cx),
            time_zone: Some(self.zone_name.clone()),
            dst: Some(schedule_create::Dst {
                skipped: one.skipped,
                repeated: one.repeated,
            }),
            expired: Some(one.expired),
            tools: Some(self.tools.iter().map(|tool| tool.to_string()).collect()),
            enabled: Some(true),
        };
        (self.busy, self.problem) = (true, None);
        cx.notify();
        cx.call_in::<ScheduleCreate>(window, input, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(_) => cx.emit(Ends::Made),
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }

    /// A field that holds one of several, as wide as the others beside it.
    fn one<const N: usize>(
        &self,
        name: &'static str,
        values: [&str; N],
        prefix: &str,
        of: Sets,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let named = values.map(|value| {
            let words = cx.text(&format!("copilot.scheduled.{prefix}.{value}"));
            (value.to_owned(), words)
        });
        self.chooses(name, named.into(), of, cx)
    }
    fn chooses(
        &self,
        name: &'static str,
        named: Vec<(String, SharedString)>,
        of: Sets,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = match name {
            "day" => "dayOfMonth",
            name => name,
        };
        let label = cx.text(&format!("copilot.scheduled.{label}"));
        let view = cx.entity();
        let value = of(&mut self.chosen.clone()).clone();
        let choice = choice_field(name, &value, named, move |value, _, cx| {
            view.update(cx, |this, cx| {
                *of(&mut this.chosen) = value;
                this.ask(cx);
                cx.notify();
            });
        });
        cell(field(label, choice, cx))
    }

    fn whens(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let presets = ["daily", "weekdays", "weekly", "monthly", "custom"];
        let recurrence: Sets = |one| &mut one.recurrence;
        let mut cells = vec![self.one("recurrence", presets, "preset", recurrence, cx)];
        match self.chosen.recurrence.as_str() {
            "weekly" => {
                let week = ["1", "2", "3", "4", "5", "6", "0"];
                cells.push(self.one("weekday", week, "day", |one| &mut one.weekday, cx));
            }
            "monthly" => {
                let days = (1..=28).map(|day| (day.to_string(), day.to_string().into()));
                cells.push(self.chooses("day", days.collect(), |one| &mut one.day, cx));
            }
            _ => {}
        }
        cells.push(match self.chosen.recurrence.as_str() {
            "custom" => {
                let label = cx.text("copilot.scheduled.cron");
                let cron = input(&self.cron, cx).aria_label(label.clone());
                let cron = div().relative().child(cron).named("cron");
                cell(field(label, cron, cx))
            }
            _ => {
                let times = times(&self.chosen.time, HALF, cx).into_iter();
                let times = times.map(|time| (time.value, time.name));
                self.chooses("time", times.collect(), |one| &mut one.time, cx)
            }
        });
        cells.push(cell(self.zone.clone()));
        cells
    }

    fn more(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let words = cx.text("copilot.scheduled.advanced");
        let sign = match self.advanced {
            true => "keyboard_arrow_up",
            false => "keyboard_arrow_down",
        };
        let head = row()
            .id("advanced")
            .role(Role::Button)
            .aria_label(words.clone())
            .aria_expanded(self.advanced)
            .tab_index(0)
            .relative()
            .min_h(px(40.))
            .px(px(4.))
            .gap(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_color(paint.primary)
            .font_weight(MEDIUM)
            .hover(|head| head.bg(paint.state_hover))
            .focus_visible(|head| head.bg(paint.state_hover))
            .says(words)
            .child(symbol(sign).size(px(18.)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.advanced = !this.advanced;
                cx.notify();
            }))
            .named("advanced");
        let fields = self.advanced.then(|| {
            let skipped = ["skip", "shiftForward"];
            let skipped = self.one(
                "dstSkipped",
                skipped,
                "dstSkipped",
                |one| &mut one.skipped,
                cx,
            );
            let repeated = ["earlier", "later"];
            let repeated = self.one(
                "dstRepeated",
                repeated,
                "dstRepeated",
                |one| &mut one.repeated,
                cx,
            );
            let expired = ["cancel", "keep"];
            let expired = self.one("expired", expired, "expired", |one| &mut one.expired, cx);
            grid(vec![skipped, repeated, expired]).pt(px(8.))
        });
        column().child(head).children(fields).into_any_element()
    }

    fn reads(&self, cx: &mut Context<Self>) -> AnyElement {
        let ticks = TOOLS.map(|(name, tool)| {
            let words = cx.text(&format!("copilot.scheduled.tool.{name}"));
            let change = cx.listener(move |this, on: &bool, _, cx| {
                match on {
                    true => this.tools.insert(tool),
                    false => this.tools.remove(tool),
                };
                cx.notify();
            });
            row()
                .relative()
                .min_h(px(36.))
                .child(
                    Checkbox::new(tool)
                        .label(words)
                        .checked(self.tools.contains(tool))
                        .on_click(change),
                )
                .named(format!("tools {tool}"))
        });
        let ticks = row().flex_wrap().gap_x(px(24.)).children(ticks);
        field(cx.text("copilot.scheduled.tools"), ticks, cx).into_any_element()
    }

    fn next(&self, cx: &App) -> Option<AnyElement> {
        let (zone, runs) = match self.preview.as_ref()? {
            Ok(runs) => runs,
            Err(why) => return Some(problem(why.clone(), cx).into_any_element()),
        };
        if runs.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let title = div().font_weight(MEDIUM);
        let title = title.says(cx.text("copilot.scheduled.preview"));
        let runs = runs.iter().map(|run| SharedString::from(run.clone()));
        let next = column()
            .relative()
            .px(px(16.))
            .py(px(12.))
            .gap(px(8.))
            .rounded(px(8.))
            .bg(paint.surface_container_low)
            .child(row().gap(px(4.)).child(title).child(format!("({zone})")))
            .child(
                row()
                    .flex_wrap()
                    .gap_x(px(24.))
                    .gap_y(px(4.))
                    .children(runs),
            );
        Some(next.named("next-runs").into_any_element())
    }
}

/// Fields beside each other, as many as there is room for.
fn grid(cells: Vec<AnyElement>) -> gpui::Div {
    row().items_start().flex_wrap().gap(px(16.)).children(cells)
}
fn cell(field: impl IntoElement) -> AnyElement {
    let cell = div().flex_1().flex_basis(px(204.)).min_w(px(180.));
    cell.child(field).into_any_element()
}

impl Render for Plan {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let labels = ["name", "prompt"].map(|name| cx.text(&format!("copilot.scheduled.{name}")));
        let [name, prompt] = labels;
        let words = input(&self.name, cx).aria_label(name.clone());
        let words = div().relative().child(words).named("name");
        let task = area(&self.prompt, cx).aria_label(prompt.clone());
        let task = div().relative().child(task).named("prompt");
        let leave = bare(press("leave-plan", "copilot.scheduled.cancel", cx), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Ends::Left)))
            .named("leave-plan");
        let make = press_first("confirm", "copilot.scheduled.create", cx)
            .loading(self.busy)
            .waits(!self.is_whole(cx), cx)
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .named("confirm");
        column()
            .id("plan")
            .role(Role::Form)
            .aria_label(cx.text("copilot.scheduled.formTitle"))
            .w_full()
            .gap(px(16.))
            .pt(px(18.))
            .border_t_1()
            .border_color(cx.paint().outline_variant)
            .child(field(name, words, cx))
            .child(field(prompt, task, cx))
            .child(grid(self.whens(cx)))
            .child(self.more(cx))
            .child(self.reads(cx))
            .children(self.next(cx))
            .children(self.problem.clone().map(|why| problem(why, cx)))
            .child(row().justify_to_end().gap(px(8.)).child(leave).child(make))
    }
}
