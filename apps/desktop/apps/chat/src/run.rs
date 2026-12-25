//! What an agent does for someone who asked it here: how far it is, what it asks back, and its answer.

use crate::{frame::refusal, place::RoomPlace, timeline::Timeline, wire::Post};
use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString,
    Stateful, Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::Button, input::TextareaState};
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Words, Workspace, open,
    parts::{button, column, failed, heading, icon_button, main_head, quiet, row, waiting},
};
use serde::Deserialize;
use serde_json::{Value, json};

/// A task as its page reads it. Only who asked for it gets the questions.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    state: String,
    author: Option<String>,
    /// Where it was asked.
    thread: Option<String>,
    #[serde(default)]
    can_cancel: bool,
    #[serde(default)]
    read: Vec<Read>,
    answer: Option<String>,
    question: Option<String>,
    ask: Option<Asked>,
    reason: Option<String>,
    wait_reason: Option<String>,
    grant_url: Option<String>,
}
#[derive(Clone, Deserialize)]
struct Read {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}
#[derive(Clone, Deserialize)]
struct Asked {
    id: String,
    question: String,
}

impl Task {
    /// Where the person lets the app have what it waits for. It is a page of the workspace itself: an address that leads
    /// anywhere else is not offered.
    fn grant(&self, address: &str) -> Option<String> {
        let waits =
            self.state == "waiting_for_input" && self.wait_reason.as_deref() == Some("grant");
        let url = self.grant_url.as_deref().filter(|_| waits)?;
        let path = url.strip_prefix(address).unwrap_or(url);
        let ways = [
            "/workspace-api/oauth/authorize",
            "/#/authorize",
            "#/authorize",
        ];
        let mut rest = ways.iter().filter_map(|way| path.strip_prefix(way));
        rest.any(|rest| rest.is_empty() || rest.starts_with('?'))
            .then(|| url.to_owned())
    }
}

/// What an agent does, or did, in the place of the conversation it was asked in.
pub struct Run {
    room: String,
    id: String,
    beside_home: bool,
    task: Loaded<Task>,
    line: Entity<TextareaState>,
    /// The person asked it to stop.
    stops: bool,
    busy: bool,
    /// Why the workspace did not take the answer, or did not stop it.
    refused: Option<SharedString>,
    unstopped: Option<SharedString>,
    _follows: Subscription,
}

/// Whether an agent still has something to do.
fn runs(state: &str) -> bool {
    matches!(state, "queued" | "running" | "waiting_for_input")
}

