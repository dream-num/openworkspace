//! What is said about a task: a thread in one of the rooms of the project, and what of it goes into the next progress.
//! The conversation is Chat's. Here only its last words are shown, and one can be added.

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, TextareaState},
};
use ows_api::{
    chat::{self, message_edit, message_list::Message},
    projects::{
        ProgressChange, ProgressChangeInput, ThreadAttach, ThreadAttachInput,
        project_get::{Project, Source2, Space},
    },
};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Sides, When, Words, Workspace,
    cut::cut,
    fields::{Offer, select},
    parts::{Pressed, area, column, glyph, icon_button, quiet, row, symbol},
};
use serde_json::json;

use crate::{
    bits::whose,
    details::conversation,
    fold::{act, fold, leave, part, wrong},
    follow::follow,
    goal::{Goal, Record, me},
    groups::fresh,
    handoff::waits,
    prefs::{HOME, Prefs},
    sources::{TASK, ms},
    work::Work,
};

/// How long one message may be.
const LONGEST: usize = 4096;

/// Where a task is talked about.
#[derive(Clone, Debug, Default, PartialEq)]
struct Place {
    room: String,
    /// The message its thread hangs from, once there is one.
    root: Option<String>,
}
/// What was tried and did not arrive: sent again it keeps its id, so that it never stands there twice.
struct Tried {
    text: String,
    room: String,
    id: String,
}

pub struct Discussion {
    work: Entity<Work>,
    goal: Entity<Goal>,
    id: String,
    /// What the person follows is kept with all their projects.
    prefs: Entity<Prefs>,
    /// The room that was chosen for a task without one.
    choice: Option<String>,
    read_at: Option<Place>,
    /// The thread with its first message, or nothing where that can no longer be read.
    thread: Loaded<Option<Vec<Message>>>,
    draft: Entity<TextareaState>,
    tried: Option<Tried>,
    told: bool,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 4],
}

/// What is read here: words that stay, and nothing the chat hides or takes back.
pub fn plain(message: &Message) -> bool {
    message.removed.is_none()
        && !message.unavailable.unwrap_or(false)
        && message.notice.is_none()
        && message.ephemeral.is_none()
        && message.expires_at.is_none()
}
/// The rooms of a project that are open to the person, by the conversation each is.
fn rooms(goal: &Project) -> impl Iterator<Item = (&str, &Space)> {
    let bindings = goal.bindings.iter();
    bindings.filter_map(|one| Some((one.resource.id.as_str(), one.space.as_ref()?)))
}
/// The message a task was made from.
fn origin<'a>(goal: &'a Project, task: &str) -> Option<&'a Source2> {
    let mut bindings = goal.bindings.iter();
    let one = bindings.find(|one| one.resource.r#type == TASK && one.resource.id == task)?;
    let source = one.task_schedule.as_ref()?.source.as_ref()?;
    let is_message = source.anchor.as_ref()?.kind == "message";
    (source.r#type == "chat.conversation" && is_message).then_some(source)
}
/// Where a task is talked about: where it was, where it was chosen to be, where it comes from, or where the project
/// says what is new of it.
fn place_of(goal: &Project, task: &str, choice: Option<&str>) -> Option<Place> {
    let mut threads = goal.threads.iter().flatten();
    if let Some(one) = threads.find(|one| one.task_id == task) {
        return Some(Place {
            room: one.conversation.clone(),
            root: Some(one.root.clone()),
        });
    }
    let choice = choice.filter(|room| !room.is_empty()).map(str::to_owned);
    let room = choice
        .or_else(|| origin(goal, task).map(|source| source.id.clone()))
        .or_else(|| goal.progress.as_ref()?.room_id.clone())?;
    Some(Place { room, root: None })
}
/// The thread a first message goes to where its task comes from the same room.
fn begun(goal: &Project, task: &str, room: &str) -> Option<String> {
    let source = origin(goal, task).filter(|source| source.id == room)?;
    let anchor = source.anchor.as_ref()?;
    Some(anchor.thread.clone().unwrap_or_else(|| anchor.id.clone()))
}

/// A message, with everything that has to be there before it.
struct Post {
    project: String,
    workspace: String,
    task: String,
    me: String,
    place: Place,
    begun: Option<String>,
    /// What the first message of a new thread says, beside the link to the task.
    head: String,
    text: String,
    id: String,
}
impl Post {
    fn message(&self) -> chat::MessageSendInput {
        chat::MessageSendInput {
            conversation: self.place.room.clone(),
            expected_workspace: Some(self.workspace.clone()),
            expected_user: Some(self.me.clone()),
            ..Default::default()
        }
    }
    /// The first message of a new thread. It names no more than the task's address: not everybody in the room may read
    /// the task.
    fn begin(&self, api: &Api) -> Result<String, CallError> {
        let link = message_edit::Link {
            url: format!("#/tasks/item/{}", self.task),
            r#ref: message_edit::Ref2 {
                workspace: self.workspace.clone(),
                r#type: TASK.into(),
                id: self.task.clone(),
                source: None,
            },
            target: None,
        };
        let head = chat::MessageSendInput {
            text: Some(self.head.clone()),
            links: Some(vec![link]),
            id: Some(card_of(&self.task)),
            ..self.message()
        };
        let sent = api.call_value("chat.message.send", &json!(head))?;
        Ok(sent["id"].as_str().unwrap_or_default().to_owned())
    }
    fn send(&self, api: &Api) -> Result<(), CallError> {
        let root = match (&self.place.root, &self.begun) {
            (Some(root), _) => root.clone(),
            (None, begun) => {
                let root = match begun {
                    Some(root) => root.clone(),
                    None => self.begin(api)?,
                };
                api.call::<ThreadAttach>(&ThreadAttachInput {
                    project_id: self.project.clone(),
                    task_id: self.task.clone(),
                    conversation: self.place.room.clone(),
                    root: root.clone(),
                })?;
                root
            }
        };
        api.call::<chat::MessageSend>(&chat::MessageSendInput {
            text: Some(self.text.clone()),
            thread: Some(root),
            id: Some(self.id.clone()),
            ..self.message()
        })?;
        Ok(())
    }
}
/// The id of the message a new thread hangs from. It says nothing by itself, and is not shown here.
fn card_of(task: &str) -> String {
    format!("task-{task}")
}

