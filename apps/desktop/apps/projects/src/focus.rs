//! The tasks of several projects in one list, by what matters of them: those that wait for the person, those that are
//! late or blocked, and how much each has to do. The page's side is `WorkReview.tsx`.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, FontWeight, Render, Role, SharedString,
    Stateful, Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{Disableable, scroll::ScrollableElement};
use jiff::civil::Date;
use ows_api::projects::{
    self as api, WorkQueryInput, WorkQueryOutput,
    project_get::Project,
    work_query::{Item, WorkloadItem},
};
use ows_ui::{
    Calls, Language, Loaded, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    money::number,
    open,
    parts::{
        Pressed, Worded, bare, column, failed, glyph, heading, main_head, measured, quiet, row,
        small_button, symbol, waiting, waiting_rows,
    },
    pick::small_choice_button,
    pieces,
    texts::grouped,
};

use crate::{
    bits::{place, whose},
    goal::{Record, zone_name},
    list,
    sources::{Kind, ms},
};

/// So many tasks are on one page.
const PAGE: i64 = 12;
/// So many projects are asked about at once.
const GROUP: usize = 50;
/// How wide what is read grows, as the page's own column.
pub const WIDE: f32 = 1088.;
/// Below this a line has the title over the whole of it.
const NARROW: f32 = 680.;

/// What the tasks are looked at by, with their names.
const FILTERS: [(&str, &str); 7] = [
    ("mine", "projects.work.mine"),
    ("waiting", "projects.pulse.waiting"),
    ("open", "projects.work.open"),
    ("late", "projects.work.late"),
    ("blocked", "projects.work.blocked"),
    ("unscheduled", "projects.plan.unscheduled"),
    ("workload", "projects.pulse.workload"),
];

/// A project by its id, with its name.
pub type Titled = (String, SharedString);

/// The tasks of these projects, a page of them at a time.
pub struct Review {
    projects: Vec<Titled>,
    filter: &'static str,
    /// Whose tasks alone are shown, chosen out of what each has to do.
    owner: Option<String>,
    offset: i64,
    found: Loaded<WorkQueryOutput>,
    narrow: bool,
    turn: usize,
    _heard: Subscription,
}
impl Review {
    pub fn new(projects: Vec<Titled>, personal: bool, cx: &mut Context<Self>) -> Self {
        let heard = cx.follow(
            &[
                "authorization.access.changed",
                "projects.project.",
                "todos.item.",
            ],
            Self::read,
        );
        let mut review = Self {
            projects,
            filter: if personal { "mine" } else { "open" },
            owner: None,
            offset: 0,
            found: Loaded::Waiting,
            narrow: false,
            turn: 0,
            _heard: heard,
        };
        review.read(cx);
        review
    }
    /// The same tasks out of other projects.
    pub fn of(&mut self, projects: Vec<Titled>, cx: &mut Context<Self>) {
        if self.projects != projects {
            self.projects = projects;
            self.read(cx);
        }
    }
    fn choose(
        &mut self,
        filter: &'static str,
        owner: Option<String>,
        offset: i64,
        cx: &mut Context<Self>,
    ) {
        (self.filter, self.owner, self.offset) = (filter, owner, offset);
        self.found = Loaded::Waiting;
        self.read(cx);
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let ids = self.projects.iter().map(|(id, _)| id.clone());
        let input = WorkQueryInput {
            project_ids: ids.collect(),
            offset: Some(self.offset),
            limit: Some(PAGE),
            owner: match self.filter {
                "mine" => Some("@me".into()),
                _ => self.owner.clone(),
            },
            filter: Some(match self.filter {
                "mine" | "workload" => "open".into(),
                filter => filter.into(),
            }),
            ..Default::default()
        };
        // Which projects these are tells the answer from others, and they are too many to be named.
        let mut hasher = DefaultHasher::new();
        input.project_ids.hash(&mut hasher);
        let owner = input.owner.as_deref().unwrap_or_default();
        let name = format!(
            "tasks {:x} {} {owner} {}",
            hasher.finish(),
            self.filter,
            self.offset
        );
        cx.read::<api::WorkQuery>(&name, input, move |this, answer, cx| {
            if this.turn == turn {
                this.found.take(answer);
                cx.notify();
            }
        });
    }

