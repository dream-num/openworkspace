//! Where the person writes: the question, the files and sources it goes with, and the skills, sources and projects
//! that `@` offers. Enter sends, Shift and Enter begin a new line.

use crate::{
    attach::{Attached, File},
    computer::{Answerer, Computer},
    dictate::Dictates,
    editors::{Editor, Follows},
    mention::Offers,
    mode::Mode,
    on_screen::OnScreen,
    plus::Adds,
    sources::{self, Kept, Source},
};
use gpui::{
    AnyElement, AppContext, BoxShadow, ClipboardEntry, ClipboardItem, Context, Entity,
    EventEmitter, ExternalPaths, FocusHandle, Focusable, IntoElement, ParentElement, Render,
    SharedString, Styled, StyledText, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{
        Enter, Escape, IndentInline, InputEvent, MoveDown, MoveRight, MoveUp, Textarea,
        TextareaState,
    },
};
use ows_api::{
    copilot::{SkillList, SkillListInput, UploadPrepareOutput, skill_get::Skill as Skill2},
    models::{VoiceGet, VoiceGetInput, VoiceGetOutput},
};
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Named, Paints, Route, Sides, Words, Workspace,
    beside::{self, Now},
    look::over,
    palette::Paint,
    parts::{column, glyph, row, shade, symbol},
    picture,
    tip::Tip,
    voice::{Clip, Recorded, Recorder},
};
use std::sync::{Arc, Mutex};

/// How large the round buttons are.
const ROUND: f32 = 32.;