/// The way to the page that asks for what an app needs, for whoever asked the app. It stands in the thread, too, so
/// that nobody has to open the task to see what it waits for.
struct Grant {
    id: String,
    url: Option<String>,
    _follows: Subscription,
}
impl Grant {
    fn new(id: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            id,
            url: None,
            _follows: cx.follow(&EVENTS, Self::read),
        };
        this.read(cx);
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "id": self.id });
        cx.work(
            move |api| api.call_value("automation.mentiontask.get", &input),
            |this, answer, cx| {
                let task = answer.ok().and_then(|task| Task::deserialize(&task).ok());
                let me = &Workspace::of(cx).me.user.id;
                let own = task.filter(|task| task.author.as_ref() == Some(me));
                let address = Workspace::of(cx).api.address().to_string();
                this.url = own.and_then(|task| task.grant(&address));
                cx.notify();
            },
        );
    }
}
impl Render for Grant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // It has the whole line, and no more than that.
        let needs = self.url.clone().map(|url| needs(&url, cx));
        div().max_w_full().children(needs)
    }
}
/// What an app needs before it goes on.
fn needs(url: &str, cx: &App) -> AnyElement {
    let url = url.to_owned();
    let review = link("review-access", cx.text("chat.task.reviewAccess"), cx)
        .on_click(move |_, window, cx| ows_ui::open_link(&url, window, cx))
        .named("review-access");
    column()
        .items_start()
        .gap(px(4.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(16.))
        .bg(cx.paint().surface_container)
        .child(cx.text("chat.task.grantNeeded"))
        .child(review)
        .into_any_element()
}
/// One of the ways to answer a task or to stop it.
fn way(id: impl Into<SharedString>, words: &str, height: f32, off: bool, cx: &App) -> Button {
    button(id.into())
        .h(px(height))
        .px(px(12.))
        // A color of its own would stay while nothing can be done with it.
        .when(!off, |way| way.text_color(cx.paint().primary))
        .label(cx.text(words))
        .disabled(off)
}
/// A link as it stands in a text.
fn link(id: impl Into<SharedString>, label: SharedString, cx: &App) -> Stateful<Div> {
    let ink = cx.paint().primary;
    div()
        .id(id.into())
        .relative()
        .role(gpui::Role::Link)
        .aria_label(label.clone())
        .tab_index(0)
        .cursor_pointer()
        .underline()
        .text_color(ink)
        .child(label)
}

/// Something is happening to the task.
const EVENTS: [&str; 3] = [
    "chat.message.",
    "automation.mentiontask.",
    "workspace.task.",
];

impl Run {
    pub fn new(place: &RoomPlace, id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 6));
        // What can be sent changes with the words.
        cx.observe(&line, |_, _, cx| cx.notify()).detach();
        let mut this = Self {
            room: place.room.clone(),
            id,
            beside_home: place.beside_home,
            task: Loaded::Waiting,
            line,
            stops: false,
            busy: false,
            refused: None,
            unstopped: None,
            _follows: cx.follow(&EVENTS, Self::read),
        };
        this.read(cx);
        this
    }
    pub fn is_of(&self, id: &str) -> bool {
        self.id == id
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "id": self.id });
        cx.work(
            move |api| {
                let task = api.call_value("automation.mentiontask.get", &input)?;
                Ok(serde_json::from_value::<Task>(task))
            },
            |this, answer, cx| {
                match answer {
                    Ok(Ok(task)) => this.task = Loaded::Ready(task),
                    Ok(Err(_)) => {}
                    Err(error) => this.task = Loaded::Failed(error),
                }
                cx.notify();
            },
        );
    }
    fn answer(&mut self, mut reply: Value, window: &Window, cx: &mut Context<Self>) {
        reply["id"] = self.id.clone().into();
        self.busy = true;
        self.refused = None;
        cx.work_in(
            window,
            move |api| api.call_value("automation.mentiontask.answer", &reply),
            |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(_) => this
                        .line
                        .update(cx, |line, cx| line.set_value("", window, cx)),
                    Err(error) => this.refused = Some(cx.problem(&error)),
                }
                this.read(cx);
            },
        );
        cx.notify();
    }
    fn stop(&mut self, cx: &mut Context<Self>) {
        self.stops = true;
        self.unstopped = None;
        let input = json!({ "id": self.id });
        cx.work(
            move |api| api.call_value("workspace.task.cancel", &input),
            |this, answer, cx| {
                if let Err(error) = answer {
                    this.stops = false;
                    this.unstopped = Some(cx.problem(&error));
                }
                this.read(cx);
            },
        );
        cx.notify();
    }

    /// What the task asks, and the ways to answer it. Only who asked for it gets them.
    fn reply(&self, ask: Option<&Asked>, cx: &mut Context<Self>) -> AnyElement {
        let refused = self.refused.clone().map(|why| refusal(why, cx));
        let Some(ask) = ask else {
            let empty = self.line.read(cx).value().trim().is_empty();
            let send = way(
                "answer-task",
                "chat.task.sendAnswer",
                32.,
                self.busy || empty,
                cx,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                let words = this.line.read(cx).value().trim().to_owned();
                this.answer(json!({ "answer": words }), window, cx);
            }))
            .named("answer-task");
            let line = div()
                .id("task-reply")
                .relative()
                .w_full()
                .aria_label(cx.text("chat.task.yourAnswer"))
                .child(ows_ui::parts::area(&self.line, cx))
                .named("task-reply");
            let form = column().items_start().gap(px(8.)).mt(px(12.));
            return form
                .child(line)
                .child(send)
                .children(refused)
                .into_any_element();
        };
        let decide = |allow: bool, name: &'static str, label: &str, cx: &mut Context<Self>| {
            let ask = ask.id.clone();
            way(name, label, 32., self.busy, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.answer(json!({ "ask": ask, "allow": allow }), window, cx);
                }))
                .named(name)
        };
        let ways = row()
            .flex_wrap()
            .gap(px(8.))
            .my(px(4.))
            .child(decide(true, "allow-task", "chat.task.allow", cx))
            .child(decide(false, "decline-task", "chat.task.decline", cx));
        column()
            .gap(px(4.))
            .child(ways)
            .children(refused)
            .into_any_element()
    }

    fn body(&self, task: &Task, cx: &mut Context<Self>) -> AnyElement {
        let part = |title: &str, body: AnyElement, cx: &App| {
            let title = div()
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(ows_ui::MEDIUM)
                .child(cx.text(title));
            column()
                .mt(px(20.))
                .mb(px(4.))
                .gap(px(8.))
                .child(title)
                .child(body)
                .into_any_element()
        };
        let own = task.author.as_deref() == Some(&*Workspace::of(cx).me.user.id);
        let read = task.read.iter().map(|one| {
            row()
                .items_baseline()
                .gap(px(4.))
                .pl(px(6.))
                .child("\u{2022}")
                .child(one.id.clone())
                .child(quiet(one.kind.clone(), cx))
        });
        let read = (!task.read.is_empty()).then(|| column().children(read).into_any_element());
        let read = read.map(|read| part("chat.task.read", read, cx));
        let told = task.answer.clone().map(|answer| {
            let answer = div().relative().child(answer).named("task-answer");
            part("chat.task.answer", answer.into_any_element(), cx)
        });
        let waits = task.state == "waiting_for_input";
        let asks = task.ask.as_ref();
        let question = asks.map(|ask| ask.question.clone());
        let question = question.or(task.question.clone());
        let replies = own && waits && task.wait_reason.as_deref() == Some("input");
        let question = (waits && (question.is_some() || replies)).then(|| {
            let reply = replies.then(|| self.reply(asks, cx));
            let body = column().children(question).children(reply);
            part("chat.task.question", body.into_any_element(), cx)
        });
        let stop = (runs(&task.state) && own && task.can_cancel).then(|| {
            let label = if self.stops {
                "chat.task.cancelRequested"
            } else {
                "chat.task.cancel"
            };
            way("cancel-task", label, 32., self.stops, cx)
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
                .named("cancel-task")
        });
        let state = row()
            .relative()
            .flex_wrap()
            .gap(px(8.))
            .my(px(4.))
            .child(cx.text(&format!("chat.task.{}", task.state)))
            .children(stop)
            .children(self.unstopped.clone().map(|why| refusal(why, cx)));
        let address = Workspace::of(cx).api.address().to_string();
        let grant = task.grant(&address).filter(|_| own);
        column()
            .relative()
            // Lines longer than this are hard to read.
            .max_w(px(612.))
            .p(px(24.))
            .child(state.named(format!("task-now {}", task.state)))
            .children(task.reason.clone())
            .children(grant.map(|url| needs(&url, cx)))
            .children(read)
            .children(told)
            .children(question)
            .named("task-details")
            .into_any_element()
    }
}