    fn draw_filters(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let count = self.found.ready().map(|found| match self.filter {
            "workload" => found.workload.len() as i64,
            _ => found.total,
        });
        let narrow = self.narrow;
        let filters = FILTERS.map(|(id, label)| {
            let on = self.filter == id;
            let count = count
                .filter(|_| on)
                .map(|count| div().child(grouped(count)));
            row()
                .id(id)
                .role(Role::Button)
                .aria_label(cx.text(label))
                .aria_toggled(on.into())
                .relative()
                .flex_none()
                .h(px(31.))
                .px(px(if narrow { 10. } else { 13. }))
                .gap(px(6.))
                .rounded_full()
                .text_size(px(13.))
                .font_weight(MEDIUM)
                .pressed(paint.focus_ring)
                .map(|button| {
                    if on {
                        button
                            .bg(paint.primary_container)
                            .text_color(paint.on_primary_container)
                    } else {
                        button
                            .text_color(paint.on_surface_variant)
                            .hover(|button| button.bg(paint.surface_tonal))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| this.choose(id, None, 0, cx)))
                .child(cx.text(label))
                .children(count)
                .named(format!("focus {id}"))
        });
        row()
            .flex_wrap()
            .gap(px(if narrow { 3. } else { 5. }))
            .pb(px(14.))
            .children(filters)
    }
    /// Whose tasks these are, with the way back to everybody's.
    fn draw_owner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let owner = self.owner.as_deref()?;
        let known = self.found.ready();
        let name = known.and_then(|found| found.items.first()?.owner.clone());
        let clear = bare(small_button("clear-owner"), cx)
            .worded(cx.text("projects.work.clear"))
            .on_click(cx.listener(|this, _, _, cx| this.choose(this.filter, None, 0, cx)))
            .named("clear-owner");
        Some(
            row()
                .gap(px(8.))
                .pb(px(8.))
                .child(whose(
                    "of",
                    (owner, &name.unwrap_or_default()),
                    None,
                    22.,
                    cx,
                ))
                .child(clear),
        )
    }

    fn draw_task(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let (paint, clock) = (cx.paint(), cx.clock());
        let project = self.projects.iter().find(|(id, _)| *id == item.project_id);
        let mut about = project
            .map(|(_, title)| title.to_string())
            .unwrap_or_default();
        for (id, count) in [
            ("projects.work.blocked", item.blocked_by.len() as i64),
            ("projects.pulse.downstream", item.downstream),
        ] {
            if count > 0 {
                about = format!("{about} \u{b7} {} ({})", cx.text(id), grouped(count));
            }
        }
        let to = place(&item.project_id, "progress").with("task", &item.task_id);
        let title = link(
            format!("task {}", item.task_id),
            item.title.clone(),
            paint.on_surface,
            to,
            cx,
        );
        let what = column()
            .min_w_0()
            .gap(px(5.))
            .child(
                row()
                    .line_height(px(17.))
                    .child(title.named(format!("task {}", item.title))),
            )
            .child(small(about, cx).line_height(px(15.)));
        let who = match &item.owner_id {
            Some(id) => whose(
                SharedString::from(format!("who {}", item.task_id)),
                (id, item.owner.as_deref().unwrap_or_default()),
                None,
                20.,
                cx,
            ),
            None => div()
                .child(cx.text("projects.pulse.unassigned"))
                .into_any_element(),
        };
        let due = item.due.as_deref().and_then(|due| due.parse::<Date>().ok());
        let starts = item.planned_start.as_deref().and_then(ms);
        let language = cx.language();
        let when = if let Some(due) = due {
            let date = month_day(due, language);
            cx.text_with("projects.plan.due", &[("date", date.into())])
        } else if let Some(starts) = starts {
            let day = month_day(clock.at(starts).date(), language);
            let join = if language == Language::English {
                ", "
            } else {
                " "
            };
            format!("{day}{join}{}", clock.time(starts)).into()
        } else {
            cx.text("projects.plan.unscheduled")
        };
        let when = if item.overdue {
            format!("{} \u{b7} {when}", cx.text("projects.work.late")).into()
        } else {
            when
        };
        let when = div()
            .flex_none()
            .text_size(px(13.))
            .line_height(px(18.))
            .when(item.overdue, |when| when.text_color(paint.error))
            .child(when);
        let line = self.line(cx).hover(|line| line.bg(paint.state_hover));
        let line = if self.narrow {
            line.flex_col().items_stretch().child(what).child(
                row()
                    .justify_between()
                    .gap(px(16.))
                    .child(div().min_w_0().child(who))
                    .child(when),
            )
        } else {
            line.child(what.flex_1())
                .child(
                    div()
                        .w(relative(0.2))
                        .min_w(px(124.))
                        .flex_none()
                        .child(who),
                )
                .child(row().min_w(px(114.)).flex_none().justify_end().child(when))
        };
        line.named(format!("line {}", item.title))
            .into_any_element()
    }
    /// A line of either list, under a hairline.
    fn line(&self, cx: &App) -> Div {
        row()
            .relative()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .map(|line| {
                if self.narrow {
                    line.px(px(2.)).py(px(12.))
                } else {
                    line.px(px(12.)).py(px(14.))
                }
            })
            .border_t_1()
            .border_color(cx.paint().outline_variant)
    }

