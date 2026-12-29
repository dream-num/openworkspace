//! Several projects at a glance: those of which the person follows something, and collections of their own. Both are
//! kept for the person alone. The page's side is `Portfolio.tsx`.

use std::{collections::HashMap, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, Render, SharedString, Subscription,
    Task, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::{
    self as api,
    preferences_get::{Follow, Portfolio as Collection},
    project_get::Project,
    project_list::Card,
};
use ows_client::Api;
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, When, Words,
    checkbox::Checkbox,
    parts::{
        Pressed, Waits, Worded, bare, button, column, field, heading, input, main_head, measured,
        pointed, quiet, row, small_button, waiting,
    },
    pick::small_choice_button,
    pieces,
    texts::grouped,
    written::seeks,
};

use crate::{
    bits::place,
    focus::{self, Review, fold, link},
    goal::{Asked, Record, requests, zone_name},
    groups::fresh,
    prefs::{self, Prefs},
    sources::{Kind, ms},
};

/// So many projects are on one page, and so many are read at once.
const PAGE: usize = 12;
const AT_ONCE: usize = 3;
/// What a card needs at least, and what is between two.
const CARD: f32 = 360.;
const GAP: f32 = 20.;
/// Whoever types is waited for this long before the workspace is asked.
const TYPING: Duration = Duration::from_millis(160);
const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;

/// What was read of the projects on this page.
struct Read {
    ids: Vec<String>,
    goals: Vec<Arc<Project>>,
    /// Some of them could not be.
    partial: bool,
}

