//! Tasks and schedule: as a table, as a board, on a timeline and in a month, with the tools above them that say what
//! is shown and how, and what they come from below.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, Pixels, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, menu::DropdownMenu};
use jiff::civil::Date;
use ows_ui::{
    Loaded, Named, Paints, Sides, When, Words,
    parts::{
        Pressed, Worded, button, column, glyph, menu_item, quiet, row, small_button, symbol,
        waiting_rows,
    },
};

use crate::{
    bits::small,
    dashboard::{TIGHT, WHOLE},
    days::{self, Days},
    details,
    fold::unfolds,
    gantt::{self, Gantt, Unscheduled},
    goal::{Goal, Record},
    history::History,
    link,
    month::Month,
    plan::{Planning, milestone, milestone_on},
    rooms,
    sources::{Item, Kind},
    task,
    work::{
        Opens, Work,
        board::Board,
        label,
        names::summary,
        table::WorkTable,
        tone::bar,
        tools::{Tools, options::slices},
    },
};

const SOURCES: usize = 25;

pub struct Progressing {
    goal: Entity<Goal>,
    work: Entity<Work>,
    tools: Entity<Tools>,
    table: Entity<WorkTable>,
    board: Entity<Board>,
    planning: bool,
    plan: Entity<Planning>,
    sources: Option<usize>,
    gantt: Entity<Gantt>,
    /// The days of the project's calendar as Calendar draws them, or a month where there is none.
    days: Option<Entity<Days>>,
    day: Option<Date>,
    month: Entity<Month>,
    history: Entity<History>,
    _heard: Vec<Subscription>,
}
/// Opens what stands in the schedule: a task beside the others, an event where it lives.
pub fn open_item(work: &Entity<Work>, item: &Item, window: &mut Window, cx: &mut App) {
    if item.kind == Kind::Task {
        details::open(work, &item.id, window, cx);
    } else {
        let goal = work.read(cx).goal.clone();
        gantt::show(&goal, item, window, cx);
    }
}