    /// How much somebody has to do: their hours beside those of whoever has most.
    fn draw_load(&self, one: &WorkloadItem, most: i64, cx: &mut Context<Self>) -> AnyElement {
        let id = one.owner_id.clone();
        let name = one.owner.clone().unwrap_or_default();
        let who = match &id {
            Some(id) => whose(
                SharedString::from(format!("load {id}")),
                (id, &name),
                None,
                24.,
                cx,
            ),
            None => div()
                .child(cx.text("projects.pulse.unassigned"))
                .into_any_element(),
        };
        let hours = number(one.planned_minutes as f64 / 60., 2);
        let hours = format!("{} \u{b7} {hours}", cx.text("projects.pulse.duration"));
        let more = format!(
            "{} \u{b7} {}\u{3000}{} \u{b7} {}",
            cx.text("projects.plan.unscheduled"),
            grouped(one.unscheduled),
            cx.text("projects.pulse.overlap"),
            grouped(one.overlaps),
        );
        let load = column()
            .min_w_0()
            .gap(px(5.))
            .child(div().font_weight(FontWeight::BOLD).child(hours))
            .child(bar(one.planned_minutes as f32 / most as f32, cx))
            .child(small(more, cx));
        let opens = id.map(|id| {
            let label = format!(
                "{} \u{b7} {}",
                cx.text("projects.pulse.details"),
                grouped(one.count)
            );
            bare(
                small_button(SharedString::from(format!("open load {id}"))),
                cx,
            )
            .worded(label)
            .child(symbol("chevron_right").size(px(16.)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.choose("open", Some(id.clone()), 0, cx);
            }))
            .named(format!("tasks of {name}"))
        });
        let line = self.line(cx);
        let line = if self.narrow {
            line.flex_col()
                .items_stretch()
                .child(
                    row()
                        .justify_between()
                        .gap(px(16.))
                        .child(who)
                        .children(opens),
                )
                .child(load)
        } else {
            line.child(
                div()
                    .w(relative(0.22))
                    .min_w(px(112.))
                    .flex_none()
                    .child(who),
            )
            .child(load.flex_1())
            .children(opens.map(|opens| div().flex_none().child(opens)))
        };
        line.into_any_element()
    }

    fn draw_found(&self, found: &WorkQueryOutput, cx: &mut Context<Self>) -> Div {
        let partial = found
            .partial
            .then(|| small(cx.text("projects.summary.unavailable"), cx).p(px(12.)));
        let lines = if self.filter == "workload" {
            let most = found.workload.iter().map(|one| one.planned_minutes).max();
            let most = most.unwrap_or(1).max(1);
            let help = small(cx.text("projects.pulse.loadHelp"), cx).p(px(12.));
            let lines = found.workload.iter();
            let lines = lines.map(|one| self.draw_load(one, most, cx));
            let lines = lines.collect::<Vec<_>>();
            column().child(help).children(lines)
        } else {
            let lines = found.items.iter().map(|item| self.draw_task(item, cx));
            let lines = lines.collect::<Vec<_>>();
            let pages = (self.offset > 0 || found.total > PAGE)
                .then(|| self.draw_pages(found.total, cx).pt(px(8.)));
            column().children(lines).children(pages)
        };
        let none = (found.total == 0).then(|| {
            quiet(cx.text("projects.pulse.empty"), cx)
                .text_size(px(13.))
                .line_height(px(21.))
                .relative()
                .named("no-tasks")
        });
        let once = (self.projects.len() > 1)
            .then(|| small(cx.text("projects.pulse.unique"), cx).p(px(12.)));
        column()
            .children(partial)
            .child(lines)
            .children(none)
            .children(once)
    }
    fn draw_pages(&self, total: i64, cx: &mut Context<Self>) -> Div {
        let offset = self.offset;
        let step = |this: &mut Self, to: i64, cx: &mut Context<Self>| {
            let owner = this.owner.clone();
            this.choose(this.filter, owner, to.max(0), cx);
        };
        row()
            .gap(px(6.))
            .child(
                bare(small_button("previous"), cx)
                    .worded(cx.text("projects.graph.previous"))
                    .disabled(offset == 0)
                    .on_click(cx.listener(move |this, _, _, cx| step(this, offset - PAGE, cx)))
                    .named("previous-tasks"),
            )
            .child(
                bare(small_button("next"), cx)
                    .worded(cx.text("projects.graph.next"))
                    .disabled(offset + PAGE >= total)
                    .on_click(cx.listener(move |this, _, _, cx| step(this, offset + PAGE, cx)))
                    .named("next-tasks"),
            )
    }
}
impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = measured(
            |this: &mut Self, room, cx| {
                let narrow = room.width < px(NARROW);
                if std::mem::replace(&mut this.narrow, narrow) != narrow {
                    cx.notify();
                }
            },
            cx,
        );
        let body = match &self.found {
            Loaded::Waiting => waiting_rows(5).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.found = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                failed(error, again, cx).h_auto().into_any_element()
            }
            Loaded::Ready(found) => self.draw_found(found, cx).into_any_element(),
        };
        let owner = self.draw_owner(cx);
        column()
            .relative()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .child(room)
            .child(self.draw_filters(cx))
            .children(owner)
            .child(body)
            .named("review")
    }
}

