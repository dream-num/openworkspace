//! Text of one line, or of a few, that ends with an ellipsis exactly where its room ends.
//!
//! The framework's own `truncate` adds up the widths of the single letters to find that place. The Mac draws a
//! full-width comma that stands alone at half its width, so a Chinese line would end in the middle of a letter and say
//! nothing of what is missing. These measure the lines as they are drawn.

use crate::{flow, sides};
use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Div, Element, ElementId, FontWeight, GlobalElementId,
    Hsla, InspectorElementId, LayoutId, Pixels, ShapedLine, SharedString, Size, Style, TextRun,
    TextStyle, Window, WrappedLine, div, point, prelude::*, px, size,
};
use std::{cell::RefCell, ops::Range, panic::Location, rc::Rc};

/// More than any window has room for in one line.
const MOST: usize = 400;
/// And more than there is room for where a text has a few.
const MOST_IN: usize = 1200;

/// Words of a line that look alike.
#[derive(Clone)]
pub struct Said {
    text: String,
    weight: Option<FontWeight>,
    ink: Option<Hsla>,
    ground: Option<Hsla>,
}
impl Said {
    pub fn new(text: &str) -> Self {
        // A line has no breaks, and what cannot be seen is not measured either.
        let text = text.replace(['\n', '\r'], " ");
        Self {
            text: text.chars().take(MOST).collect(),
            weight: None,
            ink: None,
            ground: None,
        }
    }
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }
    pub fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }
    pub fn ground(mut self, ground: Hsla) -> Self {
        self.ground = Some(ground);
        self
    }
}

/// Whether a letter is about as wide as it is high, as the Chinese, Japanese and Korean ones are, to guess the room of a
/// text before it is laid out. Those of the other alphabets are about half as wide.
pub fn is_broad(letter: char) -> bool {
    letter >= '\u{2e80}'
}

/// A text in one line, as wide as it is or as its room allows. What it stands in must be able to become narrower than
/// the text: `min_w_0`, or `truncate` as before.
pub fn cut(text: impl Into<SharedString>) -> Cut {
    Cut(vec![Said::new(&text.into())])
}
/// The same of words that look different.
pub fn cut_of(words: impl IntoIterator<Item = Said>) -> Cut {
    Cut(words.into_iter().collect())
}

/// The same with some places of the text set off by a look, such as the words that were searched for.
pub fn cut_lit(
    text: &str,
    places: impl IntoIterator<Item = Range<usize>>,
    look: impl Fn(Said) -> Said,
) -> Cut {
    let (mut words, mut from) = (vec![], 0);
    for place in places {
        words.push(Said::new(&text[from..place.start]));
        words.push(look(Said::new(&text[place.clone()])));
        from = place.end;
    }
    words.push(Said::new(&text[from..]));
    cut_of(words)
}
/// The same as what takes the room that is left in a row.
pub fn line(words: impl IntoIterator<Item = Said>) -> Div {
    div().flex_1().min_w_0().child(cut_of(words))
}

pub struct Cut(Vec<Said>);

impl Cut {
    fn said(&self) -> String {
        self.0.iter().map(|words| words.text.as_str()).collect()
    }
}

/// How a text looks where it stands, with its sizes in pixels. A place may have a scale of its own, as a sample of the
/// desk has, which holds while its elements are asked for and not any more while their room is measured.
fn look_here(window: &Window) -> TextStyle {
    let (mut look, rem) = (window.text_style(), window.rem_size());
    let high = look.line_height_in_pixels(rem);
    look.font_size = look.font_size.to_pixels(rem).into();
    look.line_height = high.into();
    look
}

