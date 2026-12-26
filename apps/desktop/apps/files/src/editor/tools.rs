//! The row over the document: the search of the menus and the toolbar, in the page's groups and measures.

use super::{
    At, Editor,
    bar::{self, Room},
    colors, keys,
    pieces::{
        Face, bare, caret, drawing, own, popup, quiet_button, small_caret, square_button, upright,
        words,
    },
    written,
};
use gpui::{
    AnyElement, App, AppContext, Context, Focusable, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable, Placement,
    button::Button,
    input::{InputEvent, InputState},
};
use ows_ui::{
    MEDIUM, Named, Paints, Words,
    parts::{column, row, wide},
};
use ows_web::frame::{Command, Frame, Kind, Stand, Tool, Value};

pub(super) const HEIGHT: f32 = 36.;
/// The room at both ends of the row.
const ENDS: f32 = 10.;
/// The line between two groups, with the room around it.
const APART: f32 = 9.;
/// The search of the menus: closed, open, and where there is little room.
const FIND: f32 = 96.;
pub(super) const FIND_OPEN: f32 = 200.;
const FIND_SMALL: f32 = 28.;
/// Less than this is little room.
const NARROW: f32 = 670.;

/// How wide the words of a control are.
fn letters(text: &str, cx: &App) -> f32 {
    wide(text, 13., MEDIUM, cx)
}
/// How wide a control is, as it stands, with the room around it.
fn width(tool: &Tool, stand: &Stand, cx: &App) -> f32 {
    2. + match &tool.kind {
        Kind::Button { named, icon } if *named || icon.is_none() => letters(&tool.label, cx) + 20.,
        Kind::Button { .. } => 28.,
        Kind::Select { .. } => value_width(tool, stand, cx) + 37.,
        Kind::Stepper { .. } => 80.,
        Kind::Color { .. } => 30.,
        Kind::Menu {
            icon,
            text,
            arrow,
            primary,
            ..
        } => {
            let words = text.as_ref().map(|text| letters(text, cx));
            match (words, icon.is_some()) {
                _ if *primary => 50.,
                (Some(words), true) => words + if *arrow { 60. } else { 44. },
                (Some(words), false) => (words + if *arrow { 33. } else { 6. }).max(30.),
                (None, _) if *arrow => 39.,
                (None, _) => 30.,
            }
        }
        Kind::Other => 0.,
    }
}
/// The same without that room, for the list under it.
pub(super) fn button_width(tool: &Tool, stand: &Stand, cx: &App) -> f32 {
    match tool.kind {
        Kind::Menu { primary: true, .. } => 22.,
        _ => width(tool, stand, cx) - 2.,
    }
}
/// A list is as wide as the page gives its value, or as what it shows.
fn value_width(tool: &Tool, stand: &Stand, cx: &App) -> f32 {
    let Kind::Select { width, .. } = &tool.kind else {
        return 0.;
    };
    width.unwrap_or_else(|| letters(&shown(tool, stand), cx).min(200.))
}

/// What a list shows: the name of what is chosen, or what stands there while it is none of its choices.
fn shown(tool: &Tool, stand: &Stand) -> SharedString {
    let Kind::Select {
        placeholder,
        options,
        ..
    } = &tool.kind
    else {
        return SharedString::default();
    };
    let value = stand.value.as_ref().map(written);
    let of = value.and_then(|value| options.iter().find(|one| one.value == value.as_ref()));
    of.map_or(placeholder.clone(), |one| one.label.clone())
}

/// The page's signs that end in a bar of a color.
const BARRED: [&str; 3] = ["Baseline", "PaintBucket", "Highlighter"];

