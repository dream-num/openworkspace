//! The head of the timeline with its days and events, its milestones, its tools and what its colors mean.

use std::{collections::BTreeMap, sync::Arc};

use gpui::{
    AnyElement, App, Context, CursorStyle, Div, Entity, Hsla, IntoElement, MouseButton,
    MouseDownEvent, PathBuilder, SharedString, Window, canvas, div, point, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use jiff::civil::{Date, Weekday};
use ows_api::projects::project_get::{Milestone, Project};
use ows_ui::{
    MEDIUM, Named, Paints, When, Words,
    cut::cut,
    open,
    parts::{Ask, Worded, bare, column, icon_button, quiet, row, signed, small_button, symbol},
    pieces::filter,
    tip::Tip,
};

use super::{
    DAYS, EVENTS, Gantt, Unscheduled,
    drag::Hold,
    draw::{colors, short},
};
use crate::{
    axis::{Axis, State, WIDTHS, days_of},
    bits::{short_day, short_time, wide_button},
    days, details,
    goal::{Goal, Record},
    plan::milestone,
    prefs::Prefs,
    sources::{Item, Kind},
    work::Work,
};

/// How wide a milestone is from corner to corner: ten pixels, turned on a corner.
const MARK: f32 = 14.;

impl Gantt {
    /// The days in sight and a few beside them.
    pub(super) fn days_seen(&self) -> (i32, i32) {
        let length = self.axis.as_ref().map_or(0, |axis| axis.length);
        let left = -f32::from(self.scroll.offset().x) / self.width();
        // Before it was drawn once its width is not known.
        let wide = self.placed.map_or(1200., f32::from) / self.width();
        let first = (left.floor() as i32 - 8).max(0);
        (first, ((left + wide).ceil() as i32 + 8).min(length))
    }
    /// What stands over the names: what the lines are, and how many.
    pub(super) fn draw_corner(&self, cx: &App) -> Div {
        let paint = cx.paint();
        let narrow = self.is_narrow();
        let count = div()
            .px(px(8.))
            .py(px(1.))
            .rounded(px(10.))
            .bg(paint.surface_tonal)
            .child(self.lines.len().to_string());
        let line = || {
            row()
                .w_full()
                .px(px(if narrow { 6. } else { 10. }))
                .gap(px(if narrow { 4. } else { 10. }))
                .border_b_1()
                .border_color(paint.outline_variant)
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
        };
        let events = self.events.then(|| {
            let sign = symbol("calendar_month").size(px(16.)).flex_none();
            line()
                .h(px(EVENTS))
                .children((!narrow).then(|| sign.text_color(paint.primary)))
                .child(cx.text("projects.plan.track"))
        });
        let names = line().h(px(DAYS)).font_weight(MEDIUM);
        column()
            .absolute()
            .left_0()
            .top_0()
            .border_r_1()
            .border_color(paint.outline_variant)
            .child(names.child(cx.text("projects.plan.title")).child(count))
            .children(events)
    }
    /// The events in the filter by the day they begin.
    fn buckets(&self, axis: &Axis, cx: &App) -> BTreeMap<i32, Vec<Item>> {
        let zone = &cx.clock().zone;
        let mut buckets: BTreeMap<i32, Vec<Item>> = BTreeMap::new();
        for item in self.items.iter().filter(|item| item.kind == Kind::Event) {
            let days = days_of(item, zone);
            if let Some(span) = days.and_then(|(first, last)| axis.span(first, last)) {
                buckets.entry(span.first).or_default().push(item.clone());
            }
        }
        buckets
    }
    pub(super) fn draw_head(&self, goal: &Project, axis: &Axis, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let clock = cx.clock();
        let (width, (from, to)) = (self.width(), self.days_seen());
        let creates = goal.editable();
        let chosen = match self.hold {
            Some(Hold::Days { first, last }) => first.min(last)..first.max(last) + 1,
            _ => 0..0,
        };
        let days = (from..to).map(|at| {
            let day = axis.at(at);
            let begins = day.day() == 1;
            let off = day.weekday().to_monday_zero_offset() > 4;
            let over = if begins {
                // Three letters are the short name in English, and no month is longer in Chinese.
                clock.month_of(day, false).chars().take(3).collect()
            } else {
                clock.weekday(day.weekday(), true)
            };
            let number = row()
                .justify_center()
                .size(px(23.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(MEDIUM)
                .text_color(paint.on_surface)
                .when(at == axis.today, |day| {
                    day.bg(paint.primary).text_color(paint.on_primary)
                })
                .child(day.day().to_string());
            let (line, color) = if begins {
                (paint.primary, paint.primary)
            } else {
                let share = if day.weekday() == Weekday::Monday {
                    1.
                } else {
                    0.62
                };
                (
                    paint.outline_variant.opacity(share),
                    paint.on_surface_variant,
                )
            };
            let cell = column()
                .id(("day", at as usize))
                .absolute()
                .top_0()
                .left(px(at as f32 * width))
                .w(px(width))
                .h(px(DAYS))
                .items_center()
                .justify_center()
                .gap(px(2.))
                .border_l_1()
                .border_color(line)
                .when(off, |cell| cell.bg(paint.surface_tonal.opacity(0.65)))
                .when(chosen.contains(&at), |cell| {
                    cell.bg(paint.primary_container)
                })
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .whitespace_nowrap()
                        .text_color(color)
                        .child(over),
                )
                .child(number);
            let date = short(day, cx);
            if !creates {
                return cell.tip(date).into_any_element();
            }
            let hint = cx.text_with("projects.plan.pickDay", &[("date", date.into())]);
            cell.cursor(CursorStyle::Crosshair)
                .hover(|cell| cell.bg(paint.primary_container))
                .when(self.hold.is_none(), |cell| cell.tip(hint))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        let hold = Hold::Days {
                            first: at,
                            last: at,
                        };
                        this.take_other(hold, event.position, cx);
                    }),
                )
                .named(format!("day {day}"))
                .into_any_element()
        });
        let days = days.collect::<Vec<_>>();
        let track = self.events.then(|| {
            let buckets = self.buckets(axis, cx).into_iter();
            let buckets = buckets.filter(|(at, _)| *at >= from && *at < to);
            let events = buckets.map(|(at, all)| self.draw_events(axis, at, all, cx));
            let events = events.collect::<Vec<_>>();
            div()
                .absolute()
                .top(px(DAYS))
                .left_0()
                .w_full()
                .h(px(EVENTS))
                .child(self.draw_columns(axis, (from, to), cx))
                .children(events)
        });
        // The line below runs along the days alone.
        let line = |top: f32| {
            let line = div().absolute().left_0().w_full().h(px(1.));
            line.top(px(top - 1.)).bg(paint.outline_variant)
        };
        div()
            .relative()
            .h_full()
            .w(px(axis.length as f32 * width))
            .children(days)
            .children(track)
            .child(line(DAYS))
            .children(self.events.then(|| line(DAYS + EVENTS)))
    }
    /// The columns of the days below the line of events.
    fn draw_columns(
        &self,
        axis: &Axis,
        (from, to): (i32, i32),
        cx: &App,
    ) -> impl IntoElement + use<> {
        let (paint, width) = (cx.paint(), self.width());
        let days = (from..to).map(|at| (at, axis.at(at).weekday().to_monday_zero_offset()));
        let days = days.collect::<Vec<_>>();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                for (at, weekday) in days {
                    let corner = bounds.origin + point(px(at as f32 * width), px(0.));
                    let mut fill = |wide: f32, color: Hsla| {
                        let room = gpui::size(px(wide), bounds.size.height);
                        window.paint_quad(gpui::fill(gpui::Bounds::new(corner, room), color));
                    };
                    if weekday > 4 {
                        fill(width, paint.surface_tonal.opacity(0.65));
                    }
                    let share = if weekday == 0 { 1. } else { 0.62 };
                    fill(1., paint.outline_variant.opacity(share));
                }
            },
        )
        .absolute()
        .size_full()
    }
    /// The events that begin on a day: the one there is, or how many.
    fn draw_events(
        &self,
        axis: &Axis,
        at: i32,
        all: Vec<Item>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let day = axis.at(at);
        let icon = if all.iter().any(|item| item.meets) {
            "videocam"
        } else {
            "calendar_month"
        };
        let some = all.len() > 1;
        let words = if some {
            let date = short(day, cx);
            let words = [("date", date.into()), ("count", all.len().into())];
            cx.text_with("projects.plan.scheduleDate", &words)
        } else {
            all[0].title.clone().into()
        };
        let roomy = self.zoom >= 2;
        let label = if some {
            Some(format!("+{}", all.len()))
        } else {
            roomy.then(|| all[0].title.clone())
        };
        let label = label.map(|label| div().min_w_0().truncate().child(cut(label)));
        let icon = (!some || roomy).then(|| symbol(icon).size(px(16.)).flex_none());
        row()
            .id(("events", at as usize))
            .role(gpui::Role::Button)
            .aria_label(words.clone())
            .absolute()
            .top(px((EVENTS - 1. - 26.) / 2.))
            .left(px(at as f32 * self.width() + 2.))
            .w(px(self.width() - 4.))
            .h(px(26.))
            .justify_center()
            .gap(px(4.))
            .rounded(px(7.))
            .border_1()
            .border_color(paint.success_container)
            .bg(paint.success_container)
            .text_color(paint.on_success_container)
            .text_size(px(12.))
            .hover(|events| events.border_color(paint.success))
            .cursor_pointer()
            .overflow_hidden()
            .tip(words)
            .on_click(
                cx.listener(move |this, _, window, cx| match all.as_slice() {
                    [one] => this.open(&one.clone(), window, cx),
                    all => list_day(&this.goal, day, all.to_vec(), window, cx),
                }),
            )
            .children(icon)
            .children(label)
            .named(format!("events of {day}"))
            .into_any_element()
    }
    pub(super) fn draw_mark(
        &self,
        mark: Milestone,
        at: i32,
        edits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let color = if mark.done {
            paint.success
        } else {
            paint.primary
        };
        let name = format!("mark {}", mark.title);
        let title = SharedString::from(mark.title.clone());
        let sign = div()
            .id(SharedString::from(format!("mark {}", mark.id)))
            .absolute()
            .left(px((at as f32 + 0.5) * self.width() - 11.))
            .top_0()
            .w(px(22.))
            .h(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .tip(title)
            .child(diamond(MARK, 2., color));
        if !edits {
            return sign.named(name).into_any_element();
        }
        sign.cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                milestone(&this.goal, Some(mark.clone()), window, cx);
            }))
            .named(name)
            .into_any_element()
    }

    pub(super) fn draw_tools(
        &self,
        goal: &Project,
        axis: &Axis,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let today = cx.clock().now().date();
        let month = cx.clock().month_of(self.center().unwrap_or(today), true);
        let tasks = self.goal.read(cx).tasks(cx);
        let undated = tasks.iter().filter(|task| task.start.is_none()).count();
        let undated = (undated > 0).then(|| {
            let words = cx.text("projects.plan.unscheduled");
            small_button("unscheduled")
                .ghost()
                .worded(format!("{words} \u{b7} {undated}"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Unscheduled)))
                .named("unscheduled")
        });
        let planned = goal.plan().baselines.is_some_and(|all| !all.is_empty());
        let compare = planned.then(|| {
            filter(
                "compare",
                cx.text("projects.plan.compare"),
                self.compare,
                cx,
            )
            .when(self.compare, |pill| signed(pill, "check"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.compare = !this.compare;
                this.arrange(cx);
            }))
            .named("compare")
        });
        let events = filter(
            "events-track",
            cx.text("projects.plan.track"),
            self.events,
            cx,
        );
        let events = signed(events, "calendar_month")
            .on_click(cx.listener(|this, _, _, cx| {
                this.events = !this.events;
                cx.notify();
            }))
            .named("events-track");
        let is_there = axis.holds(axis.today);
        let ink = cx.paint().primary;
        // A color of its own would stay on a button that can do nothing.
        let to_today = small_button("timeline-today")
            .when(is_there, |button| button.text_color(ink))
            .worded(cx.text("projects.month.today"))
            .disabled(!is_there)
            .on_click(cx.listener(|this, _, _, cx| {
                let today = this.axis.as_ref().map_or(0, |axis| axis.today);
                this.look_at(today as f32, cx);
            }));
        let fit = icon_button("fit", "filter_center_focus", cx.text("projects.plan.fit"))
            .text_color(ink)
            .on_click(cx.listener(|this, _, _, cx| this.fit(cx)));
        let out = icon_button("zoom-out", "zoom_out", cx.text("projects.plan.zoomOut"));
        let out = bare(out, cx)
            .disabled(self.zoom == 0)
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_zoom(this.zoom.saturating_sub(1), cx);
            }));
        let closer = icon_button("zoom-in", "zoom_in", cx.text("projects.plan.zoomIn"));
        let closer = bare(closer, cx)
            .disabled(self.zoom == WIDTHS.len() - 1)
            .on_click(cx.listener(|this, _, _, cx| this.set_zoom(this.zoom + 1, cx)));
        let wide = wide_button(
            &self.goal,
            "projects.plan.expand",
            "projects.plan.collapse",
            cx,
        );
        let month = div().text_size(px(16.)).font_weight(MEDIUM).child(month);
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(6.))
                    .child(to_today.named("timeline-today"))
                    .child(fit.named("fit"))
                    .child(month.ml(px(6.))),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(4.))
                    .child(events)
                    .children(undated)
                    .children(compare)
                    .child(out.named("zoom-out"))
                    .child(closer.named("zoom-in"))
                    .child(wide),
            )
    }
    pub(super) fn draw_key(&self, goal: &Project, cx: &App) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let line = |sign: AnyElement, label: SharedString| {
            row().gap(px(6.)).child(sign).child(quiet(label, cx))
        };
        let key = |how: State, label: &str| {
            let sign = div().w(px(12.)).h(px(8.)).rounded(px(3.));
            line(
                sign.bg(colors(how, cx).0).into_any_element(),
                cx.text(label),
            )
        };
        let planned = goal.plan().baselines.is_some_and(|all| !all.is_empty());
        let compared = (self.compare && planned).then(|| {
            let sign = div().w(px(12.)).h(px(6.)).rounded(px(3.));
            let sign = sign.bg(paint.on_surface_variant).into_any_element();
            line(sign, cx.text("projects.plan.baseline"))
        });
        let deadline = goal.deadline().map(|at| {
            let date = short_day(at, cx);
            let words = cx.text_with("projects.panel.deadline", &[("date", date.into())]);
            let words = quiet(words, cx).font_weight(MEDIUM);
            words.text_color(paint.error)
        });
        let due = diamond(12., 2., paint.primary).into_any_element();
        row()
            .flex_wrap()
            .gap_x(px(18.))
            .gap_y(px(4.))
            .child(key(State::Planned, "projects.plan.scheduled"))
            .child(key(State::Done, "projects.summary.done"))
            .child(key(State::Late, "projects.summary.overdue"))
            .child(key(State::Event, "projects.panel.kind.event"))
            .children(compared)
            .child(line(due, cx.text("projects.plan.landmark")))
            .children(deadline)
    }
}