/// `Dec 23` whichever year it is, as the page says when a task is due.
fn month_day(date: Date, language: Language) -> String {
    let form = match language {
        Language::English => "%b %-d",
        Language::Chinese => "%-m\u{6708}%-d\u{65e5}",
    };
    date.strftime(form).to_string()
}
/// Quieter words that may go on in the next line.
pub fn small(words: impl Into<SharedString>, cx: &App) -> Div {
    quiet(words, cx)
        .text_size(px(13.))
        .line_height(px(18.))
        .min_w_0()
}
/// A line that opens what stands under it, in the palette's color.
pub fn fold(
    id: &'static str,
    label: impl Into<SharedString>,
    is_open: bool,
    cx: &App,
) -> Stateful<Div> {
    let (paint, label) = (cx.paint(), label.into());
    let sign = if is_open {
        "arrow_drop_down"
    } else {
        "arrow_right"
    };
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_expanded(is_open)
        .relative()
        .min_w_0()
        .gap(px(4.))
        .rounded(px(4.))
        .text_color(paint.primary)
        .pressed(paint.focus_ring)
        // The sign has room around it, and stands at the edge like the words above it.
        .child(symbol(sign).size(px(18.)).flex_none().ml(px(-6.)))
        .child(div().min_w_0().child(label))
}
/// Words that lead somewhere, in this color until the pointer is on them.
pub fn link(
    id: String,
    words: impl Into<SharedString>,
    ink: gpui::Hsla,
    to: Route,
    cx: &App,
) -> gpui::Stateful<Div> {
    let (paint, words) = (cx.paint(), words.into());
    div()
        .id(SharedString::from(id))
        .role(Role::Link)
        .aria_label(words.clone())
        .relative()
        .min_w_0()
        .font_weight(MEDIUM)
        .text_color(ink)
        .pressed(paint.focus_ring)
        .hover(|link| link.text_color(paint.primary).underline())
        .on_click(move |_, window, cx| open(to.clone(), window, cx))
        .child(words)
}
/// How much of the most something is. The line stands in more height than it takes, as a browser's does.
fn bar(share: f32, cx: &App) -> Div {
    let paint = cx.paint();
    let share = share.clamp(0., 1.);
    let filled = div().h_full().w(relative(share)).bg(paint.primary);
    div().w_full().py(px(2.)).child(
        div()
            .h(px(4.))
            .rounded(px(2.))
            .overflow_hidden()
            .bg(paint.outline_variant)
            .child(filled),
    )
}

