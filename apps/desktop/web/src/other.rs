//! Windows and Linux: WebView2 and WebKitGTK through `wry`, as children of the window. They stand in front of
//! whatever GPUI draws, and a view goes with the element that shows it. On Windows the view leaves out what the client
//! draws over it (`windows.rs`). On Linux it is taken away for that time.
//!
//! On Linux the window has to be one of X11 or XWayland, which `linux::windowing` sees to. On Wayland alone no view can
//! be made, and the page says so.

use crate::{
    lock::{Lock, Verdict},
    page::NOTICES,
    told::{Fault, Plan, Said, Told},
};
use anyhow::{Context as _, Result};
use futures_channel::{mpsc::UnboundedSender, oneshot};
#[cfg(any(windows, target_os = "linux"))]
use gpui::Subscription;
use gpui::{
    AnyElement, App, AppContext, Entity, FocusHandle, Focusable, Hsla, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Rgba, Styled, Window, div,
};
use gpui_webview::{WebView, WebViewHandle};
use ows_client::api::ViewCookie;
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Mutex,
    time::UNIX_EPOCH,
};
use wry::{PermissionResponse, WebViewBuilder, cookie::Cookie, http::Request};

/// Whether the view stands in front of what GPUI draws, and leaves no room for it.
pub(crate) const COVERS: bool = cfg!(not(windows));
/// Whether a view ends with the window it is in.
pub(crate) const ENDS_WITH_WINDOW: bool = true;
/// Whether a page stays on the screen when loading it again fails. WebView2 puts a page about the failure in its place.
pub(crate) const STAYS: bool = cfg!(not(windows));

pub(crate) struct Native {
    view: Entity<WebView>,
    handle: Held,
    tell: UnboundedSender<Told>,
    #[cfg(windows)]
    _keys: [Subscription; 2],
    #[cfg(target_os = "linux")]
    _keys: Option<[Subscription; 2]>,
}

/// The view itself, and what holds as long as anybody here has it.
#[derive(Clone)]
struct Held {
    view: WebViewHandle,
    /// How often an element began to show it. The last one of them is where it is.
    shown: Rc<Cell<usize>>,
    #[cfg(windows)]
    room: Rc<crate::windows::Room>,
    #[cfg(target_os = "linux")]
    _leaves_in_time: Rc<crate::linux::LeavesInTime>,
}
impl Held {
    fn raw(&self) -> &wry::WebView {
        self.view.raw()
    }
}

