//! The widget at its largest: three months, with a bar for each project and its milestones on their days. Those still
//! to come are reached and moved on the line itself.

use super::{
    Progress,
    draw::{Tone, plan, reached, tone},
    percent,
    reckon::{Bar, Mark, Months, Stand},
    short,
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, Focusable, IntoElement, PathBuilder, Role,
    SharedString, Stateful, Subscription, Window, canvas, div, point, prelude::*, relative,
};
use gpui_component::{
    Selectable,
    date_picker::{DatePickerEvent, DatePickerState},
    popover::Popover,
};
use ows_ui::{
    Language, MEDIUM, Named, Words,
    desk::{Act, Tints, act, head, note, says, title, u},
    open,
    parts::{column, row},
    people::person,
    pick::{Day, date_field},
    tip::Tip,
    who::{self, Card},
};

/// The columns of names and of what is next, and what is between them and the months.
const NAMES: f32 = 214.;
const NEXT: f32 = 224.;
const GAP: f32 = 24.;

/// The milestone whose card is open, and the day it would move to.
pub struct Moving {
    project: String,
    mark: String,
    day: Entity<DatePickerState>,
    _heard: Subscription,
}
impl Moving {
    fn new(stand: &Stand, mark: &Mark, window: &mut Window, cx: &mut Context<Progress>) -> Self {
        let day = date_field(Some(mark.date), window, cx);
        // The card takes the focus as it opens, and gives it to the day.
        let first = day.focus_handle(cx);
        window.defer(cx, move |window, cx| first.focus(window, cx));
        Self {
            project: stand.id.clone(),
            mark: mark.id.clone(),
            _heard: cx.subscribe(&day, |_, _, _: &DatePickerEvent, cx| cx.notify()),
            day,
        }
    }
}

