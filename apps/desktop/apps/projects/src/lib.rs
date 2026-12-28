//! Projects: what a team works towards, with the people, files, tasks, meetings, chats and approvals that belong to it,
//! each in its own app and all of them here at a glance. The page's app is `modules/projects/client/Projects.tsx`.

mod actions;
mod approvals;
mod around;
mod axis;
mod bits;
mod brief;
mod checks;
mod communication;
mod dashboard;
mod days;
mod desk;
mod details;
mod discussion;
mod excerpt;
mod extras;
mod facts;
mod files;
mod focus;
mod fold;
mod follow;
mod form;
mod gantt;
mod goal;
mod graph;
mod groups;
mod handoff;
mod history;
mod intake;
mod link;
mod links;
mod list;
mod map;
mod materials;
mod month;
mod one;
mod overview;
mod plan;
mod policies;
mod portfolio;
mod prefs;
mod progress;
mod pulse;
mod reference;
mod relations;
mod reminders;
mod report;
mod review;
mod rooms;
mod rules;
mod share;
mod slot;
mod sources;
mod span;
mod suggest;
mod talk;
mod task;
mod team;
mod template;
mod threads;
mod work;

use focus::Focus;
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, Pixels, Render, SharedString,
    Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use list::List;
use one::One;
use ows_api::{Value, projects::project_list::Card};
use ows_ui::{
    Calls, Entry, Named, News, Page, Paints, Route, Words, Workspace,
    apart::{self, Alone, Kind},
    desk::Widget,
    edge::Limits,
    inside::{self, Inside},
    lists::{self, Lists},
    open, page,
    parts::{column, icon_button, row, side, side_button, side_head, side_row, symbol},
    pieces::soft_tile,
    tile,
    workspace::Neighbor,
};
use policies::Policies;
use portfolio::Portfolio;

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    ows_ui::desk::offer(&[Widget {
        id: "projects.progress",
        app: "projects",
        icon: "flag",
        color: 0x3267_daff,
        label: "projects.widget.progress.label",
        about: "projects.widget.progress.description",
        view: tile!(desk::Progress),
    }]);
    inside::add(Inside {
        app: "tasks",
        id: "discussion",
        page: page!(slot::Slot),
    });
    apart::alone(Alone {
        under: &["projects", "p"],
        module: "projects",
        kind: Kind::FILE,
        page: page!(One),
    });
    Entry {
        id: "projects",
        name: "projects.nav.goals",
        module: "projects",
        routes: &["projects"],
        pinned: false,
        page: page!(Projects),
    }
}

/// Whose projects the list shows.
const SCOPES: [(&str, &str); 4] = [
    ("all", "folder_special"),
    ("mine", "person"),
    ("shared", "share"),
    ("team", "group"),
];

/// What a project is looked at in before the groups have room beside it as well.
const CONTENT: f32 = 660.;

pub struct Projects {
    list: Entity<List>,
    lists: Lists,
    /// The project that is open at the right.
    open: Option<String>,
    /// It was not brought into sight in the list yet.
    unseen: bool,
    /// What stands in the place of the projects.
    shown: Option<Shown>,
    /// A project is to be begun once it is known that the person may.
    begins: bool,
    /// Whether the organization keeps its policies here, once the workspace said so.
    policies: Option<bool>,
    _heard: [Subscription; 3],
}

/// What the list leads to beside projects.
#[derive(Clone)]
enum Shown {
    /// The tasks of all projects, or of one team's.
    Focus(Option<String>, Entity<Focus>),
    Portfolio(Entity<Portfolio>),
    /// The organization's policies.
    Policies(Entity<Policies>),
}
impl Shown {
    fn draw(&self) -> AnyElement {
        match self {
            Self::Focus(_, page) => page.clone().into_any_element(),
            Self::Portfolio(page) => page.clone().into_any_element(),
            Self::Policies(page) => page.clone().into_any_element(),
        }
    }
}

