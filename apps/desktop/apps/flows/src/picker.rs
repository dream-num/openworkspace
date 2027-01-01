//! The events, steps and blocks a flow can be made of, searched and filtered. The library shows all of them, the
//! editor those that fit where a step is put in.

use crate::{
    catalog::{Catalog, Choice, Entry, Sort, Suggested},
    choose::{Offer, narrowed},
    draw::{bare_mark, finds, narrows},
    editor::form::link,
    words,
};
use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Render, Role, ScrollHandle, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, column, failed, icon_button, quiet, row, small_button, waiting},
};
use std::rc::Rc;

/// How many entries stand there at once; the button under them adds as many.
const PAGE: usize = 36;
/// How many of the apps the library shows before the others are asked for.
const APPS: usize = 6;

#[derive(Clone, Copy, PartialEq)]
pub enum What {
    /// Everything, to look around in.
    Library,
    Steps,
    Events,
    Starters,
}

/// What was chosen.
pub struct Picked(pub Entry);

/// One that fits, with the reason it is suggested for.
struct Found {
    entry: Rc<Entry>,
    group: SharedString,
    reason: Option<SharedString>,
}

pub struct Picker {
    catalog: Entity<Catalog>,
    what: What,
    search: Entity<InputState>,
    app: Option<SharedString>,
    sort: Option<Sort>,
    view: &'static str,
    suggested: Vec<Suggested>,
    /// What stands over those that fit, where they answer what a person asked for: nothing is looked for beside them.
    asked: Option<&'static str>,
    found: Vec<Found>,
    /// How many of them stand there.
    limit: usize,
    /// All the apps of the library, and not the largest alone.
    all_apps: bool,
    /// The one the arrow keys are on.
    at: Option<usize>,
    list: ScrollHandle,
    _subscriptions: [Subscription; 2],
}
impl EventEmitter<Picked> for Picker {}
impl Focusable for Picker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

const VIEWS: [(&str, &str); 4] = [
    ("", "flows.catalog.all"),
    ("common", "flows.catalog.common"),
    ("recent", "flows.catalog.recent"),
    ("favorites", "flows.catalog.favorites"),
];

