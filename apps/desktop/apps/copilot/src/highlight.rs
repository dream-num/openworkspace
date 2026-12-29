//! Messages the person asked their agent to tell them of: who wrote, what, and what can be made of it. The page's is
//! `HighlightCard` in `modules/copilot/client/ChatHighlights.tsx`.

use crate::{
    notices::{Noticed, Notices, task},
    panel::wrong,
};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, SharedString, Styled, WeakEntity,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
};
use ows_api::copilot::{
    AgentHighlightCreate, AgentHighlightCreateInput, AgentHighlightHide, AgentHighlightHideInput,
    AgentHighlightReply, AgentHighlightReplyInput, agent_conversation_get::Notice,
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Route, Sides, When, Words, drafts,
    fields::{Offer, select},
    open, origin,
    parts::{Worded, button, column, row, small_button, tonal},
    workspace::open_link,
};

const HOUR: i64 = 60 * 60_000;
const FORMATS: [&str; 4] = ["todo", "doc", "sheet", "slide"];
/// The most a message holds.
const MESSAGE: usize = 4096;

pub struct Highlight {
    notices: WeakEntity<Notices>,
    notice: Notice,
    format: String,
    /// What was made here last: its id, and what it is.
    made: Option<(String, String)>,
    doing: Option<&'static str>,
    wrong: Option<SharedString>,
}

fn place(id: &str, format: &str) -> Route {
    match format {
        "todo" => task(id),
        _ => Route::of(["file", id]),
    }
}

/// Puts words into what the person writes in a conversation, after what stands there. Nothing is sent. False where
/// both together are more than a message holds. `run` is the one that answered them: what becomes of its answer can be
/// told as long as the draft is that answer and nothing else.
pub fn draft_in_chat(
    room: &str,
    thread: Option<&str>,
    words: &str,
    run: Option<&str>,
    cx: &mut gpui::App,
) -> bool {
    let name = format!("chat.draft/{room}/{}", thread.unwrap_or_default());
    let (mut there, mut alone) = (false, false);
    let changed = drafts::change(
        &name,
        |draft| {
            let before = draft["text"].as_str().unwrap_or_default();
            // Asking for it twice does not write it twice.
            there = before.ends_with(words);
            alone = before.is_empty();
            let text = match before {
                "" => words.to_owned(),
                before => format!("{before}\n\n{words}"),
            };
            let fits = !there && text.encode_utf16().count() <= MESSAGE;
            if fits {
                draft["text"] = text.into();
            }
            fits
        },
        cx,
    );
    if changed {
        origin::take(&name, cx);
        if let Some(run) = run.filter(|_| alone) {
            origin::note(name, run, words, cx);
        }
    }
    changed || there
}

impl Highlight {
    pub fn new(notices: WeakEntity<Notices>) -> Self {
        Self {
            notices,
            notice: Notice::default(),
            format: FORMATS[0].to_owned(),
            made: None,
            doing: None,
            wrong: None,
        }
    }
    /// What it tells of now. Other messages begin anew.
    pub fn about(&mut self, notice: &Notice) {
        if self.notice.highlight_revision != notice.highlight_revision {
            (self.made, self.wrong) = (None, None);
        }
        self.notice.clone_from(notice);
    }

