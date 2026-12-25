//! What the day of notifications is drawn from: what is said of it, its hours, its apps and the one suggestion.

use super::{Day, Statistics, bar, drawn, list, share};
use crate::words;
use gpui::{AnyElement, App, Context, Div, Role, SharedString, Window, div, prelude::*, relative};
use gpui_component::tooltip::Tooltip;
use ows_api::notifications::attention_summary::Suggestion;
use ows_ui::{
    MEDIUM, Named, Paints, When, Words,
    cut::cut,
    desk::{Act, Size, Tints, act, figure, note, says, text, title as titled, u},
    look::over,
    marks, open,
    parts::{column, row, symbol},
    texts::grouped,
};

impl Statistics {
    /// The sentence of the day, and what else came. They lead to the list.
    pub(super) fn said(&self, day: &Day, tints: &Tints, cx: &App) -> Div {
        let (loud, quiet) = sentences(day, cx);
        let tip = cx.text("notices.desk.day.means");
        // On the small square places both stand in one line above the bars.
        let line = self.frame.compact && self.frame.size == Size::Medium;
        let first = titled(loud.clone(), if line { 1 } else { 2 }, &self.frame)
            .id("day")
            .role(Role::Link)
            .aria_label(loud)
            .when(!self.frame.sample, |place| place.tab_index(0))
            .cursor_pointer()
            .hover(|words| words.underline())
            .focus_visible(|words| words.underline())
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .when(!self.frame.sample, |words| {
                words.on_click(|_, window, cx| open(list(), window, cx))
            })
            .named("day-open");
        let second = text(quiet, if line { 1 } else { 2 }, tints);
        if line {
            row()
                .flex_none()
                .items_baseline()
                .justify_between()
                .gap(u(10.))
                .child(first.flex_none())
                .child(second)
        } else {
            column()
                .flex_none()
                .min_w_0()
                .child(first)
                .child(second.mt(u(2.)))
        }
    }

