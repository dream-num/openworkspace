//! One field that finds everything: apps and commands of the client at once, then people, conversations, messages,
//! files and whatever else the workspace has, as the person may read it. What is looked through is chosen under the
//! field; the arrows choose a line, and Enter opens it.

mod ask;
mod chips;
mod draw;
mod faces;
mod filters;
mod known;
mod line;
mod looking;
mod own;
mod rank;
mod recent;
mod room;
mod scope;
mod shown;
mod ways;

use crate::{settings::Models, shell::Appearance};
use ask::Found;
use filters::{Chip, Filters, Picked, Span};
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, FocusHandle, Focusable, ListAlignment,
    ListState, Pixels, SharedString, Subscription, Task, Window, actions, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    dialog::DialogId,
    input::{InputEvent, InputState},
};
use known::Kept;
use line::{Act, Line};
use looking::Asked;
use ows_client::CallError;
use ows_ui::{
    Entry, Loaded, News, Route, Sides, Words, Workspace, beside,
    fields::Days,
    open,
    pick::{Chosen, People},
    workspace::open_in_browser,
};
use rank::Group;
use recent::Recent;
use room::RoomField;
use scope::Scope;
use shown::Row;
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Instant};

actions!(search, [Up, Down, Onward, Backward, Right, Left, Leave]);
const CONTEXT: &str = "Search";
/// The field where one types, and the row of the scopes: some keys mean something else there than in the dialog.
const FIELD: &str = "SearchField";
const SCOPES: &str = "SearchScopes";
/// Where it begins. A dialog keeps 16 from the window's edge by itself.
const TOP: f32 = 5.;
/// The least width that has room for the scopes.
const WIDTH: f32 = 680.;

pub fn keys(cx: &mut App) {
    let key = gpui::KeyBinding::new::<Leave>;
    cx.bind_keys([
        key("escape", Leave, Some(CONTEXT)),
        gpui::KeyBinding::new("up", Up, Some(FIELD)),
        gpui::KeyBinding::new("down", Down, Some(FIELD)),
        // The field would take them itself.
        gpui::KeyBinding::new("tab", Onward, Some("SearchField > Input")),
        gpui::KeyBinding::new("shift-tab", Backward, Some("SearchField > Input")),
        gpui::KeyBinding::new("right", Right, Some("SearchField > Input")),
        gpui::KeyBinding::new("left", Left, Some("SearchField > Input")),
        gpui::KeyBinding::new("right", Onward, Some(SCOPES)),
        gpui::KeyBinding::new("left", Backward, Some(SCOPES)),
    ]);
}

pub struct Search {
    entries: Rc<Vec<Entry>>,
    administers: bool,
    /// Whether the workspace has a model: some of the settings are there only with one.
    models: Models,
    input: Entity<InputState>,
    scope: Scope,
    /// Each scope has its own, for when the person comes back to it.
    filters: HashMap<Scope, Filters>,
    /// The filter whose field stands open under the others.
    filling: Option<Chip>,
    person: Entity<People>,
    room: Entity<RoomField>,
    days: Days,
    chips: FocusHandle,
    /// What contents can be of.
    sources: Vec<String>,
    /// The person's agent, by its name.
    agent: Option<SharedString>,
    own: Vec<Line>,
    known: Kept,
    /// Why the conversations are not known, once it was tried.
    rooms: Loaded<()>,
    recent: Recent,
    answers: HashMap<Asked, Loaded<Found>>,
    shown: Vec<Group>,
    /// Whether what is shown is what was found. Before that it is what is known here, and what still fits.
    settled: bool,
    /// Whether the answers that are there need not wait for the others any longer.
    hurried: bool,
    rows: Vec<Row>,
    /// What tells these rows from others.
    signs: Vec<String>,
    list: ListState,
    /// The line Enter opens, by its key.
    chosen: Option<String>,
    /// Whether the person chose it, by the arrows or the pointer. What is shown then stays where it is.
    moved: bool,
    /// The way to the chosen person that Enter takes instead of opening their page.
    way: Option<usize>,
    /// The window in which Enter was pressed before anything was found.
    enters: Option<AnyWindowHandle>,
    /// Whether the next lines are on their way, and why they did not come.
    more: bool,
    /// How often it was read on without anyone scrolling.
    reads: usize,
    stuck: Option<CallError>,
    turn: usize,
    /// When the conversations and the files were read last.
    read_at: Option<Instant>,
    pause: Option<Task<()>>,
    /// The dialog it is in, and the place that is open under it.
    dialog: Option<DialogId>,
    under: Option<Route>,
    _heard: Vec<Subscription>,
}