impl Editor {
    /// How much of the row the search of the menus takes.
    fn find_width(&self) -> f32 {
        4. + match f32::from(self.lies.get().size.width) {
            _ if self.is_open(&At::Find) => FIND_OPEN,
            row if row > 0. && row < NARROW => FIND_SMALL,
            _ => FIND,
        }
    }
    /// What stands at the end of the row, and what hides the menus.
    fn side_width(&self, frame: &Frame, cx: &App) -> f32 {
        let side = frame.side.iter();
        let side: f32 = side
            .map(|tool| width(tool, &frame.stand(&tool.id), cx))
            .sum();
        34. + side + if side > 0. { APART } else { 0. }
    }

    /// What has room now, in the width that was drawn last.
    pub(super) fn room(&self, cx: &App) -> Room {
        let frame = self.frame(cx);
        let row = f32::from(self.lies.get().size.width);
        let row = if row > 0. { row } else { 1000. };
        let menus = frame
            .head
            .as_ref()
            .map_or(0, |head| bar::menus_with_room(head, self.wide, cx));
        let widths = frame.tools.iter().enumerate().flat_map(|(of, group)| {
            group.iter().enumerate().map(move |(at, tool)| {
                let line = if of > 0 && at == 0 { APART } else { 0. };
                width(tool, &frame.stand(&tool.id), cx) + line
            })
        });
        let taken = 2. * ENDS + self.find_width() + self.side_width(frame, cx);
        let tools = bar::fit(widths, row - taken, APART + 30.);
        let mut left = tools;
        let rest = frame.tools.iter().filter_map(|group| {
            let shown = group.len().min(left);
            left -= shown;
            Some(group[shown..].to_vec()).filter(|rest| !rest.is_empty())
        });
        let rest = rest.collect();
        Room { menus, tools, rest }
    }

    pub(super) fn toolbar(&self, room: &Room, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (groups, side) = {
            let frame = self.frame(cx);
            (frame.tools.clone(), frame.side.clone())
        };
        let mut left = room.tools;
        let mut tools = row().flex_none();
        for (at, group) in groups.iter().enumerate() {
            let shown = &group[..group.len().min(left)];
            left -= shown.len();
            if shown.is_empty() {
                break;
            }
            tools = tools.when(at > 0, |tools| tools.child(upright(4., cx)));
            for tool in shown {
                tools = tools.child(self.tool_button(tool, cx));
            }
        }
        let rest = (!room.rest.is_empty()).then(|| {
            let open = self.is_open(&At::Rest);
            let icon = own("Ellipsis", 20., self.frame(cx), cx);
            let face = Face {
                open,
                ..Face::default()
            };
            let button = square_button("rest", 28., icon, face, cx);
            let button = tipped(button, cx.text("files.editor.more"), None, open);
            row()
                .flex_none()
                .when(room.tools > 0, |rest| rest.child(upright(4., cx)))
                .child(
                    self.opener(At::Rest, button.named("tools-more"), false, cx)
                        .mx(px(1.)),
                )
        });
        let has_side = !side.is_empty();
        let side: Vec<_> = side.iter().map(|tool| self.tool_button(tool, cx)).collect();
        let side = row()
            .flex_none()
            .ml(px(4.))
            .children(side)
            .when(has_side, |side| side.child(upright(4., cx)))
            .child(self.hides_menus(cx));
        row()
            .flex_none()
            .h(px(HEIGHT))
            .px(px(ENDS))
            .bg(paint.surface_container_low)
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(self.find(cx))
            .child(tools)
            .children(rest)
            .child(div().flex_1())
            .child(side)
            .into_any_element()
    }

