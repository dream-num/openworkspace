//! The help centre: what the workspace's parts are for, and lists of first steps that a person ticks off. The page's is
//! `help/HelpCentre.tsx` of `platform/client-core`, whose words `build.rs` takes. Where a step is Admin's, it opens in
//! the browser.

mod quick;

use crate::feedback;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Pixels, Point, Render, Role, ScrollHandle,
    SharedString, Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    checkbox::Checkbox,
    input::{InputEvent, InputState},
};
use ows_ui::{
    Entry, Named, Paints, Route, Words, Workspace, open,
    parts::{
        Pressed, Worded, card, column, heading, main_head, measured, quiet, row, small_button,
        small_input, symbol,
    },
    pieces,
    texts::Given,
    written::seeks,
};
use std::{collections::BTreeSet, rc::Rc};

/// What the person ticked off, among what they keep on this computer: the page keeps it in its browser.
const DONE: &str = "help/done";
/// The least a card is wide, as on the page.
const CARD: f32 = 310.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Audience {
    All,
    Member,
    Admin,
}
impl Audience {
    const EVERY: [Self; 3] = [Self::All, Self::Member, Self::Admin];
    fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Member => "member",
            Self::Admin => "admin",
        }
    }
    /// Whether something for `whom` is shown while this is chosen.
    fn takes(self, whom: Self) -> bool {
        self == Self::All || whom == Self::All || self == whom
    }
}

/// One of the parts of the workspace that the page explains.
struct Concept {
    id: &'static str,
    whom: Audience,
    icon: &'static str,
    leads: &'static [&'static str],
}
const CONCEPTS: [Concept; 6] = [
    Concept {
        id: "projects",
        whom: Audience::All,
        icon: "explore",
        leads: &["projects"],
    },
    Concept {
        id: "secretary",
        whom: Audience::Member,
        icon: "app-agent",
        leads: &["copilot"],
    },
    Concept {
        id: "pendingChanges",
        whom: Audience::All,
        icon: "admin_panel_settings",
        leads: &["approvals"],
    },
    Concept {
        id: "attention",
        whom: Audience::Member,
        icon: "notifications",
        leads: &["notifications", "settings"],
    },
    Concept {
        id: "flows",
        whom: Audience::All,
        icon: "flowchart",
        leads: &["flows"],
    },
    Concept {
        id: "featureSuites",
        whom: Audience::Admin,
        icon: "tune",
        leads: &["admin", "p", "workspace.featureSuites"],
    },
];

