//! The questions of a form as they are built: `modules/forms/client/FormBuilder.tsx` of the page. All cards are fields
//! that can be written in at once, in a list that draws only those that are seen.

mod assistant;
mod body;
mod cards;
mod dialogs;
mod drag;
mod edit;
mod header;
mod media;
mod rail;
mod rich;
mod rules;
mod theme;
mod written;

use crate::{
    model::{self, Theme},
    one::Held,
};
pub(crate) use assistant::prompt;
pub(crate) use dialogs::preview;
pub(crate) use edit::look;
pub(crate) use media::busy_line;

use assistant::Assistant;
use edit::{Card, Draft, Spot};
use futures_channel::oneshot;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, IntoElement, KeyBinding,
    ListAlignment, ListOffset, ListState, Pixels, Render, SharedString, Size, Subscription, Task,
    Window, actions, div, list, prelude::*, px,
};
use gpui_component::{
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::{Capability, forms::PolicyGet, localization::PreferencesGet};
use ows_ui::{
    Calls, Named, Paints, Sides, Words, main_key,
    pane::{Pane, Room},
    parts::{measured, toast_problem, toast_with},
};
use serde_json::json;
use std::{collections::HashMap, rc::Rc, time::Duration};
use written::{Changed, Dress, Written};

actions!(form_builder, [Save, Away]);
const CONTEXT: &str = "FormBuilder";
/// How long nobody types before the server gets the form, as on the page.
const PAUSE: Duration = Duration::from_millis(1200);
/// Fields of cards that were seen once are given up beyond this many.
const FIELDS: usize = 600;
/// Up to this width the tools lie along the lower edge.
const NARROW: Pixels = px(720.);

pub fn keys(cx: &mut App) {
    written::keys(cx);
    cx.bind_keys([
        KeyBinding::new(main_key!("s"), Save, Some(CONTEXT)),
        KeyBinding::new("escape", Away, Some(CONTEXT)),
    ]);
}

/// Whether the server has what was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    Saved,
    Dirty,
    /// It is on its way.
    Sent,
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Head,
    Section(String),
    /// A question or a block, with the section it is in.
    Card(String, String),
    /// What the agent proposes, behind the card it was asked at.
    Assistant,
    /// Adds a question to a section.
    Add(String),
    End,
}
impl Line {
    /// The card that is active here.
    fn is(&self, id: &str) -> bool {
        matches!(self, Self::Section(own) | Self::Card(_, own) if own == id)
    }
}

enum Field {
    Written(Entity<Written>),
    Plain(Entity<InputState>),
}
impl Field {
    fn writes(&self, window: &Window, cx: &App) -> bool {
        match self {
            Self::Written(field) => field.read(cx).focus.contains_focused(window, cx),
            Self::Plain(field) => {
                let focus = gpui::Focusable::focus_handle(field.read(cx), cx);
                focus.is_focused(window)
            }
        }
    }
}

/// What is unfolded in a question, where the person said so. Otherwise it is what there is something in.
#[derive(Clone, Copy, Debug, Default)]
struct Unfolds {
    text: Option<bool>,
    rules: Option<bool>,
    branches: Option<bool>,
    /// Only files of some kinds.
    uploads: Option<bool>,
    key: bool,
}