impl Native {
    pub fn new(
        plan: Plan,
        tell: UnboundedSender<Told>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self> {
        #[cfg(windows)]
        let mut kept = {
            // WebView2 wants a folder even for a session that it keeps in memory.
            let folder = std::env::temp_dir().join(if plan.workspace.is_some() {
                "open-workspace-web"
            } else {
                "open-workspace-local"
            });
            wry::WebContext::new(Some(folder))
        };
        // The thin bars over the content that Windows 11 has itself, as the page and the client draw theirs.
        #[cfg(windows)]
        let builder = wry::WebViewBuilderExtWindows::with_scroll_bar_style(
            WebViewBuilder::new_with_web_context(&mut kept),
            wry::ScrollBarStyle::FluentOverlay,
        );
        // Unseen until it has its place: it would be black in the window's corner for a moment.
        #[cfg(not(windows))]
        let builder = WebViewBuilder::new().with_visible(false);
        let builder = builder
            .with_incognito(true)
            .with_devtools(cfg!(debug_assertions))
            .with_general_autofill_enabled(false)
            // A view is made before it is seen, and the person is somewhere else meanwhile. It is given the keyboard
            // when it stands there.
            .with_focused(false)
            .with_permission_handler(|_| PermissionResponse::Deny);
        // WebKitGTK asks only for what a person did. WebView2 asks for everything and says which it is, but not through
        // `wry`: `guard` hears it there.
        #[cfg(not(windows))]
        let builder = builder.with_new_window_req_handler({
            let (lock, tell) = (plan.lock.clone(), tell.clone());
            move |address, _| {
                opens(&lock, &tell, address);
                wry::NewWindowResponse::Deny
            }
        });
        let builder = saves(builder, &tell);
        let given_text = plan.script.is_none();
        let builder = match plan.script {
            Some(script) => builder
                .with_initialization_script_for_main_only(script.text, true)
                .with_initialization_script_for_main_only(NOTICES, true)
                .with_ipc_handler({
                    let (lock, tell) = (plan.lock.clone(), tell.clone());
                    move |message: Request<String>| {
                        // WebKitGTK gives the page's address for its frames as well: the word tells them apart.
                        if lock.is_home(&message.uri().to_string())
                            && let Some(said) = Said::parse(message.body(), &script.word)
                        {
                            let _ = tell.unbounded_send(Told::Said(said));
                        }
                    }
                }),
            // Without any script WebKitGTK would not answer the client either: see `guard`.
            None if cfg!(target_os = "linux") => builder,
            None => builder.with_javascript_disabled(),
        };
        #[cfg(windows)]
        let holds = crate::hold::Hold::new();
        let view = WebView::build(builder, window, cx)?;
        #[cfg(windows)]
        drop(holds);
        follow(&view, &tell)?;
        guard(&view, plan.lock, &tell, given_text)?;
        #[cfg(target_os = "linux")]
        crate::linux::outlive_gone_windows();
        #[cfg(windows)]
        crate::windows::hears_focus(&view, &tell)?;
        let handle = Held {
            view: view.handle(),
            shown: Rc::default(),
            #[cfg(windows)]
            room: crate::windows::Room::new(view.handle()),
            #[cfg(target_os = "linux")]
            _leaves_in_time: Rc::new(crate::linux::LeavesInTime::new(&view, window, cx)),
        };
        #[cfg(windows)]
        let _ = handle.raw().set_visible(false);
        let view = cx.new(|_| view);
        let native = Self {
            #[cfg(windows)]
            _keys: crate::windows::keyboard_follows(&view, window, cx),
            #[cfg(target_os = "linux")]
            _keys: crate::linux::keyboard_follows(&view, window, cx),
            view,
            handle,
            tell,
        };
        native.set_dark(plan.dark, cx);
        Ok(native)
    }

    /// Loads an address of the workspace. The session is in the view's cookie store before anything is asked for.
    pub fn load(&self, address: &str, cookie: Option<ViewCookie>) {
        let load = || -> Result<()> {
            if let Some(cookie) = cookie {
                let mut cookie = Cookie::parse(cookie.header())?.into_owned();
                let url = url::Url::parse(address)?;
                cookie.set_domain(url.host_str().context("no host")?.to_owned());
                self.handle.raw().set_cookie(&cookie)?;
            }
            Ok(self.handle.raw().load_url(address)?)
        };
        self.report(load());
    }
    /// The text's own policy is what lets its pictures come, or not.
    pub fn show(&self, html: &str, _pictures: bool) {
        self.report(self.handle.raw().load_html(html).map_err(Into::into));
    }
    fn report(&self, done: Result<()>) {
        if let Err(error) = done {
            let fault = Fault::Other(error.to_string());
            let _ = self.tell.unbounded_send(Told::Failed(fault));
        }
    }

    pub fn reload(&self) {
        let _ = self.handle.raw().reload();
    }
    pub fn back(&self) {
        let _ = self.handle.raw().go_back();
    }
    pub fn print(&self, _window: &mut Window) {
        let _ = self.handle.raw().print();
    }

    /// Runs a script of the client's, and answers what it says as text.
    pub fn run(&self, script: &str) -> oneshot::Receiver<Option<String>> {
        let (send, answer) = oneshot::channel();
        let send = Mutex::new(Some(send));
        let _ = self
            .handle
            .raw()
            .evaluate_script_with_callback(script, move |value| {
                if let Some(send) = send.lock().ok().and_then(|mut send| send.take()) {
                    let _ = send.send(text_of(&value));
                }
            });
        answer
    }

    #[cfg(all(feature = "testing", windows))]
    pub fn makes_way(&self) -> bool {
        self.handle.room.is_over_all()
    }

    /// Presses a place of the page as a person does. WebKitGTK takes a click of the client's script for one. WebView2
    /// takes it for the page's own doing, so there the mouse is moved through its protocol for developers' tools.
    #[cfg(feature = "testing")]
    pub fn press(&self, x: f64, y: f64) {
        #[cfg(target_os = "linux")]
        drop(self.run(&format!("document.elementFromPoint({x}, {y}).click()")));
        #[cfg(windows)]
        for kind in ["mousePressed", "mouseReleased"] {
            use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR};
            use wry::WebViewExtWindows;
            let mouse = serde_json::json!({ "type": kind, "x": x, "y": y, "button": "left", "clickCount": 1 });
            let method = CoTaskMemPWSTR::from("Input.dispatchMouseEvent");
            let mouse = CoTaskMemPWSTR::from(mouse.to_string().as_str());
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
            let view = self.handle.raw().webview();
            // SAFETY: On the thread of the view, with texts that outlive the call.
            let _ = unsafe {
                view.CallDevToolsProtocolMethod(
                    *method.as_ref().as_pcwstr(),
                    *mouse.as_ref().as_pcwstr(),
                    &done,
                )
            };
        }
    }