/// The steps of a list, and where each leads. The one without a place tells the administrators something.
type Steps = [(&'static str, &'static [&'static str]); 5];
const MEMBER: Steps = [
    ("drive", &["files"]),
    ("attention", &["notifications", "settings"]),
    ("decision", &["projects"]),
    ("personalize", &["onboarding"]),
    ("feedback", &[]),
];
const ADMIN: Steps = [
    ("suites", &["admin", "p", "workspace.featureSuites"]),
    ("models", &["admin", "p", "models.ai"]),
    ("people", &["admin", "p", "organization.users"]),
    ("connections", &["admin", "p", "console.developers"]),
    ("trial", &["setup"]),
];

fn route(leads: &[&str]) -> Route {
    Route {
        path: leads.iter().map(|part| (*part).to_owned()).collect(),
        query: vec![],
    }
}

/// Whether what the person looks for stands in one of the texts.
fn found(looked: &str, texts: &[SharedString]) -> bool {
    let looked = looked.trim().to_lowercase();
    let texts: Vec<_> = texts.iter().map(|text| text.to_lowercase()).collect();
    texts.join(" ").contains(&looked)
}

pub struct Help {
    entries: Rc<Vec<Entry>>,
    query: Entity<InputState>,
    whom: Audience,
    /// Whether a model is there, without which the assistant is not.
    models: bool,
    /// What was ticked off, as `member:drive`.
    done: BTreeSet<String>,
    scroll: ScrollHandle,
    wide: Pixels,
    _heard: Subscription,
}

impl Help {
    pub fn new(
        entries: Rc<Vec<Entry>>,
        models: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(cx.text("shell.help.searchPlaceholder"))
        });
        let done = Workspace::of(cx).own(DONE).unwrap_or_default();
        Self {
            entries,
            _heard: cx.subscribe(&query, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            query,
            whom: Audience::All,
            models,
            done,
            scroll: ScrollHandle::new(),
            wide: px(0.),
        }
    }

    /// Goes to a part of the page, as `?tab=guides` names it.
    pub fn go(&mut self, route: Option<&Route>, cx: &mut Context<Self>) {
        match route.and_then(|route| route.get("tab")) {
            // The lists are the last of the three parts.
            Some("guides") => self.scroll.scroll_to_top_of_item(2),
            _ => self.scroll.set_offset(Point::default()),
        }
        cx.notify();
    }

    fn turn(&mut self, step: String, cx: &mut Context<Self>) {
        if !self.done.remove(&step) {
            self.done.insert(step);
        }
        Workspace::of(cx).keep_own(DONE, &self.done);
        cx.notify();
    }

    /// The sign of a place that opens in the browser.
    fn away(&self, leads: &[&str], cx: &App) -> Option<impl IntoElement + use<>> {
        let first = leads[0];
        let own = ["onboarding", "settings"].contains(&first);
        let mut entries = self.entries.iter();
        let here = own || entries.any(|entry| entry.routes.contains(&first));
        (!here).then(|| {
            symbol("open_in_new")
                .size(px(14.))
                .text_color(cx.paint().on_surface_variant)
        })
    }

    /// What a part of the page is about, over it.
    fn head(icon: &str, title: &str, lead: &str, cx: &App) -> Div {
        let title = row()
            .gap(px(8.))
            .child(symbol(icon).size(px(20.)))
            .child(heading(cx.text(title)).text_size(px(18.)));
        let lead = quiet(cx.text(lead), cx).text_size(px(13.));
        column().gap(px(4.)).child(title).child(lead)
    }

    fn hero(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let filters = Audience::EVERY.map(|whom| {
            let label = cx.text(&format!("shell.help.filter.{}", whom.id()));
            pieces::filter(whom.id(), label, self.whom == whom, cx)
                .named(format!("help-filter {}", whom.id()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.whom = whom;
                    cx.notify();
                }))
        });
        let icon = symbol("search").size(px(16.));
        let search = div().relative().w(px(420.)).max_w_full().child(
            small_input(seeks(&self.query, cx), cx)
                .cleanable(true)
                .prefix(icon.text_color(paint.on_surface_variant)),
        );
        let controls = row()
            .flex_wrap()
            .justify_between()
            .gap(px(12.))
            .child(search.named("help-search"))
            .child(
                row()
                    .id("help-filters")
                    .role(Role::Group)
                    .aria_label(cx.text("shell.help.filterLabel"))
                    .gap(px(6.))
                    .children(filters),
            );
        let note = (!self.models).then(|| {
            div()
                .relative()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(paint.surface_container)
                .text_size(px(13.))
                .child(cx.text("shell.help.modelFreeNote"))
                .named("help-no-model")
        });
        column()
            .gap(px(16.))
            .child(pieces::page_title(
                cx.text("shell.help.heroTitle"),
                Some(cx.text("shell.help.heroLead")),
                cx,
            ))
            .children(note)
            .child(controls)
    }

    fn concept(&self, concept: &Concept, cx: &App) -> Option<Stateful<Div>> {
        let Concept {
            id,
            whom,
            icon,
            leads,
        } = *concept;
        let say = |what: &str| cx.text(&format!("shell.help.concept.{id}.{what}"));
        let texts = ["title", "summary", "bullet.0", "bullet.1", "keywords"].map(say);
        if !self.whom.takes(whom) || !found(&self.query.read(cx).value(), &texts) {
            return None;
        }
        let paint = cx.paint();
        let [title, summary, first, second, _] = texts;
        let whom = match whom {
            Audience::All => "both",
            other => other.id(),
        };
        let badge = div()
            .px(px(8.))
            .py(px(2.))
            .rounded_full()
            .bg(paint.surface_container_highest)
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .child(cx.text(&format!("shell.help.audience.{whom}")));
        let mark = row()
            .justify_center()
            .size(px(36.))
            .rounded(px(10.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .child(symbol(icon).size(px(20.)));
        let bullet = |text: SharedString| {
            row()
                .items_start()
                .gap(px(8.))
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(paint.on_surface_variant)
                .child(div().flex_none().child("\u{2022}"))
                .child(div().flex_1().min_w_0().child(text))
        };
        // Without a model there is no assistant to open.
        let opens = id != "secretary" || (self.models && Workspace::of(cx).has("copilot"));
        let opens = opens.then(|| {
            row()
                .id("open")
                .role(Role::Link)
                .aria_label(say("action"))
                .relative()
                .gap(px(4.))
                .rounded(px(4.))
                .pressed(paint.focus_ring)
                .text_size(px(13.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.primary)
                .hover(|link| link.underline())
                .child(say("action"))
                .children(self.away(leads, cx))
                .named(format!("help-open {id}"))
                .on_click(move |_, window, cx| open(route(leads), window, cx))
        });
        let words = column()
            .flex_1()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(div().text_size(px(13.)).line_height(px(20.)).child(summary))
            .child(bullet(first))
            .child(bullet(second));
        let shown = card(cx)
            .id(id)
            .relative()
            .min_w_0()
            .p(px(16.))
            .gap(px(12.))
            .child(row().justify_between().child(mark).child(badge))
            .child(words)
            .children(opens.map(|link| row().child(link)));
        Some(shown)
    }

    fn concepts(&self, columns: u16, cx: &App) -> Div {
        let shown: Vec<_> = CONCEPTS
            .iter()
            .filter_map(|one| self.concept(one, cx))
            .collect();
        let head = Self::head(
            "menu_book",
            "shell.help.conceptsHeading",
            "shell.help.conceptsLead",
            cx,
        );
        let body: AnyElement = if shown.is_empty() {
            let query = self.query.read(cx).value();
            let query = [("query", Given::from(query.trim()))];
            div()
                .relative()
                .py(px(32.))
                .text_center()
                .text_color(cx.paint().on_surface_variant)
                .child(cx.text_with("shell.help.noResults", &query))
                .named("help-none")
                .into_any_element()
        } else {
            let cards = div().grid().grid_cols(columns).gap(px(16.));
            cards.children(shown).into_any_element()
        };
        column().gap(px(14.)).child(head).child(body)
    }

    /// One of the lists that are ticked off.
    fn guide(&self, whom: Audience, steps: &Steps, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let list = whom.id();
        let key = |step: &str| format!("{list}:{step}");
        let done = steps
            .iter()
            .filter(|(id, _)| self.done.contains(&key(id)))
            .count();
        let count = [("done", done.into()), ("total", steps.len().into())];
        let count = cx.text_with("shell.help.progress", &count);
        let say = |what: &str| cx.text(&format!("shell.help.{list}Guide.{what}"));
        let head = row()
            .items_start()
            .gap(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .child(say("title")),
                    )
                    .child(quiet(say("lead"), cx).text_size(px(13.))),
            )
            .child(
                quiet(count, cx)
                    .relative()
                    .flex_none()
                    .named(format!("help-progress {list}")),
            );
        let lines = steps.iter().map(|(id, leads)| {
            let key = key(id);
            let is_done = self.done.contains(&key);
            let title = say(&format!("step.{id}.title"));
            let turned = cx.listener(move |this, _: &bool, _, cx| this.turn(key.clone(), cx));
            let tick = Checkbox::new(SharedString::from(format!("{list}-{id}")))
                .checked(is_done)
                .accessibility_label(title.clone())
                .on_click(turned);
            let words = column()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .font_weight(ows_ui::MEDIUM)
                        .when(is_done, |title| title.text_color(paint.on_surface_variant))
                        .child(title.clone()),
                )
                .child(quiet(say(&format!("step.{id}.desc")), cx));
            let leads = *leads;
            let opens = small_button(SharedString::from(format!("open-{list}-{id}")))
                .worded(cx.text("shell.help.open"))
                .accessibility_label(format!("{}: {title}", cx.text("shell.help.open")))
                .children((!leads.is_empty()).then(|| self.away(leads, cx)).flatten())
                .on_click(move |_, window, cx| match leads {
                    [] => feedback::ask(window, cx),
                    leads => open(route(leads), window, cx),
                });
            row()
                .items_start()
                .py(px(10.))
                .gap(px(10.))
                .border_t_1()
                .border_color(paint.divider_soft)
                .child(
                    div()
                        .relative()
                        .pt(px(2.))
                        .child(tick)
                        .named(format!("help-tick {list}:{id}")),
                )
                .child(words)
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .child(opens)
                        .named(format!("help-step {list}:{id}")),
                )
        });
        card(cx)
            .relative()
            .min_w_0()
            .p(px(16.))
            .gap(px(12.))
            .child(head)
            .child(column().children(lines))
    }

    fn guides(&self, columns: u16, cx: &mut Context<Self>) -> Div {
        let head = Self::head(
            "checklist",
            "shell.help.guidesHeading",
            "shell.help.guidesLead",
            cx,
        );
        let administers = Workspace::of(cx).me.administers();
        let mut lists = vec![];
        if self.whom != Audience::Admin {
            lists.push(self.guide(Audience::Member, &MEMBER, cx));
        }
        if administers && self.whom != Audience::Member {
            lists.push(self.guide(Audience::Admin, &ADMIN, cx));
        }
        let beside = columns.min(lists.len().max(1) as u16);
        let lists = div()
            .grid()
            .grid_cols(beside)
            .items_start()
            .gap(px(16.))
            .children(lists);
        column().gap(px(14.)).child(head).child(lists)
    }
}

impl Render for Help {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let columns = ((f32::from(self.wide) + 16.) / (CARD + 16.)).floor();
        let columns = columns.clamp(1., 3.) as u16;
        let wide = measured(
            |this: &mut Self, room, cx| {
                if this.wide != room.width {
                    this.wide = room.width;
                    cx.notify();
                }
            },
            cx,
        );
        let tell = small_button("feedback")
            .icon(symbol("add_comment").size(px(16.)))
            .worded(cx.text("shell.feedback"))
            .on_click(|_, window, cx| feedback::ask(window, cx));
        let part = || div().w_full().max_w(px(1072.)).mx_auto();
        let hero = part().relative().child(wide).child(self.hero(cx));
        let concepts = part().child(self.concepts(columns, cx));
        let guides = part().child(self.guides(columns.min(2), cx));
        column()
            .size_full()
            .bg(paint.content)
            .child(
                main_head(cx)
                    .bg(paint.surface)
                    .justify_between()
                    .child(heading(cx.text("shell.help")))
                    .child(
                        row()
                            .gap(px(8.))
                            .children(quick::opener(cx))
                            .child(div().relative().child(tell).named("help-feedback")),
                    ),
            )
            .child(
                div()
                    .id("help")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(24.))
                    .py(px(24.))
                    .gap(px(28.))
                    .child(hero.flex_none())
                    .child(concepts.flex_none())
                    .child(guides.flex_none()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_ui::texts::Language;

    #[test]
    fn everything_the_page_explains_has_its_words() {
        crate::init();
        for language in Language::ALL {
            for Concept { id, .. } in CONCEPTS {
                for what in [
                    "title", "summary", "bullet.0", "bullet.1", "keywords", "action",
                ] {
                    let id = format!("shell.help.concept.{id}.{what}");
                    assert!(language.has(&id), "{id}");
                }
            }
            for (list, steps) in [("member", MEMBER), ("admin", ADMIN)] {
                for (id, _) in steps {
                    for what in ["title", "desc"] {
                        let id = format!("shell.help.{list}Guide.step.{id}.{what}");
                        assert!(language.has(&id), "{id}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_word_is_looked_for_everywhere() {
        let texts = ["Flows", "Connect CRM"].map(SharedString::from);
        assert!(found("", &texts) && found(" crm ", &texts) && found("FLOWS", &texts));
        assert!(!found("mail", &texts));
    }

    #[test]
    fn a_choice_shows_what_is_for_everyone_too() {
        use Audience::{Admin, All, Member};
        assert!(All.takes(Admin) && Member.takes(All) && Admin.takes(Admin));
        assert!(!Member.takes(Admin) && !Admin.takes(Member));
    }
}
