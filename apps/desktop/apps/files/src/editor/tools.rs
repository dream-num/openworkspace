//! The second row over the document: the toolbar, in the page's groups.

use super::{At, Editor, bar, bar::Room, colors, drawing, keys, quiet_button, wide, written};
use gpui::{
    AnyElement, AppContext, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    button::Button,
    input::{InputEvent, InputState},
};
use ows_ui::{
    Named, Paints, Words,
    parts::{icon_button, row, small_input, symbol},
};
use ows_web::frame::{Command, Kind, Stand, Tool, Value};

pub(super) const HEIGHT: f32 = 38.;
/// The line between two groups, with the room around it.
const APART: f32 = 11.;
const NUMBER: f32 = 40.;

/// How wide a control is, as it stands.
pub(super) fn width(tool: &Tool, stand: &Stand) -> f32 {
    2. + match &tool.kind {
        Kind::Button { named: true, icon } => {
            wide(&tool.label) + 20. + icon.as_ref().map_or(0., |_| 24.)
        }
        Kind::Button { .. } => 28.,
        // A list is as wide as the page gives its value, or as what it shows, with its arrow and the room around.
        Kind::Select { width, .. } => {
            let shown = || wide(&shown(tool, stand)).clamp(16., 150.);
            width.unwrap_or_else(shown) + 34.
        }
        Kind::Stepper { .. } => 24. + NUMBER + 24.,
        Kind::Color { .. } => 28.,
        Kind::Menu { text, primary, .. } => {
            let face = text.as_ref().map_or(26., |text| wide(text) + 16.);
            face + if *primary { 22. } else { 16. }
        }
        Kind::Other => 0.,
    }
}

/// What a list shows: the name of what is chosen, or what stands there while nothing is.
fn shown(tool: &Tool, stand: &Stand) -> SharedString {
    let Kind::Select {
        placeholder,
        options,
        ..
    } = &tool.kind
    else {
        return SharedString::default();
    };
    let Some(value) = stand.value.as_ref().map(written) else {
        return placeholder.clone();
    };
    let of = options.iter().find(|one| one.value == value.as_ref());
    of.map_or(value, |one| one.label.clone())
}

impl Editor {
    /// What has room now, in the width that was drawn last.
    pub(super) fn room(&self, cx: &gpui::App) -> Room {
        let frame = self.page.read(cx).frame();
        let wide = f32::from(self.lies.get().size.width);
        let wide = if wide > 0. { wide } else { 1000. };
        let menus = frame
            .head
            .as_ref()
            .map_or(0, |head| bar::menus_with_room(head, frame, self.wide));
        // The search of the menus stands before the tools, and the mode after them.
        let wide_as = |tool: &Tool| width(tool, &frame.stand(&tool.id));
        let side: f32 = frame.side.iter().map(wide_as).sum();
        let widths = frame.tools.iter().flat_map(|group| {
            let first = |at| if at == 0 { APART } else { 0. };
            group
                .iter()
                .enumerate()
                .map(move |(at, tool)| wide_as(tool) + first(at))
        });
        let tools = bar::fit(widths, wide - 16. - 32. - side - APART, 40.);
        let rest = frame.tools.iter().flatten().skip(tools).cloned().collect();
        Room { menus, tools, rest }
    }

