//! How much of the day is still in one piece, and one press to keep it so. The page's is
//! `modules/calendar/client/FocusWidget.tsx`.

use super::{
    agenda::{AgendaDay, AgendaEvent, Gap, HOUR, WORKDAY, agenda_days, gaps},
    book::Book,
    ink::Tabular,
    tile::{link, now},
    words,
};
use crate::layout::{add_days, is_weekend};
use gpui::{
    Context, Div, Entity, IntoElement, Render, Role, SharedString, Subscription, Window, div,
    prelude::*,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Loaded, MEDIUM, Named, When, Words,
    desk::{
        Act, Frame, Size, Tile, Tints, act, body, does, figure_beside, head, note, problem, text,
        title, u, waits,
    },
    open,
    parts::{column, row, wide as words_wide},
};

/// Today and the next five working days.
const DAYS: i32 = 8;
/// The longest a single press keeps free; Calendar takes any other length.
const KEEP: i64 = 2 * HOUR;

/// What one day has: the stretches nobody has taken, and the ones already kept for oneself.
struct Read<'a> {
    kept: Vec<&'a AgendaEvent>,
    /// Free of meetings, and of those what is not kept yet.
    whole: Vec<Gap>,
    best: Option<Gap>,
    total: i64,
}
fn read(day: &AgendaDay, now: i64) -> Read<'_> {
    let kept = day.events.iter().filter(|one| one.focus && one.end > now);
    let meetings = day.events.iter().filter(|one| !one.focus);
    let whole = gaps(day.start, meetings, now);
    Read {
        kept: kept.collect(),
        best: longest(&gaps(day.start, &day.events, now)),
        total: whole.iter().map(|gap| gap.length()).sum(),
        whole,
    }
}
/// The first of the longest.
fn longest(free: &[Gap]) -> Option<Gap> {
    let mut best: Option<Gap> = None;
    for gap in free {
        if best.is_none_or(|best| gap.length() > best.length()) {
            best = Some(*gap);
        }
    }
    best
}
/// What one press keeps of a stretch.
fn piece(gap: Gap) -> Gap {
    Gap {
        end: gap.end.min(gap.start + KEEP),
        ..gap
    }
}

pub struct Focus {
    frame: Frame,
    book: Entity<Book>,
    _heard: Subscription,
}
impl Tile for Focus {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let book = Book::new("desk focus", frame.sample, cx);
        let heard = cx.observe(&book, |tile, _, cx| {
            tile.reach(cx);
            cx.notify();
        });
        let tile = Self {
            frame,
            book,
            _heard: heard,
        };
        tile.reach(cx);
        tile
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, _: &mut Context<Self>) {
        self.frame = frame;
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.book.update(cx, Book::read);
    }
}

impl Focus {
    fn reach(&self, cx: &mut Context<Self>) {
        let today = cx.clock().now().date();
        self.book
            .update(cx, |book, cx| book.look(today, add_days(today, DAYS), cx));
    }
    fn keep(&self, gap: Gap, window: &mut Window, cx: &mut Context<Self>) {
        let (title, gap) = (cx.text("calendar.eventKind.focusTime"), piece(gap));
        self.book.update(cx, |book, cx| {
            book.add(title.into(), (gap.start, gap.end), true, None, window, cx);
        });
    }
    fn release(&self, event: &AgendaEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.book
            .update(cx, |book, cx| book.release(event, window, cx));
    }

