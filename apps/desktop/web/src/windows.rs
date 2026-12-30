//! What a view needs of Windows. WebView2 stands in a window of its own inside the client's, in front of everything that
//! GPUI draws, and has the keyboard and the mouse for itself.
//!
//! - The window leaves out what the client draws over the page (`room`). Where that is all of it, a picture of the page
//!   stands there.
//! - A press in the page is told to the client too, so that a menu that is open closes.
//! - The keyboard goes where GPUI has its focus, and comes back with it.

use crate::{room, told::Told};
use anyhow::{Context as _, Result, bail};
use futures_channel::mpsc::UnboundedSender;
use gpui::{
    App, Bounds, Corners, Entity, Focusable, Hitbox, HitboxBehavior, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point, RenderImage, Styled,
    Subscription, Window, canvas, point, px,
};
use gpui_webview::{WebView, WebViewHandle};
use ows_ui::capture::Picture;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};
use webview2_com::FocusChangedEventHandler;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CombineRgn, CreateCompatibleBitmap,
        CreateCompatibleDC, CreateRectRgn, CreateRoundRectRgn, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, GetDIBits, HRGN, RGN_DIFF, ReleaseDC, ScreenToClient, SelectObject,
        SetWindowRgn,
    },
    Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    UI::WindowsAndMessaging::{GetClientRect, GetCursorPos, PW_RENDERFULLCONTENT},
};
use wry::WebViewExtWindows;

/// The round corners of what stands over a page. Smaller than any of them: the corner of a menu is not cut off.
const ROUND: Pixels = px(4.);
/// Farther than any window reaches.
const FAR: i32 = 32_000;

/// The rectangles that a view's window leaves out, in its own pixels.
type Left = Vec<[i32; 4]>;
const ALL: [i32; 4] = [-FAR, -FAR, FAR, FAR];

/// What the client draws over a view, and what the view's window leaves out for it.
pub(crate) struct Room {
    view: WebViewHandle,
    /// Where the view was drawn last.
    place: RefCell<Option<Hitbox>>,
    left: RefCell<Left>,
    /// The client shows something else in its place, while the page goes on behind it.
    behind: Cell<bool>,
    /// The page as it was when something came over all of it, as the shade around a dialog. It stands there for the
    /// view, whose window has nothing left then.
    still: RefCell<Option<Arc<RenderImage>>>,
}
impl Room {
    /// The view shows nothing until it was looked once what stands over it.
    pub fn new(view: WebViewHandle) -> Rc<Self> {
        let left = vec![ALL];
        let done = leave_out(&view, &left, 1.);
        Rc::new(Self {
            view,
            place: RefCell::default(),
            left: RefCell::new(done.map(|()| left).unwrap_or_default()),
            behind: Cell::new(false),
            still: RefCell::default(),
        })
    }
    pub fn set_behind(&self, behind: bool) {
        self.behind.set(behind);
    }

    /// Stands over the view and looks what stands over that. This is known once everything of the picture is drawn.
    pub fn looks(self: &Rc<Self>) -> impl IntoElement + use<> {
        let (room, still) = (self.clone(), self.still.borrow().clone());
        let notes = move |bounds, window: &mut Window, _: &mut App| {
            let place = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            room.place.replace(Some(place));
            window.on_next_frame(move |window, cx| room.makes(window, cx));
        };
        let paints = move |bounds, (), window: &mut Window, _: &mut App| {
            if let Some(still) = still {
                let _ = window.paint_image(bounds, bounds, Corners::default(), still, 0, false);
            }
        };
        canvas(notes, paints).absolute().inset_0()
    }

    fn makes(&self, window: &mut Window, cx: &mut App) {
        let (scale, mut covered) = (window.scale_factor(), false);
        let left = {
            let place = self.place.borrow();
            let Some(place) = &*place else { return };
            let mut over = if self.behind.get() {
                vec![place.bounds]
            } else {
                room::taken(place.bounds, |at| place.is_hovered_at(at, window))
            };
            over.extend(ows_ui::tip::shown(window));
            let left: Left = over
                .iter()
                .filter(|one| one.intersects(&place.bounds))
                .map(|one| within(*one, place.bounds, scale))
                .collect();
            covered |= !self.behind.get() && left.contains(&ALL);
            left
        };
        if *self.left.borrow() == left {
            return;
        }
        let still = match covered {
            true if self.still.borrow().is_some() => return,
            true => picture(&self.view).ok(),
            false => None,
        };
        if leave_out(&self.view, &left, scale).is_err() {
            return;
        }
        self.left.replace(left);
        let shows = still.is_some();
        let before = self.still.replace(still);
        if let Some(before) = &before {
            cx.drop_image(before.clone(), Some(window));
        }
        if shows || before.is_some() {
            window.refresh();
        }
    }