impl Render for Run {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let task = self.task.ready().cloned();
        let thread = task.as_ref().and_then(|task| task.thread.as_deref());
        let mut back = RoomPlace::of(&self.room).thread(thread);
        back.beside_home = self.beside_home;
        let back = icon_button("leave-task", "arrow_back", cx.text("chat.task.back"))
            .on_click(move |_, window, cx| open(back.route(), window, cx))
            .named("leave-task");
        let head = main_head(cx)
            .child(back)
            .child(heading(cx.text("chat.task.details")).flex_1());
        let body = match &self.task {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(task) => {
                let task = task.clone();
                let body = self.body(&task, cx);
                let content = div().id("task-content").size_full().overflow_y_scroll();
                content.child(body).into_any_element()
            }
        };
        column()
            .size_full()
            .min_w_0()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

impl Timeline {
    /// How far an app is with what it was asked, under its answer in the thread.
    pub fn run(
        &self,
        post: &Post,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let task = post.task.as_ref().filter(|_| post.sender.kind == "app")?;
        // In the conversation itself the answer says enough.
        post.thread.as_ref()?;
        let own = task.requester == Workspace::of(cx).me.user.id;
        let asked = self.busy.contains(&task.task);
        let id = task.task.clone();
        let label = if task.state == "completed" {
            "chat.task.viewAnswer"
        } else {
            "chat.task.open"
        };
        let route = RoomPlace::of(&post.conversation).task(&id).route();
        let there = link(format!("task {id}"), cx.text(label), cx)
            .on_click(move |_, window, cx| open(route.clone(), window, cx))
            .named("open-task");
        let grant = (own && task.state == "waiting_for_input").then(|| {
            let (key, id) = (SharedString::from(format!("grant {id}")), id.clone());
            window.use_keyed_state(key, cx, |_, cx| Grant::new(id, cx))
        });
        let (stops, message) = (id.clone(), post.id.clone());
        let stop = (runs(&task.state) && task.can_cancel && own).then(|| {
            let label = if asked {
                "chat.task.cancelRequested"
            } else {
                "chat.task.cancel"
            };
            // Lower than in the details: it stands in a line of the thread.
            way(format!("stop {id}"), label, 24., asked, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.stop_task(&stops, &message, cx);
                }))
                .named("stop-task")
        });
        let stop = stop.map(|stop| div().ml_auto().child(stop));
        let kept = task.kept.as_ref().filter(|_| task.state == "completed");
        let kept = kept.map(|why| quiet(cx.text(&format!("chat.task.kept.{why}")), cx));
        // Beside a conversation there is not always room for all of it in one line.
        let line = row()
            .relative()
            .flex_wrap()
            .gap(px(8.))
            .my(px(4.))
            .child(cx.text(&format!("chat.task.{}", task.state)))
            .child(there)
            .children(grant)
            .children(kept)
            .children(stop)
            .children(self.refusal(&id, cx));
        let line = line.named(format!("task-state {}", post.id));
        Some(line.into_any_element())
    }
    fn stop_task(&mut self, id: &str, message: &str, cx: &mut Context<Self>) {
        self.begins(id, cx);
        let (input, id) = (json!({ "id": id }), id.to_owned());
        let message = message.to_owned();
        cx.work(
            move |api| api.call_value("workspace.task.cancel", &input),
            move |this, answer: Answer<Value>, cx| {
                if let Err(error) = answer {
                    this.busy.remove(&id);
                    this.refuse(&id, &error, cx);
                }
                this.measure(&message, cx);
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Task;

    #[test]
    fn a_task_as_the_workspace_tells_it() {
        let task = |told: &str| serde_json::from_str::<Task>(told).unwrap();
        // Someone else in the room gets no question, no answer and no address.
        let other = task(r#"{ "id": "t", "state": "waiting_for_input", "conversation": "c" }"#);
        assert!(other.author.is_none() && other.question.is_none() && !other.can_cancel);
        let own = task(
            r#"{ "id": "t", "state": "waiting_for_input", "author": "ada", "canCancel": true, "thread": "m",
                "waitReason": "input", "ask": { "id": "a", "question": "May it?" },
                "read": [{ "type": "drive.file", "id": "f" }] }"#,
        );
        assert_eq!(own.ask.map(|ask| ask.question).as_deref(), Some("May it?"));
        assert_eq!((own.read.len(), own.thread.as_deref()), (1, Some("m")));
    }

    #[test]
    fn only_the_workspace_asks_for_what_an_app_needs() {
        let of = |state: &str, why: &str, url: &str| {
            let told = serde_json::json!({ "state": state, "waitReason": why, "grantUrl": url });
            let task: Task = serde_json::from_value(told).unwrap();
            task.grant("https://work.example").is_some()
        };
        let asks = |url: &str| of("waiting_for_input", "grant", url);
        assert!(asks(
            "https://work.example/workspace-api/oauth/authorize?client_id=a"
        ));
        assert!(asks("/#/authorize?client_id=a"));
        assert!(!asks(
            "https://work.example.evil/workspace-api/oauth/authorize?client_id=a"
        ));
        assert!(!asks("https://other.example/#/authorize?client_id=a"));
        assert!(!asks("/#/authorized"));
        assert!(!of("completed", "grant", "/#/authorize?client_id=a"));
        assert!(!of(
            "waiting_for_input",
            "input",
            "/#/authorize?client_id=a"
        ));
    }
}
