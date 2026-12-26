//! Approvals: what waits for the person's decision and what they asked others for, new requests out of templates, who
//! decides while they are away, and for those who manage them the templates, categories, records and numbers. The
//! page's app is `modules/approvals/client/Approvals.tsx`.

mod about;
mod amount;
mod analytics;
mod answers;
mod categories;
mod chain;
mod chooser;
mod cover;
mod decide;
mod definition;
mod delegate;
mod designer;
mod draft;
mod edit;
mod fields;
mod filter;
mod form;
mod inbox;
mod lines;
mod linked;
mod materials;
mod model;
mod one;
mod outline;
mod paper;
mod policy;
mod preview;
mod project;
mod request;
mod route;
mod starters;
mod take;
mod templates;
mod tone;
mod tools;
mod way;

use about::About;
use analytics::Analytics;
use categories::Categories;
use chooser::Chooser;
use delegate::Delegations;
use gpui::{
    AnyElement, AnyView, AppContext, Context, Div, Entity, IntoElement, Pixels, Render,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use inbox::Inbox;
use one::One;
use ows_ui::{
    Entry, Named, Page, Paints, Route, Words,
    apart::{self, Alone, Kind},
    edge::Limits,
    lists::Lists,
    open, page,
    parts::{column, count, side, side_button, side_head, side_row, side_section, symbol},
    workspace::Neighbor,
};
use paper::Paper;
use templates::Templates;

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    let one = Alone {
        under: &["approvals"],
        module: "approvals",
        kind: Kind::FILE,
        page: page!(One),
    };
    apart::alone_in("approvals", &OWN, one);
    Entry {
        id: "approvals",
        name: "approvals.name",
        module: "approvals",
        routes: &["approvals"],
        pinned: false,
        page: page!(Approvals),
    }
}

/// What an address of the app names that is no request.
const OWN: [&str; 6] = [
    "new",
    "templates",
    "records",
    "delegations",
    "categories",
    "analytics",
];

/// What a request is read in before the list on the left has room beside it as well.
const CONTENT: f32 = 560.;

const VIEWS: [(&str, &str); 5] = [
    ("awaiting_me", "schedule"),
    ("sent", "send"),
    ("decided_by_me", "task_alt"),
    ("copied_to_me", "content_copy"),
    ("all", "check"),
];

/// Those of the icons on the left that are filled while their place is open.
const FILLED: [&str; 3] = ["schedule", "send", "settings"];

/// What stands beside the list on the left.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    View(&'static str),
    Records,
    New,
    Templates,
    Delegations,
    Categories,
    Analytics,
}

pub struct Approvals {
    about: Entity<About>,
    inbox: Entity<Inbox>,
    place: Place,
    lists: Lists,
    /// The place that stands beside, and the line it was opened by. It stays so when the line has gone.
    elsewhere: Option<(Route, String)>,
    /// What was opened is still to be brought into sight in the list.
    unseen: bool,
    /// When what is open was changed last, as the list says.
    changed: Option<i64>,
    /// The pane that fills the page, where it is not the list, with what it says.
    pane: Option<(AnyView, Option<Subscription>)>,
    /// The project a new request is for.
    project: Option<String>,
    _heard: [Subscription; 3],
}

