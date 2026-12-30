//! The frame of a window: the bar over it, how it closes, and how much of it is the client's own. The client draws all of
//! it, with one bar on every system. On macOS the system's three buttons stand at the left of the bar, on Windows the
//! client draws them at the right and the system presses them, and on Linux they stand where the desktop is set to have
//! them. There the client closes the window itself, and nothing asks it first unless `on_close` was told.

use crate::parts::row;
use gpui::{
    AnyElement, App, Bounds, Global, Hsla, IntoElement, ParentElement, Pixels, RenderOnce,
    StyleRefinement, Styled, Window, WindowDecorations, WindowId, WindowOptions, point, px, size,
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
pub fn window_bar(height: f32, ground: Hsla, ink: Hsla) -> WindowBar {
    let bar = TitleBar::new()
        .on_close_window(|_, window, cx| close(window, cx))
        .h(px(height))
        .bg(ground)
        .border_color(ground)
        .text_color(ink);
    #[cfg(feature = "testing")]
    let bar = gpui::ParentElement::child(bar, crate::tour::handle());
    #[cfg(not(target_os = "macos"))]
    let bar = gpui::ParentElement::child(bar, buttons::Reached);
    let parts = vec![];
    WindowBar { bar, parts }
}

/// What stands on it begins where a line of the person's language does. The bar of the components would have its first
/// part at the left in every language, and in Arabic the name of a file behind its buttons.
#[derive(IntoElement)]
pub struct WindowBar {
    bar: TitleBar,
    parts: Vec<AnyElement>,
}
impl WindowBar {
    /// The menu supplies its own left inset, independently of the app rail
    /// and of the direction of the search field and the other bar contents.
    pub fn menus(mut self, menus: impl IntoElement) -> Self {
        self.bar = self.bar.pl_0().child(menus);
        self
    }
}
impl Styled for WindowBar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.bar.style()
    }
}
impl ParentElement for WindowBar {
    fn extend(&mut self, parts: impl IntoIterator<Item = AnyElement>) {
        self.parts.extend(parts);
    }
}
impl RenderOnce for WindowBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.bar
            .child(row().flex_1().min_w_0().h_full().children(self.parts))
    }
}

/// The window's buttons once more, over whatever lies on the window. The search and every dialog cover the bar with
/// their shade, and without these nobody could make the window smaller or close it until the dialog is gone, as the
/// system's own buttons always allow. They show under the pointer alone: the bar draws the ones that are seen, and says
/// their names.
#[cfg(not(target_os = "macos"))]
mod buttons {
    use gpui::{
        App, InteractiveElement, IntoElement, ParentElement, RenderOnce,
        StatefulInteractiveElement, Styled, Window, WindowButton, deferred, div,
        prelude::FluentBuilder,
    };
    use gpui_component::{
        ActiveTheme, Icon, IconName, Sizable, TITLE_BAR_HEIGHT as WIDE, window_corner_radii,
    };

    /// Over the shade of a dialog, and over its lists.
    const OVER: usize = usize::MAX / 2 + 16;

    #[derive(IntoElement)]
    pub struct Reached;

    /// The window's buttons at the left and at the right, as the bar has them.
    fn both(window: &Window, _cx: &App) -> [Vec<WindowButton>; 2] {
        #[cfg(target_os = "linux")]
        let (left, right) = {
            let layout = _cx.button_layout();
            let layout = layout.unwrap_or_else(gpui::WindowButtonLayout::linux_default);
            (layout.left, layout.right)
        };
        #[cfg(not(target_os = "linux"))]
        let (left, right) = {
            let none = [None; gpui::MAX_BUTTONS_PER_SIDE];
            let mut all = [
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ]
            .map(Some);
            // The bar has them at the left in a language from the right, the one that closes outermost.
            if crate::sides::from_the_right() {
                all.reverse();
                (all, none)
            } else {
                (none, all)
            }
        };
        let can = window.window_controls();
        [left, right].map(|side| {
            let there = side.into_iter().flatten().filter(|button| match button {
                WindowButton::Minimize => can.minimize,
                WindowButton::Maximize => can.maximize,
                WindowButton::Close => true,
            });
            there.collect()
        })
    }

    impl RenderOnce for Reached {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let corners = window_corner_radii(window, cx);
            let is_large = window.is_maximized();
            let [left, right] = both(window, cx);
            let group = |buttons: Vec<WindowButton>, at_right: bool| {
                // They stand outside of what holds the bar's own content, right beside it.
                let (count, beside) = (buttons.len(), -(WIDE * buttons.len() as f32));
                let theme = cx.theme();
                let buttons = buttons.into_iter().enumerate().map(|(at, button)| {
                    let (id, icon) = match button {
                        WindowButton::Minimize => ("reach-smaller", IconName::WindowMinimize),
                        WindowButton::Maximize if is_large => {
                            ("reach-larger", IconName::WindowRestore)
                        }
                        WindowButton::Maximize => ("reach-larger", IconName::WindowMaximize),
                        WindowButton::Close => ("reach-close", IconName::WindowClose),
                    };
                    let (ground, held, ink) = match button {
                        WindowButton::Close => {
                            (theme.danger, theme.danger_active, theme.danger_foreground)
                        }
                        _ => (
                            theme.secondary_hover,
                            theme.secondary_active,
                            theme.secondary_foreground,
                        ),
                    };
                    let one = div()
                        .id(id)
                        .occlude()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(WIDE)
                        .h_full()
                        .when(at_right && at + 1 == count, |one| {
                            one.rounded_tr(corners.top_right)
                        })
                        .when(cfg!(windows) && !at_right && at == 0, |one| {
                            one.rounded_tl(corners.top_left)
                        })
                        .bg(ground)
                        .text_color(ink)
                        .opacity(0.)
                        .hover(|one| one.opacity(1.))
                        .active(|one| one.bg(held))
                        .child(Icon::new(icon).small());
                    does(one, button)
                });
                let row = div().absolute().top_0().h_full().flex().children(buttons);
                let row = if at_right {
                    row.right(beside)
                } else {
                    row.left(beside)
                };
                deferred(row).with_priority(OVER)
            };
            div()
                .absolute()
                .inset_0()
                .children((!left.is_empty()).then(|| group(left, false)))
                .child(group(right, true))
        }
    }

    /// Windows asks what stands under the pointer, and does the rest itself: so its own choice of layouts opens there.
    #[cfg(target_os = "windows")]
    fn does(one: gpui::Stateful<gpui::Div>, button: WindowButton) -> gpui::Stateful<gpui::Div> {
        use gpui::WindowControlArea::{Close, Max, Min};
        one.window_control_area(match button {
            WindowButton::Minimize => Min,
            WindowButton::Maximize => Max,
            WindowButton::Close => Close,
        })
    }

    #[cfg(not(target_os = "windows"))]
    fn does(one: gpui::Stateful<gpui::Div>, button: WindowButton) -> gpui::Stateful<gpui::Div> {
        use gpui::MouseButton;
        one.on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            match button {
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
                WindowButton::Close => super::close(window, cx),
            }
        })
    }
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
