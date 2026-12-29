//! The conversation with one's own agent: what it told of its own accord, and what is written or said since.

use crate::{
    calls,
    mode::Mode,
    notices::{Noticed, Notices},
    sources::{Kind, Source},
    talk::Talk,
    welcome::Hello,
    who::Who,
};
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled, Subscription,
    Window, canvas, div, px,
};
use gpui_component::{Disableable, button::Button};
use ows_api::copilot::{
    AgentConversationGet, AgentConversationGetInput, AgentConversationGetOutput,
    AgentHighlightsConfigure, AgentHighlightsConfigureInput, SessionRemove, SessionRemoveInput,
};
use ows_ui::{
    Calls, Loaded, Named, Page, Route, Words,
    form::{Choice, Form, ask, choices},
    parts::{
        Ask, Worded, column, confirm, failed, glyph, heading, icon_button, main_head, quiet, row,
        small_button, toast, toast_problem, waiting_rows,
    },
};
use std::{cell::Cell, rc::Rc};

/// From which width on the buttons of its head say what they are.
const WORDED: f32 = 520.;
const SOURCES: [&str; 3] = ["direct", "mention", "thread"];
const MINUTES: [i64; 4] = [1, 5, 15, 60];

pub struct Private {
    talk: Entity<Talk>,
    notices: Entity<Notices>,
    read: Loaded<AgentConversationGetOutput>,
    who: Entity<Who>,
    /// How wide the conversation was drawn last.
    room: Rc<Cell<Pixels>>,
    _subscriptions: Vec<Subscription>,
}