impl Progress {
    pub(super) fn draw_time(
        &self,
        stands: &[Stand],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let months = Months::around(self.today);
        let stacked = frame.compact || frame.columns == 4;
        let top = if frame.compact { 26. } else { 30. };
        let high = if frame.compact { 28. } else { 40. };
        // The dialogs show the widget smaller, and a face is told its size in the pixels of the screen.
        let scale = f32::from(window.rem_size()) / 16.;
        let mut lanes = vec![];
        let mut marked = vec![];
        for (at, stand) in stands.iter().enumerate() {
            let tone = tone(at, &tints, cx);
            let bars = draw_bar(months.bar(stand), high, &tone);
            let marks = self.draw_marks(at, stand, &months, &tints, cx);
            let next = self.draw_next(at, stand, &tints, cx);
            let owner = stand.owner.clone().filter(|_| !frame.compact);
            let name = column()
                .min_w_0()
                .child(Self::draw_title(stand))
                .children(owner.map(|owner| note(owner, 1, &tints)));
            let share = (stand.share()).map(|share| title(percent(share), 1, &frame).flex_none());
            let lane = Self::draw_name(at, stand, frame.sample)
                .flex()
                .items_center()
                .gap(u(10.));
            if stacked {
                // What is said first is as wide in every lane, so that the names stand in line.
                let least = if frame.compact { 0. } else { 56. };
                let share = share.map(|share| share.min_w(u(least)));
                let half = |part: f32| div().flex_grow(part).flex_basis(relative(0.)).min_w_0();
                let (across, down, part) = if frame.compact {
                    (10., 6., 1.15)
                } else {
                    (20., 10., 1.)
                };
                let line = div()
                    .relative()
                    .h(u(high))
                    .children(bars)
                    .child(
                        today_line(months.at(self.today), &tints)
                            .top(u(-4.))
                            .bottom(u(-4.)),
                    )
                    .children(marks);
                let head = row()
                    .gap(u(across))
                    .child(half(1.).child(lane.children(share).child(name)))
                    .child(half(part).child(next));
                lanes.push(
                    column()
                        .flex_1()
                        .min_h_0()
                        .justify_center()
                        .gap(u(down))
                        .child(head)
                        .child(line),
                );
            } else {
                let face = stand.owner.clone().map(|owner| {
                    let card = Card::person(&stand.owner_id, &owner);
                    let face = person(&stand.owner_id, owner, None, 32. * scale, cx);
                    let face = face.plain().on_card(scale);
                    let place = div().flex_none().size(u(32.));
                    // Whoever stands on an example of the widget is nobody.
                    if frame.sample {
                        place.child(face)
                    } else {
                        place.child(who::known(("owner", at), card, face))
                    }
                });
                let lane = lane.flex_1().justify_between().child(name).children(share);
                lanes.push(
                    row()
                        .flex_1()
                        .min_h_0()
                        .gap(u(GAP))
                        .child(
                            row()
                                .flex_none()
                                .w(u(NAMES))
                                .gap(u(10.))
                                .children(face)
                                .child(lane),
                        )
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h(u(high))
                                .children(bars),
                        )
                        .child(next.flex_none().w(u(NEXT))),
                );
                // On the line of today, which is on the bars: they are drawn after it.
                marked.push(
                    row()
                        .flex_1()
                        .min_h_0()
                        .child(div().relative().flex_1().h(u(high)).children(marks)),
                );
            }
        }
        let (left, right) = if stacked {
            (0., 0.)
        } else {
            (NAMES + GAP, NEXT + GAP)
        };
        let over = || div().absolute().bottom_0().left(u(left)).right(u(right));
        let starts = months.starts().map(|(start, at)| {
            let name = match cx.language() {
                Language::English => start.strftime("%b").to_string(),
                Language::Chinese => start.strftime("%-m\u{6708}").to_string(),
            };
            div()
                .absolute()
                .top_0()
                .left(relative(at))
                .when(!stacked, Styled::bottom_0)
                .pl(u(8.))
                .border_l_1()
                .border_color(tints.line)
                .child(note(name, 1, &tints))
        });
        let today = row()
            .absolute()
            .top(u(-1.))
            .left(relative(months.at(self.today)))
            // Its middle is on the day, however long the word is.
            .w_0()
            .justify_center()
            .child(
                div()
                    .flex_none()
                    .px(u(9.))
                    .rounded_full()
                    .bg(tints.on)
                    .text_color(tints.tile)
                    .text_size(u(13.))
                    .line_height(u(22.))
                    .font_weight(MEDIUM)
                    .whitespace_nowrap()
                    .child(cx.text("projects.desk.today")),
            );
        column()
            .relative()
            .flex_1()
            .min_h_0()
            .child(over().top_0().children(starts))
            .child(div().flex_none().h(u(top)))
            .children(lanes)
            .when(!stacked, |time| {
                let line = today_line(months.at(self.today), &tints).top_0().bottom_0();
                time.child(over().top(u(11.)).child(line))
                    .child(over().top(u(top)).flex().flex_col().children(marked))
            })
            .child(over().top_0().child(today))
    }

    /// The milestones in these months. One still to come opens its card.
    fn draw_marks(
        &self,
        at: usize,
        stand: &Stand,
        months: &Months,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let tone = tone(at, tints, cx);
        let compact = self.frame.compact;
        let marks = stand.marks().into_iter().enumerate();
        let shown = marks.filter(|(_, mark)| months.holds(mark.date));
        let drawn = shown.map(|(place, mark)| {
            let given = [
                ("title", mark.title.clone().into()),
                ("date", short(mark.date, cx).into()),
            ];
            let said = cx.text_with("projects.desk.mark", &given);
            let still = mark.done || !stand.can_edit;
            let shape = if mark.done {
                let (size, icon) = if compact { (14., 14.) } else { (20., 14.) };
                reached(size, Some(icon), &tone).into_any_element()
            } else {
                Diamond::new(compact, &tone).into_any_element()
            };
            let shape = if still {
                shape
            } else {
                self.draw_card(at, place, stand, &mark, said.clone(), &tone, cx)
            };
            let label = said.clone();
            // Its card says the same and more, and would have the words over it.
            let opened = self
                .moving
                .as_ref()
                .is_some_and(|moving| moving.project == stand.id && moving.mark == mark.id);
            row()
                .id((SharedString::from(format!("mark-{at}")), place))
                .role(Role::Image)
                .aria_label(label)
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(months.at(mark.date)))
                .w_0()
                .justify_center()
                .child(
                    div()
                        .id("said")
                        .flex_none()
                        .when(!opened, |shown| shown.tip(said))
                        .child(shape),
                )
                .into_any_element()
        });
        drawn.collect()
    }

    /// A milestone that is pressed, and its card: reached, or on another day.
    #[allow(clippy::too_many_arguments)]
    fn draw_card(
        &self,
        at: usize,
        place: usize,
        stand: &Stand,
        mark: &Mark,
        label: SharedString,
        tone: &Tone,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = format!("milestone-{at}-{place}");
        let moving = (self.moving.as_ref())
            .filter(|moving| moving.project == stand.id && moving.mark == mark.id);
        let turn = {
            let (stand, mark) = (stand.clone(), mark.clone());
            cx.listener(move |this: &mut Self, open: &bool, window, cx| {
                this.moving =
                    (*open && !this.frame.sample).then(|| Moving::new(&stand, &mark, window, cx));
                cx.notify();
            })
        };
        let day = moving.map(|moving| moving.day.clone());
        let to = day.as_ref().map(|day| day.read(cx).date().start());
        let is_changed = to.is_some_and(|to| to != Some(mark.date));
        let press = Press {
            label,
            open: false,
            sample: self.frame.sample,
            shape: Diamond::new(self.frame.compact, tone),
        };
        let this = cx.entity().downgrade();
        let (stand, mark) = (stand.clone(), mark.clone());
        div()
            .relative()
            .named(name.clone())
            .child(
                Popover::new(SharedString::from(name))
                    .anchor(Anchor::TopCenter)
                    .open(day.is_some())
                    .overlay_closable(!is_changed)
                    .on_open_change(turn)
                    .trigger(press)
                    .p_0()
                    .content(move |_, _, cx| match (this.upgrade(), &day) {
                        (Some(this), Some(day)) => {
                            draw_moving(&this, &stand, &mark, day, cx).into_any_element()
                        }
                        _ => div().into_any_element(),
                    }),
            )
            .into_any_element()
    }
}

