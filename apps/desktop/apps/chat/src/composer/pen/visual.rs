//! The message owns its source. Only the block being edited uses the native
//! text field. Its offsets refer back to the same bytes as the Markdown reader.
use super::{Composer, Look, Looks, Mark, blocks::Block, dressed};
use crate::{
    draft::Pick,
    markdown::{parse_draft, table_source},
    text::{LIMIT, units},
};
use gpui::{
    AnyElement, Bounds, Context, DragMoveEvent, InteractiveElement, IntoElement, ParentElement,
    Pixels, StatefulInteractiveElement, Styled, StyledText, Window, div, prelude::FluentBuilder,
    px,
};
use markdown::mdast::Node;
use ows_ui::{
    Named, Paints, Sides, Words,
    edge::{Limits, Moved, Side, edge},
    parts::{column, row},
    sides,
};
use std::{ops::Range, rc::Rc};

#[derive(Clone)]
struct ColumnGrip {
    table: usize,
    column: usize,
    count: usize,
    bounds: Rc<std::cell::Cell<Bounds<Pixels>>>,
}

impl ColumnGrip {
    fn limits() -> Limits {
        Limits::new(64., px(960.))
    }

    fn resize(&self, composer: &mut Composer, moved: Moved) {
        let Moved::To(width) = moved else {
            composer.pen.widths.remove(&self.table);
            return;
        };
        let widths = composer.pen.widths.entry(self.table).or_default();
        if widths.len() != self.count {
            *widths = vec![self.bounds.get().size.width; self.count];
        }
        widths[self.column] = Self::limits().hold(width);
    }
}

#[derive(Default)]
pub(super) struct Visual {
    pieces: Vec<Piece>,
    active: usize,
    tables: usize,
}

#[derive(Default)]
pub(super) struct Piece {
    span: Range<usize>,
    pub looks: Looks,
    // For each visible byte, its position before hiding Markdown markers.
    places: Vec<usize>,
    empty: usize,
    heading: u8,
    code: bool,
    cell: Option<Cell>,
}

struct Cell {
    table: Range<usize>,
    order: usize,
    row: usize,
    column: usize,
    width: usize,
}

fn span(node: &Node) -> Option<Range<usize>> {
    let position = node.position()?;
    Some(position.start.offset..position.end.offset)
}

impl Piece {
    fn append(&mut self, raw: &str, range: Range<usize>, look: Look) -> Option<()> {
        self.looks.append(raw.get(range.clone())?, look);
        self.places.extend(range);
        Some(())
    }

    fn inline(&mut self, raw: &str, node: &Node, look: Look) -> Option<()> {
        let range = span(node)?;
        let source = raw.get(range.clone())?;
        let look = match node {
            Node::Strong(_) => look.with(Mark::Bold),
            Node::Emphasis(_) => look.with(Mark::Italic),
            Node::Delete(_) => look.with(Mark::Strike),
            Node::InlineCode(code) => {
                let start = range.start + source.find(&code.value).unwrap_or_default();
                return self.append(raw, start..start + code.value.len(), look.with(Mark::Code));
            }
            Node::Code(code) => {
                self.code = true;
                let from = source.find('\n').map_or(0, |at| at + 1);
                self.empty =
                    range.start + source[from..].find(&code.value).map_or(0, |at| from + at);
                return self.append(raw, self.empty..self.empty + code.value.len(), Look::BLOCK);
            }
            Node::Image(image) => {
                let start = range.start + 2;
                return self.append(raw, start..start + image.alt.len(), look);
            }
            Node::Break(_) => return self.append(raw, range.end - 1..range.end, look),
            Node::Heading(h) => {
                self.heading = h.depth;
                self.empty = range.end;
                look.with(Mark::Bold)
            }
            Node::Text(_) if source.contains('\\') => {
                let mut start = range.start;
                let mut chars = source.char_indices().peekable();
                while let Some((at, c)) = chars.next() {
                    if c == '\\'
                        && chars
                            .next_if(|(_, next)| next.is_ascii_punctuation())
                            .is_some()
                    {
                        self.append(raw, start..range.start + at, look)?;
                        start = range.start + at + 1;
                    }
                }
                return self.append(raw, start..range.end, look);
            }
            _ => look,
        };
        if let Some(children) = node.children() {
            for child in children {
                self.inline(raw, child, look)?;
            }
        } else {
            self.append(raw, range, look)?;
        }
        Some(())
    }

