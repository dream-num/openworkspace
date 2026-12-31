//! Flows: what starts by itself, and what it does then. The page's app is `modules/automation/client/`. This one shows
//! the starters and templates, the person's flows, their runs, the library of steps and the connections, and edits a
//! flow as a chart. Definitions are read and written exactly as the page does, so that either opens the other's.

mod activity;
mod beside;
mod catalog;
mod chart;
mod choose;
mod connections;
mod draw;
mod editor;
mod flow;
mod home;
mod import;
mod library;
mod mine;
mod model;
mod one;
mod picker;
mod record;
mod report;
mod run;
mod short;
mod start;
mod told;
mod traces;
mod words;

pub use connections::settings;

use activity::Activity;
use catalog::Catalog;
use gpui::{
    Anchor, AnyElement, AnyView, App, AppContext, Context, Div, Entity, IntoElement, Pixels,
    Render, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use mine::Mine;
use one::One;
use ows_ui::{
    Calls, Entry, Named, Page, Paints, Route, Sides, Words, Workspace,
    apart::{self, Alone, Drawn, Kind},
    edge::Limits,
    inside,
    lists::Lists,
    open, page,
    parts::{
        Ask, column, icon_button, menu_line, quiet, side, side_button, side_head, side_row, symbol,
    },
    workspace::{Neighbor, Opened, open_in_browser},
};
use short::Short;
use std::collections::HashMap;

pub fn entry() -> Entry {
    // The page's own words, and the few this client needs beside them.
    ows_ui::texts::add(
        include_str!(concat!(env!("OUT_DIR"), "/words.en.json")),
        include_str!(concat!(env!("OUT_DIR"), "/words.zh-CN.json")),
    );
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    let one = |under: &'static [&'static str]| Alone {
        under,
        module: "automation",
        kind: Kind::FILE,
        page: page!(One),
    };
    apart::alone_in("flows", &[], one(&["flows", "f"]));
    apart::alone_in("flows", &[], one(&["flows", "r"]));
    // A flow is a file as well, with the same id.
    apart::draws(Drawn {
        kind: "flow",
        under: "flows",
        page: page!(One),
    });
    beside::add();
    Entry {
        id: "flows",
        name: "flows.nav.studio",
        module: "automation",
        routes: &["flows"],
        pinned: true,
        page: page!(Flows),
    }
}

/// The places of the list on the left, in the page's order.
const PLACES: [(&str, &str, &str); 6] = [
    ("", "explore", "flows.nav.discover"),
    ("mine", "conversion_path", "flows.nav.label"),
    ("catalog", "grid_view", "flows.catalog.title"),
    (SKILLS, "menu_book", "flows.nav.skills"),
    ("approvals", "task_alt", "flows.nav.approvals"),
    ("connections", "link", "flows.connectors.title"),
];
const SKILLS: &str = "skills";
/// What the computer keeps: whether there were skills when the person was here last.
const HAD_SKILLS: &str = "flows skills";

/// What a flow is looked at in before the list on the left has room beside it as well: about 720 are left to the chart
/// and its panel where the flows are as wide as at first.
const CONTENT: f32 = 780.;

pub struct Flows {
    catalog: Entity<Catalog>,
    place: String,
    view: AnyView,
    /// The two lists out of which something is opened. They stay as they were left while something is open.
    mine: Entity<Mine>,
    activity: Entity<Activity>,
    lists: Lists,
    /// What stands at their right: whether it is a run, and its id.
    open: Option<(bool, String)>,
    /// It was opened and is still to be brought into sight in its list.
    unseen: bool,
    /// Whether the workspace has models, without which there are no skills.
    skilled: bool,
    /// The places other crates draw, once they were opened.
    parts: HashMap<String, Box<dyn Opened>>,
    _heard: [Subscription; 2],
}