    /// The search of the menus: a field that opens where it is pressed.
    fn find(&self, cx: &mut Context<Self>) -> AnyElement {
        let place = div().relative().flex_none().mr(px(4.));
        if let Some(find) = self.finding() {
            return place
                .child(find)
                .child(super::lies_here(&self.lists))
                .on_mouse_down_out(cx.listener(Self::press_outside))
                .into_any_element();
        }
        let paint = cx.paint();
        let icon = own("Search", 18., self.frame(cx), cx);
        let label = cx.text("files.editor.find");
        let small = self.find_width() < FIND;
        let text = (!small)
            .then(|| words(cx.text("files.editor.menusField")).font_weight(FontWeight::NORMAL));
        let button = quiet_button("find", Face::default(), cx)
            .w(px(if small { FIND_SMALL } else { FIND }))
            .h(px(26.))
            .rounded(px(6.))
            .child(
                row()
                    .size_full()
                    .px(px(if small { 5. } else { 8. }))
                    .gap(px(6.))
                    .hover(|field| field.bg(paint.surface))
                    .children(icon)
                    .children(text),
            );
        let button = tipped(button, label, Some("Option+/"), false);
        place
            .child(self.opener(At::Find, button.named("menus-find"), false, cx))
            .into_any_element()
    }

    /// The button that puts the name and the menus away, so that the document has their room.
    fn hides_menus(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (icon, label) = if self.hidden {
            ("ChevronDown", "files.editor.showMenus")
        } else {
            ("ChevronUp", "files.editor.hideMenus")
        };
        let face = Face {
            on: self.hidden,
            ..Face::default()
        };
        let icon = own(icon, 20., self.frame(cx), cx);
        let button = square_button("menus-hide", 28., icon, face, cx).mx(px(1.));
        tipped(button, cx.text(label), Some("Ctrl+Shift+F"), false)
            .on_click(cx.listener(|this, _, window, cx| this.hide_menus(!this.hidden, window, cx)))
            .named("menus-hide")
    }

    /// The controls that have no room in the row, in their groups. A line between two groups stands only where they
    /// are beside each other.
    pub(super) fn rest(&self, cx: &mut Context<Self>) -> AnyElement {
        const WIDE: f32 = 380.;
        let groups = self.room(cx).rest;
        let mut lines: Vec<(f32, Vec<AnyElement>)> = vec![];
        for group in &groups {
            let frame = self.frame(cx);
            let widths = group.iter();
            let widths = widths.map(|tool| width(tool, &frame.stand(&tool.id), cx));
            let wide = widths.sum::<f32>();
            let tools = group.iter().map(|tool| self.tool_button(tool, cx));
            let tools: Vec<_> = tools.collect();
            match lines.last_mut() {
                Some((taken, line)) if *taken + APART + wide <= WIDE => {
                    *taken += APART + wide;
                    line.push(upright(4., cx).into_any_element());
                    line.extend(tools);
                }
                _ => lines.push((wide, tools)),
            }
        }
        let lines = lines.into_iter();
        let lines = lines.map(|(_, line)| row().flex_wrap().max_w(px(WIDE)).children(line));
        popup(cx)
            .p(px(6.))
            .child(column().gap(px(4.)).children(lines))
            .into_any_element()
    }