impl Page for Projects {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let team = route.part(2).map(str::to_owned);
        match (route.part(1), team) {
            (Some("policies"), _) if self.policies != Some(false) => {
                let wanted = route.get("policy").map(str::to_owned);
                match (&self.shown, wanted) {
                    (Some(Shown::Policies(page)), Some(wanted)) => {
                        page.update(cx, |page, cx| page.want(&wanted, cx));
                    }
                    (Some(Shown::Policies(_)), None) => {}
                    (_, wanted) => {
                        let page = cx.new(|cx| Policies::new(wanted, window, cx));
                        self.shown = Some(Shown::Policies(page));
                    }
                }
                return cx.notify();
            }
            (Some("focus"), _) => return self.focus(None, window, cx),
            (Some("team"), Some(team)) => return self.focus(Some(team), window, cx),
            (Some("portfolio"), _) => {
                if !matches!(self.shown, Some(Shown::Portfolio(_))) {
                    let page = cx.new(|cx| Portfolio::new(window, cx));
                    self.shown = Some(Shown::Portfolio(page));
                }
                return cx.notify();
            }
            _ => {}
        }
        self.shown = None;
        if let Some(scope) = route.get("scope")
            && let Some((scope, _)) = SCOPES.iter().find(|(one, _)| *one == scope)
        {
            self.list.update(cx, |list, cx| list.show(scope, cx));
        }
        if route.get("create") == Some("project") {
            self.begins = true;
            self.begin_wanted(window, cx);
        }
        cx.notify();
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        // Beside something else, such as a document a project led to, the projects have no place.
        let own = |other: &Neighbor| other.place.part(0) == Some("projects");
        let other = other.filter(|other| own(other) && !one::is_wide(other.place, cx));
        let open = other
            .as_ref()
            .and_then(|other| other.place.path.last().cloned());
        // Beside a project stand the projects, wherever the person was here before.
        let shown = other.is_some() && self.shown.take().is_some();
        let stands = self.lists.beside(other.as_ref(), cx);
        if self.open != open || was != stands.is_some() || shown {
            (self.unseen, self.open) = (open.is_some(), open);
            self.see(cx);
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        route.path.len() == 1
    }
}

