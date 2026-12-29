//! A field whose words look as they will be read: bold is bold, and no sign of it is ever seen. The field holds the
//! words, and [`Sheet`] how each of them looks. The page's are `FormattedTextEditor` and Calendar's `DescriptionEditor`.
//! A message has its own field in Chat, since a person may type its signs as well.

mod sheet;

use crate::{Paints, flow::Rich, sides::Sides};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Div, Entity, EventEmitter, Focusable, FontStyle,
    FontWeight, HighlightStyle, IntoElement, KeyDownEvent, Modifiers, Pixels, Render, SharedString,
    Subscription, UnderlineStyle, Window, div, prelude::*, px, relative,
};
use gpui_component::Size;
use gpui_component::input::{
    Enter, InlineToken, InlineTokenContext, InputContent, InputEvent, Redo, TextDecoration,
    Textarea, TextareaState, Undo,
};
use sheet::Sheet;
pub use sheet::{Line, List, Look, Mark, To};
use std::{
    ops::Range,
    time::{Duration, Instant},
};

/// Typing that goes on without a pause is taken back in one step.
const PAUSE: Duration = Duration::from_millis(700);
const STEPS: usize = 100;

/// What a button of the bar over the field does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Mark(Mark),
    Heading,
    List(List),
    Clear,
}
/// What became of the field.
pub enum Wrote {
    Changed,
    Left,
}

type Step = (Sheet, Range<usize>);

pub struct Pen {
    field: Entity<TextareaState>,
    sheet: Sheet,
    /// What is selected, as it was seen last.
    chosen: Range<usize>,
    /// How the next letter looks, where that was said with nothing selected.
    next: Option<Look>,
    past: Vec<Step>,
    future: Vec<Step>,
    /// Whether letters were added or taken away last, and when.
    typed: Option<(bool, Instant)>,
    pub disabled: bool,
    /// What it is called for who hears the screen.
    label: SharedString,
    size: f32,
    line: f32,
    /// How high the field is, where it is not as high as its words.
    high: Option<f32>,
    _heard: [Subscription; 2],
}
impl EventEmitter<Wrote> for Pen {}

