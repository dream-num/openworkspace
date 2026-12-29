//! What somebody said, added to a project: a message of a chat, a comment in a file, a paragraph of a mail. The apps
//! that show these offer it, and the project shows what was added under its communication. What disappears by itself,
//! as a message that expires, is not to be offered: a project keeps what it was given. A task is added in the same way,
//! and stands among the project's work: the project links to it, and it stays where it is.

use crate::{
    look::Paints,
    parts::{
        Ask, Named, Worded, chip, column, failed, menu_choice, quiet, row, small_button,
        toast_problem, toast_with, waiting,
    },
    passage::{FILE, Passage, Resource},
    pick::choice_button,
    route::Route,
    schedule::{Who, scheduled, target},
    sides::Sides,
    when::When,
    workspace::{Calls, Loaded, Words, Workspace, open},
};
use gpui::{
    AnyElement, App, AppContext, Context, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants, menu::DropdownMenu};
use ows_api::{
    Capability, Value,
    projects::{
        IdentityMe, IdentityMeInput, IdentityMeOutput, ProjectBind,
        identity_me::{ActiveGoal, BindingTarget},
    },
};
use ows_client::Api;
use serde_json::{Map, json};

/// As much of a text as a project keeps.
const LONGEST: usize = 4000;
/// What a task is to a project that links to it.
const TASK: &str = "todos.item";

/// The capability with a value as what it takes: where something was said goes back as it came.
struct Bind;
impl Capability for Bind {
    const ID: &'static str = <ProjectBind as Capability>::ID;
    type Input = Value;
    type Output = Value;
}

/// Asks whether this person has a project that takes something, since a menu offers it only then.
pub fn ask_collects<V: 'static>(
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, bool, &mut Context<V>) + 'static,
) {
    cx.call::<IdentityMe>(IdentityMeInput::default(), |view, answer, cx| {
        let collects = answer.is_ok_and(|me| me.has_active_collector_identity);
        then(view, collects, cx);
    });
}

/// Asks for the project this is added to. The anchor of the passage says where it was said, and its `quote` what. The
/// revision of a message is the time it was changed last, or else sent: the workspace refuses one that changed since.
pub fn collect(passage: Passage, window: &mut Window, cx: &mut App) {
    let title = cx.text(if is_task(&passage) {
        "ui.collect.addTask"
    } else {
        "ui.collect.add"
    });
    let collect = cx.new(|cx| Collect::new(passage, cx));
    let (shown, asked) = (collect.clone(), collect.clone());
    Ask::new(title.clone(), title)
        .width(520.)
        .ready(move |cx| asked.read(cx).is_ready())
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                collect.update(cx, |collect, cx| collect.add(window, cx));
                false
            },
            window,
            cx,
        );
}

/// Asks for the project a task is linked with. Its list, and who may see it, stay as they are.
pub fn collect_task(id: &str, title: &str, window: &mut Window, cx: &mut App) {
    let workspace = Workspace::of(cx).me.workspace.as_ref();
    let workspace = workspace.map(|one| one.id.clone()).unwrap_or_default();
    collect(task(id, title, workspace), window, cx);
}
fn task(id: &str, title: &str, workspace: String) -> Passage {
    let anchor = json!({ "kind": "task", "taskId": id, "quote": { "exact": title } });
    Passage {
        resource: Resource {
            kind: TASK.into(),
            id: id.to_owned(),
            workspace,
        },
        anchor: anchor.as_object().cloned().unwrap_or_default(),
        ..Default::default()
    }
}
fn is_task(passage: &Passage) -> bool {
    kind(passage) == Some("task")
}
fn kind(passage: &Passage) -> Option<&str> {
    passage.anchor.get("kind")?.as_str()
}