impl Search {
    pub fn new(
        entries: Rc<Vec<Entry>>,
        administers: bool,
        models: Models,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = cx.text("shell.find.placeholder");
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let anyone = cx.text("shell.find.person");
        let person = cx.new(|cx| People::new(anyone, window, cx).one().patient());
        let room = cx.new(|cx| RoomField::new(window, cx));
        let list = ListState::new(0, ListAlignment::Top, px(400.));
        let view = cx.weak_entity();
        list.set_scroll_handler(move |event, _, cx| {
            if event.visible_range.end + 6 >= event.count {
                // The list tells it while it is at work itself, and cannot be given other rows then.
                let view = view.clone();
                cx.defer(move |cx| {
                    let _ = view.update(cx, |this, cx| this.further(cx));
                });
            }
        });
        let _heard = vec![
            cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                InputEvent::Change => this.look(cx),
                InputEvent::PressEnter { secondary, .. } => this.enter(*secondary, window, cx),
                _ => {}
            }),
            cx.subscribe_in(&person, window, |this, field, _: &Chosen, window, cx| {
                let person = field.read(cx).chosen().first();
                let Some(person) = person.map(|one| Picked {
                    id: one.id.clone(),
                    name: one.name.clone(),
                    email: one.email.clone(),
                }) else {
                    return;
                };
                this.fill(|filters| filters.person = Some(person), window, cx);
                // Whoever was chosen stands in the pill, and the field is empty for the next one.
                field.update(cx, |field, cx| field.clear(window, cx));
            }),
            cx.subscribe_in(&room, window, |this, _, picked: &Picked, window, cx| {
                let room = Some(picked.clone());
                this.fill(|filters| filters.room = room, window, cx);
            }),
            cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| {
                // What failed for want of the workspace is asked again once it is back.
                if matches!(news, News::Online(true)) && this.has_failed() {
                    this.again(cx);
                }
            }),
            cx.subscribe_in(
                &Workspace::now(cx),
                window,
                |this, _, visited: &beside::Visited, window, cx| {
                    this.recent.visited(&visited.0, cx);
                    this.close(window, cx);
                },
            ),
            cx.observe_in(&Workspace::now(cx), window, |this, now, window, cx| {
                let at = now.read(cx).at.clone();
                if let Some(at) = &at {
                    this.recent.visited(at, cx);
                }
                let before = std::mem::replace(&mut this.under, at.clone());
                if is_left(before.as_ref(), at.as_ref()) {
                    this.close(window, cx);
                }
            }),
        ];
        Self {
            entries,
            administers,
            models,
            input,
            scope: Scope::All,
            filters: HashMap::new(),
            filling: None,
            person,
            room,
            days: Days::new(None, None, window, cx),
            chips: cx.focus_handle(),
            sources: vec![],
            agent: None,
            own: vec![],
            known: Arc::default(),
            rooms: Loaded::Waiting,
            recent: Recent::read(cx),
            answers: HashMap::new(),
            shown: vec![],
            settled: true,
            hurried: false,
            rows: vec![],
            signs: vec![],
            list,
            chosen: None,
            moved: false,
            way: None,
            enters: None,
            read_at: None,
            more: false,
            reads: 0,
            stuck: None,
            turn: 0,
            pause: None,
            dialog: None,
            under: Workspace::at(cx),
            _heard,
        }
    }

    /// Opens it over `field`, the bar's: one goes on where one clicked.
    pub fn open(
        this: &Entity<Self>,
        field: Rc<Cell<Bounds<Pixels>>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        this.update(cx, |search, cx| search.begin(window, cx));
        let view = this.clone();
        let dialog = window.open_dialog(cx, move |dialog, window, _| {
            // The field stands beside the middle, since the window's own buttons do on one side alone. It moves when
            // the window changes its size, and the search with it.
            let field = field.get();
            let room = ows_ui::frame::inner(window).size.width;
            let width = (field.size.width + px(16.)).max(px(WIDTH));
            let width = width.min(room - px(32.));
            // Where it is wider than the field, it must not run out of the window.
            let most = (room - width) / 2. - px(8.);
            let aside = (field.center().x - room / 2.).clamp(-most, most);
            dialog
                .w(width)
                .ms(if field.size.width > px(0.) {
                    aside
                } else {
                    px(0.)
                })
                .margin_top(px(0.))
                .mt(px(TOP - 16.))
                .close_button(false)
                .on_ok(|_, _, _| false)
                .p_0()
                .child(view.clone())
        });
        this.update(cx, |search, _| search.dialog = Some(dialog));
        let input = this.read(cx).input.clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        #[cfg(feature = "testing")]
        cx.set_global(Field(input));
    }

    /// Closes it where the person went on by something else, such as a notice over it.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let own = self.input.focus_handle(cx);
        let taken = window.focused(cx).filter(|focus| *focus != own);
        window.close_dialog_by_id(dialog, cx);
        // The place that is open now may have the keys already.
        if let Some(focus) = taken {
            focus.focus(window, cx);
        }
    }

    pub fn services(&mut self, entries: Rc<Vec<Entry>>, cx: &mut Context<Self>) {
        self.entries = entries;
        if self.dialog.is_some() {
            self.scope = Scope::All;
            self.answers.clear();
            self.own = own::all(&self.entries, self.administers, self.models, cx);
            self.know(cx);
            self.look(cx);
        }
    }

    /// Begins anew: nothing typed, everything looked through, and what is known read again.
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = Scope::All;
        self.filters.clear();
        self.filling = None;
        self.answers.clear();
        self.own = own::all(&self.entries, self.administers, self.models, cx);
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.person
            .update(cx, |person, cx| person.clear(window, cx));
        self.look(cx);
        self.know(cx);
    }

    fn typed(&self, cx: &App) -> String {
        self.input.read(cx).value().trim().to_owned()
    }
    fn filters(&self) -> Filters {
        self.filters.get(&self.scope).cloned().unwrap_or_default()
    }
    fn walk(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        // The arrows are the ones of whoever composes a letter.
        if self.input.read(cx).is_composing() {
            return;
        }
        let lines: Vec<_> = self
            .lines()
            .map(|(at, line)| (at, line.key.clone()))
            .collect();
        let chosen = self.chosen.as_ref();
        let at = lines.iter().position(|(_, key)| Some(key) == chosen);
        let at = at.unwrap_or(0);
        if by < 0 && at == 0 && !self.scope.chips().is_empty() {
            // Over the first line are the filters.
            self.chips.focus(window, cx);
            return window.focus_next(cx);
        }
        let to = at
            .saturating_add_signed(by)
            .min(lines.len().saturating_sub(1));
        if let Some((row, key)) = lines.into_iter().nth(to) {
            (self.chosen, self.moved, self.way) = (Some(key), true, None);
            // The head over the first line comes along, or nobody knew that it is the first.
            self.list
                .scroll_to_reveal_item(if to == 0 { 0 } else { row });
            self.list.scroll_to_reveal_item(row);
            cx.notify();
        }
    }
    fn point_at(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.chosen.as_deref() != Some(key) {
            (self.chosen, self.moved, self.way) = (Some(key.to_owned()), true, None);
            cx.notify();
        }
    }

    fn go_to(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
        self.turn_to(scope, cx);
    }
    fn turn_to(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.filling = None;
            self.look(cx);
        }
    }
    /// From one scope to the next, by the keys of the field or by the arrows on the scopes themselves.
    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let all = Scope::there(cx);
        if self.input.focus_handle(cx).is_focused(window) {
            if !self.input.read(cx).is_composing() {
                self.turn_to(scope::beside(&all, self.scope, by), cx);
            }
            return;
        }
        // The others are in a menu, which the arrows do not go through.
        let row: Vec<_> = all.into_iter().filter(|scope| scope.is_first()).collect();
        let to = scope::beside(&row, self.scope, by);
        match by {
            1 => window.focus_next(cx),
            _ => window.focus_prev(cx),
        }
        self.turn_to(to, cx);
    }
    /// Changes the filters of the scope, and looks again.
    fn fill(
        &mut self,
        change: impl FnOnce(&mut Filters),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filters = self.filters.entry(self.scope).or_default();
        let before = filters.clone();
        change(filters);
        self.filling = None;
        self.input.update(cx, |input, cx| input.focus(window, cx));
        if self.filters() != before {
            self.look(cx);
        }
        cx.notify();
    }

    fn enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        // An Enter that ends a composition is not one that opens something.
        if self.input.read(cx).is_composing() {
            return;
        }
        if secondary {
            return self.everything(window, cx);
        }
        let line = self.line().cloned();
        if !self.settled && !self.moved {
            let typed = self.typed(cx);
            let sure = line.as_ref().is_some_and(|line| {
                !line.is_ask() && rank::fit_of(line, &typed) == rank::Fit::Whole
            });
            if !sure {
                self.enters = Some(window.window_handle());
                return;
            }
        }
        let Some(line) = line else { return };
        match self.way {
            Some(way) => self.take(&line, way, window, cx),
            None => self.choose(&line, window, cx),
        }
    }
    fn choose(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        if let Act::Words(words) = &line.act {
            let words = words.clone();
            self.input.update(cx, |input, cx| {
                input.set_value(words, window, cx);
                input.focus(window, cx);
            });
            return self.look(cx);
        }
        self.remember(cx);
        open_line(line, window, cx);
    }
    fn remember(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        self.recent.searched(&typed, cx);
    }
    /// The page that searches everything and answers questions, with the same words and filters.
    fn everything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if typed.is_empty() || !Workspace::of(cx).has("knowledge") {
            return;
        }
        self.remember(cx);
        window.close_dialog(cx);
        open(self.page(&typed), window, cx);
    }
    fn page(&self, typed: &str) -> Route {
        let route = Route::of(["copilot", "search"]).with("q", typed);
        let source = match self.scope {
            Scope::Contents => self.filters().kind,
            Scope::Files => ows_ui::passage::FILE.into(),
            Scope::Messages => "chat.message".into(),
            Scope::Mail => "mail.message".into(),
            Scope::Events => "calendar.event".into(),
            Scope::Tasks => "todos.item".into(),
            Scope::Projects => "projects.project".into(),
            Scope::Sites => "sites.site".into(),
            _ => String::new(),
        };
        // An empty name takes out what that page was narrowed by before.
        let source = Some(source).filter(|source| self.sources.contains(source));
        let filters = self.filters();
        let person = filters.person.map(|person| person.id);
        let route = route
            .with("type", source.unwrap_or_default())
            .with("person", person.unwrap_or_default());
        match filters.span {
            Span::Today => route.with("date", "today"),
            Span::Past(..=7) => route.with("date", "week"),
            Span::Past(_) => route.with("date", "month"),
            Span::Between(first, last) => {
                let day = |day: Option<jiff::civil::Date>| day.map(|day| day.to_string());
                let route = route.with("date", "custom");
                let route = route.with("from", day(first).unwrap_or_default());
                route.with("through", day(last).unwrap_or_default())
            }
            Span::Any | Span::Coming(_) => route.with("date", "any"),
        }
    }

    /// Escape takes back one thing at a time: the field of a filter or a pill one went to, what was typed, and then the
    /// search.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        let was_there = self.input.focus_handle(cx).is_focused(window);
        self.input.update(cx, |input, cx| input.focus(window, cx));
        if self.filling.take().is_some() || !was_there {
            return cx.notify();
        }
        if self.input.read(cx).value().is_empty() {
            return window.close_dialog(cx);
        }
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.look(cx);
    }
}