impl Projects {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| List::new(window, cx));
        let heard = [
            cx.observe_in(&list, window, |this, _, window, cx| {
                this.begin_wanted(window, cx);
                this.see(cx);
                cx.notify();
            }),
            cx.subscribe_in(&list, window, |this, _, said, window, cx| match said {
                list::Said::Open(id) => open(Route::of(["projects", "p", id]), window, cx),
                list::Said::New => this.begin(window, cx),
            }),
            // Who opened the app without a connection has not been told yet.
            cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| {
                if matches!(news, News::Online(true)) && this.policies.is_none() {
                    this.ask_policies(cx);
                    this.list.update(cx, |list, cx| list.read(cx));
                }
            }),
        ];
        let mut this = Self {
            list,
            lists: Lists::kept("projects", CONTENT, cx),
            open: None,
            unseen: false,
            shown: None,
            begins: false,
            policies: None,
            _heard: heard,
        };
        this.ask_policies(cx);
        this
    }
    fn ask_policies(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.get::<Value>("/workspace-api/session"),
            |this: &mut Self, answer, cx| {
                if let Ok(session) = answer {
                    let on = session["enabledSuites"].as_array().into_iter().flatten();
                    let on = on.into_iter().any(|suite| suite == "policies");
                    this.policies = Some(on);
                    // Whoever came for them before this was known sees the projects.
                    if !on && matches!(this.shown, Some(Shown::Policies(_))) {
                        this.shown = None;
                    }
                    cx.notify();
                }
            },
        );
    }
    fn focus(&mut self, team: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(&self.shown, Some(Shown::Focus(known, _)) if *known == team) {
            let page = cx.new(|cx| Focus::new(team.clone(), window, cx));
            self.shown = Some(Shown::Focus(team, page));
        }
        cx.notify();
    }
    /// A link asked for a new project. Whoever may not begin one sees the projects.
    fn begin_wanted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.begins && self.list.read(cx).begins {
            self.begins = false;
            // It may be heard while the list is at work itself.
            cx.defer_in(window, |this, window, cx| this.begin(window, cx));
        }
    }
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.list.clone();
        form::edit(
            None,
            move |_, cx| list.update(cx, |list, cx| list.read(cx)),
            window,
            cx,
        );
    }

    /// Brings the project that is open into sight in the list, once that is read.
    fn see(&mut self, cx: &mut Context<Self>) {
        if !self.unseen {
            return;
        }
        let list = self.list.read(cx);
        let Some(cards) = list.found() else { return };
        self.unseen = false;
        let open = self.open.as_ref();
        if let Some(line) = cards.iter().position(|card| Some(&card.id) == open) {
            self.lists.sees(line);
        }
    }

    /// The projects beside the one that is open.
    fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let list = self.list.read(cx);
        let (title, find) = (list.title(cx), list.find.clone());
        let begin = list.begins.then(|| {
            icon_button("new-project", "add", cx.text("projects.create"))
                .on_click(cx.listener(|this, _, window, cx| this.begin(window, cx)))
                .named("new-project")
        });
        let head = self
            .lists
            .head(|this| &mut this.lists, title, div().children(begin), cx);
        let instead = self.list.update(cx, |list, cx| list.instead(cx));
        let states = self.list.update(cx, |list, cx| list.draw_states(cx));
        let list = if let Some(instead) = instead {
            div().flex_1().min_h_0().child(instead)
        } else {
            let list = self.list.read(cx);
            let cards = list.found().unwrap_or_default().to_vec();
            let count = cards.len() + usize::from(list.goes_on());
            let line = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
                match cards.get(at) {
                    Some(card) => this.draw_short(card, cx),
                    None => this.list.update(cx, |list, cx| list.draw_more(cx)),
                }
            };
            self.lists.lines(count, line, cx)
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(lists::search(&find, cx))
            .child(
                row()
                    .flex_none()
                    .gap(px(6.))
                    .px(px(10.))
                    .pt(px(4.))
                    .pb(px(6.))
                    .children(states),
            )
            .child(list)
            .into_any_element()
    }
    fn draw_short(&self, card: &Card, cx: &mut Context<Self>) -> AnyElement {
        let id = SharedString::from(&card.id);
        let to = Route::of(["projects", "p", &card.id]);
        lists::item(id, self.open.as_ref() == Some(&card.id), cx)
            .aria_label(card.title.clone())
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .child(soft_tile("folder_special", cx.paint().primary, 32., cx))
            .child(lists::words(card.title.clone(), list::about(card, cx), cx))
            .named(format!("project {}", card.title))
            .into_any_element()
    }

    /// An entry of the list at the left, which leads somewhere.
    fn draw_entry(
        &self,
        (id, icon): (&'static str, &str),
        label: SharedString,
        here: bool,
        to: Route,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        side_row(id, label.clone(), here, cx)
            .child(symbol(icon).size(px(18.)))
            .child(div().flex_1().truncate().child(ows_ui::cut::cut(label)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.lists.chose();
                open(to.clone(), window, cx);
            }))
    }
    fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        let (scope, begins) = (self.list.read(cx).scope, self.list.read(cx).begins);
        let scopes = SCOPES.map(|(id, icon)| {
            let here = self.shown.is_none() && scope == id;
            let label = cx.text(&format!("projects.filter.{id}"));
            let to = Route::of(["projects"]).with("scope", id);
            self.draw_entry((id, icon), label, here, to, cx)
                .named(format!("scope {id}"))
        });
        // Beside an open project the list has it.
        let begin = (begins && !self.lists.is_beside()).then(|| {
            side_button("new-project", "add", cx.text("projects.create"), cx)
                .on_click(cx.listener(|this, _, window, cx| this.begin(window, cx)))
                .named("new-project")
        });
        let shown = self.shown.as_ref();
        // A team's page is one of its project's, and none of these.
        let own = matches!(shown, Some(Shown::Focus(None, _)));
        let several = matches!(shown, Some(Shown::Portfolio(_)));
        let more = [
            Some(("focus", "checklist", "projects.pulse.focus", own)),
            Some((
                "portfolio",
                "folder_copy",
                "projects.updates.portfolio",
                several,
            )),
            self.policies.unwrap_or(false).then_some((
                "policies",
                "admin_panel_settings",
                "projects.nav.myPolicies",
                matches!(shown, Some(Shown::Policies(_))),
            )),
        ];
        let more = more.into_iter().flatten().map(|(id, icon, label, here)| {
            let to = Route::of(["projects", id]);
            self.draw_entry((id, icon), cx.text(label), here, to, cx)
                .named(format!("my-{id}"))
        });
        let more = more.collect::<Vec<_>>();
        side(cx)
            .child(side_head(
                cx.text("projects.nav.goals"),
                div().children(begin),
            ))
            .child(
                div().flex_1().min_h_0().child(
                    column()
                        .size_full()
                        .overflow_y_scrollbar()
                        .pb(px(12.))
                        .children(scopes)
                        .child(column().pt(px(12.)).children(more)),
                ),
            )
    }
}
impl Render for Projects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let content = match &self.shown {
            _ if self.lists.is_beside() => self.draw_list(cx),
            None => self.list.clone().into_any_element(),
            Some(page) => page.draw(),
        };
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists
            .draw(|this| &mut this.lists, side, content, cx)
            .bg(paint.surface)
            .text_color(paint.on_surface)
    }
}

