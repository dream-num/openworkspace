//! Connections: what the parts of the project have to do with each other and with another project, on a map or as a
//! list, each with the record it stands in.

mod side;
mod tools;

use crate::{
    bits::{small, tool},
    goal::{Goal, requests, zone, zone_name},
    map::{self, Bundle, Drawn, FEW, FEW_OF_TWO, Line, Map, Mode, draw_card},
    relations::{Found, Group, Tie, found, groups},
    sources::{self, Kind},
};
use gpui::{
    AnyElement, App, Bounds, Context, Entity, IntoElement, Pixels, Render, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::{self as api, project_get::Project, project_list::Suggestion};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, When, Words,
    parts::{column, glyph, measured, row, waiting_rows},
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};

/// What stays free under the graph.
const BELOW: f32 = 16.;
/// How wide the graph is and how high the window, and where the graph begins in it.
type Stands = ((Pixels, Pixels), Option<f32>);
const PAGE: usize = 40;
/// How many connections of one thing are listed before more are asked for.
const SOME: usize = 30;
/// The width under which what is known of the chosen one is no longer beside the map, and the one under which the
/// filters fold.
const BESIDE: f32 = 920.;
const FOLDED: f32 = 760.;
/// Up to here the graph is a list until the map is asked for.
const SMALL: f32 = 780.;
const DAY: i64 = 86_400_000;
/// From this many lines on, the map says how many there are of each sort before it draws them all.
const DENSE: usize = 48;

/// The project that is compared, with what was read of it.
struct Other {
    id: String,
    project: Loaded<(Arc<Project>, Arc<Found>)>,
}

pub struct Graph {
    goal: Entity<Goal>,
    map: Entity<Map>,
    list: bool,
    mode: Mode,
    find: Entity<InputState>,
    category: &'static str,
    kind: &'static str,
    days: i64,
    common: bool,
    page: usize,
    chosen: Option<String>,
    /// Something outside of what is shown, that is looked at without leaving it.
    aside: Option<String>,
    /// Whether the filters are unfolded where there is no room for all of them.
    filters: bool,
    /// How wide the section is.
    room: f32,
    stands: Rc<Cell<Stands>>,
    limit: usize,
    /// By how many minutes the first project's bookings are moved to see whether they would overlap.
    minutes: i64,
    offers: Option<Loaded<Vec<Suggestion>>>,
    other: Option<Other>,
    own: Arc<Found>,
    /// How many lines the map has, and what stands for them where they are too many.
    lines: usize,
    bundles: Vec<Bundle>,
    _heard: [Subscription; 3],
}
/// What the filters leave over.
struct Shown {
    all: Vec<Group>,
    groups: Vec<Group>,
    ties: Vec<Tie>,
    kinds: Vec<&'static str>,
}