pub struct Portfolio {
    prefs: Entity<Prefs>,
    /// The collection that is shown. Without one it is what the person follows.
    id: Option<String>,
    editing: Option<Entity<Choose>>,
    /// Whether it is to be deleted was asked, and waits for the second press.
    sure: bool,
    page: usize,
    read: Option<Read>,
    /// What was asked for last.
    asked: Option<Vec<String>>,
    requests: HashMap<String, Vec<Asked>>,
    /// The tasks of the projects that are shown, once they were opened.
    review: Option<Entity<Review>>,
    columns: usize,
    narrow: bool,
    turn: usize,
    _heard: [Subscription; 2],
}
impl Portfolio {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = cx.new(|cx| Prefs::new(prefs::HOME, cx));
        let heard = [
            cx.observe(&prefs, |this, _, cx| {
                this.look(cx);
                cx.notify();
            }),
            cx.follow(
                &[
                    "authorization.access.changed",
                    "projects.project.",
                    "todos.item.",
                    "approvals.request.",
                ],
                |this, cx| {
                    this.asked = None;
                    this.look(cx);
                },
            ),
        ];
        Self {
            prefs,
            id: None,
            editing: None,
            sure: false,
            page: 0,
            read: None,
            asked: None,
            requests: HashMap::new(),
            review: None,
            columns: 2,
            narrow: false,
            turn: 0,
            _heard: heard,
        }
    }
    fn collections(&self, cx: &App) -> Vec<Collection> {
        let own = self.prefs.read(cx).value();
        own.and_then(|own| own.portfolios.clone())
            .unwrap_or_default()
    }
    fn follows(&self, cx: &App) -> Vec<Follow> {
        let own = self.prefs.read(cx).value();
        own.and_then(|own| own.follows.clone()).unwrap_or_default()
    }
    fn current(&self, cx: &App) -> Option<Collection> {
        let id = self.id.as_ref()?;
        self.collections(cx).into_iter().find(|one| one.id == *id)
    }
    /// All projects of what is shown, each once.
    fn projects(&self, cx: &App) -> Vec<String> {
        if let Some(current) = self.current(cx) {
            return current.projects;
        }
        let mut all = vec![];
        for follow in self.follows(cx) {
            if !all.contains(&follow.project_id) {
                all.push(follow.project_id);
            }
        }
        all
    }
    fn offset(&self, all: usize) -> usize {
        self.page.min(all.div_ceil(PAGE).saturating_sub(1)) * PAGE
    }
    /// Reads the projects that are to be shown now, unless they were asked for.
    fn look(&mut self, cx: &mut Context<Self>) {
        if self.prefs.read(cx).value().is_none() {
            return;
        }
        let all = self.projects(cx);
        let some = all.iter().skip(self.offset(all.len())).take(PAGE);
        let ids = some.cloned().collect::<Vec<_>>();
        if self.asked.as_ref() == Some(&ids) {
            return;
        }
        self.asked = Some(ids.clone());
        self.turn += 1;
        let (turn, zone) = (self.turn, zone_name(cx));
        let wanted = ids.clone();
        cx.work(
            move |api| goals(&api, &wanted, zone.as_deref()),
            move |this, goals, cx| {
                if this.turn == turn {
                    this.take(ids, goals, cx);
                }
            },
        );
    }
    fn take(&mut self, ids: Vec<String>, goals: Vec<Arc<Project>>, cx: &mut Context<Self>) {
        let same = self.read.as_ref().is_some_and(|read| read.ids == ids);
        if same {
            if let Some(review) = &self.review {
                review.update(cx, |review, cx| review.of(titled(&goals), cx));
            }
        } else {
            self.review = None;
        }
        // The requests of each come after it, as they do for the project itself.
        for goal in &goals {
            let (turn, goal) = (self.turn, goal.clone());
            let id = goal.id.clone();
            cx.work(
                move |api| requests(&api, &goal),
                move |this, asked, cx| {
                    if this.turn == turn {
                        this.requests.insert(id, asked);
                        cx.notify();
                    }
                },
            );
        }
        self.read = Some(Read {
            partial: goals.len() < ids.len(),
            ids,
            goals,
        });
        cx.notify();
    }

    fn choose(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        (self.id, self.page, self.sure) = (id, 0, false);
        self.editing = None;
        self.look(cx);
        cx.notify();
    }
    fn edit(&mut self, of: Collection, window: &mut Window, cx: &mut Context<Self>) {
        let (portfolio, prefs) = (cx.weak_entity(), self.prefs.clone());
        let choose = cx.new(|cx| Choose::new(of, portfolio, prefs, window, cx));
        self.editing = Some(choose);
        cx.notify();
    }
    fn save(&mut self, next: Collection, window: &Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        self.prefs.update(cx, |prefs, cx| {
            let id = next.id.clone();
            let change = move |own: &mut prefs::Own| {
                let all = own.portfolios.get_or_insert_default();
                all.retain(|one| one.id != next.id);
                all.push(next);
            };
            prefs.change(change, window, cx, move |is_saved, _, cx| {
                // What hears that it was saved is told when the change is over.
                cx.defer(move |cx| {
                    let _ = this.update(cx, |this, cx| {
                        if is_saved {
                            this.choose(Some(id), cx);
                        }
                    });
                });
            });
        });
    }
    fn delete(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.sure, true) {
            return cx.notify();
        }
        let Some(id) = self.id.clone() else { return };
        let this = cx.weak_entity();
        self.prefs.update(cx, |prefs, cx| {
            let change = move |own: &mut prefs::Own| {
                own.portfolios
                    .get_or_insert_default()
                    .retain(|one| one.id != id);
            };
            prefs.change(change, window, cx, move |is_saved, _, cx| {
                cx.defer(move |cx| {
                    let _ = this.update(cx, |this, cx| {
                        if is_saved {
                            this.choose(None, cx);
                        }
                    });
                });
            });
        });
    }

    fn draw_choice(&self, cx: &mut Context<Self>) -> Div {
        let current = self.current(cx);
        let following = (None, cx.text("projects.updates.following"));
        let all = self.collections(cx).into_iter();
        let all = all.map(|one| (Some(one.id), SharedString::from(one.name)));
        let all = std::iter::once(following).chain(all).collect();
        let view = cx.weak_entity();
        let chosen = move |id: Option<String>, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| this.choose(id, cx));
        };
        let value = current.as_ref().map(|one| one.id.clone());
        let choice = small_choice_button("portfolio", &value, all, chosen);
        let is_there = self.prefs.read(cx).value().is_some();
        let busy = self.prefs.read(cx).busy;
        let create = bare(small_button("create-portfolio"), cx)
            .worded(cx.text("projects.plan.create"))
            .disabled(!is_there)
            .on_click(cx.listener(|this, _, window, cx| {
                let new = Collection {
                    id: fresh(),
                    ..Collection::default()
                };
                this.edit(new, window, cx);
            }))
            .named("create-portfolio");
        let edit = current.clone().map(|one| {
            bare(small_button("edit-portfolio"), cx)
                .worded(cx.text("projects.work.edit"))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.edit(one.clone(), window, cx)),
                )
                .named("edit-portfolio")
        });
        let label = if self.sure {
            "projects.work.confirm"
        } else {
            "projects.work.delete"
        };
        let delete = current.is_some().then(|| {
            bare(small_button("delete-portfolio"), cx)
                .worded(cx.text(label))
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                .named("delete-portfolio")
        });
        row()
            .flex_wrap()
            .gap(px(6.))
            .child(choice)
            .child(create)
            .children(edit)
            .children(delete)
    }
    /// The tasks of all of them, behind a line that opens them.
    fn draw_tasks(&self, goals: &[Arc<Project>], cx: &mut Context<Self>) -> Div {
        let is_open = self.review.is_some();
        let label = format!(
            "{} \u{b7} {} ({})",
            cx.text("projects.pulse.workload"),
            cx.text("projects.pulse.details"),
            grouped(goals.len() as i64)
        );
        let titled = titled(goals);
        let turn = fold("workload", label, is_open, cx)
            .py(px(8.))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.review = match this.review.take() {
                    Some(_) => None,
                    None => {
                        let titled = titled.clone();
                        Some(cx.new(|cx| Review::new(titled, false, cx)))
                    }
                };
                cx.notify();
            }));
        column()
            .child(row().child(turn.named("workload")))
            .children(self.review.clone())
    }
    fn draw_pages(&self, all: usize, cx: &mut Context<Self>) -> Option<Div> {
        if all <= PAGE {
            return None;
        }
        let offset = self.offset(all);
        let step = |this: &mut Self, page: usize, cx: &mut Context<Self>| {
            this.page = page;
            this.look(cx);
            cx.notify();
        };
        let page = offset / PAGE;
        let shown = format!(
            "{}\u{2013}{} / {}",
            grouped(offset as i64 + 1),
            grouped((offset + PAGE).min(all) as i64),
            grouped(all as i64)
        );
        Some(
            row()
                .gap(px(6.))
                .child(
                    bare(small_button("previous"), cx)
                        .worded(cx.text("projects.graph.previous"))
                        .disabled(offset == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            step(this, page.saturating_sub(1), cx);
                        }))
                        .named("previous-projects"),
                )
                .child(shown)
                .child(
                    bare(small_button("next"), cx)
                        .worded(cx.text("projects.graph.next"))
                        .disabled(offset + PAGE >= all)
                        .on_click(cx.listener(move |this, _, _, cx| step(this, page + 1, cx)))
                        .named("next-projects"),
                ),
        )
    }
    /// The cards side by side, as many as have room, each as high as what it says.
    fn draw_cards(&self, goals: &[Arc<Project>], cx: &mut Context<Self>) -> Div {
        let follows = self.current(cx).is_none().then(|| self.follows(cx));
        let cards = goals.iter().filter_map(|goal| {
            let own = follows.as_ref().map(|all| {
                let own = all.iter().filter(|one| one.project_id == goal.id);
                own.cloned().collect::<Vec<_>>()
            });
            let asked = self.requests.get(&goal.id).map(Vec::as_slice);
            self.draw_card(goal, asked, own.as_deref(), cx)
        });
        let cards = cards.collect::<Vec<_>>();
        let none = (goals.is_empty() && self.editing.is_none()).then(|| {
            div()
                .relative()
                .child(cx.text("projects.updates.empty"))
                .named("nothing-followed")
        });
        let columns = self.columns.min(cards.len()).max(1);
        let mut left = cards.into_iter();
        let mut rows = vec![];
        loop {
            let some = left.by_ref().take(columns).collect::<Vec<_>>();
            if some.is_empty() {
                break;
            }
            let gaps = columns - some.len();
            let some = some
                .into_iter()
                .map(|card| div().flex_1().min_w_0().child(card));
            let gaps = (0..gaps).map(|_| div().flex_1().min_w_0());
            rows.push(
                row()
                    .items_start()
                    .gap(px(GAP))
                    .children(some)
                    .children(gaps),
            );
        }
        column()
            .gap(px(GAP))
            .py(px(6.))
            .children(rows)
            .children(none)
    }
    fn draw_card(
        &self,
        goal: &Project,
        asked: Option<&[Asked]>,
        follows: Option<&[Follow]>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sum = Sum::of(goal, asked, follows, cx.clock().now().date())?;
        let (paint, clock) = (cx.paint(), cx.clock());
        let day = |at: i64| clock.dated(clock.at(at).date());
        let quieter = |words: String| {
            quiet(words, cx)
                .text_size(px(13.))
                .line_height(px(20.))
                .min_w_0()
        };
        let lead = |id: &str, words: String, to: ows_ui::Route| {
            link(format!("{id} {}", goal.id), words, paint.primary, to, cx)
                .font_weight(FontWeight::NORMAL)
        };
        let progress = || place(&goal.id, "progress");
        let head = row()
            .flex_wrap()
            .justify_between()
            .gap(px(12.))
            .text_size(px(18.))
            .line_height(px(24.))
            .child(
                link(
                    format!("open {}", goal.id),
                    goal.title.clone(),
                    paint.primary,
                    ows_ui::Route::of(["projects", "p", &goal.id]),
                    cx,
                )
                .named(format!("card {}", goal.title)),
            )
            .children(sum.health.map(|update| {
                let tone = match update.health.as_str() {
                    "atRisk" => paint.warning,
                    "offTrack" => paint.error,
                    _ => paint.success,
                };
                let label = cx.text(&format!("projects.updates.{}", update.health));
                let to = place(&goal.id, "overview");
                div()
                    .id(SharedString::from(format!("health {}", goal.id)))
                    .role(gpui::Role::Link)
                    .aria_label(label.clone())
                    .relative()
                    .pressed(paint.focus_ring)
                    .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx))
                    .child(tone_chip(label, tone))
            }));
        let mut lines: Vec<AnyElement> = vec![
            quieter(format!(
                "{} \u{b7} {}",
                cx.text("projects.links.owner"),
                sum.owner
            ))
            .into_any_element(),
        ];
        if let Some(due) = goal.deadline() {
            let given = [("date", day(due).into())];
            let words = cx.text_with("projects.panel.deadline", &given);
            lines.push(quieter(words.into()).into_any_element());
        }
        let told = sum.health.and_then(|update| ms(&update.at));
        if let Some(at) = told {
            let words = format!("{} \u{b7} {}", cx.text("projects.work.updated"), day(at));
            lines.push(quieter(words).into_any_element());
        }
        let now = clock.now().timestamp().as_millisecond();
        if told.is_none_or(|at| at < now - WEEK) {
            let words = cx.text("projects.brief.noneProgress");
            lines.push(quieter(words.into()).into_any_element());
        }
        if let Some(update) = sum.health {
            let text = |words: Div| words.line_height(px(22.)).min_w_0().into_any_element();
            lines.push(text(div().child(update.text.clone())));
            for (id, said) in [
                ("projects.summary.next", &update.next),
                ("projects.updates.help", &update.help),
            ] {
                if let Some(said) = said.as_ref().filter(|said| !said.is_empty()) {
                    let label = cx.text(id);
                    let whole = format!("{label} \u{b7} {said}");
                    let strong = gpui::HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    };
                    let words =
                        gpui::StyledText::new(whole).with_highlights([(0..label.len(), strong)]);
                    lines.push(text(div().child(words)));
                }
            }
        }
        if sum.marks.1 > 0 {
            let words = format!(
                "{} \u{b7} {} / {}",
                cx.text("projects.plan.milestones"),
                grouped(sum.marks.0),
                grouped(sum.marks.1)
            );
            let words = lead("marks", words, progress());
            lines.push(row().child(words).into_any_element());
        }
        let (done, count) = sum.tasks;
        let given = [("done", done.into()), ("count", count.into())];
        let words = cx.text_with("projects.plan.completedCount", &given);
        let words = lead("tasks", words.into(), progress());
        lines.push(row().child(words).into_any_element());
        lines.push(bar(done as f32 / count.max(1) as f32, cx).into_any_element());
        let counted =
            |id: &str, count: usize| format!("{} \u{b7} {}", cx.text(id), grouped(count as i64));
        let pending = sum.pending.map(|count| {
            lead(
                "requests",
                counted("projects.nav.approvals", count),
                place(&goal.id, "approvals"),
            )
        });
        lines.push(
            row()
                .flex_wrap()
                .gap(px(16.))
                .py(px(8.))
                .text_size(px(13.))
                .child(counted("projects.work.late", sum.late))
                .child(counted("projects.work.blocked", sum.blocked))
                .children(pending)
                .into_any_element(),
        );
        if let Some((mark, date, is_late)) = sum.next {
            let late = is_late.then(|| {
                tone_chip(cx.text("projects.work.late"), paint.error)
                    .mr(px(8.))
                    .flex_none()
            });
            let words = format!(
                "{} \u{b7} {} \u{b7} {}",
                cx.text("projects.work.milestone"),
                mark.title,
                clock.dated(date)
            );
            let words = lead("mark", words, progress());
            let line = row().flex_wrap().children(late).child(words);
            lines.push(line.into_any_element());
        }
        for task in sum.tracked {
            let known = task.task_schedule.as_ref();
            let state = match known {
                Some(task) if task.overdue => "late",
                Some(task) => task.state.as_str(),
                None => "none",
            };
            let words = format!(
                "{} \u{b7} {}",
                task.title.as_deref().unwrap_or_default(),
                cx.text(&format!("projects.work.{state}"))
            );
            let to = progress().with("task", &task.resource.id);
            let words = lead(&format!("task {}", task.resource.id), words, to);
            lines.push(row().child(words).into_any_element());
        }
        for asked in sum.reviews {
            let state = cx.text(&format!("projects.approval.state.{}", asked.status));
            let words = format!("{} \u{b7} {state}", asked.title);
            let to = place(&goal.id, "approvals");
            let words = lead(&format!("request {}", asked.id), words, to);
            lines.push(row().child(words).into_any_element());
        }
        Some(
            card(self.narrow, cx)
                .relative()
                .gap(px(10.))
                .child(head)
                .children(lines)
                .named(format!("summary {}", goal.title))
                .into_any_element(),
        )
    }
}