/// What a card says of a milestone, and what can be done with it.
fn draw_moving(
    this: &Entity<Progress>,
    stand: &Stand,
    mark: &Mark,
    day: &Entity<DatePickerState>,
    cx: &mut App,
) -> Div {
    let widget = this.read(cx);
    let (frame, tints, busy) = (widget.frame, widget.frame.tints(cx), widget.busy);
    let when = widget.when(mark.date, cx);
    let to = day.read(cx).date().start();
    let moves = to.is_some_and(|to| to != mark.date);
    let acting = |id: &'static str, text: &str, first: bool| {
        let kind = if first { Act::Filled } else { Act::Tonal };
        act(id, cx.text(text), kind, &frame, &tints).outside()
    };
    let shift = {
        let (this, stand, mark) = (this.clone(), stand.clone(), mark.clone());
        acting("milestone-move", "projects.desk.move", moves)
            .off(busy || !moves)
            .on_click(move |_, window, cx| {
                if let Some(to) = to {
                    this.update(cx, |this, cx| this.shift(&stand, &mark, to, window, cx));
                }
            })
    };
    let finish = {
        let (this, stand, mark) = (this.clone(), stand.clone(), mark.clone());
        acting("milestone-reached", "projects.desk.done", !moves)
            .off(busy)
            .on_click(move |_, window, cx| {
                this.update(cx, |this, cx| this.finish(&stand, &mark, window, cx));
            })
    };
    let whole = {
        let (this, route) = (this.clone(), plan(stand));
        let label = cx.text("projects.desk.open");
        act("milestone-plan", label, Act::Text, &frame, &tints)
            .outside()
            .on_click(move |_, window, cx| {
                this.update(cx, |this, cx| {
                    this.moving = None;
                    cx.notify();
                });
                open(route.clone(), window, cx);
            })
    };
    column()
        .min_w(u(268.))
        .max_w(u(360.))
        .px(u(18.))
        .py(u(16.))
        .gap(u(3.))
        .text_color(tints.on)
        .child(note(stand.title.clone(), 1, &tints))
        .child(head(mark.title.clone()))
        .child(note(when, 1, &tints))
        .child(
            column()
                .gap(u(5.))
                .mt(u(11.))
                .mb(u(12.))
                .child(says(cx.text("projects.desk.date"), 1, 13., 18.).text_color(tints.soft))
                .child(
                    div()
                        .relative()
                        .child(Day::new(day).cleanable(false))
                        .named("milestone-day"),
                ),
        )
        .child(row().gap(u(6.)).child(shift).child(finish).child(whole))
}

