//! What a view needs of X11. `wry` puts WebKitGTK into a window of its own inside the client's, over GDK's connection to
//! the display, while GPUI has another connection. So one of them may still ask something of a window that the other has
//! destroyed, and GDK ends the program for that. And one hears of what the other does with the keyboard as if another
//! program had done it.

use gpui::{
    App, Entity, Focusable, GraphicalEnvironment, Rgba, Subscription, Window, WindowingRequest,
};
use gpui_webview::WebView;
use gtk::{
    gdk,
    glib::{Propagation, WeakRef, timeout_add_local_once},
    prelude::*,
};
use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::{OsString, c_int, c_ulong, c_void},
    ptr::NonNull,
    rc::Rc,
    sync::{Mutex, OnceLock},
    time::Duration,
};
use wry::{
    WebViewExtUnix,
    raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle},
};
use x11::xlib;
use x11rb::{
    protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt, EventMask, InputFocus},
    xcb_ffi::XCBConnection,
};

/// Where the client's windows stand. A page can be shown in a window of X11 alone, and nearly every desktop with Wayland
/// has X11 beside it, so that comes first. Where it is missing they are windows of Wayland, and a page opens in the
/// browser.
///
/// The environment stays as it is: a picture of the screen, a shared one and the programs that the client opens still
/// find out that the desktop is one of Wayland.
pub fn windowing() -> WindowingRequest {
    let has_x11 = || x11rb::connect(None).is_ok();
    WindowingRequest::Windowed(on_x11(GraphicalEnvironment::detect(), has_x11))
}

/// `has_x11` is asked only where there is a choice, since it may start the desktop's X server.
fn on_x11(mut found: GraphicalEnvironment, has_x11: impl FnOnce() -> bool) -> GraphicalEnvironment {
    let is_named = |name: &Option<OsString>| name.as_ref().is_some_and(|name| !name.is_empty());
    if is_named(&found.wayland_display) && is_named(&found.x11_display) && has_x11() {
        found.wayland_display = None;
    }
    found
}

/// Takes a view out of its window right before that is closed, the client quits, or whoever had the view gives it up.
///
/// GPUI destroys the window first, with every window in it, and gives up what it showed afterwards. `wry` hides its own
/// window then, and destroys it: that has to be there still.
pub(crate) struct LeavesInTime {
    view: WeakRef<webkit2gtk::WebView>,
    _hears: [Subscription; 2],
}
impl LeavesInTime {
    pub(crate) fn new(view: &wry::WebView, window: &Window, cx: &App) -> Self {
        let view = view.webview().downgrade();
        let (closes, quits) = (view.clone(), view.clone());
        let shown_in = window.window_handle().window_id();
        let _hears = [
            cx.on_window_closed(move |_, closed| {
                if closed == shown_in {
                    take_out(&closes);
                }
            }),
            cx.on_app_quit(move |_| {
                take_out(&quits);
                async {}
            }),
        ];
        Self { view, _hears }
    }
}
impl Drop for LeavesInTime {
    /// A page hears of the closed window as well. Where it is first, it gives the view up before the above hears of it.
    fn drop(&mut self) {
        take_out(&self.view);
    }
}

/// Puts the window that `wry` made for a view beneath the screen itself, unseen. It keeps what is in it.
fn take_out(view: &WeakRef<webkit2gtk::WebView>) {
    let made = view.upgrade().and_then(|view| made_for(&view));
    let (Some(made), Some((display, wire))) = (made, display()) else {
        return;
    };
    display.error_trap_push();
    // SAFETY: GDK's own connection, on its thread. The trap takes the error of a window that is gone already.
    unsafe {
        xlib::XUnmapWindow(wire, made);
        xlib::XReparentWindow(wire, made, xlib::XDefaultRootWindow(wire), 0, 0);
    }
    // GPUI's connection is another one: it goes on when the display has done this.
    display.upcast_ref::<gdk::Display>().sync();
    display.error_trap_pop_ignored();
}

