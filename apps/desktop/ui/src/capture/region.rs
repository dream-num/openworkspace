//! Choosing what a picture of the screen shows. Each display is covered by a window with the display as it was a moment
//! ago: a part of it is drawn, a window on it clicked, or all of it taken. Escape ends it. Where a system shows its
//! screen to nobody, its own window is what one chooses in.

use super::{Over, Picture, Standing, Still, Stills, Trouble, capture};
use crate::{Named, Words, parts::glyph, parts::row, sides::Sides};
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    PlatformDisplay, Point, Render, RenderImage, Styled, Window, WindowBounds, WindowKind,
    WindowOptions, div, img, prelude::*, px, rgb, rgba,
};
use gpui_component::Root;
use std::{rc::Rc, sync::Arc, time::Duration};

/// The system needs this long until a window it was told to put away is gone from the screen.
const GOES: Duration = Duration::from_millis(400);
/// And this long until the menu, in which the picture was asked for, is drawn over.
const CLEARS: Duration = Duration::from_millis(120);
/// A pointer that went no further than this only clicked.
const CLICK: f32 = 5.;

type Done = Box<dyn FnOnce(Result<Picture, Trouble>, &mut Window, &mut App)>;

/// Lets the person choose, with the client's own windows on the picture or not. `done` is given what was chosen, or
/// `Trouble::Dismissed`.
pub fn choose(
    without_us: bool,
    done: impl FnOnce(Result<Picture, Trouble>, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let done: Done = Box::new(done);
    let Some(capture) = capture(cx) else {
        return done(Err(Trouble::Unsupported), window, cx);
    };
    let goes = without_us && !capture.leaves_us_out();
    if goes {
        window.minimize_window();
    }
    window
        .spawn(cx, async move |cx| {
            let waits = if goes { GOES } else { CLEARS };
            cx.background_executor().timer(waits).await;
            let stills = capture.stills(without_us).await;
            let _ = cx.update(|window, cx| {
                let stills = stills.unwrap_or(Err(Trouble::Unsupported));
                let end = move |chosen, window: &mut Window, cx: &mut App| {
                    if goes {
                        window.activate_window();
                    }
                    done(chosen, window, cx);
                };
                match stills {
                    Ok(Stills::Displays(stills)) => cover(stills, Box::new(end), window, cx),
                    Ok(Stills::Chosen(picture)) => end(Ok(picture), window, cx),
                    Err(trouble) => end(Err(trouble), window, cx),
                }
            });
        })
        .detach();
}

/// What all the windows share.
struct Choosing {
    windows: Vec<AnyWindowHandle>,
    done: Option<Done>,
    /// The window that asked.
    from: AnyWindowHandle,
}
impl Choosing {
    fn end(&mut self, chosen: Result<Picture, Trouble>, cx: &mut Context<Self>) {
        let Some(done) = self.done.take() else {
            return;
        };
        let (windows, from) = (std::mem::take(&mut self.windows), self.from);
        // One of the windows is asking right now, and can only go once it has.
        cx.defer(move |cx| {
            for window in windows {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
            let _ = from.update(cx, |_, window, cx| {
                window.activate_window();
                done(chosen, window, cx);
            });
        });
    }
}

fn cover(stills: Vec<Still>, done: Done, window: &mut Window, cx: &mut App) {
    let choosing = cx.new(|_| Choosing {
        windows: vec![],
        done: Some(done),
        from: window.window_handle(),
    });
    let displays = cx.displays();
    let own = window.display(cx).map(|display| display.id());
    for (at, still) in stills.into_iter().enumerate() {
        let is = |display: &&Rc<dyn PlatformDisplay>| u64::from(display.id()) == still.display;
        // A system with one picture for all displays may have no number for it that GPUI knows.
        let Some(display) = displays.iter().find(is).or(displays.get(at)).cloned() else {
            continue;
        };
        let bounds = display.bounds();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            // Escape is heard by the one the person was on.
            focus: own == Some(display.id()) || displays.len() == 1,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id: Some(display.id()),
            ..WindowOptions::default()
        };
        let shared = choosing.clone();
        let opened = cx.open_window(options, move |window, cx| {
            if let Some(capture) = capture(cx) {
                capture.place(Over::Display, window);
            }
            let handle = window.window_handle();
            shared.update(cx, |all, _| all.windows.push(handle));
            let view = cx.new(|cx| Region::new(still, bounds, shared, cx));
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            cx.new(|cx| Root::new(view, window, cx))
        });
        let choosing = choosing.downgrade();
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                eprintln!("no window over the display: {error}");
                let _ = choosing.update(cx, |all, cx| {
                    if all.windows.is_empty() {
                        all.end(Err(Trouble::Unsupported), cx);
                    }
                });
            }
        })
        .detach();
    }
}