fn titled(goals: &[Arc<Project>]) -> Vec<focus::Titled> {
    let goals = goals.iter();
    goals
        .map(|goal| (goal.id.clone(), goal.title.clone().into()))
        .collect()
}
/// A few at a time, so that a long page leaves the workspace room for others. What cannot be read is left out.
fn goals(api: &Api, ids: &[String], zone: Option<&str>) -> Vec<Arc<Project>> {
    let read = |id: &String| {
        let input = api::ProjectGetInput {
            project_id: id.clone(),
            schedule_zone: zone.map(str::to_owned),
            ..Default::default()
        };
        api.call::<api::ProjectGet>(&input).ok().map(Arc::new)
    };
    let mut all = vec![];
    for some in ids.chunks(AT_ONCE) {
        std::thread::scope(|scope| {
            let some = some.iter().map(|id| scope.spawn(move || read(id)));
            let some = some.collect::<Vec<_>>();
            all.extend(some.into_iter().filter_map(|one| one.join().ok().flatten()));
        });
    }
    all
}
fn card(narrow: bool, cx: &App) -> Div {
    column()
        .w_full()
        .min_w_0()
        .p(px(if narrow { 14. } else { 20. }))
        .border_1()
        .border_color(cx.paint().outline_variant)
        .rounded(px(18.))
}
/// A word in a color that says how it stands, on a breath of the same.
fn tone_chip(label: SharedString, tone: Hsla) -> Div {
    row()
        .px(px(10.))
        .py(px(3.))
        .rounded(px(20.))
        .bg(tone.opacity(0.1))
        .text_color(tone)
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .child(label)
}