/// The person's next steps in all projects that go on, or the tasks of one team: those of its project and of the
/// projects that it depends on.
pub struct Focus {
    team: Option<String>,
    projects: Loaded<Vec<Titled>>,
    /// Which of the groups they are asked about in, where they are too many for one.
    group: usize,
    review: Option<Entity<Review>>,
    copied: bool,
    turn: usize,
    _heard: Subscription,
}
impl Focus {
    pub fn new(team: Option<String>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let heard = cx.follow(
            &["authorization.access.changed", "projects.project."],
            Self::read,
        );
        let mut focus = Self {
            team,
            projects: Loaded::Waiting,
            group: 0,
            review: None,
            copied: false,
            turn: 0,
            _heard: heard,
        };
        focus.read(cx);
        focus
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        if let Some(team) = &self.team {
            let input = api::ProjectGetInput {
                project_id: team.clone(),
                schedule_zone: zone_name(cx),
                ..Default::default()
            };
            let name = format!("project {team}");
            return cx.read::<api::ProjectGet>(&name, input, move |this, answer, cx| {
                this.take(turn, answer.map(|goal| of_team(&goal)), cx);
            });
        }
        let input = api::ProjectListInput {
            state: Some("active".into()),
            scope: Some("all".into()),
            cards: Some(true),
            limit: Some(100),
            ..Default::default()
        };
        let more = input.clone();
        cx.read::<api::ProjectList>("projects with tasks", input, move |this, answer, cx| {
            let Some(next) = answer.as_ref().ok().and_then(|all| all.next_cursor.clone()) else {
                return this.take(turn, answer.map(titled), cx);
            };
            let first = answer.map(titled).unwrap_or_default();
            let more = list::after(more.clone(), next);
            cx.work(
                move |api| list::pages(&api, more, usize::MAX),
                move |this, answer, cx| {
                    let all = answer.map(|more| [first, titled(more)].concat());
                    this.take(turn, all, cx);
                },
            );
        });
    }
    fn take(&mut self, turn: usize, answer: ows_ui::Answer<Vec<Titled>>, cx: &mut Context<Self>) {
        if self.turn != turn {
            return;
        }
        self.projects.take(answer);
        self.show(false, cx);
        cx.notify();
    }
    /// Gives the tasks their projects. Another group is looked at from the beginning.
    fn show(&mut self, anew: bool, cx: &mut Context<Self>) {
        let Some(all) = self.projects.ready() else {
            return;
        };
        self.group = self.group.min(all.len().div_ceil(GROUP).saturating_sub(1));
        let some = all.iter().skip(self.group * GROUP).take(GROUP);
        let some = some.cloned().collect::<Vec<_>>();
        match &self.review {
            _ if some.is_empty() => self.review = None,
            Some(review) if !anew => review.update(cx, |review, cx| review.of(some, cx)),
            _ => {
                let personal = self.team.is_none();
                self.review = Some(cx.new(|cx| Review::new(some, personal, cx)));
            }
        }
    }
    fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(team) = &self.team else { return };
        let route = Route::of(["projects", "team", team]);
        let link = format!("{}/{route}", Workspace::of(cx).api.address());
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        self.copied = true;
        cx.notify();
    }
    fn draw_groups(&self, all: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if all <= GROUP {
            return None;
        }
        let groups = (0..all.div_ceil(GROUP)).map(|group| {
            let (start, end) = (group * GROUP + 1, ((group + 1) * GROUP).min(all));
            let given = [("start", start.into()), ("end", end.into())];
            (group, cx.text_with("projects.pulse.range", &given))
        });
        let view = cx.weak_entity();
        let chosen = move |group: usize, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| {
                this.group = group;
                this.show(true, cx);
                cx.notify();
            });
        };
        let groups = small_choice_button("projects-group", &self.group, groups.collect(), chosen);
        Some(row().child(groups))
    }
}
impl Render for Focus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let team = self.team.is_some();
        let title = if team {
            let name = self.projects.ready().and_then(|all| all.first());
            let title = cx.text("projects.pulse.link");
            name.map_or(title.clone(), |(_, name)| {
                format!("{title} \u{b7} {name}").into()
            })
        } else {
            cx.text("projects.pulse.focus")
        };
        let copy = team.then(|| {
            let label = if self.copied {
                "projects.pulse.copied"
            } else {
                "projects.pulse.copy"
            };
            bare(small_button("copy-overview"), cx)
                .icon(glyph("content_copy").size(px(16.)))
                .worded(cx.text(label))
                .on_click(cx.listener(|this, _, _, cx| this.copy(cx)))
                .named("copy-overview")
        });
        let shared = team.then(|| {
            quiet(cx.text("projects.pulse.shared"), cx)
                .text_size(px(13.))
                .line_height(px(21.))
        });
        let body = match &self.projects {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.projects = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(all) => {
                let none = all
                    .is_empty()
                    .then(|| div().child(cx.text("projects.pulse.empty")));
                let page = pieces::page(WIDE)
                    .children(shared)
                    .children(self.draw_groups(all.len(), cx))
                    .children(self.review.clone())
                    .children(none);
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(page)
                    .into_any_element()
            }
        };
        column()
            .size_full()
            .child(
                main_head(cx)
                    .child(div().flex_1().min_w_0().child(heading(title)))
                    .children(copy),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .named("focus"),
            )
    }
}