impl Pen {
    /// `rows` are the least and the most that it is high for what it holds.
    pub fn new(
        lines: &[Line],
        rows: (usize, usize),
        label: SharedString,
        hint: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(rows.0, rows.1)
                .placeholder(hint)
        });
        Self::over(field, lines, label, window, cx)
    }
    /// One that is as high as it is told, for a text that has a window to itself.
    pub fn high(
        lines: &[Line],
        high: f32,
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx));
        Self {
            high: Some(high),
            ..Self::over(field, lines, label, window, cx)
        }
    }
    fn over(
        field: Entity<TextareaState>,
        lines: &[Line],
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let typed = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.settle(window, cx),
            InputEvent::Blur => cx.emit(Wrote::Left),
            _ => {}
        });
        let moved = cx.observe(&field, |this, _, cx| this.moved(cx));
        let mut this = Self {
            field,
            sheet: Sheet::default(),
            chosen: 0..0,
            next: None,
            past: vec![],
            future: vec![],
            typed: None,
            disabled: false,
            label,
            size: 14.,
            line: 1.43,
            high: None,
            _heard: [typed, moved],
        };
        this.set(lines, window, cx);
        this
    }
    /// The size of its letters, and how many times that a line is high.
    pub fn sized(mut self, size: f32, line: f32) -> Self {
        (self.size, self.line) = (size, line);
        self
    }

    pub fn lines(&self) -> Vec<Line> {
        self.sheet.lines()
    }
    pub fn text(&self) -> &str {
        &self.sheet.text
    }
    pub fn set(&mut self, lines: &[Line], window: &mut Window, cx: &mut Context<Self>) {
        let sheet = Sheet::of(lines);
        let end = sheet.text.len();
        (self.past, self.future) = (vec![], vec![]);
        (self.next, self.typed) = (None, None);
        self.present(sheet, end..end, window, cx);
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }
    pub fn writes(&self, window: &Window, cx: &App) -> bool {
        self.field.focus_handle(cx).is_focused(window)
    }

    /// Takes in what was typed.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        if *field.text() == *self.sheet.text {
            return;
        }
        let (now, cursor, chosen) = (field.value(), field.cursor(), field.selected_range());
        let mut sheet = self.sheet.clone();
        let (gone, came) = sheet.follow(&now, cursor, self.next.clone());
        let adds = gone.is_empty();
        let small = gone.len().max(came) <= 8;
        let follows = self.typed.is_some_and(|(added, when)| {
            added == adds && when.elapsed() < PAUSE && small && (adds != (came == 0))
        });
        if !follows {
            self.remember();
        }
        self.future.clear();
        self.typed = Some((adds, Instant::now()));
        if came > 0 || sheet.text.is_empty() {
            self.next = None;
        }
        self.present(sheet, chosen, window, cx);
        cx.emit(Wrote::Changed);
    }
    fn remember(&mut self) {
        self.past.push((self.sheet.clone(), self.chosen.clone()));
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    fn present(
        &mut self,
        sheet: Sheet,
        chosen: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Somebody's name is one piece, which is written into by nobody.
        let named = sheet.runs().into_iter().filter_map(|(place, look)| {
            let words = sheet.text[place.clone()].to_owned();
            match look.to {
                Some(To::Person(id)) => Some((place, InlineToken::new(id, words))),
                _ => None,
            }
        });
        let whole = InputContent::new(sheet.text.clone());
        let content = named.fold(whole, |content, (place, token)| {
            content.clone().with_token(place, token).unwrap_or(content)
        });
        self.field.update(cx, |field, cx| {
            if *field.text() != *sheet.text {
                field.set_value(content, window, cx);
                field.set_selected_range(chosen.clone(), cx);
                return;
            }
            if field.selected_range() != chosen {
                field.set_selected_range(chosen.clone(), cx);
            }
            // It takes none while a word is put together. That comes here again.
            field.set_tokens(content, cx).ok();
        });
        (self.sheet, self.chosen) = (sheet, chosen);
        self.dress(cx);
        cx.notify();
    }
    /// Has the words look as they are to, in the colors there are now.
    fn dress(&self, cx: &mut Context<Self>) {
        let runs = self.sheet.runs().into_iter();
        let runs = runs.map(|(place, look)| TextDecoration::new(place, dressed(&look, cx)));
        let runs: Vec<_> = runs.collect();
        self.field.update(cx, |field, cx| {
            if *field.text() == *self.sheet.text {
                field.set_decorations(runs, cx);
            }
        });
    }
    /// Where the person goes in the text, a look that was only said is forgotten.
    fn moved(&mut self, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        let chosen = field.selected_range();
        if chosen != self.chosen && *field.text() == *self.sheet.text {
            self.chosen = chosen;
            (self.next, self.typed) = (None, None);
            cx.notify();
        }
    }

    /// Changes the text in one step that can be taken back.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Sheet, Range<usize>) -> Range<usize>,
    ) {
        self.settle(window, cx);
        let mut sheet = self.sheet.clone();
        let chosen = change(&mut sheet, self.chosen.clone());
        self.focus(window, cx);
        if sheet == self.sheet && chosen == self.chosen {
            return;
        }
        self.remember();
        self.future.clear();
        (self.next, self.typed) = (None, None);
        self.present(sheet, chosen, window, cx);
        cx.emit(Wrote::Changed);
    }
    /// Takes the last step back, or does it again.
    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        let now = (self.sheet.clone(), self.chosen.clone());
        let (from, to) = match back {
            true => (&mut self.past, &mut self.future),
            false => (&mut self.future, &mut self.past),
        };
        let Some((sheet, chosen)) = from.pop() else {
            return;
        };
        to.push(now);
        (self.next, self.typed) = (None, None);
        self.present(sheet, chosen, window, cx);
        cx.emit(Wrote::Changed);
    }

    /// Does what a button of the bar says. A mark with nothing selected is for what is typed next.
    pub fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        let empty = self.chosen.is_empty();
        match act {
            Act::Mark(mark) if empty => {
                self.next = Some(self.look().turned(mark));
                self.focus(window, cx);
                cx.notify();
            }
            Act::Mark(mark) => self.change(window, cx, |sheet, chosen| {
                sheet.turn(&chosen, mark);
                chosen
            }),
            Act::Heading => {
                let mut next = None;
                let was = self.look().heading;
                self.change(window, cx, |sheet, chosen| {
                    next = sheet.turn_heading(&chosen);
                    chosen
                });
                if let Some(look) = next {
                    self.next = (!was).then_some(look);
                    cx.notify();
                }
            }
            Act::List(list) => {
                self.change(window, cx, |sheet, chosen| sheet.turn_list(chosen, list));
            }
            Act::Clear => self.change(window, cx, |sheet, chosen| {
                sheet.clear(&chosen);
                chosen
            }),
        }
    }
    pub fn is_on(&self, act: Act) -> bool {
        match act {
            Act::Mark(mark) => self.look().has(mark),
            Act::Heading => self.look().heading,
            Act::List(list) => self.sheet.list_at(self.chosen.start) == Some(list),
            Act::Clear => false,
        }
    }
    /// How what is selected looks, or what is typed next.
    fn look(&self) -> Look {
        let next = self.next.clone();
        next.unwrap_or_else(|| self.sheet.look_at(&self.chosen))
    }

    /// What is selected, and the address of the link that stands there, of which all is selected then.
    pub fn begin_link(&mut self, cx: &mut Context<Self>) -> (String, SharedString) {
        let link = self.sheet.link_at(self.chosen.start);
        let (chosen, address) = link.unwrap_or((self.chosen.clone(), "".into()));
        self.chosen = chosen.clone();
        self.field
            .update(cx, |field, cx| field.set_selected_range(chosen.clone(), cx));
        (self.sheet.text[chosen].to_owned(), address)
    }
    /// What stands before the cursor.
    pub fn before(&self) -> &str {
        &self.sheet.text[..self.chosen.end]
    }
    /// Where the line of a place stands in the window, once it was drawn.
    pub fn stands_at(&self, at: usize, cx: &App) -> Option<Bounds<Pixels>> {
        self.field.read(cx).range_to_bounds(&(at..at))
    }
    /// Selects from `at` to the cursor.
    pub fn choose_from(&mut self, at: usize, cx: &mut Context<Self>) {
        self.chosen = at..self.chosen.end;
        let chosen = self.chosen.clone();
        self.field
            .update(cx, |field, cx| field.set_selected_range(chosen, cx));
    }
    /// Writes words in the place of what is selected that lead somewhere.
    pub fn lead(&mut self, words: &str, to: To, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |sheet, chosen| {
            let place = chosen.start..chosen.start + words.len();
            // The same words keep how they look.
            if sheet.text[chosen.clone()] != *words {
                let look = match to {
                    To::Link(_) => sheet.look_at(&chosen),
                    To::Person(_) => Look::default(),
                };
                sheet.replace(chosen, words, &look);
            }
            sheet.lead(place.clone(), Some(to));
            place.end..place.end
        });
    }
    /// Writes plain words behind what is selected.
    pub fn go_on(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |sheet, chosen| {
            let end = chosen.end + words.len();
            sheet.replace(chosen.end..chosen.end, words, &Look::default());
            end..end
        });
    }
    /// Takes the links out of what is selected and leaves their words.
    pub fn unlink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |sheet, chosen| {
            let whole = sheet.link_at(chosen.start).map(|(place, _)| place);
            let place = whole.filter(|_| chosen.is_empty());
            sheet.unlink(place.unwrap_or(chosen.clone()));
            chosen
        });
    }

    fn piece(&self, piece: &InlineTokenContext, cx: &App) -> AnyElement {
        let place = div().h(piece.line_height()).along().items_center();
        let words = piece.token().label().clone();
        let ink = cx.paint().primary;
        place.text_color(ink).says(words).into_any_element()
    }
}

