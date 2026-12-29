//! What else a view can be: how close its rows stand, what cuts and colors it, and what is counted.

use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{Worded, bare, column, input, row, small_button},
    pick::choice_line,
};

use super::criteria::{close, head};
use crate::{
    sources::Kind,
    work::{
        Work, label,
        model::{AGGREGATES, Put, View, is_numeric},
        popup::Drafts,
    },
};

pub struct Options {
    work: Entity<Work>,
    /// The most tasks a column is meant to have.
    limit: Entity<InputState>,
    /// The field of cycles whose rest goes on.
    cycle: String,
    focus: FocusHandle,
    _heard: Vec<Subscription>,
}
impl EventEmitter<DismissEvent> for Options {}
impl Drafts for Options {
    /// What is set in it holds at once.
    fn is_changed(&self, _: &App) -> bool {
        false
    }
}
impl Focusable for Options {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
type Set = fn(&mut View, Option<String>);

impl Options {
    pub fn new(work: Entity<Work>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let before = work.read(cx).view.column_limit;
        let before = before.map(|limit| limit.to_string()).unwrap_or_default();
        let limit = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("\u{2014}")
                .default_value(before)
        });
        let heard = vec![
            cx.observe(&work, |_, _, cx| cx.notify()),
            cx.subscribe(&limit, |this, limit, event, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let text = limit.read(cx).value();
                let number = text.trim().parse::<f64>().ok();
                let number = number.map(|number| number.clamp(1., 9999.).round() as i64);
                if number.is_some() || text.trim().is_empty() {
                    this.work.update(cx, |work, cx| {
                        work.update(|view| view.column_limit = number, cx);
                    });
                }
            }),
        ];
        Self {
            work,
            limit,
            cycle: String::new(),
            focus: cx.focus_handle(),
            _heard: heard,
        }
    }
    fn update(&self, change: impl FnOnce(&mut View), cx: &mut App) {
        self.work.update(cx, |work, cx| work.update(change, cx));
    }
    /// A line with its name before it and one of several values at its end.
    fn draw_choice(
        &self,
        id: &'static str,
        words: SharedString,
        value: &str,
        choices: Vec<(String, SharedString)>,
        set: impl Fn(&mut Self, String, &mut Context<Self>) + Clone + 'static,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let this = cx.entity();
        let choices = choices.into_iter().map(|(id, name)| (id, name, false));
        let choice = choice_line(
            id,
            words.clone(),
            &value.to_owned(),
            choices.collect(),
            false,
            move |value, _, cx| {
                let set = set.clone();
                this.update(cx, |this, cx| set(this, value, cx));
            },
        );
        line(words, choice)
    }
    fn draw_field(
        &self,
        id: &'static str,
        value: Option<&str>,
        set: Set,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let work = self.work.read(cx);
        let model = &work.model;
        let fits = |field: &str| match id {
            "colorBy" => !["owner", "parentTask", "person"].contains(&model.kind(field)),
            "sliceBy" => true,
            _ => ![work.group(), "parentTask"].contains(&field),
        };
        let fields = model.grouped.iter().filter(|field| fits(field));
        let fields = fields.map(|field| (field.clone(), model.name(field)));
        let choices = std::iter::once((String::new(), label("none", cx)))
            .chain(fields)
            .collect();
        let words = label(id, cx);
        self.draw_choice(
            id,
            words,
            value.unwrap_or_default(),
            choices,
            move |this, value, cx| {
                let value = Some(value).filter(|value| !value.is_empty());
                this.update(|view| set(view, value), cx);
            },
            cx,
        )
    }
    fn draw_sums(&self, cx: &Context<Self>) -> Vec<gpui::Div> {
        let work = self.work.read(cx);
        let view = work.view.clone();
        let measures = work.model.fields.iter().filter(|field| {
            is_numeric(&field.kind) || ["rollup", "formula"].contains(&field.kind.as_str())
        });
        let measures = measures.map(|field| (field.id.clone(), field.name.clone().into()));
        let measures = measures.collect::<Vec<(String, SharedString)>>();
        let mut hows = vec![("", "none"), ("completion", "completion")];
        if !measures.is_empty() {
            hows.extend(AGGREGATES.map(|how| (how, how)));
        }
        let hows = hows
            .into_iter()
            .map(|(id, name)| (id.to_owned(), label(name, cx)));
        let how = view.aggregate.clone().unwrap_or_default();
        let first = measures.first().map(|(id, _)| id.clone());
        let mut lines = vec![self.draw_choice(
            "aggregate",
            label("aggregate", cx),
            &how,
            hows.collect(),
            move |this, how, cx| {
                let first = first.clone();
                this.update(
                    |view| {
                        let measured = !["", "completion"].contains(&how.as_str());
                        let measure = view.measure.take().or(first);
                        view.measure = measure.filter(|_| measured);
                        view.aggregate = Some(how).filter(|how| !how.is_empty());
                    },
                    cx,
                );
            },
            cx,
        )];
        if !["", "completion"].contains(&how.as_str()) {
            lines.push(self.draw_choice(
                "measure",
                label("measure", cx),
                view.measure.as_deref().unwrap_or_default(),
                measures,
                |this, id, cx| this.update(|view| view.measure = Some(id), cx),
                cx,
            ));
        }
        lines
    }
    /// What was not finished in this cycle, and the button that takes it on to the next.
    fn draw_carry(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        let work = self.work.read(cx);
        let cycles = work
            .model
            .fields
            .iter()
            .filter(|field| field.kind == "cycle");
        let cycles = cycles.map(|field| (field.id.clone(), field.name.clone().into()));
        let cycles = cycles.collect::<Vec<(String, SharedString)>>();
        if !work.can_edit() || cycles.is_empty() {
            return vec![];
        }
        let near = work.model.relative.get(&self.cycle).cloned();
        let rest = near.map(|[_, current, next]| {
            let is_left = |item: &&crate::sources::Item| {
                item.kind == Kind::Task
                    && item.status == "open"
                    && work.model.values(item, &self.cycle).first() == Some(&current)
            };
            let left = work.items.iter().filter(is_left);
            (
                left.map(|item| item.id.clone()).collect::<Vec<_>>(),
                next.clone(),
            )
        });
        let is_busy = work.is_busy(cx);
        let choices = std::iter::once((String::new(), label("none", cx))).chain(cycles);
        let choice = self.draw_choice(
            "cycle",
            label("cycle", cx),
            &self.cycle.clone(),
            choices.collect(),
            |this, id, cx| {
                this.cycle = id;
                cx.notify();
            },
            cx,
        );
        let mut parts = vec![choice.into_any_element()];
        let Some((left, next)) = rest else {
            return parts;
        };
        let words = if left.is_empty() {
            "noCarry"
        } else {
            "carryHint"
        };
        parts.push(note(label(words, cx), cx).into_any_element());
        if left.is_empty() {
            return parts;
        }
        let words = format!("{} \u{b7} {}", label("carry", cx), left.len());
        let carry = bare(small_button("carry"), cx)
            .worded(words)
            .disabled(is_busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                let (left, next, cycle) = (left.clone(), next.clone(), this.cycle.clone());
                let options = cx.entity().downgrade();
                this.work.update(cx, |work, cx| {
                    let then = move |_: &mut Work, window: &mut Window, cx: &mut Context<Work>| {
                        window.defer(cx, move |_, cx| {
                            let _ = options.update(cx, |_, cx| cx.emit(DismissEvent));
                        });
                    };
                    work.change(left, &cycle, vec![next], Put::Stay, None, window, cx, then);
                });
            }))
            .named("carry");
        parts.push(row().px(px(6.)).child(carry).into_any_element());
        parts
    }
}
fn line(words: SharedString, end: impl IntoElement) -> gpui::Div {
    row()
        .justify_between()
        .gap(px(8.))
        .px(px(7.))
        .py(px(5.))
        .text_size(px(13.))
        .child(div().min_w_0().says(words))
        .child(div().flex_none().w(gpui::relative(0.54)).child(end))
}
fn note(words: SharedString, cx: &App) -> gpui::Div {
    div()
        .px(px(8.))
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(cx.paint().on_surface_variant)
        .says(words)
}
impl Render for Options {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let view = work.view.clone();
        let sets_stages = work.group() == "stage" && work.can_edit();
        let words = label("viewOptions", cx);
        let head = head("tune", words, cx)
            .child(close(cx))
            .border_b_1()
            .border_color(paint.outline_variant);
        let compact = (view.layout == "list").then(|| {
            row().px(px(7.)).py(px(7.)).child(
                Checkbox::new("compact")
                    .label(label("compact", cx))
                    .checked(view.compact == Some(true))
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.update(|view| view.compact = Some(on), cx);
                    }))
                    .named("compact"),
            )
        });
        let mut parts = vec![];
        if view.layout == "board" {
            let stages = sets_stages.then(|| {
                let work = self.work.clone();
                let button = small_button("stages")
                    .ghost()
                    .worded(label("stages", cx))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        cx.emit(DismissEvent);
                        let work = work.clone();
                        window.defer(cx, move |window, cx| {
                            crate::work::fields::open(&work, true, None, window, cx);
                        });
                    }))
                    .named("stages");
                row().py(px(4.)).child(button)
            });
            let swimlane = self.draw_field(
                "swimlane",
                view.swimlane.as_deref(),
                |view, field| view.swimlane = field,
                cx,
            );
            let name = label("columnLimit", cx);
            let limit = input(&self.limit, cx).aria_label(name.clone());
            let limit = div().relative().child(limit).named("column-limit");
            let limit = line(name, limit);
            parts.extend(stages);
            parts.extend([swimlane, limit, note(label("limitHint", cx), cx)]);
        }
        parts.push(self.draw_field(
            "sliceBy",
            view.slice_by.as_deref(),
            |view, field| view.slice_by = field,
            cx,
        ));
        parts.push(self.draw_field(
            "colorBy",
            view.color_by.as_deref(),
            |view, field| view.color_by = field,
            cx,
        ));
        parts.extend(self.draw_sums(cx));
        let carry = self.draw_carry(cx);
        let most = (ows_ui::frame::inner(window).size.height * 0.8).min(px(560.));
        column()
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .max_h(most)
            .text_color(paint.on_surface)
            .child(head)
            .child(
                column()
                    .id("options")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(2.))
                    .p(px(10.))
                    .children(compact)
                    .children(parts)
                    .children(carry),
            )
            .named("view-options")
    }
}

