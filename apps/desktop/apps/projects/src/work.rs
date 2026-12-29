//! The tasks and events of a project as a team works with them: which view is open, what was changed in it and not
//! saved, what is chosen, and every change of a cell. What is drawn asks this; the page's side is `use-work.ts`.

pub mod assignees;
pub mod board;
pub mod cells;
pub mod changes;
pub mod fields;
pub mod grid;
pub mod model;
pub mod names;
pub mod popup;
pub mod table;
pub mod tone;
pub mod tools;
pub mod value;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui::{App, Context, Entity, EventEmitter, SharedString, Subscription, Window};
use ows_ui::{When, Words};

use crate::{
    bits::span_of,
    goal::{Goal, Record, me},
    prefs::Prefs,
    sources::{self, Item, Kind},
};
use model::{Model, Project, Says, Table, View};

/// What was done, said beside the tools until the next thing is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub text: SharedString,
    pub task: Option<String>,
}
/// Which view is open.
#[derive(Clone, Debug, Default, PartialEq)]
enum Chosen {
    /// The one that was said to come first.
    #[default]
    First,
    /// One of the person's own, or none of those that are kept.
    Own(Option<String>),
    Team(String),
}
/// What can be taken back. It holds for the exact revision of the project that a change made.
#[derive(Default)]
struct Edits {
    version: i64,
    past: Vec<Arc<Table>>,
    future: Vec<Arc<Table>>,
}

pub struct Work {
    pub goal: Entity<Goal>,
    pub prefs: Entity<Prefs>,
    /// The project as a change here left it, until it was read again.
    newest: Option<Arc<Project>>,
    pub current: Arc<Project>,
    pub table: Arc<Table>,
    pub model: Arc<Model>,
    pub tasks: Arc<Vec<Item>>,
    /// What the open view chooses from.
    all: Vec<Item>,
    /// What it shows, and what of that is in the slice.
    pub visible: Arc<Vec<Item>>,
    pub items: Arc<Vec<Item>>,
    /// How the work is laid out before a view was opened, where that was asked for.
    begins: Option<&'static str>,
    chosen: Chosen,
    /// The open view as it is kept, and whether it is the team's.
    pub saved: Option<View>,
    pub team: bool,
    /// The open view with what was changed in it.
    pub view: View,
    /// Views with changes: what each was when that began, and what it is now.
    drafts: HashMap<String, (View, View)>,
    pub slice: Option<String>,
    pub selected: Vec<String>,
    pub folded: HashSet<String>,
    pub told: Option<Told>,
    pub error: Option<SharedString>,
    busy: bool,
    edits: Edits,
    _heard: [Subscription; 2],
}

/// Opens a task or an event, wherever it is shown.
pub type Opens = std::rc::Rc<dyn Fn(&sources::Item, &mut Window, &mut gpui::App)>;
/// The filters are asked for, with a new one for this field.
pub struct Filters(pub String);
impl EventEmitter<Filters> for Work {}

pub fn label(id: &str, cx: &App) -> SharedString {
    match id {
        "createdAt" => cx.text("projects.created"),
        _ => cx.text(&format!("projects.work.{id}")),
    }
}
/// How a view is named among those with changes.
pub fn key(view: Option<&View>, team: bool) -> String {
    let kind = if team { "team" } else { "mine" };
    view.map(|view| format!("{kind}:{}", view.id))
        .unwrap_or_default()
}
/// What a board has for columns where nobody chose.
pub fn grouping(view: &View) -> &str {
    match view.group.as_str() {
        "" if view.layout == "board" => "stage",
        group => group,
    }
}
/// Whether tasks stand in groups, columns and slices here: on a timeline and in a month they do not.
pub fn is_grid(view: &View) -> bool {
    ["list", "board"].contains(&view.layout.as_str())
}

