//! What is written in the field, as it looks. The field holds the words, and here is kept how each of them looks: the
//! signs that are sent for a look are never seen. What was changed can be taken back, a look as well as a word.

use super::Composer;
mod blocks;
mod visual;
use crate::{
    draft::Pick,
    looks::{Drawn, Line, Look, Looks, Sent},
    rich, stickers,
    text::{LIMIT, Mark, named_links, units},
};
use gpui::{
    AnyElement, App, Bounds, ClipboardEntry, ClipboardItem, ClipboardString, ContentMask, Context,
    HighlightStyle, IntoElement, ParentElement, Pixels, Styled, Window, div, fill, point, px, size,
};
use gpui_component::input::{
    InlineToken, InlineTokenContext, InputContent, TextDecoration, TextareaState,
};
use ows_ui::{Paints, Sides, Words, parts::toast};
use std::{
    ops::Range,
    time::{Duration, Instant},
};
use visual::Visual;

/// Typing that goes on without a pause is taken back in one step.
const PAUSE: Duration = Duration::from_millis(700);
const STEPS: usize = 100;
/// What the names of the pieces begin with that are drawn, and are nobody's names.
const DRAWN: &str = "look:";
/// What stands before a message's own text beside the words on the clipboard.
const COPIED: &str = "ows-chat-message:";

/// Export only visible runs, never editor metadata or markup typed as text.
fn rich_html(part: &Looks) -> String {
    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    let runs = part.runs();
    let mut html = String::new();
    let mut at = 0;
    if part.text.contains('\n') && !runs.iter().any(|(_, look)| look.block) {
        for line in part.text.split('\n') {
            let end = at + line.len();
            let content = if line.is_empty() {
                "<br>".into()
            } else {
                rich_html(&part.part(&(at..end)))
            };
            html.push_str(&format!("<div>{content}</div>"));
            at = end + 1;
        }
        return html;
    }
    for (range, look) in runs {
        html.push_str(&escaped(&part.text[at..range.start]).replace('\n', "<br>"));
        at = range.end;
        let mut run = escaped(&part.text[range]);
        if look.block {
            run = format!("<pre>{run}</pre>");
        } else {
            run = run.replace('\n', "<br>");
            for mark in look.marks() {
                let tag = match mark {
                    Mark::Bold => "strong",
                    Mark::Italic => "i",
                    Mark::Strike => "s",
                    Mark::Underline => "u",
                    Mark::Code => "code",
                    Mark::Color(ink) => {
                        if let Some((name, _)) = crate::format::COLORS
                            .iter()
                            .find(|(_, color)| *color == ink)
                        {
                            run = format!(
                                r#"<span data-chat-color="{name}" style="color:{name}">{run}</span>"#
                            );
                        }
                        continue;
                    }
                };
                run = format!("<{tag}>{run}</{tag}>");
            }
        }
        html.push_str(&run);
    }
    html.push_str(&escaped(&part.text[at..]).replace('\n', "<br>"));
    html
}

fn publish_copy(text: String, source: &str, html: &str, cx: &mut App) {
    let words = ClipboardString {
        text,
        metadata: Some(format!("{COPIED}{source}")),
    };
    cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::String(words)],
    });
    #[cfg(windows)]
    if !cx.is_test() {
        // SAFETY: The sequence number does not require an open clipboard.
        let sequence =
            unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        if let Some(item) = cx.read_from_clipboard() && item.entries.iter().any(|entry| {
            matches!(entry, ClipboardEntry::String(s) if s.metadata.as_deref().and_then(|m| m.strip_prefix(COPIED)) == Some(source))
        }) {
            super::clipboard::add_html(html, sequence);
        }
    }
    #[cfg(not(windows))]
    let _ = html;
}

#[test]
fn rich_clipboard_escapes_text_and_keeps_paragraphs() {
    let part = Looks::read("*Plan* <x> &\n_next_", &[]);
    assert_eq!(
        rich_html(&part),
        "<div><strong>Plan</strong> &lt;x&gt; &amp;</div><div><i>next</i></div>"
    );
}

type Widths = std::collections::BTreeMap<usize, Vec<Pixels>>;

/// How the message stood before a change.
struct Step {
    looks: Looks,
    chosen: Range<usize>,
    // Only a change to table order needs a layout snapshot.
    widths: Option<Widths>,
}