#[cfg(test)]
mod tests {
    /// Every text the code names is there, in both languages.
    #[test]
    fn texts_are_complete() {
        // The widget's id is what the server calls it, and no text.
        let lib = include_str!("lib.rs").replace("\"projects.progress\"", "");
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("actions.rs"),
                include_str!("approvals.rs"),
                include_str!("around.rs"),
                include_str!("axis.rs"),
                include_str!("bits.rs"),
                include_str!("brief.rs"),
                include_str!("checks.rs"),
                include_str!("communication.rs"),
                include_str!("dashboard.rs"),
                include_str!("days.rs"),
                include_str!("desk.rs"),
                include_str!("desk/draw.rs"),
                include_str!("desk/reckon.rs"),
                include_str!("desk/time.rs"),
                include_str!("details.rs"),
                include_str!("details/history.rs"),
                include_str!("details/properties.rs"),
                include_str!("details/related.rs"),
                include_str!("details/timing.rs"),
                include_str!("discussion.rs"),
                include_str!("extras.rs"),
                include_str!("facts.rs"),
                include_str!("files.rs"),
                include_str!("focus.rs"),
                include_str!("fold.rs"),
                include_str!("follow.rs"),
                include_str!("form.rs"),
                include_str!("gantt.rs"),
                include_str!("gantt/drag.rs"),
                include_str!("gantt/draw.rs"),
                include_str!("gantt/head.rs"),
                include_str!("goal.rs"),
                include_str!("graph.rs"),
                include_str!("graph/side.rs"),
                include_str!("graph/tools.rs"),
                include_str!("groups.rs"),
                include_str!("handoff.rs"),
                include_str!("history.rs"),
                include_str!("intake.rs"),
                include_str!("intake/proposal.rs"),
                include_str!("link.rs"),
                include_str!("links.rs"),
                include_str!("list.rs"),
                include_str!("map.rs"),
                include_str!("map/radial.rs"),
                include_str!("materials.rs"),
                include_str!("month.rs"),
                include_str!("one.rs"),
                include_str!("overview.rs"),
                include_str!("overview/focus.rs"),
                include_str!("overview/metrics.rs"),
                include_str!("overview/records.rs"),
                include_str!("plan.rs"),
                include_str!("plan/links.rs"),
                include_str!("plan/milestone.rs"),
                include_str!("policies.rs"),
                include_str!("portfolio.rs"),
                include_str!("prefs.rs"),
                include_str!("progress.rs"),
                include_str!("pulse.rs"),
                include_str!("reference.rs"),
                include_str!("relations.rs"),
                include_str!("reminders.rs"),
                include_str!("report.rs"),
                include_str!("review.rs"),
                include_str!("rooms.rs"),
                include_str!("rules.rs"),
                include_str!("share.rs"),
                include_str!("slot.rs"),
                include_str!("sources.rs"),
                include_str!("sources/offered.rs"),
                include_str!("span.rs"),
                include_str!("suggest.rs"),
                include_str!("talk.rs"),
                include_str!("threads.rs"),
                include_str!("task.rs"),
                include_str!("team.rs"),
                include_str!("team/joining.rs"),
                include_str!("template.rs"),
                include_str!("work.rs"),
                include_str!("work/board.rs"),
                include_str!("work/board/card.rs"),
                include_str!("work/board/lane.rs"),
                include_str!("work/cells.rs"),
                include_str!("work/changes.rs"),
                include_str!("work/fields.rs"),
                include_str!("work/fields/form.rs"),
                include_str!("work/grid.rs"),
                include_str!("work/model.rs"),
                include_str!("work/names.rs"),
                include_str!("work/popup.rs"),
                include_str!("work/table.rs"),
                include_str!("work/table/cursor.rs"),
                include_str!("work/table/draw.rs"),
                include_str!("work/table/head.rs"),
                include_str!("work/table/menus.rs"),
                include_str!("work/table/reckon.rs"),
                include_str!("work/tone.rs"),
                include_str!("work/tools.rs"),
                include_str!("work/tools/batch.rs"),
                include_str!("work/tools/criteria.rs"),
                include_str!("work/tools/options.rs"),
                include_str!("work/tools/search.rs"),
                include_str!("work/tools/tabs.rs"),
                include_str!("work/value.rs"),
                &lib,
            ],
            &["projects."],
        );
    }

    /// What the views call things: `label("title", cx)` is `projects.work.title`.
    #[test]
    fn labels_have_texts() {
        use crate::work::model::{AGGREGATES, ARITHMETIC, KINDS};
        let texts: serde_json::Value =
            serde_json::from_str(include_str!("../texts/en.json")).unwrap();
        let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut ids = KINDS.to_vec();
        ids.extend(AGGREGATES);
        ids.extend(ARITHMETIC);
        let mut ids = ids.into_iter().map(str::to_owned).collect::<Vec<_>>();
        while let Some(folder) = folders.pop() {
            for file in std::fs::read_dir(folder).unwrap() {
                let path = file.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let code = std::fs::read_to_string(&path).unwrap();
                let calls = code.split("label(\"").skip(1);
                let calls = calls.filter_map(|call| Some(call.split_once('"')?.0.to_owned()));
                // A whole id is some other view's label, and is looked for with the rest of the texts.
                ids.extend(calls.filter(|id| !id.starts_with("projects.")));
            }
        }
        for id in ids {
            assert!(texts[format!("projects.work.{id}")].is_string(), "{id}");
        }
    }

    /// The texts whose ids are put together from what stands in a project.
    #[test]
    fn built_ids_have_texts() {
        use crate::{dashboard, sources::Kind};
        let texts: serde_json::Value =
            serde_json::from_str(include_str!("../texts/en.json")).unwrap();
        let sections = dashboard::SECTIONS.iter().chain(&dashboard::MORE);
        let sections = sections.map(|id| format!("projects.nav.{id}"));
        let kinds = Kind::ALL.map(|kind| format!("projects.panel.kind.{}", kind.id()));
        let health = ["onTrack", "atRisk", "offTrack"].map(|one| format!("projects.updates.{one}"));
        for id in sections.chain(kinds).chain(health) {
            assert!(texts[&id].is_string(), "{id}");
        }
    }
}