    /// The day by the hour: the strong part of a bar is what interrupted, the quiet rest what only went to the list.
    pub(super) fn hours(&self, day: &Day, now: i64, tints: &Tints, cx: &App) -> Div {
        let colors = Bars::of(tints, cx);
        let clock = cx.clock();
        let bars = day.hours.iter().map(|of| {
            let (all, loud) = bar(of, day);
            let hour = clock.hour(of.hour.clamp(0, 23) as i8);
            let given = [
                ("hour", hour.into()),
                ("count", of.interrupted.into()),
                ("quiet", of.quiet.into()),
            ];
            let tip = cx.text_with("notices.desk.day.hour", &given);
            let quiet = if of.hour > now {
                colors.ahead
            } else {
                colors.quiet
            };
            let fill = tints.fill;
            div()
                .id(("hour", of.hour as usize))
                .flex()
                .flex_col()
                .justify_end()
                .flex_1()
                .h_full()
                .hover(move |place| place.bg(fill))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(
                    column()
                        .w_full()
                        .h(relative(all))
                        .min_h(u(3.))
                        .children(parts(loud, colors.loud, quiet, true)),
                )
                .named(format!("hour {}", of.hour))
        });
        let bars: Vec<_> = bars.collect();
        let given = [
            ("total", day.total.into()),
            ("count", day.interrupted.into()),
        ];
        let numbers = !(self.frame.compact && self.frame.size == Size::Medium);
        column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .id("hours")
                    .role(Role::Image)
                    .aria_label(cx.text_with("notices.desk.day.chart", &given))
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(u(3.))
                    .children(bars),
            )
            .when(numbers, |hours| {
                hours.child(
                    div()
                        .flex_none()
                        .grid()
                        .grid_cols(4)
                        .pt(u(4.))
                        .children([0, 6, 12, 18].map(|hour| note(grouped(hour), 1, tints))),
                )
            })
    }

    /// Which apps they came from, the loudest first. `chips` is a mark and a number each, where there is no more room.
    pub(super) fn apps(
        &self,
        day: &Day,
        most: usize,
        chips: bool,
        tints: &Tints,
        window: &Window,
        cx: &App,
    ) -> Div {
        let colors = Bars::of(tints, cx);
        let shown = &day.apps[..day.apps.len().min(most)];
        let scale = shown.iter().map(|of| of.interrupted + of.quiet).max();
        let scale = scale.unwrap_or(1).max(1);
        let live = !self.frame.sample;
        let rows = shown.iter().map(|of| {
            let all = of.interrupted + of.quiet;
            let name = match of.app.as_str() {
                "requests" => cx.text("notices.desk.day.requests"),
                app => words::told_by(cx.language(), app),
            };
            let given = [
                ("app", name.as_ref().into()),
                ("count", of.interrupted.into()),
                ("quiet", of.quiet.into()),
            ];
            let tip = cx.text_with("notices.desk.day.app", &given);
            let read = tip.clone();
            let app = of.app.clone();
            let fill = tints.fill;
            let count = says(grouped(all), 1, 14., 20.)
                .flex_none()
                .font_weight(MEDIUM);
            let place = row()
                .id(SharedString::from(format!("app {app}")))
                .role(Role::Link)
                .aria_label(read)
                .when(!self.frame.sample, |place| place.tab_index(0))
                .min_w_0()
                .rounded(u(12.))
                .cursor_pointer()
                .hover(move |place| place.bg(fill))
                .focus_visible(move |place| place.bg(fill))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .when(live, |place| {
                    let app = app.clone();
                    place.on_click(move |_, window, cx| {
                        open(list().with("app", app.as_str()), window, cx);
                    })
                })
                .child(mark(&app, tints, window, cx));
            let place = if chips {
                place.h(u(44.)).mx(u(-4.)).px(u(4.)).gap(u(6.)).child(count)
            } else {
                let wide = all as f32 / scale as f32;
                let loud = share(of.interrupted, all);
                place.h(u(40.)).mx(u(-8.)).px(u(8.)).gap(u(10.)).child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(
                            row()
                                .h(u(27.5))
                                .gap(u(10.))
                                .child(div().flex_1().min_w_0().child(cut(name)))
                                .child(count),
                        )
                        .child(
                            row().h(u(12.5)).child(
                                div()
                                    .flex()
                                    .h(u(4.))
                                    .w(relative(wide))
                                    .min_w(u(6.))
                                    .children(parts(loud, colors.loud, colors.quiet, false)),
                            ),
                        ),
                )
            };
            place.named(format!("day-app {}", of.app))
        });
        let rows: Vec<_> = rows.collect();
        let apps = if chips { row().mb(u(-6.)) } else { column() };
        apps.flex_none().children(rows)
    }

    pub(super) fn icon(&self, day: &Day, tints: &Tints, cx: &App) -> AnyElement {
        let compact = self.frame.compact;
        let (loud, quiet) = sentences(day, cx);
        let count = [("count", day.interrupted.into())];
        let total = [("count", day.total.into())];
        // As on the page, the words may reach into the edge of the card rather than be cut off.
        let words = column()
            .flex_none()
            .whitespace_nowrap()
            .child(
                div()
                    .text_size(u(14.))
                    .line_height(u(20.))
                    .font_weight(MEDIUM)
                    .child(cx.text_with("notices.desk.day.times", &count)),
            )
            .when(!compact, |words| {
                words.child(
                    div()
                        .text_size(u(13.))
                        .line_height(u(18.))
                        .text_color(tints.soft)
                        .child(cx.text_with("notices.desk.day.total", &total)),
                )
            });
        let whole = if compact {
            column().gap(u(6.))
        } else {
            row().gap(u(14.))
        };
        whole
            .id("day")
            .role(Role::Link)
            .aria_label(format!("{loud}. {quiet}"))
            .when(!self.frame.sample, |place| place.tab_index(0))
            .flex_1()
            .m(u(-12.))
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(!self.frame.sample, |whole| {
                whole.on_click(|_, window, cx| open(list(), window, cx))
            })
            .child(figure(
                grouped(day.interrupted),
                self.frame.room().0 / 2.,
                &self.frame,
            ))
            .child(words)
            .named("day-open")
            .into_any_element()
    }

    /// Which part of a bar is which.
    pub(super) fn key(&self, tints: &Tints, cx: &App) -> Div {
        let colors = Bars::of(tints, cx);
        let one = |color, id: &str| {
            row()
                .gap(u(7.))
                .child(div().flex_none().size(u(10.)).rounded(u(2.)).bg(color))
                .child(note(cx.text(id), 1, tints))
        };
        let tip = cx.text("notices.desk.day.means");
        row()
            .flex_none()
            .flex_wrap()
            .gap_x(u(16.))
            .gap_y(u(2.))
            .child(
                one(colors.loud, "notices.desk.day.loud")
                    .id("loud")
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            )
            .child(one(colors.quiet, "notices.desk.day.listOnly"))
    }

    /// The one thing that would make the day quieter.
    pub(super) fn tip(&self, of: &Suggestion, tints: &Tints, cx: &mut Context<Self>) -> Div {
        let compact = self.frame.compact;
        let name = words::kind(cx.language(), &of.kind, None);
        let given = [
            ("kind", name.as_ref().into()),
            ("count", of.interrupted.into()),
            ("ignored", of.ignored.into()),
        ];
        let said = cx.text_with(
            if of.ignored == of.interrupted {
                "notices.desk.day.suggestAll"
            } else {
                "notices.desk.day.suggest"
            },
            &given,
        );
        let said = text(said, if compact { 2 } else { 3 }, tints).text_color(tints.on);
        let label = cx.text("notices.desk.day.silence");
        let kind = of.kind.clone();
        let button = act("day-silence", label, Act::Filled, &self.frame, tints)
            .icon("notifications_off")
            .busy(self.busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.silence(kind.clone(), name.clone(), window, cx);
            }));
        let tip = if compact {
            column().gap(u(8.)).pt(u(10.))
        } else {
            row().justify_between().gap(u(14.)).pt(u(14.))
        };
        tip.flex_none()
            .border_t_1()
            .border_color(tints.line)
            .child(said)
            .child(button)
    }
}

