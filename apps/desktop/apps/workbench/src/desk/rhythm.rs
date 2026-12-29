//! Workbench's own widget: twelve weeks of the person's recorded work, a square a day. The page's side is
//! `modules/workbench/client/desk/{RhythmWidget.tsx,rhythm.ts,rhythm.css}`.

use gpui::{
    ClickEvent, Context, Div, Hsla, IntoElement, Render, Rgba, Role, SharedString, Stateful,
    Window, div, prelude::*,
};
use jiff::{ToSpan, civil::Date, civil::Weekday, tz::TimeZone};
use ows_api::workbench::{ActivityList, ActivityListInput, activity_list::Fact};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words, Workspace, beside,
    desk::{Frame, Size, Tile, Tints, Widget, body, problem, says, u, waits},
    parts::{column, row},
    texts::grouped,
    tile,
    tip::Tip,
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    time::Duration,
};

pub const WIDGET: Widget = Widget {
    // In two parts: the test of the texts takes a whole one for the id of a text.
    id: concat!("workbench.", "rhythm"),
    app: "workbench",
    icon: "grid_on",
    color: 0x1a73_e8ff,
    label: "workbench.widget.rhythm.label",
    about: "workbench.widget.rhythm.description",
    view: tile!(RhythmTile),
};
const WEEKS: i64 = 12;

/// What was done, by day.
#[derive(Clone, Debug, PartialEq)]
struct Rhythm {
    /// From the first day of the first week to today.
    days: Vec<(Date, usize)>,
    weeks: i64,
    total: usize,
    /// What the current week holds so far: tasks, files and decisions.
    week: [usize; 3],
}

/// The first day of this week, how many weeks are shown, and the first day of the first: whole weeks, and no more than
/// the organization keeps.
fn shown(today: Date, first_day: Weekday, kept: i64) -> (Date, i64, Date) {
    let since = i64::from(today.weekday().since(first_day));
    let week = today.saturating_sub(since.days());
    let weeks = (kept / 7).clamp(1, WEEKS);
    (week, weeks, week.saturating_sub((7 * (weeks - 1)).days()))
}
/// A file that was saved many times in a day, or a conversation with many messages, is one piece of work that day.
fn rhythm(facts: &[Fact], zone: &TimeZone, today: Date, first_day: Weekday, kept: i64) -> Rhythm {
    let (week, weeks, from) = shown(today, first_day, kept);
    let mut by_day: HashMap<Date, HashSet<String>> = HashMap::new();
    let mut held: [BTreeSet<&str>; 3] = Default::default();
    for fact in facts {
        let Ok(at) = jiff::Timestamp::from_millisecond(fact.at) else {
            continue;
        };
        let date = at.to_zoned_datetime(zone.clone()).date();
        if date < from || date > today {
            continue;
        }
        let source = fact.source.as_str();
        let one = match source {
            "drive" | "chat" => format!("{source}{}", fact.id),
            _ => format!("{source},{},{},{}", fact.id, fact.action, fact.at),
        };
        by_day.entry(date).or_default().insert(one);
        if date < week {
            continue;
        }
        // The square keeps what was done that day. A task that is open again is not among the week's results.
        match source {
            "tasks" if fact.reopened != Some(true) => {
                held[0].insert(&fact.id);
            }
            "drive" => {
                held[1].insert(&fact.id);
            }
            "approvals" if fact.action != "submitted" => {
                held[2].insert(&fact.id);
            }
            _ => {}
        }
    }
    let count = |date: Date| by_day.get(&date).map_or(0, HashSet::len);
    let days: Vec<_> = from
        .series(1.day())
        .take_while(|date| *date <= today)
        .map(|date| (date, count(date)))
        .collect();
    Rhythm {
        total: days.iter().map(|(_, count)| count).sum(),
        days,
        weeks,
        week: held.map(|held| held.len()),
    }
}
/// Four depths of color above none. A quiet twelve weeks is not drawn as if one task were a busy day.
fn depth(count: usize, most: usize) -> usize {
    (count * 4).div_ceil(most.max(4)).min(4)
}
/// An unremarkable twelve weeks, for the dialogs: quiet weekends, one slow week, a busy end.
fn sample(mut rhythm: Rhythm) -> Rhythm {
    for (at, (_, count)) in rhythm.days.iter_mut().enumerate() {
        let (week, day) = ((at / 7) as f64, (at % 7) as f64);
        let much = 4. + 3.5 * (week * 1.7 + day * 2.3).sin() + at as f64 / 40.;
        *count = if at % 7 > 4 {
            0
        } else {
            much.round().max(0.) as usize
        };
    }
    rhythm.total = rhythm.days.iter().map(|(_, count)| count).sum();
    rhythm.week = [9, 14, 5];
    rhythm
}