/// The tasks of a project with the views on them, for a place that was given only the project.
fn work_of(goal: &Entity<Goal>, cx: &mut App) -> Entity<Work> {
    let id = goal.read(cx).id.clone();
    let prefs = cx.new(|cx| Prefs::new(&id, cx));
    cx.new(|cx| Work::new(goal.clone(), prefs, cx))
}
/// Opens what stands in the schedule: a task, an event with what Calendar says of it, or a room to meet in.
pub fn show(goal: &Entity<Goal>, item: &Item, window: &mut Window, cx: &mut App) {
    if item.kind == Kind::Task {
        let work = work_of(goal, cx);
        details::open(&work, &item.id, window, cx);
    } else if item.kind == Kind::Event && days::there(goal, cx) {
        let day = item.start.map(|at| cx.clock().at(at).date());
        let day = day.unwrap_or_else(|| cx.clock().now().date());
        let occurrence = item.route.as_ref().and_then(|to| to.get("occurrence"));
        days::look(goal, &item.id, occurrence, day, window, cx);
    } else if let Some(to) = item.route.as_ref().filter(|_| item.kind != Kind::Event) {
        open(to.clone(), window, cx);
    } else {
        days::say_event(item, window, cx);
    }
}
/// Everything of one day, where the day itself has no room for it.
fn list_day(goal: &Entity<Goal>, day: Date, all: Vec<Item>, window: &mut Window, cx: &mut App) {
    let (goal, all) = (goal.clone(), Arc::new(all));
    Ask::new(short(day, cx), cx.text("projects.panel.close"))
        .width(440.)
        .closes()
        .open(
            move |_, cx| {
                let paint = cx.paint();
                let lines = all.iter().map(|item| {
                    let (goal, shown) = (goal.clone(), item.clone());
                    let icon = match (item.kind, item.meets) {
                        (Kind::Task, _) => "checklist",
                        (_, true) => "videocam",
                        _ => "calendar_month",
                    };
                    let time = item.start.filter(|_| !item.all_day);
                    let time = time.map(|at| short_time(at, cx));
                    row()
                        .id(SharedString::from(item.key()))
                        .relative()
                        .flex_none()
                        .h(px(36.))
                        .gap(px(8.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|line| line.bg(paint.surface_hover))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            show(&goal, &shown, window, cx);
                        })
                        .child(symbol(icon).size(px(18.)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(ows_ui::cut::cut(item.title.clone())),
                        )
                        .children(time.map(|time| quiet(time, cx)))
                        .named(format!("that day {}", item.title))
                });
                let lines = lines.collect::<Vec<_>>();
                column()
                    .max_h(px(400.))
                    .overflow_y_scrollbar()
                    .children(lines)
                    .into_any_element()
            },
            |_, _| true,
            window,
            cx,
        );
}

/// A square on its corner, `wide` from one to the other. The corners are a little round.
pub(super) fn diamond(wide: f32, round: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (middle, half) = (bounds.center(), wide / 2.);
            let corners = [(0., -half), (half, 0.), (0., half), (-half, 0.)];
            let mut path = PathBuilder::fill();
            for (at, corner) in corners.iter().enumerate() {
                let (before, after) = (corners[(at + 3) % 4], corners[(at + 1) % 4]);
                // Where the round part of the corner begins and ends on its two sides.
                let share = round / (half * std::f32::consts::SQRT_2);
                let on = |other: (f32, f32)| {
                    let x = corner.0 + (other.0 - corner.0) * share;
                    let y = corner.1 + (other.1 - corner.1) * share;
                    middle + point(px(x), px(y))
                };
                if at == 0 {
                    path.move_to(on(before));
                } else {
                    path.line_to(on(before));
                }
                path.curve_to(on(after), middle + point(px(corner.0), px(corner.1)));
            }
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(wide))
}
