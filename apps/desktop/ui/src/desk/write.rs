//! One line to write in place: a reply, a new to-do, a better title. Enter sends, Escape gives up.

use super::{Frame, u};
use crate::{
    Named, Paints,
    parts::{row, symbol},
};
use gpui::{
    AppContext, ClickEvent, Context, Entity, EventEmitter, Focusable, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Subscription, Window, prelude::*, px,
};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};

/// What the person did with the line.
#[derive(Clone, Debug)]
pub enum Wrote {
    /// The text without the spaces around it, never empty. The line waits until it hears [`Write::sent`].
    Send(String),
    /// Escape was pressed.
    Cancel,
}
pub struct Write {
    input: Entity<InputState>,
    frame: Frame,
    solid: bool,
    label: SharedString,
    action: SharedString,
    icon: &'static str,
    busy: bool,
    _heard: Subscription,
}
impl EventEmitter<Wrote> for Write {}

impl Write {
    /// `label` says what is written and stands in the empty line, `action` names the button at its end, which shows
    /// `icon`: `arrow_upward` for what is sent, `check` for a title that is put right.
    pub fn new(
        frame: Frame,
        label: impl Into<SharedString>,
        action: impl Into<SharedString>,
        icon: &'static str,
        value: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = label.into();
        let (hint, value) = (label.clone(), value.into());
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(value)
        });
        let heard = cx.subscribe_in(&input, window, |write, _, event, _, cx| match event {
            InputEvent::PressEnter { .. } => write.send(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        Self {
            input,
            frame,
            solid: false,
            label,
            action: action.into(),
            icon,
            busy: false,
            _heard: heard,
        }
    }
    /// It stands on a card in the app's color.
    pub fn solid(mut self) -> Self {
        self.solid = true;
        self
    }
    pub fn frame(&mut self, frame: Frame, cx: &mut Context<Self>) {
        self.frame = frame;
        cx.notify();
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.input.read(cx).focus_handle(cx);
        window.focus(&place, cx);
    }
    pub fn is_busy(&self) -> bool {
        self.busy
    }
    /// What was sent was taken, and the line is empty again; or it was not, and the text stays.
    pub fn sent(&mut self, taken: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        if taken {
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.focus(window, cx);
        }
        cx.notify();
    }
    fn send(&mut self, cx: &mut Context<Self>) {
        let said = self.input.read(cx).value().trim().to_owned();
        if said.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        cx.emit(Wrote::Send(said));
        cx.notify();
    }
}

impl Render for Write {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tints = if self.solid {
            self.frame.solid(cx)
        } else {
            self.frame.tints(cx)
        };
        let paint = cx.paint();
        let there = !self.input.read(cx).value().trim().is_empty();
        let live = there && !self.busy;
        let written = self.input.read(cx).focus_handle(cx).is_focused(window);
        let said = self.action.clone();
        row()
            .id("write")
            .role(Role::Form)
            .aria_label(self.label.clone())
            .relative()
            .flex_1()
            .min_w_0()
            .h(u(40.))
            .pl(u(16.))
            .rounded(u(20.))
            .border_1()
            .border_color(if written {
                paint.focus_ring
            } else {
                gpui::transparent_black()
            })
            .bg(if written { tints.tile } else { tints.fill })
            .when(!written, |line| line.hover(|line| line.bg(tints.press)))
            .capture_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(Wrote::Cancel);
                }
            }))
            .child(
                gpui::div().flex_1().min_w_0().child(
                    Input::new(&self.input)
                        .appearance(false)
                        .p(px(0.))
                        .text_size(u(14.)),
                ),
            )
            .child(
                row()
                    .id("send")
                    .role(Role::Button)
                    .aria_label(said.clone())
                    .relative()
                    .flex_none()
                    .justify_center()
                    .size(u(38.))
                    .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
                    .when(live, |button| {
                        button
                            .tab_index(0)
                            .cursor_pointer()
                            .on_click(cx.listener(|write, _: &ClickEvent, _, cx| write.send(cx)))
                    })
                    .child(
                        row()
                            .justify_center()
                            .size(u(30.))
                            .rounded_full()
                            .when(live, |circle| circle.bg(paint.primary))
                            .text_color(if live { paint.on_primary } else { tints.soft })
                            .child(
                                symbol(if self.busy { "more_horiz" } else { self.icon })
                                    .size(u(18.)),
                            ),
                    )
                    .named("write-send"),
            )
            .named("write")
    }
}