/// The window that `wry` made for a view, with the view's own in it.
fn made_for(view: &webkit2gtk::WebView) -> Option<c_ulong> {
    let window = view.toplevel()?.window()?;
    Some(window.downcast::<gdkx11::X11Window>().ok()?.xid())
}
/// The window of the view itself. It alone hears the keys: `wry`'s is none of GDK's.
fn window_of(view: &webkit2gtk::WebView) -> Option<c_ulong> {
    let window = view.window()?.toplevel();
    Some(window.downcast::<gdkx11::X11Window>().ok()?.xid())
}

/// The client's window, on GPUI's own connection.
#[derive(Clone, Copy)]
struct Host {
    wire: NonNull<c_void>,
    window: u32,
}
impl Host {
    fn of(window: &Window) -> Option<Self> {
        let wire = match HasDisplayHandle::display_handle(window).ok()?.as_raw() {
            RawDisplayHandle::Xcb(display) => display.connection?,
            _ => return None,
        };
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Xcb(window) => Some(Self {
                wire,
                window: window.window.get(),
            }),
            _ => None,
        }
    }

    /// Hands the keyboard from the client's window to a view in it, without a word to GPUI.
    ///
    /// The window is told that the keyboard went, although it only went further inside. GPUI takes the client for one
    /// that nobody works in then, and the component, which hears that, takes the keyboard back at once. So for this one
    /// request the window does not listen. When the keyboard is with another program, GPUI has to hear that it comes,
    /// and the component does that by itself.
    fn hands_over(self, view: &webkit2gtk::WebView) {
        if self.gives(view).is_some() {
            tell_focus(view, true);
        }
    }
    fn gives(self, view: &webkit2gtk::WebView) -> Option<()> {
        let page = u32::try_from(window_of(view)?).ok()?;
        // The view may just have been shown, on the other connection. What cannot be seen gets no keyboard.
        display()?.0.upcast_ref::<gdk::Display>().sync();
        // SAFETY: GPUI's connection is there as long as its windows are, and it stays GPUI's.
        let wire = unsafe { XCBConnection::from_raw_xcb_connection(self.wire.as_ptr(), false) };
        let wire = wire.ok()?;
        if wire.get_input_focus().ok()?.reply().ok()?.focus != self.window {
            return None;
        }
        let hears = wire.get_window_attributes(self.window).ok()?;
        let hears = hears.reply().ok()?.your_event_mask;
        let listen = |to: EventMask| {
            let to = ChangeWindowAttributesAux::new().event_mask(to);
            wire.change_window_attributes(self.window, &to).ok()
        };
        let deaf = u32::from(hears) & !u32::from(EventMask::FOCUS_CHANGE);
        let silent = listen(deaf.into())?;
        let given = wire.set_input_focus(InputFocus::PARENT, page, x11rb::CURRENT_TIME);
        let again = listen(hears);
        silent.ignore_error();
        again?.check().ok()?;
        given.ok()?.check().ok()
    }
}

/// Tells a view that the keyboard came to it or went. GDK has this from the windows it made for the screen, and the one
/// a view is in stands inside another program's as far as it knows. A page that does not know of the keyboard takes its
/// keys all the same, but no input method hears them, so that nobody could write Chinese in it.
fn tell_focus(view: &webkit2gtk::WebView, has: bool) {
    use gtk::glib::translate::ToGlibPtr;
    let Some(window) = view.window().filter(|_| view.has_focus() != has) else {
        return;
    };
    let view: &gtk::Widget = view.upcast_ref();
    // SAFETY: On GTK's thread. The event is made, given its own hold of the window, told and freed here.
    unsafe {
        let event = gdk::ffi::gdk_event_new(gdk::ffi::GDK_FOCUS_CHANGE);
        let focus = event.cast::<gdk::ffi::GdkEventFocus>();
        (*focus).window = window.to_glib_full();
        (*focus).in_ = i16::from(has);
        gtk::ffi::gtk_widget_send_focus_change(view.to_glib_none().0, event);
        gdk::ffi::gdk_event_free(event);
    }
}