type Update = api::project_get::Update;
type Mark = api::project_get::Milestone;
type Bound = api::project_get::Binding;
/// What a card says of a project.
struct Sum<'a> {
    owner: &'a str,
    /// The last word on how it goes.
    health: Option<&'a Update>,
    /// How many of its milestones and of its tasks are done, and how many there are.
    marks: (i64, i64),
    tasks: (i64, i64),
    late: usize,
    blocked: usize,
    /// How many requests wait, once they are known.
    pending: Option<usize>,
    /// The next milestone, its day, and whether that is over.
    next: Option<(&'a Mark, jiff::civil::Date, bool)>,
    /// What the person follows of it.
    tracked: Vec<&'a Bound>,
    reviews: Vec<&'a crate::goal::Request>,
}
impl<'a> Sum<'a> {
    /// None where the person follows something of it that is not there any more. Without `follows` it is in a
    /// collection of theirs.
    fn of(
        goal: &'a Project,
        asked: Option<&'a [Asked]>,
        follows: Option<&[Follow]>,
        today: jiff::civil::Date,
    ) -> Option<Self> {
        let found = |kind: &str, id: &str| {
            follows.is_some_and(|all| all.iter().any(|one| one.kind == kind && one.id == id))
        };
        let state = |task: &Bound| {
            let known = task.task_schedule.as_ref();
            known.map(|known| known.state.clone()).unwrap_or_default()
        };
        let tasks = goal.of(Kind::Task).into_iter();
        let tasks = tasks.filter(|task| task.task_schedule.is_some() && state(task) != "dismissed");
        let tasks = tasks.collect::<Vec<_>>();
        let done = tasks.iter().filter(|task| state(task) == "done").count();
        let open = tasks.iter().filter(|task| state(task) != "done");
        let open = open.copied().collect::<Vec<_>>();
        let is_open = |id: &String| open.iter().any(|task| task.resource.id == *id);
        let plan = goal.plan.as_ref();
        let ties = plan.map(|plan| plan.dependencies.as_slice());
        let ties = ties.unwrap_or_default().iter();
        let mut blocked = ties
            .filter(|tie| is_open(&tie.before) && is_open(&tie.after))
            .map(|tie| tie.after.as_str())
            .collect::<Vec<_>>();
        blocked.sort_unstable();
        blocked.dedup();
        let marks = plan.map(|plan| plan.milestones.as_slice());
        let marks = marks.unwrap_or_default();
        let next = marks.iter().filter(|mark| !mark.done);
        let next = next.min_by(|a, b| a.date.cmp(&b.date));
        let next = next.and_then(|mark| {
            let date = mark.date.parse::<jiff::civil::Date>().ok()?;
            Some((mark, date, date < today))
        });
        let asked = asked.map(|asked| {
            let asked = asked.iter().filter_map(|one| one.request.as_ref());
            asked.collect::<Vec<_>>()
        });
        let pending = asked.as_ref().map(|asked| {
            let waits = asked.iter().filter(|one| one.status == "pending");
            waits.count()
        });
        let tracked = tasks
            .iter()
            .filter(|task| found("task", &task.resource.id))
            .copied()
            .collect::<Vec<_>>();
        let reviews = asked.into_iter().flatten();
        let reviews = reviews.filter(|one| found("approval", &one.id));
        let reviews = reviews.collect::<Vec<_>>();
        let nothing = tracked.is_empty() && reviews.is_empty();
        if follows.is_some() && nothing && !found("project", &goal.id) {
            return None;
        }
        let owner = goal.person(&goal.owner_id);
        let owner = owner.and_then(|person| person.name.as_deref());
        let updates = goal.progress.as_ref();
        Some(Self {
            owner: owner
                .filter(|name| !name.is_empty())
                .unwrap_or(&goal.owner_id),
            health: updates.and_then(|progress| progress.updates.last()),
            marks: (
                marks.iter().filter(|mark| mark.done).count() as i64,
                marks.len() as i64,
            ),
            tasks: (done as i64, tasks.len() as i64),
            late: open
                .iter()
                .filter(|task| task.task_schedule.as_ref().is_some_and(|task| task.overdue))
                .count(),
            blocked: blocked.len(),
            pending,
            next,
            tracked,
            reviews,
        })
    }
}