impl Flows {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        words::learn_names(cx);
        let catalog = Catalog::shared(cx);
        let view = cx.new(|cx| home::Discover::new(window, cx)).into();
        let mine = cx.new(|cx| Mine::new(catalog.clone(), window, cx));
        let activity = cx.new(|cx| Activity::new(None, cx));
        let heard = [
            cx.observe(&mine, |this, _, cx| this.see(cx)),
            cx.observe(&activity, |this, _, cx| this.see(cx)),
        ];
        let has_copilot = Workspace::of(cx).has("copilot");
        let skilled = has_copilot && Workspace::of(cx).store.choice(HAD_SKILLS).unwrap_or(true);
        if has_copilot {
            cx.work(
                |api| api.get::<serde_json::Value>("/workspace-api/session"),
                |this: &mut Self, answer, cx| {
                    if let Ok(session) = answer {
                        this.skilled = session["modelsConfigured"] == true;
                        Workspace::of(cx).store.choose(HAD_SKILLS, &this.skilled);
                        cx.notify();
                    }
                },
            );
        }
        Self {
            catalog,
            place: String::new(),
            view,
            mine,
            activity,
            lists: Lists::kept("flows", CONTENT, cx),
            open: None,
            unseen: false,
            skilled,
            parts: HashMap::new(),
            _heard: heard,
        }
    }

    /// Shows one of the two lists.
    fn list_of(&mut self, runs: bool, cx: &mut Context<Self>) {
        self.view = if runs {
            self.place = "activity".into();
            self.activity.update(cx, Activity::show);
            self.activity.clone().into()
        } else {
            self.place = "mine".into();
            self.mine.update(cx, Mine::show);
            self.mine.clone().into()
        };
    }
    fn lists_runs(&self) -> bool {
        self.place == "activity"
    }
    fn shorts(&self, cx: &App) -> Option<Vec<Short>> {
        if self.lists_runs() {
            self.activity.read(cx).shorts(cx)
        } else {
            self.mine.read(cx).shorts(cx)
        }
    }
    fn is_open(&self, short: &Short) -> bool {
        let here = self.open.as_ref();
        here.is_some_and(|(run, id)| *run == self.lists_runs() && *id == short.id)
    }
    /// Brings what is open into sight, once its list is read.
    fn see(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(all) = self.shorts(cx).filter(|_| self.unseen) else {
            return;
        };
        if let Some(line) = all.iter().position(|short| self.is_open(short)) {
            self.unseen = false;
            self.lists.sees(line);
        }
    }

    /// The list beside what is open.
    fn draw_beside(&self, cx: &mut Context<Self>) -> AnyElement {
        let runs = self.lists_runs();
        let begin = (!runs).then(|| {
            icon_button("new-flow", "add", cx.text("flows.nav.create"))
                .on_click(cx.listener(|_, _, window, cx| home::from_nothing(window, cx)))
                .named("new-flow")
        });
        let title = cx.text("flows.nav.label");
        let acts = div().children(begin);
        let head = self.lists.head(|this| &mut this.lists, title, acts, cx);
        let (over, instead) = if runs {
            let list =
                |list: &mut Activity, cx: &mut Context<Activity>| (list.over(cx), list.instead(cx));
            self.activity.update(cx, list)
        } else {
            let list = |list: &mut Mine, cx: &mut Context<Mine>| (list.over(cx), list.instead(cx));
            self.mine.update(cx, list)
        };
        let list = if let Some(instead) = instead {
            div().flex_1().min_h_0().child(instead)
        } else {
            let all = self.shorts(cx).unwrap_or_default();
            let count = all.len();
            let line = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
                all[at].draw(this.is_open(&all[at]), cx)
            };
            self.lists.lines(count, line, cx)
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(draw::flow_tabs(&self.place, cx))
            .child(over)
            .child(list)
            .into_any_element()
    }

    /// Whether the person is in this place of the list on the left.
    fn is_in(&self, place: &str) -> bool {
        let part = self.place.split('/').next().unwrap_or_default();
        part == place || place == "mine" && draw::TABS.iter().any(|(tab, _)| *tab == part)
    }
    fn groups(&self, cx: &mut Context<Self>) -> Div {
        let places = PLACES
            .iter()
            .filter(|(place, ..)| *place != SKILLS || self.skilled)
            .map(|(place, icon, label)| {
                let is_here = self.is_in(place);
                // Where no crate draws them, the skills open in the browser.
                let outside = *place == SKILLS && inside::page("flows", SKILLS).is_none();
                let shown = if is_here {
                    format!("{icon}-fill")
                } else {
                    (*icon).into()
                };
                side_row(
                    SharedString::from(format!("place {place}")),
                    cx.text(label),
                    is_here,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.lists.chose();
                    open(route(place), window, cx);
                }))
                .child(symbol(&shown).size(px(18.)))
                .child(div().flex_1().min_w_0().says(cx.text(label)))
                .when(outside, |row| {
                    row.child(symbol("open_in_new").size(px(14.)).opacity(0.7))
                })
                .named(format!("place {place}"))
            });
        let places: Vec<_> = places.collect();
        // Beside an open flow the list has it.
        let begin = (!self.lists.is_beside() || self.lists_runs()).then(|| self.begin(cx));
        side(cx)
            .child(side_head(
                cx.text("flows.nav.studio"),
                div().children(begin),
            ))
            .children(places)
    }
    /// What makes something new: a flow, and a skill where there are any.
    fn begin(&self, cx: &mut Context<Self>) -> Div {
        if !self.skilled {
            let make = side_button("new-flow", "add", cx.text("flows.nav.create"), cx)
                .on_click(cx.listener(|_, _, window, cx| home::from_nothing(window, cx)))
                .named("new-flow");
            return div().child(make);
        }
        let this = cx.entity().downgrade();
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let this = this.clone();
            let line = |name: &'static str, icon, label, hint, cx: &App| {
                let (label, hint) = (cx.text(label), cx.text(hint));
                let read = label.clone();
                PopupMenuItem::element(move |_, cx| {
                    let words = column()
                        .py(px(6.))
                        .says(label.clone())
                        .child(quiet(hint.clone(), cx));
                    menu_line().child(words).named(name)
                })
                .accessibility_label(read)
                .icon(symbol(icon).size(px(18.)))
            };
            menu.item(
                line(
                    "new-skill",
                    "menu_book",
                    "flows.nav.newSkill",
                    "flows.nav.skillHint",
                    cx,
                )
                .on_click(|_, window, cx| open(Route::of(["flows", SKILLS, "new"]), window, cx)),
            )
            .item(
                line(
                    "new-flow",
                    "conversion_path",
                    "flows.nav.create",
                    "flows.nav.flowHint",
                    cx,
                )
                .on_click(move |_, window, cx| {
                    let begin =
                        |_: &mut Self, cx: &mut Context<Self>| home::from_nothing(window, cx);
                    this.update(cx, begin).ok();
                }),
            )
        };
        let begin = side_button("begin", "add", cx.text("flows.nav.new"), cx).named("begin");
        div().child(begin.dropdown_menu_with_anchor(Anchor::TopRight, menu))
    }
    /// Opens a place that another crate draws. None where there is no such crate.
    fn part(
        &mut self,
        route: &Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyView> {
        let name = route.part(1)?;
        let make = inside::page("flows", name)?;
        let part = self.parts.entry(name.to_owned());
        let part = part.or_insert_with(|| make(window, cx));
        let mut inner = route.clone();
        inner.path.drain(..2);
        part.go(&inner, window, cx);
        Some(part.view())
    }
}

