//! What was said about the project's tasks in its rooms: each thread unfolds to its last words and a line to answer,
//! and what of it is new can be handed to the next progress.

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, input::TextareaState};
use ows_api::{
    chat::{self, message_list::Message},
    projects::{
        ProgressChange, ProgressChangeInput,
        project_get::{Project, Space, Thread},
    },
};
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Route, Sides, Words, Workspace,
    cut::cut,
    open,
    parts::{Pressed, area, column, icon_button, quiet, row, symbol, waiting},
};

use crate::{
    bits::{counted, fold, small, tool, when, whose},
    goal::{Goal, Record, me, name_of},
    groups::fresh,
    sources::{TASK, ms},
    talk::plain,
};

/// How many letters a message may have.
const LONGEST: usize = 4096;

pub struct Threads {
    goal: Entity<Goal>,
    /// The thread that is unfolded. The others stand by their task's name only.
    open: Option<Open>,
    draft: Entity<TextareaState>,
    past: bool,
    busy: bool,
    /// What was tried and did not arrive: sent again it keeps its id, so that it never stands there twice.
    tried: Option<(String, String)>,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
struct Open {
    of: Thread,
    /// The words of the thread with its first, or nothing where that can no longer be read.
    words: Loaded<Option<Vec<Message>>>,
}

/// The threads whose task is still one of the project, with its name.
fn threads(goal: &Project) -> Vec<(Thread, String)> {
    let all = goal.threads.iter().flatten();
    let named = all.filter_map(|thread| {
        let mut bindings = goal.bindings.iter();
        let task = bindings
            .find(|one| one.resource.r#type == TASK && one.resource.id == thread.task_id)?;
        Some((thread.clone(), task.title.clone().unwrap_or_default()))
    });
    named.collect()
}
/// The room of a thread, where the person may be in it.
fn room<'a>(goal: &'a Project, thread: &Thread) -> Option<&'a Space> {
    let mut bindings = goal.bindings.iter();
    let room = bindings.find(|one| one.resource.id == thread.conversation && one.space.is_some());
    room.and_then(|one| one.space.as_ref())
}
/// Whether the person already handed what is new of a task to the next progress.
fn is_handed(goal: &Project, task: &str, me: &str) -> bool {
    let progress = goal.progress.as_ref();
    let mut pending = progress.into_iter().flat_map(|one| &one.pending);
    pending.any(|one| one.author == me && one.task_id == task)
}