/// What the composer asks of the conversation around it.
pub enum Wish {
    Send(Box<Message>),
    /// What the person said to their agent, as a recording.
    Say(Clip),
    Stop,
}
/// A shortcut whose answer keeps to one thing: the workspace checks what it reads and how it answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Chat(&'static str),
    Mail(&'static str),
    Doc(&'static str),
    /// What is offered of the app that is open. The workspace answers it from that app alone, and changes nothing.
    Starter(&'static str),
}

/// A question on its way.
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub prompt: String,
    pub files: Vec<File>,
    pub sources: Vec<Source>,
    /// What it is about, of what the person had open.
    pub about: Option<OnScreen>,
    pub action: Option<Action>,
    /// How it was put, where it was not written.
    pub input: Option<String>,
    /// The conversation it goes to, once there is one.
    pub session: Option<String>,
}

pub struct Composer {
    pub field: Entity<TextareaState>,
    pub files: Vec<Attached>,
    pub sources: Vec<Source>,
    /// The conversation that is open. A new one has none before its first question.
    pub session: Option<String>,
    /// Where the files of the conversation go, once it was asked for.
    pub place: Arc<Mutex<Option<UploadPrepareOutput>>>,
    /// Whether an answer is being written: then a word goes to it, and there is something to stop.
    pub busy: bool,
    /// Whether a question is on its way, which the workspace has not taken yet.
    pub sending: bool,
    /// Why nothing can be asked, where that is so.
    pub closed: Option<SharedString>,
    /// What the field is called, and what it says while it is empty.
    asks: SharedString,
    shows: SharedString,
    /// The kind of file that the question names as one to make, and what came before the question.
    pub editor: Option<Editor>,
    pub follows: Follows,
    /// Takes what the person says, in their own thread with their agent.
    recorder: Option<Entity<Recorder>>,
    /// Who turns it into words, and in which language.
    voice: Option<VoiceGetOutput>,
    /// Puts what the person says into the field, everywhere else.
    pub dictates: Option<Dictates>,
    /// Whether questions are words alone.
    pub plain: bool,
    /// What the questions are about, of what the person had open. It stays for the conversation.
    pub about: Option<OnScreen>,
    /// The projects the last question was about, and the question after which the person left them.
    pub kept: Option<Kept>,
    pub left: Option<String>,
    /// What the person had open before they came here, and its address. Beside another app it is what they look at now.
    pub before: Option<(Route, Option<OnScreen>)>,
    /// The person removed the open chat from the side panel for this conversation.
    pub omit_chat: bool,
    pub beside: Option<Entity<Now>>,
    skills: Vec<Skill2>,
    known: Vec<Source>,
    /// What `@` offers where it was written.
    pub offers: Offers,
    /// The menu of what can be added, while it is open, and what of its lists is read: false while they are waited for,
    /// true where they could not be, the skills first.
    pub adds: Option<Adds>,
    pub unread: (Option<bool>, Option<bool>),
    /// Whether the press that is on its way closed that menu, and whether it is on the button that opens it.
    pub just_closed: bool,
    pub closes: bool,
    /// The program on one of the person's computers that answers in place of the organization's model, where there is
    /// one.
    pub answerer: Answerer,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Wish> for Composer {}
impl Focusable for Composer {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Composer {
    pub fn new(mode: &Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::plus::keys(cx);
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 10)
                .submit_on_enter(true)
        });
        let typed = cx.subscribe(&field, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                let text = this.text(cx);
                if let Some(dictates) = &mut this.dictates {
                    dictates.edited(&text);
                }
                // A name that was changed or taken out is no editor any more.
                if this.editor(cx).is_none() {
                    this.editor = None;
                }
                this.offer(cx);
            }
        });
        let mut this = Self {
            field,
            files: vec![],
            sources: vec![],
            session: None,
            place: Arc::default(),
            busy: false,
            sending: false,
            closed: None,
            asks: SharedString::default(),
            shows: SharedString::default(),
            editor: None,
            follows: Follows::default(),
            recorder: None,
            voice: None,
            dictates: None,
            plain: mode.is_plain(),
            about: None,
            kept: None,
            left: None,
            before: None,
            omit_chat: false,
            beside: None,
            skills: vec![],
            known: vec![],
            offers: Offers::default(),
            adds: None,
            unread: (Some(false), Some(false)),
            just_closed: false,
            closes: false,
            answerer: Answerer::default(),
            _subscriptions: vec![typed],
        };
        if *mode == Mode::Private {
            this.take_voice(cx);
        } else if !this.plain {
            this.dictates = Some(Dictates::new(&this.field, window, cx));
        }
        let kinds = &[
            "copilot.skill.",
            "knowledge.",
            "automation.connect",
            "models.",
        ];
        let changed = cx.follow(kinds, Self::read);
        this._subscriptions.push(changed);
        if *mode == Mode::Open {
            let computer = Computer::of(cx);
            this._subscriptions
                .push(cx.observe(&computer, |_, _, cx| cx.notify()));
            this.answerer = Answerer::of(computer);
            this._subscriptions
                .push(cx.observe_global::<Workspace>(Self::look_back));
            this.look_back(cx);
        }
        this.read(cx);
        this
    }

    /// Lets the person say something in place of writing it.
    fn take_voice(&mut self, cx: &mut Context<Self>) {
        let recorder = cx.new(Recorder::new);
        let wait = cx.text("copilot.loading");
        recorder.update(cx, |it, cx| it.forbid(Some(wait), cx));
        let heard = cx.subscribe(&recorder, |_, _, event, cx| match event {
            Recorded::Changed => cx.notify(),
            Recorded::Send(clip) => cx.emit(Wish::Say(clip.clone())),
        });
        self._subscriptions.push(heard);
        self.recorder = Some(recorder);
    }

    /// Whether what is said can be turned into words here, and how long it may be.
    fn hears(&mut self, answer: Answer<VoiceGetOutput>, cx: &mut Context<Self>) {
        let Some(recorder) = self.recorder.clone() else {
            return;
        };
        let why = match &answer {
            Ok(voice) if voice.state == "ready" && voice.engine.as_deref() == Some("server") => {
                None
            }
            Ok(voice) => Some(match &voice.reason {
                Some(reason) => SharedString::from(reason),
                None => cx.text("copilot.hear.unavailable"),
            }),
            Err(error) => Some(cx.problem(error)),
        };
        recorder.update(cx, |it, cx| {
            if let Ok(voice) = &answer {
                it.longest(voice.max_seconds.clamp(1, 3600) as u32);
            }
            it.forbid(why, cx);
        });
        self.voice = answer.ok();
    }

    /// The language the person speaks, where they have set one.
    pub fn language(&self) -> Option<&str> {
        self.voice.as_ref()?.language.as_deref()
    }

    /// What became of what the person said. What did not arrive stays, to be sent again.
    pub fn said(&mut self, trouble: Option<CallError>, cx: &mut Context<Self>) {
        if trouble.is_none() {
            self.sources.clear();
        }
        if let Some(recorder) = &self.recorder {
            recorder.update(cx, |it, cx| it.sent(trouble, cx));
        }
        cx.notify();
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        // What is read already stays while it is read again.
        for unread in [&mut self.unread.0, &mut self.unread.1] {
            if *unread == Some(true) {
                *unread = Some(false);
            }
        }
        if self.recorder.is_some() {
            let input = VoiceGetInput {
                r#use: crate::voice::USE.into(),
                ..Default::default()
            };
            cx.call::<VoiceGet>(input, Self::hears);
        }
        cx.read::<SkillList>("", SkillListInput {}, |this, answer, cx| {
            this.unread.0 = this.unread.0.map(|_| true);
            if let Ok(skills) = answer {
                this.skills = skills.into_iter().filter(|skill| skill.active).collect();
                this.unread.0 = None;
            }
            cx.notify();
        });
        let language = cx.language();
        cx.work(
            move |api| sources::read(&api, language),
            |this, answer, cx| {
                this.unread.1 = this.unread.1.map(|_| true);
                if let Ok(known) = answer {
                    this.known = known;
                    this.unread.1 = None;
                }
                cx.notify();
            },
        );
    }

    pub fn skills(&self) -> &[Skill2] {
        &self.skills
    }
    /// What a question can be limited to, of the workspace and of the accounts that are connected.
    pub fn known(&self) -> &[Source] {
        &self.known
    }
    pub fn text(&self, cx: &gpui::App) -> String {
        self.field.read(cx).value().to_string()
    }
    /// What the field is called, which it also says while it is empty and has nothing to propose.
    pub fn hint(&mut self, hint: SharedString, cx: &mut Context<Self>) {
        self.asks = hint;
        cx.notify();
    }
    fn show_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shows = self.example(cx).unwrap_or_else(|| self.asks.clone());
        if self.shows != shows {
            self.shows = shows.clone();
            self.field
                .update(cx, |field, cx| field.set_placeholder(shows, window, cx));
        }
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }
    /// Puts words into the field, in place of what is there.
    pub fn write(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.field.update(cx, |field, cx| {
            let end = text.len();
            field.set_value(text, window, cx);
            field.set_selected_range(end..end, cx);
            field.focus(window, cx);
        });
        self.offers.leave();
        cx.notify();
    }
    /// Adds words after what the person has written already.
    pub fn add(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.text(cx);
        let gap = if before.trim().is_empty() { "" } else { "\n" };
        self.write(&format!("{}{gap}{text}", before.trim_end()), window, cx);
    }
    /// Begins with another conversation, or a new one.
    pub fn turn_to(
        &mut self,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.session = session;
        self.answerer.picked = None;
        self.answerer.asked();
        self.place = Arc::default();
        self.files.clear();
        self.sources.clear();
        self.about = None;
        self.omit_chat = false;
        self.kept = None;
        self.left = None;
        self.editor = None;
        self.settle();
        self.write("", window, cx);
    }

    /// The projects the next question is about without naming one.
    pub fn stays_with(&self) -> &[Source] {
        match &self.kept {
            Some(kept) if self.left.as_ref() != Some(&kept.run) => &kept.projects,
            _ => &[],
        }
    }
    pub fn about_projects(&self) -> bool {
        !self.stays_with().is_empty() || self.sources.iter().any(Source::is_project)
    }

    /// What the question is about, or could be about.
    pub fn seen(&self) -> Option<&OnScreen> {
        let before = self.before.as_ref().and_then(|(_, seen)| seen.as_ref());
        self.about.as_ref().or(before)
    }

    /// What the app beside the panel brings.
    pub fn of_app(&self, cx: &gpui::App) -> Option<beside::Offers> {
        self.beside.as_ref()?.read(cx).offered().cloned()
    }

    /// Why no file can be added now.
    pub fn closed_to_files(&self, cx: &gpui::App) -> Option<SharedString> {
        let id = if self.about_projects() {
            "copilot.project.conflict"
        } else if !self.sources.is_empty() {
            "copilot.source.removeSources"
        } else if self.busy {
            "copilot.steerPlaceholder"
        } else {
            return None;
        };
        Some(cx.text(id))
    }

    pub fn message(&self, cx: &gpui::App) -> Option<Message> {
        let text = self.text(cx);
        let files: Option<Vec<_>> = self.files.iter().map(Attached::ready).collect();
        // A file still on its way holds the question back.
        let files = files?;
        let prompt = match text.trim() {
            "" if files.is_empty() => return None,
            "" => cx.text("copilot.attachments.defaultPrompt").to_string(),
            text => match self.editor(cx) {
                Some(editor) => editor.without_sign(text),
                None => text.to_owned(),
            },
        };
        // A project whose name was taken out of the question is no longer meant.
        let meant = |source: &&Source| !source.is_project() || prompt.contains(&source.mention());
        let mut sources: Vec<_> = self.sources.iter().filter(meant).cloned().collect();
        if !sources.iter().any(Source::is_project) {
            sources.extend_from_slice(self.stays_with());
        }
        // An answer from chosen sources alone is not about what was open.
        let about = self
            .question_about(cx)
            .filter(|_| sources.is_empty())
            .cloned();
        let place = self.place.lock().unwrap();
        let begun = place.as_ref().map(|place| place.conversation.clone());
        let spoken = self.dictates.as_ref().is_some_and(|it| it.spoken);
        Some(Message {
            sources,
            about,
            session: self.session.clone().or(begun),
            prompt,
            files,
            input: spoken.then(|| "voice".to_owned()),
            ..Default::default()
        })
    }

    /// Nothing that was said waits any more.
    fn settle(&mut self) {
        if let Some(dictates) = &mut self.dictates {
            dictates.settle();
        }
    }

    /// Whether what stands here can be sent now. A question that is on its way is waited for, and an answer that is
    /// being written takes words alone: until then everything stays where it is.
    fn may_send(&self, cx: &gpui::App) -> bool {
        let words_alone = self.files.is_empty() && self.sources.is_empty();
        self.closed.is_none()
            && !self.sending
            && (!self.busy || words_alone)
            && !self.is_barred(cx)
            && !self.is_editor_alone(cx)
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_send(cx) {
            return;
        }
        if let Some(message) = self.message(cx) {
            self.settle();
            self.files.clear();
            self.sources.clear();
            self.editor = None;
            self.write("", window, cx);
            cx.emit(Wish::Send(Box::new(message)));
        }
    }

    fn paste(&mut self, item: &ClipboardItem, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let files = item.entries.iter().find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        });
        if self.plain {
            // A picture on the clipboard goes nowhere. Words are the field's.
            return files.is_some();
        }
        if let Some(files) = files {
            self.attach(files, window, cx);
            return true;
        }
        // Words that were copied with a picture of them are pasted as words.
        if item.text().is_some_and(|text| !text.trim().is_empty()) {
            return false;
        }
        self.attach_pictures(&picture::pasted(item), window, cx) > 0
    }

    fn buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let recorder = self.recorder.clone();
        if let Some(recorder) = recorder.as_ref().filter(|it| it.read(cx).is_busy()) {
            return recorder.clone().into_any_element();
        }
        let voice = match (recorder, &self.dictates) {
            (Some(recorder), _) => Some(recorder.into_any_element()),
            (None, Some(dictates)) => Some(self.microphone(dictates, cx)),
            (None, None) => None,
        };
        if let Some(dictates) = &self.dictates
            && dictates.is_busy(cx)
        {
            return row().children(voice).into_any_element();
        }
        let ready = self.message(cx).is_some() && self.may_send(cx);
        let send = if self.busy && !ready {
            let paint = cx.paint();
            let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
            let look = ButtonCustomVariant::new(cx)
                .color(ground)
                .foreground(ink)
                .hover(over(ink, 0.14, ground))
                .active(over(ink, 0.14, ground));
            Button::new("stop")
                .custom(look)
                .bg(ground)
                .size(px(ROUND))
                .p_0()
                .rounded_full()
                .icon(symbol("stop_circle").min_size(px(20.)))
                .accessibility_label(cx.text("copilot.stop"))
                .tip(cx.text("copilot.stop"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Wish::Stop)))
                .named("stop")
        } else {
            let paint = cx.paint();
            let send = Button::new("send");
            // With nothing to send it is gray, and not a paler shade of what can be pressed.
            let send = match ready {
                true => send.primary(),
                false => send
                    .ghost()
                    .bg(paint.surface_container_highest)
                    .text_color(paint.on_surface.opacity(0.38)),
            };
            send.size(px(ROUND))
                .p_0()
                .rounded_full()
                .icon(glyph("arrow_upward"))
                .accessibility_label(cx.text("copilot.send"))
                .tip(cx.text("copilot.send"))
                .disabled(!ready)
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                .named("send")
        };
        // As on the page: what is added stands at the left, how it is said and sent at the right.
        row()
            .relative()
            .min_h(px(ROUND))
            .justify_between()
            .child(self.row_measured(cx))
            .child(row().children((!self.plain).then(|| self.plus(cx))))
            .child(
                row()
                    .gap(px(6.))
                    .children(self.answerer_button(cx))
                    .children(voice)
                    .child(div().relative().child(send)),
            )
            .into_any_element()
    }
}

