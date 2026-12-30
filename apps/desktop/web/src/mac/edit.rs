//! Cut, Copy, Paste and the like. On a Mac they are an application's Edit menu's, and a page gets none of them from the
//! keyboard alone.

use super::Native;
use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, div};
use objc2::{runtime::Sel, sel};

use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

/// The view, with the keys of an Edit menu.
pub(super) fn editable(native: &Native) -> impl IntoElement {
    let ask = |action: Sel| {
        let view = native.view.clone();
        // SAFETY: Each is an action of AppKit's responders, which take the one who asks, or nobody.
        move || {
            unsafe { view.tryToPerform_with(action, None) };
        }
    };
    let [cut, copy, paste] = [ask(sel!(cut:)), ask(sel!(copy:)), ask(sel!(paste:))];
    let [all, undo, redo] = [ask(sel!(selectAll:)), ask(sel!(undo:)), ask(sel!(redo:))];
    div()
        .size_full()
        .key_context("WebView")
        .on_action(move |_: &Cut, _, _| cut())
        .on_action(move |_: &Copy, _, _| copy())
        .on_action(move |_: &Paste, _, _| paste())
        .on_action(move |_: &SelectAll, _, _| all())
        .on_action(move |_: &Undo, _, _| undo())
        .on_action(move |_: &Redo, _, _| redo())
        .children(native.element.clone())
}
