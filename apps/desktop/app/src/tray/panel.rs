//! Only keep a conversation list while the person is looking at it. Dropping the panel on a workspace
//! switch also discards an answer that is still on its way.
use super::Held;
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, Pixels, Styled, Subscription, Task,
    WindowBounds, WindowId, WindowKind, WindowOptions, point, px, size,
};
use gpui_component::Root;
use ows_chat::UnreadPanel;
use ows_ui::Route;
use std::time::Duration;

pub(super) struct Panel {
    list: Entity<UnreadPanel>,
    window: Option<AnyWindowHandle>,
    hover: bool,
    leaving: Option<Task<()>>,
    _answer: Subscription,
}

impl Panel {
    pub fn has(&self, id: WindowId) -> bool {
        self.window.is_some_and(|window| window.window_id() == id)
    }
}

pub(super) fn close(cx: &mut App) {
    if let Some(panel) = cx.global_mut::<Held>().panel.take()
        && let Some(handle) = panel.window
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
    }
}

fn choose(route: Option<Route>, window: &gpui::Window, cx: &mut App) {
    // An old window can lose focus after the next workspace has already opened a panel.
    let id = window.window_handle().window_id();
    if !cx
        .global::<Held>()
        .panel
        .as_ref()
        .is_some_and(|panel| panel.has(id))
    {
        return;
    }
    close(cx);
    if let Some(route) = route
        && super::chat(cx)
    {
        super::go(route, cx);
    }
}

pub(super) fn show(hover: bool, cx: &mut App) {
    if let Some(panel) = cx.global_mut::<Held>().panel.as_mut() {
        panel.leaving = None;
        if hover || !panel.hover {
            return;
        }
        close(cx);
    }
    let list = cx.new(|cx| UnreadPanel::new(choose, cx));
    let answer = cx.observe(&list, |list, cx| {
        if let Some(height) = list.read(cx).height() {
            open(list, height, cx);
        }
    });
    cx.global_mut::<Held>().panel = Some(Panel {
        list,
        hover,
        window: None,
        leaving: None,
        _answer: answer,
    });
}

/// Windows reports the pointer leaving the icon before it enters the panel. Give it time to cross the gap.
pub(super) fn leave(cx: &mut App) {
    let Some(panel) = &cx.global::<Held>().panel else {
        return;
    };
    if !panel.hover || panel.leaving.is_some() {
        return;
    }
    let task = cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(360))
                .await;
            let stays = cx.update(|cx| {
                let handle = cx
                    .global::<Held>()
                    .panel
                    .as_ref()
                    .and_then(|panel| panel.window);
                let inside = handle.is_some_and(|handle| {
                    handle
                        .update(cx, |_, window, _| window.is_window_hovered())
                        .unwrap_or(false)
                });
                if !inside {
                    close(cx);
                }
                inside
            });
            if !stays {
                break;
            }
        }
    });
    if let Some(panel) = &mut cx.global_mut::<Held>().panel {
        panel.leaving = Some(task);
    }
}

fn placement(room: Bounds<Pixels>, anchor: Option<(f32, f32)>, height: f32) -> Bounds<Pixels> {
    let width = px(320.).min(room.size.width);
    let height = px(height).min(room.size.height);
    let (x, y) = anchor.unwrap_or((0.5, 0.5));
    let center = room.origin + point(room.size.width * x, room.size.height * y);
    let left = (center.x - width / 2.).clamp(room.left(), room.right() - width);
    let top = if anchor.is_none() {
        center.y - height / 2.
    } else if y > 0.5 {
        center.y - height - px(6.)
    } else {
        center.y + px(6.)
    };
    let top = top.clamp(room.top(), room.bottom() - height);
    Bounds::new(point(left, top), size(width, height))
}

fn open(list: Entity<UnreadPanel>, height: f32, cx: &mut App) {
    let held = cx.global::<Held>();
    let Some(panel) = &held.panel else { return };
    if panel.list != list || panel.window.is_some() {
        return;
    }
    let hover = panel.hover;
    #[cfg(windows)]
    let anchor = held.tray.as_ref().and_then(|tray| tray.anchor());
    #[cfg(not(windows))]
    let anchor: Option<(u64, f32, f32)> = None;
    let display = anchor
        .and_then(|(id, _, _)| cx.find_display(id.into()))
        .or_else(|| cx.primary_display());
    let Some(display) = display else {
        return close(cx);
    };
    let bounds = placement(
        display.visible_bounds(),
        anchor.map(|(_, x, y)| (x, y)),
        height,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id: Some(display.id()),
        titlebar: None,
        focus: !hover,
        kind: if cfg!(target_os = "linux") {
            WindowKind::Floating
        } else {
            WindowKind::PopUp
        },
        is_resizable: false,
        is_minimizable: false,
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    };
    let id = list.entity_id();
    let opened = cx.open_window(options, move |window, cx| {
        let handle = window.window_handle();
        match &mut cx.global_mut::<Held>().panel {
            Some(panel) if panel.list == list => {
                panel.window = Some(handle);
                list.update(cx, |view, cx| view.attach(window, cx));
            }
            _ => window.remove_window(),
        }
        cx.new(|cx| Root::new(list, window, cx).bg(gpui::transparent_black()))
    });
    cx.spawn(async move |cx| {
        if opened.await.is_err() {
            cx.update(|cx| {
                if cx
                    .global::<Held>()
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.list.entity_id() == id)
                {
                    close(cx);
                    if !hover {
                        super::go(Route::of(["chat"]), cx);
                    }
                }
            });
        }
    })
    .detach();
}

#[test]
fn stays_inside_the_work_area_on_either_side_of_the_main_screen() {
    let room = Bounds::new(point(px(-1440.), px(36.)), size(px(1440.), px(860.)));
    let bottom = placement(room, Some((1., 1.)), 258.);
    assert_eq!(bottom.right(), room.right());
    assert_eq!(bottom.bottom(), room.bottom() - px(6.));
    let top = placement(room, Some((0., 0.)), 258.);
    assert_eq!(top.left(), room.left());
    assert_eq!(top.top(), room.top() + px(6.));
    assert_eq!(placement(room, None, 298.).center(), room.center());
}
