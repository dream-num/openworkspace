//! The frame of a window: the bar over it, how it closes, and how much of it is the client's own. The client draws all of
//! it, with one bar on every system. On macOS the system's three buttons stand at the left of the bar, on Windows the
//! client draws them at the right and the system presses them, and on Linux they stand where the desktop is set to have
//! them. There the client closes the window itself, and nothing asks it first unless `on_close` was told.

use gpui::{
    App, Bounds, Global, Hsla, Pixels, Styled, Window, WindowDecorations, WindowId, WindowOptions,
    point, px, size,
};
use gpui_component::{TitleBar, window_paddings};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, LazyLock},
};

type May = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// What is asked before a window closes.
#[derive(Default)]
struct Closing(HashMap<WindowId, May>);
impl Global for Closing {}

/// The client's icon, for a desktop on X11: it takes the one that a window brings with it.
static ICON: LazyLock<Option<Arc<image::RgbaImage>>> = LazyLock::new(|| {
    let icon = image::load_from_memory(include_bytes!("../../app/icons/128.png"));
    icon.ok().map(|icon| Arc::new(icon.into_rgba8()))
});

/// How a window with a bar of the client's own is opened. Without a word about it, many a Linux desktop would put a bar
/// of its own over the client's.
pub fn window_options() -> WindowOptions {
    WindowOptions {
        window_decorations: Some(WindowDecorations::Client),
        icon: cfg!(target_os = "linux").then(|| ICON.clone()).flatten(),
        ..TitleBar::window_options()
    }
}

/// A bar over a window, which moves the window. **What can be pressed on it, or the row that holds it, says
/// `.occlude()`**: otherwise the press is the bar's too. On Windows the system then takes it to move the window, and the
/// button hears nothing; everywhere a double click on a button would make the window larger. A tour says where it is
/// missing.
pub fn window_bar(height: f32, ground: Hsla, ink: Hsla) -> TitleBar {
    let bar = TitleBar::new()
        .on_close_window(|_, window, cx| close(window, cx))
        .h(px(height))
        .bg(ground)
        .border_color(ground)
        .text_color(ink);
    #[cfg(feature = "testing")]
    let bar = gpui::ParentElement::child(bar, crate::tour::handle());
    bar
}

/// Asks `may` when the person closes this window, whichever button it is. Where it answers false the window stays, and
/// whoever was asked can remove it later.
pub fn on_close(
    window: &mut Window,
    cx: &mut App,
    may: impl Fn(&mut Window, &mut App) -> bool + 'static,
) {
    let may: May = Rc::new(may);
    let asked = may.clone();
    window.on_window_should_close(cx, move |window, cx| asked(window, cx));
    let own = window.window_handle().window_id();
    let open: Vec<_> = cx.windows().iter().map(|one| one.window_id()).collect();
    let closing = &mut cx.default_global::<Closing>().0;
    closing.retain(|one, _| open.contains(one));
    closing.insert(own, may);
}

/// Closes a window as the system's own button does.
pub fn close(window: &mut Window, cx: &mut App) {
    let own = window.window_handle().window_id();
    let closing = cx.try_global::<Closing>();
    let may = closing.and_then(|closing| closing.0.get(&own).cloned());
    if may.is_none_or(|may| may(window, cx)) {
        window.remove_window();
    }
}

/// The client's part of a window. On Linux the window is larger than that by the shadow around it, so nothing measures
/// `viewport_size`.
pub fn inner(window: &Window) -> Bounds<Pixels> {
    let (whole, around) = (window.viewport_size(), window_paddings(window));
    Bounds::new(
        point(around.left, around.top),
        size(
            whole.width - around.left - around.right,
            whole.height - around.top - around.bottom,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, IntoElement, Render, TestAppContext, div};
    use std::cell::Cell;

    struct Nothing;
    impl Render for Nothing {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn a_window_closes_when_it_may(cx: &mut TestAppContext) {
        let may = Rc::new(Cell::new(false));
        let asked = may.clone();
        let window = cx.add_window(move |window, cx| {
            on_close(window, cx, move |_, _| asked.get());
            Nothing
        });
        let press = |cx: &mut TestAppContext| {
            let _ = window.update(cx, |_, window, cx| close(window, cx));
            cx.run_until_parked();
            cx.windows().len()
        };
        assert_eq!(press(cx), 1);
        may.set(true);
        assert_eq!(press(cx), 0);
    }
}
