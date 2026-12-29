//! What a view shows and in what order: the conditions and the sorts, tried out before they hold.

use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    parts::{Worded, bare, column, glyph, icon_button, row, small_button, symbol},
    pick::choice_line,
};

use crate::work::{
    Work, label,
    model::{Choice, Field, Filter, Sort, View},
    popup::Drafts,
    value::Value,
};

const OPERATORS: [&str; 9] = [
    "is", "not", "contains", "empty", "filled", "before", "after", "today", "inWeek",
];
/// Whether a condition asks for no value beside it.
pub fn is_unary(op: &str) -> bool {
    matches!(op, "empty" | "filled" | "today" | "inWeek")
}
/// What a filter of a field can be set to: "me" and "this cycle" before what stands in the project.
pub fn offered(work: &Work, field: &str, cx: &App) -> Option<Vec<Choice>> {
    let options = work.model.options(field);
    let relative: &[(&str, &str)] = if work.model.kind(field) == "cycle" {
        &[
            ("@previous", "previous"),
            ("@current", "current"),
            ("@next", "next"),
        ]
    } else if field == "owner" {
        &[("@me", "mine")]
    } else {
        &[]
    };
    if relative.is_empty() {
        return options.map(<[Choice]>::to_vec);
    }
    let relative = relative.iter().map(|(id, name)| Choice {
        id: (*id).into(),
        name: label(name, cx).into(),
        color: "blue".into(),
    });
    Some(
        relative
            .chain(options.unwrap_or_default().iter().cloned())
            .collect(),
    )
}
fn is_day(work: &Work, field: &str) -> bool {
    matches!(field, "due" | "updated" | "createdAt" | "completedAt")
        || matches!(work.model.kind(field), "date" | "range")
}

/// A condition that is being set, with the control its value is given in.
struct Rule {
    filter: Filter,
    value: Entity<Value>,
    _heard: Subscription,
}
pub struct Criteria {
    work: Entity<Work>,
    is_sorting: bool,
    scope: String,
    any: bool,
    rules: Vec<Rule>,
    sorts: Vec<Sort>,
    /// The view as it was opened, with the condition that was asked for.
    begun: View,
    focus: FocusHandle,
}
impl EventEmitter<DismissEvent> for Criteria {}
impl Drafts for Criteria {
    fn is_changed(&self, cx: &App) -> bool {
        let (now, begun) = (self.draft(cx), &self.begun);
        now.scope != begun.scope
            || now.any != begun.any
            || now.filters != begun.filters
            || now.sorts != begun.sorts
    }
}
impl Focusable for Criteria {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

type Lines = Vec<(String, SharedString)>;

impl Criteria {
    /// The conditions of the open view, with a new one for `field` where that has none.
    pub fn filters(
        work: Entity<Work>,
        field: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut criteria = Self::sorts(work, cx);
        criteria.is_sorting = false;
        let mut filters = criteria.work.read(cx).view.filters.clone();
        if !field.is_empty() && !filters.iter().any(|one| one.field == field) {
            filters.push(rule(field, ""));
        }
        for filter in filters {
            criteria.add(filter, window, cx);
        }
        criteria.begun = criteria.draft(cx);
        criteria
    }
    pub fn sorts(work: Entity<Work>, cx: &mut Context<Self>) -> Self {
        let view = &work.read(cx).view;
        Self {
            is_sorting: true,
            scope: view.scope.clone(),
            any: view.any,
            rules: vec![],
            sorts: view.sorts.clone(),
            begun: view.clone(),
            focus: cx.focus_handle(),
            work,
        }
    }
    fn rule(&self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) -> Rule {
        let work = self.work.read(cx);
        let options = offered(work, &filter.field, cx);
        let field = if is_day(work, &filter.field) {
            Some(Field {
                kind: "date".into(),
                ..Field::default()
            })
        } else if options.is_some() {
            None
        } else {
            work.model.field(&filter.field).cloned()
        };
        let options = options.filter(|_| field.is_none());
        let before = Some(filter.value.clone()).filter(|value| !value.is_empty());
        let (name, before) = (label("value", cx), before.into_iter().collect());
        let value = cx.new(|cx| Value::new("filter", name, field, options, before, window, cx));
        let heard = cx.subscribe(&value, |this, value, _, cx| {
            let now = value.read(cx).read(cx).into_iter().next();
            let rule = this.rules.iter_mut().find(|rule| rule.value == value);
            if let Some(rule) = rule {
                rule.filter.value = now.unwrap_or_default();
                cx.notify();
            }
        });
        Rule {
            filter,
            value,
            _heard: heard,
        }
    }
    fn add(&mut self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) {
        let rule = self.rule(filter, window, cx);
        self.rules.push(rule);
        cx.notify();
    }
    /// The view as it would be.
    fn draft(&self, cx: &App) -> View {
        let mut view = self.work.read(cx).view.clone();
        if self.is_sorting {
            view.sorts = self.sorts.clone();
        } else {
            view.scope = self.scope.clone();
            view.any = self.any;
            view.filters = self.rules.iter().map(|rule| rule.filter.clone()).collect();
        }
        view
    }
    fn is_whole(&self) -> bool {
        let is_whole = |filter: &Filter| is_unary(&filter.op) || !filter.value.is_empty();
        self.is_sorting || self.rules.iter().all(|rule| is_whole(&rule.filter))
    }

