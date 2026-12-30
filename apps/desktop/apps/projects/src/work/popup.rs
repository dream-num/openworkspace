//! What opens under a control and holds a small form: one at a time, on the page's surface for it.

use gpui::{
    Anchor, AnyElement, App, Entity, Focusable, IntoElement, Render, RenderOnce, SharedString,
    StyleRefinement, Window, div, prelude::*, px,
};
use gpui_base::actions::Confirm;
use gpui_component::{Selectable, popover::Popover};

/// What a popup hangs from, whatever it looks like.
#[derive(IntoElement)]
struct Hung(AnyElement);
impl Selectable for Hung {
    fn selected(self, _: bool) -> Self {
        self
    }
    fn is_selected(&self) -> bool {
        false
    }
}
impl RenderOnce for Hung {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A small form that says whether something in it was changed and not saved yet.
pub trait Drafts {
    fn is_changed(&self, cx: &App) -> bool;
}

/// `from` with `shown` under it, while that is there. `closed` hears that a click elsewhere or Escape closed it. What
/// was changed in it stays when somebody clicks elsewhere, and Escape alone gives it up.
pub fn popup<V: Render + Focusable + Drafts>(
    id: impl Into<SharedString>,
    from: impl IntoElement,
    shown: Option<&Entity<V>>,
    (anchor, width): (Anchor, f32),
    closed: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let Some(shown) = shown.cloned() else {
        return from.into_any_element();
    };
    let (focus, is_changed) = (shown.focus_handle(cx), shown.read(cx).is_changed(cx));
    Popover::new(id.into())
        .anchor(anchor)
        .open(true)
        .overlay_closable(!is_changed)
        .track_focus(&focus)
        .on_open_change(move |open, window, cx| {
            if !*open {
                closed(window, cx);
            }
        })
        .trigger(Hung(from.into_any_element()))
        .trigger_style(StyleRefinement::default().w_full().min_w_0())
        .p_0()
        .w(px(width))
        .rounded(px(13.))
        .content(move |_, _, _| {
            // In a dialog Enter is also its answer. The popover would take that as its own and close, before what is
            // written in it was saved.
            div().on_action(|_: &Confirm, _, _| {}).child(shown.clone())
        })
        .into_any_element()
}