impl Graph {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.graph.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let map = cx.new(Map::new);
        let heard = [
            cx.observe(&goal, |this, _, cx| {
                this.collect(cx);
                this.arrange(cx);
            }),
            cx.subscribe(&find, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.page = 0;
                    this.arrange(cx);
                }
            }),
            cx.subscribe_in(&map, window, |this, _, said, window, cx| match said {
                map::Said::Choose(key) => this.look(key.clone(), window, cx),
                map::Said::Only(kind) => {
                    (this.category, this.page) = (kind, 0);
                    this.arrange(cx);
                }
                map::Said::Widen => {
                    this.goal.update(cx, |goal, cx| goal.widen(!goal.wide, cx));
                }
            }),
        ];
        let mut graph = Self {
            goal,
            map,
            list: false,
            mode: Mode::Overview,
            find,
            category: "",
            kind: "",
            days: 0,
            common: false,
            page: 0,
            chosen: None,
            aside: None,
            filters: false,
            room: 0.,
            stands: Rc::default(),
            limit: SOME,
            minutes: 0,
            offers: None,
            other: None,
            own: Arc::default(),
            lines: 0,
            bundles: vec![],
            _heard: heard,
        };
        graph.collect(cx);
        graph.arrange(cx);
        graph
    }
    /// Looks at one thing, as a route asks for it.
    pub fn focus(&mut self, key: &str, cx: &mut Context<Self>) {
        self.choose(key.to_owned(), cx);
    }
    fn choose(&mut self, key: String, cx: &mut Context<Self>) {
        (self.limit, self.minutes) = (SOME, 0);
        let shown = self.shown(cx).groups;
        let at = shown.iter().position(|group| group.item().key == key);
        if at.is_none() && !shown.is_empty() {
            // Found by a tie, though the search or a filter leaves it out: what is shown stays as it is.
            self.aside = Some(key);
            return cx.notify();
        }
        (self.aside, self.mode) = (None, Mode::Focus);
        self.page = at.unwrap_or_default() / PAGE;
        self.chosen = Some(key);
        self.arrange(cx);
    }
    /// Chooses one, and shows what is known of it in a dialog where it has no place beside.
    fn look(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(key, cx);
        if self.is_narrow() && !window.has_active_dialog(cx) {
            side::show(cx.entity(), window, cx);
        }
    }
    fn is_narrow(&self) -> bool {
        self.room > 0. && self.room <= BESIDE
    }
    fn collect(&mut self, cx: &mut Context<Self>) {
        let goal = self.goal.read(cx);
        if let Some(project) = goal.ready() {
            let asked = goal.asked.ready().cloned().unwrap_or_default();
            self.own = Arc::new(found(&project, &goal.all(), &asked));
        }
    }
    fn waits(&self, cx: &App) -> bool {
        let goal = self.goal.read(cx);
        goal.rows.ready().is_none() || goal.asked.ready().is_none()
    }
    fn since(&self, cx: &App) -> i64 {
        let now = cx.clock().now().timestamp().as_millisecond();
        if self.days > 0 {
            now - self.days * DAY
        } else {
            0
        }
    }
    fn shown(&self, cx: &App) -> Shown {
        let other = self.other.as_ref().and_then(|other| other.project.ready());
        let other = other.map(|(_, found)| found.clone()).unwrap_or_default();
        let paths = self.own.paths.iter().chain(&other.paths);
        let mut all = groups(paths, self.since(cx));
        if self.common {
            all.retain(|group| group.shared);
        }
        let keys = all
            .iter()
            .map(|group| group.item().key.as_str())
            .collect::<HashSet<_>>();
        let ties = self.own.ties.iter().chain(&other.ties);
        let ties =
            ties.filter(|tie| keys.contains(tie.from.as_str()) && keys.contains(tie.to.as_str()));
        let ties = ties.cloned().collect::<Vec<_>>();
        let mut kinds: Vec<&'static str> = vec![];
        for tie in &ties {
            if !kinds.contains(&tie.kind) {
                kinds.push(tie.kind);
            }
        }
        let kind = if kinds.contains(&self.kind) {
            self.kind
        } else {
            ""
        };
        let ties = ties
            .into_iter()
            .filter(|tie| kind.is_empty() || tie.kind == kind)
            .collect::<Vec<_>>();
        let ends = ties
            .iter()
            .flat_map(|tie| [tie.from.as_str(), tie.to.as_str()]);
        let ends = ends.collect::<HashSet<_>>();
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let fits = |group: &&Group| {
            let item = group.item();
            (self.category.is_empty() || item.category == self.category)
                && (kind.is_empty() || ends.contains(item.key.as_str()))
                && group
                    .rows
                    .iter()
                    .any(|row| row.title.to_lowercase().contains(&wanted))
        };
        let groups = all.iter().filter(fits).cloned().collect();
        Shown {
            groups,
            ties,
            kinds,
            all,
        }
    }
    /// Gives the map what it draws.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let places = shown.groups.iter().enumerate();
        let places = places
            .map(|(at, group)| (group.item().key.as_str(), at))
            .collect::<HashMap<_, _>>();
        let mut seen = HashSet::new();
        let mut lines = vec![];
        for tie in &shown.ties {
            let (Some(from), Some(to)) =
                (places.get(tie.from.as_str()), places.get(tie.to.as_str()))
            else {
                continue;
            };
            if from != to && seen.insert((from.min(to), from.max(to))) {
                lines.push(Line {
                    from: *from,
                    to: *to,
                    kind: tie.kind,
                });
            }
        }
        let Some(goal) = self.goal.read(cx).ready() else {
            return cx.notify();
        };
        let mut projects = vec![(goal.id.clone(), goal.title.clone())];
        if let Some((other, _)) = self.other.as_ref().and_then(|other| other.project.ready()) {
            projects.push((other.id.clone(), other.title.clone()));
        }
        // So many lines say nothing at once: how many there are of each sort does.
        let is_many = self.mode == Mode::Overview && self.other.is_none() && lines.len() > DENSE;
        self.lines = lines.len();
        let kinds = shown.groups.iter().map(|group| group.item().category);
        let kinds = kinds.collect::<Vec<_>>();
        let drawn = Drawn {
            projects,
            chosen: self.focus_of(&shown).map(|group| group.item().key.clone()),
            bundles: if is_many {
                bundles(&kinds, &lines)
            } else {
                vec![]
            },
            groups: shown.groups,
            lines,
            mode: self.mode,
        };
        self.bundles.clone_from(&drawn.bundles);
        self.map.update(cx, |map, cx| map.show(drawn, cx));
        cx.notify();
    }
    /// The one that is chosen among what is shown, or the first.
    fn focus_of<'a>(&self, shown: &'a Shown) -> Option<&'a Group> {
        let is_it = |group: &&Group| Some(&group.item().key) == self.chosen.as_ref();
        let found = shown.groups.iter().find(is_it);
        found.or(shown.groups.first())
    }
    /// What is looked at, which may be outside of what is shown.
    fn chosen<'a>(&self, shown: &'a Shown) -> Option<&'a Group> {
        let is_it = |group: &&Group| Some(&group.item().key) == self.aside.as_ref();
        let aside = shown.all.iter().find(is_it);
        aside.or_else(|| self.focus_of(shown))
    }
    fn offer(&mut self, cx: &mut Context<Self>) {
        if self.offers.take().is_some() {
            return cx.notify();
        }
        self.offers = Some(Loaded::Waiting);
        let input = api::ProjectListInput {
            related_to: Some(self.goal.read(cx).id.clone()),
            limit: Some(200),
            ..Default::default()
        };
        cx.call::<api::ProjectList>(input, |this, answer, cx| {
            if let Some(offers) = &mut this.offers {
                offers.take(answer.map(|answer| answer.suggestions.unwrap_or_default()));
            }
            cx.notify();
        });
        cx.notify();
    }
    fn compare(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        (self.offers, self.common, self.chosen) = (None, false, None);
        self.aside = None;
        (self.kind, self.mode, self.page) = ("", Mode::Overview, 0);
        self.other = id.clone().map(|id| Other {
            id,
            project: Loaded::Waiting,
        });
        self.arrange(cx);
        let Some(id) = id else { return };
        let (zone, today) = (zone(cx), cx.clock().now().date());
        // Who does a task comes along only where it is said in which zone its days are meant.
        let input = api::ProjectGetInput {
            project_id: id.clone(),
            schedule_zone: zone_name(cx),
            ..Default::default()
        };
        cx.work(
            move |api| {
                let project = Arc::new(api.call::<api::ProjectGet>(&input)?);
                let during = sources::window(today, &zone, 0);
                let rows = sources::rows(&api, &project, &Kind::ALL, &zone, during);
                let found = found(&project, &rows, &requests(&api, &project));
                Ok((project, Arc::new(found)))
            },
            move |this, answer, cx| {
                if let Some(other) = this.other.as_mut().filter(|other| other.id == id) {
                    other.project.take(answer);
                    this.arrange(cx);
                }
            },
        );
    }

    fn draw_list(&self, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let pages = shown.groups.len().div_ceil(PAGE).max(1);
        let page = self.page.min(pages - 1);
        let chosen = self.focus_of(shown).map(|group| group.item().key.clone());
        let is_narrow = self.is_narrow();
        let is_two = self.other.is_some();
        let lines = shown.groups.iter().skip(page * PAGE).take(PAGE);
        let lines = lines.map(|group| {
            let item = group.item();
            // With nothing beside the list, a line is marked only once it was opened.
            let on = chosen.as_ref() == Some(&item.key)
                && (!is_narrow || self.chosen.as_ref() == Some(&item.key));
            let key = item.key.clone();
            let choose = cx.listener(move |this, _, window, cx| {
                this.look(key.clone(), window, cx);
            });
            draw_card(group, on, is_two, cx)
                .flex_none()
                .py(px(10.))
                .rounded(px(10.))
                .when(on, |line| {
                    line.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                })
                .when(!on, |line| line.hover(|line| line.bg(paint.state_hover)))
                .on_click(choose)
                .child(glyph("chevron_right").size(px(16.)))
                .named(format!("connection {}", item.title))
        });
        let lines = lines.collect::<Vec<_>>();
        let turn = (pages > 1).then(|| {
            let turn = |id, label: &str, to: Option<usize>, cx: &mut Context<Self>| {
                tool(id, "", cx.text(label), cx)
                    .disabled(to.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = to.unwrap_or_default();
                        cx.notify();
                    }))
                    .named(id)
            };
            let (before, after) = (page.checked_sub(1), Some(page + 1).filter(|to| *to < pages));
            row()
                .flex_none()
                .justify_center()
                .gap(px(10.))
                .pb(px(12.))
                .text_size(px(13.))
                .child(turn("graph-before", "projects.graph.previous", before, cx))
                .child(format!("{} / {pages}", page + 1))
                .child(turn("graph-after", "projects.graph.next", after, cx))
        });
        let list = column().p(px(8.)).children(lines);
        column()
            .relative()
            .size_full()
            .bg(paint.surface)
            .child(match is_narrow {
                true => list.into_any_element(),
                false => {
                    let list = list.flex_1().min_h_0().overflow_y_scrollbar();
                    list.into_any_element()
                }
            })
            .children(turn)
            .named("connections")
            .into_any_element()
    }
}