impl Private {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let talk = cx.new(|cx| Talk::new(Mode::Private, window, cx));
        let notices = cx.new(|_| Notices::new());
        let hello = cx.new(Hello::new);
        let who = Who::here(cx);
        talk.update(cx, |talk, cx| {
            talk.hears(notices.clone(), cx);
            talk.welcome = Some(hello.into());
        });
        let answered = cx.subscribe_in(&notices, window, |this, _, said, window, cx| match said {
            Noticed::Answered => this.read(window, cx),
            Noticed::Ask(projects, question) => {
                let projects = projects.iter().map(|project| Source {
                    kind: Kind::Project {
                        id: project.id.clone(),
                        linked_since: None,
                    },
                    name: project.title.clone(),
                    detail: String::new(),
                    icon: "folder_special",
                });
                let composer = this.talk.read(cx).composer.clone();
                composer.update(cx, |composer, cx| {
                    composer.ask_about(projects.collect(), question, window, cx);
                });
            }
        });
        let kinds = &["copilot.agent.", "workspace.request."];
        let handle = window.window_handle();
        let changed = cx.follow(kinds, move |this: &mut Self, cx| {
            let view = cx.entity();
            cx.defer(move |cx| {
                _ = handle.update(cx, |_, window, cx| {
                    view.update(cx, |this, cx| this.read(window, cx));
                });
            });
            _ = this;
        });
        let said = cx.observe(&talk, |this, talk, cx| {
            let at = talk.read(cx).answered_at();
            this.notices.update(cx, |notices, cx| {
                if notices.answered != at {
                    notices.answered = at;
                    cx.notify();
                }
            });
        });
        let mut this = Self {
            talk,
            notices,
            read: Loaded::Waiting,
            _subscriptions: vec![
                answered,
                changed,
                said,
                cx.observe(&who, |_, _, cx| cx.notify()),
            ],
            who,
            room: Rc::default(),
        };
        this.read(window, cx);
        this
    }

    pub fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = AgentConversationGetInput {
            include_notices: Some(true),
        };
        cx.call_in::<AgentConversationGet>(window, input, |this, answer, window, cx| {
            if let Ok(read) = &answer {
                this.notices.update(cx, |notices, cx| {
                    notices.take(read);
                    cx.notify();
                });
                let session = Some(read.session.clone());
                let generation = read.generation;
                this.talk.update(cx, |talk, cx| {
                    talk.generation = generation;
                    // What comes of itself leaves the keyboard where the person has it.
                    if talk.session != session {
                        talk.show(session, window, cx);
                    }
                });
            }
            this.read.take(answer);
            cx.notify();
        });
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.read.ready().map(|read| read.session.clone()) else {
            return;
        };
        let view = cx.entity();
        confirm(
            cx.text("copilot.private.delete"),
            cx.text("copilot.private.deleteMessage"),
            cx.text("copilot.delete"),
            true,
            move |window, cx| {
                let input = SessionRemoveInput {
                    id: session.clone(),
                };
                view.update(cx, |_, cx| {
                    cx.call_in::<SessionRemove>(window, input, |this, answer, window, cx| {
                        if let Err(error) = answer {
                            return toast_problem(&error, window, cx);
                        }
                        // The conversation keeps its id. What it showed is forgotten first.
                        this.talk.update(cx, |talk, cx| talk.show(None, window, cx));
                        this.read(window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    /// Which messages of Chat the agent points out, and how often.
    fn highlights(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let set = self.read.ready();
        let Some(set) = set.and_then(|read| read.highlight_preferences.clone()) else {
            return;
        };
        let form = Form::new(window, cx, |form| {
            let sources = choices("copilot.highlight.", SOURCES, form.app());
            form.ticks(
                "sources",
                "copilot.highlight.settings",
                set.sources,
                sources,
            );
            let minutes = MINUTES.map(|count| {
                let given = [("count", count.into())];
                let name = form.app().text_with("copilot.highlight.minutes", &given);
                Choice::from((count.to_string(), name))
            });
            let chosen = set.minutes.to_string();
            form.one(
                "minutes",
                "copilot.highlight.frequency",
                &chosen,
                minutes.into(),
            );
        });
        let words = Ask::new(
            cx.text("copilot.highlight.settings"),
            cx.text("copilot.highlight.save"),
        );
        let (view, version) = (cx.entity(), set.version);
        ask(
            words,
            form,
            move |api, given| {
                api.call::<AgentHighlightsConfigure>(&AgentHighlightsConfigureInput {
                    sources: given.many("sources"),
                    minutes: given.whole("minutes").unwrap_or(MINUTES[1]),
                    version,
                })
            },
            move |_, window, cx| {
                toast(cx.text("copilot.highlight.saved"), window, cx);
                view.update(cx, |this, cx| this.read(window, cx));
            },
            window,
            cx,
        );
    }
}

impl Page for Private {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let asked = route.get("notice").map(str::to_owned);
        if asked.is_some() {
            // It may have come since the conversation was read.
            self.read(window, cx);
        }
        self.notices.update(cx, |notices, cx| {
            notices.asked = asked;
            cx.notify();
        });
        self.talk
            .read(cx)
            .composer
            .clone()
            .update(cx, |one, cx| one.focus(window, cx));
    }
    fn shown(&mut self, shown: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.talk.update(cx, |talk, cx| talk.attend(shown, cx));
    }
}

impl Render for Private {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let read = self.read.ready();
        let highlights = read.is_some_and(|read| read.highlight_preferences.is_some());
        // Their names stand on them where the conversation has room for that.
        let worded = self.room.get() >= px(WORDED);
        let button = |id: &'static str, icon: &str, words: &str| -> Button {
            let words = cx.text(words);
            if worded {
                let icon = glyph(icon);
                small_button(id).icon(icon).worded(words)
            } else {
                icon_button(id, icon, words)
            }
        };
        let highlights = highlights.then(|| {
            button("highlights", "notifications", "copilot.highlight.settings")
                .on_click(cx.listener(|this, _, window, cx| this.highlights(window, cx)))
                .named("highlights")
        });
        let calls = button("call-settings", "call", "copilot.call.settings")
            .disabled(read.is_none())
            .on_click(cx.listener(|this, _, window, cx| {
                if let Some(read) = this.read.ready() {
                    calls::settings(read.calling.clone(), window, cx);
                }
            }))
            .named("call-settings");
        let remove = icon_button(
            "remove-history",
            "delete",
            cx.text("copilot.private.delete"),
        )
        .disabled(read.is_none())
        .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx)))
        .named("remove-history");
        let who = self.who.read(cx);
        let own = cx.text("copilot.agent.title");
        let name = who.agent.as_ref().map(|agent| agent.name.clone());
        let words = column()
            .flex_1()
            .min_w_0()
            .child(
                heading(name.clone().map_or_else(|| own.clone(), Into::into)).line_height(px(20.)),
            )
            .children(name.map(|_| quiet(own, cx).line_height(px(16.)).truncate()));
        let head = main_head(cx)
            .child(who.face(self.talk.read(cx).does(), 32., cx))
            .child(words)
            .child(
                row()
                    .flex_none()
                    .gap(px(if worded { 8. } else { 4. }))
                    .children(highlights)
                    .child(calls)
                    .child(remove),
            );
        let (room, view) = (self.room.clone(), cx.entity().downgrade());
        let measure = canvas(
            move |place, _, cx| {
                let before = room.replace(place.size.width);
                if (before >= px(WORDED)) != (place.size.width >= px(WORDED)) {
                    let view = view.clone();
                    cx.defer(move |cx| _ = view.update(cx, |_, cx| cx.notify()));
                }
            },
            |_, _, _, _| {},
        );
        let body = match &self.read {
            Loaded::Waiting => waiting_rows(5).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window, cx| this.read(window, cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) => self.talk.clone().into_any_element(),
        };
        column()
            .relative()
            .size_full()
            .child(measure.absolute().inset_0())
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}
