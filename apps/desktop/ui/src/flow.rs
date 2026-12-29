//! Text that takes several lines, in the languages that are written from the right.
//!
//! GPUI lays a whole text out in one line and breaks that where the letters stand, from left to right. An Arabic
//! sentence ends at the left, so its first line would show the end and its last one the beginning. Here such a text is
//! broken in the order it is read, and each line is laid out by itself. A break takes the place of the space that was
//! there, so that every place in the text keeps its number and a link or a selection stays where it is.
//!
//! Text of the other languages is GPUI's own.

use crate::{cut, sides};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, HighlightStyle,
    InspectorElementId, LayoutId, Pixels, SharedString, Size, Style, StyledText, TextLayout,
    TextRun, TextStyle, WhiteSpace, Window, prelude::*, px, size,
};
use std::{cell::RefCell, ops::Range, panic::Location, rc::Rc};

/// Begins words from the right whatever stands around them, and ends them.
const RIGHT: char = '\u{202b}';
const END: char = '\u{202c}';

/// Whether a text has letters of a language that is written from the right.
pub fn is_from_the_right(text: &str) -> bool {
    let is_one = |letter| matches!(letter, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}');
    !text.is_ascii() && text.chars().any(is_one)
}

/// Says that what follows is read from the right.
const FROM_THE_RIGHT: char = '\u{200f}';

/// Whether a number stands before the first letter of a text that is read from the right, as in a date.
fn begins_with_a_number(text: &str) -> bool {
    let first = text.find(|letter: char| letter.is_alphabetic() || letter == FROM_THE_RIGHT);
    first.is_some_and(|at| {
        let begins = text[at..].chars().next().map(String::from);
        text[..at].contains(char::is_numeric) && is_from_the_right(&begins.unwrap_or_default())
    })
}
/// A text that the client puts together itself, such as a date. Where it begins with a number and goes on from the
/// right, it gets the sign before it that says so: Linux would leave the number out, and Windows begin at the left.
pub fn led(text: String) -> String {
    match begins_with_a_number(&text) {
        true => format!("{FROM_THE_RIGHT}{text}"),
        false => text,
    }
}
/// Whether the lines of a text are drawn as [`marked`]: in an interface from the right, and on Linux wherever a number
/// would be left out.
pub(crate) fn needs_marks(text: &str) -> bool {
    is_from_the_right(text)
        && (sides::from_the_right() || cfg!(target_os = "linux") && begins_with_a_number(text))
}

/// A line that is read from the right even where it begins with a name in Latin letters, as every line of a page in
/// Arabic is. Windows would lay out each line from the left without it.
pub fn marked(line: &str) -> String {
    format!("{RIGHT}{line}{END}")
}

/// The words of a text, as `child` draws them. What may take several lines is given with `Sides::says`, which asks for
/// this where the language needs it.
pub fn flow(text: impl Into<SharedString>) -> Flow {
    let text = text.into();
    Flow {
        is_marked: needs_marks(&text),
        text,
        drawn: None,
    }
}

pub struct Flow {
    text: SharedString,
    is_marked: bool,
    drawn: Option<AnyElement>,
}

impl Element for Flow {
    type RequestLayoutState = ();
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
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let look = window.text_style();
        let text = self.text.clone();
        let mut drawn = if look.white_space == WhiteSpace::Nowrap {
            let text = if self.is_marked {
                marked(&text).into()
            } else {
                text
            };
            text.into_any_element()
        } else {
            let lines = look.line_clamp.unwrap_or(usize::MAX);
            cut::flowing(text, lines, self.is_marked).into_any_element()
        };
        let layout = drawn.request_layout(window, cx);
        self.drawn = Some(drawn);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(drawn) = &mut self.drawn {
            drawn.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(drawn) = &mut self.drawn {
            drawn.paint(window, cx);
        }
    }
}

/// The runs of a part of a text.
fn runs_of(runs: &[TextRun], part: Range<usize>) -> Vec<TextRun> {
    let mut from = 0;
    let runs = runs.iter().filter_map(|run| {
        let place = from..from + run.len;
        from = place.end;
        let len = part
            .end
            .min(place.end)
            .saturating_sub(part.start.max(place.start));
        (len > 0).then(|| TextRun { len, ..run.clone() })
    });
    runs.collect()
}