/// Keep the alternatives for just the last paste. Changing the clipboard must not change them.
pub(super) struct Paste {
    pub plain: Option<String>,
    pub picture: Option<ClipboardItem>,
    original: Step,
    previous_mode: bool,
    formatted: bool,
    added: Vec<u64>,
}

#[derive(Clone, Copy)]
pub(super) enum PasteAs {
    Original,
    Plain,
    Picture,
}

#[derive(Default)]
pub struct Pen {
    automatic: bool,
    visual: Option<Visual>,
    // A fresh draft gets a new grid. Widths never become part of the message.
    widths: Widths,
    pub(super) selected: Option<blocks::Block>,
    alternate: Option<Step>,
    looks: Looks,
    /// What it is sent as.
    source: String,
    picks: Vec<Pick>,
    /// What is selected, as it was seen last.
    chosen: Range<usize>,
    /// How the next letter looks, where that was said with nothing selected.
    next: Option<Look>,
    past: Vec<Step>,
    future: Vec<Step>,
    pub(super) paste: Option<Paste>,
    /// Whether letters were added or taken away last, and when.
    typed: Option<(bool, Instant)>,
}

/// Who is named in the field, each where the name stands now.
fn names(field: &TextareaState) -> Vec<Pick> {
    let named = field.tokens().iter();
    let named = named.filter(|token| !token.token().id().starts_with(DRAWN));
    let named = named.map(|token| Pick {
        id: token.token().id().to_string(),
        start: token.range().start,
        length: token.range().len(),
    });
    named.collect()
}

/// Where a part of the text stands in the field, line by line as it is broken there.
fn lines(field: &TextareaState, place: Range<usize>, height: Pixels) -> Vec<Bounds<Pixels>> {
    let mut lines: Vec<Bounds<Pixels>> = vec![];
    let text = field.value();
    // The field may be ahead of what is known of it.
    let words = text.get(place.clone()).unwrap_or_default();
    for (at, letter) in words.char_indices() {
        let at = place.start + at;
        if letter == '\n' {
            continue;
        }
        let Some(own) = field.range_to_bounds(&(at..at + letter.len_utf8())) else {
            continue;
        };
        // The last letter of a line ends where the next line begins. It is a space, as good as always.
        let right = match own.size.width > px(0.) {
            true => own.right(),
            false => own.left() + px(4.),
        };
        match lines.last_mut() {
            Some(line) if line.top() == own.top() => line.size.width = right - line.left(),
            _ => {
                let size = size(right - own.left(), height);
                lines.push(Bounds::new(own.origin, size));
            }
        }
    }
    lines
}

/// The text for the field: each name is one piece, and so is what is drawn in place of its letters.
fn content(looks: &Looks) -> InputContent {
    let words = |place: &Range<usize>| looks.text[place.clone()].to_owned();
    let named = looks.picks.iter().filter_map(|pick| {
        let place = pick.start..pick.start + pick.length;
        let words = looks.text.get(place.clone())?.to_owned();
        Some((place, InlineToken::new(pick.id.clone(), words)))
    });
    let drawn = looks.drawn().into_iter().map(|(place, drawn)| {
        let words = words(&place);
        let token = match drawn {
            Drawn::Bullet => InlineToken::new("look:bullet", words),
            Drawn::Quote => InlineToken::new("look:quote", words),
            Drawn::Emoji => InlineToken::new("look:emoji", words),
            Drawn::Link => {
                let label = named_links(&words).first().map(|link| link.1.to_owned());
                let token = InlineToken::new("look:link", words);
                match label {
                    Some(label) => token.with_label(label),
                    None => token,
                }
            }
        };
        (place, token)
    });
    let whole = InputContent::new(looks.text.clone());
    named.chain(drawn).fold(whole, |content, (place, token)| {
        content.clone().with_token(place, token).unwrap_or(content)
    })
}