impl Element for Cut {
    type RequestLayoutState = TextStyle;
    type PrepaintState = ShapedLine;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, TextStyle) {
        let style = look_here(window);
        let (words, said, look) = (self.0.clone(), self.said(), style.clone());
        let layout =
            window.request_measured_layout(Style::default(), move |known, room, window, _| {
                let line = whole(&words, &said, &look, window);
                let width = line.width().ceil();
                let width = known.width.unwrap_or(match room.width {
                    AvailableSpace::Definite(room) => width.min(room),
                    AvailableSpace::MinContent => px(0.),
                    AvailableSpace::MaxContent => width,
                });
                size(width, look.line_height_in_pixels(window.rem_size()))
            });
        (layout, style)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut TextStyle,
        window: &mut Window,
        _: &mut App,
    ) -> ShapedLine {
        let said = self.said();
        let line = whole(&self.0, &said, style, window);
        let room = bounds.size.width;
        if line.width() <= room + px(0.5) {
            return line;
        }
        let size = style.font_size.to_pixels(window.rem_size());
        let text = window.text_system();
        let short = |end: usize| {
            let end = said[..end].trim_end().len();
            // The first letter always stays, as in a browser: where not even that has room, the edge cuts it.
            let end = end.max(said.chars().next().map_or(0, char::len_utf8));
            let short = format!("{}…", &said[..end]);
            text.shape_line(short.into(), size, &runs(&self.0, end, "…", style), None)
        };
        // A text from the right ends at its left, so a place in it says nothing of what stands before it.
        if flow::is_from_the_right(&said) {
            let ends: Vec<usize> = said.char_indices().map(|(at, _)| at).collect();
            return short(ends[longest(ends.len(), |at| short(ends[at]).width() <= room)]);
        }
        let dots = text.shape_line("…".into(), size, &[style.to_run("…".len())], None);
        let end = line.index_for_x((room - dots.width()).max(px(0.)));
        short(end.unwrap_or(said.len()))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut TextStyle,
        line: &mut ShapedLine,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = style.line_height_in_pixels(window.rem_size());
        let room = Some(bounds.size.width);
        let edge = (line.width() > bounds.size.width + px(0.5)).then_some(ContentMask { bounds });
        window.with_content_mask(edge, |window| {
            let at = bounds.origin;
            let _ = line.paint_background(at, height, style.text_align, room, window, cx);
            let _ = line.paint(at, height, style.text_align, room, window, cx);
        });
    }
}

fn whole(words: &[Said], said: &str, style: &TextStyle, window: &Window) -> ShapedLine {
    let size = style.font_size.to_pixels(window.rem_size());
    let runs = runs(words, said.len(), "", style);
    let text = said.to_owned().into();
    window.text_system().shape_line(text, size, &runs, None)
}

/// How the letters up to a place look, and what is put after them.
fn runs(words: &[Said], end: usize, after: &str, style: &TextStyle) -> Vec<TextRun> {
    let mut runs: Vec<TextRun> = vec![];
    let mut from = 0;
    for words in words {
        let long = words.text.len().min(end.saturating_sub(from));
        from += words.text.len();
        if long == 0 {
            continue;
        }
        let mut run = style.to_run(long);
        run.font.weight = words.weight.unwrap_or(run.font.weight);
        run.color = words.ink.unwrap_or(run.color);
        run.background_color = words.ground.or(run.background_color);
        runs.push(run);
    }
    match runs.last_mut() {
        Some(last) => last.len += after.len(),
        None => runs.extend((!after.is_empty()).then(|| style.to_run(after.len()))),
    }
    runs
}

/// A text in at most `lines` lines, as wide as it is or as its room allows.
pub fn cut_in(text: impl Into<SharedString>, lines: usize) -> CutIn {
    let text: SharedString = text.into();
    let end = text.char_indices().nth(MOST_IN).map(|(end, _)| end);
    let text = end.map_or_else(|| text.clone(), |end| text[..end].to_owned().into());
    CutIn {
        is_marked: sides::from_the_right() && flow::is_from_the_right(&text),
        is_words: false,
        text,
        lines,
    }
}
/// The whole of a text, which takes its room as every other does. For `flow` alone.
pub(crate) fn flowing(text: SharedString, lines: usize, is_marked: bool) -> CutIn {
    CutIn {
        text,
        lines,
        is_marked,
        is_words: true,
    }
}

pub struct CutIn {
    text: SharedString,
    lines: usize,
    /// Whether its lines are said to begin at the right.
    is_marked: bool,
    /// Whether it is as wide as its words where it is asked for the least it needs.
    is_words: bool,
}

/// The lines as they were broken last, and for which room.
type Broken = Rc<RefCell<Option<(Pixels, Vec<WrappedLine>)>>>;

impl Element for CutIn {
    type RequestLayoutState = (TextStyle, Broken);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let (look, broken) = (look_here(window), Broken::default());
        let (text, most) = (self.text.clone(), self.lines);
        let (is_marked, is_words) = (self.is_marked, self.is_words);
        let (style, kept) = (look.clone(), broken.clone());
        let layout =
            window.request_measured_layout(Style::default(), move |known, room, window, _| {
                let high = style.line_height_in_pixels(window.rem_size());
                let room = known.width.or(match room.width {
                    AvailableSpace::Definite(room) => Some(room),
                    AvailableSpace::MinContent if !is_words => Some(px(0.)),
                    _ => None,
                });
                let Some(room) = room else {
                    return takes(&broken_at(&text, None, is_marked, &style, window), high);
                };
                if room <= px(0.) {
                    return Size::default();
                }
                let lines = fitted(&text, most, room, is_marked, &style, window);
                let mut size = takes(&lines, high);
                size.width = known.width.unwrap_or(size.width.min(room));
                *kept.borrow_mut() = Some((room, lines));
                size
            });
        (layout, (look, broken))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (look, broken): &mut Self::RequestLayoutState,
        window: &mut Window,
        _: &mut App,
    ) {
        // It is asked more than once how much room it takes, and what it was asked last need not be what it got.
        let room = bounds.size.width;
        let last = broken.borrow().as_ref().map(|(room, _)| *room);
        if last.is_none_or(|last| (last - room).abs() > px(0.5)) {
            // It may be as wide as its longest line, which must not be broken again.
            let room_in = room + px(0.5);
            let lines = fitted(
                &self.text,
                self.lines,
                room_in,
                self.is_marked,
                look,
                window,
            );
            *broken.borrow_mut() = Some((room, lines));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (look, broken): &mut Self::RequestLayoutState,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let high = look.line_height_in_pixels(window.rem_size());
        let mut top = bounds.top();
        for line in broken.borrow().iter().flat_map(|(_, lines)| lines) {
            let at = point(bounds.left(), top);
            let _ = line.paint(at, high, look.text_align, Some(bounds), window, cx);
            top += line.size(high).height;
        }
    }
}