/// How many lines there are of each sort, the most first.
fn bundles(kinds: &[&'static str], lines: &[Line]) -> Vec<Bundle> {
    let mut all: Vec<Bundle> = vec![];
    for line in lines.iter().filter(|line| line.kind != "mentions") {
        let [from, to] = [line.from, line.to].map(|at| kinds[at]);
        let is_it = |one: &&mut Bundle| (one.from, one.kind, one.to) == (from, line.kind, to);
        match all.iter_mut().find(is_it) {
            Some(known) => known.count += 1,
            None => all.push(Bundle {
                from,
                kind: line.kind,
                to,
                count: 1,
            }),
        }
    }
    all.sort_by_key(|one| std::cmp::Reverse(one.count));
    all
}

impl Graph {
    /// Notes where the graph begins in the window, for the height that is left for it. What is scrolled away does not
    /// change that.
    fn draw_place(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (stands, this) = (self.stands.clone(), cx.entity_id());
        let note = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            let room = ows_ui::frame::inner(window);
            let place = (bounds.size.width, room.size.height);
            let top = f32::from(bounds.top() - room.top());
            let (before, known) = stands.get();
            if before != place || known.is_none_or(|known| known < top) {
                stands.set((place, Some(top)));
                cx.notify(this);
            }
        };
        gpui::canvas(note, |_, (), _, _| {}).absolute().size_full()
    }
}
impl Render for Graph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let shown = self.shown(cx);
        let wide = self.goal.read(cx).wide;
        if self.map.read(cx).wide != wide {
            self.map.update(cx, |map, cx| {
                map.wide = wide;
                cx.notify();
            });
        }
        let other = self.other.as_ref();
        let trouble = other.and_then(|other| match &other.project {
            Loaded::Failed(error) => Some(cx.problem(error)),
            _ => None,
        });
        let behind = other.and_then(|other| other.project.ready());
        let behind = behind.is_some_and(|other| other.1.incomplete);
        let unsure = !self.waits(cx) && (self.own.incomplete || behind);
        let unsure = (unsure || trouble.is_some()).then(|| {
            let words = trouble.unwrap_or_else(|| cx.text("projects.graph.error"));
            row().flex_wrap().gap(px(4.)).says(words).child(
                tool("graph-again", "", cx.text("projects.graph.retry"), cx)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.goal.update(cx, |goal, cx| goal.read(cx));
                        let other = this.other.as_ref().map(|other| other.id.clone());
                        if other.is_some() {
                            this.compare(other, cx);
                        }
                    }))
                    .named("graph-again"),
            )
        });
        let guesses = !self.list && shown.ties.iter().any(|tie| tie.kind == "mentions");
        let guesses = guesses.then(|| small(cx.text("projects.graph.hint"), false, cx));
        let is_comparing = other.is_some_and(|other| matches!(other.project, Loaded::Waiting));
        let waits = self.waits(cx) || is_comparing;
        let is_narrow = self.is_narrow();
        let body = if shown.groups.is_empty() {
            if waits {
                waiting_rows(6).into_any_element()
            } else {
                row()
                    .flex_wrap()
                    .gap(px(4.))
                    .says(cx.text("projects.graph.empty"))
                    .children(self.draw_clear(cx))
                    .into_any_element()
            }
        } else {
            let evidence = self.chosen(&shown).filter(|_| !is_narrow).cloned();
            let evidence = evidence.map(|group| {
                div()
                    .flex_none()
                    .w(px((self.room * 0.29).max(300.)))
                    .h_full()
                    .overflow_y_scrollbar()
                    .p(px(18.))
                    .border_s_1()
                    .border_color(paint.outline_variant)
                    // Inside the round corners of the frame, whose ground is the map's.
                    .rounded_e(px(19.))
                    .bg(paint.surface)
                    .child(self.draw_evidence(&group, &shown, cx))
            });
            let main = if self.list {
                self.draw_list(&shown, cx)
            } else {
                self.map.clone().into_any_element()
            };
            let inner = f32::from(ows_ui::frame::inner(window).size.height);
            let is_dense = shown.groups.len() > if other.is_some() { FEW_OF_TWO } else { FEW };
            // Beside what is known, both have the height that is left. Alone, a map has a part of the window, a few
            // cards what they need, and a list all of its lines.
            let high = if !is_narrow {
                let above = self.stands.get().1.unwrap_or(inner * 0.36);
                Some((inner - above - BELOW).max(350.))
            } else if self.list {
                None
            } else if is_dense {
                Some((inner * 0.54).clamp(360., 690.))
            } else {
                (self.room > map::COLUMN).then_some(370.)
            };
            row()
                .items_start()
                .overflow_hidden()
                .rounded(px(20.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_tonal)
                .when_some(high, |frame, high| frame.h(px(high)))
                .relative()
                .child(self.draw_place(cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(high.is_some(), |field| field.h_full())
                        .child(main),
                )
                .children(evidence)
                .into_any_element()
        };
        let measure = measured(
            |this: &mut Self, room, cx| {
                let now = f32::from(room.width);
                let before = std::mem::replace(&mut this.room, now);
                if before == 0. && now <= SMALL {
                    this.list = true;
                    this.arrange(cx);
                }
                if before != now {
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .gap(px(12.))
            .child(measure)
            .child(self.draw_tools(&shown, cx))
            .children(self.draw_offers(cx))
            .child(self.draw_filters(&shown, cx))
            .children(self.draw_bundles(cx))
            .children(guesses)
            .children(unsure)
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_one_sort_are_counted_together() {
        let line = |from, to, kind| Line { from, to, kind };
        let lines = [
            line(0, 1, "assigned"),
            line(2, 1, "assigned"),
            line(2, 3, "mentions"),
            line(1, 0, "assigned"),
        ];
        let all = bundles(&["task", "person", "task", "file"], &lines);
        let all = all.iter().map(|one| (one.from, one.to, one.count));
        let expected = [("task", "person", 2), ("person", "task", 1)];
        assert_eq!(all.collect::<Vec<_>>(), expected);
    }
}
