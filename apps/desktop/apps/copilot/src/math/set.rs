//! Sets a formula: every part gets its place against the line the formula stands on, and all of it is drawn at once.
//! How far parts stand from each other is TeX's.

use super::{Class, Letters, Mark, Node, Sides, read};
use gpui::{
    AnyElement, App, Bounds, ElementId, Font, FontStyle, FontWeight, Hsla, IntoElement,
    ParentElement, PathBuilder, Pixels, ShapedLine, SharedString, Styled, TextRun, Window, canvas,
    div, fill, point, prelude::*, px, size,
};
use gpui_component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use ows_ui::Paints;
use std::sync::{Arc, OnceLock};

/// The middle of a sign as `+`, over the line.
const AXIS: f32 = 0.25;
/// How thick a line is.
const LINE: f32 = 0.055;
/// The page's `math` is larger than the words around it.
const LARGER: f32 = 1.15;

/// Formulas in a text: between two signs in a line, or as a block of their own.
pub struct Math {
    pub block: bool,
}
impl MarkdownPlugin for Math {
    fn is_block(&self) -> bool {
        self.block
    }
    fn name(&self) -> &str {
        if self.block { "formula" } else { "math" }
    }
    fn parse(
        &self,
        node: &markdown_ast::Node,
        cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let text = match node {
            markdown_ast::Node::Math(math) if self.block => &math.value,
            // Words between two prices look like a formula, and end in a space.
            markdown_ast::Node::InlineMath(math)
                if !self.block && !math.value.ends_with(char::is_whitespace) =>
            {
                &math.value
            }
            _ => return None,
        };
        let formula = MarkdownNode::new(self.name().to_owned(), Arc::new(read(text)?));
        // Whoever takes a formula along gets it as it was written.
        let source = cx.node_source(node).unwrap_or(text).to_owned();
        Some(formula.text(source.clone()).markdown(source))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(formula) = node.data::<Arc<Node>>() else {
            return div().into_any_element();
        };
        let paint = cx.paint();
        let color = window.text_style().color;
        let (cell, _) = Set::new(px(14. * LARGER), color, window, cx).whole(formula, true);
        let start = node.source_range().map_or(0, |range| range.start);
        div()
            .id(ElementId::from(("formula", start)))
            .w_full()
            .overflow_x_scroll()
            .rounded(px(12.))
            .bg(paint.surface_container_low)
            .child(
                // As wide as the formula at least: one that is too long begins at the left, and is scrolled.
                div()
                    .flex()
                    .justify_center()
                    .min_w_full()
                    .w(cell.wide() + px(28.))
                    .p(px(14.))
                    .child(cell.drawn()),
            )
            .into_any_element()
    }
    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let formula = node.data::<Arc<Node>>()?;
        let color = context.text_style().color;
        let (cell, up) =
            Set::new(context.font_size() * LARGER, color, window, cx).whole(formula, false);
        Some(InlineElement::new(cell.drawn()).with_baseline(up))
    }
}

/// The first of these the computer has. Every one of them has the signs of mathematics, or what the system takes for
/// them.
fn family(cx: &App) -> SharedString {
    static FAMILY: OnceLock<SharedString> = OnceLock::new();
    let find = || {
        let all = cx.text_system().all_font_names();
        let known = [
            "STIX Two Text",
            "Cambria",
            "Latin Modern Roman",
            "Libertinus Serif",
            "DejaVu Serif",
            "Times New Roman",
            "Liberation Serif",
        ];
        let found = known
            .into_iter()
            .find(|name| all.iter().any(|one| one == name));
        found.unwrap_or("serif").into()
    };
    FAMILY.get_or_init(find).clone()
}

enum Ink {
    Words(Box<ShapedLine>),
    /// A filled line, by its width and height.
    Rule(Pixels, Pixels),
    /// A stroke through these points: one of them alone is a straight line, three are a curve.
    Stroke(Vec<Step>, Pixels),
}
type Place = (f32, f32);
enum Step {
    To(Place),
    Curve(Place, Place, Place),
}