    /// Whether the client's own things stand over all of the page.
    #[cfg(feature = "testing")]
    pub fn is_over_all(&self) -> bool {
        self.left.borrow().contains(&ALL)
    }
    /// Whether the page is what a person sees at this place of the window.
    fn is_free(&self, at: Point<Pixels>, window: &Window) -> bool {
        let place = self.place.borrow();
        let place = place.as_ref().filter(|_| !self.behind.get());
        place.is_some_and(|place| place.is_hovered_at(at, window))
    }
    /// Such a place.
    fn free_place(&self, window: &Window) -> Option<Point<Pixels>> {
        let bounds = self.place.borrow().as_ref()?.bounds;
        let corner = |x: f32, y: f32| {
            let size = bounds.size;
            bounds.origin + point(size.width * x, size.height * y)
        };
        let corners = [
            (0.98, 0.98),
            (0.02, 0.98),
            (0.98, 0.02),
            (0.02, 0.02),
            (0.5, 0.5),
        ];
        corners
            .into_iter()
            .map(|(x, y)| corner(x, y))
            .find(|at| self.is_free(*at, window))
    }
}

/// A rectangle of the client's window in the pixels of the view's. One that reaches the edge of the view goes on beyond
/// it, so that its corners there are not round.
fn within(one: Bounds<Pixels>, view: Bounds<Pixels>, scale: f32) -> [i32; 4] {
    let pixels = |length: Pixels| (f32::from(length) * scale).round() as i32;
    let near = px(0.5);
    [
        match one.left() <= view.left() + near {
            true => -FAR,
            false => pixels(one.left() - view.left()),
        },
        match one.top() <= view.top() + near {
            true => -FAR,
            false => pixels(one.top() - view.top()),
        },
        match one.right() >= view.right() - near {
            true => FAR,
            false => pixels(one.right() - view.left()),
        },
        match one.bottom() >= view.bottom() - near {
            true => FAR,
            false => pixels(one.bottom() - view.top()),
        },
    ]
}

fn leave_out(view: &WebViewHandle, left: &Left, scale: f32) -> Result<()> {
    let window = window_of(view)?;
    let round = 2 * (f32::from(ROUND) * scale).round() as i32;
    // SAFETY: On the thread of the view, whose window this is. Windows has the region once it is set, and what is left
    // of the making is given back here.
    unsafe {
        let mut region = None::<HRGN>;
        if !left.is_empty() {
            let whole = CreateRectRgn(-FAR, -FAR, FAR, FAR);
            for &[left, top, right, bottom] in left {
                let one = CreateRoundRectRgn(left, top, right + 1, bottom + 1, round, round);
                CombineRgn(Some(whole), Some(whole), Some(one), RGN_DIFF);
                let _ = DeleteObject(one.into());
            }
            region = Some(whole);
        }
        if SetWindowRgn(window, region, true) == 0 {
            if let Some(region) = region {
                let _ = DeleteObject(region.into());
            }
            bail!("the view keeps its shape");
        }
    }
    Ok(())
}

/// The page as it stands there now, asked of its window: whatever lies over that is not in it.
fn picture(view: &WebViewHandle) -> Result<Arc<RenderImage>> {
    let window = window_of(view)?;
    let mut place = RECT::default();
    // SAFETY: Everything that is made is given back, and `points` has room for each row that is asked for.
    let (rows, height, width, points) = unsafe {
        GetClientRect(window, &mut place)?;
        let (width, height) = (place.right, place.bottom);
        if width <= 0 || height <= 0 {
            bail!("the view has no size");
        }
        let mut points = vec![0_u8; width as usize * height as usize * 4];
        let mut about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // The first row is the upper one.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(memory, bitmap.into());
        let drawn = PrintWindow(window, memory, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT));
        SelectObject(memory, before);
        let to = Some(points.as_mut_ptr().cast());
        let rows = match drawn.as_bool() {
            true => GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                to,
                &mut about,
                DIB_RGB_COLORS,
            ),
            false => 0,
        };
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        (rows, height, width, points)
    };
    if rows != height {
        bail!("the page could not be read");
    }
    Ok(Picture::new(width as u32, height as u32, opaque(points)).image())
}
/// Windows says nothing about opacity.
fn opaque(mut points: Vec<u8>) -> Vec<u8> {
    let all = points.as_chunks_mut::<4>().0;
    all.iter_mut().for_each(|point| point[3] = 255);
    points
}