    pub fn local(&self, chosen: &Range<usize>) -> Range<usize> {
        let at = |i| self.places.partition_point(|p| *p < i);
        at(chosen.start)..at(chosen.end)
    }

    pub fn source(&self, chosen: Range<usize>) -> Range<usize> {
        let start = self
            .places
            .get(chosen.start)
            .copied()
            .unwrap_or_else(|| self.places.last().map_or(self.empty, |p| p + 1));
        let end = if chosen.is_empty() {
            start
        } else {
            self.places[chosen.end - 1] + 1
        };
        start..end
    }

    pub fn in_table(&self) -> bool {
        self.cell.is_some()
    }
}

impl Visual {
    pub fn read(looks: &Looks, at: usize) -> Option<Self> {
        let text = &looks.text;
        let normalized = table_source(text);
        let display = normalized
            .as_ref()
            .map_or(text.as_str(), |(copy, _)| copy.as_str());
        let root = parse_draft(display)?;
        let mut visual = Self::default();
        if text.starts_with('\n') {
            visual.pieces.push(Piece::default());
        }
        let blocks = root.children()?;
        for (index, node) in blocks.iter().enumerate() {
            // Markdown drops blank lines between blocks. Without an editable
            // position there, Enter above a table moves into its first cell.
            if matches!(node, Node::Table(_))
                && (index == 0 || matches!(blocks[index - 1], Node::Paragraph(_)))
                && let Some(piece) = visual.pieces.last_mut()
            {
                let end = span(node)?
                    .start
                    .saturating_sub(if index == 0 { 2 } else { 1 });
                let gap = piece.span.end..end;
                if !gap.is_empty() && display.get(gap.clone())?.bytes().all(|b| b == b'\n') {
                    piece.append(display, gap, Look::default())?;
                    piece.span.end = end;
                }
            }
            visual.block(display, node)?;
        }
        if let Some((_, added)) = normalized {
            let offset = |pos: usize| pos - added.partition_point(|at| *at < pos);
            let range = |span: &Range<usize>| offset(span.start)..offset(span.end);
            for piece in &mut visual.pieces {
                piece.span = range(&piece.span);
                piece.empty = offset(piece.empty);
                for pos in &mut piece.places {
                    *pos = offset(*pos);
                }
                if let Some(cell) = &mut piece.cell {
                    cell.table = range(&cell.table);
                }
            }
        }
        // A single final newline is still part of an open table row. Only expose
        // a writable empty paragraph once the table has a blank separator.
        let last_table = visual.pieces.last().is_some_and(Piece::in_table);
        let open_code = visual
            .pieces
            .last()
            .is_some_and(|p| p.code && missing_fence(&text[p.span.clone()]).is_some());
        if text.ends_with('\n') && (!last_table || text.ends_with("\n\n")) && !open_code {
            visual.pieces.push(Piece {
                span: text.len()..text.len(),
                empty: text.len(),
                ..Default::default()
            });
        }
        for piece in &mut visual.pieces {
            for pick in &looks.picks {
                let local = piece.local(&(pick.start..pick.start + pick.length));
                if local.len() == pick.length {
                    piece.looks.picks.push(Pick {
                        start: local.start,
                        ..pick.clone()
                    });
                }
            }
        }
        visual.active = visual
            .pieces
            .iter()
            .position(|p| at <= p.span.end)
            .or_else(|| visual.pieces.len().checked_sub(1))?;
        Some(visual)
    }