/// The lines a text has in a room, or without one.
fn broken_at(
    text: &str,
    room: Option<Pixels>,
    is_marked: bool,
    style: &TextStyle,
    window: &Window,
) -> Vec<WrappedLine> {
    let size = style.font_size.to_pixels(window.rem_size());
    let mut text = SharedString::from(text.to_owned());
    if flow::is_from_the_right(&text) {
        let runs = [style.to_run(text.len())];
        let most = room.unwrap_or(px(f32::MAX));
        let lines = flow::lines_of(&text, &runs, size, most, window);
        let lines = lines.into_iter().map(|line| match &text[line] {
            line if is_marked => flow::marked(line),
            line => line.to_owned(),
        });
        text = lines.collect::<Vec<_>>().join("\n").into();
    }
    let runs = [style.to_run(text.len())];
    let lines = window
        .text_system()
        .shape_text(text, size, &runs, room, None);
    lines.map_or_else(|_| vec![], |lines| lines.into_iter().collect())
}
/// The longest beginning of a text that has room, with an ellipsis where something is left out.
fn fitted(
    text: &str,
    most: usize,
    room: Pixels,
    is_marked: bool,
    style: &TextStyle,
    window: &Window,
) -> Vec<WrappedLine> {
    let fits = |lines: &[WrappedLine]| {
        let lines = lines.iter().map(|line| line.wrap_boundaries().len() + 1);
        lines.sum::<usize>() <= most
    };
    let all = broken_at(text, Some(room), is_marked, style, window);
    if fits(&all) {
        return all;
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let short = |letters: usize| {
        let text = format!("{}…", text[..ends[letters]].trim_end());
        broken_at(&text, Some(room), is_marked, style, window)
    };
    short(longest(ends.len(), |letters| fits(&short(letters))))
}
/// The largest number under `all` that fits, where each smaller one does too. None at all always does.
fn longest(all: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut least, mut over) = (0, all);
    while over - least > 1 {
        let middle = usize::midpoint(least, over);
        if fits(middle) {
            least = middle;
        } else {
            over = middle;
        }
    }
    least
}
/// How much room lines take.
fn takes(lines: &[WrappedLine], high: Pixels) -> Size<Pixels> {
    lines.iter().fold(Size::default(), |all, line| {
        let line = line.size(high);
        size(all.width.max(line.width.ceil()), all.height + line.height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_cut_off_has_no_look() {
        let words = [
            Said::new("Subject").weight(FontWeight::BOLD),
            Said::new("\u{ff0c}and more"),
        ];
        let lengths = |end: usize, after: &str| -> Vec<usize> {
            let runs = runs(&words, end, after, &TextStyle::default());
            runs.iter().map(|run| run.len).collect()
        };
        assert_eq!(lengths(18, ""), [7, 11]);
        assert_eq!(lengths(10, "…"), [7, 6]);
        assert_eq!(lengths(4, "…"), [7]);
        assert_eq!(lengths(0, "…"), [3]);
    }

    #[test]
    fn a_line_has_no_breaks() {
        assert_eq!(Said::new("one\r\ntwo").text, "one  two");
    }

    #[test]
    fn a_text_is_as_long_as_has_room() {
        assert_eq!(longest(10, |letters| letters <= 6), 6);
        assert_eq!(longest(10, |_| true), 9);
        assert_eq!(longest(10, |_| false), 0);
        assert_eq!(longest(1, |_| true), 0);
    }

    #[test]
    fn a_long_text_is_not_measured_to_its_end() {
        let text = "\u{5b57}".repeat(MOST_IN + 5);
        assert_eq!(cut_in(text, 3).text.chars().count(), MOST_IN);
        assert_eq!(cut_in("One\ntwo", 3).text, "One\ntwo");
    }
}