impl Render for Portfolio {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = measured(
            |this: &mut Self, room, cx| {
                let wide = f32::from(room.width);
                let columns = (((wide + GAP) / (CARD + GAP)) as usize).max(1);
                let now = (columns, wide < 700.);
                if (this.columns, this.narrow) != now {
                    (this.columns, this.narrow) = now;
                    cx.notify();
                }
            },
            cx,
        );
        let all = self.projects(cx).len();
        let error = self
            .prefs
            .read(cx)
            .error
            .clone()
            .map(|error| div().text_color(cx.paint().error).child(error));
        // Until the ones that were asked for are there, those before them are not shown for them.
        let read = self
            .read
            .as_ref()
            .filter(|read| self.asked.as_ref().is_none_or(|ids| *ids == read.ids));
        let partial = read.is_some_and(|read| read.partial);
        let partial = partial.then(|| div().child(cx.text("projects.summary.unavailable")));
        let editing = self.editing.clone();
        let shown = match read {
            None => vec![
                div()
                    .relative()
                    .h(px(80.))
                    .child(waiting(cx))
                    .into_any_element(),
            ],
            Some(read) => {
                let tasks = (!read.goals.is_empty() && editing.is_none())
                    .then(|| self.draw_tasks(&read.goals, cx).into_any_element());
                let cards = self.draw_cards(&read.goals, cx).into_any_element();
                tasks.into_iter().chain([cards]).collect()
            }
        };
        let page = pieces::page(focus::WIDE)
            .child(self.draw_choice(cx))
            .children(partial)
            .children(error)
            .children(editing)
            .children(shown)
            .children(self.draw_pages(all, cx));
        column()
            .size_full()
            .child(
                main_head(cx)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(heading(cx.text("projects.updates.portfolio"))),
                    )
                    .child(quiet(cx.text("projects.brief.private"), cx).flex_none()),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div().size_full().overflow_y_scrollbar().child(
                            div()
                                .relative()
                                .child(room.max_w(px(focus::WIDE - 32.)))
                                .child(page),
                        ),
                    )
                    .named("portfolio-page"),
            )
    }
}