/// How the field draws a look. All its letters have one size, so that a heading is known by its weight.
fn dressed(look: &Look, cx: &App) -> HighlightStyle {
    let leads = matches!(look.to, Some(To::Link(_)));
    HighlightStyle {
        color: leads.then(|| cx.paint().primary),
        font_weight: (look.bold || look.heading).then_some(FontWeight::BOLD),
        font_style: look.italic.then_some(FontStyle::Italic),
        underline: (look.underline || leads).then(|| UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Words that look as they are said to, where they are read.
pub fn styled(runs: &[(String, Look)], cx: &App) -> Rich {
    let mut text = String::new();
    let mut looks = vec![];
    for (words, look) in runs {
        let from = text.len();
        text.push_str(words);
        if *look != Look::default() {
            looks.push((from..text.len(), dressed(look, cx)));
        }
    }
    Rich::new(text).with_highlights(looks)
}

impl Focusable for Pen {
    fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
        self.field.focus_handle(cx)
    }
}
impl Render for Pen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The colors of the palette may be others by now.
        self.dress(cx);
        let writer = cx.weak_entity();
        let field = Textarea::new(&self.field)
            .appearance(false)
            .bordered(false)
            .text_size(px(self.size))
            .line_height(relative(self.line))
            .aria_label(self.label.clone())
            .disabled(self.disabled)
            .when_some(self.high, |field, high| field.h(px(high)))
            .token(move |token, _, cx| match writer.upgrade() {
                Some(writer) => writer.read(cx).piece(token, cx),
                None => div().into_any_element(),
            });
        let writes = self.writes(window, cx) && !self.disabled;
        let hears = |frame: Div| {
            frame
                .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                    // Enter goes no further: the field would write a line of its own that knows no list.
                    this.change(window, cx, |sheet, chosen| {
                        let at = sheet.break_line(chosen);
                        at..at
                    });
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &Undo, window, cx| {
                    this.step(true, window, cx);
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &Redo, window, cx| {
                    this.step(false, window, cx);
                    cx.stop_propagation();
                }))
                .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    let mark = match event.keystroke.key.as_str() {
                        "b" => Mark::Bold,
                        "i" => Mark::Italic,
                        "u" => Mark::Underline,
                        _ => return,
                    };
                    if event.keystroke.modifiers == Modifiers::secondary_key(cx) {
                        this.act(Act::Mark(mark), window, cx);
                        cx.stop_propagation();
                    }
                }))
        };
        // The component keeps a room of its own around the words: whoever draws the frame says how much there is.
        let room = -Size::Medium.input_px();
        let field = div().mx(room).my(-Size::Medium.input_py()).child(field);
        div().w_full().when(writes, hears).child(field)
    }
}