struct Collect {
    passage: Passage,
    projects: Loaded<Vec<ActiveGoal>>,
    chosen: String,
    busy: bool,
}
impl Collect {
    fn new(passage: Passage, cx: &mut Context<Self>) -> Self {
        let mut collect = Self {
            passage,
            projects: Loaded::Waiting,
            chosen: String::new(),
            busy: false,
        };
        collect.read(cx);
        collect
    }
    fn is_ready(&self) -> bool {
        !self.busy && !self.chosen.is_empty() && !quote(&self.passage.anchor).is_empty()
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = IdentityMeInput {
            binding_targets: Some(belongs_to(&self.passage).into_iter().collect()),
        };
        cx.call::<IdentityMe>(input, |this, answer, cx| {
            let me = match answer {
                Ok(me) => me,
                Err(error) => return this.projects.take(Err(error)),
            };
            let who = Who::of(&me);
            let (projects, meant) = takers(me, &this.passage.resource.workspace);
            let ids = match meant {
                Meant::One(id) => return this.took(projects, Some(id)),
                Meant::Among(_) if projects.is_empty() => return this.took(projects, None),
                Meant::Among(ids) => ids,
            };
            let now = cx.clock().now().timestamp().as_millisecond();
            let work = move |api: Api| scheduled(&api, &who, &ids, now);
            cx.work(work, move |this, found, _| {
                // A workspace without a calendar leaves the choice to the person.
                let found = found.ok().flatten();
                this.took(projects, found.and_then(|(project, _)| project));
            });
        });
    }
    /// The projects are there, and the one that is meant is chosen where it takes something.
    fn took(&mut self, projects: Vec<ActiveGoal>, meant: Option<String>) {
        let meant = meant.filter(|id| projects.iter().any(|one| one.id == *id));
        self.chosen = meant.unwrap_or_default();
        self.projects.take(Ok(projects));
    }
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_ready() {
            return;
        }
        self.busy = true;
        cx.notify();
        let input = binding(&self.passage, &self.chosen);
        cx.call_in::<Bind>(window, input, |this, answer, window, cx| {
            this.busy = false;
            cx.notify();
            if let Err(error) = answer {
                return toast_problem(&error, window, cx);
            }
            let all = this.projects.ready().into_iter().flatten();
            let title = all.clone().find(|one| one.id == this.chosen);
            let title = title.map(|one| one.title.clone()).unwrap_or_default();
            window.close_dialog(cx);
            let (words, section) = if is_task(&this.passage) {
                ("ui.collect.addedTask", "progress")
            } else {
                ("ui.collect.added", "communication")
            };
            let words = cx.text_with(words, &[("project", title.into())]);
            let there = Route::of(["projects", "p", this.chosen.as_str()]);
            let there = there.with("section", section);
            let look = cx.text("ui.collect.open");
            let there = move |window: &mut Window, cx: &mut App| open(there.clone(), window, cx);
            toast_with(words, look, there, window, cx);
        });
    }
    /// The project it goes into, with the way to another one, or the choice where none is meant.
    fn draw_into(&self, projects: &[ActiveGoal], cx: &mut Context<Self>) -> AnyElement {
        let all = projects.iter();
        let mut all: Vec<(String, SharedString)> = all
            .map(|one| (one.id.clone(), one.title.clone().into()))
            .collect();
        let this = cx.entity();
        let choose = move |id: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.chosen = id;
                cx.notify();
            });
        };
        let line = row().flex_wrap().gap(px(6.));
        let Some(at) = all.iter().position(|one| one.0 == self.chosen) else {
            all.insert(0, (String::new(), cx.text("ui.collect.choose")));
            return line
                .gap(px(10.))
                .says(cx.text("ui.collect.project"))
                .child(choice_button("collect-into", &self.chosen, all, choose))
                .into_any_element();
        };
        let title = div().min_w_0().font_weight(FontWeight::BOLD);
        let name = all[at].1.clone();
        let line = line.child(title.says(name.clone()).named(format!("into {name}")));
        if all.len() == 1 {
            return line.into_any_element();
        }
        let change = small_button("collect-into")
            .ghost()
            .text_color(cx.paint().primary)
            .worded(cx.text("ui.collect.change"))
            .dropdown_menu(move |menu, _, _| {
                let menu = menu.scrollable(true).max_h(px(320.));
                all.iter()
                    .enumerate()
                    .fold(menu, |menu, (one, (id, name))| {
                        let (choose, id) = (choose.clone(), id.clone());
                        let choice = menu_choice(format!("choose {name}"), name, one == at);
                        menu.item(
                            choice.on_click(move |_, window, cx| choose(id.clone(), window, cx)),
                        )
                    })
            });
        line.child(div().relative().child(change).named("collect-into"))
            .into_any_element()
    }
}
impl Render for Collect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let kind = match kind(&self.passage) {
            Some("task") => "ui.collect.task",
            Some("comment") => "ui.collect.comment",
            Some("mailPart") => "ui.collect.mail",
            _ => "ui.collect.message",
        };
        let said = quote(&self.passage.anchor);
        let where_to = match &self.projects {
            _ if said.is_empty() => quiet(cx.text("ui.collect.nothing"), cx).into_any_element(),
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(projects) if projects.is_empty() => column()
                .gap(px(8.))
                .items_to_start()
                .child(quiet(cx.text("ui.collect.none"), cx))
                .child(
                    small_button("to-projects")
                        .ghost()
                        .worded(cx.text("ui.collect.projects"))
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                            open(Route::of(["projects"]), window, cx);
                        })
                        .named("to-projects"),
                )
                .into_any_element(),
            Loaded::Ready(projects) => self.draw_into(projects, cx),
        };
        column()
            .gap(px(12.))
            .child(
                column()
                    .items_to_start()
                    .gap(px(8.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(paint.surface_container)
                    .child(chip(
                        cx.text(kind),
                        paint.secondary_container,
                        paint.on_secondary_container,
                    ))
                    .child(
                        div()
                            .id("collected")
                            .w_full()
                            .max_h(px(200.))
                            .overflow_y_scroll()
                            .says(said.clone()),
                    ),
            )
            .child(quiet(
                cx.text(if is_task(&self.passage) {
                    "ui.collect.privacyTask"
                } else {
                    "ui.collect.privacy"
                }),
                cx,
            ))
            .child(where_to)
    }
}