    /// The working hours of a day as one line: what is free, what is kept, and on today the time it is. `wide` is how
    /// long it is.
    fn draw_line(day: &AgendaDay, one: &Read, now: Option<i64>, wide: f32, tints: &Tints) -> Div {
        let (from, to) = (day.start + WORKDAY.0 * HOUR, day.start + WORKDAY.1 * HOUR);
        let at = |time: i64| ((time - from) as f32 / (to - from) as f32).clamp(0., 1.) * wide;
        let part = |start: i64, end: i64, color: gpui::Hsla| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(u(at(start)))
                .w(u(at(end) - at(start)))
                .rounded(u(4.))
                .bg(color)
        };
        let free = one.whole.iter();
        let free = free.map(|gap| part(gap.start, gap.end, tints.mark));
        let kept = one.kept.iter();
        let kept = kept.map(|event| part(event.start, event.end, tints.ink));
        let now = now.filter(|now| *now > from && *now < to).map(|now| {
            div()
                .absolute()
                .top(u(-4.))
                .bottom(u(-4.))
                .left(u(at(now)))
                .w(u(2.))
                .bg(tints.on)
        });
        div()
            .relative()
            .flex_none()
            .h(u(10.))
            .w(u(wide))
            .rounded(u(4.))
            .bg(tints.line)
            .children(free)
            .children(kept)
            .children(now)
    }

    /// Today: how many hours there are, or what is kept of them, with one press to change it.
    fn draw_now(
        &self,
        days: &[AgendaDay],
        now: i64,
        tints: &Tints,
        wide: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let (frame, compact) = (self.frame, self.frame.compact);
        let narrow = compact && frame.size == Size::Small;
        let busy = self.book.read(cx).busy;
        let one = read(&days[0], now);
        let under = one.kept.iter().find(|kept| kept.start <= now).copied();
        let next = under.or(one.kept.first().copied());
        // A day that has no room left offers the next one that has.
        let other = if one.best.is_none() {
            let mut ahead = days.iter().skip(1).filter(|day| !is_weekend(day.date));
            ahead.find_map(|day| {
                let one = read(day, now);
                Some((day, one.best?, one.total))
            })
        } else {
            None
        };
        let range = |gap: Gap| words::range(gap.start, gap.end, cx);
        let said =
            |id: &str, name: &str, value: SharedString| cx.text_with(id, &[(name, value.into())]);
        let top = if let Some(next) = next {
            let (above, words) = if under.is_some() {
                let time = words::clock(next.end, cx).into();
                let until = said("calendar.focusDesk.until", "time", time);
                (cx.text("calendar.focusDesk.under"), until)
            } else {
                let range = words::range(next.start, next.end, cx);
                (cx.text("calendar.focusDesk.kept"), range)
            };
            let route = next.route.clone();
            column()
                .min_w_0()
                .child(note(above, 1, tints))
                .child(
                    link("kept", words.clone(), tints.sample)
                        .hover(|words| words.underline())
                        .on_click(cx.listener(move |tile, _, window, cx| {
                            if !tile.frame.sample {
                                let route = route.clone();
                                window.defer(cx, move |window, cx| open(route, window, cx));
                            }
                        }))
                        .child(title(words, 1, &frame))
                        .named("kept"),
                )
                .when(!compact, |place| {
                    let more = cx.text("calendar.focusDesk.declines");
                    place.child(text(more, 2, tints).mt(u(5.)))
                })
        } else if one.total == 0 {
            let more = other.as_ref().filter(|_| !compact).map(|(day, _, total)| {
                cx.text_with(
                    "calendar.focusDesk.instead",
                    &[
                        ("day", words::weekday(day.date, cx).into()),
                        ("hours", words::hours(*total).into()),
                    ],
                )
            });
            column()
                .min_w_0()
                .child(title(cx.text("calendar.focusDesk.none"), 2, &frame))
                .children(more.map(|more| text(more, 2, tints).mt(u(5.))))
        } else {
            let hours = SharedString::from(words::hours(one.total));
            let unit = said("calendar.focusDesk.hours", "hours", hours.clone());
            let best = one.best.filter(|_| !narrow);
            let best = best.map(|best| said("calendar.focusDesk.longest", "range", range(best)));
            let place = div().flex().min_w_0().max_w_full();
            let place = if narrow {
                place.flex_col().items_start().gap(u(6.))
            } else {
                place.items_center().gap(u(16.))
            };
            place.child(figure_beside(hours, wide, &frame)).child(
                column()
                    .min_w_0()
                    .child(if narrow {
                        text(unit, 2, tints)
                    } else {
                        head(unit)
                    })
                    .children(best.map(|best| note(best, 1, tints))),
            )
        };
        let top = div()
            .flex()
            .flex_1()
            .min_h_0()
            .when(!narrow, |place| place.items_center())
            .child(top.named("focus-now"));

        let button = |id: &'static str, words: SharedString| {
            act(id, words, Act::Tonal, &frame, tints).off(busy)
        };
        let release = next.cloned().map(|next| {
            button("release", cx.text("calendar.focusDesk.release"))
                .on_click(cx.listener(move |tile, _, window, cx| tile.release(&next, window, cx)))
        });
        let keep = one.best.filter(|_| next.is_none()).map(|best| {
            let words = if compact {
                cx.text("calendar.focusDesk.keep")
            } else {
                said("calendar.focusDesk.keepRange", "range", range(piece(best)))
            };
            button("keep", words)
                .on_click(cx.listener(move |tile, _, window, cx| tile.keep(best, window, cx)))
        });
        let ahead = other.filter(|_| next.is_none()).map(|(day, best, _)| {
            let words = if compact {
                let day = words::short(day.date, cx).into();
                said("calendar.focusDesk.keepShort", "day", day)
            } else {
                cx.text_with(
                    "calendar.focusDesk.keepDay",
                    &[
                        ("day", words::weekday(day.date, cx).into()),
                        ("range", range(piece(best)).into()),
                    ],
                )
            };
            button("keep-ahead", words)
                .on_click(cx.listener(move |tile, _, window, cx| tile.keep(best, window, cx)))
        });
        let line = (!narrow).then(|| Self::draw_line(&days[0], &one, Some(now), wide, tints));
        let below = does(&frame)
            .children(release)
            .children(keep)
            .children(ahead);
        [Some(top), line, Some(below)]
            .into_iter()
            .flatten()
            .collect()
    }

    /// The working days after today, each kept or given back by a press on it.
    fn draw_ahead(
        &self,
        days: &[AgendaDay],
        now: i64,
        tints: &Tints,
        wide: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let busy = self.book.read(cx).busy;
        let ahead = days.iter().skip(1).filter(|day| !is_weekend(day.date));
        let ahead: Vec<_> = ahead.map(|day| (day, read(day, now))).collect();
        let ahead: Vec<_> = (ahead.into_iter())
            .map(|(day, one)| {
                let said = match one.kept.first() {
                    Some(kept) => words::range(kept.start, kept.end, cx),
                    None => cx.text_with(
                        "calendar.focusDesk.short",
                        &[("hours", words::hours(one.total).into())],
                    ),
                };
                (day, one, said)
            })
            .collect();
        // As wide as the longest of them needs, so that the lines of all days end together. Figures are all as wide as a
        // nought here.
        let longest = ahead.iter().map(|(.., said)| {
            words_wide(
                &said.replace(|it: char| it.is_ascii_digit(), "0"),
                13.,
                MEDIUM,
                cx,
            )
        });
        let times = longest.fold(104_f32, f32::max).ceil();
        let ahead = ahead.into_iter().enumerate().map(|(at, (day, one, said))| {
            let kept = one.kept.first().copied().cloned();
            let (best, free) = (one.best, kept.is_none());
            let range = |start: i64, end: i64| words::range(start, end, cx);
            let name = words::day(day.date, cx);
            let offer = |id: &str, range: SharedString| {
                cx.text_with(
                    id,
                    &[("day", name.as_str().into()), ("range", range.into())],
                )
            };
            let does = match (&kept, best.map(piece)) {
                (Some(kept), _) => {
                    let range = range(kept.start, kept.end);
                    Some(offer("calendar.focusDesk.releaseOn", range))
                }
                (None, Some(best)) => {
                    let range = range(best.start, best.end);
                    Some(offer("calendar.focusDesk.keepOn", range))
                }
                (None, None) => None,
            };
            let fill = tints.fill;
            let short = SharedString::from(words::short(day.date, cx));
            let line = Self::draw_line(day, &one, None, wide - 36. - times - 24., tints);
            let day_row = row()
                .id(("focus-day", at))
                .role(Role::Button)
                .aria_label(does.clone().unwrap_or(short.clone()))
                .relative()
                .size_full()
                .gap(u(12.))
                .text_size(u(13.))
                .line_height(u(18.))
                .child(div().flex_none().w(u(36.)).child(short))
                .child(line)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_end()
                        .w(u(times))
                        .whitespace_nowrap()
                        .tabular()
                        .map(|said| {
                            if free {
                                said.text_color(tints.soft)
                            } else {
                                said.text_color(tints.ink).font_weight(MEDIUM)
                            }
                        })
                        .child(said),
                )
                .when_some(does.filter(|_| !busy), |day, does| {
                    day.when(!tints.sample, |day| day.tab_index(0))
                        .cursor_pointer()
                        .hover(move |day| day.bg(fill))
                        .focus_visible(move |day| day.bg(fill))
                        .tooltip(move |window, cx| Tooltip::new(does.clone()).build(window, cx))
                        .on_click(cx.listener(move |tile, _, window, cx| {
                            if let Some(kept) = &kept {
                                tile.release(kept, window, cx);
                            } else if let Some(best) = best {
                                tile.keep(best, window, cx);
                            }
                        }))
                })
                .named(format!("focus {}", day.date));
            div()
                .flex_1()
                .min_h_0()
                .when(at > 0, |place| place.border_t_1().border_color(tints.line))
                .child(day_row)
        });
        ahead.collect()
    }
}