    fn block(&mut self, text: &str, node: &Node) -> Option<()> {
        let range = span(node)?;
        if let Node::Table(table) = node {
            // Only tables count. Editing a paragraph can move every source
            // offset and piece index while the same table stays in the draft.
            let order = self.tables;
            self.tables += 1;
            for (y, row) in table.children.iter().enumerate() {
                let cells = row.children()?;
                for (x, cell) in cells.iter().enumerate() {
                    let place = span(cell)?;
                    let raw = text.get(place.clone())?;
                    let mut piece = Piece {
                        empty: place.start
                            + if raw.starts_with("| ") {
                                2
                            } else {
                                usize::from(raw.starts_with('|'))
                            },
                        span: place,
                        cell: Some(Cell {
                            table: range.clone(),
                            order,
                            row: y,
                            column: x,
                            width: cells.len(),
                        }),
                        ..Default::default()
                    };
                    piece.inline(text, cell, Look::default())?;
                    self.pieces.push(piece);
                }
            }
        } else if matches!(
            node,
            Node::List(_) | Node::ListItem(_) | Node::Blockquote(_)
        ) {
            for child in node.children()? {
                self.block(text, child)?;
            }
        } else {
            let mut piece = Piece {
                empty: range.start,
                span: range,
                ..Default::default()
            };
            piece.inline(text, node, Look::default())?;
            self.pieces.push(piece);
        }
        Some(())
    }

    pub fn active(&self) -> &Piece {
        &self.pieces[self.active]
    }

    pub(super) fn selected_code(&self, range: Range<usize>) -> Option<Range<usize>> {
        let piece = self.active();
        (piece.code && range == (0..piece.looks.text.len())).then(|| piece.span.clone())
    }

    /// A selected grid has two public representations. Office can choose the HTML
    /// and plain editors can still recover the same number of columns, including blanks.
    pub(super) fn copy_table(&self, order: usize) -> Option<(String, String)> {
        if order >= self.tables {
            return None;
        }
        let mut text = String::new();
        let mut html = "<table>".to_owned();
        for piece in &self.pieces {
            let Some(cell) = &piece.cell else { continue };
            if cell.order != order {
                continue;
            }
            if cell.column == 0 {
                html.push_str("<tr>");
                if cell.row > 0 {
                    text.push('\n');
                }
            } else {
                text.push('\t');
            }
            text.push_str(&piece.looks.text);
            let tag = if cell.row == 0 { "th" } else { "td" };
            html.push_str(&format!(
                "<{tag}>{}</{tag}>",
                super::rich_html(&piece.looks)
            ));
            if cell.column + 1 == cell.width {
                html.push_str("</tr>");
            }
        }
        html.push_str("</table>");
        Some((text, html))
    }

    pub fn plain(&self, text: &str) -> Looks {
        let mut plain = Looks::default();
        let mut last = 0;
        for piece in &self.pieces {
            if last != 0 || piece.span.start > 0 {
                if let Some(cell) = &piece.cell
                    && cell.column > 0
                {
                    plain.text.push('\t');
                } else if let Some(cell) = &piece.cell
                    && cell.row > 0
                {
                    plain.text.push('\n');
                } else {
                    plain
                        .text
                        .extend(text[last..piece.span.start].chars().filter(|c| *c == '\n'));
                }
            }
            for pick in &piece.looks.picks {
                plain.picks.push(Pick {
                    start: plain.text.len() + pick.start,
                    ..pick.clone()
                });
            }
            plain.text.push_str(&piece.looks.text);
            last = piece.span.end;
        }
        let mut result = Looks::of(&plain.text, Look::default());
        result.picks = plain.picks;
        result
    }
}

/// An unfinished fence consumes even blank lines. Close it only on an explicit exit.
fn missing_fence(source: &str) -> Option<&str> {
    let opening = source.trim_start_matches(' ');
    let mark = opening.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let width = opening.len() - opening.trim_start_matches(mark).len();
    if width < 3 {
        return None;
    }
    if let Some((_, last)) = source.rsplit_once('\n') {
        let closing = last.trim();
        if last.len() - last.trim_start_matches(' ').len() <= 3
            && closing.len() >= width
            && closing.trim_matches(mark).is_empty()
        {
            return None;
        }
    }
    Some(&opening[..width])
}