impl Page for Approvals {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        match route.part(1) {
            None => {
                let place = match self.place {
                    Place::View(view) => Place::View(view),
                    _ => Place::View("awaiting_me"),
                };
                self.show(place, cx);
            }
            Some("new") => {
                self.project = route.get("project").map(str::to_owned);
                match route.get("template") {
                    Some(template) => self.begin(template.to_owned(), window, cx),
                    None => self.choose(window, cx),
                }
            }
            Some("templates") => {
                let wanted = route
                    .get("edit")
                    .or(route.get("starter"))
                    .map(str::to_owned);
                let page = cx.new(|cx| Templates::new(wanted, self.about.clone(), window, cx));
                let heard = cx.subscribe_in(
                    &page,
                    window,
                    |_, _, templates::Said::Begin(id), window, cx| {
                        open(inbox::place("new").with("template", id), window, cx);
                    },
                );
                self.put(Place::Templates, page.into(), Some(heard), cx);
            }
            Some("records") => self.show(Place::Records, cx),
            Some("delegations") => {
                let page = cx.new(|cx| Delegations::new(self.about.clone(), window, cx));
                self.put(Place::Delegations, page.into(), None, cx);
            }
            Some("categories") => {
                let page = cx.new(|cx| Categories::new(self.about.clone(), cx));
                self.put(Place::Categories, page.into(), None, cx);
            }
            Some("analytics") => {
                let wanted = route.get("report").map(str::to_owned);
                let page = cx.new(|cx| Analytics::new(wanted, self.about.clone(), window, cx));
                let heard = cx.subscribe_in(
                    &page,
                    window,
                    |this, _, asked: &analytics::Requests, window, cx| {
                        this.inbox.update(cx, |inbox, cx| {
                            inbox.show_counted(asked.0.clone(), window, cx)
                        });
                        open(inbox::place("records"), window, cx);
                    },
                );
                self.put(Place::Analytics, page.into(), Some(heard), cx);
            }
            // A request stands at the right of the list, and the shell has its page.
            Some(_) => {}
        }
    }
    fn waiting(&self, cx: &gpui::App) -> usize {
        self.about.read(cx).waiting()
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        // What is asked for elsewhere, as for a file, is one of the lines as well.
        let open = other.as_ref().and_then(|other| {
            let known = self.elsewhere.take_if(|known| known.0 == *other.place);
            let id = self.inbox.read(cx).leads_to(other.place);
            id.or(known.map(|known| known.1))
        });
        self.elsewhere = other
            .as_ref()
            .zip(open.clone())
            .map(|(other, id)| (other.place.clone(), id));
        let stands = self
            .lists
            .beside(other.as_ref().filter(|_| open.is_some()), cx);
        if self.inbox.read(cx).open() != open.as_deref() {
            if open.is_some() && self.pane.take().is_some() {
                self.show(Place::View("awaiting_me"), cx);
            }
            self.unseen = open.is_some();
            self.inbox.update(cx, |inbox, cx| inbox.set_open(open, cx));
        } else if was != stands.is_some() {
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        matches!(route.part(1), None | Some("records"))
    }
}

