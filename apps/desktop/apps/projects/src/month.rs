//! The project's month: what lasts several days as one bar over them, and what does not fit behind a number.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Context, Div, Entity, IntoElement, MouseButton, MouseDownEvent,
    Pixels, Render, SharedString, Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, When, Words,
    cut::cut,
    open,
    parts::{
        Ask, Pressed, Worded, column, glyph, icon_button, measured, row, small_button, tiny_button,
    },
    tip::Tip,
};

use crate::{
    around::Around,
    axis::{State, between, day_of, days_of, state},
    days, details,
    gantt::{color_of, show},
    goal::{Goal, Record, zone},
    sources::{Item, Kind, start_of},
    work::Work,
};

/// Where the first line of a day begins, and how far it is from one to the next.
const TOP: f32 = 32.;
const LANE: f32 = 24.;
/// How wide the month is when its days have room for a number and no more.
const NARROW: f32 = 660.;

/// One bar in a week: the column it begins in, how many it covers and the line it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub item: usize,
    pub first: i32,
    pub days: i32,
    pub lane: usize,
    /// It goes on before or after the week.
    pub before: bool,
    pub after: bool,
}
/// The bars of a week, and everything of each of its days with how much of that had no room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Week {
    pub bars: Vec<Bar>,
    pub days: [(Vec<usize>, usize); 7],
}
/// Puts what the weeks hold into lines, what begins first and lasts longest before the rest. What finds no line free for
/// all its days of a week is counted on each of them.
pub fn weeks(
    items: &[Item],
    first: Date,
    count: usize,
    lanes: usize,
    zone: &TimeZone,
) -> Vec<Week> {
    let end = count as i32 * 7;
    let spans = items.iter().enumerate().filter_map(|(at, item)| {
        let (begins, ends) = days_of(item, zone)?;
        let (begins, ends) = (between(first, begins), between(first, ends));
        (ends >= 0 && begins < end).then_some((at, begins, ends))
    });
    let mut spans = spans.collect::<Vec<_>>();
    spans.sort_by_key(|(_, begins, ends)| ((*begins).max(0), -(*ends).min(end - 1)));
    let mut weeks = vec![Week::default(); count];
    // The last day each line of a week is taken on.
    let mut taken = vec![vec![-1; lanes]; count];
    for (item, begins, ends) in spans {
        let mut day = begins.max(0);
        let last = ends.min(end - 1);
        while day <= last {
            let at = (day / 7) as usize;
            let until = last.min(at as i32 * 7 + 6);
            let lane = taken[at].iter().position(|busy| *busy < day);
            if let Some(lane) = lane {
                taken[at][lane] = until;
                weeks[at].bars.push(Bar {
                    item,
                    first: day % 7,
                    days: until - day + 1,
                    lane,
                    before: begins < day,
                    after: ends > until,
                });
            }
            for on in day..=until {
                let (all, hidden) = &mut weeks[at].days[(on % 7) as usize];
                all.push(item);
                *hidden += usize::from(lane.is_none());
            }
            day = until + 1;
        }
    }
    weeks
}

/// Opens a task or an event.
type Opens = Rc<dyn Fn(&Item, &mut Window, &mut App)>;