/// One display.
struct Region {
    still: Still,
    shown: Arc<RenderImage>,
    display: Bounds<Pixels>,
    all: Entity<Choosing>,
    /// Where the pointer was pressed, and where it is.
    from: Option<Point<Pixels>>,
    at: Option<Point<Pixels>>,
    focus: FocusHandle,
}

impl Region {
    fn new(
        still: Still,
        display: Bounds<Pixels>,
        all: Entity<Choosing>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.on_release(|this, cx| cx.drop_image(this.shown.clone(), None))
            .detach();
        Self {
            shown: still.picture.clone().image(),
            still,
            display,
            all,
            from: None,
            at: None,
            focus: cx.focus_handle(),
        }
    }

    /// Where the display begins in the window. A system may have put the window elsewhere than it was asked to.
    fn corner(&self, window: &Window) -> Point<Pixels> {
        self.display.origin - window.bounds().origin
    }
    /// How many points of the picture one of the window has.
    fn share(&self) -> f32 {
        self.still.picture.width as f32 / f32::from(self.display.size.width).max(1.)
    }
    fn in_picture(&self, pointer: Point<Pixels>, window: &Window) -> (i32, i32) {
        let (at, share) = (pointer - self.corner(window), self.share());
        let side =
            |at: Pixels, most: u32| ((f32::from(at) * share).round() as i32).clamp(0, most as i32);
        let picture = &self.still.picture;
        (side(at.x, picture.width), side(at.y, picture.height))
    }

    /// The window under the pointer, as far as it is on this display.
    fn under(&self, window: &Window) -> Option<Standing> {
        let (x, y) = self.in_picture(self.at?, window);
        let has = |it: &&Standing| {
            (it.left..it.left + it.width).contains(&x) && (it.top..it.top + it.height).contains(&y)
        };
        self.still
            .windows
            .iter()
            .find(has)
            .map(|it| self.clipped(it))
    }
    fn clipped(&self, it: &Standing) -> Standing {
        let picture = &self.still.picture;
        let (left, top) = (it.left.max(0), it.top.max(0));
        Standing {
            name: it.name.clone(),
            left,
            top,
            width: (it.left + it.width).min(picture.width as i32) - left,
            height: (it.top + it.height).min(picture.height as i32) - top,
        }
    }
    /// What is drawn right now, once the pointer went far enough.
    fn drawn(&self, window: &Window) -> Option<Standing> {
        let (from, to) = (self.from?, self.at?);
        let far = (to.x - from.x).abs().max((to.y - from.y).abs());
        if far < px(CLICK) {
            return None;
        }
        let (one, two) = (self.in_picture(from, window), self.in_picture(to, window));
        let area = Standing {
            name: String::new(),
            left: one.0.min(two.0),
            top: one.1.min(two.1),
            width: (one.0 - two.0).abs(),
            height: (one.1 - two.1).abs(),
        };
        (area.width > 0 && area.height > 0).then_some(area)
    }

    fn take(&mut self, area: Option<Standing>, cx: &mut Context<Self>) {
        let picture = &self.still.picture;
        let chosen = match area {
            Some(it) if it.width > 0 && it.height > 0 => picture.part(
                (it.left as u32, it.top as u32),
                (it.width as u32, it.height as u32),
            ),
            _ => picture.clone(),
        };
        self.all.update(cx, |all, cx| all.end(Ok(chosen), cx));
    }
    fn leave(&mut self, cx: &mut Context<Self>) {
        self.all
            .update(cx, |all, cx| all.end(Err(Trouble::Dismissed), cx));
    }

    fn release(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.at = Some(event.position);
        let drawn = self.drawn(window);
        if self.from.take().is_none() {
            return;
        }
        // A click takes the window that is under it, and the whole screen where there is none.
        let area = drawn.or_else(|| self.under(window));
        self.take(area, cx);
    }
}

