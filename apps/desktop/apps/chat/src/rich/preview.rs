//! A wide table can be read outside the bubble without moving the timeline.
use super::{markdown, table};
use crate::text::{self, Block, Inline};
use gpui::{App, Div, ParentElement, Pixels, SharedString, Styled, Window, div, prelude::*, px};
use gpui_component::WindowExt;
use markdown::mdast::Node;
use ows_ui::{
    Named, Sides, Words,
    parts::{column, framed, icon_button, row},
};

#[derive(Clone)]
struct Preview {
    source: Block,
    tables: Vec<SharedString>,
    width: Pixels,
}

impl Preview {
    fn read(source: &Block, window: &Window) -> Self {
        let mut preview = Self {
            source: source.clone(),
            tables: vec![],
            width: px(0.),
        };
        if let Block::Markdown(text) = source {
            let Some(root) = crate::markdown::parse(text) else {
                return preview;
            };
            let mut pending = vec![&root];
            while let Some(node) = pending.pop() {
                if let Node::Table(grid) = node {
                    let Some(span) = node.position() else {
                        continue;
                    };
                    let Some(raw) = text.get(span.start.offset..span.end.offset) else {
                        continue;
                    };
                    preview.tables.push(raw.to_owned().into());
                    let rows = grid
                        .children
                        .iter()
                        .filter_map(Node::children)
                        .map(|cells| cells.iter().map(ToString::to_string));
                    preview.width = preview.width.max(grid_width(rows, 24., window));
                } else if let Some(children) = node.children() {
                    pending.extend(children.iter().rev());
                }
            }
        } else if let Some(rows) = text::table(std::slice::from_ref(source)) {
            preview.width = grid_width(
                rows.into_iter()
                    .map(|row| row.into_iter().map(str::to_owned)),
                20.,
                window,
            );
        }
        preview
    }

    fn open(self, window: &mut Window, cx: &mut App) {
        let Self { tables, source, .. } = self;
        window.open_dialog(cx, move |dialog, window, cx| {
            let size = ows_ui::frame::inner(window).size;
            let width = (size.width - px(32.)).min(px(1440.)).max(px(200.));
            let height = (size.height - px(156.)).max(px(80.));
            let title = row().says(cx.text("chat.tablePreview"));
            let mut body = column()
                .id("preview-tables")
                .w_full()
                .max_h(height)
                .overflow_y_scroll()
                .gap(px(12.));
            for (index, source) in tables.iter().enumerate() {
                body = body.child(div().w_full().flex_none().child(markdown(
                    &format!("preview-{index}"),
                    source,
                    cx,
                )));
            }
            if let Some(rows) = text::table(std::slice::from_ref(&source)) {
                body = body.child(table("preview", &rows, height, cx));
            }
            framed(dialog, title, width.into()).child(body.named("table-preview"))
        });
    }
}

// Measure plain cell content once per message, with the padding of each reader.
fn grid_width(
    rows: impl Iterator<Item = impl Iterator<Item = String>>,
    padding: f32,
    window: &Window,
) -> Pixels {
    let mut widths = Vec::new();
    for row in rows {
        for (column, text) in row.enumerate() {
            if column >= widths.len() {
                widths.push(px(0.));
            }
            let run = window.text_style().to_run(text.len());
            let wide = window
                .text_system()
                .shape_line(text.into(), px(14.), &[run], None)
                .width;
            widths[column] = widths[column].max(wide + px(padding + 1.));
        }
    }
    widths.into_iter().sum()
}

pub fn with_preview(
    id: &str,
    blocks: &[Block],
    words: Div,
    available: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let [source] = blocks else { return words };
    match source {
        Block::Markdown(text) if text.contains('|') => {}
        Block::Paragraph(nodes) if matches!(nodes.as_slice(), [Inline::Text(text)] if text.contains('\t')) =>
            {}
        _ => return words,
    }
    let key = SharedString::from(format!("table-preview-{id}"));
    let state = window.use_keyed_state(key, cx, |window, _| Preview::read(source, window));
    if &state.read(cx).source != source {
        state.update(cx, |preview, _| *preview = Preview::read(source, window));
    }
    if state.read(cx).width <= available {
        return words;
    }
    let expand = icon_button("expand-table", "fullscreen", cx.text("chat.expandTable")).on_click(
        move |_, window, cx| {
            cx.stop_propagation();
            state.read(cx).clone().open(window, cx);
        },
    );
    column()
        .min_w_0()
        .max_w_full()
        .child(
            row()
                .justify_to_end()
                .pb(px(4.))
                .child(expand.named("expand-table")),
        )
        .child(words)
}