    /// Finds text in the page, on from what was found last, and answers whether it is there.
    pub fn find(&self, text: &str, backwards: bool) -> oneshot::Receiver<bool> {
        let (send, answer) = oneshot::channel();
        let send = Mutex::new(Some(send));
        let text = serde_json::Value::from(text);
        let _ = self.handle.raw().evaluate_script_with_callback(
            &format!("window.find({text}, false, {backwards}, true)"),
            move |found| {
                if let Some(send) = send.lock().ok().and_then(|mut send| send.take()) {
                    let _ = send.send(found == "true");
                }
            },
        );
        answer
    }

    pub fn zoom(&self, zoom: f64, cx: &App) {
        let _ = self.view.read(cx).set_zoom(zoom);
    }
    pub fn set_dark(&self, dark: bool, cx: &App) {
        let theme = if dark {
            wry::Theme::Dark
        } else {
            wry::Theme::Light
        };
        let _ = self.view.read(cx).set_theme(theme);
    }
    /// The color where the page has not drawn yet.
    pub fn set_background(&self, color: Hsla, _cx: &mut App) {
        let color: Rgba = color.into();
        #[cfg(target_os = "linux")]
        crate::linux::set_ground(self.handle.raw(), color);
        let Rgba { r, g, b, .. } = color;
        let [r, g, b] = [r, g, b].map(|part| (part * 255.).round() as u8);
        let _ = self.handle.raw().set_background_color((r, g, b, 255));
    }

    /// Takes the view into another window.
    #[cfg(windows)]
    pub fn attach(&mut self, window: &mut Window, cx: &mut App) -> Result<()> {
        self.handle.raw().set_visible(false)?;
        let own = crate::windows::window_handle(window)?;
        wry::WebViewExtWindows::reparent(self.handle.raw(), own)?;
        self._keys = crate::windows::keyboard_follows(&self.view, window, cx);
        Ok(())
    }
    /// GTK makes the view in a window, and it stays in that one.
    #[cfg(not(windows))]
    pub fn attach(&mut self, _window: &mut Window, _cx: &mut App) -> Result<()> {
        anyhow::bail!("this system's view stays in its window")
    }
    /// The client shows something else in the view's place, while the page goes on.
    pub fn set_behind(&self, _behind: bool) {
        #[cfg(windows)]
        self.handle.room.set_behind(_behind);
    }
    /// The page took the keyboard, by a press or otherwise.
    pub fn entered(&self, _window: &mut Window, _cx: &mut App) {
        #[cfg(windows)]
        crate::windows::enters(&self.view, &self.handle.room, _window, _cx);
    }