    pub(super) fn toolbar(&self, room: &Room, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let page = self.page.clone();
        let (groups, side) = {
            let frame = page.read(cx).frame();
            (frame.tools.clone(), frame.side.clone())
        };
        let mut left = room.tools;
        let line = || {
            div()
                .w(px(1.))
                .h(px(18.))
                .mx(px(5.))
                .flex_none()
                .bg(paint.outline_variant)
        };
        let mut tools = row().gap(px(2.));
        for group in &groups {
            let shown = &group[..group.len().min(left)];
            left -= shown.len();
            if shown.is_empty() {
                break;
            }
            tools = tools.child(line());
            for tool in shown {
                tools = tools.child(self.tool_button(tool, cx));
            }
        }
        let rest = (!room.rest.is_empty()).then(|| {
            let button = icon_button("rest", "more_vert", cx.text("files.editor.more"));
            row()
                .child(line())
                .child(self.opener(At::Rest, button.named("tools-more"), false, cx))
        });
        let side: Vec<_> = side.iter().map(|tool| self.tool_button(tool, cx)).collect();
        let find = icon_button("find", "search", cx.text("files.editor.find"));
        row()
            .flex_none()
            .h(px(HEIGHT))
            .px(px(8.))
            .pb(px(4.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .child(self.opener(At::Find, find.named("menus-find"), false, cx))
            .child(tools)
            .children(rest)
            .child(div().flex_1())
            .children(side)
            .into_any_element()
    }

    /// The controls that have no room, under a button.
    pub(super) fn rest(&self, cx: &mut Context<Self>) -> AnyElement {
        let rest = self.room(cx).rest;
        let tools: Vec<_> = rest.iter().map(|tool| self.tool_button(tool, cx)).collect();
        bar::sheet(cx.paint())
            .p(px(6.))
            .child(
                row()
                    .flex_wrap()
                    .max_w(px(380.))
                    .gap(px(2.))
                    .children(tools),
            )
            .into_any_element()
    }

    /// One control, as it stands at the selection.
    pub(super) fn tool_button(&self, tool: &Tool, cx: &mut Context<Self>) -> AnyElement {
        let frame = self.page.read(cx).frame();
        let stand = frame.stand(&tool.id);
        let off = stand.off.is_some();
        let id = tool.id.clone();
        let paint = cx.paint();
        let ink = match (off, stand.on) {
            (true, _) => paint.on_surface.opacity(0.38),
            (false, true) => paint.on_primary_container,
            _ => paint.on_surface_variant,
        };
        let picture = |icon: &Option<SharedString>| {
            let icon = stand.icon.as_ref().or(icon.as_ref())?;
            let drawn = frame.drawing(icon).cloned();
            Some((icon.clone(), drawn))
        };
        match &tool.kind {
            Kind::Button { icon, named } => {
                let picture = picture(icon);
                let press = id.clone();
                let words = *named || picture.is_none();
                self.face(tool, &stand, cx)
                    .map(|button| {
                        if words {
                            button.px(px(8.))
                        } else {
                            button.w(px(28.)).p_0()
                        }
                    })
                    .child(
                        row()
                            .gap(px(6.))
                            .children(picture.and_then(|(icon, drawn)| {
                                drawing(&icon, drawn.as_ref(), 18., ink, cx)
                            }))
                            .children(words.then(|| tool.label.clone())),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.tell(Command::Press { id: press.clone() }, window, cx);
                    }))
                    .named(id)
                    .into_any_element()
            }
            Kind::Select { .. } => {
                let width = width(tool, &stand);
                let button = self
                    .face(tool, &stand, cx)
                    .w(px(width - 2.))
                    .px(px(8.))
                    .child(
                        row()
                            .w(px(width - 18.))
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(ows_ui::cut::cut(shown(tool, &stand))),
                            )
                            .child(arrow(ink)),
                    )
                    .named(id.clone());
                self.opener(At::Tool(id), button, off, cx)
                    .into_any_element()
            }
            Kind::Stepper {
                min,
                max,
                decrease,
                increase,
            } => self.stepper(tool, &stand, (*min, *max), (decrease, increase), cx),
            Kind::Color { icon, .. } => {
                let color = stand.value.as_ref().map(written);
                let color = color.as_deref().and_then(colors::drawn);
                let picture = picture(icon)
                    .and_then(|(icon, drawn)| drawing(&icon, drawn.as_ref(), 18., ink, cx));
                // The color that is in use stands under the sign, as it does in the page.
                let under = div()
                    .absolute()
                    .bottom(px(-1.))
                    .left(px(2.))
                    .right(px(2.))
                    .h(px(3.))
                    .rounded(px(1.))
                    .when_some(color.filter(|_| !off), |under, color| under.bg(color));
                let button = self
                    .face(tool, &stand, cx)
                    .w(px(28.))
                    .p_0()
                    .child(div().relative().children(picture).child(under))
                    .named(id.clone());
                self.opener(At::Tool(id), button, off, cx)
                    .into_any_element()
            }
            Kind::Menu {
                icon,
                text,
                primary,
                ..
            } => {
                let picture = picture(icon)
                    .and_then(|(icon, drawn)| drawing(&icon, drawn.as_ref(), 18., ink, cx));
                let content = row()
                    .gap(px(2.))
                    .children(picture.filter(|_| text.is_none()))
                    .children(text.clone());
                if !primary {
                    let button = self
                        .face(tool, &stand, cx)
                        .px(px(if text.is_some() { 7. } else { 4. }))
                        .child(content.child(arrow(ink)))
                        .named(id.clone());
                    return self
                        .opener(At::Tool(id), button, off, cx)
                        .into_any_element();
                }
                let press = id.clone();
                let whole = self
                    .face(tool, &stand, cx)
                    .px(px(if text.is_some() { 7. } else { 4. }))
                    .rounded_r_none()
                    .child(content)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.tell(Command::Press { id: press.clone() }, window, cx);
                    }))
                    .named(id.clone());
                let more = quiet_button(SharedString::from(format!("{id} more")), stand.on, cx)
                    .w(px(18.))
                    .p_0()
                    .rounded_l_none()
                    .disabled(off)
                    .accessibility_label(tool.label.clone())
                    .child(arrow(ink))
                    .named(format!("{id} more"));
                row()
                    .flex_none()
                    .child(whole)
                    .child(self.opener(At::Tool(id), more, off, cx))
                    .into_any_element()
            }
            Kind::Other => div().into_any_element(),
        }
    }

    /// The button of a control, with its name and its keys, or why it cannot be used.
    fn face(&self, tool: &Tool, stand: &Stand, cx: &Context<Self>) -> Button {
        let open = self.is_open(&At::Tool(tool.id.clone()));
        let named = match (&stand.off, &tool.shortcut) {
            (Some(why), _) => format!("{} · {why}", tool.label),
            (None, Some(shortcut)) => format!("{} ({})", tool.label, keys(shortcut)),
            _ => tool.label.to_string(),
        };
        let paint = cx.paint();
        quiet_button(SharedString::from(tool.id.clone()), stand.on, cx)
            .font_weight(FontWeight::NORMAL)
            .disabled(stand.off.is_some())
            .when(open && !stand.on, |button| button.bg(paint.state_hover))
            .accessibility_label(tool.label.clone())
            .when(!open, |button| {
                button
                    .tooltip(named)
                    .tooltip_placement(gpui_component::Placement::Bottom)
            })
    }

    fn stepper(
        &self,
        tool: &Tool,
        stand: &Stand,
        (min, max): (f64, f64),
        (decrease, increase): (&SharedString, &SharedString),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let off = stand.off.is_some();
        let value = match stand.value {
            Some(Value::Number(value)) => Some(value),
            _ => None,
        };
        let step =
            |name: &'static str, icon, label: &SharedString, by: f64, cx: &mut Context<Self>| {
                let id = tool.id.clone();
                let next = value.map(|value| (value + by).clamp(min, max));
                ows_ui::parts::tiny_icon_button(
                    SharedString::from(format!("{id} {name}")),
                    icon,
                    label.clone(),
                )
                .disabled(off || next == value)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(value) = next {
                        let id = id.clone();
                        this.tell(Command::Step { id, value }, window, cx);
                    }
                }))
                .named(format!("{} {name}", tool.id))
            };
        let less = step("less", "remove", decrease, -1., cx);
        let more = step("more", "add", increase, 1., cx);
        let field = self.numbers.get(&tool.id).map(|(field, _)| {
            small_input(field, cx)
                .px(px(2.))
                .text_center()
                .disabled(off)
                .aria_label(tool.label.clone())
        });
        row()
            .flex_none()
            .child(less)
            .child(
                div()
                    .relative()
                    .w(px(NUMBER))
                    .children(field)
                    .named(tool.id.clone()),
            )
            .child(more)
            .into_any_element()
    }

    /// The fields of the numbers there are, with the value at the selection while nobody types in them.
    pub(super) fn follow_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let frame = self.page.read(cx).frame();
        let numbers: Vec<_> = frame
            .tools
            .iter()
            .flatten()
            .filter_map(|tool| match tool.kind {
                Kind::Stepper { min, max, .. } => {
                    let value = frame.stand(&tool.id).value.as_ref().map(written);
                    Some((tool.id.clone(), min, max, value.unwrap_or_default()))
                }
                _ => None,
            })
            .collect();
        for (id, min, max, value) in numbers {
            if !self.numbers.contains_key(&id) {
                let field = cx.new(|cx| InputState::new(window, cx));
                let of = id.clone();
                let typing =
                    cx.subscribe_in(&field, window, move |this, field, event, window, cx| {
                        match event {
                            InputEvent::PressEnter { .. } => {
                                let typed = field.read(cx).value().trim().parse::<f64>();
                                match typed.ok().filter(|typed| typed.is_finite()) {
                                    Some(typed) => {
                                        let (id, value) = (of.clone(), typed.clamp(min, max));
                                        this.tell(Command::Step { id, value }, window, cx);
                                    }
                                    None => this.close(window, cx),
                                }
                            }
                            // What was typed and not entered is not the value.
                            InputEvent::Blur => cx.notify(),
                            _ => {}
                        }
                    });
                self.numbers.insert(id.clone(), (field, typing));
            }
            let field = &self.numbers[&id].0;
            let typed_in = gpui::Focusable::focus_handle(field.read(cx), cx).is_focused(window);
            if !typed_in && field.read(cx).value() != value {
                field.update(cx, |field, cx| field.set_value(value, window, cx));
            }
        }
    }
}

fn arrow(ink: gpui::Hsla) -> impl IntoElement {
    symbol("arrow_drop_down")
        .size(px(16.))
        .flex_none()
        .text_color(ink)
}