impl Discussion {
    pub fn new(work: Entity<Work>, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.updates.comment");
        let draft = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .placeholder(hint)
        });
        let prefs = cx.new(|cx| Prefs::new(HOME, cx));
        let heard = [
            cx.observe(&work, |this, _, cx| this.look(cx)),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
            cx.follow(&["chat."], Self::read),
            cx.subscribe_in(&draft, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: true, ..
                } => this.send(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        let mut discussion = Self {
            goal: work.read(cx).goal.clone(),
            work,
            id: id.into(),
            prefs,
            choice: None,
            read_at: None,
            thread: Loaded::Waiting,
            draft,
            tried: None,
            told: false,
            busy: false,
            error: None,
            _heard: heard,
        };
        discussion.look(cx);
        discussion
    }
    /// Where the task is talked about, if the person may go there.
    fn place(&self, cx: &App) -> Option<(Place, Space)> {
        let goal = &self.work.read(cx).current;
        let place = place_of(goal, &self.id, self.choice.as_deref())?;
        let mut rooms = rooms(goal);
        let (_, room) = rooms.find(|(id, _)| *id == place.room)?;
        let has_chat = Workspace::of(cx).has("chat");
        has_chat.then(|| (place.clone(), room.clone()))
    }
    fn look(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let place = self.place(cx).map(|(place, _)| place);
        if self.read_at != place {
            self.read_at = place;
            self.thread = Loaded::Waiting;
            self.read(cx);
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.read_at.clone() else {
            return;
        };
        let Some(root) = place.root.clone() else {
            return;
        };
        let input = chat::MessageListInput {
            conversation: place.room.clone(),
            thread: Some(root),
            limit: Some(40),
            ..Default::default()
        };
        cx.call::<chat::MessageList>(input, move |this, answer, _| {
            if this.read_at.as_ref() != Some(&place) {
                return;
            }
            let thread = answer.ok().and_then(|found| {
                let root = found.root.filter(plain)?;
                let rest = found.messages.into_iter().filter(plain);
                Some(std::iter::once(root).chain(rest).collect())
            });
            this.thread = Loaded::Ready(thread);
        });
    }
    /// Says that the task, or one message about it, belongs into the next progress of the project, or takes that back.
    fn submit(&mut self, message: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let goal = &self.work.read(cx).current;
        let action = if self.is_submitted(goal, cx) {
            "withdraw"
        } else {
            "submit"
        };
        let input = ProgressChangeInput {
            project_id: goal.id.clone(),
            version: goal.progress.as_ref().map_or(0, |one| one.version),
            action: action.into(),
            task_id: Some(self.id.clone()),
            message,
            ..Default::default()
        };
        (self.busy, self.error) = (true, None);
        cx.notify();
        cx.call_in::<ProgressChange>(window, input, |this, answer, _, cx| {
            this.busy = false;
            this.error = answer.err().map(|error| cx.problem(&error));
            this.goal.update(cx, |goal, cx| goal.saved(cx));
        });
    }
    fn is_submitted(&self, goal: &Project, cx: &App) -> bool {
        let me = me(cx);
        let mut pending = goal.progress.iter().flat_map(|one| &one.pending);
        pending.any(|one| one.author == me && one.task_id == self.id)
    }
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.read(cx).value().trim().to_owned();
        let Some((place, room)) = self.place(cx) else {
            return;
        };
        if text.is_empty() || text.chars().count() > LONGEST || self.busy || !room.may_post {
            return;
        }
        let same = |tried: &&Tried| tried.text == text && tried.room == place.room;
        let id = match self.tried.as_ref().filter(same) {
            Some(tried) => tried.id.clone(),
            None => format!("m-{}", fresh()),
        };
        self.tried = Some(Tried {
            text: text.clone(),
            room: place.room.clone(),
            id: id.clone(),
        });
        let goal = &self.work.read(cx).current;
        let is_first = place.root.is_none();
        let post = Post {
            project: goal.id.clone(),
            workspace: goal.workspace_id.clone(),
            task: self.id.clone(),
            me: me(cx),
            begun: begun(goal, &self.id, &place.room),
            head: cx.text("projects.updates.comment").into(),
            place,
            text,
            id,
        };
        (self.busy, self.error) = (true, None);
        cx.notify();
        let send = move |api: Api| post.send(&api);
        cx.work_in(window, send, move |this, sent, window, cx| {
            this.busy = false;
            match sent {
                Ok(()) => {
                    this.tried = None;
                    this.draft
                        .update(cx, |draft, cx| draft.set_value("", window, cx));
                    this.read(cx);
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            // The thread may be there although its message did not arrive.
            if is_first {
                this.goal.update(cx, |goal, cx| goal.saved(cx));
            }
            cx.notify();
        });
    }

    fn draw_head(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let is_submitted = self.is_submitted(goal, cx);
        let submit = goal.editable().then(|| {
            let words = if is_submitted {
                "projects.collab.withdraw"
            } else {
                "projects.collab.submit"
            };
            act("task-submit", cx.text(words), cx)
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.submit(None, window, cx)))
                .named("task-submit")
        });
        row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .says(cx.text("projects.updates.comment")),
            )
            .child(
                row()
                    .me(px(-10.))
                    .gap(px(4.))
                    .child(follow(&self.prefs, &goal.id, "task", &self.id, cx))
                    .children(submit),
            )
    }
    /// What was said of the task in the progress of the project before.
    fn draw_told(&self, goal: &Project, cx: &mut Context<Self>) -> Option<Div> {
        let all = goal.progress.iter().flat_map(|one| &one.history).flatten();
        let all = all.filter(|one| one.task_id == self.id).collect::<Vec<_>>();
        if all.is_empty() {
            return None;
        }
        let this = cx.entity().downgrade();
        let turn = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                this.told = !this.told;
                cx.notify();
            });
        };
        let words = cx.text("projects.collab.history");
        let head = fold("task-told", words, self.told, turn, cx).named("task-told");
        let model = &self.work.read(cx).model;
        let lines = all.into_iter().filter(|_| self.told).enumerate();
        let lines = lines.map(|(at, one)| {
            let mut people = model.people.iter();
            let name = people.find(|(id, _)| *id == one.author);
            let name = name.map_or(one.author.as_str(), |(_, name)| name.as_str());
            let who = whose(("told", at), (&one.author, name), None, 20., cx);
            let when = ms(&one.at).map(|at| quiet(cx.short(at), cx));
            column()
                .gap(px(2.))
                .child(row().gap(px(8.)).child(who).children(when))
                .child(div().says(one.text.clone()))
        });
        let lines = lines.collect::<Vec<_>>();
        Some(column().gap(px(8.)).child(head).children(lines))
    }
    fn draw_message(
        &self,
        at: usize,
        one: &Message,
        submits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        // An app that writes has no card.
        let id = if one.sender.kind == "person" {
            one.sender.id.as_str()
        } else {
            ""
        };
        let who = (id, one.sender.name.as_str());
        let who = whose(("said", at), who, one.sender.picture.clone(), 20., cx);
        let submit = submits.then(|| {
            let id = one.id.clone();
            let submit = act(
                format!("submit {id}"),
                cx.text("projects.collab.submit"),
                cx,
            )
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.submit(Some(id.clone()), window, cx);
            }));
            div()
                .flex_none()
                .invisible()
                .group_hover("said", |submit| submit.visible())
                .child(submit)
        });
        let words = if one.text.is_empty() {
            cx.text("projects.summary.inChat")
        } else {
            one.text.clone().into()
        };
        column()
            .relative()
            .group("said")
            .gap(px(2.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(12.))
            .bg(paint.surface_container_low)
            .child(
                row()
                    .min_h(px(28.))
                    .gap(px(8.))
                    .child(who)
                    .child(quiet(cx.short(one.sent_at), cx).flex_1())
                    .children(submit),
            )
            .child(div().says(words))
            .named(format!("said {}", one.text))
            .into_any_element()
    }
    fn draw_thread(
        &self,
        goal: &Project,
        (place, room): &(Place, Space),
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let to = conversation(&place.room, place.root.as_deref(), None);
        let words = cx.text("projects.communication.openChat");
        let words = format!("{} \u{b7} {words}", room.name);
        let door = row()
            .id("task-room")
            .role(gpui::Role::Link)
            .aria_label(words.clone())
            .relative()
            .gap(px(6.))
            .min_w_0()
            .text_size(px(13.))
            .text_color(paint.primary)
            .rounded(px(4.))
            .pressed(paint.focus_ring)
            .on_click(move |_, window, cx| leave(&to, window, cx))
            .child(symbol("forum").size(px(16.)).flex_none())
            .child(div().min_w_0().truncate().child(cut(words)))
            .named("task-room");
        let (may_edit, sent) = (goal.editable(), self.is_submitted(goal, cx));
        let thread = place.root.as_ref().map(|root| match &self.thread {
            Loaded::Waiting => waits(),
            Loaded::Failed(_) | Loaded::Ready(None) => {
                quiet(cx.text("projects.panel.unavailable"), cx)
            }
            Loaded::Ready(Some(all)) => {
                let card = card_of(&self.id);
                let shown = all.iter().filter(|one| one.id != card).enumerate();
                let lines = shown.map(|(at, one)| {
                    let submits = may_edit && !sent && one.id != *root;
                    self.draw_message(at, one, submits, cx)
                });
                column().gap(px(8.)).children(lines.collect::<Vec<_>>())
            }
        });
        let ready = place.root.is_none() || matches!(&self.thread, Loaded::Ready(Some(_)));
        let write = (may_edit && room.may_post && ready).then(|| {
            let begins = place.root.is_none() && begun(goal, &self.id, &place.room).is_none();
            let hint = if begins {
                "projects.collab.first"
            } else {
                "projects.collab.visible"
            };
            let hint = cx.text_with(hint, &[("room", room.name.clone().into())]);
            self.draw_field(hint, cx)
        });
        column()
            .gap(px(10.))
            .child(row().child(door))
            .children(thread)
            .children(write)
    }
    fn draw_field(&self, hint: SharedString, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let text = self.draft.read(cx).value();
        let is_off = text.trim().is_empty() || text.chars().count() > LONGEST || self.busy;
        let send = icon_button(
            "task-send",
            "arrow_upward",
            cx.text("projects.summary.send"),
        )
        .icon(glyph("arrow_upward").size(px(16.)))
        .size(px(36.))
        .rounded(px(18.))
        .disabled(is_off)
        .bg(paint.primary.opacity(if is_off { 0.4 } else { 1. }))
        .text_color(paint.on_primary)
        .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
        .named("task-send");
        column().gap(px(6.)).child(quiet(hint, cx)).child(
            row()
                .items_end()
                .gap(px(8.))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(area(&self.draft, cx).rounded(px(14.)).off(self.busy, cx))
                        .named("task-words"),
                )
                .child(send),
        )
    }
    /// The rooms of the project, for a task nobody has talked about.
    fn draw_rooms(&self, goal: &Project, place: Option<&Place>, cx: &mut Context<Self>) -> Div {
        let none = Offer::new("", cx.text("projects.collab.choose"));
        let offered = rooms(goal).map(|(id, room)| Offer::new(id, room.name.clone()));
        let offered = std::iter::once(none).chain(offered).collect();
        let this = cx.entity().downgrade();
        let set = move |room: String, _: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                this.choice = Some(room);
                this.look(cx);
            });
        };
        let holds = self.busy || !self.draft.read(cx).value().is_empty();
        let chosen = place.map_or("", |place| place.room.as_str());
        row().child(select("task-rooms", chosen, offered, holds, set))
    }
}
impl Render for Discussion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let goal = self.work.read(cx).current.clone();
        let place = self.place(cx);
        let mut threads = goal.threads.iter().flatten();
        let is_linked = threads.any(|one| one.task_id == self.id);
        let mut closed = goal.unavailable_discussions.iter().flatten();
        let is_closed = closed.any(|id| *id == self.id);
        let has_chat = Workspace::of(cx).has("chat");
        let has_room = rooms(&goal).next().is_some();
        let body = if is_closed {
            quiet(cx.text("projects.panel.unavailable"), cx)
        } else if !has_chat || (is_linked && place.is_none()) || !has_room {
            quiet(cx.text("projects.collab.noRoom"), cx).text_size(px(13.))
        } else {
            let at = place.as_ref().map(|(place, _)| place);
            let rooms = (!is_linked && goal.editable()).then(|| self.draw_rooms(&goal, at, cx));
            let thread = place.as_ref().map(|at| self.draw_thread(&goal, at, cx));
            column().gap(px(10.)).children(rooms).children(thread)
        };
        let queued = self
            .is_submitted(&goal, cx)
            .then(|| quiet(cx.text("projects.collab.queued"), cx));
        part(cx)
            .relative()
            .gap(px(10.))
            .child(self.draw_head(&goal, cx))
            .children(queued)
            .children(self.draw_told(&goal, cx))
            .child(body)
            .children(self.error.clone().map(|words| wrong(words, cx)))
            .named("task-discussion")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::projects::project_get::{Anchor, Binding, Progress, TaskSchedule, Thread};

    fn task_from(room: &str, message: &str, thread: Option<&str>) -> Binding {
        let mut one = Binding::default();
        one.resource.r#type = TASK.into();
        one.resource.id = "t".into();
        one.task_schedule = Some(TaskSchedule {
            source: Some(Source2 {
                r#type: "chat.conversation".into(),
                id: room.into(),
                anchor: Some(Anchor {
                    kind: "message".into(),
                    id: message.into(),
                    thread: thread.map(str::to_owned),
                    at: None,
                }),
            }),
            ..TaskSchedule::default()
        });
        one
    }

    #[test]
    fn a_task_is_talked_about_where_it_was_and_else_where_it_comes_from() {
        let mut goal = Project::default();
        assert_eq!(place_of(&goal, "t", None), None);
        goal.progress = Some(Progress {
            room_id: Some("news".into()),
            ..Progress::default()
        });
        let room = |goal: &Project, choice: Option<&str>| place_of(goal, "t", choice).unwrap().room;
        assert_eq!(room(&goal, None), "news");
        goal.bindings.push(task_from("source", "m1", None));
        assert_eq!(room(&goal, None), "source");
        assert_eq!(room(&goal, Some("chosen")), "chosen");
        // Taking the choice back leads to where it would be without one.
        assert_eq!(room(&goal, Some("")), "source");
        goal.threads = Some(vec![Thread {
            task_id: "t".into(),
            conversation: "linked".into(),
            root: "r".into(),
        }]);
        let place = place_of(&goal, "t", Some("chosen")).unwrap();
        assert_eq!(
            (place.room.as_str(), place.root.as_deref()),
            ("linked", Some("r"))
        );
    }
    #[test]
    fn a_first_message_joins_the_thread_the_task_comes_from() {
        let mut goal = Project::default();
        goal.bindings.push(task_from("source", "m1", None));
        assert_eq!(begun(&goal, "t", "source").as_deref(), Some("m1"));
        assert_eq!(begun(&goal, "t", "another"), None);
        goal.bindings = vec![task_from("source", "m1", Some("m0"))];
        assert_eq!(begun(&goal, "t", "source").as_deref(), Some("m0"));
    }
}