/// Clipboard input follows the same escaping rules as typing in one cell.
pub(super) fn cell_input(part: &Looks) -> Looks {
    let mut result = Looks::default();
    for (at, c) in part.text.char_indices() {
        let mut look = part.look_of(at);
        if look.block {
            look = Look::default().with(Mark::Code);
        }
        if matches!(c, '|' | '\\') {
            result.append("\\", look);
        }
        let letter = if matches!(c, '\r' | '\n' | '\t') {
            ' '
        } else {
            c
        };
        result.append(letter.encode_utf8(&mut [0; 4]), look);
    }
    result
}

/// Rows include the header. Never truncate a filled cell when resizing.
pub(super) fn table(
    rows: usize,
    columns: usize,
    data: &[Vec<String>],
    alignment: Option<&str>,
) -> Option<String> {
    if rows == 0 || columns == 0 || rows.checked_mul(columns)? > LIMIT / 3 {
        return None;
    }
    for (y, row) in data.iter().enumerate() {
        if row
            .iter()
            .enumerate()
            .any(|(x, value)| (y >= rows || x >= columns) && !value.is_empty())
        {
            return None;
        }
    }
    let mut result = String::new();
    let alignment: Vec<_> = alignment
        .unwrap_or_default()
        .trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect();
    for y in 0..rows {
        if y > 0 {
            result.push('\n');
        }
        result.push('|');
        for x in 0..columns {
            result.push(' ');
            if let Some(cell) = data.get(y).and_then(|row| row.get(x)) {
                result.push_str(cell);
            }
            result.push_str(" |");
        }
        if y == 0 {
            result.push_str("\n|");
            for x in 0..columns {
                result.push(' ');
                result.push_str(
                    alignment
                        .get(x)
                        .copied()
                        .filter(|sign| !sign.is_empty())
                        .unwrap_or("---"),
                );
                result.push_str(" |");
            }
        }
    }
    (units(&result) <= LIMIT).then_some(result)
}

/// Only the contiguous tab-separated rows are a grid. Keep the rest of the selection styled.
pub(super) fn mixed_sheet(part: &Looks) -> Option<Looks> {
    let text = &part.text;
    let start = text[..text.find('\t')?].rfind('\n').map_or(0, |at| at + 1);
    let last = text.rfind('\t')?;
    let end = text[last..].find('\n').map_or(text.len(), |at| last + at);
    if start == 0 && end == text.len() {
        return None;
    }
    let mut grid = sheet(&text[start..end])?;
    if start > 0 {
        grid.insert(0, '\n');
    }
    if end < text.len() {
        grid.push('\n');
    }
    let mut result = part.clone();
    result.put(start..end, &Looks::of(&grid, Look::default()));
    Some(result)
}

pub(super) fn sheet(plain: &str) -> Option<String> {
    let data: Vec<Vec<_>> = plain
        .lines()
        .map(|row| {
            row.split('\t')
                .map(|cell| {
                    let mut escaped = String::new();
                    for c in cell.chars() {
                        if "\\|*_~`[]".contains(c) {
                            escaped.push('\\');
                        }
                        escaped.push(c);
                    }
                    escaped
                })
                .collect()
        })
        .collect();
    let width = data.first()?.len();
    if width < 2 || data.iter().any(|row| row.len() != width) {
        return None;
    }
    table(data.len(), width, &data, None)
}

impl Composer {
    pub fn table_size(&self) -> Option<(usize, usize)> {
        let visual = self.pen.visual.as_ref()?;
        let cell = visual.active().cell.as_ref()?;
        let last = visual
            .pieces
            .iter()
            .rev()
            .filter_map(|p| p.cell.as_ref())
            .find(|c| c.table == cell.table)?;
        Some((last.row + 1, cell.width))
    }