fn route(place: &str) -> Route {
    if place.is_empty() {
        Route::of(["flows"])
    } else {
        Route::of(["flows", place])
    }
}

impl Page for Flows {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let id = route.part(2).unwrap_or_default().to_owned();
        let catalog = self.catalog.clone();
        let mut place = route.part(1).unwrap_or_default().to_owned();
        self.view = match (place.as_str(), id.as_str()) {
            (list @ ("mine" | "activity"), _) => {
                self.list_of(list == "activity", cx);
                return cx.notify();
            }
            ("traces", id) => {
                let named = |name: &str| route.get(name).map(str::to_owned);
                let of = Some(id.to_owned())
                    .filter(|id| !id.is_empty())
                    .or(named("trace"))
                    .map(traces::Of::Trace)
                    .or(named("correlation").map(traces::Of::Correlation))
                    .or(named("run").map(traces::Of::Run));
                cx.new(|cx| traces::Traces::new(of, window, cx)).into()
            }
            ("catalog", _) => cx
                .new(|cx| library::Library::new(catalog, window, cx))
                .into(),
            ("connections", tab) => {
                let tab = connections::known(tab);
                place = format!("connections/{tab}");
                cx.new(|cx| connections::Connections::new(tab, cx)).into()
            }
            ("approvals" | SKILLS, _) => match self.part(route, window, cx) {
                Some(view) => view,
                None if place == SKILLS => return open_in_browser(route, cx),
                None => return open(Route::of(["approvals"]), window, cx),
            },
            ("external-ref", _) => {
                let route = route.clone();
                cx.new(|cx| record::RecordPage::new(&route, window, cx))
                    .into()
            }
            // The delivery of a version that was accepted is a dialog over the person's flows.
            ("report", file) => {
                let version = route.part(3).unwrap_or_default().to_owned();
                report::deliver(file.to_owned(), version, window, cx);
                self.list_of(false, cx);
                return cx.notify();
            }
            _ => {
                place.clear();
                cx.new(|cx| home::Discover::new(window, cx)).into()
            }
        };
        self.place = place;
        if route.get("create") == Some("flow") {
            // A link may ask for a new flow, but the person makes it.
            let hint = cx.text("flows.nav.flowHint");
            let this = cx.entity();
            Ask::new(cx.text("flows.nav.create"), cx.text("flows.nav.create")).open(
                move |_, cx| quiet(hint.clone(), cx).into_any_element(),
                move |window, cx| {
                    this.update(cx, |_, cx| home::from_nothing(window, cx));
                    true
                },
                window,
                cx,
            );
        }
        cx.notify();
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        let other = other.filter(|other| other.place.part(0) == Some("flows"));
        let open = other.as_ref().and_then(|other| one::leads_to(other.place));
        let open = open.map(|(run, id)| (run, id.to_owned()));
        let stands = self.lists.beside(other.as_ref(), cx);
        if self.open != open {
            // Beside a run stand the runs, and beside a flow the flows, wherever the person was here before.
            if let Some((run, _)) = &open
                && self.place != (if *run { "activity" } else { "mine" })
            {
                self.list_of(*run, cx);
            }
            (self.unseen, self.open) = (open.is_some(), open);
            self.see(cx);
        } else if was != stands.is_some() {
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        matches!(route.part(1), Some("mine" | "activity"))
    }
}