pub struct Month {
    goal: Entity<Goal>,
    /// The open view, where there is one: its filter holds for what is read here too.
    work: Option<Entity<Work>>,
    around: Entity<Around>,
    /// The first day of the month that is shown.
    shown: Date,
    items: Vec<Item>,
    wide: Pixels,
    _heard: Subscription,
}
impl Month {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let today = cx.clock().now().date();
        let around = cx.new(|cx| Around::new(goal.clone(), cx));
        let heard = cx.observe(&around, |_, _, cx| cx.notify());
        Self {
            goal,
            work: None,
            around,
            shown: today.first_of_month(),
            items: vec![],
            wide: px(0.),
            _heard: heard,
        }
    }
    /// The same in an open view.
    pub fn within(mut self, work: Entity<Work>) -> Self {
        self.work = Some(work);
        self
    }
    pub fn show(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }
    /// The first day of the grid, on the day a week begins with here.
    fn begins(&self, cx: &App) -> Date {
        let first = cx.clock().first_day;
        let back = (self.shown.weekday().to_sunday_zero_offset() - first.to_sunday_zero_offset())
            .rem_euclid(7);
        self.shown.saturating_sub(i64::from(back).days())
    }
    pub fn turn(&mut self, to: Date, cx: &mut Context<Self>) {
        self.shown = to.first_of_month();
        cx.notify();
    }
    fn all(&self, cx: &App) -> Vec<Item> {
        let work = self.work.as_ref().map(|work| work.read(cx));
        let fits = |item: &Item| work.is_none_or(|work| work.model.matches(item, &work.view));
        self.around.read(cx).among(&self.items, fits)
    }
    fn opens(&self) -> Opens {
        let (goal, work) = (self.goal.clone(), self.work.clone());
        Rc::new(move |item, window, cx| match &work {
            Some(work) if item.kind == Kind::Task => details::open(work, &item.id, window, cx),
            _ => show(&goal, item, window, cx),
        })
    }

    fn draw_bar(&self, bar: &Bar, day: Date, item: &Item, cx: &App) -> AnyElement {
        let opens = self.opens();
        let shown = item.clone();
        let entry = entry(item, day, cx)
            .id(SharedString::from(format!(
                "bar {} {}",
                bar.first,
                item.key()
            )))
            .relative()
            .size_full()
            .px(px(7.))
            .text_size(px(12.))
            .line_height(px(21.))
            .truncate()
            .when(!bar.before, |bar| bar.rounded_s(px(6.)))
            .when(!bar.after, |bar| bar.rounded_e(px(6.)))
            // A click on a bar is not one on the day below it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| opens(&shown, window, cx));
        div()
            .absolute()
            .top(px(TOP + bar.lane as f32 * LANE + 2.))
            .starts_at(relative(bar.first as f32 / 7.))
            .w(relative(bar.days as f32 / 7.))
            .h(px(21.))
            .when(!bar.before, |place| place.ps(px(3.)))
            .when(!bar.after, |place| place.pe(px(6.)))
            .child(entry.named(format!("in the month {}", item.title)))
            .into_any_element()
    }
    fn draw_week(
        &self,
        (monday, week): (Date, &Week),
        items: &Rc<Vec<Item>>,
        high: f32,
        edits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let place = zone(cx);
        let today = cx.clock().now().date();
        let narrow = self.wide < px(NARROW);
        let deadline = self.goal.read(cx).ready().and_then(|goal| goal.deadline());
        let deadline = deadline.map(|at| day_of(at, &place));
        let on = |at: usize| monday.saturating_add((at as i64).days());
        let cells = (0..7).map(|at| {
            let day = on(at);
            let within = day.month() == self.shown.month();
            let number = row()
                .justify_center()
                .h(px(26.))
                .min_w(px(26.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(MEDIUM)
                .when(!within, |day| day.text_color(paint.on_surface_muted))
                .when(day == today, |day| {
                    day.bg(paint.primary).text_color(paint.on_primary)
                })
                .child(day.day().to_string());
            let due = (deadline == Some(day)).then(|| {
                let words = cx.text("projects.detail.deadline");
                let sign = div()
                    .id(("month deadline", at))
                    .absolute()
                    .top(px(6.))
                    .ends_at(px(if narrow { 1. } else { 5. }))
                    .tip(words.clone());
                if narrow {
                    return sign.size(px(6.)).rounded_full().bg(paint.error);
                }
                sign.max_w(relative(0.36))
                    .truncate()
                    .text_size(px(11.))
                    .line_height(px(20.))
                    .text_color(paint.error)
                    .child(cut(words))
            });
            let cell = column()
                .id(("month day", (day.day() as usize) + at * 100))
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .pt(px(3.))
                .items_center()
                .when(at < 6, |cell| {
                    cell.border_e_1().border_color(paint.outline_variant)
                })
                .when(!within, |cell| cell.bg(paint.surface_tonal.opacity(0.44)))
                .child(number)
                .children(due);
            if !edits {
                return cell.into_any_element();
            }
            let goal = self.goal.clone();
            cell.on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    // As in the calendar, one click is not yet an event.
                    if event.click_count == 2 {
                        days::plan(&goal, None, Some(day), window, cx);
                    }
                },
            )
            .named(format!("month day {day}"))
            .into_any_element()
        });
        let cells = cells.collect::<Vec<_>>();
        let bars = week.bars.iter().filter(|_| !narrow);
        let bars = bars.map(|bar| self.draw_bar(bar, on(bar.first as usize), &items[bar.item], cx));
        let bars = bars.collect::<Vec<_>>();
        let more = (0..7).filter_map(|at| {
            let (entries, hidden) = &week.days[at];
            let day = on(at);
            let count = if narrow { entries.len() } else { *hidden };
            if count == 0 {
                return None;
            }
            let (opens, all, entries) = (self.opens(), items.clone(), entries.clone());
            let ask = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let some = entries.iter().map(|at| all[*at].clone()).collect();
                list(day, some, opens.clone(), window, cx);
            };
            let place = div()
                .absolute()
                .starts_at(relative(at as f32 / 7.))
                .w(relative(1. / 7.));
            let id = ("more of", at);
            let name = format!("more of {day}");
            Some(if narrow {
                let words = [("date", cx.clock().day_of(day).into())];
                let count = tiny_button(id)
                    .h(px(28.))
                    .min_w(px(28.))
                    .accessibility_label(cx.text_with("projects.plan.dateItems", &words))
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
                    .label(count.to_string())
                    .on_click(ask);
                let place = place.top(px(TOP)).flex().justify_center();
                place.child(count.named(name))
            } else {
                let label = cx.text_with("projects.plan.more", &[("count", count.into())]);
                let more = tiny_button(id).ghost().label(label).on_click(ask);
                place.bottom(px(3.)).px(px(4.)).child(more.named(name))
            })
        });
        let more = more.collect::<Vec<_>>();
        div()
            .relative()
            .h(px(if narrow { 72. } else { high }))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(row().size_full().items_start().children(cells))
            .children(bars)
            .children(more)
            .into_any_element()
    }
}

