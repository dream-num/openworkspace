//! The widget in its smaller sizes: one ring, three rings with their figures, and each project as a road with its
//! milestones on it.

use super::{
    Progress, percent,
    reckon::{Mark, Stand},
    short,
};
use crate::axis::between;
use gpui::{
    App, Context, Div, ElementId, Hsla, Role, SharedString, Stateful, div, prelude::*, relative,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Look, MEDIUM, Named, Route, Words,
    desk::{Tints, check, head, mixed, note, rings, rings_apart, says, shaded, title, u},
    look::over,
    open,
    parts::{column, row, symbol},
};

/// The colors of one project. What is solid keeps 4.5:1 with what is written on it, on both grounds.
#[derive(Clone, Copy)]
pub(super) struct Tone {
    pub solid: Hsla,
    /// On the card itself, where a dark one asks for a lighter color.
    pub point: Hsla,
    pub pale: Hsla,
}
pub(super) fn tone(at: usize, tints: &Tints, cx: &App) -> Tone {
    let hue = tints.hue(at);
    let solid = shaded(hue, |_, chroma| (0.53, chroma));
    Tone {
        solid,
        point: if cx.global::<Look>().dark {
            shaded(hue, |_, chroma| (0.76, chroma))
        } else {
            solid
        },
        pale: over(tints.on, 0.09, tints.tile),
    }
}

/// What comes next, and where nothing is planned, what is missing.
pub(super) struct Next {
    pub title: SharedString,
    pub note: SharedString,
    pub mark: Option<Mark>,
}

/// What leads to a place of the workspace. In the dialogs it leads nowhere.
fn leads(id: impl Into<ElementId>, route: Route, sample: bool) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Link)
        .relative()
        .min_w_0()
        .rounded(u(8.))
        .when(!sample, |link| link.tab_index(0))
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            if !sample {
                open(route.clone(), window, cx);
            }
        })
}
/// Words that are underlined with the pointer on what they lead by.
fn led(words: impl Into<SharedString>, group: &'static str) -> Div {
    head(words).group_hover(group, |head| head.text_decoration_1().underline())
}
fn place(stand: &Stand) -> Route {
    Route::of(["projects", "p", &stand.id])
}
pub(super) fn plan(stand: &Stand) -> Route {
    place(stand).with("section", "progress")
}
/// A white disc with a check: what was reached.
pub(super) fn reached(size: f32, icon: Option<f32>, tone: &Tone) -> Div {
    row()
        .flex_none()
        .justify_center()
        .size(u(size))
        .rounded_full()
        .bg(gpui::white())
        .text_color(tone.solid)
        .children(icon.map(|icon| symbol("check").size(u(icon))))
}

impl Progress {
    pub(super) fn when(&self, date: jiff::civil::Date, cx: &App) -> SharedString {
        let days = i64::from(between(self.today, date));
        let id = if days < 0 {
            "projects.desk.late"
        } else {
            "projects.desk.due"
        };
        let given = [
            ("days", days.abs().into()),
            ("date", short(date, cx).into()),
        ];
        cx.text_with(id, &given)
    }
    pub(super) fn next_of(&self, stand: &Stand, cx: &App) -> Next {
        if let Some(mark) = stand.next() {
            return Next {
                title: mark.title.clone().into(),
                note: self.when(mark.date, cx),
                mark: Some(mark),
            };
        }
        let due = stand.deadline.map(|last| {
            let date = short(last, cx).into();
            cx.text_with("projects.desk.deadline", &[("date", date)])
        });
        let plain = |title: SharedString, note: Option<SharedString>| Next {
            title,
            note: note.unwrap_or_default(),
            mark: None,
        };
        let tasks = stand.tasks.as_ref().filter(|tasks| tasks.total > 0);
        if (stand.plan.as_ref()).is_some_and(|plan| !plan.milestones.is_empty()) {
            plain(cx.text("projects.desk.allReached"), due)
        } else if let Some(tasks) = tasks {
            match &tasks.next {
                Some(next) => {
                    let left = (tasks.total - tasks.done).into();
                    let left = cx.text_with("projects.desk.tasksLeft", &[("count", left)]);
                    plain(next.clone().into(), Some(left))
                }
                None => plain(cx.text("projects.desk.tasksDone"), due),
            }
        } else {
            let none = || cx.text("projects.desk.noDate");
            plain(
                cx.text("projects.desk.noPlan"),
                Some(due.unwrap_or_else(none)),
            )
        }
    }
    pub(super) fn share_of(stand: &Stand, cx: &App) -> Option<SharedString> {
        let share = percent(stand.share()?);
        let given = [
            ("name", stand.title.clone().into()),
            ("share", share.into()),
        ];
        Some(cx.text_with("projects.desk.share", &given))
    }

