//! A whole-block selection owns focus separately from the text field. A
//! Backspace inside a cell must never turn into a command on the table.
use super::{Composer, Look};
use gpui::{
    AnyElement, AvailableSpace, Context, IntoElement, KeyDownEvent, ParentElement, Styled, Window,
    canvas, div, point, px,
};
use gpui_component::Selectable;
use ows_ui::{
    Named, Sides, Words,
    parts::{icon_button, row},
    sides,
};
use std::ops::Range;

#[derive(Clone, PartialEq)]
pub(in crate::composer) struct Block {
    pub span: Range<usize>,
    pub table: Option<usize>,
}

// Match the page's blockDeletion. A Markdown node's range skips any
// quote or list marker on its first line.
fn deletion(text: &str, mut span: Range<usize>, markdown: bool) -> Range<usize> {
    let after = &text[span.end..];
    if markdown {
        let line = text[..span.start].rfind('\n').map_or(0, |at| at + 1);
        let prefix = &text[line..span.start];
        if !prefix.trim().is_empty() && !prefix.contains('>') {
            // An indented continuation still needs the same list marker.
            let rest = after.trim_start_matches('\n');
            if rest.len() < after.len() && rest.starts_with(&" ".repeat(prefix.len())) {
                return span.start..text.len() - rest.len() + prefix.len();
            }
        }
        span.start = line;
    }
    let before = &text[..span.start];
    let left = before
        .bytes()
        .rev()
        .take(2)
        .take_while(|b| *b == b'\n')
        .count();
    let right = after.bytes().take(2).take_while(|b| *b == b'\n').count();
    if before.trim().is_empty() {
        span.start = 0;
    }
    if after.trim().is_empty() {
        span.end = text.len();
    }
    if span.start == 0 {
        span.end = (span.end + right).min(text.len());
    } else if span.end == text.len() {
        span.start -= left;
    } else {
        // A single newline can turn the next paragraph into a table row.
        let keep = if markdown { 2 } else { 1 };
        span.end += right.min((left + right).saturating_sub(keep));
    }
    span
}

impl Composer {
    fn delete_block(&mut self, block: Block, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if !self.formats || self.pen.looks.text.get(block.span.clone()).is_none() {
            return;
        }
        let range = deletion(&self.pen.looks.text, block.span, self.pen.visual.is_some());
        let at = range.start;
        let old = block.table.map(|index| (index, self.pen.widths.clone()));
        let accepted = self.change(window, cx, |looks, _| {
            looks.replace(range, "", Look::default());
            (at..at, None)
        });
        if accepted && let Some((index, widths)) = old {
            self.pen.widths = widths
                .iter()
                .filter(|(order, _)| **order != index)
                .map(|(&order, w)| (if order > index { order - 1 } else { order }, w.clone()))
                .collect();
            if let Some(step) = self.pen.past.last_mut() {
                step.widths = Some(widths);
            }
        }
    }

    // A native text selection can cover the visible code without its hidden
    // fences. A selection within a table cell never covers the entire table.
    pub(in crate::composer) fn delete_selected_code(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.formats || !self.writes(window, cx) {
            return;
        }
        let chosen = self.field.read(cx).selected_range();
        if chosen.is_empty() {
            return;
        }
        let span = if let Some(visual) = &self.pen.visual {
            visual.selected_code(chosen)
        } else {
            self.pen
                .looks
                .runs()
                .into_iter()
                .find_map(|(span, look)| (look.block && span == chosen).then_some(span))
        };
        if let Some(span) = span {
            self.delete_block(Block { span, table: None }, window, cx);
            cx.stop_propagation();
        }
    }