impl Approvals {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let about = About::shared(cx);
        let inbox = cx.new(|cx| Inbox::new(about.clone(), window, cx));
        let heard = [
            cx.observe(&about, |_, _, cx| cx.notify()),
            cx.observe(&inbox, |this, _, cx| this.see(cx)),
            cx.subscribe_in(&inbox, window, |_, _, inbox::Opened(id), window, cx| {
                open(Route::of(["approvals", id]), window, cx);
            }),
        ];
        Self {
            about,
            inbox,
            place: Place::View("awaiting_me"),
            lists: Lists::kept("approvals", CONTENT, cx),
            elsewhere: None,
            unseen: false,
            changed: None,
            pane: None,
            project: None,
            _heard: heard,
        }
    }

    fn show(&mut self, place: Place, cx: &mut Context<Self>) {
        self.pane = None;
        match &place {
            Place::View(view) => self
                .inbox
                .update(cx, |inbox, cx| inbox.show(view, false, cx)),
            Place::Records => self
                .inbox
                .update(cx, |inbox, cx| inbox.show("all", true, cx)),
            _ => {}
        }
        self.place = place;
        cx.notify();
    }

    /// Lays a page over the list.
    fn put(
        &mut self,
        place: Place,
        pane: AnyView,
        heard: Option<Subscription>,
        cx: &mut Context<Self>,
    ) {
        (self.place, self.pane) = (place, Some((pane, heard)));
        cx.notify();
    }

    /// Brings what is open into sight, once the list is read and when it took another place there: what was changed
    /// last stands first.
    fn see(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let inbox = self.inbox.read(cx);
        let mut items = inbox.items().iter().enumerate();
        let Some((line, item)) = items.find(|(_, item)| inbox.open() == Some(&item.id)) else {
            return;
        };
        let changed = Some(item.updated_at);
        if self.unseen || self.changed != changed {
            (self.unseen, self.changed) = (false, changed);
            self.lists.sees(line);
        }
    }

    /// The list beside what is open.
    fn draw_beside(&self, cx: &mut Context<Self>) -> AnyElement {
        let (title, acts) = self
            .inbox
            .update(cx, |inbox, cx| (inbox.title(cx), inbox.draw_acts(cx)));
        let head = self.lists.head(|this| &mut this.lists, title, acts, cx);
        let count = self.inbox.read(cx).items().len();
        let line = |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
            let inbox = this.inbox.clone();
            inbox.update(cx, |inbox, cx| inbox.draw_short(at, cx))
        };
        let lines = self.lists.lines(count, line, cx);
        let list = self
            .inbox
            .update(cx, |inbox, cx| inbox.draw_beside(lines, cx));
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(list)
            .into_any_element()
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chooser = cx.new(|cx| Chooser::new(self.about.clone(), window, cx));
        let heard = cx.subscribe_in(&chooser, window, |this, _, said, window, cx| match said {
            chooser::Said::Chosen(template) => this.write((**template).clone(), window, cx),
            chooser::Said::Templates => open(inbox::place("templates"), window, cx),
        });
        self.put(Place::New, chooser.into(), Some(heard), cx);
    }
    /// Begins a request of a template a link names, once the templates are read.
    fn begin(&mut self, template: String, window: &mut Window, cx: &mut Context<Self>) {
        let known = self
            .about
            .read(cx)
            .published()
            .into_iter()
            .find(|one| one.id == template);
        match known {
            Some(template) => self.write(template, window, cx),
            None => self.choose(window, cx),
        }
    }
    fn write(&mut self, template: model::Template, window: &mut Window, cx: &mut Context<Self>) {
        let (about, project) = (self.about.clone(), self.project.clone());
        let paper = cx.new(|cx| match project {
            Some(project) => Paper::of_project(template, project, about, window, cx),
            None => Paper::new(template, about, window, cx),
        });
        let heard = cx.subscribe_in(&paper, window, |this, _, said, window, cx| match said {
            paper::Said::Sent(request) => {
                this.show(Place::View("sent"), cx);
                this.about.update(cx, About::renew);
                open(Route::of(["approvals", &request.id]), window, cx);
            }
            paper::Said::Left => this.choose(window, cx),
        });
        self.put(Place::New, paper.into(), Some(heard), cx);
    }

    fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        let about = self.about.read(cx);
        let (waiting, order, analyze, manages) = (
            about.waiting(),
            about.can_order(),
            about.can_analyze(),
            about.manages(cx),
        );
        let line = |id: &'static str,
                    icon: &'static str,
                    label: &str,
                    place: Place,
                    badge: usize,
                    cx: &mut Context<Self>| {
            let open_now = self.place == place;
            let icon = if open_now && FILLED.contains(&icon) {
                symbol(&format!("{icon}-fill"))
            } else {
                symbol(icon)
            };
            side_row(id, open_now, cx)
                .child(icon.size(px(18.)))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(ows_ui::cut::cut(cx.text(label))),
                )
                .children(count(badge, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.lists.chose();
                    this.go_to(&place, window, cx);
                }))
                .named(id)
        };
        let views = VIEWS.map(|(view, icon)| {
            let badge = if view == "awaiting_me" { waiting } else { 0 };
            line(
                view,
                icon,
                &format!("approvals.view.{view}"),
                Place::View(view),
                badge,
                cx,
            )
        });
        let away = line(
            "delegations",
            "settings",
            "approvals.nav.delegations",
            Place::Delegations,
            0,
            cx,
        );
        let templates = line(
            "templates",
            "space_dashboard",
            "approvals.nav.templates",
            Place::Templates,
            0,
            cx,
        );
        let categories = order.then(|| {
            line(
                "categories",
                "label",
                "approvals.categories",
                Place::Categories,
                0,
                cx,
            )
        });
        let records = (manages || analyze).then(|| {
            line(
                "records",
                "assignment",
                "approvals.records",
                Place::Records,
                0,
                cx,
            )
        });
        let analytics = analyze.then(|| {
            line(
                "analytics",
                "insert_chart",
                "approvals.analytics",
                Place::Analytics,
                0,
                cx,
            )
        });
        let new = side_button(
            "new-request",
            "note_add",
            cx.text("approvals.nav.newRequest"),
            cx,
        )
        .on_click(cx.listener(|_, _, window, cx| open(inbox::place("new"), window, cx)))
        .named("new-request");
        side(cx)
            .child(side_head(cx.text("approvals.name"), new))
            .child(
                div().flex_1().min_h_0().child(
                    column()
                        .size_full()
                        .overflow_y_scrollbar()
                        .pb(px(12.))
                        .children(views)
                        .child(away)
                        .child(side_section(cx.text("approvals.manage")))
                        .child(templates)
                        .children(categories)
                        .children(records)
                        .children(analytics),
                ),
            )
    }
    fn go_to(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        match place {
            Place::View(view) => {
                self.place = Place::View(view);
                open(Route::of(["approvals"]), window, cx);
            }
            Place::Records => open(inbox::place("records"), window, cx),
            Place::New => open(inbox::place("new"), window, cx),
            Place::Templates => open(inbox::place("templates"), window, cx),
            Place::Delegations => open(inbox::place("delegations"), window, cx),
            Place::Categories => open(inbox::place("categories"), window, cx),
            Place::Analytics => open(inbox::place("analytics"), window, cx),
        }
    }
}