impl Picker {
    pub fn new(
        catalog: Entity<Catalog>,
        what: What,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // A connection can be added in another view, or removed before its event can be read.
        // Recheck the shared catalog on entry without duplicating its initial load.
        if what != What::Events && catalog.read(cx).is_ready() {
            catalog.update(cx, Catalog::read);
        }
        let placeholder = cx.text(match what {
            What::Library => "flows.catalog.search",
            What::Steps => "flows.add.search",
            What::Events | What::Starters => "flows.catalog.searchEvents",
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = [
            cx.subscribe_in(&search, window, |this, _, event, _, cx| match event {
                InputEvent::Change => this.find(cx),
                InputEvent::PressEnter { .. } => this.take(cx),
                _ => {}
            }),
            cx.observe(&catalog, |this, _, cx| this.find(cx)),
        ];
        let mut this = Self {
            catalog,
            what,
            search,
            app: None,
            sort: None,
            view: "",
            suggested: vec![],
            asked: None,
            found: vec![],
            limit: PAGE,
            all_apps: false,
            at: None,
            list: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.find(cx);
        this
    }
    /// The steps that fit best where one is put in; they stand first.
    pub fn suggest(
        &mut self,
        suggested: Vec<Suggested>,
        asked: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        self.suggested = suggested;
        self.asked = asked;
        self.find(cx);
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, Catalog::in_language);
        let catalog = self.catalog.read(cx);
        let query = self.search.read(cx).value().trim().to_lowercase();
        let logic = cx.text(Sort::Logic.label());
        let offered = |entry: &&Entry| match (self.what, &entry.choice) {
            (What::Steps, _) => entry.sort != Sort::Event,
            (What::Starters, _) => entry.sort == Sort::Event,
            (What::Events, choice) => matches!(choice, Choice::Event(_)),
            _ => true,
        };
        let plain =
            query.is_empty() && self.app.is_none() && self.sort.is_none() && self.view.is_empty();
        let promoted: Vec<_> = self
            .suggested
            .iter()
            .filter(|_| plain)
            .filter_map(|one| {
                let entry = catalog
                    .entries
                    .iter()
                    .find(|entry| entry.id == one.id && entry.is_ready())?;
                let mut entry = entry.clone();
                if let (Choice::Control(_, list), Some(found)) = (&mut entry.choice, &one.list) {
                    *list = Some(found.clone());
                }
                Some((entry, one.reason.clone()))
            })
            .take(3)
            .collect();
        let recent = catalog.recent();
        let mut found: Vec<(usize, &Entry)> = catalog
            .entries
            .iter()
            .filter(offered)
            .filter(|entry| self.app.as_ref().is_none_or(|app| entry.app == *app))
            .filter(|entry| self.sort.is_none_or(|sort| entry.sort == sort))
            .filter(|entry| !promoted.iter().any(|(one, _)| one.id == entry.id))
            .filter_map(|entry| {
                let place = recent.iter().position(|id| *id == entry.id);
                match self.view {
                    "common" if !entry.common => return None,
                    "favorites" if !catalog.is_favorite(&entry.id) => return None,
                    "recent" => place?,
                    _ => 0,
                };
                let rank = entry.rank(&query)?;
                Some(if !query.is_empty() {
                    (rank, entry)
                } else if self.view == "recent" {
                    (place.unwrap_or_default(), entry)
                } else if entry.sort == Sort::Ai || entry.group == logic {
                    (0, entry)
                } else {
                    (if entry.common { 1 } else { 2 }, entry)
                })
            })
            .collect();
        found.sort_by_key(|(order, _)| *order);
        // What is looked for stands in the order it fits, and what was used lately in that of its use: neither is grouped.
        let is_flat = !query.is_empty() || self.view == "recent";
        let title = cx.text(self.asked.unwrap_or("flows.suggest.title"));
        let mut all: Vec<_> = (promoted.into_iter())
            .map(|(entry, reason)| Found {
                entry: Rc::new(entry),
                group: title.clone(),
                reason: Some(reason),
            })
            .collect();
        let mut order: Vec<SharedString> = vec![];
        let mut found: Vec<_> = (found.into_iter())
            .map(|(_, entry)| {
                let group = if is_flat {
                    SharedString::default()
                } else {
                    entry.group.clone()
                };
                if !order.contains(&group) {
                    order.push(group.clone());
                }
                Found {
                    entry: Rc::new(entry.clone()),
                    group,
                    reason: None,
                }
            })
            .collect();
        found.sort_by_key(|one| order.iter().position(|group| *group == one.group));
        all.extend(found);
        self.found = all;
        self.limit = PAGE;
        self.at = (!query.is_empty()).then(|| self.next(None, true)).flatten();
        self.list.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    fn may(&self, entry: &Entry) -> bool {
        self.what == What::Library || entry.is_ready()
    }
    /// The next one that can be chosen from here.
    fn next(&self, from: Option<usize>, down: bool) -> Option<usize> {
        let shown = self.found.len().min(self.limit);
        let fits = |at: &usize| self.may(&self.found[*at].entry);
        match (from, down) {
            (None, _) => (0..shown).find(fits),
            (Some(from), true) => (from + 1..shown).find(fits),
            (Some(from), false) => (0..from.min(shown)).rev().find(fits),
        }
    }
    fn take(&mut self, cx: &mut Context<Self>) {
        if let Some(found) = self.at.and_then(|at| self.found.get(at)) {
            self.pick((*found.entry).clone(), cx);
        }
    }
    fn pick(&mut self, entry: Entry, cx: &mut Context<Self>) {
        if self.what != What::Library {
            if !entry.is_ready() {
                return;
            }
            self.catalog
                .update(cx, |catalog, cx| catalog.used(&entry.id, cx));
        }
        cx.emit(Picked(entry));
        cx.notify();
    }
    fn pressed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let down = match event.keystroke.key.as_str() {
            "down" => true,
            "up" => false,
            _ => return,
        };
        self.at = self.next(self.at, down).or(self.at.filter(|_| down));
        cx.stop_propagation();
        cx.notify();
    }

    fn is_filtered(&self) -> bool {
        self.app.is_some() || self.sort.is_some() || !self.view.is_empty()
    }
    /// The apps that have events or steps here, those with the most first.
    fn apps(&self, cx: &App) -> Vec<AppOf> {
        let mut apps: Vec<AppOf> = vec![];
        for entry in self.catalog.read(cx).entries.iter() {
            if entry.app.is_empty() {
                continue;
            }
            let at = apps.iter().position(|app| app.name == entry.app);
            let at = at.unwrap_or_else(|| {
                apps.push(AppOf {
                    name: entry.app.clone(),
                    module: entry.module.clone(),
                    events: 0,
                    steps: 0,
                });
                apps.len() - 1
            });
            if entry.sort == Sort::Event {
                apps[at].events += 1;
            } else {
                apps[at].steps += 1;
            }
        }
        apps.sort_by_key(|app| std::cmp::Reverse(app.events + app.steps));
        apps
    }

    fn filters(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let title = cx.text("flows.catalog.apps");
        let mut offers = vec![Offer::new("", title.clone())];
        offers.extend(self.apps(cx).into_iter().map(|app| {
            let group = cx.text(words::app_group(&app.module));
            Offer::new(app.name.to_string(), app.name).group(group)
        }));
        let of = this.clone();
        let by_app = move |app: String, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.app = (!app.is_empty()).then(|| app.into());
                this.find(cx);
            });
        };
        let holds = self.app.clone().unwrap_or_default();
        let mut sorts = vec![(None, cx.text("flows.catalog.types"))];
        let kinds = Sort::ALL.into_iter();
        let kinds = kinds.filter(|sort| self.what == What::Library || *sort != Sort::Event);
        sorts.extend(kinds.map(|sort| (Some(sort), cx.text(sort.label()))));
        let of = this.clone();
        let by_sort = move |sort, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.sort = sort;
                this.find(cx);
            });
        };
        let views = VIEWS.map(|(key, label)| (key, cx.text(label))).to_vec();
        let by_view = move |view, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.view = view;
                this.find(cx);
            });
        };
        row()
            .gap(px(8.))
            .child(narrowed("picker-app", title, &holds, offers, by_app, cx))
            .when(
                !matches!(self.what, What::Events | What::Starters),
                |filters| filters.child(narrows("picker-type", &self.sort, sorts, cx, by_sort)),
            )
            .child(narrows("picker-view", &self.view, views, cx, by_view))
    }

    /// The largest apps, to begin with where nothing is looked for yet.
    fn tiles(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let apps = self.apps(cx);
        let many = apps.len() > APPS;
        let shown = if self.all_apps { apps.len() } else { APPS };
        let tiles = apps.into_iter().take(shown).map(|app| {
            let counts = [("events", app.events.into()), ("steps", app.steps.into())];
            let counts = quiet(cx.text_with("flows.catalog.counts", &counts), cx);
            let name = app.name.clone();
            column()
                .id(SharedString::from(format!("app {name}")))
                .role(Role::Button)
                .aria_label(name.clone())
                .tab_index(0)
                .relative()
                .min_w_0()
                .gap(px(6.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(paint.outline_variant)
                .cursor_pointer()
                .hover(|tile| tile.bg(paint.state_hover))
                .focus_visible(|tile| tile.border_color(paint.primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.app = Some(app.name.clone());
                    this.find(cx);
                }))
                .child(
                    row()
                        .gap(px(8.))
                        .font_weight(ows_ui::MEDIUM)
                        .child(bare_mark(words::icon(&app.module), 20., cx))
                        .child(div().min_w_0().says(name.clone())),
                )
                .child(counts.text_size(px(12.)).line_height(px(16.)))
                .named(format!("app {name}"))
        });
        let tiles: Vec<_> = tiles.collect();
        let label = if self.all_apps {
            "flows.catalog.lessApps"
        } else {
            "flows.catalog.moreApps"
        };
        let more = many.then(|| {
            let more = small_button("all-apps").ghost().worded(cx.text(label));
            row().child(
                more.text_color(paint.primary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.all_apps = !this.all_apps;
                        cx.notify();
                    }))
                    .named("all-apps"),
            )
        });
        column()
            .gap(px(8.))
            .py(px(4.))
            .child(div().tiles(4, tiles).gap(px(8.)))
            .children(more)
    }

    /// One entry: its name, what it does, and what it is of where nothing around it says that.
    fn card(&self, at: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Found {
            entry,
            group,
            reason,
        } = &self.found[at];
        let entry = entry.clone();
        let ready = self.may(&entry);
        let marked = self.catalog.read(cx).is_favorite(&entry.id);
        let line = match &entry.choice {
            Choice::Call(function) if !entry.is_ready() => {
                let why = &function.availability;
                words::unavailable(&why.state, why.reason.as_deref(), cx)
            }
            _ => entry.hint.clone(),
        };
        // The first sentence says what it does; the others are for whoever opens it.
        let first = line.split(". ").next().unwrap_or_default().to_owned();
        let said: SharedString = reason.clone().unwrap_or_else(|| first.into());
        let alone = group.is_empty() || reason.is_some();
        let category = cx.text(entry.sort.label());
        let is_call = matches!(entry.choice, Choice::Call(_));
        let of = [
            Some(entry.source_label()).filter(|app| alone && !app.is_empty()),
            Some(category.clone()).filter(|of| is_call && (reason.is_some() || entry.group != *of)),
        ];
        let of: Vec<_> = of.into_iter().flatten().map(|of| of.to_string()).collect();
        let name = [("name", entry.label.clone().into())];
        let favorite = cx.text_with("flows.catalog.favorite", &name);
        let id = entry.id.clone();
        let icon = if marked { "star-fill" } else { "star" };
        let star = icon_button(SharedString::from(format!("mark {id}")), icon, favorite)
            .size(px(28.))
            .text_color(if marked {
                paint.primary
            } else {
                paint.on_surface_variant
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.catalog.update(cx, |catalog, cx| catalog.mark(&id, cx));
            }))
            .named(format!("mark {}", entry.id));
        column()
            .id(SharedString::from(format!("entry {}", entry.id)))
            .role(Role::Button)
            .aria_label(if entry.operation.is_some() {
                SharedString::from(format!("{} · {}", entry.label, entry.group))
            } else {
                entry.label.clone()
            })
            .relative()
            .min_w_0()
            .min_h(px(72.))
            .justify_center()
            .gap(px(2.))
            .ps(px(12.))
            .pe(px(36.))
            .py(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(gpui::transparent_black())
            .bg(paint.surface_container)
            .when(ready, |card| {
                card.cursor_pointer()
                    .hover(|card| card.bg(paint.secondary_container))
            })
            .when(!ready, |card| card.opacity(0.55))
            .when(self.at == Some(at), |card| card.border_color(paint.primary))
            .on_click(cx.listener({
                let entry = entry.clone();
                move |this, _, _, cx| this.pick((*entry).clone(), cx)
            }))
            .child(
                row()
                    .gap(px(8.))
                    .font_weight(ows_ui::MEDIUM)
                    .child(bare_mark(entry.icon(), 18., cx))
                    .child(div().min_w_0().says(entry.label.clone())),
            )
            .child(
                quiet(said, cx)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .when(ready, |line| line.line_clamp(3).text_ellipsis()),
            )
            .when(!of.is_empty(), |card| {
                let line = div().text_size(px(12.)).line_height(px(16.));
                let line = line.text_color(paint.primary);
                card.child(line.child(of.join(" \u{b7} ")))
            })
            .child(div().absolute().top(px(4.)).ends_at(px(4.)).child(star))
            .named(format!("entry {}", entry.id))
    }
    /// The entries under the groups they are of.
    fn entries(&self, cx: &mut Context<Self>) -> Div {
        let shown = self.found.len().min(self.limit);
        let across = if self.what == What::Library { 4 } else { 2 };
        let mut all = column().gap(px(12.));
        let mut at = 0;
        while at < shown {
            let group = self.found[at].group.clone();
            let end = (at..shown)
                .find(|end| self.found[*end].group != group)
                .unwrap_or(shown);
            let cards: Vec<_> = (at..end)
                .map(|at| self.card(at, cx).into_any_element())
                .collect();
            let title = (!group.is_empty()).then(|| {
                quiet(group.to_uppercase(), cx)
                    .pt(px(8.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(ows_ui::MEDIUM)
            });
            // Where a group has no title a few take the whole width.
            let across = match group.is_empty() {
                true => across.min(cards.len()) as u16,
                false => across as u16,
            };
            let grid = div().tiles(across, cards).gap(px(8.));
            all = all.child(column().gap(px(8.)).children(title).child(grid));
            at = end;
        }
        let more = (self.found.len() > shown).then(|| {
            let more = small_button("more-entries").ghost();
            let more = more.worded(cx.text("flows.catalog.more"));
            row().pb(px(16.)).child(
                more.text_color(cx.paint().primary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.limit += PAGE;
                        cx.notify();
                    }))
                    .named("more-entries"),
            )
        });
        all.children(more)
    }
}