    pub(in crate::composer) fn block_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.block_focus.is_focused(window) {
            return;
        }
        let Some(block) = self.pen.selected.clone() else {
            return;
        };
        match event.keystroke.key.as_str() {
            "c" if event.keystroke.modifiers.secondary(cx) => {
                let mut range = block.span;
                if self.pen.visual.is_some() {
                    // The first row's Markdown span omits its quote or list prefix.
                    range.start = self.pen.looks.text[..range.start]
                        .rfind('\n')
                        .map_or(0, |at| at + 1);
                }
                let part = self.pen.looks.part(&range);
                let source = part.sent().text;
                if let Some(order) = block.table {
                    let Some((text, html)) = self
                        .pen
                        .visual
                        .as_ref()
                        .and_then(|visual| visual.copy_table(order))
                    else {
                        return;
                    };
                    super::publish_copy(text, &source, &html, cx);
                } else if self.pen.visual.is_some() {
                    let Some(code) = super::Visual::read(&part, 0) else {
                        return;
                    };
                    let words = &code.active().looks;
                    super::publish_copy(words.text.clone(), &source, &super::rich_html(words), cx);
                } else {
                    let html = super::rich_html(&part);
                    super::publish_copy(part.text, &source, &html, cx);
                }
            }
            "delete" | "backspace" => self.delete_block(block, window, cx),
            "escape" => self.field.update(cx, |field, cx| field.focus(window, cx)),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn block_controls(
        &self,
        block: Block,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let at = block.span.start;
        let selected = self.pen.selected.as_ref() == Some(&block);
        let (name, icon, select, delete) = if block.table.is_some() {
            (
                "table",
                "table",
                cx.text("chat.selectTable"),
                cx.text("chat.deleteTable"),
            )
        } else {
            (
                "code",
                "code_blocks",
                cx.text("chat.selectCodeBlock"),
                cx.text("chat.deleteCodeBlock"),
            )
        };
        let target = block.clone();
        let select = icon_button(("select-block", at), icon, select)
            .selected(selected)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pen.selected = Some(target.clone());
                this.block_focus.focus(window, cx);
                cx.notify();
            }));
        let delete = icon_button(("delete-block", at), "delete", delete).on_click(
            cx.listener(move |this, _, window, cx| this.delete_block(block.clone(), window, cx)),
        );
        row()
            .flex_none()
            .gap(px(2.))
            .child(select.named(format!("select {name} {at}")))
            .child(delete.named(format!("delete {name} {at}")))
    }

    // Toolbar code uses the ordinary styled field. Anchor its controls to
    // the first visible line, without splitting the field or its selection.
    pub(super) fn styled_editor(&self, field: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        if !self.formats {
            return field;
        }
        let code: Vec<_> = self
            .pen
            .looks
            .runs()
            .into_iter()
            .filter_map(|(span, look)| look.block.then_some(span))
            .collect();
        if code.is_empty() {
            return field;
        }
        let mut body = div()
            .relative()
            .w_full()
            .min_h(px(28.))
            .pe(px(60.))
            .child(field);
        for span in code {
            let block = Block {
                span: span.clone(),
                table: None,
            };
            let mut controls = self.block_controls(block, cx).into_any_element();
            let field = self.field.clone();
            let actions = canvas(
                move |area, window, cx| {
                    let first = super::lines(field.read(cx), span, window.line_height())
                        .into_iter()
                        .find(|line| line.bottom() > area.top() && line.top() < area.bottom())?;
                    let size = controls.layout_as_root(AvailableSpace::min_size(), window, cx);
                    let x = if sides::from_the_right() {
                        area.left()
                    } else {
                        area.right() - size.width
                    };
                    let y = first.top().min(area.bottom() - size.height).max(area.top());
                    controls.prepaint_at(point(x, y), window, cx);
                    Some(controls)
                },
                |_, controls, window, cx| {
                    if let Some(mut controls) = controls {
                        controls.paint(window, cx)
                    }
                },
            );
            body = body.child(actions.absolute().inset_0());
        }
        body.into_any_element()
    }
}

#[test]
fn removing_a_block_keeps_the_other_paragraphs_separate() {
    for (text, expected) in [
        ("A\n\n#\n\nB", "A\n\nB"),
        ("| 1 | 2 |\n#\n\nKeep", "| 1 | 2 |\n\nKeep"),
        ("| 1 | 2 |\n#\nKeep", "| 1 | 2 |\n\nKeep"),
        ("> #\n\nKeep", "Keep"),
        ("- #\n\nKeep", "Keep"),
        ("- #\n  Keep", "- Keep"),
        ("#\n\nB", "B"),
        ("A\n\n#", "A"),
        ("\n#\n", ""),
    ] {
        let at = text.find('#').unwrap();
        let mut draft = text.to_owned();
        draft.replace_range(deletion(text, at..at + 1, true), "");
        assert_eq!(draft, expected);
    }
}