    fn draw_filters(&self, fields: &Lines, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let this = cx.entity();
        let scopes = [
            ("", "projects.plan.all"),
            ("open", "projects.plan.focus"),
            ("task", "projects.panel.kind.task"),
            ("event", "projects.panel.kind.event"),
        ];
        let scopes = scopes
            .into_iter()
            .filter(|(id, _)| *id != "event" || work.view.layout != "board")
            .map(|(id, name)| (id.to_owned(), cx.text(name), false));
        let word = cx.text("projects.plan.filter");
        let scope = {
            let this = this.clone();
            choice_line(
                "filter-scope",
                word.clone(),
                &self.scope,
                scopes.collect(),
                false,
                move |scope, _, cx| {
                    this.update(cx, |this, cx| {
                        this.scope = scope;
                        cx.notify();
                    });
                },
            )
        };
        let scope = row()
            .gap(px(8.))
            .text_color(paint.on_surface_variant)
            .child(div().flex_none().child(word))
            .child(div().flex_1().min_w_0().child(scope));
        let rules = self.rules.iter().enumerate().map(|(at, rule)| {
            let filter = &rule.filter;
            let field = {
                let this = this.clone();
                let fields = fields.iter().cloned();
                let fields = fields.map(|(id, name)| (id, name, false)).collect();
                let id = format!("filter-field {at}");
                choice_line(
                    id,
                    label("field", cx),
                    &filter.field,
                    fields,
                    false,
                    move |id: String, window, cx| {
                        this.update(cx, |this, cx| {
                            this.rules[at] = this.rule(self::rule(&id, ""), window, cx);
                            cx.notify();
                        });
                    },
                )
            };
            let (is_day, is_chosen) = (
                is_day(work, &filter.field),
                offered(work, &filter.field, cx).is_some(),
            );
            let ops = OPERATORS.into_iter().filter(|op| match *op {
                "today" | "inWeek" => is_day,
                "before" | "after" | "contains" => !is_chosen,
                _ => true,
            });
            let ops = ops.map(|op| (op.to_owned(), label(op, cx), false));
            let op = {
                let this = this.clone();
                choice_line(
                    format!("filter-op {at}"),
                    label("operator", cx),
                    &filter.op,
                    ops.collect(),
                    false,
                    move |op, _, cx| {
                        this.update(cx, |this, cx| {
                            this.rules[at].filter.op = op;
                            cx.notify();
                        });
                    },
                )
            };
            let name = work.model.name(&filter.field);
            let gone = self.draw_gone(at, &name, cx);
            row()
                .gap(px(6.))
                .child(div().flex_1().min_w_0().child(field))
                .child(div().flex_1().min_w_0().child(op))
                .children((!is_unary(&filter.op)).then(|| {
                    div()
                        .flex_1()
                        .flex_grow(1.2)
                        .min_w_0()
                        .child(rule.value.clone())
                }))
                .child(gone)
        });
        let rules = rules.collect::<Vec<_>>();
        let add = small_button("add-filter")
            .ghost()
            .text_color(paint.primary)
            .icon(glyph("add").size(px(16.)))
            .worded(label("addFilter", cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.add(rule("state", "open"), window, cx);
            }))
            .named("add-filter");
        let presets = [("owner", "@me", "mine"), ("blocked", "yes", "blocked")];
        let presets = presets.map(|(field, value, name)| {
            let there = move |rule: &Rule| {
                let filter = &rule.filter;
                filter.field == field && filter.op == "is" && filter.value == value
            };
            let is_on = self.rules.iter().any(there);
            let (ground, ink) = match is_on {
                true => (paint.primary_container, paint.on_primary_container),
                false => (paint.surface_container_low, paint.on_surface_variant),
            };
            small_button(name)
                .ghost()
                .bg(ground)
                .text_color(ink)
                .worded(label(name, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    match this.rules.iter().position(there) {
                        Some(at) => {
                            this.rules.remove(at);
                            cx.notify();
                        }
                        None => this.add(rule(field, value), window, cx),
                    }
                }))
                .named(format!("preset {name}"))
        });
        column()
            .gap(px(8.))
            .child(scope)
            .children(rules)
            .child(row().flex_wrap().gap(px(5.)).child(add).children(presets))
            .into_any_element()
    }
    fn draw_sorts(&self, fields: &Lines, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let this = cx.entity();
        let hint = self.sorts.is_empty().then(|| {
            let words = match work.view.layout == "board" {
                true => "laneSort",
                false => "manualSort",
            };
            div()
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(label(words, cx))
        });
        let is_free = |id: &str, but: usize| {
            let mut others = self.sorts.iter().enumerate();
            !others.any(|(at, sort)| at != but && sort.field == id)
        };
        let lines = self.sorts.iter().enumerate().map(|(at, sort)| {
            let fields = fields.iter().filter(|(id, _)| is_free(id, at)).cloned();
            let fields = fields.map(|(id, name)| (id, name, false)).collect();
            let field = {
                let this = this.clone();
                let id = format!("sort-field {at}");
                let called = label("field", cx);
                choice_line(id, called, &sort.field, fields, false, move |id, _, cx| {
                    this.update(cx, |this, cx| {
                        this.sorts[at].field = id;
                        cx.notify();
                    });
                })
            };
            let ways = [(false, "asc"), (true, "desc")];
            let ways = ways.map(|(desc, name)| (desc, label(name, cx), false));
            let way = {
                let this = this.clone();
                choice_line(
                    format!("sort-way {at}"),
                    label("direction", cx),
                    &sort.desc,
                    ways.into(),
                    false,
                    move |desc, _, cx| {
                        this.update(cx, |this, cx| {
                            this.sorts[at].desc = desc;
                            cx.notify();
                        });
                    },
                )
            };
            let gone = self.draw_gone(at, &work.model.name(&sort.field), cx);
            row()
                .gap(px(6.))
                .child(div().flex_1().min_w_0().child(field))
                .child(div().flex_1().min_w_0().child(way))
                .child(gone)
        });
        let lines = lines.collect::<Vec<_>>();
        let next = fields.iter().find(|(id, _)| is_free(id, usize::MAX));
        let next = next.map(|(id, _)| id.clone());
        let add = bare(small_button("add-sort"), cx)
            .icon(glyph("add").size(px(16.)))
            .worded(label("addSort", cx))
            .disabled(next.is_none())
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(field) = next.clone() {
                    this.sorts.push(Sort { field, desc: false });
                    cx.notify();
                }
            }))
            .named("add-sort");
        column()
            .gap(px(8.))
            .children(hint)
            .children(lines)
            .child(row().child(add))
            .into_any_element()
    }
    fn draw_gone(
        &self,
        at: usize,
        name: &SharedString,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let words = format!("{} \u{b7} {name}", label("removeRule", cx));
        icon_button(("gone", at), "close", words)
            .flex_none()
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.is_sorting {
                    this.sorts.remove(at);
                } else {
                    this.rules.remove(at);
                }
                cx.notify();
            }))
            .named(format!("remove-rule {at}"))
    }
    fn draw_head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let (icon, words) = match self.is_sorting {
            true => ("swap_vert", "sort"),
            false => ("filter_list", "conditions"),
        };
        let this = cx.entity();
        let how = (!self.is_sorting).then(|| {
            let ways = [(false, "all"), (true, "any")];
            let ways = ways.map(|(any, name)| (any, label(name, cx)));
            ows_ui::pick::small_choice_button(
                "filter-match",
                &self.any,
                ways.into(),
                move |any, _, cx| {
                    this.update(cx, |this, cx| {
                        this.any = any;
                        cx.notify();
                    });
                },
            )
        });
        head(icon, label(words, cx), cx)
            .children(how)
            .child(close(cx))
            .border_b_1()
            .border_color(paint.outline_variant)
    }
}
/// The head of a panel under a tool: its sign and what it is for.
pub fn head(icon: &'static str, words: SharedString, cx: &App) -> gpui::Div {
    row()
        .flex_none()
        .gap(px(8.))
        .ps(px(16.))
        .pe(px(12.))
        .py(px(9.))
        .text_color(cx.paint().on_surface)
        .child(symbol(icon).size(px(18.)))
        .child(
            div()
                .flex_1()
                .text_size(px(14.))
                .font_weight(MEDIUM)
                .says(words),
        )
}
pub fn close<V: EventEmitter<DismissEvent>>(cx: &Context<V>) -> impl IntoElement + use<V> {
    icon_button("close-panel", "close", cx.text("ui.close"))
        .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
        .named("close-panel")
}
fn rule(field: &str, value: &str) -> Filter {
    Filter {
        field: field.into(),
        op: "is".into(),
        value: value.into(),
    }
}
impl Render for Criteria {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let fields = self.work.read(cx).model.filterable();
        let is_whole = self.is_whole();
        let count = is_whole.then(|| self.work.read(cx).count(&self.draft(cx)));
        let body = match self.is_sorting {
            true => self.draw_sorts(&fields, cx),
            false => self.draw_filters(&fields, cx),
        };
        let is_empty = match self.is_sorting {
            true => self.sorts.is_empty(),
            false => self.rules.is_empty() && self.scope.is_empty(),
        };
        let clear = small_button("clear-rules")
            .ghost()
            .when(!is_empty, |button| {
                button.text_color(paint.on_surface_variant)
            })
            .worded(label("clear", cx))
            .disabled(is_empty)
            .on_click(cx.listener(|this, _, _, cx| {
                if this.is_sorting {
                    this.sorts.clear();
                } else {
                    this.rules.clear();
                    this.scope.clear();
                    this.any = false;
                }
                cx.notify();
            }))
            .named("clear-rules");
        let apply = small_button("apply-rules")
            .primary()
            .h(px(34.))
            .worded(label("apply", cx))
            .disabled(!is_whole)
            .on_click(cx.listener(|this, _, _, cx| {
                let draft = this.draft(cx);
                this.work
                    .update(cx, |work, cx| work.update(|view| *view = draft, cx));
                cx.emit(DismissEvent);
            }))
            .named("apply-rules");
        let count = count.map_or_else(|| "\u{2014}".to_owned(), |count| count.to_string());
        let foot = row()
            .flex_none()
            .gap(px(8.))
            .px(px(16.))
            .py(px(11.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(
                row()
                    .relative()
                    .flex_1()
                    .gap(px(4.))
                    .text_color(paint.on_surface_variant)
                    .child(label("matches", cx))
                    .child(
                        div()
                            .font_weight(MEDIUM)
                            .text_color(paint.on_surface)
                            .says(count.clone()),
                    )
                    .named(format!("matches {count}")),
            )
            .child(clear)
            .child(apply);
        let most = (ows_ui::frame::inner(window).size.height * 0.8).min(px(660.));
        column()
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .max_h(most)
            .text_size(px(13.))
            .text_color(paint.on_surface)
            .child(self.draw_head(cx))
            .child(
                div()
                    .id("criteria")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(16.))
                    .py(px(14.))
                    .child(body),
            )
            .child(foot)
            .named("criteria")
    }
}