/// A part that is set: how wide it is, and how far it goes over and under the line. Places are in pixels.
#[derive(Default)]
pub struct Cell {
    width: f32,
    up: f32,
    down: f32,
    ink: Vec<(f32, f32, Ink)>,
}
impl Cell {
    fn high(&self) -> f32 {
        self.up + self.down
    }
    fn wide(&self) -> Pixels {
        px(self.width)
    }
    /// Puts another part beside, over or under. `y` goes down from the line.
    fn put(&mut self, x: f32, y: f32, other: Self) {
        self.width = self.width.max(x + other.width);
        self.up = self.up.max(other.up - y);
        self.down = self.down.max(other.down + y);
        let ink = other.ink.into_iter();
        self.ink
            .extend(ink.map(|(left, top, ink)| (left + x, top + y, ink)));
    }
    fn beside(&mut self, other: Self) {
        self.put(self.width, 0., other);
    }
    fn drawn(self) -> AnyElement {
        let (width, height, up) = (px(self.width), px(self.high()), self.up);
        let ink = self.ink;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, cx| {
                let color = window.text_style().color;
                for (x, y, ink) in ink {
                    let at = bounds.origin + point(px(x), px(y + up));
                    match ink {
                        Ink::Words(line) => {
                            let high = line.ascent + line.descent;
                            let at = at - point(px(0.), line.ascent);
                            _ = line.paint(at, high, gpui::TextAlign::Left, None, window, cx);
                        }
                        Ink::Rule(width, height) => {
                            window.paint_quad(fill(Bounds::new(at, size(width, height)), color));
                        }
                        Ink::Stroke(steps, thick) => {
                            let to = |(x, y): Place| at + point(px(x), px(y));
                            let mut path = PathBuilder::stroke(thick);
                            for (place, step) in steps.iter().enumerate() {
                                match step {
                                    Step::To(end) if place == 0 => path.move_to(to(*end)),
                                    Step::To(end) => path.line_to(to(*end)),
                                    Step::Curve(end, one, two) => {
                                        path.cubic_bezier_to(to(*end), to(*one), to(*two));
                                    }
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, color);
                            }
                        }
                    }
                }
            },
        )
        .w(width)
        .h(height)
        .flex_none()
        .into_any_element()
    }
}

struct Set<'a> {
    size: f32,
    color: Hsla,
    family: SharedString,
    window: &'a mut Window,
}
/// How large a part is, and whether there is room for what stands over and under a sum.
#[derive(Clone, Copy)]
struct Look {
    em: f32,
    /// How often it was made smaller.
    small: u8,
    roomy: bool,
}
impl Look {
    fn smaller(self) -> Self {
        let by = [0.72, 0.8, 1.][self.small.min(2) as usize];
        Self {
            em: self.em * by,
            small: self.small + 1,
            roomy: false,
        }
    }
}

/// How far a letter goes over and under the line. A font says it of all its letters together only.
fn reach(letter: char) -> (f32, f32) {
    match letter {
        'a' | 'c' | 'e' | 'm'..='o' | 'r' | 's' | 'u'..='x' | 'z' => (0.47, 0.01),
        'g' | 'p' | 'q' | 'y' => (0.47, 0.22),
        'i' | 't' => (0.66, 0.01),
        'j' | 'f' | 'Q' => (0.68, 0.2),
        'A'..='Z' | 'a'..='z' | '0'..='9' => (0.69, 0.01),
        '.' => (0.1, 0.01),
        ',' => (0.1, 0.16),
        // The small Greek letters that are as high as a small letter, and those that go under the line.
        '\u{3b1}'
        | '\u{3b5}'
        | '\u{3b9}'
        | '\u{3ba}'
        | '\u{3bd}'
        | '\u{3bf}'
        | '\u{3c0}'
        | '\u{3c3}'..='\u{3c5}'
        | '\u{3c9}' => (0.47, 0.01),
        '\u{3b3}' | '\u{3b7}' | '\u{3bc}' | '\u{3c1}' | '\u{3c7}' | '\u{3c6}' => (0.47, 0.22),
        '\u{3b2}' | '\u{3b6}' | '\u{3be}' | '\u{3c8}' | '\u{3d5}' => (0.7, 0.2),
        '=' | '−' | '+' | '<' | '>' | '⋅' | '≈' | '∼' | '→' | '←' | '⋯' | '∘' | '∗' => {
            (0.53, 0.02)
        }
        '(' | ')' | '[' | ']' | '{' | '}' | '|' | '‖' | '/' | '⟨' | '⟩' => (0.74, 0.23),
        '′' => (0.7, 0.),
        _ => (0.7, 0.16),
    }
}