/// Composes `letters` in the field, as a keyboard for Chinese does before the words are chosen, for the tour.
#[cfg(feature = "testing")]
pub fn compose(letters: &str, window: &mut Window, cx: &mut App) {
    use gpui::EntityInputHandler;
    if let Some(Field(input)) = cx.try_global::<Field>() {
        input.clone().update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, letters, None, window, cx);
        });
    }
}
#[cfg(feature = "testing")]
struct Field(Entity<InputState>);
#[cfg(feature = "testing")]
impl gpui::Global for Field {}

/// Whether another place was opened. An app that finds its own first page, from its bare address, leaves nothing.
fn is_left(before: Option<&Route>, at: Option<&Route>) -> bool {
    let Some(before) = before else {
        return false;
    };
    let is_same_app = at.is_some_and(|at| at.part(0) == before.part(0));
    at != Some(before) && !(is_same_app && before.path.len() <= 1)
}

/// Goes where a line leads, and closes the search.
fn open_line(line: &Line, window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
    match &line.act {
        Act::Go(route) => open(route.clone(), window, cx),
        Act::Ask(route) => beside::ask(route.clone(), window, cx),
        Act::Browse(route) => open_in_browser(route, cx),
        Act::Look(look) => put_on(look, cx),
        Act::Words(_) => {}
    }
}
fn put_on(look: &Appearance, cx: &mut App) {
    look.keep(&Workspace::of(cx).store);
    look.apply(cx);
}