impl Render for Approvals {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let content = match &self.pane {
            _ if self.lists.is_beside() => self.draw_beside(cx),
            Some((pane, _)) => pane.clone().into_any_element(),
            None => self.inbox.clone().into_any_element(),
        };
        let groups = |cx: &mut Context<Self>| self.draw_side(cx);
        div()
            .size_full()
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .child(self.lists.draw(|this| &mut this.lists, groups, content, cx))
    }
}

#[cfg(test)]
mod tests {
    /// Every text the code names is there, in both languages.
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("about.rs"),
                include_str!("analytics.rs"),
                include_str!("analytics/draw.rs"),
                include_str!("answers.rs"),
                include_str!("categories.rs"),
                include_str!("chain.rs"),
                include_str!("chooser.rs"),
                include_str!("cover.rs"),
                include_str!("decide.rs"),
                include_str!("definition.rs"),
                include_str!("delegate.rs"),
                include_str!("filter.rs"),
                include_str!("form.rs"),
                include_str!("form/draw.rs"),
                include_str!("inbox.rs"),
                include_str!("inbox/draw.rs"),
                include_str!("lib.rs"),
                include_str!("lines.rs"),
                include_str!("linked.rs"),
                include_str!("materials.rs"),
                include_str!("paper.rs"),
                include_str!("paper/draw.rs"),
                include_str!("preview.rs"),
                include_str!("project.rs"),
                include_str!("request.rs"),
                include_str!("request/asks.rs"),
                include_str!("request/draw.rs"),
                include_str!("tone.rs"),
                include_str!("tools.rs"),
                include_str!("take.rs"),
                include_str!("templates.rs"),
                include_str!("route.rs"),
                include_str!("route/parts.rs"),
                include_str!("route/node.rs"),
                include_str!("route/limits.rs"),
                include_str!("policy.rs"),
                include_str!("one.rs"),
                include_str!("outline.rs"),
                include_str!("fields.rs"),
                include_str!("designer.rs"),
                include_str!("designer/draw.rs"),
                include_str!("designer/controls.rs"),
                include_str!("designer/begin.rs"),
            ],
            &["approvals."],
        );
    }

    /// The texts whose ids are put together from what the server names.
    #[test]
    fn built_ids_have_texts() {
        let texts: serde_json::Value =
            serde_json::from_str(include_str!("../texts/en.json")).unwrap();
        for (part, ids) in [
            ("subject", crate::filter::KINDS.as_slice()),
            ("status", &crate::filter::STATES),
            ("fieldType", &crate::fields::TYPES),
            ("target", &crate::route::TARGETS),
        ] {
            for id in ids {
                let id = format!("approvals.{part}.{id}");
                assert!(texts[&id].is_string(), "{id}");
            }
        }
    }
}