    pub(super) fn draw_icon(&self, stands: &[Stand], cx: &App) -> Stateful<Div> {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let stand = (stands.iter())
            .find(|stand| stand.share().is_some())
            .unwrap_or(&stands[0]);
        let share = stand.share();
        let next = self.next_of(stand, cx);
        let label = Self::share_of(stand, cx).unwrap_or_else(|| {
            let given = [
                ("name", stand.title.clone().into()),
                ("next", next.title.clone().into()),
            ];
            cx.text_with("projects.desk.openWith", &given)
        });
        let size = if frame.compact { 58. } else { 60. };
        let shares = [(share.unwrap_or(0.), tints.hue(0))];
        let middle = says(share.map(percent).unwrap_or_default(), 1, 13., 18.)
            .text_color(tints.on)
            .font_weight(MEDIUM);
        let ring = rings(shares, size, 12., label.clone(), &tints).child(match share {
            Some(_) => middle,
            None => row().child(symbol("check").size(u(18.)).text_color(tints.on)),
        });
        let words = (!frame.compact).then(|| {
            let (second, third) = match &next.mark {
                Some(mark) => (mark.title.clone().into(), short(mark.date, cx).into()),
                None => (next.title.clone(), next.note.clone()),
            };
            column()
                .flex_1()
                .min_w_0()
                .child(head(stand.title.clone()))
                .child(note(second, 1, &tints))
                .child(note(third, 1, &tints))
        });
        let said = SharedString::from(stand.title.clone());
        leads("project-icon", place(stand), frame.sample)
            .aria_label(label)
            .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
            .flex_1()
            .flex()
            .items_center()
            .when(frame.compact, Styled::justify_center)
            .gap(u(13.))
            .rounded(u(12.))
            .child(ring)
            .children(words)
            .named("project-icon")
    }

    pub(super) fn draw_rings(&self, stands: &[Stand], cx: &App) -> Div {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let three = &stands[..stands.len().min(3)];
        let shares: Vec<_> = (three.iter().enumerate())
            .filter_map(|(at, stand)| Some((stand.share()?, tints.hue(at))))
            .collect();
        let label: Vec<_> = (three.iter())
            .filter_map(|stand| Self::share_of(stand, cx))
            .map(String::from)
            .collect();
        let width = if shares.len() > 2 { 11.5 } else { 14. };
        let size = if frame.compact { 92. } else { 152. };
        let rings = (!shares.is_empty())
            .then(|| rings_apart(shares, size, width, 3.5, label.join("\n"), &tints));
        let rows = three.iter().enumerate().map(|(at, stand)| {
            let share = stand.share();
            let said: SharedString = match (share, stand.deadline) {
                (Some(share), _) => percent(share).into(),
                (None, Some(last)) => short(last, cx).into(),
                (None, None) => cx.text("projects.desk.noPlan"),
            };
            let name = note(stand.title.clone(), 1, &tints);
            let (fill, whole) = (tints.fill, SharedString::from(stand.title.clone()));
            let link = leads(("project", at), place(stand), frame.sample)
                .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                .rounded(u(12.))
                .flex()
                .flex_col()
                .justify_center()
                .hover(move |link| link.bg(fill))
                .named(format!("project-{at}"));
            if frame.compact {
                let ink = shaded(tints.hue(at), |_, chroma| {
                    let light = if cx.global::<Look>().dark { 0.8 } else { 0.5 };
                    (light, chroma)
                });
                return link
                    .flex_1()
                    .items_center()
                    .min_h(u(44.))
                    .child(head(said).max_w_full().text_color(ink))
                    .child(name.max_w_full());
            }
            let dot = div().flex_none().size(u(10.)).rounded_full();
            let said = match share {
                Some(_) => title(said, 1, &frame),
                None => head(said),
            };
            link.min_h(u(48.))
                .px(u(8.))
                .mx(u(-8.))
                .child(row().gap(u(11.)).child(dot.bg(tints.hue(at))).child(said))
                .child(name.pl(u(21.)))
        });
        let rows: Vec<_> = rows.collect();
        if frame.compact {
            column()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_between()
                .gap(u(6.))
                .children(rings)
                .child(div().flex().flex_none().w_full().gap(u(2.)).children(rows))
        } else {
            row()
                .flex_1()
                .min_h_0()
                .gap(u(26.))
                .children(rings)
                .child(column().flex_1().min_w_0().gap(u(4.)).children(rows))
        }
    }

