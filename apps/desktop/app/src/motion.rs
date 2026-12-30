//! Holds still what moves for whoever asked the system for less motion.

use gpui::{App, AppContext, Context, Entity, Window};

/// Asks the system now, and again when the person comes back to the window, maybe from the system's settings.
pub fn follow<T: 'static>(front: &Entity<T>, window: &mut Window, cx: &mut App) {
    front.update(cx, |_, cx| {
        ask(cx);
        let returns = cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                ask(cx);
            }
        });
        returns.detach();
    });
}

fn ask<T: 'static>(cx: &mut Context<T>) {
    let less = cx.background_spawn(async { ows_computer::motion::is_less() });
    cx.spawn(async move |_, cx| {
        // A system that does not answer now leaves it as it was.
        if let Some(less) = less.await {
            cx.update(|cx| cx.set_reduce_motion(less));
        }
    })
    .detach();
}
