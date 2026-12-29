//! What is typed into the panel. A field shows a part of the definition and writes back what is typed; a variable in
//! it is a chip among the words, which the definition keeps as an expression.

use super::Editor;
use crate::{
    draw::{FIELD, INSET, ROUND},
    model::expression::{self, Piece, Reference},
    words,
};
use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, MouseButton, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable,
    input::{
        Enter, InlineToken, InlineTokenClickEvent, InputContent, InputEvent, Textarea,
        TextareaState,
    },
};
use ows_ui::{
    Named, Paints, Sides,
    parts::{row, symbol},
};
use serde_json::Value;
use std::rc::Rc;

type Write = Rc<dyn Fn(&mut Editor, Option<Value>, &mut Context<Editor>)>;

/// What a field takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Words with variables among them.
    Words,
    /// A text as it is, such as an expression.
    Plain,
    Number,
    /// A name others may already have, written once the person leaves the field.
    Name,
    /// Words that are no part of the definition yet, such as a link. Enter says nothing more than that it was pressed.
    Draft,
    /// JSON, written while it reads as such.
    Json,
    /// The same with every part on a line of its own, for what is long, such as a schema.
    Pretty,
}

pub struct Typed {
    state: Entity<TextareaState>,
    kind: Kind,
    /// What the definition held when the field last read or wrote it.
    shown: Value,
    write: Write,
    turn: u64,
    _typed: Subscription,
}

/// A field to draw: its name for the tour, what it takes and shows, and what it says while it is empty.
pub struct Line<'a> {
    pub key: &'a str,
    pub kind: Kind,
    pub value: Value,
    pub hint: Option<SharedString>,
    /// How many lines it shows at least. One of several takes Enter as a new line.
    pub rows: usize,
    pub high: f32,
    /// Whether it is drawn as wrong, where not what the checks say of its key decides that.
    pub wrong: Option<bool>,
}
impl Kind {
    fn is_json(self) -> bool {
        matches!(self, Self::Json | Self::Pretty)
    }
}
impl<'a> Line<'a> {
    pub fn new(key: &'a str, kind: Kind, value: Value) -> Self {
        Self {
            key,
            kind,
            value,
            hint: None,
            rows: match kind {
                Kind::Json => 3,
                Kind::Pretty => 4,
                _ => 1,
            },
            high: FIELD,
            wrong: None,
        }
    }
    pub fn wrong(mut self, wrong: bool) -> Self {
        self.wrong = Some(wrong);
        self
    }
    pub fn high(mut self, high: f32) -> Self {
        self.high = high;
        self
    }
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

fn content(kind: Kind, value: &Value, cx: &App) -> InputContent {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) if !kind.is_json() => text.clone(),
        value if kind == Kind::Pretty => serde_json::to_string_pretty(value).unwrap_or_default(),
        value => value.to_string(),
    };
    let pieces = expression::pieces(value).filter(|_| kind == Kind::Words);
    let Some(pieces) = pieces else {
        return InputContent::new(text);
    };
    let mut text = String::new();
    let mut chips = vec![];
    for piece in &pieces {
        let from = text.len();
        match piece {
            Piece::Words(words) => text.push_str(words),
            Piece::Variable(reference) => {
                let label = words::chip(reference, cx);
                text.push_str(&label);
                chips.push((
                    from..text.len(),
                    InlineToken::new(reference.written(), label),
                ));
            }
        }
    }
    let plain = InputContent::new(text);
    chips.into_iter().fold(plain, |content, (range, chip)| {
        content.clone().with_token(range, chip).unwrap_or(content)
    })
}

/// What a field holds, as the definition keeps it. Nothing where it cannot be kept, such as half a number.
fn kept(kind: Kind, before: &Value, content: &InputContent) -> Option<Option<Value>> {
    let text = content.text().to_string();
    match kind {
        Kind::Number if text.trim().is_empty() => Some(None),
        Kind::Number => serde_json::from_str::<serde_json::Number>(text.trim())
            .ok()
            .map(|number| Some(Value::Number(number))),
        Kind::Json | Kind::Pretty if text.trim().is_empty() => Some(None),
        Kind::Json | Kind::Pretty => serde_json::from_str(&text).ok().map(Some),
        Kind::Plain | Kind::Name | Kind::Draft => Some(Some(text.into())),
        // A computation stays the text it is.
        Kind::Words if !before.is_null() && expression::pieces(before).is_none() => {
            Some(Some(text.into()))
        }
        Kind::Words => Some(Some(without(content, None))),
    }
}
/// The words and the variables of a field as the definition keeps them, without the variable that begins at `gone`.
fn without(content: &InputContent, gone: Option<usize>) -> Value {
    let text = content.text().to_string();
    let words = |text: &str| (!text.is_empty()).then(|| Piece::Words(text.to_owned()));
    let mut pieces = vec![];
    let mut from = 0;
    for chip in content.tokens() {
        pieces.extend(words(&text[from..chip.range().start]));
        let read = Reference::read(chip.token().id());
        let read = read.filter(|_| Some(chip.range().start) != gone);
        pieces.extend(read.map(Piece::Variable));
        from = chip.range().end;
    }
    pieces.extend(words(&text[from..]));
    expression::value(&pieces).into()
}