/// The keyboard goes to the page where it is pressed, and where the client's window comes back to a person who was in
/// the page before.
pub(crate) fn keyboard_follows(
    view: &Entity<WebView>,
    window: &mut Window,
    cx: &mut App,
) -> Option<[Subscription; 2]> {
    let host = Host::of(window)?;
    let page = view.read(cx).raw().webview();
    // Before the component hears of the press, which would let GPUI know.
    page.connect_event(move |page, event| {
        if event.event_type() == gdk::EventType::ButtonPress {
            host.hands_over(page);
        }
        Propagation::Proceed
    });
    let (focus, page) = (view.focus_handle(cx), page.downgrade());
    let left = page.clone();
    Some([
        window.on_focus_in(&focus, cx, move |_, _| {
            if let Some(page) = page.upgrade() {
                host.hands_over(&page);
            }
        }),
        window.on_focus_out(&focus, cx, move |_, _, _| {
            if let Some(page) = left.upgrade() {
                tell_focus(&page, false);
            }
        }),
    ])
}

/// Gives the keyboard of the client's window to the page.
pub(crate) fn hand_over(view: &WebView, window: &Window) {
    if let Some(host) = Host::of(window) {
        host.hands_over(&view.raw().webview());
    }
}

/// How long a page goes on unseen. What stands over it is mostly a menu, and it is back at once when that closes.
const RESTS: Duration = Duration::from_secs(3);

/// Hides a view until it is shown for another time, which `shown` counts.
///
/// `wry` would ask GTK for it, which forgets how large a window was that goes and gives it 200 by 200 when it comes back.
/// A page that small changes to its arrangement for phones and back again, and a document began anew each time, after
/// every menu that stood over it.
pub(crate) fn hide(view: &wry::WebView, shown: &Rc<Cell<usize>>) {
    let view = view.webview();
    let (Some(made), Some((display, wire))) = (made_for(&view), display()) else {
        return;
    };
    display.error_trap_push();
    // SAFETY: GDK's own connection, on its thread.
    unsafe { xlib::XUnmapWindow(wire, made) };
    display.error_trap_pop_ignored();
    let (view, shown, now) = (view.downgrade(), shown.clone(), shown.get());
    timeout_add_local_once(RESTS, move || {
        // The page hears that nobody sees it, and draws no more. The window around it keeps its size.
        if let Some(view) = view.upgrade().filter(|_| shown.get() == now) {
            view.hide();
        }
    });
}

/// What the screen shows where a view is until it draws for the first time. GDK has black there.
pub(crate) fn set_ground(view: &wry::WebView, color: Rgba) {
    use gtk::glib::translate::ToGlibPtr;
    let view = view.webview();
    let part = f64::from;
    let color = gdk::RGBA::new(part(color.r), part(color.g), part(color.b), 1.);
    let around = view.toplevel().and_then(|around| around.window());
    for window in [around, view.window()].into_iter().flatten() {
        // SAFETY: On GTK's thread. Both are there for as long as this runs, and GDK takes a copy of the color.
        unsafe {
            gdk::ffi::gdk_window_set_background_rgba(
                window.to_glib_none().0,
                color.to_glib_none().0,
            );
        }
    }
}

fn display() -> Option<(gdkx11::X11Display, *mut xlib::Display)> {
    use gtk::glib::translate::ToGlibPtr;
    let display = gdk::Display::default()?.downcast::<gdkx11::X11Display>();
    let display = display.ok()?;
    // SAFETY: The display is there, and its connection lives as long as it does.
    let wire = unsafe { gdkx11::ffi::gdk_x11_display_get_xdisplay(display.to_glib_none().0) };
    Some((display, wire))
}

type Handler = unsafe extern "C" fn(*mut xlib::Display, *mut xlib::XErrorEvent) -> c_int;
/// Who heard of errors before the client did: GDK, once it has begun.
static BEFORE: OnceLock<Option<Handler>> = OnceLock::new();
/// The kinds of requests that named a window that is gone.
static NOTED: Mutex<BTreeSet<u8>> = Mutex::new(BTreeSet::new());