pub struct Builder {
    held: Entity<Held>,
    can_edit: bool,
    draft: Draft,
    /// The theme without its picture, for each of the many fields.
    look: Rc<Theme>,
    /// Counts what was changed. What comes back from the server is taken over only when nobody typed meanwhile.
    edits: usize,
    dirty: bool,
    busy: bool,
    waits: Vec<oneshot::Sender<bool>>,
    /// The person asked to save, and hears that it is done.
    asked: bool,
    timer: Option<Task<()>>,
    /// What the card at the top says about saving: that it is done, or why not.
    said: Option<Result<SharedString, SharedString>>,
    /// The card with the accent at its side: a question, a block or a section.
    active: Option<String>,
    /// The text whose tools are shown.
    writes: Option<Spot>,
    fields: HashMap<Spot, (Field, Vec<Subscription>)>,
    unfolds: HashMap<String, Unfolds>,
    /// The card whose title is written in once it is drawn, and the same for the panel of the agent: whether it is
    /// written in, or only come to.
    begins: Option<String>,
    comes: Option<bool>,
    /// The question whose menu is open.
    menu: Option<String>,
    lines: Vec<Line>,
    /// What each line has the focus in, so that it is drawn while somebody writes in it out of sight.
    spots: HashMap<String, FocusHandle>,
    list: ListState,
    room: Size<Pixels>,
    pane: Pane,
    shows_theme: bool,
    /// Whether the agent can be asked here.
    can_suggest: bool,
    assistant: Option<Assistant>,
    /// The largest file that anyone may add, in MB.
    largest: Option<u64>,
    /// The organization's, for a new amount.
    currency: String,
    /// The colors of the template that the form was made from.
    own_look: Option<header::Look>,
    drag: Option<drag::Drag>,
    /// A button of the mouse is down. Until it is up nothing moves under it.
    pressed: bool,
    touched: Option<String>,
    focus: FocusHandle,
    _heard: Vec<Subscription>,
}

impl Builder {
    pub fn new(held: Entity<Held>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let of = held.read(cx);
        let (draft, can_edit) = (Draft::of(&of.form), of.can_edit);
        let heard = vec![
            cx.observe_in(&held, window, |this, _, _, cx| this.follow(cx)),
            cx.follow(&["forms.form."], Self::read_again),
        ];
        if can_edit {
            cx.usable(model::Suggest::ID, |this, is_there, cx| {
                this.can_suggest = is_there;
                cx.notify();
            });
            cx.call::<PolicyGet>(Default::default(), |this, answer, cx| {
                let most = answer
                    .ok()
                    .and_then(|policy| policy.upload_max_bytes["value"].as_f64());
                this.largest = most.map(|bytes| (bytes as u64 / (1024 * 1024)).max(1));
                cx.notify();
            });
            cx.call::<PreferencesGet>(Default::default(), |this, answer, _| {
                let own = answer
                    .ok()
                    .and_then(|answer| answer.context.default_currency);
                this.currency = own.unwrap_or_else(|| edit::CURRENCY.into());
            });
        }
        Self {
            active: draft.questions.first().map(|one| one.id.clone()),
            held,
            can_edit,
            draft,
            look: Rc::default(),
            edits: 0,
            dirty: false,
            busy: false,
            waits: vec![],
            asked: false,
            timer: None,
            said: None,
            writes: None,
            fields: HashMap::new(),
            unfolds: HashMap::new(),
            begins: None,
            comes: None,
            menu: None,
            lines: vec![],
            spots: HashMap::new(),
            list: ListState::new(0, ListAlignment::Top, px(600.)),
            room: Size::default(),
            pane: Pane::kept("forms-theme", Self::THEME, cx),
            shows_theme: false,
            can_suggest: false,
            assistant: None,
            largest: None,
            currency: edit::CURRENCY.into(),
            own_look: None,
            drag: None,
            pressed: false,
            touched: None,
            focus: cx.focus_handle(),
            _heard: heard,
        }
    }
    const THEME: Room = Room {
        least: 280.,
        usual: 340.,
        most: 480.,
        content: 360.,
    };