/// The window that `wry` made for a view inside the client's.
fn window_of(view: &WebViewHandle) -> Result<HWND> {
    let mut window = HWND::default();
    // SAFETY: WebView2 writes the answer where it is told to.
    unsafe { view.raw().controller().ParentWindow(&mut window)? };
    Ok(window)
}
/// The client's own.
pub(crate) fn window_handle(window: &Window) -> Result<isize> {
    let handle =
        HasWindowHandle::window_handle(window).map_err(|_| anyhow::anyhow!("no window"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(own) => Ok(own.hwnd.get()),
        _ => Err(anyhow::anyhow!("another system's window")).context("the client's window"),
    }
}

/// Tells when the page takes the keyboard, by a press or otherwise.
pub(crate) fn hears_focus(view: &WebView, tell: &UnboundedSender<Told>) -> Result<()> {
    let tell = tell.clone();
    let takes = FocusChangedEventHandler::create(Box::new(move |_, _| {
        let _ = tell.unbounded_send(Told::Entered);
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: On the thread of the view, which keeps its handler as long as it lives.
    unsafe { view.controller().add_GotFocus(&takes, &mut token)? };
    Ok(())
}

/// Windows gives the keys to one window, and GPUI has a focus of its own in the client's. Where that comes to the view,
/// the keys do, also when the person comes back to the client from another program.
pub(crate) fn keyboard_follows(
    view: &Entity<WebView>,
    window: &mut Window,
    cx: &mut App,
) -> [Subscription; 2] {
    let focus = view.focus_handle(cx);
    let (comes, goes) = (view.downgrade(), view.downgrade());
    [
        window.on_focus_in(&focus, cx, move |_, cx| {
            if let Some(view) = comes.upgrade() {
                let _ = view.read(cx).focus();
            }
        }),
        window.on_focus_out(&focus, cx, move |_, window, cx| {
            // Of a window that is left nothing is taken: the person comes back to where they were.
            if window.is_window_active()
                && let Some(view) = goes.upgrade()
            {
                let _ = view.read(cx).focus_parent();
            }
        }),
    ]
}

/// The person went into the page, and GPUI heard nothing of it. It hears of a press there now: what is open over the page
/// closes on it, as on any press beside it.
pub(crate) fn enters(view: &Entity<WebView>, room: &Room, window: &mut Window, cx: &mut App) {
    // A page that nobody sees has taken it by its own script: every key would be lost there.
    if !is_seen(view.read(cx)) {
        if window.is_window_active() {
            let _ = view.read(cx).focus_parent();
        }
        return;
    }
    let focus = &view.focus_handle(cx);
    if focus.contains_focused(window, cx) {
        return;
    }
    window.focus(focus, cx);
    let at = pointer(window).filter(|at| room.is_free(*at, window));
    let Some(position) = at.or_else(|| room.free_place(window)) else {
        return;
    };
    let press = MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    window.dispatch_event(PlatformInput::MouseDown(press), cx);
    let release = MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
    };
    window.dispatch_event(PlatformInput::MouseUp(release), cx);
    // What closed may have given the focus back to where it was before.
    if !focus.contains_focused(window, cx) {
        window.focus(focus, cx);
    }
}

fn is_seen(view: &WebView) -> bool {
    let mut seen = windows::core::BOOL::default();
    // SAFETY: On the thread of the view, which writes the answer where it is told to.
    unsafe { view.controller().IsVisible(&mut seen) }.is_ok() && seen.as_bool()
}

/// Where the pointer is in the client's window. GPUI does not hear of it over a page.
fn pointer(window: &Window) -> Option<Point<Pixels>> {
    let own = HWND(window_handle(window).ok()? as _);
    let mut at = POINT::default();
    // SAFETY: Windows writes the answers where it is told to.
    unsafe {
        GetCursorPos(&mut at).ok()?;
        ScreenToClient(own, &mut at).ok().ok()?;
    }
    let scale = window.scale_factor();
    Some(point(px(at.x as f32 / scale), px(at.y as f32 / scale)))
}