    /// One control, as it stands at the selection.
    pub(super) fn tool_button(&self, tool: &Tool, cx: &mut Context<Self>) -> AnyElement {
        let stand = self.frame(cx).stand(&tool.id);
        let off = stand.off.is_some();
        let id = tool.id.clone();
        let button = match &tool.kind {
            Kind::Button { icon, named } => {
                let picture = self.picture(icon, &stand, 20., cx).filter(|_| !named);
                let button = self.face(tool, &stand, false, cx);
                let button = match picture {
                    Some(picture) => button.w(px(28.)).child(picture),
                    None => button.px(px(10.)).child(words(tool.label.clone())),
                };
                self.presses(button, &id, cx).into_any_element()
            }
            Kind::Select { .. } => {
                let room = value_width(tool, &stand, cx);
                // What is as wide as its letters is never cut, whatever a pixel is rounded to.
                let cuts = matches!(tool.kind, Kind::Select { width: Some(_), .. }) || room >= 200.;
                let value = div()
                    .w(px(room))
                    .min_w_0()
                    .whitespace_nowrap()
                    .when(cuts, |value| value.truncate())
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .child(ows_ui::cut::cut(shown(tool, &stand)));
                let button = self
                    .face(tool, &stand, false, cx)
                    .w(px(room + 37.))
                    .child(
                        row()
                            .gap(px(5.))
                            .child(value)
                            .child(row().w(px(12.)).justify_center().child(caret())),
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
                // The color that is in use lies under the sign, as it does in the page.
                let color = stand.value.as_ref().map(written);
                let color = color.as_deref().and_then(colors::drawn);
                let under = color.map(|color| {
                    div()
                        .absolute()
                        .bottom(px(2.))
                        .left(px(7.))
                        .w(px(16.))
                        .h(px(3.))
                        .rounded(px(1.5))
                        .bg(color)
                });
                // These signs have a bar of their own, 4 high. It gives way to that of the color.
                let named = stand.icon.as_ref().or(icon.as_ref());
                let has_bar = named.is_some_and(|name| BARRED.contains(&name.as_ref()));
                let hidden = if under.is_some() && has_bar { 4. } else { 0. };
                let picture = self.picture(icon, &stand, 20., cx).map(|picture| {
                    let shown = div().h(px(20. - hidden)).mb(px(hidden));
                    shown.flex_none().overflow_hidden().child(picture)
                });
                let button = self
                    .face(tool, &stand, false, cx)
                    .w(px(30.))
                    .children(picture)
                    .named(id.clone());
                self.opener(At::Tool(id), button, off, cx)
                    .children(under)
                    .into_any_element()
            }
            Kind::Menu {
                icon,
                text,
                arrow,
                primary,
                ..
            } => {
                let button = self.face(tool, &stand, false, cx);
                if *primary {
                    self.split(tool, &stand, button, icon, cx)
                } else {
                    let size = if text.is_some() { 18. } else { 20. };
                    let picture = self.picture(icon, &stand, size, cx);
                    let both = text.is_some() && picture.is_some();
                    let button = button.min_w(px(30.)).map(|button| match (both, arrow) {
                        (true, _) => button.px(px(10.)),
                        (false, true) => button.pl(px(3.)).pr(px(6.)),
                        (false, false) => button,
                    });
                    let button = button.child(
                        row()
                            .when(both, |face| face.gap(px(6.)))
                            .children(picture)
                            .children(text.clone().map(words))
                            .children(arrow.then(caret)),
                    );
                    self.opener(At::Tool(id.clone()), button.named(id), off, cx)
                        .into_any_element()
                }
            }
            Kind::Other => return div().into_any_element(),
        };
        div()
            .flex_none()
            .mx(px(1.))
            .child(button)
            .into_any_element()
    }

    /// The icon of a control, which may be another one at the selection.
    fn picture(
        &self,
        icon: &Option<SharedString>,
        stand: &Stand,
        size: f32,
        cx: &App,
    ) -> Option<AnyElement> {
        let icon = stand.icon.as_ref().or(icon.as_ref())?;
        drawing(icon, self.frame(cx).drawing(icon), size, None, cx)
    }

    fn presses(&self, button: Button, id: &str, cx: &mut Context<Self>) -> Button {
        let press = id.to_owned();
        button
            .on_click(cx.listener(move |this, _, window, cx| {
                this.tell(Command::Press { id: press.clone() }, window, cx);
            }))
            .named(id)
    }

    /// A button that does the usual thing, and an arrow beside it that opens the others.
    fn split(
        &self,
        tool: &Tool,
        stand: &Stand,
        button: Button,
        icon: &Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, off) = (tool.id.clone(), stand.off.is_some());
        let at = At::Tool(id.clone());
        let open = self.is_open(&at);
        let main = button
            .w(px(28.))
            .rounded_r_none()
            .children(self.picture(icon, stand, 20., cx));
        let more = SharedString::from(format!("{id} more"));
        let face = Face {
            on: stand.on,
            off,
            open,
            ..Face::default()
        };
        let label = options(&tool.label, cx);
        let arrow = quiet_button(more.clone(), face, cx)
            .w(px(22.))
            .h(px(28.))
            .rounded_l_none()
            .disabled(off)
            .child(caret());
        let arrow = tipped(arrow, label, None, open).named(more);
        row()
            .flex_none()
            .child(self.presses(main, &id, cx))
            .child(self.opener(at, arrow, off, cx))
            .into_any_element()
    }

