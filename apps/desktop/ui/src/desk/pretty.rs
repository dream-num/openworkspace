//! A text of a few lines that does not end with one short word, as the page asks of its titles (`text-wrap: pretty`).

use crate::cut::{CutIn, cut_in};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, SharedString, Window, prelude::*,
};
use std::panic::Location;

/// A last line under this part of the room is a short one, as Chrome has it.
const SHORT: f32 = 1. / 3.;
/// So many lines at the end are broken again.
const AGAIN: usize = 4;

pub struct Pretty {
    text: SharedString,
    lines: usize,
}
/// The same as [`cut_in`] with better breaks.
pub fn pretty(text: impl Into<SharedString>, lines: usize) -> Pretty {
    let text = text.into();
    Pretty { text, lines }
}
impl Pretty {
    /// The text with the breaks it gets in a room, where they are others than the usual ones.
    fn broken(&self, room: Pixels, window: &Window) -> Option<String> {
        let look = window.text_style();
        let size = look.font_size.to_pixels(window.rem_size());
        // What has breaks of its own, and what is cut, stays as it is.
        if self.text.is_empty() || self.text.contains(['\n', '\r']) {
            return None;
        }
        let run = look.to_run(self.text.len());
        let line = (window.text_system()).shape_line(self.text.clone(), size, &[run], None);
        if line.width() <= room {
            return None;
        }
        let at = |place: usize| f32::from(line.x_for_index(place));
        let breaks = breaks(&self.text, f32::from(room), at)?;
        (breaks.len() < self.lines).then(|| with_breaks(&self.text, &breaks))
    }
}

/// Where a line may end: after a space, and between two letters of a script without spaces.
fn stops(text: &str) -> Vec<usize> {
    let wide = |letter: char| matches!(letter, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}');
    let shuts = |letter: char| {
        matches!(
            letter,
            '\u{3001}'
                | '\u{3002}'
                | '\u{300b}'
                | '\u{300d}'
                | '\u{300f}'
                | '\u{3011}'
                | '\u{ff01}'
                | '\u{ff09}'
                | '\u{ff0c}'
                | '\u{ff1a}'
                | '\u{ff1b}'
                | '\u{ff1f}'
        )
    };
    let opens = |letter: char| {
        matches!(
            letter,
            '\u{300a}' | '\u{300c}' | '\u{300e}' | '\u{3010}' | '\u{ff08}'
        )
    };
    let letters = text.char_indices().zip(text.chars().skip(1));
    letters
        .filter(|&((_, one), next)| {
            (one == ' ' && next != ' ')
                || ((wide(one) || wide(next)) && !shuts(next) && !opens(one) && next != ' ')
        })
        .map(|((at, one), _)| at + one.len_utf8())
        .collect()
}

/// Where the lines end when the last would be a single short word. `None` when the usual breaks are good. `at` says how
/// far from the start a place in the text is.
fn breaks(text: &str, room: f32, at: impl Fn(usize) -> f32) -> Option<Vec<usize>> {
    let stops = stops(text);
    let wide = |from: usize, to: usize| at(from + text[from..to].trim_end().len()) - at(from);
    // The usual breaks: each line takes what has room.
    let (mut usual, mut from) = (vec![], 0);
    while wide(from, text.len()) > room {
        let next = (stops.iter().copied())
            .filter(|&stop| stop > from)
            .take_while(|&stop| wide(from, stop) <= room)
            .last()?;
        usual.push(next);
        from = next;
    }
    let last = *usual.last()?;
    if wide(last, text.len()) >= room * SHORT || stops.iter().any(|&stop| stop > last) {
        return None;
    }
    // The last lines are broken again so that the last has one word more, and the others are filled evenly.
    let kept = (usual.len() + 1).saturating_sub(AGAIN);
    let start = kept.checked_sub(1).map_or(0, |line| usual[line]);
    let mut stops: Vec<usize> = (stops.into_iter())
        .filter(|&stop| stop > start && stop < last)
        .collect();
    if stops.is_empty() {
        return None;
    }
    stops.push(text.len());
    // For each number of lines, the best way to each stop: what is left empty, and the stop before.
    let mut ways: Vec<Vec<Option<(f32, usize)>>> = vec![];
    for line in 0..=usual.len() - kept {
        let way = stops.iter().enumerate().map(|(to, &stop)| {
            let left = |from: usize| {
                let left = 1. - wide(from, stop) / room;
                (left >= 0.).then_some(if stop == text.len() { 0. } else { left * left })
            };
            if line == 0 {
                return left(start).map(|left| (left, 0));
            }
            let before = ways[line - 1][..to].iter().enumerate();
            before
                .filter_map(|(at, way)| Some((way.as_ref()?.0 + left(stops[at])?, at)))
                .min_by(|one, two| one.0.total_cmp(&two.0))
        });
        let way = way.collect();
        ways.push(way);
    }
    let mut better = vec![];
    let mut to = stops.len() - 1;
    for line in (1..ways.len()).rev() {
        to = ways[line][to]?.1;
        better.push(stops[to]);
    }
    better.reverse();
    let better = [&usual[..kept], &better].concat();
    (better != usual).then_some(better)
}
fn with_breaks(text: &str, breaks: &[usize]) -> String {
    let (mut lines, mut from) = (vec![], 0);
    for &to in breaks.iter().chain([&text.len()]) {
        lines.push(text[from..to].trim_end());
        from = to;
    }
    lines.join("\n")
}

impl Element for Pretty {
    type RequestLayoutState = AnyElement;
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
    ) -> (LayoutId, AnyElement) {
        let usual: CutIn = cut_in(self.text.clone(), self.lines);
        let mut usual = usual.into_any_element();
        (usual.request_layout(window, cx), usual)
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shown: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(text) = self.broken(bounds.size.width, window) else {
            shown.prepaint(window, cx);
            return;
        };
        // As many lines as the usual ones, so it takes the same place.
        *shown = cut_in(text, self.lines).into_any_element();
        let room = bounds.size.map(AvailableSpace::Definite);
        shown.prepaint_as_root(bounds.origin, room, window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        shown: &mut AnyElement,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        shown.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each letter is ten wide.
    fn lines(text: &str, room: f32) -> Option<String> {
        let at =
            |place: usize| f32::from(u16::try_from(text[..place].chars().count()).unwrap()) * 10.;
        breaks(text, room, at).map(|breaks| with_breaks(text, &breaks))
    }

    #[test]
    fn a_short_last_word_gets_company() {
        let text = "Approve the budget for the launch?";
        assert_eq!(
            lines(text, 270.).as_deref(),
            Some("Approve the budget for\nthe launch?")
        );
        // Long enough, or more than a word, and it stays.
        assert_eq!(lines(text, 200.), None);
        assert_eq!(lines("Sort the notes a b", 150.), None);
        assert_eq!(lines("Launch?", 40.), None);
    }

    #[test]
    fn a_script_without_spaces_moves_a_letter() {
        let text = "\u{4e00}\u{4e8c}\u{4e09}\u{56db}\u{4e94}\u{516d}\u{4e03}\u{516b}\u{4e5d}";
        assert_eq!(
            lines(text, 80.).as_deref(),
            Some("\u{4e00}\u{4e8c}\u{4e09}\u{56db}\u{4e94}\u{516d}\u{4e03}\n\u{516b}\u{4e5d}")
        );
    }
}