    pub fn put_table(
        &mut self,
        rows: usize,
        columns: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut data: Vec<Vec<String>> = Vec::new();
        let mut place = self.pen.chosen.clone();
        let text = &self.pen.looks.text;
        let mut alignment = None;
        if let Some(visual) = &self.pen.visual
            && let Some(cell) = &visual.active().cell
        {
            place = cell.table.clone();
            alignment = text[place.clone()].lines().nth(1);
            for piece in &visual.pieces {
                if let Some(current) = &piece.cell
                    && current.table == place
                {
                    if current.column == 0 {
                        data.push(Vec::new());
                    }
                    let raw = text[piece.span.clone()].trim();
                    let raw = raw.strip_prefix('|').unwrap_or(raw);
                    data[current.row].push(raw.strip_suffix('|').unwrap_or(raw).trim().to_string());
                }
            }
        }
        let Some(mut grid) = table(rows, columns, &data, alignment) else {
            return false;
        };
        if !text[place.end..].is_empty() && !text[place.end..].starts_with('\n') {
            grid.push_str("\n\n");
        }
        let mut at = place.start + 2;
        if place.start > 0 && !text[..place.start].ends_with('\n') {
            grid.insert_str(0, "\n\n");
            at += 2;
        }
        self.change(window, cx, |looks, _| {
            looks.replace(place, &grid, Look::default());
            (at..at, None)
        })
    }

    fn focus_piece(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        let Some(visual) = self.pen.visual.as_mut() else {
            return;
        };
        let Some(piece) = visual.pieces.get(index) else {
            return;
        };
        let at = if piece.in_table() || piece.code {
            piece.looks.text.len()
        } else {
            piece.looks.text.trim_end_matches('\n').len()
        };
        self.pen.chosen = piece.source(at..at);
        visual.active = index;
        self.pen.next = None;
        self.show_field(window, cx);
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }

    pub fn vertical(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.formats || !self.writes(window, cx) {
            return false;
        }
        self.settle(window, cx);
        let chosen = self.field.read(cx).selected_range();
        if !chosen.is_empty() {
            return false;
        }
        let text = &self.shown().text;
        let line = if down {
            &text[chosen.end..]
        } else {
            &text[..chosen.start]
        };
        if line.contains('\n') {
            return false;
        }
        let breaks = if let Some(visual) = &self.pen.visual {
            let piece = visual.active();
            let step = if down { 1 } else { -1 };
            if let Some(cell) = &piece.cell {
                let row = cell.row.checked_add_signed(step);
                let next = visual.pieces.iter().position(|other| {
                    other.cell.as_ref().is_some_and(|c| {
                        c.table == cell.table
                            && Some(c.row) == row
                            && c.column == cell.column.min(c.width - 1)
                    })
                });
                if let Some(index) = next {
                    self.focus_piece(index, window, cx);
                    return true;
                }
            }
            // A cell owns just its text. Skip the rest of the row at a table edge.
            let span = piece.cell.as_ref().map_or(&piece.span, |cell| &cell.table);
            let next = if down {
                visual.pieces.iter().position(|p| p.span.start > span.end)
            } else {
                visual.pieces.iter().rposition(|p| p.span.end < span.start)
            };
            if let Some(index) = next {
                self.focus_piece(index, window, cx);
                return true;
            }
            if piece.cell.is_none() && !piece.code {
                return false;
            }
            let source = &self.pen.looks.text;
            if down
                && piece.code
                && let Some(fence) = missing_fence(&source[span.clone()])
            {
                let end = source.len();
                let newline = if source.ends_with('\n') { "" } else { "\n" };
                self.write_at(end..end, &format!("{newline}{fence}\n\n"), window, cx);
                return true;
            }
            if down && source.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            }
        } else {
            let edge = if down {
                text.len().saturating_sub(1)
            } else {
                0
            };
            if text.is_empty() || !self.pen.looks.look_of(edge).block {
                return false;
            }
            "\n"
        };
        self.change(window, cx, |looks, _| {
            let at = if down { looks.text.len() } else { 0 };
            looks.replace(at..at, breaks, Look::default());
            let caret = if down { looks.text.len() } else { 0 };
            (caret..caret, None)
        });
        true
    }

    pub fn move_cell(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.settle(window, cx);
        let Some(visual) = &self.pen.visual else {
            return false;
        };
        let Some(cell) = &visual.active().cell else {
            return false;
        };
        let index = visual.active.checked_add_signed(if back { -1 } else { 1 });
        if let Some(next) = index
            && next < visual.pieces.len()
        {
            self.focus_piece(next, window, cx);
        } else if !back {
            let end = cell.table.end;
            let breaks = if self.pen.looks.text[end..].starts_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            self.write_at(end..end, breaks, window, cx);
        } else {
            return false;
        }
        true
    }

    pub fn editor(&self, field: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let Some(visual) = &self.pen.visual else {
            return self.styled_editor(field, cx);
        };
        let mut active = Some(field);
        let mut body = column()
            .id("visual-draft")
            .w_full()
            .max_h(px(244.))
            .on_drag_move(
                cx.listener(|this, drag: &DragMoveEvent<ColumnGrip>, window, cx| {
                    let grip = drag.drag(cx);
                    let width = sides::after_start(drag.event.position.x, grip.bounds.get());
                    grip.resize(this, Moved::To(width));
                    // The divider can take focus on pointer down. Keep typing
                    // and the send shortcut with the active field after a drag.
                    if !this.writes(window, cx) {
                        this.field.update(cx, |field, cx| field.focus(window, cx));
                    }
                    cx.notify();
                }),
            )
            .overflow_scroll();
        let paint = cx.paint();
        let table_row = || row().w_full().items_stretch().flex_none();
        let mut line = table_row();
        for (index, piece) in visual.pieces.iter().enumerate() {
            let selected = visual.active == index;
            let block = match &piece.cell {
                Some(cell) if cell.row == 0 && cell.column == 0 => Some(Block {
                    span: cell.table.clone(),
                    table: Some(cell.order),
                }),
                None if piece.code => Some(Block {
                    span: piece.span.clone(),
                    table: None,
                }),
                _ => None,
            };
            if let Some(block) = block {
                body = body.child(
                    row()
                        .flex_none()
                        .w_full()
                        .justify_to_end()
                        .child(self.block_controls(block, cx)),
                );
            }
            let mut part = div()
                .id(("draft-block", index))
                .relative()
                .w_full()
                .min_h(px(28.))
                .line_height(px(24.));
            let widths = piece.cell.as_ref().and_then(|cell| {
                self.pen
                    .widths
                    .get(&cell.order)
                    .filter(|w| w.len() == cell.width)
            });
            if let Some(cell) = &piece.cell {
                part = part
                    .w(gpui::relative(1. / cell.width as f32))
                    .when_some(widths, |part, widths| part.w(widths[cell.column]))
                    .flex_none()
                    .min_h(px(36.))
                    .border_1()
                    .border_color(if selected {
                        paint.primary
                    } else {
                        paint.outline_variant
                    })
                    .when(cell.row == 0, |cell| {
                        cell.bg(paint.surface_container)
                            .font_weight(gpui::FontWeight::BOLD)
                    });
            }
            if piece.heading > 0 {
                part = part
                    .text_size(px(match piece.heading {
                        1 => 24.,
                        2 => 21.,
                        3 => 18.,
                        _ => 16.,
                    }))
                    .line_height(px(30.));
            }
            if piece.code {
                part = part.bg(paint.surface_container).rounded(px(6.));
            }
            if self
                .pen
                .selected
                .as_ref()
                .is_some_and(|block| block.span.contains(&piece.span.start))
            {
                part = part
                    .bg(paint.secondary_container)
                    .border_1()
                    .border_color(paint.primary);
            }
            let mut part = if selected {
                part.child(active.take().unwrap())
                    .when(piece.in_table(), |part| {
                        // The active cell also has space outside its text field. A
                        // click there should keep the caret, not move it to the end.
                        part.on_click(cx.listener(|this, _, window, cx| {
                            if !this.writes(window, cx) {
                                this.field.update(cx, |field, cx| field.focus(window, cx));
                            }
                        }))
                    })
            } else {
                let runs = piece
                    .looks
                    .runs()
                    .into_iter()
                    .map(|(range, look)| (range, dressed(look, cx)));
                let words = StyledText::new(piece.looks.text.clone()).with_highlights(runs);
                part.cursor_text()
                    .px(px(8.))
                    .py(px(5.))
                    .child(words)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.focus_piece(index, window, cx)),
                    )
            };
            if let Some(cell) = &piece.cell {
                if cell.row == 0 {
                    let bounds = Rc::new(std::cell::Cell::default());
                    let measured = bounds.clone();
                    let grip = ColumnGrip {
                        table: cell.order,
                        column: cell.column,
                        count: cell.width,
                        bounds,
                    };
                    let wide = widths.map_or(px(84.), |w| w[cell.column]);
                    let keyboard = grip.clone();
                    let automatic = widths.is_none();
                    let composer = cx.entity();
                    let edge = edge(
                        "draft-column",
                        cx.text("chat.resizeColumn"),
                        (wide, ColumnGrip::limits(), Side::Before),
                        paint.primary,
                        grip,
                        move |moved, _, cx| {
                            composer.update(cx, |this, cx| {
                                // Layout resolves percentage columns after the edge is built.
                                // Apply the first arrow step to the measured width.
                                let limits = ColumnGrip::limits();
                                let moved = match moved {
                                    Moved::To(w)
                                        if automatic && w > limits.least && w < limits.most =>
                                    {
                                        Moved::To(keyboard.bounds.get().size.width + (w - wide))
                                    }
                                    other => other,
                                };
                                keyboard.resize(this, moved);
                                cx.notify();
                            });
                        },
                        cx,
                    );
                    part = part
                        .child(
                            gpui::canvas(move |area, _, _| measured.set(area), |_, _, _, _| {})
                                .absolute()
                                .inset_0(),
                        )
                        .child(
                            edge.ends_at(px(0.))
                                .items_center()
                                .child(div().absolute().w(px(2.)).h(px(18.)).bg(paint.outline))
                                .named(format!("resize column {}", cell.column)),
                        );
                }
                line = line.child(part.named(format!("cell {} {}", cell.row, cell.column)));
                if cell.column + 1 == cell.width {
                    let finished = std::mem::replace(&mut line, table_row());
                    body = body.child(if let Some(widths) = widths {
                        finished.w(widths.iter().copied().sum::<Pixels>())
                    } else {
                        finished.min_w(px(84. * cell.width as f32))
                    });
                }
            } else {
                body = body.child(part.flex_none().my(px(2.)).named(format!("block {index}")));
            }
        }
        body.into_any_element()
    }
}