    pub fn element(&self, covered: bool) -> AnyElement {
        Drawn {
            view: self.view.clone(),
            handle: self.handle.clone(),
            covered,
        }
        .into_any_element()
    }
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.view.focus_handle(cx)
    }
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.view.focus_handle(cx), cx);
        #[cfg(target_os = "linux")]
        crate::linux::hand_over(self.view.read(cx), window);
        let _ = self.view.read(cx).focus();
    }

    /// Whether the page's files stay on the computer from one start to the next. A view has them in memory here, and the
    /// client's own door keeps them where there is one.
    pub fn begin(_: &str) -> bool {
        ows_client::gate::OFFERED
    }
    /// Each view keeps its session in memory for itself, and gives it up when it goes.
    pub fn forget() {}
}

// Keyboard editing stays with the browser. A choice in the client's menu
// reaches the same editor, with the focus restored by the menu.
fn edit(view: &wry::WebView, command: &'static str) {
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().execute_editing_command(command);
    }
    #[cfg(windows)]
    {
        use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR};
        use wry::WebViewExtWindows;
        let method = CoTaskMemPWSTR::from("Input.dispatchKeyEvent");
        let key = serde_json::json!({"type":"rawKeyDown", "commands":[command]});
        let key = CoTaskMemPWSTR::from(key.to_string().as_str());
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        // SAFETY: The call stays on the view's thread and both strings outlive it.
        let _ = unsafe {
            view.webview().CallDevToolsProtocolMethod(
                *method.as_ref().as_pcwstr(),
                *key.as_ref().as_pcwstr(),
                &done,
            )
        };
    }
}

/// Shows the view as long as it is drawn. A child of the window would otherwise stay where it was last put.
#[derive(IntoElement)]
struct Drawn {
    view: Entity<WebView>,
    handle: Held,
    covered: bool,
}
impl RenderOnce for Drawn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
        let run = |command| {
            let view = self.handle.view.clone();
            move || edit(view.raw(), command)
        };
        let [cut, copy, paste] = [run("Cut"), run("Copy"), run("Paste")];
        let [all, undo, redo] = [run("SelectAll"), run("Undo"), run("Redo")];
        let place = div()
            .size_full()
            .relative()
            .key_context("WebView")
            .on_action(move |_: &Cut, _, _| cut())
            .on_action(move |_: &Copy, _, _| copy())
            .on_action(move |_: &Paste, _, _| paste())
            .on_action(move |_: &SelectAll, _, _| all())
            .on_action(move |_: &Undo, _, _| undo())
            .on_action(move |_: &Redo, _, _| redo());
        // A Linux popup hides the native surface. Its commands still target the
        // editor's focus handle in the frame where a menu item is picked.
        if self.covered {
            return place.track_focus(&self.view.focus_handle(cx));
        }
        // The state of an element goes with the first frame that is drawn without it.
        let shows = |handle: Held| {
            let this = handle.shown.get() + 1;
            handle.shown.set(this);
            Hides(handle, this)
        };
        let shown = window.use_keyed_state("web-view-drawn", cx, |_, _| shows(self.handle.clone()));
        if shown.read(cx).1 != self.handle.shown.get() {
            // It was elsewhere meanwhile.
            shown.update(cx, |shown, _| *shown = shows(self.handle.clone()));
        }
        let place = place.child(self.view);
        #[cfg(windows)]
        let place = place.child(self.handle.room.looks());
        place
    }
}
struct Hides(Held, usize);
impl Drop for Hides {
    fn drop(&mut self) {
        // The view is shown in another place already, or in another window.
        if self.1 != self.0.shown.get() {
            return;
        }
        // X11 gives the keyboard back to the client's window by itself, once the view's is not seen any more.
        #[cfg(windows)]
        {
            let _ = self.0.raw().focus_parent();
            let _ = self.0.raw().set_visible(false);
        }
        #[cfg(target_os = "linux")]
        crate::linux::hide(self.0.raw(), &self.0.shown);
    }
}