fn titled(all: api::ProjectListOutput) -> Vec<Titled> {
    let cards = all.cards.unwrap_or_default().into_iter();
    cards.map(|card| (card.id, card.title.into())).collect()
}
/// The project of a team with those that it depends on, as far as the person may see them.
fn of_team(goal: &Project) -> Vec<Titled> {
    let others = goal.of(Kind::Dependency).into_iter().filter_map(|binding| {
        let title = binding.title.clone().filter(|title| !title.is_empty())?;
        Some((binding.resource.id.clone(), title.into()))
    });
    std::iter::once((goal.id.clone(), goal.title.clone().into()))
        .chain(others)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::projects::project_get::{Binding, Resource};

    #[test]
    fn a_team_looks_at_what_it_depends_on() {
        let tied = |id: &str, title: Option<&str>, role: &str| Binding {
            title: title.map(str::to_owned),
            binding_role: role.into(),
            resource: Resource {
                r#type: Kind::Dependency.resource().0.into(),
                id: id.into(),
                ..Resource::default()
            },
            ..Binding::default()
        };
        let role = Kind::Dependency.resource().1;
        let goal = Project {
            id: "quay".into(),
            title: "Quay".into(),
            bindings: vec![
                tied("signs", Some("Signs"), role),
                tied("closed", None, role),
                tied("before", Some("Before"), Kind::Reference.resource().1),
            ],
            ..Project::default()
        };
        let ids = of_team(&goal).into_iter().map(|(id, _)| id);
        assert_eq!(ids.collect::<Vec<_>>(), ["quay", "signs"]);
    }

    #[test]
    fn a_day_is_said_without_its_year() {
        let day = jiff::civil::date(2027, 1, 5);
        assert_eq!(month_day(day, Language::English), "Jan 5");
        assert_eq!(month_day(day, Language::Chinese), "1\u{6708}5\u{65e5}");
    }
}