impl<'a> Set<'a> {
    fn new(size: Pixels, color: Hsla, window: &'a mut Window, cx: &App) -> Self {
        Self {
            size: size.into(),
            color,
            family: family(cx),
            window,
        }
    }
    /// A whole formula, and how far its line is from its top.
    fn whole(mut self, formula: &Node, roomy: bool) -> (Cell, Pixels) {
        let look = Look {
            em: self.size,
            small: 0,
            roomy,
        };
        let mut cell = self.set(formula, look);
        // A little room, so that no edge is cut.
        cell.up += 1.;
        cell.down += 1.;
        let up = px(cell.up);
        (cell, up)
    }
    fn words(&mut self, text: &str, letters: Letters, em: f32) -> Cell {
        let text = SharedString::from(text.replace(['\n', '\r'], " "));
        if text.is_empty() {
            return Cell::default();
        }
        let run = TextRun {
            len: text.len(),
            font: Font {
                style: match letters {
                    Letters::Slanted => FontStyle::Italic,
                    _ => FontStyle::Normal,
                },
                weight: match letters {
                    Letters::Bold => FontWeight::BOLD,
                    _ => FontWeight::NORMAL,
                },
                ..gpui::font(self.family.clone())
            },
            color: self.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let reaches = text.chars().map(reach);
        let (up, down) = reaches.fold((0f32, 0f32), |(up, down), (over, under)| {
            (up.max(over), down.max(under))
        });
        let line = self
            .window
            .text_system()
            .shape_line(text, px(em), &[run], None);
        Cell {
            width: line.width.into(),
            up: up * em,
            down: down * em,
            ink: vec![(0., 0., Ink::Words(line.into()))],
        }
    }
    /// The sign that stands at one side of something, drawn as high as that is.
    fn fence(&mut self, sign: char, high: f32, em: f32) -> Cell {
        let (up, down) = (high / 2. + AXIS * em, high / 2. - AXIS * em);
        if sign == '.' {
            return Cell::default();
        }
        // A font has the sign itself where that is high enough.
        if high <= em * 1.05 {
            return self.words(&sign.to_string(), Letters::Upright, em);
        }
        let (top, bottom, middle) = (-up, down, (down - up) / 2.);
        let thick = LINE * em * 1.15;
        let edge = thick / 2.;
        let wide = em
            * if matches!(sign, '{' | '}') {
                0.46
            } else {
                0.36
            };
        // What opens is drawn, and what closes is that turned around.
        let turned = matches!(sign, ')' | ']' | '}' | '⟩' | '⌋' | '⌉');
        let x = |x: f32| if turned { wide - x } else { x };
        let (near, far) = (em * 0.1, wide - em * 0.04);
        let (top, bottom) = (top + edge, bottom - edge);
        let steps = match sign {
            '(' | ')' => {
                let bend = (high * 0.28).min(em);
                vec![vec![
                    Step::To((x(far), top)),
                    Step::Curve(
                        (x(far), bottom),
                        (x(near - em * 0.06), top + bend),
                        (x(near - em * 0.06), bottom - bend),
                    ),
                ]]
            }
            '{' | '}' => {
                let (stem, bend) = (wide * 0.52, em * 0.32);
                vec![vec![
                    Step::To((x(far), top)),
                    Step::Curve(
                        (x(stem), top + bend),
                        (x(stem), top),
                        (x(stem), top + bend * 0.4),
                    ),
                    Step::To((x(stem), middle - bend)),
                    Step::Curve(
                        (x(near * 0.6), middle),
                        (x(stem), middle - bend * 0.35),
                        (x(stem * 0.8), middle),
                    ),
                    Step::Curve(
                        (x(stem), middle + bend),
                        (x(stem * 0.8), middle),
                        (x(stem), middle + bend * 0.35),
                    ),
                    Step::To((x(stem), bottom - bend)),
                    Step::Curve(
                        (x(far), bottom),
                        (x(stem), bottom - bend * 0.4),
                        (x(stem), bottom),
                    ),
                ]]
            }
            '⟨' | '⟩' => vec![vec![
                Step::To((x(far), top)),
                Step::To((x(near), middle)),
                Step::To((x(far), bottom)),
            ]],
            '|' | '‖' => {
                let line = |at: f32| vec![Step::To((at, top)), Step::To((at, bottom))];
                match sign {
                    '|' => vec![line(em * 0.14)],
                    _ => vec![line(em * 0.12), line(em * 0.3)],
                }
            }
            '/' => vec![vec![Step::To((far, top)), Step::To((near, bottom))]],
            _ => {
                let mut steps = vec![Step::To((x(near), top)), Step::To((x(near), bottom))];
                if !matches!(sign, '⌊' | '⌋') {
                    steps.insert(0, Step::To((x(far), top)));
                }
                if !matches!(sign, '⌈' | '⌉') {
                    steps.push(Step::To((x(far), bottom)));
                }
                vec![steps]
            }
        };
        let width = match sign {
            '|' => em * 0.28,
            '‖' => em * 0.42,
            _ => wide,
        };
        let ink = steps
            .into_iter()
            .map(|steps| (0., 0., Ink::Stroke(steps, px(thick))));
        Cell {
            width,
            up,
            down,
            ink: ink.collect(),
        }
    }

    fn set(&mut self, node: &Node, look: Look) -> Cell {
        let em = look.em;
        let rule = (LINE * em).max(0.8);
        match node {
            Node::Row(parts) => self.row(parts, look),
            Node::Sign(text, _, letters) => {
                let mut cell = self.words(text, *letters, em);
                // A slanted letter leans over its own end.
                let leans = text
                    .chars()
                    .next_back()
                    .is_some_and(|last| "fJTVWY".contains(last));
                if *letters == Letters::Slanted && leans {
                    cell.width += em * 0.06;
                }
                cell
            }
            Node::Space(wide) => Cell {
                width: wide * em,
                ..Default::default()
            },
            Node::Large(sign) => {
                let by = if look.roomy { 1.5 } else { 1.1 };
                let words = self.words(&sign.to_string(), Letters::Upright, em * by);
                let mut cell = Cell::default();
                // The middle of the sign stands at the middle of the others.
                cell.put(0., (0.26 * by - AXIS) * em, words);
                let half = em
                    * by
                    * if "∫∬∭∮".contains(*sign) {
                        0.58
                    } else {
                        0.5
                    };
                (cell.up, cell.down) = (half + AXIS * em, half - AXIS * em);
                cell
            }
            Node::Fraction { over, under, line } => {
                // One in a line of words is small, as every one inside another.
                let inner = if look.roomy {
                    Look {
                        roomy: false,
                        ..look
                    }
                } else {
                    look.smaller()
                };
                let (over, under) = (self.set(over, inner), self.set(under, inner));
                let wide = over.width.max(under.width) + em * 0.16;
                let gap = em * if look.roomy { 0.2 } else { 0.12 };
                let side = em * 0.08;
                let axis = -AXIS * em;
                let mut cell = Cell::default();
                let (up, down) = (axis - rule / 2. - gap - over.down, axis + rule / 2. + gap);
                cell.put(side + (wide - over.width) / 2., up, over);
                cell.put(side + (wide - under.width) / 2., down + under.up, under);
                if *line {
                    cell.ink
                        .push((side, axis - rule / 2., Ink::Rule(px(wide), px(rule))));
                }
                cell.width = wide + side * 2.;
                cell
            }
            Node::Root { degree, of } => {
                let held = self.set(of, look);
                let gap = em * 0.12;
                let (top, bottom) = (-held.up - gap, held.down.max(em * 0.02));
                let high = bottom - top;
                let hook = em * 0.55;
                let degree = degree
                    .as_ref()
                    .map(|degree| self.set(degree, look.smaller().smaller()));
                let before = degree
                    .as_ref()
                    .map_or(0., |one| (one.width - em * 0.22).max(0.));
                let steps = vec![
                    Step::To((before + em * 0.04, bottom - high.min(em * 1.6) * 0.42)),
                    Step::To((before + em * 0.14, bottom - high.min(em * 1.6) * 0.47)),
                    Step::To((before + em * 0.3, bottom)),
                    Step::To((before + hook, top)),
                    Step::To((before + hook + held.width + em * 0.08, top)),
                ];
                let mut cell = Cell {
                    width: before + hook + held.width + em * 0.12,
                    up: -top + rule,
                    down: bottom,
                    ink: vec![(0., 0., Ink::Stroke(steps, px(rule)))],
                };
                if let Some(degree) = degree {
                    let y = bottom - high.min(em * 1.6) * 0.55 - degree.down;
                    cell.put(0., y, degree);
                }
                cell.put(before + hook + em * 0.04, 0., held);
                cell
            }
            Node::Script {
                base,
                below,
                above,
                limits,
            } => {
                let mut cell = self.set(base, look);
                let inner = look.smaller();
                let below = below.as_ref().map(|one| self.set(one, inner));
                let above = above.as_ref().map(|one| self.set(one, inner));
                let covers = matches!(**base, Node::Marked { .. } | Node::Sign(..) | Node::Row(_));
                let sum = matches!(**base, Node::Large(_));
                if *limits && (look.roomy || (covers && !sum && !is_name(base))) {
                    let wide = [Some(&cell), below.as_ref(), above.as_ref()];
                    let wide = wide.into_iter().flatten().map(|one| one.width);
                    let wide = wide.fold(0., f32::max);
                    let mut all = Cell::default();
                    let (up, down) = (cell.up, cell.down);
                    all.put((wide - cell.width) / 2., 0., cell);
                    if let Some(above) = above {
                        let y = -up - em * 0.12 - above.down;
                        all.put((wide - above.width) / 2., y, above);
                    }
                    if let Some(below) = below {
                        let y = down + em * 0.12 + below.up;
                        all.put((wide - below.width) / 2., y, below);
                    }
                    all.width = wide;
                    return all;
                }
                let x = cell.width + em * 0.03;
                let tall = cell.up > em * 0.8 || cell.down > em * 0.3;
                let rise = if tall { cell.up - em * 0.38 } else { em * 0.38 };
                let drop = if tall {
                    cell.down + em * 0.08
                } else {
                    em * 0.18
                };
                let (mut rise, mut drop) = (rise.max(em * 0.38), drop.max(em * 0.18));
                if let (Some(above), Some(below)) = (&above, &below) {
                    // They do not touch each other.
                    let gap = (rise - above.down) + (drop - below.up);
                    let lacks = (em * 0.14 - gap).max(0.);
                    rise += lacks / 2.;
                    drop += lacks / 2.;
                }
                // What stands below an integral stands under its foot, which is further left.
                let foot = match &**base {
                    Node::Large(sign) if "∫∬∭∮".contains(*sign) => em * 0.3,
                    _ => 0.,
                };
                if let Some(above) = above {
                    cell.put(x, -rise, above);
                }
                if let Some(below) = below {
                    cell.put(x - foot, drop, below);
                }
                cell.width += em * 0.04;
                cell
            }
            Node::Boxed(of) => {
                let held = self.set(of, look);
                let room = em * 0.3;
                let (width, up, down) = (held.width, held.up + room, held.down + room);
                let mut cell = Cell::default();
                cell.put(room, 0., held);
                let (right, thick) = (width + room * 2., px(rule));
                let corners = [
                    (0., -up),
                    (right, -up),
                    (right, down),
                    (0., down),
                    (0., -up),
                ];
                let steps = corners.into_iter().map(Step::To).collect();
                cell.ink.push((0., 0., Ink::Stroke(steps, thick)));
                (cell.width, cell.up, cell.down) = (right, up, down);
                cell
            }
            Node::Fence(open, of, close) => {
                let held = self.set(of, look);
                // As far over the middle as under it.
                let axis = AXIS * em;
                let half = (held.up - axis).max(held.down + axis);
                let high = half * 2. + em * 0.06;
                let mut cell = self.fence(*open, high, em);
                cell.width += em * 0.04;
                cell.beside(held);
                cell.width += em * 0.04;
                let close = self.fence(*close, high, em);
                cell.beside(close);
                cell
            }
            Node::Tall(sign, by) => self.fence(*sign, em * by, em),
            Node::Grid { rows, sides, lines } => self.grid(rows, *sides, lines, look),
            Node::Marked {
                of,
                mark,
                above,
                wide,
            } => self.marked(of, *mark, *above, *wide, look),
        }
    }

    fn row(&mut self, parts: &[Node], look: Look) -> Cell {
        let em = look.em;
        let mut all = Cell::default();
        let mut before: Option<Class> = None;
        for (at, part) in parts.iter().enumerate() {
            let mut class = class_of(part);
            // A sign that has nothing before it or after it belongs to the number: -1.
            let alone = matches!(
                before,
                None | Some(Class::Binary | Class::Relation | Class::Open | Class::Comma)
            ) || at + 1 == parts.len();
            if class == Class::Binary && alone {
                class = Class::Plain;
            }
            let is_space = matches!(part, Node::Space(_));
            if let (Some(before), false) = (before, is_space) {
                all.width += apart(before, class) * em * if look.small > 0 { 0.4 } else { 1. };
            }
            let cell = self.set(part, look);
            all.beside(cell);
            // A space that goes back makes a row narrower.
            if let Node::Space(wide) = part {
                all.width += wide.min(0.) * em;
            } else {
                before = Some(class);
            }
        }
        all
    }

    fn grid(&mut self, rows: &[Vec<Node>], sides: Sides, lines: &[usize], look: Look) -> Cell {
        let em = look.em;
        // Each part of a formula in several lines has as much room as a formula of its own.
        let inner = Look {
            roomy: sides == Sides::Turns && look.roomy,
            ..look
        };
        let rows: Vec<Vec<Cell>> = rows
            .iter()
            .map(|row| row.iter().map(|cell| self.set(cell, inner)).collect())
            .collect();
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let wide = |at: usize| {
            let cells = rows.iter().filter_map(|row| row.get(at));
            cells.map(|cell| cell.width).fold(0., f32::max)
        };
        let wides: Vec<f32> = (0..columns).map(wide).collect();
        let gap = |at: usize| match sides {
            // `a &= b` is one line, and only every second column begins another.
            Sides::Turns if at % 2 == 1 => 0.,
            Sides::Turns => em * 2.,
            _ => em,
        };
        let mut starts = vec![0.];
        for at in 1..=columns {
            let next = starts[at - 1] + wides[at - 1] + if at < columns { gap(at) } else { 0. };
            starts.push(next);
        }
        let mut heights = vec![];
        let mut y = 0.;
        for (at, row) in rows.iter().enumerate() {
            let up = row.iter().map(|cell| cell.up).fold(em * 0.7, f32::max);
            let down = row.iter().map(|cell| cell.down).fold(em * 0.2, f32::max);
            y += up + if at > 0 { em * 0.35 } else { 0. };
            heights.push(y);
            y += down;
        }
        let top = -y / 2. - AXIS * em;
        let mut all = Cell::default();
        for (row, line) in rows.into_iter().zip(heights) {
            for (at, cell) in row.into_iter().enumerate() {
                let room = wides[at] - cell.width;
                let x = match sides {
                    Sides::Middle => room / 2.,
                    Sides::Left => 0.,
                    Sides::Turns if at % 2 == 0 => room,
                    Sides::Turns => em * 0.278,
                };
                all.put(starts[at] + x, top + line, cell);
            }
        }
        let rule = (LINE * em).max(0.8);
        for at in lines {
            let x = match starts.get(*at) {
                Some(start) if *at > 0 && *at < columns => start - em / 2.,
                Some(start) => *start,
                None => continue,
            };
            all.ink.push((x, top, Ink::Rule(px(rule), px(y))));
        }
        (all.up, all.down) = (all.up.max(-top), all.down.max(y + top));
        all.width = all.width.max(starts[columns]);
        all
    }

    fn marked(&mut self, of: &Node, mark: Mark, above: bool, wide: bool, look: Look) -> Cell {
        let em = look.em;
        let mut cell = self.set(of, look);
        let thick = (LINE * em).max(0.8);
        // A mark over one letter stands over its middle, and a slanted letter leans to the right.
        let slanted = matches!(of, Node::Sign(_, _, Letters::Slanted));
        let half = if wide { cell.width / 2. } else { em * 0.2 };
        let middle = cell.width / 2. + if slanted && !wide { em * 0.06 } else { 0. };
        let (left, right) = (middle - half, middle + half);
        let gap = em * 0.1;
        let high = match mark {
            Mark::Bar => thick,
            Mark::Hat | Mark::Tilde => em * 0.14,
            Mark::Arrow => em * 0.18,
            Mark::Dot | Mark::Dots => em * 0.12,
            Mark::Brace => em * 0.3,
        };
        let base = if above {
            -cell.up - gap
        } else {
            cell.down + gap
        };
        let far = if above { base - high } else { base + high };
        let line = |steps: Vec<Step>| (0., 0., Ink::Stroke(steps, px(thick)));
        match mark {
            Mark::Bar => {
                let top = if above { far } else { base };
                let rule = Ink::Rule(px(right - left), px(thick));
                cell.ink.push((left, top, rule));
            }
            Mark::Hat => cell.ink.push(line(vec![
                Step::To((left, base)),
                Step::To((middle, far)),
                Step::To((right, base)),
            ])),
            Mark::Tilde => cell.ink.push(line(vec![
                Step::To((left, base)),
                Step::Curve(
                    (right, far),
                    (left + half * 0.7, far - high * 0.7),
                    (right - half * 0.7, base + high * 0.7),
                ),
            ])),
            Mark::Arrow => {
                let y = (base + far) / 2.;
                let head = em * 0.1;
                cell.ink
                    .push(line(vec![Step::To((left, y)), Step::To((right, y))]));
                cell.ink.push(line(vec![
                    Step::To((right - head, y - head * 0.8)),
                    Step::To((right, y)),
                    Step::To((right - head, y + head * 0.8)),
                ]));
            }
            Mark::Dot | Mark::Dots => {
                let dot = em * 0.1;
                let at = match mark {
                    Mark::Dot => vec![middle],
                    _ => vec![middle - em * 0.11, middle + em * 0.11],
                };
                let dots = at.into_iter();
                cell.ink
                    .extend(dots.map(|x| (x - dot / 2., far, Ink::Rule(px(dot), px(dot)))));
            }
            Mark::Brace => {
                let (mid, bend) = ((base + far) / 2., em * 0.2);
                cell.ink.push(line(vec![
                    Step::To((left, base)),
                    Step::Curve((left + bend, mid), (left, mid), (left + bend * 0.4, mid)),
                    Step::To((middle - bend, mid)),
                    Step::Curve((middle, far), (middle - bend * 0.3, mid), (middle, mid)),
                    Step::Curve(
                        (middle + bend, mid),
                        (middle, mid),
                        (middle + bend * 0.3, mid),
                    ),
                    Step::To((right - bend, mid)),
                    Step::Curve((right, base), (right - bend * 0.4, mid), (right, mid)),
                ]));
            }
        }
        match above {
            true => cell.up = -far + thick,
            false => cell.down = far + thick,
        }
        cell
    }
}

/// Whether it is a name as `lim`, and no sign that something was put over on purpose.
fn is_name(node: &Node) -> bool {
    matches!(node, Node::Sign(_, Class::Operator, _))
}
fn class_of(node: &Node) -> Class {
    match node {
        Node::Sign(_, class, _) => *class,
        Node::Large(_) => Class::Operator,
        Node::Script { base, .. } => class_of(base),
        _ => Class::Plain,
    }
}
/// How far two parts stand from each other: TeX's thin, middle and thick space.
fn apart(before: Class, after: Class) -> f32 {
    use Class::{Binary, Close, Comma, Open, Operator, Plain, Relation};
    match (before, after) {
        (Relation, Relation) => 0.,
        (Relation, _) | (_, Relation) => 0.278,
        (Binary, _) | (_, Binary) => 0.222,
        (Comma, _) => 0.167,
        (Operator, Open | Close | Comma) => 0.,
        (Operator, _) | (Plain | Close, Operator) => 0.167,
        _ => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_stand_apart_by_what_they_are() {
        assert_eq!(apart(Class::Plain, Class::Relation), 0.278);
        assert_eq!(apart(Class::Binary, Class::Plain), 0.222);
        // `sin x` has a space and `sin(x)` has none.
        assert!(apart(Class::Operator, Class::Plain) > 0.);
        assert_eq!(apart(Class::Operator, Class::Open), 0.);
        assert_eq!(apart(Class::Plain, Class::Plain), 0.);
    }

    #[test]
    fn what_stands_over_another_makes_it_higher() {
        let one = || Cell {
            width: 4.,
            up: 5.,
            down: 1.,
            ink: vec![],
        };
        let mut all = one();
        all.put(1., -6., one());
        assert_eq!((all.width, all.up, all.down), (5., 11., 1.));
        all.put(0., 3., one());
        assert_eq!((all.width, all.up, all.down), (5., 11., 4.));
        all.beside(one());
        assert_eq!(all.width, 9.);
    }
}