/// Follows how a page gets on. `wry` tells when one ends, and not whether it came.
#[cfg(windows)]
fn follow(view: &WebView, tell: &UnboundedSender<Told>) -> Result<()> {
    use webview2_com::{
        ContentLoadingEventHandler, Microsoft::Web::WebView2::Win32::*,
        NavigationCompletedEventHandler, ProcessFailedEventHandler,
    };
    use wry::WebViewExtWindows;

    let failed = Rc::new(std::cell::Cell::new(false));
    let shows = ContentLoadingEventHandler::create({
        let (failed, tell) = (failed.clone(), tell.clone());
        Box::new(move |_, page| {
            let mut of_a_failure = Default::default();
            if let Some(page) = page {
                // SAFETY: WebView2 passes what it tells of, and writes the answer where it is told to.
                unsafe { page.IsErrorPage(&mut of_a_failure)? };
            }
            failed.set(of_a_failure.as_bool());
            if !failed.get() {
                let _ = tell.unbounded_send(Told::Shown);
            }
            Ok(())
        })
    });
    let ends = NavigationCompletedEventHandler::create({
        let tell = tell.clone();
        Box::new(move |_, page| {
            let mut why = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            if let Some(page) = page {
                // SAFETY: As above.
                unsafe { page.WebErrorStatus(&mut why)? };
            }
            let told = match why {
                // A file that is saved ends its load too, and leaves the page as it is.
                _ if !failed.take() => Told::Done,
                COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
                | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
                | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET
                | COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED
                | COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED
                | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
                | COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => Told::Failed(Fault::Offline),
                _ => Told::Failed(Fault::Other(format!("WebView2 says {}", why.0))),
            };
            let _ = tell.unbounded_send(told);
            Ok(())
        })
    });
    let dies = ProcessFailedEventHandler::create({
        let tell = tell.clone();
        Box::new(move |_, process| {
            let mut which = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(process) = process {
                // SAFETY: As above.
                unsafe { process.ProcessFailedKind(&mut which)? };
            }
            // WebView2 starts its other processes again by itself.
            if matches!(
                which,
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                    | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
            ) {
                let _ = tell.unbounded_send(Told::Failed(Fault::Ended));
            }
            Ok(())
        })
    });
    let view = view.webview();
    // The view keeps its handlers as long as it lives, so nobody asks for the tokens that take them back.
    let mut token = 0;
    // SAFETY: On the thread of the view, with handlers of the kind each takes.
    unsafe {
        view.add_ContentLoading(&shows, &mut token)?;
        view.add_NavigationCompleted(&ends, &mut token)?;
        view.add_ProcessFailed(&dies, &mut token)?;
    }
    Ok(())
}

/// Follows how a page gets on. `wry` tells when one ends, and not whether it came.
#[cfg(target_os = "linux")]
fn follow(view: &WebView, tell: &UnboundedSender<Told>) -> Result<()> {
    use webkit2gtk::{LoadEvent, NetworkError, PolicyError, WebViewExt};
    use wry::WebViewExtUnix;

    let view = view.webview();
    let told = tell.clone();
    view.connect_load_changed(move |_, event| {
        let _ = match event {
            LoadEvent::Committed => told.unbounded_send(Told::Shown),
            LoadEvent::Finished => told.unbounded_send(Told::Done),
            _ => return,
        };
    });
    // What answers true below keeps the engine from showing a page of its own about it.
    let told = tell.clone();
    view.connect_load_failed(move |_, _, _, error| {
        // Another load took its place, or the lock or a file it saves ended this one.
        let given_up = error.matches(NetworkError::Cancelled)
            || error.matches(PolicyError::FrameLoadInterruptedByPolicyChange);
        if !given_up {
            let _ = told.unbounded_send(Told::Failed(Fault::Offline));
        }
        true
    });
    let told = tell.clone();
    view.connect_load_failed_with_tls_errors(move |_, _, _, errors| {
        let why = format!("the certificate is refused: {errors:?}");
        let _ = told.unbounded_send(Told::Failed(Fault::Other(why)));
        true
    });
    let told = tell.clone();
    view.connect_web_process_terminated(move |_, _| {
        let _ = told.unbounded_send(Told::Failed(Fault::Ended));
    });
    Ok(())
}

