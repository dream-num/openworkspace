//! The tools, the colours and the widths over the picture, and what the tool does below it.

use super::{
    ACCENT, Annotator, BAR, CHOSEN, FAINT, INK, LINE, ON_ACCENT, ON_CHOSEN, ROUND,
    model::{COLOURS, Tool, WIDTHS, whole},
};
use crate::{
    Named, Words,
    parts::{glyph, row},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Stateful,
    Styled, Window, div, prelude::*, px, rgb, rgba,
};
use gpui_component::{Sizable, spinner::Spinner, tooltip::Tooltip};

pub(super) struct Shown {
    pub tool: Tool,
    icon: &'static str,
    label: &'static str,
    hint: &'static str,
    pub key: &'static str,
}
const fn shown(
    tool: Tool,
    icon: &'static str,
    label: &'static str,
    hint: &'static str,
    key: &'static str,
) -> Shown {
    Shown {
        tool,
        icon,
        label,
        hint,
        key,
    }
}
/// The tools in the order of the bar, each with the key that takes it.
pub(super) const TOOLS: [Shown; 11] = [
    shown(
        Tool::Select,
        "arrow_selector_tool",
        "ui.annotator.select",
        "ui.annotator.hint.select",
        "v",
    ),
    shown(
        Tool::Crop,
        "crop",
        "ui.annotator.crop",
        "ui.annotator.hint.crop",
        "c",
    ),
    shown(
        Tool::Rectangle,
        "rectangle",
        "ui.annotator.rectangle",
        "ui.annotator.hint.rectangle",
        "r",
    ),
    shown(
        Tool::Ellipse,
        "circle",
        "ui.annotator.ellipse",
        "ui.annotator.hint.ellipse",
        "o",
    ),
    shown(
        Tool::Line,
        "pen_size_1",
        "ui.annotator.line",
        "ui.annotator.hint.line",
        "l",
    ),
    shown(
        Tool::Arrow,
        "arrow_outward",
        "ui.annotator.arrow",
        "ui.annotator.hint.arrow",
        "a",
    ),
    shown(
        Tool::Pen,
        "draw",
        "ui.annotator.pen",
        "ui.annotator.hint.pen",
        "p",
    ),
    shown(
        Tool::Marker,
        "ink_highlighter",
        "ui.annotator.marker",
        "ui.annotator.hint.marker",
        "h",
    ),
    shown(
        Tool::Number,
        "counter_1",
        "ui.annotator.number",
        "ui.annotator.hint.number",
        "n",
    ),
    shown(
        Tool::Text,
        "title",
        "ui.annotator.text",
        "ui.annotator.hint.text",
        "t",
    ),
    shown(
        Tool::Mosaic,
        "blur_on",
        "ui.annotator.mosaic",
        "ui.annotator.hint.mosaic",
        "m",
    ),
];
const COLOUR_NAMES: [&str; 6] = [
    "ui.annotator.red",
    "ui.annotator.yellow",
    "ui.annotator.green",
    "ui.annotator.blue",
    "ui.annotator.black",
    "ui.annotator.white",
];
const WIDTH_NAMES: [&str; 3] = [
    "ui.annotator.thin",
    "ui.annotator.medium",
    "ui.annotator.thick",
];
const HOVER: u32 = 0xe3e3e314;

/// A button of the bar, in its own colours: they are the same in every theme.
fn button(
    name: impl Into<SharedString>,
    label: SharedString,
    chosen: bool,
    off: bool,
) -> Stateful<Div> {
    let name = name.into();
    div()
        .id(name)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(36.))
        .rounded(px(8.))
        .when(chosen, |button| {
            button.bg(rgb(CHOSEN)).text_color(rgb(ON_CHOSEN))
        })
        .when(off, |button| button.opacity(0.38))
        .when(!off && !chosen, |button| {
            button
                .cursor_pointer()
                .hover(|button| button.bg(rgba(HOVER)))
        })
        .role(gpui::accesskit::Role::Button)
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
}
fn gap() -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(24.))
        .mx(px(6.))
        .bg(rgb(LINE))
}
/// A label with the key beside it.
fn with_key(label: SharedString, key: &str) -> SharedString {
    format!("{label}  {}", key.to_uppercase()).into()
}