/// The words that were said, as far as a project keeps them.
fn quote(anchor: &Map<String, Value>) -> String {
    let quote = anchor.get("quote").and_then(|quote| quote.get("exact"));
    let mut quote = quote.and_then(Value::as_str).unwrap_or_default();
    // A paragraph of a mail begins where its anchor says, with the space that indents it in Chinese.
    if anchor.get("kind").and_then(Value::as_str) != Some("mailPart") {
        quote = quote.trim();
    }
    quote.chars().take(LONGEST).collect()
}
/// What a project may be linked with already, which says where this belongs: the conversation of a message, the file of
/// a comment, or the task itself.
fn belongs_to(passage: &Passage) -> Option<BindingTarget> {
    let of = |key: &str| Some(passage.anchor.get(key)?.as_str()?.to_owned());
    let (kind, id) = match of("kind")?.as_str() {
        "message" => (concat!("chat", ".conversation"), of("conversation")?),
        "comment" => (FILE, passage.resource.id.clone()),
        "task" => (TASK, of("taskId")?),
        _ => return None,
    };
    Some(target(kind, &id))
}
/// The project that is meant, where it is not said.
#[derive(Debug, PartialEq)]
enum Meant {
    One(String),
    /// The one of these that the person's meeting of now is about.
    Among(Vec<String>),
}
/// The projects that take something, and which is meant: the only one it belongs to. Where it belongs to several, their
/// meeting says which of these, and where it belongs to none, which of all.
fn takers(me: IdentityMeOutput, workspace: &str) -> (Vec<ActiveGoal>, Meant) {
    if me.workspace_id != workspace {
        return (vec![], Meant::Among(vec![]));
    }
    let mut takers = me.active_goals;
    let ids = |all: &[ActiveGoal], linked: bool| -> Vec<String> {
        let all = all.iter();
        let all = all.filter(|one| !linked || !one.bound_resources.is_empty());
        all.map(|one| one.id.clone()).collect()
    };
    let meant = match &ids(&takers, true)[..] {
        [one] => Meant::One(one.clone()),
        [] => Meant::Among(ids(&takers, false)),
        several => Meant::Among(several.to_vec()),
    };
    takers.retain(|one| one.state == "active" && one.can_collect_evidence);
    (takers, meant)
}
/// What the project keeps: where it was said, the words, and of a message the version that was shown. Of a task it keeps
/// nothing but the link.
fn binding(passage: &Passage, project: &str) -> Value {
    if is_task(passage) {
        return json!({
            "projectId": project, "resource": passage.resource, "bindingRole": "supporting",
        });
    }
    let mut said = passage.anchor.clone();
    said.insert("quote".into(), json!({ "exact": quote(&passage.anchor) }));
    let mut input = json!({
        "projectId": project, "resource": passage.resource, "bindingRole": "supporting",
        "communication": said,
    });
    if kind(passage) == Some("message") && !passage.revision.is_empty() {
        input["pinnedRevision"] = passage.revision.clone().into();
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> Passage {
        serde_json::from_value(json!({
            "resource": { "type": "chat.message", "id": "m", "workspace": "w" }, "revision": "7",
            "anchor": { "kind": "message", "conversation": "c", "message": "m",
                "quote": { "exact": "The crane comes at ten.", "prefix": "Ada: " } },
        }))
        .expect("a passage")
    }

    #[test]
    fn keeps_the_words_and_their_version() {
        let input = binding(&message(), "p");
        assert_eq!(
            input["communication"]["quote"],
            json!({ "exact": "The crane comes at ten." })
        );
        assert_eq!(input["pinnedRevision"], "7");
        assert_eq!(input["resource"]["type"], "chat.message");
        let mut long = message();
        let words = format!(" {} ", "\u{e9}".repeat(LONGEST + 1));
        long.anchor
            .insert("quote".into(), json!({ "exact": words }));
        assert_eq!(quote(&long.anchor), "\u{e9}".repeat(LONGEST));
        long.anchor.insert("kind".into(), "mailPart".into());
        assert!(quote(&long.anchor).starts_with(' '));
        let mut comment = message();
        comment.anchor.insert("kind".into(), "comment".into());
        assert_eq!(binding(&comment, "p").get("pinnedRevision"), None);
    }

    #[test]
    fn a_task_is_linked_and_nothing_of_it_is_kept() {
        let task = task("t", "Order the crane", "w".into());
        assert!(is_task(&task) && !is_task(&message()));
        assert_eq!(quote(&task.anchor), "Order the crane");
        let target = belongs_to(&task).expect("the task");
        assert_eq!((target.r#type.as_str(), target.id.as_str()), (TASK, "t"));
        let input = binding(&task, "p");
        assert_eq!(
            input["resource"],
            json!({ "type": "todos.item", "id": "t", "workspace": "w" })
        );
        assert_eq!(input["bindingRole"], "supporting");
        assert_eq!(input.get("communication"), None);
    }

    #[test]
    fn a_message_belongs_to_the_only_project_of_its_conversation() {
        let target = belongs_to(&message()).expect("a conversation");
        assert_eq!(target.id, "c");
        let goal = |id: &str, collects: bool, linked: bool| ActiveGoal {
            id: id.into(),
            state: "active".into(),
            can_collect_evidence: collects,
            bound_resources: vec![Default::default(); usize::from(linked)],
            ..ActiveGoal::default()
        };
        let me = |goals: Vec<ActiveGoal>| IdentityMeOutput {
            workspace_id: "w".into(),
            active_goals: goals,
            ..IdentityMeOutput::default()
        };
        let several = |ids: &[&str]| Meant::Among(ids.iter().map(|id| (*id).to_owned()).collect());
        let one = |id: &str| Meant::One(id.to_owned());
        let (all, meant) = takers(me(vec![goal("a", true, false), goal("b", true, true)]), "w");
        assert_eq!((all.len(), meant), (2, one("b")));
        // One that only reads the project cannot add to it: then none is chosen, and no other one is guessed.
        let of_reader = me(vec![goal("a", true, false), goal("b", false, true)]);
        let (all, meant) = takers(of_reader, "w");
        assert_eq!((all.len(), meant), (1, one("b")));
        // Where several are linked their meeting decides among these, and where none is, among all.
        let linked = vec![
            goal("a", true, true),
            goal("b", true, true),
            goal("c", true, false),
        ];
        assert_eq!(takers(me(linked), "w").1, several(&["a", "b"]));
        let free = vec![goal("a", true, false), goal("b", false, false)];
        assert_eq!(takers(me(free), "w").1, several(&["a", "b"]));
        let (all, meant) = takers(me(vec![goal("a", true, true)]), "other");
        assert_eq!((all.len(), meant), (0, several(&[])));
    }
}