#[test]
fn editable_lines_above_a_table_keep_their_source_positions() {
    for prefix in ["", "Overview"] {
        let lines = format!("{prefix}\n\n\n\n");
        let text = format!("{lines}| A | B |\n| --- | --- |\n| 1 | 2 |");
        let at = prefix.len() + 2;
        let visual = Visual::read(&Looks::read(&text, &[]), at).unwrap();
        let piece = visual.active();
        assert!(!piece.in_table());
        assert_eq!(piece.source(piece.local(&(at..at))), at..at);
        assert_eq!(visual.plain(&text).text, format!("{lines}A\tB\n1\t2"));
    }
}

#[test]
fn a_mail_grid_keeps_the_following_action_item() {
    let html = "<table><tr><td>A</td><td></td><td>C</td></tr></table><div><b>Next</b></div>";
    let pasted = Looks::html(html, "A\t\tC\nNext").unwrap();
    let part = mixed_sheet(&pasted).unwrap();
    assert_eq!(part.text, "| A |  | C |\n| --- | --- | --- |\n\nNext");
    assert!(part.is_styled());
}

#[test]
fn a_quoted_table_copies_only_its_own_grid() {
    let text = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n> | X | Y |\n> | --- | --- |\n> | C | |";
    let visual = Visual::read(&Looks::read(text, &[]), 0).unwrap();
    let (plain, html) = visual.copy_table(1).unwrap();
    assert_eq!(plain, "X\tY\nC\t");
    assert_eq!(
        html,
        "<table><tr><th>X</th><th>Y</th></tr><tr><td>C</td><td></td></tr></table>"
    );
}