/// The values a view is cut by, each with how many tasks have it.
pub fn slices(work: &Entity<Work>, cx: &App) -> Option<impl IntoElement + use<>> {
    let paint = cx.paint();
    let state = work.read(cx);
    let by = state.view.slice_by.as_deref()?;
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for item in state.visible.iter() {
        let value = state.model.values(item, by).into_iter().next();
        *counts.entry(value.unwrap_or_default()).or_default() += 1;
    }
    let all = format!(
        "{} \u{b7} {}",
        cx.text("projects.plan.all"),
        state.visible.len()
    );
    let mut slices = vec![(None, SharedString::from(all))];
    let options = state.model.options(by).unwrap_or_default().iter();
    let options = options.map(|option| (option.id.clone(), option.name.clone()));
    let none = (String::new(), label("ungrouped", cx).to_string());
    for (id, name) in std::iter::once(none).chain(options) {
        let count = counts.get(&id).copied();
        if count.is_none() && state.slice.as_ref() != Some(&id) {
            continue;
        }
        let words = format!("{name} \u{b7} {}", count.unwrap_or_default());
        slices.push((Some(id), words.into()));
    }
    let now = state.slice.clone();
    let slices = slices.into_iter().map(|(id, words)| {
        let is_on = now == id;
        let named = format!("slice {}", id.as_deref().unwrap_or("all"));
        let next = id.filter(|_| !is_on);
        let work = work.clone();
        small_button(SharedString::from(named.clone()))
            .ghost()
            .h(px(32.))
            .px(px(12.))
            .rounded(px(8.))
            .text_color(match is_on {
                true => paint.on_primary_container,
                false => paint.on_surface_variant,
            })
            .when(is_on, |slice| slice.bg(paint.primary_container))
            .worded(words)
            .on_click(move |_, _, cx| {
                work.update(cx, |work, cx| work.cut(next.clone(), cx));
            })
            .named(named)
    });
    Some(
        row()
            .id("slices")
            .in_order()
            .overflow_x_scroll()
            .gap(px(4.))
            .text_size(px(13.))
            .child(
                div()
                    .flex_none()
                    .pe(px(4.))
                    .font_weight(MEDIUM)
                    .child(state.model.name(by)),
            )
            .children(slices.collect::<Vec<_>>()),
    )
}