    /// The button of a control, with its name and its keys, or why it cannot be used.
    fn face(&self, tool: &Tool, stand: &Stand, lined: bool, cx: &Context<Self>) -> Button {
        // The arrow beside a button opens its list, and not the button.
        let split = matches!(tool.kind, Kind::Menu { primary: true, .. });
        let face = Face {
            on: stand.on,
            off: stand.off.is_some(),
            open: !split && self.is_open(&At::Tool(tool.id.clone())),
            calm: matches!(tool.kind, Kind::Select { .. }),
            lined,
        };
        let id = SharedString::from(tool.id.clone());
        let button = quiet_button(id, face, cx).h(px(28.)).disabled(face.off);
        let button = match &stand.off {
            Some(why) => tipped(button, format!("{}: {why}", tool.label), None, false),
            None => {
                let shortcut = tool.shortcut.as_deref();
                tipped(button, tool.label.clone(), shortcut, face.open)
            }
        };
        button.accessibility_label(tool.label.clone())
    }

    /// What is done with the file, at the end of its head: a button with a line, and an arrow where it can be done in
    /// other ways too.
    pub(super) fn action(&self, tool: &Tool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let stand = self.frame(cx).stand(&tool.id);
        let (id, off) = (tool.id.clone(), stand.off.is_some());
        let (icon, splits) = match &tool.kind {
            Kind::Button { icon, .. } => (icon, false),
            Kind::Menu { icon, .. } => (icon, true),
            _ => return None,
        };
        let ink = if off {
            paint.on_surface_disabled
        } else {
            paint.on_surface
        };
        let lined = |button: Button| {
            button
                .h(px(32.))
                .border_1()
                .border_color(paint.line())
                .bg(paint.surface)
                .text_color(ink)
                .rounded(px(6.))
        };
        let primary = matches!(tool.kind, Kind::Menu { primary: true, .. });
        let text = div()
            .text_size(px(14.))
            .line_height(px(20.))
            .child(tool.label.clone());
        let picture = self.picture(icon, &stand, 18., cx);
        let main = lined(self.face(tool, &stand, true, cx))
            .font_weight(FontWeight::NORMAL)
            .pl(px(12.))
            .pr(px(if splits { 10. } else { 12. }))
            .when(primary, |main| main.rounded_r_none())
            .child(row().gap(px(8.)).children(picture).child(text));
        if !splits {
            return Some(self.presses(main, &id, cx).into_any_element());
        }
        let at = At::Tool(id.clone());
        if !primary {
            let main = main.child(small_caret(18.)).named(id);
            return Some(self.opener(at, main, off, cx).into_any_element());
        }
        let open = self.is_open(&at);
        let more = SharedString::from(format!("{id} more"));
        let face = Face {
            open,
            off,
            lined: true,
            ..Face::default()
        };
        let arrow = lined(quiet_button(more.clone(), face, cx))
            .w(px(28.))
            .ml(px(-1.))
            .rounded_l_none()
            .when(open, |arrow| arrow.bg(paint.state_hover))
            .disabled(off)
            .child(small_caret(18.));
        let arrow = tipped(arrow, options(&tool.label, cx), None, open).named(more);
        let main = self.presses(main, &id, cx);
        let both = row().flex_none().child(main);
        Some(
            both.child(self.opener(at, arrow, off, cx))
                .into_any_element(),
        )
    }
    /// How wide that is.
    pub(super) fn action_width(tool: &Tool, cx: &App) -> f32 {
        let words = wide(&tool.label, 14., FontWeight::NORMAL, cx).ceil() + 26.;
        match &tool.kind {
            Kind::Button { .. } => words + 26.,
            Kind::Menu { primary, .. } => words + if *primary { 51. } else { 42. },
            _ => 0.,
        }
    }