/// Where the lines of a text begin and end that have room, by how wide its parts are. A word that is wider than the
/// room has a line of its own.
fn lines(text: &str, room: Pixels, wide: impl Fn(Range<usize>) -> Pixels) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let (mut from, mut to, mut at) = (start, start, start);
        for word in line.split(' ') {
            let place = at..at + word.len();
            at = place.end + 1;
            if to > from && !place.is_empty() && wide(from..place.end) > room {
                out.push(from..to);
                from = place.start;
            }
            to = place.end;
        }
        out.push(from..end);
        start = end + 1;
    }
    out
}

/// The same for a text as it is drawn.
pub fn lines_of(
    text: &SharedString,
    runs: &[TextRun],
    letters: Pixels,
    room: Pixels,
    window: &Window,
) -> Vec<Range<usize>> {
    let wide = |place: Range<usize>| {
        if place.is_empty() {
            return px(0.);
        }
        let runs = runs_of(runs, place.clone());
        let words = SharedString::from(text[place].to_owned());
        let line = window.text_system().shape_line(words, letters, &runs, None);
        line.width()
    };
    if !text.contains('\n') && wide(0..text.len()) <= room {
        return std::iter::once(0..text.len()).collect();
    }
    lines(text, room, wide)
}

/// The text with a break at the end of each line. It is as long as before.
fn broken(text: &str, lines: &[Range<usize>]) -> SharedString {
    let mut out = String::with_capacity(text.len());
    for line in lines {
        // The space before a line, and those that end the one above, make room for the break.
        if let Some(gap) = line.start.checked_sub(1) {
            out.push_str(&text[out.len()..gap]);
            out.push('\n');
        }
        out.push_str(&text[line.clone()]);
    }
    out.push_str(&text[out.len()..]);
    out.into()
}

/// Text whose parts look different, as GPUI's `StyledText`, and in several lines also from the right.
pub struct Rich {
    text: SharedString,
    looks: Vec<(Range<usize>, HighlightStyle)>,
    fonts: Vec<(Range<usize>, SharedString)>,
    styled: StyledText,
    layout: TextLayout,
    /// How its letters look and, once its room is known, its lines, where it is from the right.
    runs: Option<Rc<Vec<TextRun>>>,
    drawn: Option<AnyElement>,
}

impl Rich {
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        let styled = StyledText::new(text.clone());
        Self {
            layout: styled.layout().clone(),
            styled,
            text,
            looks: vec![],
            fonts: vec![],
            runs: None,
            drawn: None,
        }
    }
    pub fn with_highlights(
        mut self,
        looks: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        self.looks = looks.into_iter().collect();
        self.styled = self.styled.with_highlights(self.looks.clone());
        self
    }
    pub fn with_font_family_overrides(
        mut self,
        fonts: impl IntoIterator<Item = (Range<usize>, SharedString)>,
    ) -> Self {
        self.fonts = fonts.into_iter().collect();
        self.styled = self.styled.with_font_family_overrides(self.fonts.clone());
        self
    }
    /// Where its letters stand, once it was laid out.
    pub fn layout(&self) -> &TextLayout {
        &self.layout
    }

    fn runs(&self, look: &TextStyle) -> Vec<TextRun> {
        let mut runs = vec![];
        let mut from = 0;
        let plain = |from: usize, to: usize| (to > from).then(|| look.to_run(to - from));
        for (place, how) in &self.looks {
            runs.extend(plain(from, place.start));
            runs.push(look.clone().highlight(*how).to_run(place.len()));
            from = place.end;
        }
        runs.extend(plain(from, self.text.len()));
        for (place, family) in &self.fonts {
            let mut from = 0;
            for run in &mut runs {
                if from >= place.start && from + run.len <= place.end {
                    run.font.family = family.clone();
                }
                from += run.len;
            }
        }
        runs
    }
}