impl Render for Flows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let page = div()
            .size_full()
            .bg(paint.surface)
            .text_color(paint.on_surface);
        // A record is a place of its own.
        if self.place == "external-ref" {
            return page.child(self.view.clone());
        }
        let content = if self.lists.is_beside() {
            self.draw_beside(cx)
        } else {
            self.view.clone().into_any_element()
        };
        let groups = |cx: &mut Context<Self>| self.groups(cx);
        page.child(self.lists.draw(|this| &mut this.lists, groups, content, cx))
    }
}

#[cfg(test)]
mod tests {
    use ows_ui::Language;
    use std::{fs, path::Path};

    fn sources(folder: &Path, all: &mut Vec<(String, String)>) {
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                sources(&path, all);
            } else {
                let code = fs::read_to_string(&path).unwrap();
                all.push((path.display().to_string(), code));
            }
        }
    }

    /// Every text the code names is there, in both languages. Most are the page's own: one that is renamed there fails
    /// here.
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[],
            &["flows."],
        );
        super::entry();
        let mut all = vec![];
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut missing = vec![];
        for (file, code) in &all {
            for word in code.split('"').skip(1).step_by(2) {
                let is_id = word.starts_with("flows.")
                    && !word.ends_with('.')
                    && word
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte));
                let there = |language: Language| language.text_if(word).is_some();
                if is_id && !(there(Language::English) && there(Language::Chinese)) {
                    missing.push(format!("{word} in {file}"));
                }
            }
        }
        assert!(missing.is_empty(), "no text for {missing:#?}");
    }
}