    /// The form's name as it is typed.
    pub fn called(&self, cx: &App) -> SharedString {
        match self.draft.title.trim() {
            "" => self.held.read(cx).form.title.clone().into(),
            title => title.replace('\n', " ").into(),
        }
    }
    /// The form's own color, as it is chosen here.
    pub fn accent(&self) -> gpui::Hsla {
        // What is drawn here was not drawn yet where the answers are looked at first.
        crate::said::accent(&self.draft.theme)
    }
    pub fn shows_theme(&self) -> bool {
        self.shows_theme
    }
    pub fn turn_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shows_theme = !self.shows_theme;
        if self.shows_theme && self.own_look.is_none() {
            self.read_own_look(cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    // ------------------------------------------------------------------------------------------------ saving

    pub fn saving(&self) -> Saving {
        match (self.busy, self.dirty) {
            (true, _) => Saving::Sent,
            (_, true) => Saving::Dirty,
            _ => Saving::Saved,
        }
    }
    /// Saves what is not saved yet. The answer says whether the server has it.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        if self.saving() == Saving::Saved {
            return Task::ready(true);
        }
        let (tell, told) = oneshot::channel();
        self.waits.push(tell);
        if !self.busy {
            self.send(window, cx);
        }
        cx.spawn(async move |_, _| told.await.unwrap_or(false))
    }
    /// The person saves, and hears of it.
    fn save_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit {
            return;
        }
        self.asked = true;
        if !self.busy {
            self.send(window, cx);
        }
    }
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        self.said = None;
        self.timer = None;
        let edits = self.edits;
        let input = self.draft.sent(&self.held.read(cx).form);
        cx.call_in::<model::Update>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(form) => {
                    if this.edits == edits {
                        this.draft = Draft::of(&form);
                        this.dirty = false;
                    }
                    this.held.update(cx, |held, cx| {
                        held.form = form;
                        cx.notify();
                    });
                    if !this.dirty {
                        this.answer(true);
                        if std::mem::take(&mut this.asked) {
                            this.said = Some(Ok(cx.text("forms.builder.savedNotice")));
                        }
                    } else if this.asked || !this.waits.is_empty() {
                        this.send(window, cx);
                    } else {
                        this.wait(window, cx);
                    }
                }
                // What stands in the way is said until something is changed, and is not tried again by itself.
                Err(error) => {
                    if !this.waits.is_empty() {
                        toast_problem(&error, window, cx);
                    }
                    this.said = Some(Err(cx.problem(&error)));
                    this.asked = false;
                    this.answer(false);
                }
            }
            cx.notify();
        });
        cx.notify();
    }
    fn answer(&mut self, saved: bool) {
        for tell in self.waits.drain(..) {
            let _ = tell.send(saved);
        }
    }
    /// Saves by itself once nobody types.
    fn wait(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let is_wrong = matches!(this.said, Some(Err(_)));
                if this.dirty && !this.busy && !is_wrong && this.drag.is_none() {
                    this.send(window, cx);
                }
            });
        }));
    }
    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edits += 1;
        self.dirty = true;
        self.said = None;
        self.wait(window, cx);
        cx.notify();
    }
    /// Changes the form. What is not to be edited stays.
    fn change<T>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Draft) -> T,
    ) -> Option<T> {
        if !self.can_edit {
            return None;
        }
        let done = change(&mut self.draft);
        self.changed(window, cx);
        Some(done)
    }
    /// Changes one question. Choices that the agent proposes for how it was are gone.
    fn change_question(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut model::Question),
    ) {
        if matches!(&self.assistant, Some(one) if one.is_for(id)) {
            self.assistant = None;
        }
        self.change(window, cx, |draft| draft.question_mut(id).map(change));
    }
    /// Somebody else saved the form, such as its settings.
    /// Somebody else changed the form, or an agent did. What is being changed here stays: the server says so when it
    /// is saved.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        if self.saving() != Saving::Saved {
            return;
        }
        let (id, edits) = (self.held.read(cx).form.id.clone(), self.edits);
        cx.call::<model::Get>(json!({ "id": id }), move |this, answer, cx| {
            let Ok(read) = answer else {
                return;
            };
            let known = this.held.read(cx).form.version;
            let form = read.form.filter(|form| form.version > known);
            if let Some(form) = form
                && this.saving() == Saving::Saved
                && this.edits == edits
            {
                this.held.update(cx, |held, cx| {
                    held.form = form;
                    held.can_edit = read.can_edit;
                    held.can_read = read.can_read_responses;
                    cx.notify();
                });
            }
        });
    }
    fn follow(&mut self, cx: &mut Context<Self>) {
        let held = self.held.read(cx);
        self.can_edit = held.can_edit;
        if !self.dirty && !self.busy {
            let fresh = Draft::of(&held.form);
            if fresh != self.draft {
                self.draft = fresh;
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------------------------------------------ fields

    /// The field of a title or of a description, made when it is first seen.
    fn written(
        &mut self,
        spot: &Spot,
        (name, label, hint): (String, &str, Option<&str>),
        form: written::Form,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Written> {
        let dress = Dress {
            form,
            theme: self.look.clone(),
            off: !self.can_edit,
            tools: self.writes.as_ref() == Some(spot),
        };
        if !self.fields.contains_key(spot) {
            let words = (cx.text(label), hint.map(|hint| cx.text(hint)));
            let field = cx.new(|cx| Written::new(words, dress.clone(), window, cx));
            let focus = field.read(cx).focus.clone();
            let (of, seen, left) = (spot.clone(), spot.clone(), spot.clone());
            let heard = vec![
                cx.subscribe_in(
                    &field,
                    window,
                    move |this, field, _: &Changed, window, cx| {
                        let (words, format) = field.read(cx).said();
                        if this.draft.written(&of) != (words.clone(), format.clone()) {
                            this.draft.rewrite(&of, words, format);
                            this.changed(window, cx);
                        }
                    },
                ),
                cx.on_focus_in(&focus, window, move |this, _, cx| this.stand(&seen, cx)),
                cx.on_focus_out(&focus, window, move |this, _, _, cx| {
                    if !this.pressed && this.writes.as_ref() == Some(&left) {
                        this.writes = None;
                    }
                    cx.notify();
                }),
            ];
            self.keep(spot, Field::Written(field), heard, window, cx);
        }
        let Some((Field::Written(field), _)) = self.fields.get(spot) else {
            unreachable!("a title is always a text with looks");
        };
        let field = field.clone();
        let text = self.draft.written(spot);
        field.update(cx, |field, cx| {
            field.dress(name, dress);
            if !field.focus.contains_focused(window, cx) && field.said() != text {
                field.set(&text, window, cx);
            }
        });
        field
    }
    /// A plain field of one line.
    fn plain(
        &mut self,
        spot: &Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if !self.fields.contains_key(spot) {
            let counts = spot.counts();
            let hint = match spot {
                Spot::Rule(_, edit::Rule::Pattern) => {
                    cx.text("forms.builder.valPatternPlaceholder")
                }
                _ => SharedString::default(),
            };
            let field = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .validate(move |typed, _| {
                        !counts || typed.is_empty() || typed == "-" || typed.parse::<f64>().is_ok()
                    })
            });
            let of = spot.clone();
            let heard = cx.subscribe_in(&field, window, move |this, field, event, window, cx| {
                match event {
                    InputEvent::Change => {
                        let typed = field.read(cx).value();
                        if this.draft.read(&of) != typed.as_str() {
                            this.type_in(&of, &typed, window, cx);
                        }
                    }
                    InputEvent::Focus => this.stand(&of, cx),
                    // A number out of its bounds shows what was taken for it.
                    InputEvent::Blur => cx.notify(),
                    InputEvent::PressEnter { .. } => {}
                }
            });
            self.keep(spot, Field::Plain(field), vec![heard], window, cx);
        }
        let Some((Field::Plain(field), _)) = self.fields.get(spot) else {
            unreachable!("only titles and descriptions have looks");
        };
        let field = field.clone();
        let text = self.draft.read(spot);
        field.update(cx, |field, cx| {
            let focus = gpui::Focusable::focus_handle(field, cx);
            if !focus.is_focused(window) && field.value() != text.as_str() {
                field.set_value(text, window, cx);
            }
        });
        field
    }
    fn type_in(&mut self, spot: &Spot, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = spot.card().unwrap_or_default().to_owned();
        if matches!(&self.assistant, Some(one) if one.is_for(&id)) {
            self.assistant = None;
        }
        self.change(window, cx, |draft| draft.write(spot, typed));
    }
    fn keep(
        &mut self,
        spot: &Spot,
        field: Field,
        heard: Vec<Subscription>,
        window: &Window,
        cx: &App,
    ) {
        if self.fields.len() > FIELDS {
            self.fields.retain(|_, (field, _)| field.writes(window, cx));
        }
        self.fields.insert(spot.clone(), (field, heard));
    }

    /// Somebody writes in a field. While the mouse is pressed nothing is unfolded, so that what is under the pointer
    /// stays there until it is let go.
    fn stand(&mut self, spot: &Spot, cx: &mut Context<Self>) {
        if self.pressed {
            return;
        }
        self.writes = Some(spot.clone());
        self.activate(spot.card().map(str::to_owned));
        cx.notify();
    }
    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.pressed) {
            return;
        }
        let mut fields = self.fields.iter();
        let found = fields.find(|(_, (field, _))| field.writes(window, cx));
        self.writes = found.map(|(spot, _)| spot.clone());
        if let Some(touched) = self.touched.take() {
            self.activate(Some(touched));
        }
        cx.notify();
    }
    /// Another card is worked on. What the agent was asked at the one before is gone.
    fn activate(&mut self, card: Option<String>) {
        if card.is_some() && self.active != card {
            self.assistant = None;
            self.active = card;
        }
    }
    fn is_active(&self, id: &str) -> bool {
        self.active.as_deref() == Some(id)
    }

    // ------------------------------------------------------------------------------------------------ cards

    /// The texts that something new begins with.
    fn says(cx: &App) -> impl Fn(&str, usize) -> String + use<> {
        let language = cx.language();
        move |id, number| {
            let number = number.to_string().into();
            language.text_with(id, &[("num", number)]).to_string()
        }
    }
    /// The section that something new goes to: the one with the active card.
    fn active_section(&self) -> usize {
        let last = self.draft.sections.len().saturating_sub(1);
        let Some(id) = &self.active else {
            return last;
        };
        let place = self.draft.place(id).map(|(section, _)| section);
        place.or_else(|| self.draft.section_at(id)).unwrap_or(last)
    }
    /// Puts something new behind the active card, or at the end of the section, and begins to write in it.
    fn insert(
        &mut self,
        section: usize,
        added: Vec<Card>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = added.first().map(|card| card.id().to_owned()) else {
            return;
        };
        let after = self.active.clone();
        self.change(window, cx, |draft| {
            draft.insert(section, after.as_deref(), added)
        });
        self.begin(first, window, cx);
    }
    /// Makes a card the active one, brings it into sight, and begins to write its title anew.
    fn begin(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant = None;
        self.active = Some(id.clone());
        self.bring(&id, window, cx);
        self.begins = Some(id);
        cx.notify();
    }
    /// Its field is there as soon as the card is drawn, and so is its height.
    fn write_title(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((Field::Written(field), _)) = self.fields.get(&Spot::Title(id.into())) {
            let field = field.clone();
            field.update(cx, |field, cx| field.begin(true, window, cx));
        }
        self.bring(id, window, cx);
        cx.notify();
    }
    /// Scrolls no further than it takes to see a card.
    fn bring(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.lay(window, cx);
        if let Some(at) = self.lines.iter().position(|line| line.is(id)) {
            self.reveal(at);
        }
    }
    fn add_question(&mut self, section: usize, window: &mut Window, cx: &mut Context<Self>) {
        let new = edit::new_question(&Self::says(cx));
        self.insert(section, vec![Card::Question(Box::new(new))], window, cx);
    }
    fn duplicate(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let copy = self.change(window, cx, |draft| draft.duplicate(id));
        if let Some(copy) = copy.flatten() {
            self.begin(copy, window, cx);
        }
    }
    fn add_section(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let number = self.draft.sections.len() + 1;
        let title = Self::says(cx)("forms.builder.defaultSectionTitle", number);
        if let Some(id) = self.change(window, cx, |draft| draft.add_section(title)) {
            self.begin(id, window, cx);
        }
    }
    fn remove_section(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.draft.clone();
        let other = self.change(window, cx, |draft| draft.remove_section(id));
        if let Some(other) = other.flatten() {
            self.activate(Some(other));
            self.writes = None;
            self.can_undo(before, window, cx);
        }
    }
    /// Takes a question or a block out, and leaves the way back open for a while.
    fn remove(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((section, _)) = self.draft.place(id) else {
            return;
        };
        let before = self.draft.clone();
        self.change(window, cx, |draft| draft.remove(id));
        self.activate(Some(self.draft.sections[section].id.clone()));
        self.writes = None;
        self.focus.focus(window, cx);
        self.can_undo(before, window, cx);
    }
    /// The way back puts the form as it was: what was typed since then is kept only where nothing was.
    fn can_undo(&mut self, before: Draft, window: &mut Window, cx: &mut Context<Self>) {
        let (view, edits) = (cx.weak_entity(), self.edits);
        let back = move |window: &mut Window, cx: &mut App| {
            let before = before.clone();
            let _ = view.update(cx, |this, cx| {
                if this.edits != edits {
                    before.give_back(&mut this.draft);
                } else {
                    this.draft = before;
                }
                this.changed(window, cx);
            });
        };
        let (said, undo) = (cx.text("forms.builder.deleted"), cx.text("ui.undo"));
        toast_with(said, undo, back, window, cx);
    }
    fn step(&mut self, id: &str, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        if self.draft.next(id, down).is_some() {
            self.change(window, cx, |draft| draft.step(id, down));
            self.activate(Some(id.to_owned()));
            self.bring(id, window, cx);
        }
    }
    fn take(
        &mut self,
        from: (usize, usize),
        to: (usize, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = self.draft.ids(from.0);
        let id = ids.get(from.1).map(|id| (*id).to_owned());
        let mut moved = self.draft.clone();
        if self.can_edit && moved.take(from, to) {
            self.draft = moved;
            self.changed(window, cx);
        }
        self.activate(id);
    }

    // ------------------------------------------------------------------------------------------------ list

    /// Works out the lines. Those that stay keep their height, and so the place that is seen.
    fn lay(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let mut lines = vec![Line::Head];
        let at_card = matches!(&self.assistant, Some(one) if one.for_questions());
        let count = self.draft.sections.len();
        let active = self.active_section();
        for (at, section) in self.draft.sections.iter().enumerate() {
            if self.is_active(&section.id) || crate::said::shows(section, count) {
                lines.push(Line::Section(section.id.clone()));
            }
            let mut stands = !at_card || at != active;
            for id in self.draft.ids(at) {
                let is_active = self.is_active(id);
                lines.push(Line::Card(section.id.clone(), id.to_owned()));
                if is_active && !stands {
                    lines.push(Line::Assistant);
                    stands = true;
                }
            }
            if !stands {
                lines.push(Line::Assistant);
            }
            if self.can_edit {
                lines.push(Line::Add(section.id.clone()));
            }
        }
        lines.push(Line::End);
        if lines == self.lines {
            return;
        }
        // Line by line, so that what stays keeps its height: where a card stands is known by the heights over it.
        for (at, line) in lines.iter().enumerate() {
            while self.lines.get(at).is_some_and(|old| !lines.contains(old)) {
                self.lines.remove(at);
                self.list.splice(at..at + 1, 0);
            }
            if self.lines.get(at) == Some(line) {
                continue;
            }
            if let Some(from) = self.lines.iter().position(|old| old == line) {
                self.lines.remove(from);
                self.list.splice(from..from + 1, 0);
            }
            let id = match line {
                Line::Head => Some(""),
                Line::Section(id) | Line::Card(_, id) => Some(id.as_str()),
                _ => None,
            };
            let handle = id.map(|id| {
                let handle = self.spots.entry(id.to_owned());
                handle.or_insert_with(|| cx.focus_handle()).clone()
            });
            self.lines.insert(at, line.clone());
            self.list.splice_focusable(at..at, [handle]);
        }
        let more = lines.len()..self.lines.len();
        if !more.is_empty() {
            self.list.splice(more, 0);
            self.lines.truncate(lines.len());
        }
    }
    /// Scrolls no further than it takes to see a line. The list places what it has not drawn yet by the heights that
    /// it knows, which would be too high: there the line itself comes to the top.
    fn reveal(&self, at: usize) {
        let top = self.list.logical_scroll_top().item_ix;
        if (top..at).any(|over| self.list.bounds_for_item(over).is_none()) {
            self.list.scroll_to(ListOffset {
                item_ix: at,
                offset_in_item: px(0.),
            });
        } else {
            self.list.scroll_to_reveal_item(at);
        }
    }
    fn draw(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(line) = self.lines.get(at).cloned() else {
            return div().into_any_element();
        };
        let (content, handle) = match &line {
            Line::Head => (self.draw_head(window, cx), self.spots.get("")),
            Line::Section(id) => (self.draw_section(id, window, cx), self.spots.get(id)),
            Line::Card(_, id) => (self.draw_card(id, window, cx), self.spots.get(id)),
            Line::Assistant => (self.draw_assistant(window, cx), None),
            Line::Add(id) => (self.draw_add(id, cx), None),
            Line::End => (self.draw_end(cx), None),
        };
        if let Some(id) = self.begins.take_if(|id| line.is(id)) {
            cx.defer_in(window, move |this, window, cx| {
                this.write_title(&id, window, cx)
            });
        }
        if let Some(writes) = self.comes.take_if(|_| line == Line::Assistant) {
            cx.defer_in(window, move |this, window, cx| {
                this.come_to_assistant(writes, window, cx);
            });
        }
        let slot = self.drag.as_ref().and_then(|drag| drag.line(at));
        let accent = crate::said::accent(&self.look);
        let mark = slot.map(|_| {
            div()
                .absolute()
                .top(px(-7.))
                .at_start()
                .at_end()
                .h(px(4.))
                .rounded_full()
                .bg(accent)
                .named("drop-here")
        });
        let narrow = self.is_narrow();
        let side = if narrow { px(10.) } else { px(16.) };
        // The tools stand at the right, and as much is left free at the other side.
        let beside = !narrow && self.can_edit;
        let wide = div()
            .relative()
            .flex_1()
            .min_w_0()
            .max_w(px(768.))
            .child(content)
            .children(mark);
        let (first, last) = (at == 0, at + 1 == self.lines.len());
        div()
            .flex()
            .justify_center()
            .w_full()
            .px(side)
            .when(beside, |line| line.px(side + rail::WIDE + px(14.)))
            .when(first, |line| line.pt(px(20.)))
            .pb(px(match line {
                _ if last && narrow => 90.,
                _ if last => 72.,
                Line::Head => 14.,
                Line::Add(_) if at + 2 == self.lines.len() => 18.,
                Line::Add(_) => 14.,
                _ => 10.,
            }))
            .when_some(handle, |line, handle| line.track_focus(handle))
            .child(wide)
            .into_any_element()
    }
    fn is_narrow(&self) -> bool {
        self.room.width > px(0.) && self.room.width <= NARROW
    }

    fn away(&mut self, _: &Away, window: &mut Window, cx: &mut Context<Self>) {
        if self.stop_drag(window, cx) {
            return;
        }
        if self.assistant.is_some() {
            return self.close_assistant(window, cx);
        }
        if self.shows_theme {
            self.shows_theme = false;
            self.focus.focus(window, cx);
            return cx.notify();
        }
        cx.propagate();
    }
}