impl Element for Rich {
    type RequestLayoutState = ();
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
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let look = window.text_style();
        // One line has no order of lines, and what ends with an ellipsis is the framework's.
        let is_whole = look.white_space == WhiteSpace::Normal && look.text_overflow.is_none();
        if !is_whole || !is_from_the_right(&self.text) {
            return self.styled.request_layout(None, inspector, window, cx);
        }
        let runs = Rc::new(self.runs(&look));
        self.runs = Some(runs.clone());
        let rem = window.rem_size();
        let (letters, high) = (
            look.font_size.to_pixels(rem),
            look.line_height_in_pixels(rem),
        );
        let text = self.text.clone();
        // It is asked several times about the same room.
        let last: RefCell<Option<(Option<Pixels>, Size<Pixels>)>> = RefCell::default();
        let layout =
            window.request_measured_layout(Style::default(), move |known, room, window, _| {
                let room = known.width.or(match room.width {
                    AvailableSpace::Definite(room) => Some(room),
                    _ => None,
                });
                if let Some((asked, size)) = *last.borrow()
                    && asked == room
                {
                    return size;
                }
                let most = room.unwrap_or(px(f32::MAX));
                let lines = lines_of(&text, &runs, letters, most, window);
                let wide = lines.iter().map(|line| {
                    let runs = runs_of(&runs, line.clone());
                    let words = SharedString::from(text[line.clone()].to_owned());
                    let line = window.text_system().shape_line(words, letters, &runs, None);
                    line.width().ceil()
                });
                let wide = wide.fold(px(0.), Pixels::max).min(most);
                let taken = size(wide, high * lines.len() as f32);
                *last.borrow_mut() = Some((room, taken));
                taken
            });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(runs) = &self.runs else {
            return self
                .styled
                .prepaint(None, inspector, bounds, &mut (), window, cx);
        };
        let letters = window.text_style().font_size.to_pixels(window.rem_size());
        // It may be as wide as its longest line, which must not be broken again.
        let room = bounds.size.width + px(0.5);
        let lines = lines_of(&self.text, runs, letters, room, window);
        let styled = StyledText::new(broken(&self.text, &lines)).with_runs(runs.to_vec());
        // Who asks where a letter stands asks the one that is drawn: both have the same places.
        self.layout = styled.layout().clone();
        let mut drawn = styled.into_any_element();
        let room = bounds.size.map(AvailableSpace::Definite);
        drawn.prepaint_as_root(bounds.origin, room, window, cx);
        self.drawn = Some(drawn);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        match &mut self.drawn {
            Some(drawn) => drawn.paint(window, cx),
            None => self
                .styled
                .paint(None, inspector, bounds, &mut (), &mut (), window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "one two three, four" in Arabic letters.
    const WORDS: &str = "\u{648}\u{627}\u{62d}\u{62f} \u{627}\u{62b}\u{646}\u{627}\u{646} \u{62b}\u{644}\u{627}\u{62b}\u{629}, \u{623}\u{631}\u{628}\u{639}\u{629}";

    #[test]
    fn a_text_is_known_by_its_letters() {
        assert!(is_from_the_right(WORDS));
        assert!(is_from_the_right("OWS \u{648}"));
        assert!(!is_from_the_right(
            "Gr\u{fc}\u{df}e, \u{4f60}\u{597d} \u{2014} 1"
        ));
    }

    #[test]
    fn a_number_before_words_from_the_right_is_told_to_belong_to_them() {
        let led_by_a_sign = |text: &str| led(text.to_owned()).starts_with(FROM_THE_RIGHT);
        assert!(led_by_a_sign(&format!("28 {WORDS}")));
        assert!(led_by_a_sign(&format!("9:00 \u{2013} 10:00 {WORDS}")));
        assert!(led_by_a_sign("\u{669}:\u{660}\u{660} \u{635}"));
        for whole in [WORDS, "28", "28 Dec", "Slack 28 \u{635}"] {
            assert!(!led_by_a_sign(whole), "{whole}");
        }
        let once = led(format!("28 {WORDS}"));
        assert_eq!(led(once.clone()), once);
    }

    /// As if every letter were as wide as another.
    fn even(text: &str) -> impl Fn(Range<usize>) -> Pixels {
        move |place| px(text[place].chars().count() as f32)
    }

    #[test]
    fn lines_are_broken_as_they_are_read_and_no_place_moves() {
        let lines = lines(WORDS, px(10.), even(WORDS));
        let words = lines.iter().map(|line| &WORDS[line.clone()]);
        let all: Vec<_> = WORDS.split(' ').collect();
        assert_eq!(
            words.collect::<Vec<_>>(),
            [&all[..2].join(" "), all[2], all[3]]
        );
        let out = broken(WORDS, &lines);
        assert_eq!(out.len(), WORDS.len());
        assert_eq!(out.replace('\n', " "), WORDS);
        assert_eq!(out.lines().count(), 3);
    }

    #[test]
    fn a_long_word_and_more_than_one_space_stay_whole() {
        let text = "one  two\n\nseventeen   six";
        let lines = lines(text, px(5.), even(text));
        let out = broken(text, &lines);
        assert_eq!(out, "one \ntwo\n\nseventeen  \nsix");
    }
}