/// Whether the view goes to an address, by the part of the lock that holds who asks. What it does not load itself is
/// opened where it belongs.
fn goes(
    lock: &Lock,
    holds: fn(&Lock, &str, bool) -> Verdict,
    address: String,
    asked: bool,
    tell: &UnboundedSender<Told>,
) -> bool {
    let verdict = holds(lock, &address, asked);
    #[cfg(feature = "testing")]
    crate::testing::note_asked(format!("{address}: {verdict:?}, by a person: {asked}"));
    match verdict {
        // The engine saves what it does not show.
        Verdict::Load | Verdict::Save => true,
        Verdict::Browser => {
            let _ = tell.unbounded_send(Told::Browser(address));
            false
        }
        Verdict::Refuse => false,
    }
}

/// Holds the page and its frames to what each may show. `wry` passes on the address alone, and not who asked for it.
#[cfg(windows)]
fn guard(view: &WebView, lock: Lock, tell: &UnboundedSender<Told>, given_text: bool) -> Result<()> {
    use webview2_com::{
        CoTaskMemPWSTR, NavigationStartingEventHandler, NewWindowRequestedEventHandler, take_pwstr,
    };
    use wry::WebViewExtWindows;

    let asks = |of_a_frame: bool| {
        let (lock, tell) = (lock.clone(), tell.clone());
        // Given text arrives as an address of its own.
        let first = std::cell::Cell::new(given_text && !of_a_frame);
        NavigationStartingEventHandler::create(Box::new(move |_, going| {
            let Some(going) = going else {
                return Ok(());
            };
            let mut address = CoTaskMemPWSTR::default().take();
            let mut asked = Default::default();
            // SAFETY: WebView2 passes what it asks about, and the text it hands over is given back by `take_pwstr`.
            let address = unsafe {
                going.Uri(&mut address)?;
                going.IsUserInitiated(&mut asked)?;
                take_pwstr(address)
            };
            if first.take() {
                return Ok(());
            }
            let holds = if of_a_frame { Lock::frame } else { Lock::view };
            if !goes(&lock, holds, address, asked.as_bool(), &tell) {
                // SAFETY: As above.
                unsafe { going.SetCancel(true)? };
            }
            Ok(())
        }))
    };
    let wants_window = NewWindowRequestedEventHandler::create(Box::new({
        let (lock, tell) = (lock.clone(), tell.clone());
        move |_, wanted| {
            let Some(wanted) = wanted else {
                return Ok(());
            };
            let mut address = CoTaskMemPWSTR::default().take();
            let mut asked = Default::default();
            // SAFETY: As above.
            let address = unsafe {
                wanted.SetHandled(true)?;
                wanted.Uri(&mut address)?;
                wanted.IsUserInitiated(&mut asked)?;
                take_pwstr(address)
            };
            let asked = asked.as_bool();
            #[cfg(feature = "testing")]
            crate::testing::note_asked(format!("{address}: a window, by a person: {asked}"));
            if asked {
                opens(&lock, &tell, address);
            }
            Ok(())
        }
    }));
    let view = view.webview();
    let mut token = 0;
    // SAFETY: On the thread of the view, with handlers of the kind it takes, which it keeps as long as it lives.
    unsafe {
        view.add_NavigationStarting(&asks(false), &mut token)?;
        view.add_FrameNavigationStarting(&asks(true), &mut token)?;
        view.add_NewWindowRequested(&wants_window, &mut token)?;
    }
    Ok(())
}