impl Work {
    pub fn new(goal: Entity<Goal>, prefs: Entity<Prefs>, cx: &mut Context<Self>) -> Self {
        let heard = [
            cx.observe(&goal, |this, _, cx| this.settle(cx)),
            cx.observe(&prefs, |this, _, cx| this.settle(cx)),
        ];
        let mut work = Self {
            goal,
            prefs,
            newest: None,
            current: Arc::default(),
            table: Arc::default(),
            model: Arc::default(),
            tasks: Arc::default(),
            all: vec![],
            visible: Arc::default(),
            items: Arc::default(),
            begins: None,
            chosen: Chosen::First,
            saved: None,
            team: false,
            view: model::empty_view("list"),
            drafts: HashMap::new(),
            slice: None,
            selected: vec![],
            folded: HashSet::new(),
            told: None,
            error: None,
            busy: false,
            edits: Edits::default(),
            _heard: heard,
        };
        work.settle(cx);
        work
    }
    /// Takes the project and the person's views as they are now, and finds out again what is shown.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(read) = self.goal.read(cx).ready() else {
            return;
        };
        let newer = self.newest.take();
        self.newest = newer.filter(|one| one.id == read.id && one.version > read.version);
        self.current = self.newest.clone().unwrap_or(read);
        let kept = self
            .current
            .plan
            .as_ref()
            .and_then(|plan| plan.work.clone());
        self.table = Arc::new(kept.unwrap_or_else(|| initial(cx)));
        self.tasks = Arc::new(self.goal.read(cx).tasks(cx));
        let clock = cx.clock();
        let today = clock.now().date();
        let word = |id: &str| label(id, cx);
        let says = Says {
            word: &word,
            days: &|first, last| span_of(first, last, cx.clock().format()),
        };
        let tasks = &self.tasks;
        let model = Model::new(&self.current, &self.table, tasks, &says, &me(cx), today);
        self.model = Arc::new(model);
        self.look(cx);
    }
    /// Finds the open view, and what it shows.
    fn look(&mut self, cx: &mut Context<Self>) {
        let before = self.asks();
        let own = self.prefs.read(cx).value();
        let views = own.and_then(|own| own.views.as_deref()).unwrap_or_default();
        let find = |views: &[View], id: Option<&str>| {
            let view = views.iter().find(|view| Some(view.id.as_str()) == id);
            view.cloned()
        };
        let team = |id: Option<&str>| find(&self.table.views, id).map(|view| (view, true));
        let mine = |id: Option<&str>| find(views, id).map(|view| (view, false));
        let found = match &self.chosen {
            Chosen::Team(id) => team(Some(id)),
            Chosen::Own(id) => mine(id.as_deref()),
            Chosen::First => {
                let first = mine(own.and_then(|own| own.default_view.as_deref()));
                let first = first.or_else(|| team(self.table.default_view.as_deref()));
                first.filter(|(view, _)| self.begins.is_none_or(|layout| layout == view.layout))
            }
        };
        self.team = found.as_ref().is_some_and(|(_, team)| *team);
        self.saved = found.map(|(view, _)| view);
        let draft = self.drafts.get(&self.key()).map(|(_, now)| now.clone());
        self.view = self.known(draft.unwrap_or_else(|| self.base()));
        let headings = self
            .view
            .column_names
            .iter()
            .flatten()
            .map(|name| (name.field.clone(), SharedString::from(name.name.clone())))
            .collect();
        if self.model.headings != headings {
            Arc::make_mut(&mut self.model).headings = headings;
        }
        let after = self.asks();
        if before.0 != after.0 {
            self.slice = None;
        }
        if before != after {
            self.selected.clear();
            self.folded.clear();
        }
        self.all = self.candidates(cx);
        let matched = if is_grid(&self.view) {
            self.model.sorted(&self.all, &self.view)
        } else {
            let fits = |item: &&Item| self.model.matches(item, &self.view);
            self.all.iter().filter(fits).cloned().collect()
        };
        let visible = self.in_groups(matched);
        let items = visible.iter().filter(|item| self.in_slice(item));
        self.items = Arc::new(items.cloned().collect());
        self.visible = Arc::new(visible);
        cx.notify();
    }
    /// What the chosen rows and the folded groups belong to. They go once something of it is another.
    fn asks(&self) -> (String, [String; 4], Vec<model::Filter>, Option<String>) {
        let View {
            layout,
            scope,
            query,
            ..
        } = &self.view;
        let group = serde_json::to_string(&model::levels(&self.view))
            .expect("field identifiers are strings");
        let view = [group, layout.clone(), scope.clone(), query.clone()];
        (
            self.key(),
            view,
            self.view.filters.clone(),
            self.slice.clone(),
        )
    }
    /// All tasks and events there are, whatever the view shows of them.
    pub fn everything(&self, cx: &App) -> Vec<Item> {
        let rows = self.goal.read(cx).all();
        let events = sources::dated(&rows).into_iter();
        let events = events.filter(|item| item.kind == Kind::Event);
        self.tasks.iter().cloned().chain(events).collect()
    }
    fn candidates(&self, cx: &App) -> Vec<Item> {
        if self.view.layout == "board" {
            return self.tasks.to_vec();
        }
        let mut all = self.everything(cx);
        all.retain(|item| item.status != "dismissed");
        // What has no time is still to be planned and comes first.
        all.sort_by_key(|item| item.start.unwrap_or(i64::MIN));
        all
    }
    /// Without what stands in a group that is hidden.
    fn in_groups(&self, items: Vec<Item>) -> Vec<Item> {
        let by = grouping(&self.view);
        if by.is_empty() || self.view.hidden.is_empty() || !is_grid(&self.view) {
            return items;
        }
        let groups = self.model.groups(
            &items,
            by,
            &self.view.hidden,
            self.view.layout == "board",
            SharedString::default(),
        );
        let there: HashSet<usize> = groups.into_iter().flat_map(|group| group.items).collect();
        let items = items.into_iter().enumerate();
        items
            .filter(|(at, _)| there.contains(at))
            .map(|(_, item)| item)
            .collect()
    }
    fn in_slice(&self, item: &Item) -> bool {
        let by = self
            .view
            .slice_by
            .as_deref()
            .filter(|_| is_grid(&self.view));
        let (Some(by), Some(slice)) = (by, &self.slice) else {
            return true;
        };
        let value = self.model.values(item, by).into_iter().next();
        value.unwrap_or_default() == *slice
    }
    /// How many things a view would show in the place of the open one.
    pub fn count(&self, view: &View) -> usize {
        let fits = |item: &&Item| self.in_slice(item) && self.model.matches(item, view);
        let items = self.all.iter().filter(fits).cloned().collect();
        self.in_groups(items).len()
    }

    fn base(&self) -> View {
        let layout = self.begins.unwrap_or("list");
        self.saved
            .clone()
            .unwrap_or_else(|| model::empty_view(layout))
    }
    /// The view without the fields the project no longer has.
    fn known(&self, view: View) -> View {
        let own = [
            &view.swimlane,
            &view.slice_by,
            &view.measure,
            &view.color_by,
        ];
        let named = (view.columns.iter().map(|one| &one.field))
            .chain(view.filters.iter().map(|one| &one.field))
            .chain(view.sorts.iter().map(|one| &one.field))
            .chain([&view.group])
            .chain(view.subgroups.iter().flatten())
            .chain(view.column_names.iter().flatten().map(|name| &name.field))
            .chain(own.into_iter().flatten());
        let gone = named
            .filter(|field| !field.is_empty() && !self.model.has(field))
            .cloned()
            .collect::<Vec<_>>();
        gone.iter()
            .fold(view, |view, field| model::without_field(&view, field))
    }
    pub fn key(&self) -> String {
        key(self.saved.as_ref(), self.team)
    }
    pub fn grouped_by(&self, key: &str) -> bool {
        self.group() == key
            || (self.view.layout == "list"
                && self
                    .view
                    .subgroups
                    .iter()
                    .flatten()
                    .any(|field| field == key))
    }
    pub fn set_groups(&mut self, fields: Vec<String>, cx: &mut Context<Self>) {
        self.update(
            |view| {
                if view.layout == "list"
                    && view.group.is_empty()
                    && !fields.is_empty()
                    && view.aggregate.is_none()
                {
                    view.aggregate = Some("completion".into());
                }
                model::set_levels(view, fields);
            },
            cx,
        );
    }
    pub fn group(&self) -> &str {
        grouping(&self.view)
    }
    /// The person's own views and the one that comes first of them.
    pub fn own(&self, cx: &App) -> (Vec<View>, Option<String>) {
        let own = self.prefs.read(cx).value();
        own.map(|own| {
            let views = own.views.clone().unwrap_or_default();
            (views, own.default_view.clone())
        })
        .unwrap_or_default()
    }
    pub fn draft(&self, key: &str) -> Option<&View> {
        self.drafts.get(key).map(|(_, now)| now)
    }
    /// Something of the open view was changed and not saved.
    pub fn is_dirty(&self) -> bool {
        self.drafts.contains_key(&self.key())
    }
    /// The view was saved by somebody since it was changed here.
    pub fn is_stale(&self) -> bool {
        let draft = self.drafts.get(&self.key());
        draft.is_some_and(|(base, _)| *base != self.base())
    }
    pub fn is_busy(&self, cx: &App) -> bool {
        self.busy || self.prefs.read(cx).busy
    }
    pub fn problem(&self, cx: &App) -> Option<SharedString> {
        self.error
            .clone()
            .or_else(|| self.prefs.read(cx).error.clone())
    }
    pub fn can_edit(&self) -> bool {
        self.current.editable()
    }
    /// The list of Tasks that belongs to the project. Without one nothing can be added in place.
    pub fn list(&self) -> Option<&str> {
        self.current.schedule_id.as_deref()
    }
    /// Whether only some of it is shown.
    pub fn is_searched(&self) -> bool {
        let view = &self.view;
        !(view.query.is_empty() && view.scope.is_empty() && view.filters.is_empty())
    }
    pub fn task(&self, id: &str) -> Option<&Item> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn update(&mut self, change: impl FnOnce(&mut View), cx: &mut Context<Self>) {
        let mut next = self.view.clone();
        change(&mut next);
        if next.slice_by != self.view.slice_by {
            self.slice = None;
        }
        let by = if next.group.is_empty() {
            "stage"
        } else {
            &next.group
        };
        if next.swimlane.as_deref() == Some(by) {
            next.swimlane = None;
        }
        let (key, base) = (self.key(), self.base());
        if next == base {
            self.drafts.remove(&key);
        } else {
            let began = self.drafts.remove(&key).map(|(began, _)| began);
            self.drafts.insert(key, (began.unwrap_or(base), next));
        }
        self.look(cx);
    }
    /// Reads the project and the person's views again.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.goal.update(cx, |goal, cx| goal.read(cx));
        self.prefs.update(cx, |prefs, cx| prefs.read(cx));
    }
    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.drafts.remove(&self.key());
        self.slice = None;
        self.look(cx);
    }
    pub fn open(&mut self, view: Option<&View>, team: bool, cx: &mut Context<Self>) {
        let id = view.map(|view| view.id.clone());
        self.chosen = match id {
            Some(id) if team => Chosen::Team(id),
            id => Chosen::Own(id),
        };
        self.slice = None;
        self.told = None;
        self.error = None;
        self.look(cx);
    }
    /// Begins with a layout, unless the view that comes first has it anyway.
    pub fn begin(&mut self, layout: &'static str, cx: &mut Context<Self>) {
        self.begins = Some(layout);
        self.chosen = Chosen::First;
        self.look(cx);
    }
    /// Opens a view of the team, as a link to it asks.
    pub fn open_shared(&mut self, id: &str, cx: &mut Context<Self>) {
        self.chosen = Chosen::Team(id.into());
        self.look(cx);
    }
    pub fn cut(&mut self, slice: Option<String>, cx: &mut Context<Self>) {
        self.slice = slice;
        self.selected.clear();
        self.folded.clear();
        self.look(cx);
    }
    pub fn select(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        self.selected = ids;
        cx.notify();
    }
    pub fn fold(&mut self, groups: HashSet<String>, cx: &mut Context<Self>) {
        if groups.len() > self.folded.len() {
            self.selected.clear();
        }
        self.folded = groups;
        cx.notify();
    }
    pub fn tell(&mut self, told: Option<Told>, cx: &mut Context<Self>) {
        self.told = told;
        cx.notify();
    }
    pub fn fail(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if error.is_none() {
            self.prefs.update(cx, |prefs, _| prefs.error = None);
        }
        self.error = error;
        cx.notify();
    }
    /// Saves the person's own views.
    pub fn keep_own(
        &mut self,
        views: Vec<View>,
        first: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(bool, &mut Window, &mut App) + 'static,
    ) {
        self.prefs.update(cx, |prefs, cx| {
            prefs.change(
                |own| (own.views, own.default_view) = (Some(views), first),
                window,
                cx,
                |saved, window, cx| {
                    // Who asked reads what is kept, which it cannot while this is being changed.
                    window.defer(cx, move |window, cx| then(saved, window, cx));
                },
            );
        });
    }
}

/// What a project begins with.
fn initial(cx: &App) -> Table {
    model::initial(&|id| label(id, cx))
}

/// How fast a list scrolls by itself while something is dragged near its edge: up to 26 a step, from 24 before the edge.
pub fn creeps(at: f32, low: f32, high: f32) -> f32 {
    if at < low + 24. {
        -(((low + 24. - at) / 2.).ceil().min(26.))
    } else if at > high - 24. {
        ((at - high + 24.) / 2.).ceil().min(26.)
    } else {
        0.
    }
}