impl Composer {
    /// What is written, as it is sent.
    pub fn source(&self) -> &str {
        &self.pen.source
    }
    /// The same with who is named in it. The field may be ahead, while letters are put together to a word.
    pub fn written(&self, cx: &App) -> (String, Vec<Pick>) {
        match self.ahead(cx) {
            Some((looks, _)) => {
                let sent = looks.sent();
                (sent.text, sent.picks)
            }
            None => (self.pen.source.clone(), self.pen.picks.clone()),
        }
    }
    /// What the field holds, where that is not what is known here, and what of it was typed.
    fn ahead(&self, cx: &App) -> Option<(Looks, (Range<usize>, usize))> {
        let field = self.field.read(cx);
        let names = names(field);
        if let Some(visual) = &self.pen.visual {
            let piece = visual.active();
            if *field.text() == *piece.looks.text && names == piece.looks.picks {
                return None;
            }
            let mut local = piece.looks.clone();
            let (gone, came) = local.follow(&field.value(), field.cursor(), None);
            let mut inserted = local.text[gone.start..gone.start + came].to_owned();
            if piece.in_table() {
                inserted = visual::cell_input(&Looks::of(&inserted, Look::default())).text;
            }
            let mut looks = self.pen.looks.clone();
            let place = piece.source(gone.clone());
            looks.replace(place.clone(), &inserted, Look::default());
            for mut name in names {
                if name.start >= gone.start && name.start + name.length <= gone.start + came {
                    name.start = name.start - gone.start + place.start;
                    looks.picks.push(name);
                }
            }
            return Some((looks, (place, inserted.len())));
        }
        let same = *field.text() == *self.pen.looks.text;
        if same && names == self.pen.looks.picks {
            return None;
        }
        let mut looks = self.pen.looks.clone();
        let place = if same {
            (0..0, 0)
        } else {
            looks.follow(&field.value(), field.cursor(), self.pen.next)
        };
        looks.picks = names;
        Some((looks, place))
    }

