//! The one large figure of a widget, with its letters as close as the page's.

use super::{Frame, u};
use gpui::{
    App, AvailableSpace, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, LineLayout, Pixels, ShapedLine, ShapedRun, SharedString, Style, TextStyle, Window,
    div, prelude::*, px, size,
};
use std::{panic::Location, sync::Arc};

/// How much closer the letters stand, in ems. The page takes it off behind the last one too.
const CLOSER: f32 = -0.035;

/// Roughly how wide a text is in ems, as the page reckons it.
fn ems(text: &str) -> f32 {
    let width: f32 = (text.chars())
        .map(|letter| match letter {
            '.' | ',' | ':' | ';' | '\'' | '’' | ' ' | '\u{a0}' | '\u{202f}' | '|' => 0.29,
            '1' | 'I' | 'i' | 'j' | 'l' => 0.5,
            'M' | 'W' | '%' | '€' | '¥' | '£' | '$' => 0.86,
            '\u{1100}'..='\u{11ff}'
            | '\u{2e80}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff00}'..='\u{ff60}' => 1.02,
            _ => 0.635,
        })
        .sum();
    // The page writes it with two places.
    (width.max(0.6) * 100.).round() / 100.
}
fn high(frame: &Frame) -> f32 {
    if frame.compact { 34. } else { 48. }
}
/// The one figure of a widget. All are of one height, and a long one shrinks to its place, which is `room` wide.
pub fn figure(words: impl Into<SharedString>, room: f32, frame: &Frame) -> Div {
    let words = words.into();
    let size = high(frame).min(room / ems(&words));
    div()
        .flex_none()
        .min_w_0()
        .text_size(u(size))
        .line_height(u(size * 0.8))
        .pb(u(size * 0.04))
        .child(Close(words))
}

/// The same beside words of its own, which begin where the page reckons that it ends. It takes no more than `most`.
pub fn figure_beside(words: impl Into<SharedString>, most: f32, frame: &Frame) -> Div {
    let words = words.into();
    let wide = (ems(&words) * high(frame)).min(most);
    figure(words, wide, frame).w(u(wide))
}

/// Text in one line with its letters closer together, which the framework has no measure for.
struct Close(SharedString);

impl Close {
    fn line(&self, style: &TextStyle, window: &Window) -> ShapedLine {
        let size = style.font_size.to_pixels(window.rem_size());
        let runs = [style.to_run(self.0.len())];
        let text = window.text_system();
        let mut line = text.shape_line(self.0.clone(), size, &runs, None);
        *line = Arc::new(closer(&line, size * CLOSER));
        line
    }
}
/// The same line with something added behind each of its letters.
fn closer(line: &LineLayout, each: Pixels) -> LineLayout {
    let mut put = 0.;
    let runs = line.runs.iter().map(|run| {
        let glyphs = run.glyphs.iter().cloned().map(|mut glyph| {
            glyph.position.x += each * put;
            put += 1.;
            glyph
        });
        ShapedRun {
            font_id: run.font_id,
            glyphs: glyphs.collect(),
        }
    });
    let runs = runs.collect();
    LineLayout {
        runs,
        width: line.width + each * put,
        ..*line
    }
}

impl Element for Close {
    type RequestLayoutState = TextStyle;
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
    ) -> (LayoutId, TextStyle) {
        // In pixels, since a sample has a scale of its own only while its elements are asked for.
        let (mut style, rem) = (window.text_style(), window.rem_size());
        let high = style.line_height_in_pixels(rem);
        style.font_size = style.font_size.to_pixels(rem).into();
        style.line_height = high.into();
        let wide = self.line(&style, window).width();
        let layout = window.request_measured_layout(Style::default(), move |known, room, _, _| {
            let least = matches!(room.width, AvailableSpace::MinContent);
            let own = if least { px(0.) } else { wide };
            size(known.width.unwrap_or(own), high)
        });
        (layout, style)
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut TextStyle,
        _: &mut Window,
        _: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut TextStyle,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let line = self.line(style, window);
        let high = style.line_height_in_pixels(window.rem_size());
        let room = Some(bounds.size.width);
        let _ = line.paint(bounds.origin, high, style.text_align, room, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ShapedGlyph, point};

    #[test]
    fn a_long_figure_shrinks_to_its_place() {
        assert!(ems("7") < ems("42") && ems("42") < ems("1:23"));
        assert!(ems("¥86,400") > 3.);
        assert!(ems("三天") > 2.);
    }

    #[test]
    fn letters_stand_closer_behind_the_last_one_too() {
        let glyphs = [0., 30., 60.].map(|x| ShapedGlyph {
            id: gpui::GlyphId(0),
            position: point(px(x), px(0.)),
            index: 0,
            is_emoji: false,
        });
        let line = LineLayout {
            width: px(90.),
            runs: vec![ShapedRun {
                font_id: gpui::FontId(0),
                glyphs: glyphs.into_iter().collect(),
            }],
            ..LineLayout::default()
        };
        let line = closer(&line, px(-2.));
        let places = line.runs[0].glyphs.iter().map(|glyph| glyph.position.x);
        assert_eq!(places.collect::<Vec<_>>(), [px(0.), px(28.), px(56.)]);
        assert_eq!(line.width, px(84.));
    }
}