impl Threads {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.updates.comment");
        let draft = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .placeholder(hint)
        });
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.follow(&["chat."], |this, cx| this.read(cx)),
        ];
        Self {
            goal,
            open: None,
            draft,
            past: false,
            busy: false,
            tried: None,
            error: None,
            _heard: heard,
        }
    }
    fn unfold(&mut self, thread: &Thread, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self
            .open
            .as_ref()
            .is_some_and(|open| open.of.root == thread.root);
        self.open = (!is_open).then(|| Open {
            of: thread.clone(),
            words: Loaded::Waiting,
        });
        (self.tried, self.error, self.past) = (None, None, false);
        self.draft
            .update(cx, |draft, cx| draft.set_value("", window, cx));
        self.read(cx);
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.open else { return };
        let root = open.of.root.clone();
        let input = chat::MessageListInput {
            conversation: open.of.conversation.clone(),
            thread: Some(root.clone()),
            limit: Some(40),
            ..Default::default()
        };
        cx.call::<chat::MessageList>(input, move |this, answer, _| {
            let Some(open) = this.open.as_mut().filter(|open| open.of.root == root) else {
                return;
            };
            open.words.take(answer.map(|answer| {
                let first = answer.root.filter(plain)?;
                let rest = answer.messages.into_iter().filter(plain);
                Some(std::iter::once(first).chain(rest).collect())
            }));
        });
    }
    /// Hands a message, or what is new of the task, to whoever writes the next progress; or takes it back.
    fn hand(&mut self, message: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let goal = self.goal.read(cx).ready();
        let (Some(open), Some(goal)) = (&self.open, goal) else {
            return;
        };
        let task = open.of.task_id.clone();
        let action = if is_handed(&goal, &task, &me(cx)) {
            "withdraw"
        } else {
            "submit"
        };
        self.busy = true;
        self.error = None;
        let input = ProgressChangeInput {
            project_id: goal.id.clone(),
            version: goal.progress.as_ref().map_or(0, |one| one.version),
            action: action.into(),
            task_id: Some(task),
            message,
            ..Default::default()
        };
        cx.call_in::<ProgressChange>(window, input, |this, answer, _, cx| {
            this.busy = false;
            this.error = answer.err().map(|error| cx.problem(&error));
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
        cx.notify();
    }
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.read(cx).value().trim().to_owned();
        let text = text.chars().take(LONGEST).collect::<String>();
        let Some(open) = self
            .open
            .as_ref()
            .filter(|_| !text.is_empty() && !self.busy)
        else {
            return;
        };
        if self.tried.as_ref().is_none_or(|tried| tried.0 != text) {
            self.tried = Some((text.clone(), format!("m-{}", fresh())));
        }
        self.busy = true;
        self.error = None;
        let input = chat::MessageSendInput {
            conversation: open.of.conversation.clone(),
            thread: Some(open.of.root.clone()),
            text: Some(text),
            id: self.tried.as_ref().map(|tried| tried.1.clone()),
            expected_workspace: Some(self.goal.read(cx).workspace()),
            expected_user: Some(me(cx)),
            ..Default::default()
        };
        cx.call_in::<chat::MessageSend>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    this.tried = None;
                    this.draft
                        .update(cx, |draft, cx| draft.set_value("", window, cx));
                    this.read(cx);
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    fn draw_message(
        &self,
        at: usize,
        message: &Message,
        hands: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let sender = &message.sender;
        let text = if message.text.is_empty() {
            cx.text("projects.summary.inChat")
        } else {
            message.text.clone().into()
        };
        // An app that writes has no card.
        let id = if sender.kind == "person" {
            sender.id.as_str()
        } else {
            ""
        };
        let who = (id, sender.name.as_str());
        let hand = hands.then(|| {
            let of = message.id.clone();
            div().relative().ms_auto().child(
                tool(("hand", at), "", cx.text("projects.collab.submit"), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.hand(Some(of.clone()), window, cx);
                    }))
                    .named(format!("hand {}", message.text)),
            )
        });
        column()
            .relative()
            .px(px(12.))
            .py(px(8.))
            .gap(px(4.))
            .rounded(px(12.))
            .bg(paint.surface_container_low)
            .child(
                row()
                    .min_h(px(24.))
                    .gap(px(8.))
                    .child(whose(("said", at), who, sender.picture.clone(), 20., cx))
                    .child(small(when(message.sent_at, cx), false, cx))
                    .children(hand),
            )
            .child(div().line_height(px(21.)).says(text))
            .into_any_element()
    }
    /// What was said of the task in the progress that people shared before.
    fn draw_past(&self, goal: &Project, task: &str, cx: &mut Context<Self>) -> Option<Div> {
        let history = goal.progress.as_ref()?.history.iter().flatten();
        let past = history.filter(|one| one.task_id == task);
        let past = past.collect::<Vec<_>>();
        if past.is_empty() {
            return None;
        }
        let button = fold(
            "task-past",
            cx.text("projects.collab.history"),
            self.past,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.past = !this.past;
            cx.notify();
        }))
        .named("task-past");
        let shown = self.past.then(|| {
            let lines = past.iter().enumerate().map(|(at, one)| {
                let name = goal.person(&one.author).map(name_of).unwrap_or_default();
                let who = whose(("wrote", at), (&one.author, &name), None, 20., cx);
                let when = ms(&one.at).map(|at| when(at, cx)).unwrap_or_default();
                column()
                    .gap(px(4.))
                    .child(row().gap(px(8.)).child(who).child(small(when, false, cx)))
                    .child(div().line_height(px(21.)).says(one.text.clone()))
            });
            column().gap(px(10.)).children(lines.collect::<Vec<_>>())
        });
        Some(
            column()
                .gap(px(8.))
                .child(row().child(button))
                .children(shown),
        )
    }
    fn draw_open(&self, goal: &Project, of: &Open, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let task = of.of.task_id.as_str();
        let edits = goal.editable();
        let handed = is_handed(goal, task, &me(cx));
        let act = edits.then(|| {
            let words = cx.text(if handed {
                "projects.collab.withdraw"
            } else {
                "projects.collab.submit"
            });
            row().child(
                tool("hand-task", "", words, cx)
                    .ms(px(-10.))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.hand(None, window, cx)))
                    .named("hand-task"),
            )
        });
        let queued = handed.then(|| {
            quiet(cx.text("projects.collab.queued"), cx)
                .relative()
                .px(px(13.))
                .py(px(9.))
                .rounded(px(10.))
                .bg(paint.surface_container_low)
                .named("handed")
        });
        let mut closed = goal.unavailable_discussions.iter().flatten();
        let is_closed = closed.any(|one| one == task);
        let room = room(goal, &of.of).filter(|_| Workspace::of(cx).has("chat"));
        let said = match room {
            _ if is_closed => {
                vec![quiet(cx.text("projects.panel.unavailable"), cx).into_any_element()]
            }
            None => vec![quiet(cx.text("projects.collab.noRoom"), cx).into_any_element()],
            Some(room) => self.draw_said(room, of, edits, handed, cx),
        };
        let error = self.error.clone();
        column()
            .relative()
            .py(px(8.))
            .gap(px(10.))
            .children(act)
            .children(queued)
            .children(self.draw_past(goal, task, cx))
            .children(said)
            .children(error.map(|error| div().text_color(paint.error).says(error)))
            .named("thread")
    }
    fn draw_said(
        &self,
        room: &Space,
        of: &Open,
        edits: bool,
        handed: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (conversation, root) = (of.of.conversation.as_str(), of.of.root.as_str());
        let to = Route::of(["chat", "c", conversation, "t", root]);
        let words = format!(
            "{} \u{b7} {}",
            room.name,
            cx.text("projects.communication.openChat")
        );
        let way = tool("thread-room", "chat", words, cx)
            .ms(px(-10.))
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named("thread-room");
        let mut all = vec![row().child(way).into_any_element()];
        let messages = match &of.words {
            Loaded::Waiting => {
                all.push(div().h(px(3.)).child(waiting(cx)).into_any_element());
                return all;
            }
            Loaded::Failed(_) | Loaded::Ready(None) => {
                all.push(quiet(cx.text("projects.panel.unavailable"), cx).into_any_element());
                return all;
            }
            Loaded::Ready(Some(messages)) => messages,
        };
        // The first message of a thread that began here only names the task.
        let card = format!("task-{}", of.of.task_id);
        let shown = messages
            .iter()
            .enumerate()
            .filter(|(_, one)| one.id != card);
        for (at, one) in shown {
            let hands = edits && !handed && one.id != root;
            all.push(self.draw_message(at, one, hands, cx));
        }
        if edits && room.may_post {
            let note = [("room", room.name.clone().into())];
            let is_empty = self.draft.read(cx).value().trim().is_empty();
            let send = icon_button(
                "send-thread",
                "arrow_upward",
                cx.text("projects.summary.send"),
            )
            .primary()
            .size(px(36.))
            .rounded_full()
            .disabled(is_empty || self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .named("send-thread");
            let write = row()
                .items_end()
                .gap(px(8.))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(area(&self.draft, cx).off(self.busy, cx))
                        .named("thread-words"),
                )
                .child(send);
            let note = cx.text_with("projects.collab.visible", &note);
            all.push(small(note, false, cx).into_any_element());
            all.push(
                div()
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        let keys = &event.keystroke;
                        if keys.key == "enter" && keys.modifiers.secondary(cx) {
                            cx.stop_propagation();
                            this.send(window, cx);
                        }
                    }))
                    .child(write)
                    .into_any_element(),
            );
        }
        all
    }
}
impl Render for Threads {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Some(goal) = self.goal.read(cx).ready() else {
            return div().into_any_element();
        };
        let all = threads(&goal);
        if all.is_empty() {
            return div().into_any_element();
        }
        let title = counted(cx.text("projects.updates.comment"), Some(all.len()), cx);
        let lines = all.iter().enumerate().map(|(at, (thread, name))| {
            let shown = self
                .open
                .as_ref()
                .filter(|open| open.of.root == thread.root);
            let of = thread.clone();
            let line = row()
                .id(("thread", at))
                .aria_label(name.clone())
                .aria_expanded(shown.is_some())
                .relative()
                .min_h(px(28.))
                .gap(px(8.))
                .rounded(px(6.))
                .font_weight(ows_ui::MEDIUM)
                .pressed(paint.focus_ring)
                .hover(|line| line.text_color(paint.primary))
                .on_click(cx.listener(move |this, _, window, cx| this.unfold(&of, window, cx)))
                .child(symbol("chat").size(px(16.)).flex_none())
                .child(div().min_w_0().truncate().child(cut(name.clone())))
                .named(format!("thread {name}"));
            let part = column()
                .py(px(10.))
                .border_t_1()
                .border_color(paint.outline_variant)
                .child(line);
            part.children(shown.map(|open| self.draw_open(&goal, open, cx)))
        });
        column()
            .relative()
            .gap(px(8.))
            .mb(px(22.))
            .child(title)
            .child(column().children(lines.collect::<Vec<_>>()))
            .named("threads")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_thread_goes_with_its_task() {
        let link = |kind: &str, id: &str, title: &str| {
            json!({
                "id": id, "projectId": "one", "bindingRole": "supporting", "title": title,
                "resource": { "workspace": "here", "type": kind, "id": id },
                "addedBy": "ada", "addedAt": "2026-03-01T09:00:00Z",
            })
        };
        let thread = |task: &str| json!({ "taskId": task, "conversation": "room", "root": task });
        let value = json!({
            "id": "one",
            "bindings": [link(TASK, "a", "Ask for the square"), link("chat.conversation", "room", "")],
            "threads": [thread("a"), thread("gone")],
            "progress": { "version": 1, "updates": [], "pending": [
                { "author": "ada", "at": "2026-03-01T09:00:00Z", "taskId": "a" },
            ] },
        });
        let goal: Project = serde_json::from_value(value).expect("a project");
        let all = threads(&goal);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].1, "Ask for the square");
        // Whoever may not be in the room gets none.
        assert!(room(&goal, &all[0].0).is_none());
        assert!(is_handed(&goal, "a", "ada") && !is_handed(&goal, "a", "grace"));
    }
}