impl Render for Focus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (frame, plain) = (self.frame, self.frame.tints(cx));
        let events = match &self.book.read(cx).events {
            Loaded::Ready(events) => events.clone(),
            Loaded::Waiting => return body(&frame, &plain, false).child(waits(cx)),
            Loaded::Failed(_) => {
                let retry = cx.listener(|tile: &mut Self, _, _, cx| {
                    tile.book.update(cx, Book::retry);
                });
                return body(&frame, &plain, false).child(problem(&frame, retry, cx));
            }
        };
        let (now, clock) = (now(cx), cx.clock());
        let days = agenda_days(&events, &clock.zone, clock.now().date(), DAYS);
        let room = frame.room().0;
        if frame.size == Size::Small || frame.compact {
            let under = days[0].events.iter();
            let mut under = under.filter(|one| one.focus && one.start <= now && one.end > now);
            // While it is under way the card itself says so.
            let tints = if under.next().is_some() {
                frame.solid(cx)
            } else {
                plain
            };
            let shown = self.draw_now(&days, now, &tints, room, cx);
            return body(&frame, &tints, false).gap(u(10.)).children(shown);
        }
        let left = column()
            .flex_none()
            .w(u(320.))
            .gap(u(10.))
            .children(self.draw_now(&days, now, &plain, 320., cx));
        // The room beside it, without the gap, the line and the room after that.
        let wide = room - 320. - 28. - 28. - 1.;
        let right = column()
            .flex_1()
            .min_w_0()
            .pl(u(28.))
            .border_l_1()
            .border_color(plain.line)
            .children(self.draw_ahead(&days, now, &plain, wide, cx));
        body(&frame, &plain, false).child(
            div()
                .flex()
                .size_full()
                .min_h_0()
                .gap(u(28.))
                .child(left)
                .child(right),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(from: i64, to: i64) -> Gap {
        Gap {
            start: from * HOUR,
            end: to * HOUR,
        }
    }
    #[test]
    fn the_first_of_the_longest_stretches_is_offered_for_two_hours_at_most() {
        assert_eq!(
            longest(&[gap(9, 11), gap(12, 15), gap(15, 18)]),
            Some(gap(12, 15))
        );
        assert_eq!(longest(&[]), None);
        assert_eq!(piece(gap(12, 15)), gap(12, 14));
        assert_eq!(piece(gap(9, 10)), gap(9, 10));
    }
}