/// From here on a request that comes too late for its window is noted, and the client goes on. Any other error stays
/// GDK's, which ends the program for it.
///
/// While GDK expects errors itself, between the push and the pop of a trap, it puts its own handler in this one's place.
pub(crate) fn outlive_gone_windows() {
    // SAFETY: `hear` keeps to what Xlib asks of a handler: it makes no request.
    BEFORE.get_or_init(|| unsafe { xlib::XSetErrorHandler(Some(hear)) });
}

unsafe extern "C" fn hear(wire: *mut xlib::Display, error: *mut xlib::XErrorEvent) -> c_int {
    // SAFETY: Xlib passes an error that is there as long as this runs.
    let (code, request, window) = unsafe {
        let error = &*error;
        (error.error_code, error.request_code, error.resourceid)
    };
    // For what draws into a window that is gone, it is a drawable that is.
    let gone = matches!(code, xlib::BadWindow | xlib::BadDrawable);
    #[cfg(feature = "testing")]
    let gone = gone && !testing::STRICT.load(std::sync::atomic::Ordering::Relaxed);
    if !gone {
        let before = BEFORE.get().copied().flatten();
        // SAFETY: The handler that Xlib had, with what Xlib passed.
        return before.map_or(0, |before| unsafe { before(wire, error) });
    }
    // Once for each kind. GDK lets some of its own come late on purpose, whenever a view goes, and they look the same.
    if NOTED.lock().is_ok_and(|mut noted| noted.insert(request)) {
        eprintln!("The X request {request} came too late for the window {window:#x}.");
    }
    0
}

#[cfg(feature = "testing")]
pub(crate) mod testing {
    use super::{NOTED, display};
    use std::{
        collections::BTreeSet,
        sync::atomic::{AtomicBool, Ordering},
    };
    use x11::xlib;

    pub(super) static STRICT: AtomicBool = AtomicBool::new(false);

    /// Whether GDK hears of windows that are gone as well, and ends the program for the first that it did not expect.
    pub fn end_for_gone_windows(ends: bool) {
        STRICT.store(ends, Ordering::Relaxed);
    }

    /// Asks something of a window that was just destroyed, and answers which kinds of requests were noted so far.
    pub fn ask_a_gone_window() -> BTreeSet<u8> {
        if let Some((_, wire)) = display() {
            // SAFETY: GDK's own connection, on its thread, and a window that nobody else knows.
            unsafe {
                let root = xlib::XDefaultRootWindow(wire);
                let gone = xlib::XCreateSimpleWindow(wire, root, 0, 0, 1, 1, 0, 0, 0);
                xlib::XDestroyWindow(wire, gone);
                xlib::XRaiseWindow(wire, gone);
                xlib::XSync(wire, xlib::False);
            }
        }
        NOTED.lock().map(|noted| noted.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::on_x11;
    use gpui::GraphicalEnvironment;

    fn found(wayland: Option<&str>, x11: Option<&str>) -> GraphicalEnvironment {
        GraphicalEnvironment {
            wayland_display: wayland.map(Into::into),
            x11_display: x11.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn windows_stand_on_x11_wherever_it_answers() {
        let both = || found(Some("wayland-0"), Some(":0"));
        assert_eq!(on_x11(both(), || true).wayland_display, None);
        assert_eq!(on_x11(both(), || true).x11_display, Some(":0".into()));
        assert_eq!(
            on_x11(both(), || false).wayland_display,
            Some("wayland-0".into())
        );
    }

    #[test]
    fn where_there_is_one_alone_nothing_is_asked() {
        for x11 in [None, Some("")] {
            let kept = on_x11(found(Some("wayland-0"), x11), || unreachable!());
            assert_eq!(kept.wayland_display, Some("wayland-0".into()));
        }
        let kept = on_x11(found(None, Some(":0")), || unreachable!());
        assert_eq!(kept.x11_display, Some(":0".into()));
    }
}