/// How high a variable among the words is, and how wide the cross at its end that takes it away.
const CHIP: f32 = 32.;
const CROSS: f32 = 26.;

/// The room that the smallest text area keeps at its sides.
pub(super) const OWN: f32 = 4.;

/// The frame of a field that is typed in, with what is put into its words at the right end. A press anywhere in it
/// goes to the words.
pub(super) fn frame(
    state: &Entity<TextareaState>,
    field: impl IntoElement,
    end: Option<Div>,
    is_wrong: bool,
    window: &Window,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let focus = state.focus_handle(cx);
    let line = match (focus.is_focused(window), is_wrong) {
        (true, _) => paint.focus_ring,
        (_, true) => paint.error,
        _ => paint.line(),
    };
    row()
        .group("field")
        .w_full()
        .min_w_0()
        .min_h(px(FIELD))
        .items_start()
        .gap(px(6.))
        .ps(px(INSET - 1.))
        .pe(px(7.))
        .rounded(px(ROUND))
        .border_1()
        .border_color(line)
        .bg(paint.surface)
        .cursor_text()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if !window.default_prevented() {
                window.focus(&focus, cx);
                window.prevent_default();
            }
        })
        .child(field)
        .children(end.map(|end| end.mt(px(7.)).cursor_default()))
}