pub struct RhythmTile {
    frame: Frame,
    read: Loaded<Rhythm>,
    today: Date,
}
impl Tile for RhythmTile {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            frame,
            read: Loaded::Waiting,
            today: cx.clock().now().date(),
        };
        if frame.sample {
            let clock = cx.clock();
            let none = rhythm(&[], &clock.zone, this.today, clock.first_day, 90);
            this.read = Loaded::Ready(sample(none));
        } else {
            this.look(cx);
            this.wait_for_midnight(cx);
        }
        this
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        self.frame = frame;
        cx.notify();
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.look(cx);
    }
}
impl RhythmTile {
    fn look(&mut self, cx: &mut Context<Self>) {
        let clock = cx.clock();
        let (zone, first_day) = (clock.zone.clone(), clock.first_day);
        let now = clock.now();
        self.today = now.date();
        let (_, _, from) = shown(self.today, first_day, WEEKS * 7);
        let Ok(from) = from.to_zoned_datetime(zone.clone()) else {
            return;
        };
        let has = |module| Workspace::of(cx).has(module);
        let sources = [
            ("tasks", "todos"),
            ("drive", "drive"),
            ("approvals", "approvals"),
            ("chat", "chat"),
        ];
        let sources = sources.into_iter().filter(|(_, module)| has(module));
        let input = ActivityListInput {
            from: from.timestamp().as_millisecond(),
            to: now.timestamp().as_millisecond() + 1,
            sources: sources.map(|(source, _)| source.to_owned()).collect(),
        };
        let today = self.today;
        cx.read::<ActivityList>("rhythm", input, move |this, answer, cx| {
            this.read.take(answer.map(|answer| {
                rhythm(
                    &answer.facts,
                    &zone,
                    today,
                    first_day,
                    answer.retention_days,
                )
            }));
            cx.notify();
        });
    }
    /// A new day has a square of its own.
    fn wait_for_midnight(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let minute = Duration::from_secs(60);
                cx.background_executor().timer(minute).await;
                let there = this.update(cx, |this, cx| {
                    if cx.clock().now().date() != this.today {
                        this.look(cx);
                    }
                });
                if there.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// A column a week, a square a day.
    fn draw_map(&self, rhythm: &Rhythm, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let compact = self.frame.compact;
        let (gap, corner) = if compact { (3., 2.) } else { (4., 4.) };
        let most = rhythm.days.iter().map(|(_, count)| *count).max();
        let most = most.unwrap_or(0);
        let given = [
            ("count", rhythm.total.into()),
            ("weeks", (rhythm.weeks as usize).into()),
        ];
        let weeks: Vec<_> = (rhythm.days.chunks(7).enumerate())
            .map(|(week, days)| {
                let square = |at: usize| {
                    let Some((date, count)) = days.get(at).copied() else {
                        // The days that are still to come leave their places free.
                        return div().flex_1().into_any_element();
                    };
                    let ground = washed(paint.success, paint.on_surface, depth(count, most));
                    div()
                        .id(("day", week * 7 + at))
                        .flex_1()
                        .rounded(u(corner))
                        .bg(ground)
                        .when(!self.frame.sample, |square| {
                            square.tip_with(move |cx| {
                                let clock = cx.clock();
                                let day = clock.weekday(date.weekday(), false);
                                let date = format!("{day}, {}", clock.date_of(date));
                                let given = [("date", date.into()), ("count", count.into())];
                                cx.text_with("workbench.rhythm.day", &given)
                            })
                        })
                        .into_any_element()
                };
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(u(gap))
                    .children((0..7).map(square))
            })
            .collect();
        div()
            .id("map")
            .role(Role::Image)
            .aria_label(cx.text_with("workbench.rhythm.total", &given))
            .along()
            .gap(u(gap))
            .children(weeks)
    }

    fn draw_small(&self, rhythm: &Rhythm, tints: &Tints, cx: &mut Context<Self>) -> Div {
        let (wide, _) = self.frame.room();
        let given = [
            ("count", rhythm.total.into()),
            ("weeks", (rhythm.weeks as usize).into()),
        ];
        let map = self.draw_map(rhythm, cx);
        let words = if rhythm.total == 0 {
            cx.text("workbench.rhythm.none")
        } else {
            cx.text_with("workbench.rhythm.total", &given)
        };
        let may_ask = rhythm.total > 0 && self.may_ask(cx);
        let said = words.clone();
        body(&self.frame, tints, false)
            .gap(u(12.))
            .when(self.frame.compact, |body| body.justify_between())
            .child(if self.frame.compact {
                map.flex_none().h(u(wide * 7. / rhythm.weeks as f32))
            } else {
                map.flex_1().min_h_0()
            })
            .child(
                says(words, 2, 14., 20.)
                    .font_weight(ows_ui::MEDIUM)
                    .id("total")
                    .when(may_ask, |total| {
                        asks(total, said)
                            .hover(|total| total.underline())
                            .focus_visible(|total| total.underline())
                    }),
            )
    }

    fn draw_wide(&self, rhythm: &Rhythm, tints: &Tints, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let compact = self.frame.compact;
        let (wide, high) = self.frame.room();
        let shape = rhythm.weeks as f32 / 7.;
        // The page measures by the whole desk here, and by the window in the dialogs.
        let desk = if self.frame.sample {
            f32::MAX
        } else {
            let (columns, apart) = (self.frame.columns, if compact { 10. } else { 14. });
            let taken = self.frame.size.span(columns).0 as f32;
            (self.frame.width + apart) * columns as f32 / taken - apart
        };
        let narrow = compact && desk <= 345.;
        let map = self.draw_map(rhythm, cx);
        let map = if compact {
            let map_wide = wide * if narrow { 0.53 } else { 0.58 };
            map.w(u(map_wide)).h(u(map_wide / shape)).self_center()
        } else {
            map.w(u((high * shape).min(wide * 0.54))).h_full()
        };
        let gap = if narrow {
            12.
        } else {
            (desk * 0.05).clamp(16., 40.)
        };
        let beside = if rhythm.total == 0 {
            // Three zeros say nothing: until something was recorded, the sentence stands in their place.
            says(cx.text("workbench.rhythm.none"), 4, 14., 20.)
                .font_weight(ows_ui::MEDIUM)
                .flex_1()
                .self_center()
                .into_any_element()
        } else {
            let (label, high) = if compact { (13., 15.) } else { (14., 20.) };
            let asked = if narrow { (13., 15.) } else { (14., 20.) };
            let rows = ["tasks", "files", "decisions"].into_iter().zip(rhythm.week);
            let counted = rows.clone().map(|(id, count)| {
                let what = cx.text(&format!("workbench.rhythm.{id}"));
                format!("{what}: {}", grouped(count as i64))
            });
            let counted: Vec<_> = counted.collect();
            let week = cx.text("workbench.rhythm.week");
            let said = format!("{week}, {}", counted.join(", "));
            let rows: Vec<_> = rows
                .enumerate()
                .map(|(at, (id, count))| {
                    row()
                        .items_baseline()
                        .justify_between()
                        .gap(u(12.))
                        .py(u(if compact { 3. } else { 5. }))
                        .when(at > 0, |row| {
                            row.border_t_1().border_color(paint.divider_soft)
                        })
                        .child(says(
                            cx.text(&format!("workbench.rhythm.{id}")),
                            2,
                            label,
                            high,
                        ))
                        .child(
                            div()
                                .flex_none()
                                .text_size(u(20.))
                                .line_height(u(28.))
                                .font_weight(ows_ui::MEDIUM)
                                .child(grouped(count as i64)),
                        )
                })
                .collect();
            let (fill, ring) = (tints.fill, paint.focus_ring);
            // The question is about the week, so all of the week's numbers ask it.
            column()
                .id("week")
                .relative()
                .flex_1()
                .min_w_0()
                .m(u(-8.))
                .p(u(7.))
                .border_1()
                .border_color(gpui::transparent_black())
                .rounded(u(8.))
                .justify_between()
                .gap(u(if compact { 2. } else { 8. }))
                .when(self.may_ask(cx), |week| {
                    asks(week, said)
                        .hover(move |week| week.bg(fill))
                        .focus_visible(move |week| week.border_color(ring))
                })
                .child(says(week, 1, asked.0, asked.1).text_color(tints.soft))
                .child(column().children(rows))
                .named("week")
                .into_any_element()
        };
        body(&self.frame, tints, false)
            .flex_row()
            .gap(u(gap))
            .child(map)
            .child(beside)
    }
    fn may_ask(&self, cx: &Context<Self>) -> bool {
        !self.frame.sample && Workspace::of(cx).has("copilot")
    }
}
/// Asks the secretary what the week held. The question waits in the composer for the person to send it.
/// `said` is what it shows, for a screen reader.
fn asks(what: Stateful<Div>, said: impl Into<SharedString>) -> Stateful<Div> {
    what.role(Role::Button)
        .aria_label(said)
        .tab_index(0)
        .cursor_pointer()
        .tip_with(|cx| cx.text("workbench.rhythm.ask"))
        .on_click(|_: &ClickEvent, window, cx| {
            let question = cx.text("workbench.rhythm.ask").to_string();
            beside::ask(Route::of(["copilot"]).with("prompt", question), window, cx);
        })
}
/// So much of the color, and the rest a trace of the ink, as the page mixes them.
fn washed(color: Hsla, ink: Hsla, depth: usize) -> Rgba {
    let share = [0., 0.26, 0.48, 0.72, 1.][depth];
    let (color, ink) = (color.to_rgb(), ink.to_rgb());
    let trace = 0.07 * (1. - share);
    let alpha = share + trace;
    let mix = |color: f32, ink: f32| (color * share + ink * trace) / alpha;
    Rgba {
        r: mix(color.r, ink.r),
        g: mix(color.g, ink.g),
        b: mix(color.b, ink.b),
        a: alpha,
    }
}

impl Render for RhythmTile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tints = self.frame.tints(cx);
        match &self.read {
            Loaded::Waiting => waits(cx).into_any_element(),
            Loaded::Failed(_) => {
                let retry = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.read = Loaded::Waiting;
                    this.look(cx);
                    cx.notify();
                });
                problem(&self.frame, retry, cx).into_any_element()
            }
            Loaded::Ready(rhythm) => {
                let rhythm = rhythm.clone();
                if self.frame.size == Size::Small {
                    self.draw_small(&rhythm, &tints, cx).into_any_element()
                } else {
                    self.draw_wide(&rhythm, &tints, cx).into_any_element()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn fact(source: &str, action: &str, id: &str, day: i8, hour: i8) -> Fact {
        let at = date(2026, 12, day).at(hour, 0, 0, 0);
        let at = at.to_zoned_datetime(TimeZone::UTC).unwrap();
        serde_json::from_value(serde_json::json!({
            "source": source, "action": action, "id": id, "at": at.timestamp().as_millisecond(),
        }))
        .unwrap()
    }
    fn of(facts: &[Fact], kept: i64) -> Rhythm {
        // A Friday.
        rhythm(
            facts,
            &TimeZone::UTC,
            date(2026, 12, 25),
            Weekday::Monday,
            kept,
        )
    }

    #[test]
    fn whole_weeks_are_shown_and_no_more_than_are_kept() {
        let all = of(&[], 180);
        assert_eq!((all.weeks, all.days.len()), (12, 11 * 7 + 5));
        assert_eq!(all.days[0].0.weekday(), Weekday::Monday);
        let few = of(&[], 30);
        assert_eq!((few.weeks, few.days.len()), (4, 3 * 7 + 5));
        assert_eq!(of(&[], 1).weeks, 1);
        let sunday = rhythm(&[], &TimeZone::UTC, date(2026, 12, 25), Weekday::Sunday, 7);
        assert_eq!(sunday.days[0].0, date(2026, 12, 20));
    }

    #[test]
    fn a_file_saved_many_times_in_a_day_is_one_piece_of_work() {
        let mut open_again = fact("tasks", "completed", "t2", 24, 9);
        open_again.reopened = Some(true);
        let facts = [
            fact("drive", "saved", "f", 24, 9),
            fact("drive", "saved", "f", 24, 15),
            fact("drive", "saved", "f", 25, 9),
            fact("tasks", "completed", "t1", 24, 9),
            open_again,
            fact("approvals", "submitted", "a", 23, 9),
            fact("approvals", "approved", "b", 23, 9),
            fact("chat", "sent", "c", 14, 9),
        ];
        let rhythm = of(&facts, 90);
        let count = |day| {
            let of_day = rhythm
                .days
                .iter()
                .find(|(at, _)| *at == date(2026, 12, day));
            of_day.unwrap().1
        };
        assert_eq!([count(14), count(23), count(24), count(25)], [1, 2, 3, 1]);
        assert_eq!(rhythm.total, 7);
        assert_eq!(rhythm.week, [1, 1, 1]);
    }

    #[test]
    fn a_quiet_day_is_not_drawn_as_a_busy_one() {
        assert_eq!(depth(0, 9), 0);
        assert_eq!(depth(1, 1), 1);
        assert_eq!(depth(4, 2), 4);
        assert_eq!([depth(1, 20), depth(10, 20), depth(20, 20)], [1, 2, 4]);
    }
}