/// The field is the main thing of the page: it is lifted, with a ring of the pack's own color around it while the person
/// writes. Beside an app it lies flatter.
fn lies(paint: &Paint, writes: bool, beside: bool) -> Vec<BoxShadow> {
    let ink = paint.on_surface;
    match (beside, writes) {
        (true, false) => vec![shade(1., 2., ink.opacity(0.05))],
        (true, true) => vec![shade(2., 8., ink.opacity(0.08))],
        (false, false) => vec![shade(3., 14., ink.opacity(0.06))],
        (false, true) => {
            let mut ring = shade(0., 0., paint.primary.opacity(0.1));
            ring.spread_radius = px(3.);
            vec![ring]
        }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let writes = self.focus_handle(cx).is_focused(window);
        if let Some(why) = &self.closed {
            return div()
                .relative()
                .p(px(12.))
                .rounded(px(12.))
                .bg(paint.surface_container_low)
                .text_color(paint.on_surface_variant)
                .says(why.clone())
                .named("closed")
                .into_any_element();
        }
        self.show_hint(window, cx);
        let view = cx.entity();
        let field = Textarea::new(&self.field)
            .appearance(false)
            .bordered(false)
            // The box has the room around the words: they begin right over the button.
            .xsmall()
            .mx(px(-4.))
            .aria_label(self.asks.clone())
            .on_paste(move |item, window, cx| {
                view.update(cx, |this, cx| this.paste(item, window, cx))
            });
        let ground = paint.primary_container;
        let beside = self.beside.is_some();
        // The words of the page's own field are larger than those beside an app.
        let (size, line) = if beside { (14., 22.) } else { (16., 24.) };
        let field = field.text_size(px(size)).line_height(px(line));
        // What an editor could make follows its name, where nothing else does yet. The words are as high as they are,
        // and what is written lies over them, on the same lines.
        let proposed = self.example(cx).filter(|_| self.is_editor_alone(cx));
        let proposed = proposed.map(|example| {
            let written = self.text(cx);
            let looks = [
                (0..written.len(), gpui::transparent_black().into()),
                (
                    written.len()..written.len() + example.len(),
                    paint.on_surface_variant.opacity(0.78).into(),
                ),
            ];
            div()
                .w_full()
                .text_size(px(size))
                .line_height(px(line))
                .child(StyledText::new(format!("{written}{example}")).with_highlights(looks))
        });
        let lies_over = proposed.is_some();
        let field = div()
            .when(lies_over, |field| {
                field.absolute().top_0().at_start().at_end()
            })
            .child(field);
        let boxed = column()
            .relative()
            .map(|boxed| match beside {
                true => boxed.pt(px(12.)).pb(px(10.)).ps(px(14.)).pe(px(10.)),
                false => boxed.p(px(16.)),
            })
            .gap(px(8.))
            .bg(paint.surface)
            .border_1()
            .border_color(if writes {
                paint.primary
            } else {
                over(paint.outline_variant, 0.85, paint.surface)
            })
            .rounded(px(24.))
            .shadow(lies(&paint, writes, beside))
            .drag_over::<ExternalPaths>(move |frame, _, _, _| frame.bg(ground))
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                if !this.plain {
                    this.attach(dropped.paths().to_vec(), window, cx);
                }
            }))
            .children(self.attached(window, cx))
            .children(self.limits(cx))
            .children(self.scope(cx))
            .children(self.screen(cx))
            .child(
                div()
                    .relative()
                    .w_full()
                    .children(proposed)
                    .child(field)
                    .named("field"),
            )
            .children(self.tidied(cx))
            .child(self.buttons(cx))
            .children(self.offered(cx))
            .children(self.adding(cx))
            .child(ows_ui::clear::composer())
            .named("composer");
        div()
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.walk(-1, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.walk(1, cx)))
            .capture_action(cx.listener(|this, _: &MoveRight, window, cx| {
                if this.take_example(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, enter: &Enter, window, cx| {
                // Enter goes no further: the field would hand it on, and the system write a line break of its own.
                if !enter.shift {
                    if !this.take(window, cx) {
                        this.submit(window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                // Tab goes on to the buttons, as everywhere else.
                if !this.take(window, cx) {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.leave_offers(cx) {
                    cx.stop_propagation();
                }
            }))
            .child(boxed)
            .into_any_element()
    }
}