/// The day it is, as a line over the bars.
fn today_line(at: f32, tints: &Tints) -> Div {
    div()
        .absolute()
        .left(relative(at))
        .ml(u(-1.))
        .w(u(2.))
        .bg(tints.on.opacity(0.72))
}
/// From the first day of a project to its last, and over it as far as it is.
fn draw_bar(bar: Option<Bar>, high: f32, tone: &Tone) -> Vec<Div> {
    let Some(bar) = bar else {
        return vec![];
    };
    // Its round ends reach over its days, except where the months end before it does.
    let drawn = |to: f32, late: bool, ink| {
        let (start, end) = (
            if bar.early { 0. } else { bar.from },
            if late { 1. } else { to },
        );
        let over = |flat: bool| u(if flat { 0. } else { high / -2. });
        let round = |flat: bool| u(if flat { 0. } else { high / 2. });
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(start))
            .ml(over(bar.early))
            .right(relative(1. - end))
            .mr(over(late))
            .rounded_l(round(bar.early))
            .rounded_r(round(late))
            .bg(ink)
    };
    let whole = drawn(bar.to, bar.late, tone.pale);
    let done = (bar.reached).map(|to| drawn(to, false, tone.solid));
    std::iter::once(whole).chain(done).collect()
}

/// A milestone still to come: a square with round corners, on one of them, with a pale rim around it.
#[derive(Clone, Copy, IntoElement)]
struct Diamond {
    size: f32,
    tone: Tone,
    grown: bool,
}
impl Diamond {
    fn new(compact: bool, tone: &Tone) -> Self {
        Self {
            size: if compact { 11. } else { 14. },
            tone: *tone,
            grown: false,
        }
    }
    fn draw(self, scale: f32) -> Div {
        let (rim, side) = (self.size + 6., self.size);
        let tone = self.tone;
        let whole = rim * std::f32::consts::SQRT_2 * scale;
        let drawn = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let unit = window.rem_size() / 16. * scale;
                let middle = bounds.center();
                let mut square = |side: f32, round: f32, ink| {
                    // Half of the diagonal, and how far along an edge its corner is round.
                    let far = side / std::f32::consts::SQRT_2;
                    let cut = round / std::f32::consts::SQRT_2;
                    let at = |x: f32, y: f32| point(middle.x + unit * x, middle.y + unit * y);
                    let mut path = PathBuilder::fill();
                    path.move_to(at(-cut, cut - far));
                    path.curve_to(at(cut, cut - far), at(0., -far));
                    path.line_to(at(far - cut, -cut));
                    path.curve_to(at(far - cut, cut), at(far, 0.));
                    path.line_to(at(cut, far - cut));
                    path.curve_to(at(-cut, far - cut), at(0., far));
                    path.line_to(at(cut - far, cut));
                    path.curve_to(at(cut - far, -cut), at(-far, 0.));
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                };
                square(rim, 7., tone.pale);
                square(side, 4., tone.point);
            },
        );
        div().size(u(whole)).child(drawn.size_full())
    }
}
impl RenderOnce for Diamond {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.draw(if self.grown { 1.25 } else { 1. })
    }
}

/// What opens the card of a milestone, larger to press than it looks.
#[derive(IntoElement)]
struct Press {
    label: SharedString,
    open: bool,
    /// It is only looked at, and the keyboard does not stop there.
    sample: bool,
    shape: Diamond,
}
impl Selectable for Press {
    fn selected(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    fn is_selected(&self) -> bool {
        self.open
    }
}
impl RenderOnce for Press {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        use ows_ui::Paints;
        let edge = cx.paint().focus_ring;
        let grown = Diamond {
            grown: true,
            ..self.shape
        };
        let press: Stateful<Div> = row()
            .id("press")
            .group("press")
            .role(Role::Button)
            .aria_label(self.label)
            .relative()
            .justify_center()
            .w(u(30.))
            .h(u(44.))
            .rounded(u(8.))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(!self.sample, |press| press.tab_index(0))
            .cursor_pointer()
            .focus_visible(move |press| press.border_color(edge));
        // Under the pointer the larger one takes the place of the other.
        let over = || row().absolute().inset_0().justify_center();
        press
            .child(
                over()
                    .when(self.open, Styled::invisible)
                    .group_hover("press", Styled::invisible)
                    .child(self.shape),
            )
            .child(
                over()
                    .when(!self.open, |over| {
                        over.invisible().group_hover("press", Styled::visible)
                    })
                    .child(grown),
            )
    }
}