impl Editor {
    /// Draws a field in its frame. The same `key` is the same field as long as it is drawn each time.
    pub(super) fn typed(
        &mut self,
        line: Line,
        write: impl Fn(&mut Self, Option<Value>, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.typed_with(line, |_, _, _| None, write, window, cx)
    }
    /// The same with something at its right end, such as the button that puts a variable among the words.
    pub(super) fn typed_with(
        &mut self,
        line: Line,
        end: impl FnOnce(&Self, &str, &mut Context<Self>) -> Option<Div>,
        write: impl Fn(&mut Self, Option<Value>, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (key, high, wrong) = (line.key, line.high, line.wrong);
        let (state, field) = self.bare(line, write, window, cx);
        let end = end(self, key, cx);
        let is_wrong = wrong.unwrap_or_else(|| self.is_wrong(key));
        frame(&state, field, end, is_wrong, window, cx).min_h(px(high))
    }
    /// The words alone, for a frame that holds more than them.
    pub(super) fn bare(
        &mut self,
        line: Line,
        write: impl Fn(&mut Self, Option<Value>, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<TextareaState>, Div) {
        let Line {
            key,
            kind,
            value,
            hint,
            rows,
            high: whole,
            wrong: _,
        } = line;
        let write: Write = Rc::new(write);
        let known = self.typed.get_mut(key).filter(|typed| typed.kind == kind);
        let state = match known {
            Some(typed) => {
                typed.write = write;
                typed.turn = self.turn;
                if typed.shown != value {
                    let content = content(kind, &value, cx);
                    typed
                        .state
                        .update(cx, |state, cx| state.set_value(content, window, cx));
                    typed.shown = value;
                }
                typed.state.clone()
            }
            None => {
                let start = content(kind, &value, cx);
                let state = cx.new(|cx| {
                    let mut state = TextareaState::new(window, cx)
                        .auto_grow(rows, if kind.is_json() { 14 } else { 10 })
                        .submit_on_enter(rows == 1);
                    if let Some(hint) = hint {
                        state = state.placeholder(hint);
                    }
                    state.set_value(start, window, cx);
                    state
                });
                let name = key.to_owned();
                let heard = cx.subscribe(&state, move |this, _, event, cx| {
                    this.heard(&name, event, cx);
                });
                let typed = Typed {
                    state: state.clone(),
                    kind,
                    shown: value,
                    write,
                    turn: self.turn,
                    _typed: heard,
                };
                self.typed.insert(key.to_owned(), typed);
                state
            }
        };
        let paint = cx.paint();
        let editable = self.is_editable();
        let content = state.read(cx).content();
        let has_chips = !content.tokens().is_empty();
        let high = if has_chips { CHIP } else { 20. };
        // A variable at the beginning stands as far from the line as over it, which is closer than words do.
        let begins = content.tokens().first();
        let begins = begins.is_some_and(|chip| chip.range().start == 0);
        let (view, name) = (cx.weak_entity(), key.to_owned());
        let written = Textarea::new(&state)
            .appearance(false)
            // The least room of its own: the frame says how far from its line the text stands.
            .xsmall()
            .text_size(px(14.))
            .line_height(px(high))
            .readonly(!editable)
            .token(move |chip, _, _| {
                row()
                    .h(chip.line_height())
                    .gap(px(4.))
                    .px(px(10.))
                    .rounded(px(12.))
                    .bg(paint.secondary_container)
                    .text_color(paint.on_secondary_container)
                    .font_weight(ows_ui::MEDIUM)
                    .child(chip.token().label().clone())
                    .when(editable, |chip| {
                        chip.child(symbol("close").size(px(14.)).flex_none())
                    })
            })
            .on_token_click(move |event: &InlineTokenClickEvent, _, cx| {
                let end = event.bounds().right() - px(CROSS);
                if editable && event.click().position().x >= end {
                    let gone = event.range().start;
                    let _ = view.update(cx, |this, cx| this.take_out(&name, gone, cx));
                }
            });
        let field = div()
            .relative()
            .flex_1()
            .min_w_0()
            .me(px(-OWN))
            .ms(px(if begins { -2. * OWN } else { -OWN }))
            .py(px(if rows > 1 {
                8.
            } else {
                (whole - 2. - high) / 2.
            }))
            .child(written)
            // A field of one line has heard it, and there is no second line for it to begin.
            .when(rows == 1, |field| field.on_action(|_: &Enter, _, _| {}))
            .named(key.to_owned());
        (state, field)
    }
    /// Takes the variable that begins at a place out of a field.
    fn take_out(&mut self, key: &str, gone: usize, cx: &mut Context<Self>) {
        let Some(typed) = self.typed.get(key) else {
            return;
        };
        let content = typed.state.read(cx).content();
        let write = typed.write.clone();
        write(self, Some(without(&content, Some(gone))), cx);
        cx.notify();
    }

    fn heard(&mut self, key: &str, event: &InputEvent, cx: &mut Context<Self>) {
        let Some(typed) = self.typed.get_mut(key) else {
            return;
        };
        if typed.kind == Kind::Draft && matches!(event, InputEvent::PressEnter { .. }) {
            let write = typed.write.clone();
            return write(self, None, cx);
        }
        let done = match event {
            InputEvent::Change => typed.kind != Kind::Name,
            InputEvent::Blur | InputEvent::PressEnter { .. } => typed.kind == Kind::Name,
            InputEvent::Focus => false,
        };
        if !done {
            return;
        }
        let content = typed.state.read(cx).content();
        let Some(value) = kept(typed.kind, &typed.shown, &content) else {
            return;
        };
        let shown = value.clone().unwrap_or_default();
        if shown == typed.shown {
            return;
        }
        typed.shown = shown;
        let write = typed.write.clone();
        write(self, value, cx);
    }

    /// Lets go of the fields that were not drawn this time.
    pub(super) fn sweep(&mut self) {
        let turn = self.turn;
        self.typed.retain(|_, typed| typed.turn == turn);
        self.turn += 1;
    }

    /// The button that puts a variable into a field.
    pub(super) fn insert(&self, key: &str, schema: &Value, cx: &mut Context<Self>) -> Option<Div> {
        let state = self.typed.get(key)?.state.clone();
        self.variable(key, schema, true, cx, move |_, reference, window, cx| {
            let chip = InlineToken::new(reference.written(), words::chip(&reference, cx));
            state.update(cx, |state, cx| {
                let place = state.selected_range();
                let place = if place.end == 0 {
                    let end = state.value().len();
                    end..end
                } else {
                    place
                };
                let _ = state.replace_range_with_token(place, chip, window, cx);
                state.focus(window, cx);
            });
        })
    }
}

impl Editor {
    /// Whether what is typed as JSON does not read as such yet.
    pub(super) fn is_half(&self, key: &str, cx: &App) -> bool {
        self.typed.get(key).is_some_and(|typed| {
            let text = typed.state.read(cx).value();
            !text.trim().is_empty() && serde_json::from_str::<Value>(&text).is_err()
        })
    }
}