/// Something of the month in the color of how it stands, with the time it begins on this day.
fn entry(item: &Item, day: Date, cx: &App) -> Div {
    let paint = cx.paint();
    let (color, ground) = (color_of(state(item), cx), paint.surface);
    let mix = |share: f32| ground.blend(color.opacity(share));
    let begins = |at: &i64| !item.all_day && *at >= start_of(day, &zone(cx));
    let words = match item.start.filter(begins) {
        Some(at) => {
            let time = cx.clock().time(at);
            let title = item.title.clone();
            cx.text_with(
                "projects.month.timed",
                &[("time", time.into()), ("title", title.into())],
            )
        }
        None => item.title.clone().into(),
    };
    let done = state(item) == State::Done;
    let ink = if done {
        paint.on_surface_variant
    } else {
        paint.on_surface
    };
    let side = BoxShadow::new(px(3.), px(0.), color).inset();
    div()
        .bg(mix(0.12))
        .shadow(vec![side])
        .text_color(ink)
        .font_weight(MEDIUM)
        .cursor_pointer()
        .hover(move |entry| entry.bg(mix(0.22)))
        .when(done, |entry| entry.line_through())
        .child(cut(words))
}
/// Everything of a day.
fn list(day: Date, all: Vec<Item>, opens: Opens, window: &mut Window, cx: &mut App) {
    let title = [("date", cx.clock().day_of(day).into())];
    let title = cx.text_with("projects.plan.dateItems", &title);
    let draw = move |_: &mut Window, cx: &mut App| {
        let lines = all.iter().map(|item| {
            let (opens, shown) = (opens.clone(), item.clone());
            entry(item, day, cx)
                .id(SharedString::from(item.key()))
                .aria_label(item.title.clone())
                .relative()
                .flex_none()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(6.))
                .pressed(cx.paint().focus_ring)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    opens(&shown, window, cx);
                })
                .named(format!("that day {}", item.title))
        });
        let lines = lines.collect::<Vec<_>>();
        column()
            .gap(px(6.))
            .max_h(px(480.))
            .overflow_y_scrollbar()
            .children(lines)
            .into_any_element()
    };
    Ask::new(title, cx.text("projects.panel.close"))
        .width(440.)
        .closes()
        .open(draw, |_, _| true, window, cx);
}