impl Render for Builder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Theme {
            accent_color: self.draft.theme.accent_color.clone(),
            background_color: self.draft.theme.background_color.clone(),
            font_style: self.draft.theme.font_style.clone(),
            typography: self.draft.theme.typography.clone(),
            ..Theme::default()
        };
        if *self.look != look {
            // Letters of another size change the height of cards out of sight as well.
            self.look = Rc::new(look);
            self.list.remeasure();
        }
        self.lay(window, cx);
        let wide = |this: &mut Self, place: Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, place) != place {
                cx.notify();
            }
        };
        let ground = crate::said::ground(&self.look, cx);
        let canvas = div()
            .relative()
            .size_full()
            .bg(ground)
            .text_color(cx.paint().on_surface)
            .child(measured(wide, cx))
            .child(
                div()
                    .size_full()
                    .child(list(self.list.clone(), cx.processor(Self::draw)).size_full())
                    .vertical_scrollbar(&self.list),
            )
            .children(self.can_edit.then(|| self.draw_rail(cx)))
            .on_drag_move(cx.listener(Self::drag_to))
            .on_drop(cx.listener(Self::drop_here))
            .named("builder-cards");
        let panel = (self.shows_theme && self.can_edit).then(|| self.draw_theme(window, cx));
        let all = self
            .pane
            .draw(|this: &mut Self| &mut this.pane, canvas, panel, cx);
        div()
            .id("form-builder")
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save_now(window, cx)))
            .on_action(cx.listener(Self::away))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.pressed = true))
            .capture_any_mouse_up(cx.listener(|this, _, window, cx| this.release(window, cx)))
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| this.release(window, cx)),
            )
            .child(all)
    }
}