    fn stepper(
        &self,
        tool: &Tool,
        stand: &Stand,
        (min, max): (f64, f64),
        (decrease, increase): (&SharedString, &SharedString),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let value = match stand.value {
            Some(Value::Number(value)) => Some(value),
            _ => None,
        };
        let off = stand.off.is_some() || value.is_none();
        let step =
            |name: &'static str, icon, label: &SharedString, by: f64, cx: &mut Context<Self>| {
                let id = tool.id.clone();
                let next = value.map(|value| (value + by).clamp(min, max));
                let off = off || next == value;
                let icon = own(icon, 16., self.frame(cx), cx);
                let face = Face {
                    off,
                    ..Face::default()
                };
                let named = format!("{id} {name}");
                let button = square_button(SharedString::from(named.clone()), 22., icon, face, cx);
                tipped(button.disabled(off), label.clone(), None, false)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(value) = next {
                            let id = id.clone();
                            this.tell(Command::Step { id, value }, window, cx);
                        }
                    }))
                    .named(named)
            };
        let less = step("less", "Minus", decrease, -1., cx);
        let more = step("more", "Plus", increase, 1., cx);
        let field = self.numbers.get(&tool.id).map(|(field, _)| field);
        let typed_in = field.is_some_and(|field| {
            let focus = field.read(cx).focus_handle(cx);
            self.typed_in.as_ref() == Some(&focus)
        });
        let field = field.map(|field| {
            bare(field, 13., 20.)
                .font_weight(MEDIUM)
                .text_center()
                .disabled(off)
                .aria_label(tool.label.clone())
        });
        let place = row()
            .id(SharedString::from(format!("{} number", tool.id)))
            .relative()
            .w(px(32.))
            .h(px(22.))
            .rounded(px(4.))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(typed_in, |place| {
                place.border_color(paint.primary).bg(paint.surface)
            })
            .when(!typed_in && !off, |place| {
                place.hover(|place| place.border_color(paint.outline_variant))
            })
            .children(field);
        row()
            .flex_none()
            .gap(px(2.))
            .child(less)
            .child(place.named(tool.id.clone()))
            .child(more)
            .into_any_element()
    }

    /// The fields of the numbers there are, with the value at the selection while nobody types in them.
    pub(super) fn follow_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let frame = self.frame(cx);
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
        self.typed_in = None;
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
                            InputEvent::Blur | InputEvent::Focus => cx.notify(),
                            _ => {}
                        }
                    });
                self.numbers.insert(id.clone(), (field, typing));
            }
            let field = &self.numbers[&id].0;
            let focus = field.read(cx).focus_handle(cx);
            if focus.is_focused(window) {
                self.typed_in = Some(focus);
            } else if field.read(cx).value() != value {
                field.update(cx, |field, cx| field.set_value(value, window, cx));
            }
        }
    }
}

/// What the arrow beside a button is called.
fn options(label: &SharedString, cx: &App) -> SharedString {
    cx.text_with("files.editor.options", &[("name", label.clone().into())])
}

/// A button with its name under it while the pointer is there, and its keys as the page names them. What is open has
/// none, which would lie over it.
pub(super) fn tipped(
    button: Button,
    label: impl Into<SharedString>,
    shortcut: Option<&str>,
    open: bool,
) -> Button {
    let label = label.into();
    let whole = match shortcut {
        Some(shortcut) => format!("{label} ({})", keys(shortcut)).into(),
        None => label.clone(),
    };
    let button = button.accessibility_label(label);
    if open {
        return button;
    }
    button.tooltip(whole).tooltip_placement(Placement::Bottom)
}
