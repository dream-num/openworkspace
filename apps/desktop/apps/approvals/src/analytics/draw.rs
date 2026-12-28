//! The report itself: its controls, the numbers, the advice and the groups.

use super::{Analytics, FREQUENCIES, GROUPS, Group::*, average, label, ratio};
use crate::model::{Measure, Report};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Role, SharedString, div, prelude::*, px, relative,
};
use gpui_component::{Selectable, button::ButtonVariants};
use ows_ui::{
    Named, Paints, When, Words,
    money::number,
    parts::{
        Pressed, Worded, card, column, glyph, icon_button, quiet, row, small_button, tonal, waiting,
    },
    pick::choice_field,
};

impl Analytics {
    /// The time and what narrows it at the left, and the reports that were saved at the right.
    pub(super) fn draw_controls(&self, report: Option<&Report>, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (count, dated) = self.filter.update(cx, |filter, cx| {
            let counted = filter.counted(cx);
            let dated = counted.date_from.is_some() || counted.date_to.is_some();
            (filter.count(cx), dated)
        });
        let word = if count == 0 {
            cx.text("approvals.filter.toggle")
        } else {
            cx.text_with("approvals.filter.count", &[("count", count.into())])
        };
        let words = |words: SharedString| quiet(words, cx).text_size(px(14.));
        let range = (!dated).then(|| words(cx.text("approvals.report.range")));
        let days = report.map(|report| {
            let day = |ms: i64| cx.clock().at(ms).date().to_string();
            let (from, to) = (day(report.date_from), day(report.date_to));
            words(format!("{from} \u{2013} {to}").into())
        });
        let clear = (count > 0).then(|| {
            small_button("clear-filters")
                .ghost()
                .worded(cx.text("approvals.filter.clear"))
                .text_color(paint.primary)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.preset.clear();
                    let filter = this.filter.clone();
                    filter.update(cx, |filter, cx| filter.clear(window, cx));
                }))
                .named("clear-filters")
        });
        let presets = report.filter(|report| !report.presets.is_empty());
        let presets = presets.map(|report| self.draw_presets(report, cx));
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(12.))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        tonal(small_button("report-filters"), cx)
                            .icon(glyph("filter_list"))
                            .worded(word)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = !this.open;
                                cx.notify();
                            }))
                            .named("report-filters"),
                    )
                    .children(range)
                    .children(days)
                    .children(clear),
            )
            .children(presets)
    }
    fn draw_presets(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let mut choices = vec![(String::new(), cx.text("approvals.report.saved"))];
        choices.extend(report.presets.iter().map(|one| {
            let often = FREQUENCIES
                .iter()
                .find(|(id, _)| *id == one.frequency)
                .map_or("approvals.report.off", |(_, word)| word);
            let words = format!("{} \u{b7} {}", one.name, cx.text(often));
            (one.id.clone(), SharedString::from(words))
        }));
        let (this, presets) = (cx.entity(), report.presets.clone());
        let button = choice_field(
            "saved-reports",
            &self.preset,
            choices,
            move |id, window, cx| {
                this.update(cx, |this, cx| {
                    match presets.iter().find(|one| one.id == id) {
                        Some(preset) => this.take(preset.clone(), window, cx),
                        None => this
                            .filter
                            .clone()
                            .update(cx, |filter, cx| filter.clear(window, cx)),
                    }
                });
            },
        );
        let remove = (!self.preset.is_empty()).then(|| {
            icon_button(
                "remove-report",
                "delete",
                cx.text("approvals.report.remove"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx)))
            .named("remove-report")
        });
        row()
            .gap(px(8.))
            .child(div().w(px(230.)).child(button))
            .children(remove)
    }

    fn draw_numbers(&self, total: &Measure, cx: &App) -> Div {
        let paint = cx.paint();
        let count = |value: i64| SharedString::from(number(value as f64, 0));
        let numbers = [
            ("total", count(total.total)),
            ("pending", count(total.pending)),
            ("overdue", count(total.overdue)),
            ("average", average(total, cx)),
        ];
        let (narrow, few) = (self.narrow, if self.narrow { 2 } else { 4 });
        let tiles = numbers.into_iter().enumerate().map(|(at, (word, value))| {
            column()
                .min_w_0()
                .map(|tile| match narrow {
                    true => tile.gap(px(6.)).p(px(12.)),
                    false => tile.gap(px(8.)).p(px(18.)),
                })
                .rounded(px(8.))
                .map(|tile| match at {
                    0 => tile
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container),
                    _ => tile.bg(paint.surface_tonal),
                })
                .child(cx.text(&format!("approvals.report.{word}")))
                .child(
                    div()
                        .text_size(px(if narrow { 20. } else { 24. }))
                        .line_height(px(if narrow { 28. } else { 32. }))
                        .font_weight(ows_ui::MEDIUM)
                        .child(value),
                )
        });
        div()
            .grid()
            .grid_cols(few)
            .gap(px(if narrow { 8. } else { 12. }))
            .mb(px(if narrow { 4. } else { 12. }))
            .children(tiles)
    }
    /// What stands out: the step with the most that is late, and the template that comes back most.
    fn draw_advice(&self, report: &Report, cx: &App) -> Option<Div> {
        let late = report
            .stages
            .iter()
            .filter(|row| row.overdue > 0)
            .max_by_key(|row| row.overdue)
            .map(|row| {
                let step = label(row, Stages, cx);
                cx.text_with(
                    "approvals.author.backlog",
                    &[
                        ("step", step.as_ref().into()),
                        ("count", row.overdue.into()),
                    ],
                )
            });
        let back = report
            .templates
            .iter()
            .filter(|row| row.returned > 0)
            .max_by_key(|row| row.returned)
            .map(|row| {
                let template = label(row, Templates, cx);
                cx.text_with(
                    "approvals.author.returns",
                    &[
                        ("template", template.as_ref().into()),
                        ("count", row.returned.into()),
                    ],
                )
            });
        let words: Vec<_> = late.into_iter().chain(back).collect();
        (!words.is_empty()).then(|| {
            column()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(8.))
                .bg(cx.paint().surface_tonal)
                .text_color(cx.paint().on_surface_variant)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(cx.text("approvals.author.insights")),
                )
                .children(words)
        })
    }

    fn draw_lines(&self, report: &Report, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let rows = report.group(self.group);
        if rows.is_empty() {
            return row()
                .justify_center()
                .py(px(40.))
                .child(quiet(cx.text("approvals.report.empty"), cx).text_size(px(14.)))
                .into_any_element();
        }
        let most = rows.iter().map(|row| row.total).max().unwrap_or(1).max(1);
        // The columns of the page: the name 2.4, the number of requests 1.5, and the others 1 each.
        let cell = |share: f32| {
            let mut cell = div().flex_1().min_w_0();
            cell.style().flex_grow = Some(share);
            cell
        };
        let numbers = |texts: [SharedString; 5]| {
            let cells = texts.into_iter().enumerate();
            let cells = cells.map(|(at, text)| {
                cell(if at == 0 { 1.5 } else { 1. })
                    .text_right()
                    .child(text)
            });
            cells.collect::<Vec<_>>()
        };
        let line = || row().items_center().gap(px(12.)).py(px(14.));
        let words = ["total", "pending", "rate", "returned", "average"]
            .map(|word| cx.text(&format!("approvals.report.{word}")));
        let narrow = self.narrow;
        // Without a head over them the numbers say themselves what they are.
        let said = |at: usize, text: SharedString| {
            column()
                .min_w_0()
                .gap(px(4.))
                .child(quiet(words[at].clone(), cx))
                .child(text)
        };
        let head = words.clone();
        let head = line()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .child(cell(2.4).child(cx.text("approvals.report.name")))
            .children(numbers(head));
        let lines = rows.iter().enumerate().map(|(at, one)| {
            let name = label(one, self.group, cx);
            let share = if self.group == Categories {
                format!(" \u{b7} {}", ratio(one.total, report.total.total))
            } else {
                String::new()
            };
            let texts: [SharedString; 5] = [
                format!("{}{share}", number(one.total as f64, 0)).into(),
                number(one.pending as f64, 0).into(),
                ratio(one.overdue, one.pending).into(),
                number(one.returned as f64, 0).into(),
                average(one, cx),
            ];
            let leads = self.group != Stages && one.total > 0;
            let title: AnyElement = if leads {
                let one = one.clone();
                row()
                    .child(
                        div()
                            .id(("line", at))
                            .role(Role::Button)
                            .aria_label(name.clone())
                            .relative()
                            .min_w_0()
                            .font_weight(ows_ui::MEDIUM)
                            .text_color(paint.primary)
                            .hover(|name| name.underline())
                            .pressed(paint.focus_ring)
                            .child(name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.busy {
                                    this.follow_line(&one, cx);
                                }
                            }))
                            .named(format!("line {name}")),
                    )
                    .into_any_element()
            } else {
                div()
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(ows_ui::MEDIUM)
                    .child(name)
                    .into_any_element()
            };
            let bar = div()
                .h(px(6.))
                .w_full()
                .mt(px(6.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .child(
                    div()
                        .h_full()
                        .rounded(px(8.))
                        .bg(paint.primary)
                        .w(relative(one.total as f32 / most as f32)),
                );
            if narrow {
                let [total, rest @ ..] = texts;
                let rest = rest.into_iter().enumerate();
                let title = div().col_span(3).min_w_0().child(title).child(bar);
                return div()
                    .grid()
                    .grid_cols(4)
                    .gap(px(12.))
                    .py(px(14.))
                    .when(at > 0, |line| {
                        line.border_t_1().border_color(paint.outline_variant)
                    })
                    .child(title)
                    .child(said(0, total).items_end())
                    .children(rest.map(|(at, text)| said(at + 1, text)));
            }
            line()
                .border_t_1()
                .border_color(paint.outline_variant)
                .child(cell(2.4).child(title).child(bar))
                .children(numbers(texts))
        });
        let lines: Vec<_> = lines.collect();
        column()
            .children((!narrow).then_some(head))
            .children(lines)
            .into_any_element()
    }

    pub(super) fn draw_report(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let groups = GROUPS.map(|(group, word)| {
            let on = self.group == group;
            small_button(word)
                .ghost()
                .worded(cx.text(word))
                // The ground of what is chosen stays under the pointer.
                .selected(on)
                .map(|pill| match on {
                    true => pill
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container),
                    false => pill.text_color(paint.on_surface_variant),
                })
                .aria_selected(on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.group = group;
                    cx.notify();
                }))
                .named(word.trim_start_matches("approvals.report."))
        });
        let hint = if self.group == Stages {
            "approvals.report.stageHint"
        } else {
            "approvals.report.drill"
        };
        column()
            .gap(px(12.))
            .child(self.draw_numbers(&report.total, cx))
            .children(self.draw_advice(report, cx))
            .child(
                card(cx)
                    .map(|card| match self.narrow {
                        true => card.p(px(12.)),
                        false => card.px(px(20.)).pt(px(18.)).pb(px(6.)),
                    })
                    .child(row().flex_wrap().gap(px(4.)).children(groups))
                    .child(
                        quiet(cx.text(hint), cx)
                            .text_size(px(14.))
                            .mt(px(12.))
                            .mb(px(8.)),
                    )
                    .child(self.draw_lines(report, cx)),
            )
            .child(quiet(cx.text("approvals.report.note"), cx).text_size(px(14.)))
    }
    /// That another answer is on its way. The line keeps its place, so that nothing moves under the pointer.
    pub(super) fn draw_wait(&self, cx: &App) -> Div {
        div().h(px(3.)).children(self.busy.then(|| waiting(cx)))
    }
}