    fn act<T: Send + 'static>(
        &mut self,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        (self.doing, self.wrong) = (Some(name), None);
        cx.notify();
        cx.work_in(
            window,
            move |api| work(&api),
            move |this, answer, window, cx| {
                this.doing = None;
                match answer {
                    Ok(answer) => then(this, answer, window, cx),
                    Err(error) => {
                        this.wrong = Some(cx.problem(&error));
                        this.again(cx);
                    }
                }
                cx.notify();
            },
        );
    }
    fn again(&self, cx: &mut Context<Self>) {
        let _ = self.notices.update(cx, |_, cx| cx.emit(Noticed::Answered));
    }

    fn create(&mut self, plan: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(revision) = self.notice.highlight_revision.clone() else {
            return;
        };
        // A task is what is made without a word about it.
        let format = Some(self.format.clone()).filter(|format| !plan && format != FORMATS[0]);
        let input = AgentHighlightCreateInput {
            id: self.notice.id.clone(),
            revision,
            format,
        };
        self.act(
            if plan { "plan" } else { "create" },
            window,
            cx,
            move |api| api.call::<AgentHighlightCreate>(&input),
            move |this, made, window, cx| match plan {
                true => open(task(&made.id), window, cx),
                false => this.made = Some((made.id, made.format)),
            },
        );
    }
    fn reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(revision) = self.notice.highlight_revision.clone() else {
            return;
        };
        let id = &self.notice.id;
        let tail: String = id.chars().rev().take(32).collect();
        let tail: String = tail.chars().rev().collect();
        let once = format!("chat-reply:{tail}:{revision}");
        let input = AgentHighlightReplyInput {
            id: id.clone(),
            revision,
        };
        self.act(
            "reply",
            window,
            cx,
            move |api| api.call_once::<AgentHighlightReply>(&input, &once),
            |this, draft, window, cx| {
                let thread = draft.thread.as_deref();
                if !draft_in_chat(&draft.conversation, thread, &draft.text, None, cx) {
                    this.wrong = Some(cx.text("copilot.highlight.cannotDraft"));
                    return;
                }
                let room = &draft.conversation;
                let to = match thread {
                    Some(thread) => Route::of(["chat", "c", room, "t", thread]),
                    None => Route::of(["chat", "c", room]),
                };
                open(to, window, cx);
            },
        );
    }
    fn hide(
        &mut self,
        name: &'static str,
        later: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = cx.clock().now().timestamp().as_millisecond();
        let input = AgentHighlightHideInput {
            id: self.notice.id.clone(),
            until: if later { now + HOUR } else { 0 },
        };
        self.act(
            name,
            window,
            cx,
            move |api| api.call::<AgentHighlightHide>(&input),
            |this, _, _, cx| this.again(cx),
        );
    }

    /// What can be made of the messages, once the workspace knows which they are.
    fn makes(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let press = |name: &'static str, words: &str| {
            let label = cx.text(&format!("copilot.highlight.{words}"));
            self.held(small_button(name).worded(label), name)
        };
        let actions = row()
            .flex_wrap()
            .gap(px(8.))
            .child(
                press("plan", "plan")
                    .on_click(cx.listener(|this, _, window, cx| this.create(true, window, cx)))
                    .named("plan"),
            )
            .child(
                press("reply", "draftReply")
                    .on_click(cx.listener(|this, _, window, cx| this.reply(window, cx)))
                    .named("draft-reply"),
            );
        let formats = FORMATS.map(|format| {
            let name = cx.text(&format!("copilot.highlight.{format}"));
            Offer::new(format, name)
        });
        let view = cx.entity();
        let format = select(
            "format",
            &self.format,
            formats.into(),
            self.doing.is_some(),
            move |format, _, cx| {
                view.update(cx, |this, cx| {
                    (this.format, this.made) = (format, None);
                    cx.notify();
                });
            },
        );
        let outputs = self.notice.highlight_outputs.iter().flatten();
        let mut outputs = outputs.map(|made| (made.id.clone(), made.format.clone()));
        let saved = outputs.find(|(_, format)| *format == self.format);
        let make = match saved.or_else(|| self.made.clone()) {
            Some((id, format)) => {
                let words = cx.text("copilot.highlight.open");
                tonal(button("open-made").label(words), cx)
                    .on_click(move |_, window, cx| open(place(&id, &format), window, cx))
                    .named("open-made")
            }
            None => {
                let words = cx.text("copilot.highlight.create");
                self.held(button("create-from").primary().label(words), "create")
                    .on_click(cx.listener(|this, _, window, cx| this.create(false, window, cx)))
                    .named("create-from")
            }
        };
        let output = row()
            .flex_wrap()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(
                row()
                    .flex_auto()
                    .justify_between()
                    .gap(px(8.))
                    .says(cx.text("copilot.highlight.output"))
                    .child(format),
            )
            .child(make);
        column()
            .gap(px(12.))
            .child(actions)
            .child(output)
            .into_any_element()
    }
    fn held(&self, button: Button, name: &str) -> Button {
        button
            .loading(self.doing == Some(name))
            .disabled(self.doing.is_some())
    }
}

impl Render for Highlight {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let items = self.notice.highlight.iter().flatten().enumerate();
        let items = items.map(|(at, item)| {
            let to = format!("#{}", item.route);
            let author = SharedString::from(&item.author);
            let author = div()
                .id(("highlight", at))
                .self_to_start()
                .role(gpui::Role::Link)
                .aria_label(author.clone())
                .tab_index(0)
                .cursor_pointer()
                .text_color(paint.primary)
                .font_weight(MEDIUM)
                .hover(|author| author.underline())
                .child(author)
                .on_click(move |_, window, cx| open_link(&to, window, cx));
            column()
                .gap(px(2.))
                .child(author)
                .child(SharedString::from(&item.excerpt))
        });
        let items = column().gap(px(6.)).children(items);
        let makes = self.notice.highlight_revision.is_some();
        let makes = makes.then(|| self.makes(cx));
        let hide = |name: &'static str, later: bool, cx: &mut Context<Self>| {
            let label = cx.text(&format!("copilot.highlight.{name}"));
            self.held(small_button(name).ghost().px(px(8.)).worded(label), name)
                .text_color(cx.paint().primary)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.hide(name, later, window, cx);
                }))
                .named(name)
        };
        let hides = row()
            .flex_wrap()
            .gap(px(8.))
            .child(hide("snooze", true, cx))
            .child(hide("dismiss", false, cx));
        column()
            .w_full()
            .gap(px(12.))
            .child(items)
            .children(makes)
            .child(hides)
            .children(self.wrong.clone().map(|why| wrong(why, cx)))
    }
}