impl Progressing {
    pub fn new(work: Entity<Work>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::work::table::keys(cx);
        let goal = work.read(cx).goal.clone();
        let gantt = cx.new(|cx| Gantt::new(goal.clone(), cx).within(work.clone()));
        let opens: Opens = {
            let work = work.clone();
            std::rc::Rc::new(move |item: &Item, window: &mut Window, cx: &mut App| {
                open_item(&work, item, window, cx);
            })
        };
        let tools = cx.new(|cx| Tools::new(work.clone(), opens.clone(), window, cx));
        let links = goal.clone();
        let table = cx.new(|cx| {
            let links = move |window: &mut Window, cx: &mut App| {
                link::open(&links, Kind::Task, window, cx);
            };
            WorkTable::new(work.clone(), opens.clone(), links, cx)
        });
        let gates = goal.clone();
        let rules = move |stage: Option<String>, window: &mut Window, cx: &mut App| {
            crate::rules::open(&gates, stage, window, cx);
        };
        let board = cx.new(|cx| Board::new(work.clone(), opens, rules, cx));
        let heard = vec![
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.observe(&work, |this, _, cx| this.arrange(cx)),
            // What has no time yet is in the table.
            cx.subscribe_in(&gantt, window, |this, _, _: &Unscheduled, _, cx| {
                this.work.update(cx, |work, cx| {
                    work.update(
                        |view| {
                            view.query.clear();
                            view.scope.clear();
                            view.layout = "list".into();
                        },
                        cx,
                    );
                });
            }),
        ];
        let plan = cx.new(|cx| Planning::new(work.clone(), window, cx));
        let mut progress = Self {
            days: None,
            day: None,
            month: cx.new(|cx| Month::new(goal.clone(), cx).within(work.clone())),
            history: cx.new(|cx| History::new(goal.clone(), cx)),
            goal,
            work,
            tools,
            table,
            board,
            planning: false,
            plan,
            sources: None,
            gantt,
            _heard: heard,
        };
        progress.arrange(cx);
        progress
    }
    /// Opens a day of the calendar, as a link to an event asks for it.
    pub fn show_day(&mut self, day: Date, cx: &mut Context<Self>) {
        self.work.update(cx, |work, cx| work.begin("calendar", cx));
        self.day = Some(day);
        if let Some(days) = &self.days {
            days.update(cx, |days, cx| days.turn(day, cx));
        }
        self.month.update(cx, |month, cx| month.turn(day, cx));
        self.arrange(cx);
    }
    /// The days of the calendar, once they are looked at.
    fn prepare_days(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let wanted = work.view.layout == "calendar" && days::there(&work.goal, cx);
        if wanted && self.days.is_none() {
            let day = self.day.unwrap_or_else(|| cx.clock().now().date());
            self.days = Days::new(self.work.clone(), day, window, cx);
        }
    }
    /// Gives the timeline and the month what they show now.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let items = work.items.to_vec();
        match work.view.layout.as_str() {
            "gantt" => {
                let all = work.everything(cx);
                self.gantt
                    .update(cx, |gantt, cx| gantt.show(items, &all, cx));
            }
            "calendar" => self.month.update(cx, |month, cx| month.show(items, cx)),
            _ => {}
        }
        cx.notify();
    }
    /// What stands in the head of the project while this is open: the plan, and what can be made.
    pub fn head(&self, room: Pixels, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let is_tight = room <= px(TIGHT);
        let paint = cx.paint();
        let work = self.work.read(cx);
        let all = work.tasks.iter().filter(|task| task.status != "dismissed");
        let (mut count, mut done) = (0_usize, 0_usize);
        for task in all {
            count += 1;
            done += usize::from(task.done());
        }
        let meter = (count > 0).then(|| {
            let share = (room >= px(WHOLE)).then(|| {
                bar(done as f32 / count as f32, paint.success, cx)
                    .h(px(5.))
                    .w(px(58.))
                    .mx(px(4.))
            });
            row()
                .gap(px(4.))
                .children(share)
                .says(format!("{done}/{count}"))
        });
        let told = match count {
            0 => cx.text("projects.plan.overview"),
            _ => cx.text_with(
                "projects.plan.completedCount",
                &[("done", done.into()), ("count", count.into())],
            ),
        };
        use ows_ui::tip::Tip;
        let plan = row()
            .id("plan-overview")
            .relative()
            .flex_none()
            .h(px(36.))
            .px(px(8.))
            .gap(px(4.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(14.))
            .text_color(paint.on_surface)
            .role(gpui::Role::Button)
            .aria_label(cx.text("projects.plan.overview"))
            .aria_expanded(self.planning)
            .pressed(paint.focus_ring)
            .hover(|button| button.bg(paint.state_hover))
            .tip(told)
            .when(!is_tight || count == 0, |button| {
                button.child(label("planShort", cx))
            })
            .children(meter)
            .child(
                symbol(match self.planning {
                    true => "keyboard_arrow_up",
                    false => "keyboard_arrow_down",
                })
                .size(px(18.)),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.planning = !this.planning;
                cx.notify();
            }))
            .named("plan-overview");
        let mut parts = vec![plan.into_any_element()];
        parts.extend(self.draw_create(is_tight, cx));
        parts
    }
    fn draw_create(&self, is_tight: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.goal.read(cx).ready().filter(|goal| goal.editable())?;
        let work_layout = self.work.read(cx).view.layout.clone();
        let goal = self.goal.clone();
        let planned = days::there(&self.goal, cx);
        // In the calendar an event is made for the day that is looked at.
        let looked_at = (work_layout == "calendar").then_some(self.days.as_ref());
        let looked_at = looked_at.flatten().map(|days| days.read(cx).day(cx));
        let meets = rooms::may(cx);
        let work = self.work.clone();
        // What is made while the timeline is open falls on the days that are looked at.
        let on_timeline = work_layout == "gantt";
        let day = on_timeline.then(|| self.gantt.read(cx).center()).flatten();
        let create = button("create")
            .primary()
            .rounded(px(8.))
            .icon(glyph("add").size(px(20.)))
            .map(|button| match is_tight {
                true => button
                    .w(px(38.))
                    .accessibility_label(cx.text("projects.plan.create")),
                false => button
                    .px(px(10.))
                    .label(cx.text("projects.plan.create"))
                    .dropdown_caret(true),
            })
            .dropdown_menu(move |menu, _, cx| {
                let act = |then: fn(&Entity<Goal>, &mut Window, &mut App)| {
                    let goal = goal.clone();
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        then(&goal, window, cx)
                    }
                };
                let entry = |name: &'static str, icon: &'static str, id: &str, cx: &App| {
                    menu_item(name, icon, cx.text(id))
                };
                let menu = menu.item(
                    entry("create-task", "checklist", "projects.panel.createTask", cx).on_click({
                        let work = work.clone();
                        move |_, window, cx| {
                            task::create_in(&work, task::Draft::default(), window, cx);
                        }
                    }),
                );
                let menu = menu.when(planned, |menu| {
                    menu.item(
                        entry(
                            "create-event",
                            "calendar_month",
                            "projects.plan.createEvent",
                            cx,
                        )
                        .on_click({
                            let goal = goal.clone();
                            move |_, window, cx| days::plan(&goal, None, looked_at, window, cx)
                        }),
                    )
                });
                let menu = menu.item(
                    entry("create-milestone", "add", "projects.plan.createMark", cx).on_click({
                        let goal = goal.clone();
                        move |_, window, cx| match day {
                            Some(day) => milestone_on(&goal, day, window, cx),
                            None => milestone(&goal, None, window, cx),
                        }
                    }),
                );
                let menu = menu.when(meets, |menu| {
                    menu.item(
                        entry("create-meeting", "videocam", "projects.plan.instant", cx)
                            .on_click(act(|goal, window, cx| rooms::begin(goal, None, window, cx))),
                    )
                });
                menu.separator()
                    .item(
                        entry("link-task", "link", "projects.panel.add.task", cx).on_click(act(
                            |goal, window, cx| link::open(goal, Kind::Task, window, cx),
                        )),
                    )
                    .item(
                        entry("link-event", "link", "projects.panel.addSchedule", cx).on_click(
                            act(|goal, window, cx| link::open(goal, Kind::Event, window, cx)),
                        ),
                    )
            });
        let create = div().relative().flex_none().child(create);
        Some(create.named("create").into_any_element())
    }
    /// The tasks, events and calendars it is made of, to open them or let go of them.
    fn draw_sources(&self, edits: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rows = self.goal.read(cx).all();
        let rows = rows
            .iter()
            .filter(|row| matches!(row.kind, Kind::Task | Kind::Event | Kind::Calendar))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            return None;
        }
        let open = self.sources.is_some();
        let pages = rows.len().div_ceil(SOURCES);
        let page = self.sources.unwrap_or_default().min(pages - 1);
        let words = cx.text_with("projects.plan.sourceCount", &[("count", rows.len().into())]);
        let toggle = unfolds("sources", words, open, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.sources = if this.sources.is_some() {
                    None
                } else {
                    Some(0)
                };
                cx.notify();
            }))
            .named("sources");
        let lines = rows
            .iter()
            .skip(page * SOURCES)
            .take(SOURCES)
            .filter(|_| open)
            .map(|one| {
                let title = match &one.item {
                    Some(item) if !item.title.is_empty() => item.title.clone(),
                    Some(_) => cx
                        .text(&format!("projects.panel.kind.{}", one.kind.id()))
                        .to_string(),
                    None => cx.text("projects.panel.unavailable").to_string(),
                };
                let under = one
                    .item
                    .as_ref()
                    .map(|item| small(link::details(item, cx), false, cx).into_any_element());
                let unlink = edits.then(|| {
                    let (goal, binding) = (self.goal.clone(), one.binding.clone());
                    small_button(SharedString::from(format!("unlink {}", one.binding.id)))
                        .ghost()
                        .worded(cx.text("projects.panel.unlink"))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            goal.update(cx, |goal, cx| goal.unlink(&binding, window, cx));
                        })
                        .named(format!("unlink {title}"))
                        .into_any_element()
                });
                crate::bits::line(
                    format!("source {title}"),
                    symbol(one.kind.icon()).size(px(18.)),
                    title,
                    under,
                    unlink,
                    one.item.as_ref().and_then(|item| item.route.clone()),
                    cx,
                )
            });
        let lines = lines.collect::<Vec<_>>();
        let turn = (open && pages > 1).then(|| {
            let step = |id: &'static str, words: &str, to: Option<usize>, cx: &Context<Self>| {
                small_button(id)
                    .ghost()
                    .worded(cx.text(words))
                    .disabled(to.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sources = to;
                        cx.notify();
                    }))
                    .named(id)
            };
            let (before, next) = (page.checked_sub(1), page + 1);
            let next = Some(next).filter(|next| *next < pages);
            row()
                .justify_center()
                .gap(px(8.))
                .child(step("sources-back", "projects.graph.previous", before, cx))
                .child(quiet(format!("{} / {pages}", page + 1), cx))
                .child(step("sources-next", "projects.graph.next", next, cx))
        });
        Some(
            column()
                .gap(px(4.))
                .when(open, Styled::w_full)
                .child(row().child(toggle))
                .children(lines)
                .children(turn)
                .into_any_element(),
        )
    }
}
impl Render for Progressing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare_days(window, cx);
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let work = self.work.read(cx);
        let waits = work.tasks.is_empty() && !matches!(self.goal.read(cx).rows, Loaded::Ready(_));
        let layout = work.view.layout.clone();
        let sums = work.view.aggregate.is_some() && layout == "list" && work.group().is_empty();
        let items = work.items.iter().collect::<Vec<_>>();
        let sum = sums.then(|| summary(work, &items, false, cx)).flatten();
        let body = match layout.as_str() {
            "board" => self.board.clone().into_any_element(),
            _ if waits => waiting_rows(4).into_any_element(),
            "gantt" => self.gantt.clone().into_any_element(),
            "calendar" => match &self.days {
                Some(days) => days.clone().into_any_element(),
                None => self.month.clone().into_any_element(),
            },
            _ => self.table.clone().into_any_element(),
        };
        let cuts = slices(&self.work, cx).filter(|_| ["list", "board"].contains(&layout.as_str()));
        let sources = self.draw_sources(goal.editable(), cx);
        let list = layout == "list";
        column()
            .gap(px(10.))
            .when(list, |page| page.size_full().min_h_0())
            .child(self.tools.clone())
            .children(cuts)
            .children(sum.map(|sum| sum.px(px(8.))))
            .children(self.planning.then(|| {
                div()
                    .id("table-plan")
                    .when(list, |plan| plan.max_h(px(180.)).overflow_y_scroll())
                    .child(self.plan.clone())
            }))
            .child(body)
            .child(
                // Beside each other, but what is unfolded has the line for itself.
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(8.))
                    .id("table-sources")
                    .when(list, |footer| footer.max_h(px(160.)).overflow_y_scroll())
                    .children(sources)
                    .child(
                        div()
                            .when(self.history.read(cx).is_open(), Styled::w_full)
                            .child(self.history.clone()),
                    ),
            )
    }
}