/// WebKitGTK asks for the frames of a page as it does for the page, and does not say which it is. `wry` passes on the
/// address alone.
#[cfg(target_os = "linux")]
fn guard(view: &WebView, lock: Lock, tell: &UnboundedSender<Told>, given_text: bool) -> Result<()> {
    use webkit2gtk::{
        NavigationPolicyDecision, NavigationPolicyDecisionExt, PolicyDecisionExt,
        PolicyDecisionType, SettingsExt, URIRequestExt, WebViewExt, glib::object::Cast,
    };
    use wry::WebViewExtUnix;

    let (view, tell) = (view.webview(), tell.clone());
    // Given text runs no script. With scripts off the client could not ask it how high it is, so WebKitGTK takes the
    // text's own out as it reads it.
    if let Some(settings) = WebViewExt::settings(&view)
        && given_text
    {
        settings.set_enable_javascript_markup(false);
    }
    view.connect_decide_policy(move |_, decision, kind| {
        if kind != PolicyDecisionType::NavigationAction {
            return false;
        }
        let action = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(NavigationPolicyDecisionExt::navigation_action);
        let Some(action) = action else {
            return false;
        };
        let asked = action.is_user_gesture();
        let address = action.request().and_then(|request| request.uri());
        let address = address
            .map(|address| address.to_string())
            .unwrap_or_default();
        if goes(&lock, Lock::view_or_frame, address, asked, &tell) {
            decision.use_();
        } else {
            decision.ignore();
        }
        true
    });
    Ok(())
}

/// What a person wants a window for, from the page: a place of the workspace is the client's to open, the rest is the
/// browser's.
fn opens(lock: &Lock, tell: &UnboundedSender<Told>, address: String) {
    let told = if lock.is_home(&address) {
        Told::Window(address)
    } else if lock.view(&address, true) == Verdict::Browser {
        Told::Browser(address)
    } else {
        return;
    };
    let _ = tell.unbounded_send(told);
}

/// A file on its way to the disk.
struct Saving {
    address: String,
    name: String,
    partial: PathBuf,
}

/// Saves what the page downloads. The engine wants to know at once where to, so the file is written beside its
/// suggested place under another name, and goes where the person says once it is whole.
fn saves<'a>(builder: WebViewBuilder<'a>, tell: &UnboundedSender<Told>) -> WebViewBuilder<'a> {
    let saving = Rc::new(RefCell::new(Vec::<Saving>::new()));
    let (starts, tell) = (saving.clone(), tell.clone());
    builder
        .with_download_started_handler(move |address, path| {
            let name = path.file_name().unwrap_or_default();
            let name = name.to_string_lossy().into_owned();
            let nanos = UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
            path.set_file_name(format!(".{name}.{nanos}.part"));
            starts.borrow_mut().push(Saving {
                address,
                name,
                partial: path.clone(),
            });
            true
        })
        .with_download_completed_handler(move |address, _, whole| {
            let mut saving = saving.borrow_mut();
            let Some(at) = saving.iter().position(|one| one.address == address) else {
                return;
            };
            let Saving { name, partial, .. } = saving.remove(at);
            if !whole {
                let _ = std::fs::remove_file(&partial);
                let _ = tell.unbounded_send(Told::NotSaved(name));
                return;
            }
            let told = tell.clone();
            let reply = Box::new({
                let name = name.clone();
                move |to: Option<PathBuf>| {
                    let Some(to) = to else {
                        let _ = std::fs::remove_file(&partial);
                        return;
                    };
                    let _ = told.unbounded_send(match move_file(&partial, &to) {
                        Ok(()) => Told::Saved(to),
                        Err(_) => Told::NotSaved(name),
                    });
                }
            });
            let _ = tell.unbounded_send(Told::Save { name, reply });
        })
}

/// Moves a file, also from one disk to another.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let copied = std::fs::copy(from, to);
    std::fs::remove_file(from)?;
    copied.map(|_| ())
}

/// The answer of a script, which arrives as JSON, as text.
fn text_of(json: &str) -> Option<String> {
    match serde_json::from_str(json).ok()? {
        serde_json::Value::String(text) => Some(text),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}