    /// Takes in what was typed.
    pub fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((looks, (gone, came))) = self.ahead(cx) else {
            return;
        };
        let chosen = if self.pen.visual.is_some() {
            let at = gone.start + came;
            at..at
        } else {
            self.field.read(cx).selected_range()
        };
        let adds = gone.is_empty();
        let small = gone.len().max(came) <= 8;
        let follows = self.pen.typed.is_some_and(|(added, when)| {
            added == adds && when.elapsed() < PAUSE && small && (adds != (came == 0))
        });
        let before = self.pen.looks.look_of(gone.start);
        if !follows {
            self.remember();
        }
        self.pen.future.clear();
        self.pen.typed = Some((adds, Instant::now()));
        if looks.text.is_empty() {
            self.pen.next = None;
        } else if came == 0 && !gone.is_empty() && !before.is_plain() {
            // What is written in the place of what was taken away looks the same.
            self.pen.next = Some(before);
        }
        let (looks, chosen, sent) = looks.settled(&chosen);
        self.present(looks, sent, chosen, window, cx);
    }

    fn snapshot(&self) -> Step {
        Step {
            looks: self.pen.looks.clone(),
            chosen: self.pen.chosen.clone(),
            widths: None,
        }
    }

    fn remember(&mut self) {
        self.pen.past.push(self.snapshot());
        if self.pen.past.len() > STEPS {
            self.pen.past.remove(0);
        }
    }

    /// Shows a message in the field that is written anew.
    pub fn show_text(
        &mut self,
        source: &str,
        picks: &[Pick],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let looks = Looks::read(source, picks);
        let end = looks.text.len();
        let sent = looks.sent();
        if self.pen.automatic {
            self.formats = false;
        }
        self.pen = Pen::default();
        self.present(looks, sent, end..end, window, cx);
        // It is sent as it was, as long as nothing is changed in it.
        self.pen.source = source.to_owned();
        self.pen.picks = picks.to_vec();
    }

    fn present(
        &mut self,
        looks: Looks,
        sent: Sent,
        chosen: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pen.paste = None;
        self.pen.selected = None;
        self.pen.alternate = None;
        self.pen.looks = looks;
        if self.pen.looks.text.is_empty() {
            self.pen.widths.clear();
        }
        self.pen.source = sent.text;
        self.pen.picks = sent.picks;
        self.pen.chosen = chosen;
        self.pen.visual = if self.formats && crate::markdown::source(&self.pen.looks.text) {
            Visual::read(&self.pen.looks, self.pen.chosen.end)
        } else {
            None
        };
        self.show_field(window, cx);
    }

    fn shown(&self) -> &Looks {
        self.pen
            .visual
            .as_ref()
            .map_or(&self.pen.looks, |visual| &visual.active().looks)
    }

    fn show_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let looks = self.shown();
        let chosen = self.pen.visual.as_ref().map_or_else(
            || self.pen.chosen.clone(),
            |visual| visual.active().local(&self.pen.chosen),
        );
        let content = content(looks);
        // The cursor never stands inside of a piece.
        let within = content.tokens().iter().map(|token| token.range());
        let cut = |at: usize| {
            let mut within = within.clone();
            let piece = within.find(|piece| piece.start < at && at < piece.end);
            piece.map_or(at, |piece| piece.end)
        };
        let chosen = cut(chosen.start)..cut(chosen.end);
        self.field.update(cx, |field, cx| {
            if *field.text() != *looks.text {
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
        if self.pen.visual.is_none() {
            self.pen.chosen = chosen;
        }
        self.dress(cx);
        cx.notify();
    }

    pub fn switch_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        self.moved(cx);
        self.formats = !self.formats;
        self.pen.automatic = false;
        self.pen.next = None;
        self.pen.typed = None;
        if self.formats {
            let step = self.pen.alternate.take().unwrap_or_else(|| self.snapshot());
            let sent = step.looks.sent();
            self.present(step.looks, sent, step.chosen, window, cx);
        } else {
            let step = self.snapshot();
            let plain = if let Some(visual) = &self.pen.visual {
                visual.plain(&step.looks.text)
            } else {
                let mut plain = Looks::of(&step.looks.text, Look::default());
                plain.picks = step.looks.picks.clone();
                plain
            };
            let end = plain
                .text
                .floor_char_boundary(step.chosen.end.min(plain.text.len()));
            let sent = plain.sent();
            self.present(plain, sent, end..end, window, cx);
            self.pen.alternate = Some(step);
        }
        self.changed(window, cx);
    }

    /// Has the words look as they are to, in the colors there are now.
    pub fn dress(&self, cx: &mut Context<Self>) {
        let runs = self.shown().runs().into_iter();
        let runs = runs.map(|(place, look)| TextDecoration::new(place, dressed(look, cx)));
        let runs: Vec<_> = runs.collect();
        self.field.update(cx, |field, cx| {
            if *field.text() == *self.shown().text {
                field.set_decorations(runs, cx);
            }
        });
    }

    /// Where the person goes in the text, a look that was only said is forgotten.
    pub fn moved(&mut self, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        let chosen = field.selected_range();
        if *field.text() != *self.shown().text {
            return;
        }
        let chosen = if let Some(visual) = &self.pen.visual {
            visual.active().source(chosen)
        } else {
            chosen
        };
        if chosen != self.pen.chosen {
            self.pen.chosen = chosen;
            self.pen.next = None;
            self.pen.typed = None;
            cx.notify();
        }
    }

    /// Changes the message in one step that can be taken back.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Looks, Range<usize>) -> (Range<usize>, Option<Look>),
    ) -> bool {
        self.settle(window, cx);
        let mut looks = self.pen.looks.clone();
        let (chosen, next) = change(&mut looks, self.pen.chosen.clone());
        self.apply_edit(looks.settled(&chosen), next, window, cx)
    }

    fn apply_edit(
        &mut self,
        (looks, chosen, sent): (Looks, Range<usize>, Sent),
        next: Option<Look>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A look takes room as well. One that has none left is not given.
        let long = units(&sent.text);
        let accepted = long <= LIMIT || long <= units(&self.pen.source);
        if accepted {
            self.remember();
            self.pen.future.clear();
            self.pen.typed = None;
            self.pen.next = next;
            self.present(looks, sent, chosen, window, cx);
        } else {
            toast(cx.text("chat.tooLong"), window, cx);
        }
        self.field.update(cx, |field, cx| field.focus(window, cx));
        self.changed(window, cx);
        accepted
    }

    /// Takes the last step back, or does it again.
    pub fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if back && let Some(paste) = self.pen.paste.take() {
            self.formats = paste.previous_mode;
            for key in paste.added {
                self.take_out(key, window, cx);
            }
        }
        let mut now = self.snapshot();
        let pen = &mut self.pen;
        let (from, to) = match back {
            true => (&mut pen.past, &mut pen.future),
            false => (&mut pen.future, &mut pen.past),
        };
        let Some(step) = from.pop() else { return };
        if let Some(widths) = step.widths {
            now.widths = Some(std::mem::replace(&mut pen.widths, widths));
        }
        to.push(now);
        pen.next = None;
        pen.typed = None;
        let sent = step.looks.sent();
        self.present(step.looks, sent, step.chosen, window, cx);
        self.changed(window, cx);
    }

    /// Gives what is selected a look, or takes it away. With nothing selected, what is typed next has it.
    pub fn mark(&mut self, mark: Mark, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if crate::markdown::source(self.source()) {
            self.moved(cx);
            if let Some(signs) = crate::markdown::signs(mark)
                && !crate::markdown::in_fence(&self.pen.looks.text[..self.pen.chosen.start])
            {
                self.change(window, cx, |looks, chosen| {
                    (crate::markdown::toggle(looks, chosen, signs), None)
                });
            }
            return;
        }
        if !self.pen.chosen.is_empty() {
            self.change(window, cx, |looks, chosen| {
                looks.turn(&chosen, mark);
                (chosen, None)
            });
            return;
        }
        let look = self.look();
        if !look.block {
            self.pen.next = Some(look.turned(mark));
        }
        self.field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }
    /// Makes the chosen lines a list, a quote or code, or plain again where all of them are that.
    pub fn turn_lines(&mut self, line: Line, window: &mut Window, cx: &mut Context<Self>) {
        let ends = line == Line::Block && self.pen.next == Some(Look::BLOCK);
        self.change(window, cx, |looks, chosen| {
            let (chosen, next) = looks.turn_lines(chosen, line);
            (chosen, next.filter(|_| !ends))
        });
    }
    pub fn break_line(&mut self, soft: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.move_cell(false, window, cx) {
            return;
        }
        self.change(window, cx, |looks, chosen| {
            let cursor = looks.break_line(chosen, soft);
            (cursor..cursor, None)
        });
    }
    /// Writes something in the place of what stood at a place.
    pub fn write_at(
        &mut self,
        place: Range<usize>,
        words: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(window, cx, |looks, _| {
            let end = place.start + words.len();
            looks.replace(place, words, Look::default());
            (end..end, None)
        });
    }

    /// How what is selected looks, or what is typed next.
    pub fn look(&self) -> Look {
        let next = self.pen.next;
        next.unwrap_or_else(|| {
            if let Some(visual) = &self.pen.visual {
                let piece = visual.active();
                piece.looks.look_at(&piece.local(&self.pen.chosen))
            } else {
                self.pen.looks.look_at(&self.pen.chosen)
            }
        })
    }
    /// What the line is that the cursor stands in.
    pub fn line(&self) -> Option<Line> {
        match self.pen.next {
            Some(next) if next.block => Some(Line::Block),
            _ => self.pen.looks.line(self.pen.chosen.start),
        }
    }
    /// The text of the field, and what is selected in it.
    pub fn chosen(&self) -> (&str, Range<usize>) {
        (&self.pen.looks.text, self.pen.chosen.clone())
    }
    /// Whether the message has more than one plain line to it. Then Enter goes on writing, and does not send.
    pub fn goes_on(&self) -> bool {
        self.formats
            || self.pen.next.is_some()
            || self.pen.looks.is_styled()
            || crate::markdown::source(self.source())
            || crate::markdown::continues(self.source())
    }

    /// Copies what is selected with its looks, where it has any. Answers whether that was so.
    pub fn copy(&mut self, cut: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.settle(window, cx);
        let chosen = self.pen.chosen.clone();
        let part = self.pen.looks.part(&chosen);
        let sent = part.sent();
        if part.text.is_empty() || sent.text == part.text {
            return false;
        }
        let html = rich_html(&part);
        publish_copy(part.text, &sent.text, &html, cx);
        if cut {
            self.write_at(chosen, "", window, cx);
        }
        true
    }
    /// Insert one edit. In code the original plain text wins, including any Markdown signs.
    pub(super) fn paste_words(
        &mut self,
        item: ClipboardItem,
        plain_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settle(window, cx);
        self.moved(cx);
        self.pen.paste = None;
        let words = item.entries.iter().find_map(|entry| match entry {
            ClipboardEntry::String(words) if !words.text.is_empty() => Some(words),
            _ => None,
        });
        let look = self.look();
        let plain = words
            .map_or("", |words| &words.text)
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let in_fence = crate::markdown::in_fence(&self.pen.looks.text[..self.pen.chosen.start]);
        let formatted =
            !plain_only && !look.is_code() && !in_fence && self.room.kind() != "ephemeral";
        let copied = words
            .and_then(|words| words.metadata.as_deref())
            .and_then(|words| words.strip_prefix(COPIED))
            .filter(|source| formatted && units(source) <= LIMIT);
        let rich = if let Some(source) = copied {
            Some(Looks::read(source, &[]))
        } else if formatted {
            super::HtmlClipboard::read(cx).and_then(|html| Looks::html(&html, &plain))
        } else {
            None
        };
        let has_rich = rich.is_some();
        let mut part = if let Some(rich) = rich {
            rich
        } else if plain.is_empty() {
            if !plain_only {
                self.attach_pictures(&ows_ui::picture::pasted(&item), window, cx);
            }
            return;
        } else if units(&plain) > LIMIT {
            toast(cx.text("chat.tooLong"), window, cx);
            return;
        } else if look.is_code() {
            Looks::of(&plain, look)
        } else {
            Looks::of(&plain, Look::default())
        };
        let in_cell = self.table_size().is_some();
        if in_cell {
            part = visual::cell_input(&part);
        } else if has_rich
            && part.text.contains('\t')
            && (part.text == plain || (copied.is_none() && !part.is_styled()))
            && let Some(grid) = visual::sheet(&part.text)
        {
            let start = self.pen.chosen.start;
            let end = self.pen.chosen.end;
            let before = if start != 0 && !self.pen.looks.text[..start].ends_with('\n') {
                "\n\n"
            } else {
                ""
            };
            let after = if end != self.pen.looks.text.len()
                && !self.pen.looks.text[end..].starts_with('\n')
            {
                "\n\n"
            } else {
                ""
            };
            part = Looks::of(&format!("{before}{grid}{after}"), Look::default());
        } else if has_rich
            && part.text == plain.trim_end_matches('\n')
            && let Some(mixed) = visual::mixed_sheet(&part)
        {
            part = mixed;
        }
        let previous_mode = self.formats;
        let mut automatic = has_rich && (part.is_styled() || part.text != plain);
        let plain = if plain.is_empty() {
            part.text.clone()
        } else if in_cell {
            visual::cell_input(&Looks::of(&plain, Look::default())).text
        } else {
            plain
        };
        let insert = |words: &Looks| {
            let mut looks = self.pen.looks.clone();
            let end = self.pen.chosen.start + words.text.len();
            looks.put(self.pen.chosen.clone(), words);
            looks.settled(&(end..end))
        };
        let mut edit = insert(&part);
        // Measure the whole message with its marks before making one undo step.
        if has_rich && units(&edit.2.text) > LIMIT && units(&plain) <= LIMIT {
            part = Looks::of(&plain, Look::default());
            edit = insert(&part);
            automatic = false;
        }
        self.formats |= automatic;
        let inserted = self.apply_edit(edit, None, window, cx);
        if !inserted {
            self.formats = previous_mode;
        }
        if !inserted || !formatted {
            return;
        }
        self.pen.automatic |= !previous_mode && automatic;
        let plain = (units(&plain) <= LIMIT && part.sent().text != plain).then_some(plain);
        // Office often supplies a bitmap of the same selection. Only encode and upload it on request.
        let picture = !self.is_editing()
            && self.room.allows("shareFiles")
            && item
                .entries
                .iter()
                .any(|entry| matches!(entry, ClipboardEntry::Image(_)));
        if plain.is_some() || picture {
            self.pen.paste = Some(Paste {
                original: self.snapshot(),
                previous_mode,
                formatted: automatic,
                added: Vec::new(),
                plain,
                picture: picture.then_some(item),
            });
        }
    }

    /// Reapply the chosen flavor to the original selection, keeping a single undo step.
    pub(super) fn paste_as(&mut self, mode: PasteAs, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        let Some(mut paste) = self.pen.paste.take() else {
            return;
        };
        if matches!(mode, PasteAs::Picture) && !paste.added.is_empty() {
            self.pen.paste = Some(paste);
            return;
        }
        for key in std::mem::take(&mut paste.added) {
            self.take_out(key, window, cx);
        }
        match mode {
            PasteAs::Original => {
                self.formats = paste.previous_mode || paste.formatted;
                let step = &paste.original;
                self.present(
                    step.looks.clone(),
                    step.looks.sent(),
                    step.chosen.clone(),
                    window,
                    cx,
                );
            }
            PasteAs::Plain => {
                let (Some(plain), Some(before)) = (&paste.plain, self.pen.past.last()) else {
                    return;
                };
                let mut looks = before.looks.clone();
                let end = before.chosen.start + plain.len();
                looks.replace(before.chosen.clone(), plain, Look::default());
                let (looks, chosen, sent) = looks.settled(&(end..end));
                if units(&sent.text) > LIMIT {
                    toast(cx.text("chat.tooLong"), window, cx);
                } else {
                    self.formats = paste.previous_mode;
                    self.present(looks, sent, chosen, window, cx);
                }
            }
            PasteAs::Picture => {
                let Some(item) = &paste.picture else { return };
                let count = self.files.len();
                self.attach_pictures(&ows_ui::picture::pasted(item), window, cx);
                if self.files.len() > count
                    && let Some(before) = self.pen.past.last()
                {
                    self.formats = paste.previous_mode;
                    paste.added = self.files[count..].iter().map(|file| file.key).collect();
                    let sent = before.looks.sent();
                    self.present(
                        before.looks.clone(),
                        sent,
                        before.chosen.clone(),
                        window,
                        cx,
                    );
                }
            }
        }
        self.pen.paste = Some(paste);
        self.field.update(cx, |field, cx| field.focus(window, cx));
        self.changed(window, cx);
    }

    /// The grounds of code, drawn behind the field: it draws none itself where a piece of the text is drawn as one.
    pub fn grounds(&self, cx: &App) -> impl IntoElement + use<> {
        let code = self.shown().runs().into_iter();
        let code = code.filter_map(|(place, look)| look.is_code().then_some((place, look.block)));
        let code: Vec<_> = code.collect();
        let field = self.field.clone();
        let ground = cx.paint().surface_container;
        let highlight = cx.paint().secondary_container;
        let selected = self.pen.selected.as_ref().map(|block| block.span.clone());
        // The field has its place by the time this is drawn.
        let draw = move |seen, (), window: &mut Window, cx: &mut App| {
            let field = field.read(cx);
            let height = window.line_height();
            // What was scrolled out of the field is not seen beside it.
            window.with_content_mask(Some(ContentMask { bounds: seen }), |window| {
                for (place, block) in &code {
                    let beside = px(if *block { 6. } else { 3. });
                    for line in lines(field, place.clone(), height) {
                        let from = line.origin - point(beside, px(-1.));
                        let size = size(line.size.width + beside * 2., height - px(2.));
                        let color = if selected.as_ref() == Some(place) {
                            highlight
                        } else {
                            ground
                        };
                        let ground = fill(Bounds::new(from, size), color);
                        window.paint_quad(ground.corner_radii(px(4.)));
                    }
                }
            });
        };
        gpui::canvas(|_, _, _| (), draw).absolute().inset_0()
    }

    /// A piece of the text that is drawn as one: a name, a link, an emoji, or what a line begins with.
    pub fn piece(
        &self,
        piece: &InlineTokenContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let paint = cx.paint();
        let look = self.pen.looks.look_of(piece.range().start);
        let words = piece.token().label().clone();
        let place = div()
            .h(piece.line_height())
            .along()
            .items_center()
            .flex_none();
        match &**piece.token().id() {
            "look:bullet" => place.pe(px(6.)).child("\u{2022}").into_any_element(),
            "look:quote" => place
                .w(px(12.))
                .border_s(px(3.))
                .border_color(paint.outline)
                .into_any_element(),
            "look:emoji" => {
                // It is written with, not looked at: it moves once it is sent.
                let still = crate::moving::When::Over { over: false };
                let emoji = stickers::emoji(&words, 14., still, window, cx);
                place.child(emoji).into_any_element()
            }
            id => {
                let mut style = dressed(look, cx);
                style.color = Some(paint.primary);
                if id == "look:link" {
                    style.underline = Some(rich::line());
                } else {
                    style.font_weight = Some(gpui::FontWeight::SEMIBOLD);
                }
                let long = words.len();
                let words = gpui::StyledText::new(words).with_highlights([(0..long, style)]);
                place.px(px(2.)).child(words).into_any_element()
            }
        }
    }
}

/// How the field draws a look. It has one font, so that code is known by its ground alone until it is sent.
fn dressed(look: Look, cx: &App) -> HighlightStyle {
    let mut style = HighlightStyle::default();
    for mark in look.marks() {
        rich::dress(&mut style, mark, cx);
    }
    style
}