    /// What is next for a project, with a check to say that it is reached.
    pub(super) fn draw_next(
        &self,
        at: usize,
        stand: &Stand,
        tints: &Tints,
        cx: &Context<Self>,
    ) -> Div {
        let frame = self.frame;
        let next = self.next_of(stand, cx);
        let late = (next.mark.as_ref()).is_some_and(|mark| mark.date < self.today);
        let mark = next.mark.filter(|_| stand.can_edit).map(|mark| {
            let title = next.title.clone().into();
            let label = cx.text_with("projects.desk.reach", &[("title", title)]);
            let mut tints = *tints;
            tints.mark = tone(at, &tints, cx).point;
            let stand = stand.clone();
            check(("reach", at), label, false, 24., self.busy, &tints)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.finish(&stand, &mark, window, cx);
                }))
                .named(format!("reach-{at}"))
        });
        let told = note(next.note.clone(), 1, tints)
            .when(late, |note| note.text_color(tints.on).font_weight(MEDIUM));
        row()
            .min_w_0()
            .min_h(u(44.))
            .gap(u(8.))
            // Where there is nothing to check, its words stand in line with those that have a check.
            .when(mark.is_none() && !frame.compact, |next| next.pl(u(40.)))
            .children(mark)
            .child(
                leads(("next", at), plan(stand), frame.sample)
                    .flex_1()
                    .group("next")
                    .child(led(next.title, "next"))
                    .when(!next.note.is_empty(), |link| link.child(told))
                    .named(format!("next-{at}")),
            )
    }
    pub(super) fn draw_name(at: usize, stand: &Stand, sample: bool) -> Stateful<Div> {
        leads(("project", at), place(stand), sample)
            .group("project")
            .named(format!("project-{at}"))
    }
    pub(super) fn draw_title(stand: &Stand) -> Div {
        led(stand.title.clone(), "project")
    }

    pub(super) fn draw_lanes(&self, stands: &[Stand], cx: &Context<Self>) -> Div {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let most = if frame.compact { 2 } else { 3 };
        let lanes = stands.iter().take(most).enumerate().map(|(at, stand)| {
            let marks = stand.marks();
            let given =
                |done: usize, total: usize| [("done", done.into()), ("total", total.into())];
            let tasks = stand.tasks.as_ref().filter(|tasks| tasks.total > 0);
            let count = if !marks.is_empty() {
                let done = marks.iter().filter(|mark| mark.done).count();
                Some(cx.text_with("projects.desk.milestones", &given(done, marks.len())))
            } else if let Some(tasks) = tasks {
                Some(cx.text_with("projects.desk.tasks", &given(tasks.done, tasks.total)))
            } else {
                stand.owner.clone().map(Into::into)
            };
            let name = Self::draw_name(at, stand, frame.sample)
                .child(Self::draw_title(stand))
                .children(count.map(|count| note(count, 1, &tints)));
            let track = self.draw_track(at, stand, marks, &tints, cx);
            let next = self.draw_next(at, stand, &tints, cx);
            if frame.compact {
                // Two columns of one part and of a little more, whatever is written in them.
                let half = |part: f32| div().flex_grow(part).flex_basis(relative(0.)).min_w_0();
                column()
                    .flex_1()
                    .min_h_0()
                    .justify_center()
                    .gap(u(4.))
                    .child(row().flex_none().h(u(18.)).child(track))
                    .child(
                        row()
                            .flex_none()
                            .h(u(44.))
                            .gap(u(8.))
                            .child(half(1.).child(name))
                            .child(half(1.15).child(next)),
                    )
            } else {
                row()
                    .flex_1()
                    .min_h_0()
                    .gap(u(20.))
                    .child(name.flex_none().w(u(150.)))
                    .child(track)
                    .child(next.flex_none().w(u(208.)))
            }
        });
        column()
            .flex_1()
            .min_h_0()
            .children(lanes.collect::<Vec<_>>())
    }

    /// The road of a project. Its solid part is as long as the share that is done, and its milestones stand evenly on it.
    fn draw_track(
        &self,
        at: usize,
        stand: &Stand,
        mut marks: Vec<Mark>,
        tints: &Tints,
        cx: &App,
    ) -> Stateful<Div> {
        let tone = tone(at, tints, cx);
        let compact = self.frame.compact;
        // Round ends: a milestone at either of them stands in the middle of the round.
        let high = if compact { 16. } else { 28. };
        let share = stand.share();
        let next = stand.next().map(|mark| mark.id);
        marks.sort_by_key(|mark| !mark.done);
        let count = marks.len() as f32;
        let marks = marks.into_iter().enumerate().map(|(place, mark)| {
            let way = (place + 1) as f32 / count;
            let (size, drawn) = if mark.done {
                let (size, icon) = if compact {
                    (10., None)
                } else {
                    (18., Some(14.))
                };
                (size, reached(size, icon, &tone))
            } else if next.as_ref() == Some(&mark.id) {
                let (size, edge) = if compact { (14., 4.) } else { (22., 5.) };
                let ring = div().size(u(size)).rounded_full().bg(tone.point).p(u(edge));
                let hole = div().size_full().rounded_full().bg(tints.tile);
                (size, ring.child(hole))
            } else {
                let size = if compact { 6. } else { 10. };
                let dot = div().size(u(size)).rounded_full();
                (size, dot.bg(mixed(tone.point, 0.62, tints.tile)))
            };
            div()
                .id(("mark", place))
                .absolute()
                .top(u((high - size) / 2.))
                .left(relative(way))
                .ml(u(high / 2. - way * high - size / 2.))
                .tooltip(move |window, cx| Tooltip::new(mark.title.clone()).build(window, cx))
                .child(drawn)
        });
        let marks: Vec<_> = marks.collect();
        let filled = share.filter(|share| *share > 0.).map(|share| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right(relative(1. - share))
                .mr(u((share - 1.) * high))
                .rounded_full()
                .bg(tone.solid)
        });
        let said = share.filter(|_| !compact).map(|share| {
            let ink = if share > 0. { gpui::white() } else { tints.on };
            row()
                .absolute()
                .top_0()
                .bottom_0()
                .left(u(14.))
                .child(says(percent(share), 1, 13., 18.))
                .text_color(ink)
                .font_weight(MEDIUM)
        });
        let label = Self::share_of(stand, cx);
        div()
            .id(("track", at))
            .role(Role::Image)
            .aria_label(label.unwrap_or_else(|| cx.text("projects.desk.noPlan")))
            .relative()
            .flex_1()
            .min_w_0()
            .h(u(high))
            .rounded_full()
            .bg(tone.pale)
            .children(filled)
            .children(said)
            .children(marks)
    }
}
