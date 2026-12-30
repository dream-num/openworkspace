//! A line of the lists in the middle: a picture, a name over what was said last, and the time over what is new. What
//! can be done with it stands over its end while the mouse is there.

use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, Role, SharedString, Stateful,
    Styled, div, prelude::*, px,
};
use ows_ui::{
    Paints, Sides,
    parts::{column, quiet, row},
};

/// How large the picture is.
pub const FACE: f32 = 40.;

pub struct Row {
    pub id: ElementId,
    /// What it is called to a screen reader, beside the words in it.
    pub name: SharedString,
    pub open: bool,
    pub face: AnyElement,
    /// The name, with the marks that belong to it.
    pub head: Div,
    pub words: Vec<Div>,
    pub at: Option<SharedString>,
    pub new: Option<AnyElement>,
    pub tools: Vec<AnyElement>,
}
impl Row {
    pub fn draw(self, cx: &App) -> Stateful<Div> {
        let paint = cx.paint();
        let has_tools = !self.tools.is_empty();
        // The time is on the line of the name and what is new under it, so that both make one column in all rows.
        let end = column()
            .flex_none()
            .min_w(px(44.))
            .items_to_end()
            .when(has_tools, |end| {
                end.group_hover("line", |end| end.opacity(0.))
            })
            .children(self.at.map(|at| quiet(at, cx).line_height(px(20.))))
            .child(row().h(px(18.)).children(self.new));
        let tools = has_tools.then(|| {
            row()
                .absolute()
                .top(px(5.))
                .ends_at(px(6.))
                .p(px(2.))
                .rounded(px(8.))
                .bg(paint.surface)
                .border_1()
                .border_color(paint.outline_variant)
                .invisible()
                .group_hover("line", |tools| tools.visible())
                .children(self.tools)
        });
        row()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.name)
            .group("line")
            .relative()
            .w_full()
            .items_start()
            .gap(px(12.))
            .p(px(8.))
            .rounded(px(8.))
            .cursor_pointer()
            .map(|line| {
                if self.open {
                    line.bg(paint.primary_container)
                } else {
                    line.hover(|line| line.bg(paint.state_hover))
                }
            })
            .child(div().flex_none().relative().child(self.face))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .min_h(px(FACE))
                    .justify_center()
                    .child(self.head)
                    .children(self.words),
            )
            .child(end)
            .children(tools)
    }
}
/// A line, in from the edges of its list.
pub fn placed(line: impl IntoElement) -> AnyElement {
    div()
        .w_full()
        .px(px(8.))
        .py(px(1.))
        .child(line)
        .into_any_element()
}
/// What stands over some lines of a list.
pub fn over(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    quiet(words, cx)
        .px(px(16.))
        .pt(px(12.))
        .pb(px(4.))
        .font_weight(ows_ui::MEDIUM)
        .into_any_element()
}