impl Render for Region {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (corner, share, whole) = (self.corner(window), self.share(), self.display.size);
        // On whole points of the display: two shades would lie over each other in what is less.
        let points = window.scale_factor();
        let side = |at: i32| px((at as f32 / share * points).round() / points);
        let drawn = self.drawn(window);
        let kept = drawn.clone().or_else(|| self.under(window));
        let place = |x: Pixels, y: Pixels, wide: Pixels, high: Pixels| {
            div()
                .absolute()
                .left(corner.x + x)
                .top(corner.y + y)
                .w(wide)
                .h(high)
        };
        let dim = rgba(0x00000073);
        let around: Vec<_> = match &kept {
            None => vec![place(px(0.), px(0.), whole.width, whole.height).bg(dim)],
            Some(it) => {
                let (left, top) = (side(it.left), side(it.top));
                let (right, low) = (side(it.left + it.width), side(it.top + it.height));
                vec![
                    place(px(0.), px(0.), whole.width, top).bg(dim),
                    place(px(0.), low, whole.width, whole.height - low).bg(dim),
                    place(px(0.), top, left, low - top).bg(dim),
                    place(right, top, whole.width - right, low - top).bg(dim),
                    place(left, top, right - left, low - top)
                        .border_2()
                        .border_color(rgb(0x1a73e8)),
                ]
            }
        };
        let note = |text: String| {
            div()
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .bg(rgba(0x1e1f20e6))
                .text_color(rgb(0xffffff))
                .text_size(px(12.))
                .line_height(px(16.))
                .whitespace_nowrap()
                .child(text)
        };
        let label = kept.map(|it| {
            let size = format!("{} × {}", it.width, it.height);
            let text = if it.name.is_empty() {
                size
            } else {
                format!("{} · {size}", shortened(&it.name))
            };
            // Over the part, or in it where there is no room above.
            let above = side(it.top) - px(28.);
            let top = if above < px(4.) {
                side(it.top) + px(6.)
            } else {
                above
            };
            note(text)
                .absolute()
                .left(corner.x + side(it.left) + px(2.))
                .top(corner.y + top)
        });
        let button = |name: &'static str, icon: &str, label| {
            row()
                .id(name)
                .relative()
                .gap(px(8.))
                .h(px(36.))
                .px(px(14.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|button| button.bg(rgba(0xffffff1f)))
                .child(glyph(icon))
                .child(label)
                // A press on it begins no part of the screen.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let bar = row()
            .gap(px(4.))
            .p(px(6.))
            .rounded(px(12.))
            .bg(rgba(0x1e1f20f2))
            .text_color(rgb(0xffffff))
            .text_size(px(14.))
            .occlude()
            .child(div().px(px(10.)).says(cx.text("ui.capture.region.hint")))
            .child(
                button(
                    "capture-whole",
                    "screenshot_monitor",
                    cx.text("ui.capture.region.whole"),
                )
                .on_click(cx.listener(|this, _, _, cx| this.take(None, cx)))
                .named("capture-whole"),
            )
            .child(
                button("capture-leave", "close", cx.text("ui.cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.leave(cx)))
                    .named("capture-leave"),
            );
        div()
            .id("region")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .cursor(gpui::CursorStyle::Crosshair)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.leave(cx),
                    "enter" => this.take(None, cx),
                    _ => {}
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    (this.from, this.at) = (Some(event.position), Some(event.position));
                    cx.notify();
                }),
            )
            // The other button leaves, as Escape does.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.leave(cx)),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.at = Some(event.position);
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .child(
                img(self.shown.clone())
                    .absolute()
                    .left(corner.x)
                    .top(corner.y)
                    .w(whole.width)
                    .h(whole.height),
            )
            .children(around)
            .children(label)
            // While one draws, nothing is in the way.
            .when(drawn.is_none(), |all| {
                let bar = div()
                    .absolute()
                    .left_0()
                    .bottom(px(48.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(bar);
                all.child(bar)
            })
            .named("region")
    }
}
/// A window's name can be a whole sentence.
fn shortened(name: &str) -> String {
    let short: String = name.chars().take(48).collect();
    if short.len() < name.len() {
        format!("{short}…")
    } else {
        short
    }
}
