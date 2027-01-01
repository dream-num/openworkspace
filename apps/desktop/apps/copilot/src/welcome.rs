//! What a new conversation begins with: a greeting, and what can be asked first, by what the person had open.

use crate::{
    composer::{Action, Composer},
    drawn::WIDTH,
    mode::Mode,
    office::{self, Offered},
    on_screen::{self, OnScreen},
    talk::Talk,
    who::Who,
};
use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement,
    Render, Role, SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use ows_client::Api;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Sides, Words, Workspace, beside,
    cut::cut,
    look::over,
    parts::{column, quiet, row, symbol},
    tip::Tip,
};
use serde::Deserialize;
use std::rc::Rc;

/// The apps that have a question of their own about how something is done there.
const WORKFLOWS: [&str; 29] = [
    "calendar",
    "contacts",
    "company",
    "meet",
    "chat",
    "groups",
    "tasks",
    "doc",
    "smartdoc",
    "slide",
    "base",
    "board",
    "pdf",
    "flows",
    "media",
    "approvals",
    "forms",
    "sites",
    "agent",
    "agents",
    "security",
    "settings",
    "my-learning",
    "connect",
    "connections",
    "notifications",
    "requests",
    "drive",
    "sheet",
];
/// The files that the workspace can say the content of in short.
const SUMMED_UP: [&str; 7] = ["base", "board", "slide", "doc", "smartdoc", "sheet", "pdf"];
/// What is written into a document, and not into the conversation.
const INLINE: &str = "inlineDocumentSummary";
type Asks = Vec<(&'static str, Option<Action>)>;

/// The page's `suggestionsFor`, for what this client can say of a place. An editor does not tell it what is selected:
/// what needs the selected cells, passage or slide is not offered.
fn suggested(about: Option<&OnScreen>) -> Asks {
    let Some(about) = about else {
        return vec![];
    };
    let summary = || {
        let sums_up = about
            .kind
            .as_deref()
            .is_some_and(|it| SUMMED_UP.contains(&it));
        sums_up.then_some(Action::Starter("summarizeFile"))
    };
    match about.context.provider_id.as_str() {
        "projects.project" => vec![
            ("summarizeProject", None),
            ("projectChanges", None),
            ("projectRisks", None),
            ("projectReview", None),
        ],
        "chat.unread" => chat(&["summarizeUnreadChat"]),
        "chat.conversation" => {
            let mut asks = chat(&["summarizeChat", "summarizeChatWithDocuments"]);
            if about.edits {
                asks.extend(chat(&["draftChatReply"]));
            }
            asks
        }
        "mail.thread" => {
            let mail = |id: &'static str| (id, Some(Action::Mail(id)));
            let reply = about.edits.then(|| mail("draftReply"));
            [mail("summarizeConversation")]
                .into_iter()
                .chain(reply)
                .collect()
        }
        // The summary goes to the top of the document, or takes the place of the one that is there.
        "office.doc" | "office.smartdoc" if about.edits => vec![
            (INLINE, Some(Action::Doc(INLINE))),
            ("summarizeFile", summary()),
            ("whatCanYouDo", Some(Action::Starter("whatCanYouDo"))),
        ],
        "office.sheet" if about.edits => vec![("summarizeSheet", None), ("totalRow", None)],
        "office.sheet" => vec![("summarizeSheet", None)],
        _ => vec![("summarizeFile", summary())],
    }
}
fn chat(asks: &[&'static str]) -> Asks {
    asks.iter()
        .map(|id| (*id, Some(Action::Chat(id))))
        .collect()
}
/// The page's `appSuggestions`: what can be asked of an app where nothing in it is open.
fn of_app(app: Option<&str>) -> Asks {
    let asks: &[&'static str] = match app {
        Some("workbench" | "copilot") => &["priorities", "recentFiles", "whatCanYouDo"],
        Some("projects") => &["planProject", "projectOverview", "appHelp"],
        Some("drive") => &["recentFiles", "appHelp", "appWorkflow"],
        Some("sheet") => &["newSheet", "appHelp", "appWorkflow"],
        Some("tasks") => &["openTasks", "appHelp", "appWorkflow"],
        Some("calendar") => &["todayEvents", "appHelp", "appWorkflow"],
        Some("approvals") => &["waitingApprovals", "appHelp", "appWorkflow"],
        Some(_) => &["appHelp", "appWorkflow"],
        None => &["whatCanYouDo"],
    };
    // To make something is no question about the app: any model may be asked for it.
    let ask = |id: &&'static str| (*id, (*id != "newSheet").then_some(Action::Starter(id)));
    asks.iter().map(ask).collect()
}

/// The parts of Copilot that work with the place the person comes from, each with its icon and its name.
fn parts(composer: &Composer, cx: &App) -> Vec<(Route, &'static str, &'static str)> {
    let Some((left, seen)) = &composer.before else {
        return vec![];
    };
    let of_pdf = |seen: &OnScreen| seen.context.provider_id == "drive.pdf";
    let path: Vec<_> = left.path.iter().map(String::as_str).collect();
    let organize = Route::of(["copilot", "organize"]);
    let to = match path[..] {
        ["folder", id] => (organize.with("folder", id), "drive_file_move", ORGANIZE),
        ["drive"] | ["files"] => (organize, "drive_file_move", ORGANIZE),
        ["mail", mailbox, ..] if mailbox.contains('@') => {
            let to = Route::of(["copilot", "mailbox", mailbox]);
            (to, "mail", "copilot.mail.history")
        }
        _ => match (on_screen::file_of(left), seen.as_ref().is_some_and(of_pdf)) {
            (Some(id), true) => {
                let to = Route::of(["copilot", "pdf", id]);
                (to, "picture_as_pdf", "copilot.drivePdf.askStart")
            }
            _ => return vec![],
        },
    };
    // Mail's own questions about the mailbox stand under the conversation then.
    let mailbox = to.0.part(1) == Some("mailbox");
    if mailbox
        && composer
            .of_app(cx)
            .is_some_and(|offers| offers.tool.is_some())
    {
        return vec![];
    }
    vec![to]
}
const ORGANIZE: &str = "copilot.driveOrganize.start";

/// What the workspace says of a capability: whether it is ready, and why not.
#[derive(Deserialize)]
struct Known {
    id: String,
    availability: Availability,
}
#[derive(Deserialize)]
struct Availability {
    state: String,
    reason: Option<String>,
}

pub struct Welcome {
    talk: Entity<Talk>,
    who: Entity<Who>,
    examples: Option<Vec<ows_api::copilot::session_list::Session>>,
    /// The file that work is offered for, and what the workspace says of what that needs.
    works: Option<(String, Vec<Known>)>,
}

/// Something to begin with: its icon, what it says, a word on it, and what it does.
struct Start {
    /// What a tour calls it.
    name: SharedString,
    icon: Option<&'static str>,
    words: SharedString,
    lead: SharedString,
    press: Rc<Press>,
}
type Press = dyn Fn(&mut Window, &mut App);

/// Something that can be said without writing it: a suggestion, a reply. `said` is what a screen reader says of it.
pub fn begin(id: impl Into<ElementId>, said: SharedString, cx: &App) -> Stateful<Div> {
    let hover = cx.paint().card_hover;
    resting(id, said, cx).hover(move |start| start.bg(hover))
}
/// The same without what it does under the pointer.
fn resting(id: impl Into<ElementId>, said: SharedString, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(said)
        .tab_index(0)
        .relative()
        .min_h(px(32.))
        .max_w_full()
        .px(px(14.))
        .gap(px(8.))
        .bg(paint.card)
        .border_1()
        .border_color(paint.soft_line())
        .rounded(px(16.))
        .cursor_pointer()
        .focus_visible(|start| start.border_color(paint.focus_ring))
}

impl Welcome {
    pub fn new(talk: &Entity<Talk>, cx: &mut Context<Self>) -> Self {
        cx.observe(talk, |_, _, cx| cx.notify()).detach();
        let composer = talk.read(cx).composer.clone();
        cx.observe(&composer, |this, _, cx| {
            this.ask_works(cx);
            cx.notify();
        })
        .detach();
        let who = Who::here(cx);
        cx.observe(&who, |_, _, cx| cx.notify()).detach();
        let mut welcome = Self {
            talk: talk.clone(),
            who,
            examples: None,
            works: None,
        };
        if Workspace::of(cx).api.is_offline() {
            use ows_api::copilot::{SessionList, SessionListInput};
            welcome.examples = Some(vec![]);
            cx.read::<SessionList>("", SessionListInput::default(), |this, answer, cx| {
                this.examples = Some(answer.unwrap_or_default());
                cx.notify();
            });
        }
        welcome.ask_works(cx);
        welcome
    }

    /// The work that is done with an open file, and the file.
    fn offered(&self, cx: &App) -> Option<(String, Vec<Offered>)> {
        let seen = self.talk.read(cx).composer.read(cx).seen()?;
        let offered = office::offered(seen);
        let file = seen.context.resources.first()?.id.clone();
        (!offered.is_empty()).then_some((file, offered))
    }
    /// Asks once for each file whether its work can be done. Until that is known it is not offered.
    fn ask_works(&mut self, cx: &mut Context<Self>) {
        let offered = self.offered(cx);
        let of = offered.as_ref().map(|(file, _)| file);
        if self.works.as_ref().map(|(file, _)| file) == of {
            return;
        }
        self.works = offered.as_ref().map(|(file, _)| (file.clone(), vec![]));
        let Some((file, offered)) = offered else {
            return;
        };
        let mut needs: Vec<_> = offered.iter().map(|one| one.needs).collect();
        needs.dedup();
        let path = format!(
            "/workspace-api/capabilities?availability={}",
            needs.join(",")
        );
        let ask = move |api: Api| api.get::<Vec<Known>>(&path);
        cx.work(ask, move |this, known, cx| {
            if let Some((_, works)) = this.works.as_mut().filter(|(of, _)| *of == file) {
                *works = known.unwrap_or_default();
                cx.notify();
            }
        });
    }
    /// The work with the file that was open, each with whether it can be done, and why some of it cannot.
    fn work(&self, cx: &App) -> (Vec<(Start, bool)>, Vec<SharedString>) {
        let (Some((file, offered)), Some((_, known))) = (self.offered(cx), &self.works) else {
            return (vec![], vec![]);
        };
        let mut reasons: Vec<SharedString> = vec![];
        let mut starts = vec![];
        for one in offered {
            let Some(known) = known.iter().find(|known| known.id == one.needs) else {
                continue;
            };
            let why = match known.availability.state.as_str() {
                "ready" => one.blocked.map(|why| cx.text(&why)),
                _ => {
                    let why = known.availability.reason.clone();
                    Some(why.map_or_else(|| cx.text(one.missing), Into::into))
                }
            };
            let off = why.is_some();
            reasons.extend(why.filter(|why| !reasons.contains(why)));
            let to = Route::of(["copilot", one.part, &file]);
            let go = move |window: &mut Window, cx: &mut App| beside::ask(to.clone(), window, cx);
            let start = Start {
                name: one.part.into(),
                icon: None,
                words: cx.text(one.words),
                lead: SharedString::default(),
                press: Rc::new(go),
            };
            starts.push((start, off));
        }
        (starts, reasons)
    }

    /// The app that the person looks at, with its name. On its own page the assistant is that app.
    fn app(&self, cx: &App) -> (Option<&'static str>, Option<SharedString>) {
        let composer = self.talk.read(cx).composer.read(cx);
        let Some(now) = &composer.beside else {
            return (Some("copilot"), None);
        };
        let file = composer.seen().and_then(|seen| seen.kind.as_deref());
        if let Some(kind) = SUMMED_UP.iter().find(|kind| Some(**kind) == file) {
            return (Some(kind), Some(cx.text(&format!("copilot.editor.{kind}"))));
        }
        match now.read(cx).app {
            Some((id, name)) => (Some(id), Some(cx.text(name))),
            None => (None, None),
        }
    }

    /// What is said under the greeting. The page's is `welcome()` in `Conversation.tsx`.
    fn lead(&self, cx: &App) -> SharedString {
        let talk = self.talk.read(cx);
        let composer = talk.composer.read(cx);
        let project = |seen: &OnScreen| seen.context.provider_id == "projects.project";
        if talk.mode != Mode::Open {
            return cx.text("copilot.howCanIHelp");
        }
        if composer.beside.is_some() && composer.seen().is_some_and(project) {
            return cx.text("copilot.help.project");
        }
        let starters = composer.of_app(cx).and_then(|offers| offers.starters);
        if let Some(intro) = starters.and_then(|starters| starters.intro) {
            return intro;
        }
        match self.app(cx) {
            (Some("workbench" | "copilot"), _) => cx.text("copilot.help.workspace"),
            (_, Some(name)) => cx.text_with("copilot.help.app", &[("app", (&*name).into())]),
            _ => cx.text("copilot.howCanIHelp"),
        }
    }

    fn ask(&self, id: &str, about: Option<OnScreen>, action: Option<Action>, cx: &App) -> Start {
        let (app, name) = self.app(cx);
        let name = name.unwrap_or_default();
        let own = app.filter(|app| WORKFLOWS.contains(app));
        let in_thread = |about: &OnScreen| {
            about
                .conversation()
                .is_some_and(|(_, thread)| thread.is_some())
        };
        let words = match own {
            Some(app) if id == "appWorkflow" => cx.text(&format!("copilot.workflow.{app}")),
            _ if id == "summarizeChat" && about.as_ref().is_some_and(in_thread) => {
                cx.text("copilot.suggest.summarizeThread")
            }
            _ => cx.text_with(
                &format!("copilot.suggest.{id}"),
                &[("app", (&*name).into())],
            ),
        };
        let (talk, said) = (self.talk.clone(), words.to_string());
        let ask = move |window: &mut Window, cx: &mut App| {
            talk.update(cx, |talk, cx| match (&about, action) {
                (Some(about), Some(Action::Doc(INLINE))) => {
                    talk.suggest_summary(said.clone(), about.clone(), window, cx);
                }
                _ => talk.suggest(said.clone(), about.clone(), action, window, cx),
            });
        };
        Start {
            name: SharedString::from(id),
            icon: None,
            words,
            lead: SharedString::default(),
            press: Rc::new(ask),
        }
    }

    /// What can be asked first, and what the parts of Copilot do with the place the person comes from.
    fn starts(&self, cx: &App) -> Vec<Start> {
        if let Some(examples) = &self.examples {
            // Each example reopens a guided conversation with fresh local data.
            return examples
                .iter()
                .take(3)
                .map(|session| {
                    let id = session.id.clone();
                    let talk = self.talk.clone();
                    Start {
                        name: id.clone().into(),
                        words: session.title.clone().into(),
                        icon: None,
                        lead: SharedString::default(),
                        press: Rc::new(move |window, cx| {
                            talk.update(cx, |talk, cx| talk.show(Some(id.clone()), window, cx));
                        }),
                    }
                })
                .collect();
        }
        let composer = self.talk.read(cx).composer.read(cx);
        let seen = composer.seen().cloned();
        let starters = composer.of_app(cx).and_then(|offers| offers.starters);
        let own = starters.map_or(vec![], |starters| starters.actions);
        let about = suggested(seen.as_ref());
        // What can be asked of the app is not about what was open.
        let (about, seen) = match about.is_empty() && own.is_empty() {
            true => (of_app(self.app(cx).0), None),
            false => (about, seen),
        };
        // What nobody would answer now is not offered. Over the field it says why.
        let (alone, barred) = (composer.is_program_alone(cx), composer.is_barred(cx));
        let mut starts: Vec<_> = (about.into_iter())
            .filter(|(_, action)| match action {
                Some(_) => !alone,
                None => !barred,
            })
            .map(|(id, action)| self.ask(id, seen.clone(), action, cx))
            .collect();
        // What the app does itself, with what it has selected.
        starts.extend(own.into_iter().map(|one| Start {
            name: one.name.into(),
            icon: None,
            words: one.label,
            lead: SharedString::default(),
            press: one.run,
        }));
        starts.extend(parts(composer, cx).into_iter().map(|(to, icon, name)| {
            let part = SharedString::from(to.part(1).unwrap_or_default());
            // Beside the place it stays beside it.
            let go = move |window: &mut Window, cx: &mut App| beside::ask(to.clone(), window, cx);
            Start {
                name: part,
                icon: Some(icon),
                words: cx.text(name),
                lead: SharedString::default(),
                press: Rc::new(go),
            }
        }));
        starts
    }

    /// A skill is named in the field, for the person to say what it is used on.
    fn skills(&self, cx: &App) -> Vec<Start> {
        let talk = self.talk.read(cx);
        let skills = talk.composer.read(cx).skills().iter().take(2);
        let skills = skills.map(|skill| {
            let (talk, said) = (self.talk.clone(), format!("@{} ", skill.name));
            let write = move |window: &mut Window, cx: &mut App| {
                let composer = talk.read(cx).composer.clone();
                composer.update(cx, |one, cx| one.write(&said, window, cx));
            };
            Start {
                name: (&skill.name).into(),
                icon: Some("menu_book"),
                words: (&skill.name).into(),
                lead: (&skill.description).into(),
                press: Rc::new(write),
            }
        });
        skills.collect()
    }
}

fn greeting(cx: &App) -> SharedString {
    let name = Workspace::of(cx).me.user.name.clone();
    let first = name.split_whitespace().next().unwrap_or(&name).to_owned();
    cx.text_with("copilot.greeting", &[("name", first.into())])
}

/// Who one talks with, and the first words.
fn hello(
    face: AnyElement,
    whose: Option<SharedString>,
    (title, lead): (SharedString, SharedString),
    beside: bool,
    cx: &App,
) -> Div {
    let (size, line, weight, gap) = match beside {
        true => (22., 28., MEDIUM, 4.),
        false => (28., 36., FontWeight::NORMAL, 6.),
    };
    column()
        .items_center()
        .text_center()
        .child(face)
        .children(whose.map(|whose| {
            div()
                .pt(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(MEDIUM)
                .text_color(cx.paint().on_surface_variant)
                .says(whose)
        }))
        .child(
            div()
                .pt(px(10.))
                .text_size(px(size))
                .line_height(px(line))
                .font_weight(weight)
                .says(title),
        )
        .child(
            div()
                .pt(px(gap))
                .line_height(px(20.))
                .text_color(cx.paint().on_surface_variant)
                .says(lead),
        )
}

/// What the conversation with one's own agent begins with, before either said anything.
pub struct Hello {
    who: Entity<Who>,
}
impl Hello {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let who = Who::here(cx);
        cx.observe(&who, |_, _, cx| cx.notify()).detach();
        Self { who }
    }
}
impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let face = self.who.read(cx).face("idle", 56., cx);
        hello(
            face,
            None,
            (greeting(cx), cx.text("copilot.howCanIHelp")),
            false,
            cx,
        )
        .relative()
        .named("hello")
    }
}