/// An app with how much of it a flow can use.
struct AppOf {
    name: SharedString,
    module: String,
    events: usize,
    steps: usize,
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The field is there before there is anything to search. It has the focus as soon as the panel opens, and would
        // lose it for good, with what is typed, if it came with the list.
        let picker = column()
            .w_full()
            .gap(px(12.))
            .on_key_down(cx.listener(Self::pressed))
            .when(self.asked.is_none(), |picker| {
                picker.child(finds("search-steps", &self.search, cx))
            });
        let is_library = self.what == What::Library;
        let picker = if is_library { picker } else { picker.h_full() };
        let catalog = self.catalog.read(cx);
        if let Some(problem) = catalog.problem.clone() {
            let again = cx.listener(|this, _, _, cx| this.catalog.update(cx, Catalog::read));
            return picker.child(failed(&problem, again, cx));
        }
        if !catalog.is_ready() {
            return picker.child(waiting(cx));
        }
        let picker = picker.when_some(catalog.operation_problem.clone(), |picker, problem| {
            let again = cx.listener(|this, _, _, cx| this.catalog.update(cx, Catalog::read));
            picker.child(failed(&problem, again, cx))
        });
        let plain = self.search.read(cx).value().trim().is_empty() && !self.is_filtered();
        let count = if self.found.is_empty() {
            cx.text(if self.what == What::Steps {
                "flows.add.noMatches"
            } else {
                "flows.catalog.empty"
            })
        } else {
            let count = self.found.len();
            cx.text_with("flows.catalog.results", &[("count", count.into())])
        };
        let clear = (!plain).then(|| {
            let label = cx.text("flows.activity.clearFilters");
            link("clear-filters", "", label, cx)
                .on_click(cx.listener(|this, _, window, cx| {
                    (this.app, this.sort, this.view) = (None, None, "");
                    this.search
                        .update(cx, |search, cx| search.set_value("", window, cx));
                    this.find(cx);
                }))
                .named("clear-filters")
        });
        let count = row()
            .justify_between()
            .min_h(px(32.))
            .text_color(cx.paint().on_surface_variant)
            .says(count)
            .children(clear);
        let picker = picker
            .when(self.asked.is_none(), |picker| {
                picker.child(self.filters(cx))
            })
            .when(is_library && plain, |picker| picker.child(self.tiles(cx)));
        let entries = self.entries(cx);
        if is_library {
            return picker.child(column().child(count).child(entries));
        }
        let list = column().flex_1().min_h_0().child(count);
        picker.child(
            list.child(
                div()
                    .id("entries")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.list)
                    .child(entries),
            ),
        )
    }
}