#[test]
fn paragraphs_do_not_renumber_identical_tables() {
    let table = "| A | B |\n| --- | --- |\n| 1 | 2 |";
    for prefix in ["", "Before\n\n", "## Status\n\nBefore\n\n", ""] {
        let text = format!("{prefix}{table}\n\nBetween\n\n{table}");
        let visual = Visual::read(&Looks::read(&text, &[]), 0).unwrap();
        let orders: Vec<_> = visual
            .pieces
            .iter()
            .filter_map(|piece| piece.cell.as_ref().map(|cell| cell.order))
            .collect();
        assert_eq!(orders, [0, 0, 0, 0, 1, 1, 1, 1]);
    }
}

#[test]
fn punctuation_bold_maps_to_the_original_cell_and_leaves_code_literal() {
    let text = "| A | B |\n|---|---|\n| 用**C++**写**（测试）**程序 | `a**C++**b` |";
    let visual = Visual::read(&Looks::read(text, &[]), text.find("C++").unwrap()).unwrap();
    let cell = visual.active();
    assert_eq!(
        visual.plain(text).text,
        "A\tB\n用C++写（测试）程序\ta**C++**b"
    );
    for symbol in ["C++", "（测试）"] {
        let at = cell.looks.text.find(symbol).unwrap();
        assert!(cell.looks.look_of(at).has(Mark::Bold));
        assert_eq!(&text[cell.source(at..at + symbol.len())], symbol);
    }
    assert!(!cell.looks.look_of("用C++".len()).has(Mark::Bold));
}

#[test]
fn a_bold_first_cell_is_formatted_without_shifting_the_source() {
    for text in [
        "**Stage** | **Status**\n:-- | --:\nQA | Open",
        "**Stage** with x | y",
    ] {
        let visual = Visual::read(&Looks::read(text, &[]), 2).unwrap();
        assert!(visual.active().looks.look_of(0).has(Mark::Bold));
        assert_eq!(&text[visual.active().source(0..5)], "Stage");
        assert!(!visual.plain(text).text.contains('*'));
    }
}

#[test]
fn a_formatted_paste_only_changes_one_cell() {
    let mut looks = Looks::read("|A|B|\n|---|---|\n|QA|UI|", &[]);
    let at = looks.text.find("QA").unwrap() + 1;
    let bold = Look::default().with(Mark::Bold);
    looks.put(at..at, &cell_input(&Looks::of("a|b\nc", bold)));
    let (looks, _, sent) = looks.settled(&(at..at));
    assert!(sent.text.contains(r"Q**a\|b c**A|UI|"));
    let visual = Visual::read(&looks, at).unwrap();
    assert_eq!(visual.plain(&looks.text).text, "A\tB\nQa|b cA\tUI");
}

#[test]
fn plain_has_no_heading_signs_or_delimiter_row_and_keeps_code() {
    let source =
        "## Plan\n**Done**\n**Next**\n| A | B |\n| --- | --- |\n| Ada |  |\n```ts\nlet n = 1;\n```";
    let looks = Looks::read(source, &[]);
    let visual = Visual::read(&looks, source.find("Ada").unwrap()).unwrap();
    assert_eq!(
        visual.plain(source).text,
        "Plan\nDone\nNext\nA\tB\nAda\t\nlet n = 1;"
    );
    assert_eq!(visual.active().looks.text, "Ada");
    assert_eq!(&source[visual.active().source(1..3)], "da");
}

#[test]
fn table_sizes_include_the_header_and_never_discard_data() {
    assert!(table(0, 4, &[], None).is_none());
    assert!(table(usize::MAX, 4, &[], None).is_none());
    assert!(table(1, 1, &[vec!["a".into(), "b".into()]], None).is_none());
    let source = table(3, 4, &[], None).unwrap();
    let mut looks = Looks::read(&source, &[]);
    let visual = Visual::read(&looks, 2).unwrap();
    assert_eq!(visual.pieces.len(), 12);
    assert_eq!(visual.plain(&source).text, "\t\t\t\n\t\t\t\n\t\t\t");
    let at = visual.pieces[11].source(0..0);
    looks.replace(at, "Q4", Look::default());
    let visual = Visual::read(&looks, looks.text.len()).unwrap();
    assert_eq!(visual.active().looks.text, "Q4");
    assert_eq!(visual.plain(&looks.text).text, "\t\t\t\n\t\t\t\n\t\t\tQ4");
}