impl Annotator {
    pub(super) fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tools = TOOLS.iter().map(|shown| {
            let tool = shown.tool;
            let label = with_key(cx.text(shown.label), shown.key);
            button(shown.label, label, self.tool == tool, false)
                .child(glyph(shown.icon))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose(tool, cx);
                    window.focus(&this.focus, cx);
                }))
                .named(shown.label)
        });
        let tools: Vec<_> = tools.collect();
        let colours = COLOURS.into_iter().zip(COLOUR_NAMES).map(|(colour, name)| {
            button(name, cx.text(name), false, false)
                .size(px(28.))
                .child(
                    div()
                        .size(px(18.))
                        .rounded_full()
                        .bg(rgb(colour))
                        .border_1()
                        .border_color(rgba(0xffffff66)),
                )
                .when(self.colour == colour, |swatch| {
                    let ring = div().absolute().size(px(26.)).rounded_full();
                    swatch.child(ring.border_2().border_color(rgb(ACCENT)))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.colour = colour;
                    this.restyle(|mark| mark.colour = colour, cx);
                }))
                .named(name)
        });
        let colours: Vec<_> = colours.collect();
        let widths = WIDTHS.into_iter().zip(WIDTH_NAMES).map(|(width, name)| {
            button(name, cx.text(name), self.width == width, false)
                .size(px(32.))
                .child(
                    div()
                        .w(px(16.))
                        .h(px(width.min(9.)))
                        .rounded_full()
                        .bg(rgb(INK)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.width = width;
                    let own = width / this.share();
                    this.restyle(|mark| mark.width = own, cx);
                }))
                .named(name)
        });
        let widths: Vec<_> = widths.collect();
        let (undoes, redoes) = (self.history.undoes(), self.history.redoes());
        let step = |name: &'static str, icon, off: bool, back: bool, cx: &mut Context<Self>| {
            button(name, cx.text(name), false, off)
                .child(glyph(icon))
                .when(!off, |button| {
                    button.on_click(cx.listener(move |this, _, _, cx| this.step(back, cx)))
                })
                .named(name)
        };
        let steps = [
            step("ui.annotator.undo", "undo", !undoes, true, cx),
            step("ui.annotator.redo", "redo", !redoes, false, cx),
        ];
        let words = |name: &'static str, label: SharedString| {
            div()
                .id(name)
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(36.))
                .px(px(16.))
                .rounded(px(8.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .role(gpui::accesskit::Role::Button)
                .child(label)
        };
        let leave = words("annotator-cancel", cx.text("ui.cancel"))
            .hover(|button| button.bg(rgba(HOVER)))
            .on_click(cx.listener(|this, _, window, cx| this.leave(window, cx)));
        let done = words("annotator-done", self.action.clone())
            .bg(rgb(ACCENT))
            .text_color(rgb(ON_ACCENT))
            .hover(|button| button.opacity(0.92))
            .when(self.ends, |button| button.child(Spinner::new().small()))
            .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx)));
        // The buttons of a Mac's window lie over the beginning of the bar.
        let before = if cfg!(target_os = "macos") && !window.is_fullscreen() {
            88.
        } else {
            16.
        };
        row()
            .flex_none()
            .w_full()
            .h(px(56.))
            .pl(px(before))
            .pr(px(16.))
            .gap(px(8.))
            .rounded_t(px(ROUND))
            .bg(rgb(BAR))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(cx.text("ui.annotator.title")),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(2.))
                    .children(tools)
                    .child(gap())
                    .children(colours)
                    .child(gap())
                    .children(widths)
                    .child(gap())
                    .children(steps),
            )
            .child(
                row()
                    .flex_1()
                    .justify_end()
                    .gap(px(8.))
                    .child(leave.named("annotator-cancel"))
                    .child(done.named("annotator-done")),
            )
            .into_any_element()
    }

    /// What the tool does, how large the picture will be, and how large it is shown.
    pub(super) fn foot(&self, cx: &mut Context<Self>) -> AnyElement {
        let hint = TOOLS.iter().find(|shown| shown.tool == self.tool);
        let hint = hint.map(|shown| cx.text(shown.hint));
        let size = (self.picture.width, self.picture.height);
        let crop = self.cropping.or(self.history.now().crop);
        let (width, height) = crop.map_or(size, |crop| whole(crop, size).1);
        let percent = format!("{}%", (self.share() * 100.).round());
        let zoom = |name: &'static str, icon, off: bool, by: f32, cx: &mut Context<Self>| {
            button(name, cx.text(name), false, off)
                .size(px(28.))
                .child(glyph(icon))
                .on_click(cx.listener(move |this, _, _, cx| this.zoom_by(by, cx)))
                .named(name)
        };
        row()
            .flex_none()
            .w_full()
            .h(px(40.))
            .px(px(16.))
            .gap(px(4.))
            .rounded_b(px(ROUND))
            .bg(rgb(BAR))
            .text_size(px(13.))
            .text_color(rgb(FAINT))
            .child(div().flex_1().min_w_0().truncate().children(hint))
            .child(div().mr(px(12.)).child(format!("{width} × {height}")))
            .child(zoom(
                "ui.annotator.smaller",
                "zoom_out",
                self.zoom <= 1.,
                0.8,
                cx,
            ))
            .child(div().w(px(44.)).text_center().child(percent))
            .child(zoom("ui.annotator.larger", "zoom_in", false, 1.25, cx))
            .child(zoom(
                "ui.annotator.fit",
                "fit_screen",
                self.zoom <= 1.,
                0.,
                cx,
            ))
            .into_any_element()
    }
}
