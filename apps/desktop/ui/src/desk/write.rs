//! One line to write in place: a reply, a new to-do, a better title. Enter sends, Escape gives up.

use super::{Frame, Tints, u};
use crate::{
    Named, Paints,
    parts::{row, symbol},
};
use crate::{sides::Sides, tip::Tip};
use gpui::{
    App, AppContext, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, Role, SharedString, Subscription, Window, prelude::*, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use std::{cell::Cell, rc::Rc};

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
    /// The colors of its place, where that is neither the card nor one in the app's color.
    tints: Option<Tints>,
    low: bool,
    raised: bool,
    most: Rc<Cell<usize>>,
    label: SharedString,
    hint: SharedString,
    action: SharedString,
    icon: &'static str,
    busy: bool,
    _heard: Subscription,
}
impl EventEmitter<Wrote> for Write {}
impl Focusable for Write {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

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
        let value = value.into();
        let most = Rc::new(Cell::new(2000));
        let longest = most.clone();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(value)
                .validate(move |text, _| text.chars().count() <= longest.get())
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
            tints: None,
            low: false,
            raised: false,
            most,
            hint: label.clone(),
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
    /// It stands on something else, whose colors these are.
    pub fn tints(mut self, tints: Tints) -> Self {
        self.tints = Some(tints);
        self
    }
    /// 32 high and not 40, for a place inside of a widget.
    pub fn low(mut self) -> Self {
        self.low = true;
        self
    }
    /// It lies over what is there, with a shadow, on the card's own ground.
    pub fn raised(mut self) -> Self {
        self.raised = true;
        self
    }
    /// What stands in the empty line, where that is shorter than what it is called.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = hint.into();
        self
    }
    /// The same for a line that is there already. What is written in it stays.
    pub fn say(&mut self, hint: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.hint = hint.into();
        cx.notify();
    }
    /// The longest text the workspace takes there, in letters.
    pub fn most(self, most: usize) -> Self {
        self.most.set(most);
        self
    }
    /// The text as it stands.
    pub fn said(&self, cx: &App) -> SharedString {
        self.input.read(cx).value()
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
        for words in [&mut self.label, &mut self.hint, &mut self.action] {
            if let Some(now) = crate::workspace::respoken(words, cx) {
                *words = now;
            }
        }
        let tints = match self.tints {
            Some(tints) => tints,
            None if self.solid => self.frame.solid(cx),
            None => self.frame.tints(cx),
        };
        let (high, start, button, circle) = if self.low {
            (32., 12., 30., 24.)
        } else {
            (40., 16., 38., 30.)
        };
        let paint = cx.paint();
        let value = self.input.read(cx).value();
        let (there, empty) = (!value.trim().is_empty(), value.is_empty());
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
            .h(u(high))
            .ps(u(start))
            .rounded(u(high / 2.))
            .border_1()
            .border_color(if written {
                paint.focus_ring
            } else {
                gpui::transparent_black()
            })
            .bg(if written || self.raised {
                tints.tile
            } else {
                tints.fill
            })
            .shadow({
                // Two wide with the border, one of them outside, as the page's outline.
                let ring = gpui::BoxShadow::new(px(0.), px(0.), paint.focus_ring);
                let ring = written.then(|| ring.spread_radius(px(1.)));
                let lifted = || super::shade(4., 14., gpui::black().opacity(0.2));
                let lifted = self.raised.then(lifted);
                ring.into_iter().chain(lifted).collect()
            })
            .when(!written && !self.raised, |line| {
                line.hover(|line| line.bg(tints.press))
            })
            .capture_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(Wrote::Cancel);
                }
            }))
            .child(
                row()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    // The component draws a hint in the theme's gray, which nobody can read on a card in a color.
                    .children(empty.then(|| {
                        let hint = gpui::div().absolute().at_start().at_end().truncate();
                        hint.text_size(u(14.))
                            .line_height(u(20.))
                            .text_color(tints.soft)
                            .child(crate::cut::cut(self.hint.clone()))
                    }))
                    .child(
                        Input::new(&self.input)
                            .aria_label(self.label.clone())
                            .appearance(false)
                            .p(px(0.))
                            .text_size(u(14.))
                            .text_color(tints.on),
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
                    .size(u(button))
                    .tip(said)
                    .when(live, |button| {
                        button
                            .when(!tints.sample, |button| button.tab_index(0))
                            .cursor_pointer()
                            .on_click(cx.listener(|write, _: &ClickEvent, _, cx| write.send(cx)))
                    })
                    .child(
                        row()
                            .justify_center()
                            .size(u(circle))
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