/// The projects of a collection, chosen out of all that go on.
struct Choose {
    of: Collection,
    portfolio: gpui::WeakEntity<Portfolio>,
    prefs: Entity<Prefs>,
    name: Entity<InputState>,
    find: Entity<InputState>,
    ids: Vec<String>,
    found: Loaded<Vec<Card>>,
    pause: Option<Task<()>>,
    turn: usize,
    _heard: [Subscription; 3],
}
impl Choose {
    fn new(
        of: Collection,
        portfolio: gpui::WeakEntity<Portfolio>,
        prefs: Entity<Prefs>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .validate(|name, _| name.chars().count() <= 100)
                .default_value(of.name.clone())
        });
        let hint = cx.text("projects.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        name.update(cx, |name, cx| name.focus(window, cx));
        let heard = [
            cx.observe(&name, |_, _, cx| cx.notify()),
            cx.subscribe(&find, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.look(cx);
                }
            }),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
        ];
        let mut choose = Self {
            ids: of.projects.clone(),
            of,
            portfolio,
            prefs,
            name,
            find,
            found: Loaded::Waiting,
            pause: None,
            turn: 0,
            _heard: heard,
        };
        choose.look(cx);
        choose
    }
    fn look(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        self.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING).await;
            let _ = this.update(cx, |this, cx| {
                let wanted = this.find.read(cx).value().trim().to_owned();
                let input = api::ProjectListInput {
                    state: Some("active".into()),
                    scope: Some("all".into()),
                    cards: Some(true),
                    limit: Some(50),
                    query: Some(wanted).filter(|wanted| !wanted.is_empty()),
                    ..Default::default()
                };
                cx.call::<api::ProjectList>(input, move |this, answer, cx| {
                    if this.turn == turn {
                        this.found
                            .take(answer.map(|answer| answer.cards.unwrap_or_default()));
                        cx.notify();
                    }
                });
            });
        }));
    }
    fn save(&mut self, window: &Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() || self.ids.is_empty() {
            return;
        }
        let next = Collection {
            id: self.of.id.clone(),
            name,
            projects: self.ids.clone(),
        };
        let _ = self
            .portfolio
            .update(cx, |portfolio, cx| portfolio.save(next, window, cx));
    }
}
impl Render for Choose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.prefs.read(cx).busy;
        let named = !self.name.read(cx).value().trim().is_empty();
        let ready = !busy && named && !self.ids.is_empty();
        let error = match &self.found {
            Loaded::Failed(error) => Some(cx.problem(error)),
            _ => None,
        };
        let error = error.map(|error| div().text_color(cx.paint().error).child(error));
        let cards = self.found.ready();
        let none = cards
            .is_some_and(Vec::is_empty)
            .then(|| div().child(cx.text("projects.work.none")));
        let lines = cards.into_iter().flatten().map(|card| {
            let id = card.id.clone();
            let tick = Checkbox::new(SharedString::from(format!("choose {id}")))
                .label(card.title.clone())
                .checked(self.ids.contains(&id))
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.ids.retain(|one| *one != id);
                    if *on {
                        this.ids.push(id.clone());
                    }
                    cx.notify();
                }));
            pointed(tick, format!("choose {}", card.title))
        });
        let lines = lines.collect::<Vec<_>>();
        let list = column()
            .id("choices")
            .max_h(px(240.))
            .overflow_y_scrollbar()
            .gap(px(8.))
            .children(lines)
            .children(none);
        let label = format!(
            "{} \u{b7} {}",
            cx.text("projects.work.save"),
            grouped(self.ids.len() as i64)
        );
        let save = button("save-portfolio")
            .primary()
            .label(label)
            .waits(!ready, cx)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            .named("save-portfolio");
        let portfolio = self.portfolio.clone();
        let cancel = bare(button("cancel-portfolio"), cx)
            .label(cx.text("projects.work.cancel"))
            .on_click(move |_, _, cx| {
                let _ = portfolio.update(cx, |portfolio, cx| {
                    portfolio.editing = None;
                    cx.notify();
                });
            })
            .named("cancel-portfolio");
        let name = div()
            .relative()
            .child(input(&self.name, cx))
            .named("portfolio-name");
        card(false, cx)
            .relative()
            .gap(px(14.))
            .child(field(cx.text("projects.updates.portfolio"), name, cx))
            .child(
                div()
                    .relative()
                    .child(input(seeks(&self.find, cx), cx))
                    .named("find-projects"),
            )
            .children(error)
            .child(list)
            .child(row().gap(px(6.)).child(save).child(cancel))
            .named("choose-projects")
    }
}

