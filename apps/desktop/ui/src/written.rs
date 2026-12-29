//! What a person began to write stays when they press beside it, as on the page: a dialog in which something was changed
//! no longer closes on a press outside of it. Escape, its cross and its buttons close it as before. What is only looked
//! for in a list is no change, and neither is what was written in another dialog over it.

use gpui::{
    App, Context, EntityId, EventEmitter, Global, IntoElement, MouseDownEvent, MouseUpEvent,
    RenderOnce, WeakEntity, Window, WindowId, canvas, prelude::*,
};
use gpui_component::{
    date_picker::{DatePickerEvent, DatePickerState},
    dialog::Dialog,
    input::{InputEvent, InputState, TextareaState},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

/// An open dialog, and whether something was changed in it.
#[derive(Default)]
struct Written(bool);

#[derive(Default)]
struct Open {
    /// The dialogs of a window, the one over the others last.
    dialogs: HashMap<WindowId, Vec<WeakEntity<Written>>>,
    /// A button of the mouse is down. A dialog closes on that alone when it was pressed beside, and on everything else
    /// once it is let go.
    is_pressed: bool,
    /// The fields that only look for something.
    looks: RefCell<HashSet<EntityId>>,
}
impl Global for Open {}
impl Open {
    fn top(&self, window: WindowId) -> Option<gpui::Entity<Written>> {
        let dialogs = self.dialogs.get(&window)?;
        dialogs.iter().rev().find_map(WeakEntity::upgrade)
    }
}

/// Hears from now on what is written in every field. One that begins with a text has the cursor after it, as in a
/// browser: the components leave it before the text, and what somebody types on would stand in front.
pub fn begin(cx: &mut App) {
    cx.set_global(Open::default());
    let is_change = |event: &InputEvent| matches!(event, InputEvent::Change);
    cx.observe_new::<InputState>(move |field, mut window, cx| {
        let text = field.value();
        if let Some(window) = window.as_deref_mut()
            && field.selected_range() == (0..0)
            && !text.is_empty()
        {
            field.set_value(text, window, cx);
        }
        hear(window, cx, is_change);
    })
    .detach();
    cx.observe_new::<TextareaState>(move |_, window, cx| hear(window, cx, is_change))
        .detach();
    cx.observe_new::<DatePickerState>(|_, window, cx| hear(window, cx, |_: &DatePickerEvent| true))
        .detach();
}
fn hear<T: EventEmitter<E>, E: 'static>(
    window: Option<&mut Window>,
    cx: &mut Context<T>,
    is_change: impl Fn(&E) -> bool + 'static,
) {
    let Some(window) = window.map(|window| window.window_handle().window_id()) else {
        return;
    };
    let field = cx.entity_id();
    cx.subscribe_self(move |_, event, cx| {
        if is_change(event) && !cx.global::<Open>().looks.borrow().contains(&field) {
            change(window, cx);
        }
    })
    .detach();
    cx.on_release(move |_, cx| {
        cx.global::<Open>().looks.borrow_mut().remove(&field);
    })
    .detach();
}
fn change(window: WindowId, cx: &mut App) {
    let top = cx.try_global::<Open>().and_then(|open| open.top(window));
    if let Some(top) = top {
        top.update(cx, |written, _| written.0 = true);
    }
}

/// Something was chosen or ticked, which no field tells of.
pub fn chose(window: &Window, cx: &mut App) {
    change(window.window_handle().window_id(), cx);
}
/// This field looks for something, and what is written in it need not be kept.
pub fn seeks<'a>(field: &'a gpui::Entity<InputState>, cx: &App) -> &'a gpui::Entity<InputState> {
    if let Some(open) = cx.try_global::<Open>() {
        open.looks.borrow_mut().insert(field.entity_id());
    }
    field
}

/// Stands in a dialog that keeps what was written, wherever in it. [`crate::parts::framed`] has it.
#[derive(IntoElement)]
pub struct Mark;
impl RenderOnce for Mark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let written = window.use_keyed_state("written", cx, |_, _| Written::default());
        let of = window.window_handle().window_id();
        if cx.has_global::<Open>() {
            let dialogs = cx.global_mut::<Open>().dialogs.entry(of).or_default();
            dialogs.retain(|one| one.upgrade().is_some());
            let written = written.downgrade();
            if !dialogs.contains(&written) {
                dialogs.push(written);
            }
        }
        canvas(
            |_, _, _| (),
            |_, (), window, _| {
                let press = |is_pressed: bool, cx: &mut App| {
                    if cx.has_global::<Open>() {
                        cx.global_mut::<Open>().is_pressed = is_pressed;
                    }
                };
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                    if phase.capture() {
                        press(true, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.capture() {
                        press(false, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

pub trait Keeps {
    /// The dialog closes where `may` says so, and never on a press beside it once something in it was changed. In
    /// place of `on_cancel`.
    fn leaves(self, may: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self;
}
impl Keeps for Dialog {
    fn leaves(self, may: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_cancel(move |_, window, cx| !stays(window, cx) && may(window, cx))
    }
}
/// Whether the dialog over the others is to stay, since it was pressed beside and something in it was changed.
fn stays(window: &Window, cx: &App) -> bool {
    let Some(open) = cx.try_global::<Open>() else {
        return false;
    };
    let is_pressed = open.is_pressed && !window.last_input_was_keyboard();
    let top = open.top(window.window_handle().window_id());
    is_pressed && top.is_some_and(|written| written.read(cx).0)
}