impl Render for Month {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let (first, place) = (self.begins(cx), zone(cx));
        let count = between(first, self.shown.last_of_month()) / 7 + 1;
        let end = first.saturating_add(i64::from(count * 7).days());
        let during = (start_of(first, &place), start_of(end, &place));
        self.around.update(cx, |around, cx| around.look(during, cx));
        let items = Rc::new(self.all(cx));
        let record = self.goal.read(cx).ready();
        let edits = record.as_ref().is_some_and(|goal| goal.editable());
        let edits = edits && days::there(&self.goal, cx);
        // A month of six weeks has less room for each.
        let tall = f32::from(ows_ui::frame::inner(window).size.height);
        let (lanes, high) = if count == 6 {
            (2, (tall * 0.11).clamp(108., 144.))
        } else {
            (3, (tall * 0.13).clamp(132., 160.))
        };
        let all = weeks(&items, first, count as usize, lanes, &place);
        let drawn = all.iter().enumerate().map(|(at, week)| {
            let monday = first.saturating_add((at as i64 * 7).days());
            self.draw_week((monday, week), &items, high, edits, cx)
        });
        let drawn = drawn.collect::<Vec<_>>();
        let heads = (0..7).map(|at| {
            let day = first.saturating_add(i64::from(at).days());
            div()
                .flex_1()
                .pt(px(8.))
                .text_center()
                .text_size(px(11.))
                .line_height(px(20.))
                .font_weight(MEDIUM)
                .text_color(paint.on_surface_variant)
                .child(cx.clock().weekday(day.weekday(), false).to_uppercase())
        });
        let heads = heads.collect::<Vec<_>>();
        let month = cx.clock().month_of(self.shown, true);
        let turn = |id: &'static str, icon: &str, label: &str, to: Date, cx: &mut Context<Self>| {
            icon_button(id, icon, cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| this.turn(to, cx)))
                .named(id)
        };
        let before = self.shown.saturating_sub(1.month());
        let after = self.shown.saturating_add(1.month());
        let calendar = record.and_then(|goal| goal.schedule_id.clone()).map(|id| {
            small_button("in-calendar")
                .ghost()
                .icon(glyph("open_in_new").size(px(16.)))
                .worded(cx.text("projects.calendar.open"))
                .on_click(move |_, window, cx| {
                    let to = Route::of(["calendar"]).with("projectCalendar", &id);
                    open(to, window, cx);
                })
                .named("in-calendar")
        });
        column()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(6.))
                    .child(
                        small_button("month-today")
                            .worded(cx.text("projects.month.today"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let today = cx.clock().now().date();
                                this.turn(today, cx);
                            }))
                            .named("month-today"),
                    )
                    .child(turn(
                        "month-before",
                        "chevron_left",
                        "projects.calendar.before",
                        before,
                        cx,
                    ))
                    .child(turn(
                        "month-after",
                        "chevron_right",
                        "projects.calendar.after",
                        after,
                        cx,
                    ))
                    .child(div().text_size(px(16.)).font_weight(MEDIUM).child(month))
                    .child(div().flex_1())
                    .children(calendar),
            )
            .child(
                column()
                    .relative()
                    .rounded(px(16.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .overflow_hidden()
                    .child(measured(
                        |this: &mut Self, room, cx| {
                            if std::mem::replace(&mut this.wide, room.width) != room.width {
                                cx.notify();
                            }
                        },
                        cx,
                    ))
                    .child(row().children(heads))
                    .children(drawn)
                    .named("month"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::ms;
    use jiff::civil::{Weekday, date};

    fn item(start: &str, end: &str) -> Item {
        Item {
            kind: Kind::Event,
            start: ms(&format!("2026-03-{start}T09:00:00Z")),
            end: ms(&format!("2026-03-{end}T10:00:00Z")),
            ..Item::default()
        }
    }

    #[test]
    fn what_shares_a_day_has_lines_of_its_own() {
        let monday = date(2026, 3, 2);
        assert_eq!(monday.weekday(), Weekday::Monday);
        let items = [
            item("03", "03"),
            item("01", "04"),
            item("05", "12"),
            item("20", "21"),
        ];
        let all = weeks(&items, monday, 2, 3, &TimeZone::UTC);
        let shown = |week: &Week| {
            let bars = week.bars.iter();
            let bars = bars.map(|bar| (bar.item, bar.first, bar.days, bar.lane));
            bars.collect::<Vec<_>>()
        };
        assert_eq!(shown(&all[0]), [(1, 0, 3, 0), (0, 1, 1, 1), (2, 3, 4, 0)]);
        // What goes on into the next week is there again, and what comes later is not.
        assert_eq!(shown(&all[1]), [(2, 0, 4, 0)]);
        let bars = &all[0].bars;
        assert!(bars[0].before && !bars[0].after);
        assert!(!bars[2].before && bars[2].after);
        assert!(all[1].bars[0].before && !all[1].bars[0].after);
    }

    #[test]
    fn what_has_no_room_is_counted_on_each_of_its_days() {
        let items = [
            item("02", "04"),
            item("02", "03"),
            item("03", "04"),
            item("04", "04"),
        ];
        let week = &weeks(&items, date(2026, 3, 2), 1, 2, &TimeZone::UTC)[0];
        assert_eq!(week.bars.len(), 3);
        // The third finds both lines taken on Tuesday. The fourth has the one that is free on Wednesday.
        let hidden = week.days.iter().map(|(_, hidden)| *hidden);
        assert_eq!(hidden.collect::<Vec<_>>(), [0, 1, 1, 0, 0, 0, 0]);
        assert_eq!(week.days[2].0, [0, 2, 3]);
        assert_eq!((week.bars[2].item, week.bars[2].lane), (3, 1));
    }
}