/// How far a project is, as a line that fills.
fn bar(share: f32, cx: &App) -> Div {
    let paint = cx.paint();
    let share = share.clamp(0., 1.);
    let filled = div().h_full().w(relative(share)).rounded_full();
    div()
        .w_full()
        .h(px(8.))
        .rounded_full()
        .overflow_hidden()
        .bg(paint.surface_tonal)
        .child(filled.bg(paint.primary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use ows_api::projects::project_get::{Dependency, Milestone, Plan, Resource, TaskSchedule};

    fn task(id: &str, state: &str, overdue: bool) -> Bound {
        let (kind, role) = Kind::Task.resource();
        Bound {
            binding_role: role.into(),
            resource: Resource {
                r#type: kind.into(),
                id: id.into(),
                ..Resource::default()
            },
            task_schedule: Some(TaskSchedule {
                state: state.into(),
                overdue,
                ..TaskSchedule::default()
            }),
            ..Bound::default()
        }
    }
    fn goal() -> Project {
        let mark = |id: &str, date: &str, done: bool| Milestone {
            id: id.into(),
            date: date.into(),
            done,
            ..Milestone::default()
        };
        let tie = |before: &str, after: &str| Dependency {
            before: before.into(),
            after: after.into(),
        };
        Project {
            id: "quay".into(),
            owner_id: "ada".into(),
            bindings: vec![
                task("a", "done", true),
                task("b", "open", true),
                task("c", "pending", false),
                task("d", "open", false),
                task("e", "dismissed", true),
            ],
            plan: Some(Plan {
                milestones: vec![
                    mark("live", "2026-12-30", false),
                    mark("scope", "2026-11-02", true),
                    mark("trial", "2026-12-20", false),
                ],
                // What is done holds nobody up, and who waits for two is one.
                dependencies: vec![tie("a", "b"), tie("b", "c"), tie("d", "c")],
                ..Plan::default()
            }),
            ..Project::default()
        }
    }

    #[test]
    fn a_card_counts_what_is_open() {
        let goal = goal();
        let sum = Sum::of(&goal, None, None, date(2026, 12, 24)).expect("a card");
        assert_eq!((sum.tasks, sum.marks), ((1, 4), (1, 3)));
        assert_eq!((sum.late, sum.blocked, sum.pending), (1, 1, None));
        let (mark, _, is_late) = sum.next.expect("a milestone");
        assert_eq!((mark.id.as_str(), is_late), ("trial", true));
        assert_eq!(sum.owner, "ada");
    }

    #[test]
    fn what_is_followed_brings_its_project() {
        let goal = goal();
        let today = date(2026, 12, 24);
        let follow = |kind: &str, id: &str| Follow {
            project_id: "quay".into(),
            kind: kind.into(),
            id: id.into(),
        };
        let gone = [follow("task", "e")];
        assert!(Sum::of(&goal, None, Some(&gone), today).is_none());
        let one = [follow("task", "b")];
        let sum = Sum::of(&goal, None, Some(&one), today).expect("a card");
        assert_eq!(sum.tracked.len(), 1);
        let whole = [follow("project", "quay")];
        assert!(Sum::of(&goal, None, Some(&whole), today).is_some());
    }
}