/// One of the things to begin with, as a button.
fn draw(start: Start, off: bool, id: SharedString, cx: &App) -> Stateful<Div> {
    let press = start.press;
    resting(id, start.words.clone(), cx)
        .when(off, |start| start.opacity(0.48).cursor_default())
        .children(start.icon.map(|icon| {
            symbol(icon)
                .size(px(16.))
                .flex_none()
                .text_color(cx.paint().primary)
        }))
        .child(div().min_w_0().says(start.words))
        .when(!off, |start| {
            start.on_click(move |_, window, cx| press(window, cx))
        })
}
/// The skills that are on, under a line that says so. Each has its sign and tells what it does under the pointer.
fn skilled(skills: Vec<Start>, cx: &App) -> Div {
    let paint = cx.paint();
    let one = |start: Start| {
        let name = SharedString::from(format!("suggest {}", start.name));
        let (press, lead) = (start.press, start.lead);
        row()
            .id(name.clone())
            .role(Role::Button)
            .aria_label(start.words.clone())
            .tab_index(0)
            .relative()
            .min_h(px(28.))
            .max_w_full()
            .px(px(11.))
            .gap(px(4.))
            .border_1()
            .border_color(paint.primary.opacity(0.28))
            .rounded_full()
            .bg(over(paint.primary_container, 0.45, paint.surface))
            .cursor_pointer()
            .focus_visible(|start| start.border_color(paint.focus_ring))
            .hover(|start| start.bg(over(paint.primary_container, 0.75, paint.surface)))
            .text_size(px(12.))
            .text_color(paint.primary)
            .font_weight(MEDIUM)
            .children(
                start
                    .icon
                    .map(|icon| symbol(icon).size(px(14.)).flex_none()),
            )
            .child(div().min_w_0().child(cut(start.words)))
            .when(!lead.is_empty(), |start| start.tip(lead))
            .on_click(move |_, window, cx| press(window, cx))
            .named(name)
    };
    let label = div()
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .text_color(paint.on_surface_variant)
        .says(cx.text("copilot.skills.starterLabel"));
    let row = row()
        .w_full()
        .flex_wrap()
        .justify_center()
        .gap(px(6.))
        .children(skills.into_iter().map(one));
    let group = column().w_full().items_center().gap(px(8.));
    group.child(label).child(row)
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let talk = self.talk.read(cx);
        let beside = talk.beside;
        let paint = cx.paint();
        // The panel says whose it is, as the page does. On its own page the name stands over the list at the side.
        let agent = self.who.read(cx).agent.as_ref().filter(|_| beside);
        let whose = agent.map(|agent| crate::profile::whose(agent, cx));
        let face = self.who.read(cx).glad_face(48., cx);
        let (title, lead) = (greeting(cx), self.lead(cx));
        let one = |(start, off): (Start, bool)| {
            let name = SharedString::from(format!("suggest {}", start.name));
            let start = draw(start, off, name.clone(), cx);
            // One under the other they are as wide as the field under them.
            let line = |share| over(paint.outline_variant, share, paint.surface);
            let start = match beside {
                true => start
                    .w_full()
                    .py(px(9.))
                    .rounded(px(12.))
                    .bg(paint.surface)
                    .border_color(line(0.85)),
                false => start
                    .px(px(18.))
                    .py(px(10.))
                    .rounded_full()
                    .bg(paint.surface_container_low)
                    .border_color(line(0.75)),
            };
            let hover = match beside {
                true => paint.surface_container_low,
                false => paint.surface_container,
            };
            let start = start.when(!off, |start| {
                start.hover(|start| start.bg(hover).border_color(paint.outline))
            });
            let start = start
                .min_h(px(42.))
                .line_height(px(20.))
                .font_weight(MEDIUM);
            start.named(name)
        };
        let group = |starts: Vec<(Start, bool)>| {
            let group = match beside {
                true => column().gap(px(8.)),
                false => row().flex_wrap().justify_center().gap(px(10.)),
            };
            group.w_full().children(starts.into_iter().map(one))
        };
        let (works, reasons) = self.work(cx);
        // Why something cannot be done is said once, under what it is about.
        let reasons = reasons.into_iter().map(|why| {
            let why = quiet(why, cx).text_size(px(12.)).line_height(px(16.));
            why.when(!beside, |why| why.text_center())
        });
        let works = (!works.is_empty()).then(|| {
            column()
                .w_full()
                .gap(px(8.))
                .child(group(works))
                .children(reasons)
        });
        let starts = self.starts(cx).into_iter().map(|start| (start, false));
        let starts = column()
            .w_full()
            .gap(px(if beside { 8. } else { 10. }))
            .children(works)
            .child(group(starts.collect()));
        let skills = self.skills(cx);
        let skills = (!skills.is_empty()).then(|| skilled(skills, cx));
        let starts = column()
            .w_full()
            .gap(px(16.))
            .child(starts)
            .children(skills);
        let begins = column()
            .relative()
            .w_full()
            .when(!beside, |begins| begins.max_w(px(WIDTH)))
            .gap(px(if beside { 20. } else { 24. }))
            .child(hello(face, whose, (title, lead), beside, cx))
            .child(starts)
            .named("welcome");
        // In the panel the first words stand at the top, as the page has them, and what can be asked right under them.
        column()
            .w_full()
            .items_center()
            .px(px(if beside { 16. } else { 20. }))
            .when(beside, |page| page.pt(px(36.)).pb(px(12.)))
            .child(begins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_asked_follows_what_was_open() {
        let of = |provider: &str, kind: Option<&str>, edits| {
            let mut seen = OnScreen {
                name: Ok("A".into()),
                part: None,
                kind: kind.map(str::to_owned),
                edits,
                protected: false,
                context: Default::default(),
            };
            seen.context.provider_id = provider.into();
            suggested(Some(&seen))
        };
        let names = |asks: Asks| asks.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        assert!(suggested(None).is_empty());
        let sheet = of("office.sheet", Some("sheet"), true);
        assert_eq!(names(sheet), ["summarizeSheet", "totalRow"]);
        // Whoever may only read is not offered a change.
        let sheet = of("office.sheet", Some("sheet"), false);
        assert_eq!(names(sheet), ["summarizeSheet"]);
        let sums_up = Some(Action::Starter("summarizeFile"));
        let pdf = of("drive.pdf", Some("pdf"), false);
        assert_eq!(pdf, [("summarizeFile", sums_up)]);
        let kept = of("drive.file", Some("file"), false);
        assert_eq!(kept, [("summarizeFile", None)]);
        let mail = of("mail.thread", None, true);
        assert_eq!(mail[1].1, Some(Action::Mail("draftReply")));
        // Whoever may not answer is not offered a reply.
        assert_eq!(
            names(of("mail.thread", None, false)),
            ["summarizeConversation"]
        );
        assert_eq!(of("chat.conversation", None, true).len(), 3);
        assert_eq!(of("chat.conversation", None, false).len(), 2);
        let unread = Some(Action::Chat("summarizeUnreadChat"));
        assert_eq!(
            of("chat.unread", None, true),
            [("summarizeUnreadChat", unread)]
        );
        let doc = of("office.doc", Some("doc"), true);
        assert_eq!(names(doc), [INLINE, "summarizeFile", "whatCanYouDo"]);
        assert_eq!(
            names(of("office.doc", Some("doc"), false)),
            ["summarizeFile"]
        );
        // Which slide is meant is not known here.
        assert_eq!(
            names(of("office.slide", Some("slide"), true)),
            ["summarizeFile"]
        );
    }
    #[test]
    fn an_app_has_questions_of_its_own() {
        let names = |app| {
            of_app(app)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(Some("tasks")),
            ["openTasks", "appHelp", "appWorkflow"]
        );
        assert_eq!(names(Some("contacts")), ["appHelp", "appWorkflow"]);
        assert_eq!(names(Some("sheet")), ["newSheet", "appHelp", "appWorkflow"]);
        assert_eq!(of_app(Some("sheet"))[0].1, None);
        assert_eq!(names(Some("copilot"))[0], "priorities");
        assert_eq!(names(None), ["whatCanYouDo"]);
    }
    #[test]
    fn every_app_with_a_question_has_its_words() {
        crate::texts();
        let words = include_str!(concat!(env!("OUT_DIR"), "/en.json"));
        for app in WORKFLOWS {
            assert!(
                words.contains(&format!("copilot.workflow.{app}\"")),
                "{app}"
            );
        }
    }
}