/// What interrupted, and what else came.
fn sentences(day: &Day, cx: &App) -> (SharedString, SharedString) {
    let loud = [("count", day.interrupted.into())];
    let quiet = [("count", day.quiet.into())];
    let second = if day.interrupted == 0 {
        "notices.desk.day.allQuiet"
    } else if day.quiet > 0 {
        "notices.desk.day.quiet"
    } else {
        "notices.desk.day.noneQuiet"
    };
    (
        cx.text_with("notices.desk.day.interrupted", &loud),
        cx.text_with(second, &quiet),
    )
}

/// The colors of the bars, the same two in every size.
struct Bars {
    loud: gpui::Hsla,
    quiet: gpui::Hsla,
    /// The hours that are still to come.
    ahead: gpui::Hsla,
}
impl Bars {
    fn of(tints: &Tints, cx: &App) -> Self {
        let on = cx.paint().on_surface;
        Self {
            loud: tints.mark,
            quiet: over(on, 0.18, tints.tile),
            ahead: over(on, 0.07, tints.tile),
        }
    }
}
/// The two parts of a bar, which is round at its ends: standing with the loud one on top, or lying with it first.
fn parts(loud: f32, first: gpui::Hsla, rest: gpui::Hsla, stands: bool) -> Vec<Div> {
    let round = u(2.);
    let part = |share: f32, color, begins: bool, ends: bool| {
        let part = div().flex_none().bg(color);
        match stands {
            true => part
                .w_full()
                .h(relative(share))
                .when(begins, |part| part.rounded_t(round))
                .when(ends, |part| part.rounded_b(round)),
            false => part
                .h_full()
                .w(relative(share))
                .when(begins, |part| part.rounded_l(round))
                .when(ends, |part| part.rounded_r(round)),
        }
    };
    let mut parts = vec![];
    if loud > 0. {
        parts.push(part(loud, first, true, loud >= 1.));
    }
    if loud < 1. {
        parts.push(part(1. - loud, rest, loud <= 0., true));
    }
    parts
}
/// An app's own mark. What comes from none has a plain sign.
fn mark(app: &str, tints: &Tints, window: &Window, cx: &App) -> AnyElement {
    let sign = match app {
        "todos" => "check_circle",
        "office" => "chat",
        app if marks::app_symbol(app) != marks::app_symbol("") => {
            return marks::app_mark(app, drawn(20., window), cx);
        }
        _ => "notifications",
    };
    symbol(sign)
        .flex_none()
        .size(u(20.))
        .text_color(tints.soft)
        .into_any_element()
}
