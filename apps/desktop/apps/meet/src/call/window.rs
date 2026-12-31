//! The call in a window of its own, which stays over the others while the person goes on working. Closing it never
//! leaves the call: it goes back to the app.

use super::{
    CallView, Desk, Room, Stand,
    bar::{sounds, turn_sounds},
    look::{filled, icon_of},
};
use gpui::{
    App, AppContext, Bounds, Context, Entity, Render, Window, WindowBounds, WindowKind,
    WindowOptions, point, prelude::*, px, size,
};
use gpui_component::{ActiveTheme, Root, Sizable};
use ows_ui::{
    Named, Words, Workspace,
    frame::{on_close, window_bar, window_options},
    parts::{column, icon_button},
    voice::cues::Cues,
};

const SIZE: (f32, f32) = (480., 560.);
const MARGIN: f32 = 24.;

/// When the call goes into its own window by itself. The page keeps its choice in the browser
/// (`modules/meet/client/call/floating-choice.ts`), and the client keeps this one on the computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Floats {
    Never,
    /// The person goes to another app, as they switch tabs in a browser.
    Tabs,
    Sharing,
    #[default]
    Always,
}

impl Floats {
    pub const ALL: [Self; 4] = [Self::Never, Self::Tabs, Self::Sharing, Self::Always];
    const KEPT: &str = "meet.picture-in-picture";

    pub fn word(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Tabs => "tabs",
            Self::Sharing => "sharing",
            Self::Always => "always",
        }
    }
    fn named(word: &str) -> Self {
        let named = Self::ALL.into_iter().find(|it| it.word() == word);
        named.unwrap_or_default()
    }

    pub fn of(cx: &App) -> Self {
        let kept: Option<String> = Workspace::of(cx).store.choice(Self::KEPT);
        kept.map_or_else(Self::default, |word| Self::named(&word))
    }
    pub fn keep(self, cx: &App) {
        Workspace::of(cx).store.choose(Self::KEPT, &self.word());
    }
    pub(super) fn on_leaving(self) -> bool {
        matches!(self, Self::Tabs | Self::Always)
    }
    pub(super) fn on_sharing(self) -> bool {
        matches!(self, Self::Sharing | Self::Always)
    }
}

struct Apart {
    room: Entity<Room>,
    view: Entity<CallView>,
}

/// Opens the call's window at the lower right of the screen, where it covers the least, or brings it to the front.
pub fn open_apart(cx: &mut App) {
    if let Some(window) = Desk::of(cx).read(cx).window {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        return;
    }
    show(false, cx);
}

/// Opens it because the person went elsewhere or shares their screen. They go on working in the window they are in.
pub(super) fn float(cx: &mut App) {
    let desk = Desk::of(cx).read(cx);
    let room = desk.room.as_ref();
    if desk.window.is_none() && room.is_some_and(|room| room.read(cx).stand == Stand::In) {
        show(true, cx);
    }
}

fn show(by_itself: bool, cx: &mut App) {
    let desk = Desk::of(cx);
    let Some(room) = desk.read(cx).room.clone() else {
        return;
    };
    if desk.read(cx).opens {
        return;
    }
    desk.update(cx, |desk, _| desk.opens = true);
    let wanted = size(px(SIZE.0), px(SIZE.1));
    let bounds = match cx.primary_display() {
        Some(display) => {
            let screen = display.bounds();
            let end = screen.bottom_right() - point(px(MARGIN), px(MARGIN * 3.));
            Bounds::new(end - point(wanted.width, wanted.height), wanted)
        }
        None => Bounds::centered(None, wanted, cx),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(300.), px(320.))),
        kind: WindowKind::Floating,
        focus: !by_itself,
        ..window_options()
    };
    let title = room.read(cx).title(cx);
    let opened = cx.open_window(options, move |window, cx| {
        window.set_window_title(&title);
        on_close(window, cx, |_, cx| {
            forget(cx);
            true
        });
        // From here on this window shows the call, and the app says so.
        let own = window.window_handle();
        Desk::of(cx).update(cx, |desk, cx| {
            (desk.window, desk.floats, desk.opens) = (Some(own), by_itself, false);
            cx.notify();
        });
        let view = cx.new(|cx| CallView::new(room.clone(), true, window, cx));
        let apart = cx.new(|cx: &mut Context<Apart>| {
            cx.observe(&room, |_, _, cx| cx.notify()).detach();
            let cues = Cues::of(cx);
            cx.observe(&cues, |_, _, cx| cx.notify()).detach();
            Apart { room, view }
        });
        cx.new(|cx| Root::new(apart, window, cx))
    });
    // Where no window can be opened, the call stays in the app.
    cx.spawn(async move |cx| {
        if opened.await.is_err() {
            cx.update(|cx| {
                Desk::of(cx).update(cx, |desk, cx| {
                    desk.opens = false;
                    cx.notify();
                });
            });
        }
    })
    .detach();
}

fn forget(cx: &mut App) {
    Desk::of(cx).update(cx, |desk, cx| {
        (desk.window, desk.floats) = (None, false);
        cx.notify();
    });
}

/// Closes the call's window. The call goes on in the app.
pub(super) fn close(cx: &mut App) {
    let window = Desk::of(cx).read(cx).window;
    if let Some(window) = window {
        forget(cx);
        // It may be this very window that asks.
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        });
    }
}

/// Shows the call in the app again.
pub fn bring_back(cx: &mut App) {
    close(cx);
}

/// The person is at the app again. A window that opened by itself goes as it came, and one they opened stays.
pub fn returns(cx: &mut App) {
    if Desk::of(cx).read(cx).floats {
        close(cx);
    }
}

impl Render for Apart {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view.read(cx);
        let fills = view.fills(window, cx);
        let paint = view.paint(cx);
        let title = self.room.read(cx).title(cx);
        let (id, icon, text) = sounds(cx);
        let sounds = icon_button(id, icon, cx.text(text));
        let sounds = filled(sounds, gpui::transparent_black(), paint.on_surface, cx)
            .with_size(icon_of(20.))
            .size(px(32.))
            .rounded_full()
            .on_click(|_, _, cx| turn_sounds(cx));
        column()
            .size_full()
            .bg(paint.page)
            .text_color(paint.on_surface)
            .font_family(cx.theme().font_family.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .children((!fills).then(|| {
                window_bar(40., paint.page, paint.on_surface)
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(ows_ui::MEDIUM)
                            .child(ows_ui::cut::cut(title)),
                    )
                    .child(
                        gpui::div()
                            .relative()
                            .flex_none()
                            .occlude()
                            .child(sounds)
                            .named("sounds"),
                    )
            }))
            .child(gpui::div().flex_1().min_h_0().child(self.view.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_floats_as_the_person_chose() {
        let when = Floats::ALL.map(|it| (it.on_leaving(), it.on_sharing()));
        assert_eq!(
            when,
            [(false, false), (true, false), (false, true), (true, true)]
        );
        assert!(Floats::ALL.iter().all(|it| Floats::named(it.word()) == *it));
        // Until somebody chooses.
        assert_eq!(Floats::named(""), Floats::Always);
    }
}
