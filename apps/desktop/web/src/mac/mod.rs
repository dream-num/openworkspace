//! macOS: a `WKWebView` that GPUI composites beneath its own drawing, so that menus, dialogs and notices stand over the
//! live page.

mod delegate;
mod edit;
mod kept;
mod panel;
#[cfg(feature = "testing")]
pub(crate) mod stage;
#[cfg(feature = "testing")]
pub(crate) mod testing;

use crate::{
    page::NOTICES,
    told::{Fault, Plan, Told},
};
use anyhow::{Context as _, Result};
use block2::RcBlock;
use delegate::Delegate;
pub(crate) use edit::keys;
use futures_channel::{mpsc::UnboundedSender, oneshot};
use gpui::{AnyElement, App, FocusHandle, Focusable, Hsla, IntoElement, NativeView, Window};
use objc2::{
    MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject, runtime::ProtocolObject,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSColor,
};
use objc2_foundation::{
    NSDictionary, NSError, NSHTTPCookie, NSNumber, NSPoint, NSRect, NSSize, NSString, NSURL,
    NSURLRequest,
};
use objc2_web_kit::{
    WKContentRuleList, WKContentRuleListStore, WKContentWorld, WKFindConfiguration, WKFindResult,
    WKInactiveSchedulingPolicy, WKUserContentController, WKUserScript, WKUserScriptInjectionTime,
    WKWebView, WKWebViewConfiguration, WKWebsiteDataStore,
};
use ows_client::api::ViewCookie;
use std::{cell::RefCell, ptr::NonNull, rc::Rc};

/// Whether the view stands in front of what GPUI draws. Here it does not.
pub(crate) const COVERS: bool = false;
/// Whether a view ends with the window it is in.
pub(crate) const ENDS_WITH_WINDOW: bool = false;
/// Whether a page stays on the screen when loading it again fails.
pub(crate) const STAYS: bool = true;

pub(crate) struct Native {
    view: Retained<WKWebView>,
    /// None only on its way from one window to another.
    element: Option<NativeView>,
    // The view holds its delegate weakly.
    delegate: Retained<Delegate>,
    store: Retained<WKWebsiteDataStore>,
    tell: UnboundedSender<Told>,
}

impl Native {
    pub fn new(
        plan: Plan,
        tell: UnboundedSender<Told>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self> {
        let main = MainThreadMarker::new().context("a web view needs the main thread")?;
        let word = plan.script.as_ref().map(|script| script.word.clone());
        let delegate = Delegate::new(plan.lock, word, tell.clone(), main);
        // SAFETY: WebKit's own objects, made and set up on the main thread with values of the documented kinds.
        let (view, store) = unsafe {
            let store = match &plan.workspace {
                Some(address) => kept::store(address, main),
                // Given text and local previews share no cookies or storage with the workspace.
                None => WKWebsiteDataStore::nonPersistentDataStore(main),
            };
            let configuration = WKWebViewConfiguration::new(main);
            configuration.setWebsiteDataStore(&store);
            configuration.setApplicationNameForUserAgent(Some(&NSString::from_str(&agent())));
            let preferences = configuration.preferences();
            preferences.setJavaScriptCanOpenWindowsAutomatically(false);
            preferences.setElementFullscreenEnabled(plan.script.is_some());
            // An editor whose tab is not in front still saves and still hears of changes.
            if objc2::available!(macos = 14.0) {
                preferences.setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::None);
            }
            configuration
                .defaultWebpagePreferences()
                .setAllowsContentJavaScript(plan.script.is_some());
            let controller = WKUserContentController::new(main);
            if let Some(script) = &plan.script {
                let world = world(main);
                controller.addScriptMessageHandler_contentWorld_name(
                    ProtocolObject::from_ref(&*delegate),
                    &world,
                    &NSString::from_str("client"),
                );
                controller.addUserScript(
                    &WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                        WKUserScript::alloc(main),
                        &NSString::from_str(&script.text),
                        WKUserScriptInjectionTime::AtDocumentStart,
                        true,
                        &world,
                    ),
                );
                controller.addUserScript(
                    &WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                        WKUserScript::alloc(main),
                        &NSString::from_str(NOTICES),
                        WKUserScriptInjectionTime::AtDocumentStart,
                        true,
                    ),
                );
                #[cfg(feature = "testing")]
                testing::draw_without_display(&controller, main);
            }
            configuration.setUserContentController(&controller);
            let view = WKWebView::initWithFrame_configuration(
                WKWebView::alloc(main),
                NSRect::new(NSPoint::new(0., 0.), NSSize::new(800., 600.)),
                &configuration,
            );
            #[cfg(feature = "testing")]
            testing::pretend_seen(&view);
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            view.setUIDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            #[cfg(debug_assertions)]
            if objc2::available!(macos = 13.3) {
                view.setInspectable(true);
            }
            (view, store)
        };
        // SAFETY: The view is a live `NSView` that is in no window yet, and this is the main thread.
        let element = unsafe { NativeView::new(NonNull::from(&*view).cast(), window, cx)? };
        let native = Self {
            view,
            element: Some(element),
            delegate,
            store,
            tell,
        };
        native.set_dark(plan.dark, cx);
        Ok(native)
    }

    /// Takes the view into another window, as it is.
    pub fn attach(&mut self, window: &mut Window, cx: &mut App) -> Result<()> {
        // It leaves the one where it was with its last handle.
        self.element = None;
        // SAFETY: The view is a live `NSView` that is in no window any more, and only the main thread has views.
        let element = unsafe { NativeView::new(NonNull::from(&*self.view).cast(), window, cx)? };
        self.element = Some(element);
        Ok(())
    }
    /// What the client shows in the view's place stands over it here, and GPUI hears of every press.
    pub fn set_behind(&self, _behind: bool) {}
    pub fn entered(&self, _window: &mut Window, _cx: &mut App) {}

    /// Loads an address of the workspace. The session is in the view's cookie store before anything is asked for, and
    /// nothing of an earlier one is.
    pub fn load(&self, address: &str, cookie: Option<ViewCookie>) {
        let Some(url) = NSURL::URLWithString(&NSString::from_str(address)) else {
            let fault = Fault::Other(format!("{address} is no address"));
            let _ = self.tell.unbounded_send(Told::Failed(fault));
            return;
        };
        let view = self.view.clone();
        let request = NSURLRequest::requestWithURL(&url);
        let load = move || {
            // SAFETY: WebKit calls back on the main thread, where the view lives.
            unsafe { view.loadRequest(&request) };
        };
        let Some(cookie) = cookie else {
            return kept::when_clean(load);
        };
        let fields = NSDictionary::from_retained_objects(
            &[&*NSString::from_str("Set-Cookie")],
            &[NSString::from_str(cookie.header())],
        );
        let cookies = NSHTTPCookie::cookiesWithResponseHeaderFields_forURL(&fields, &url);
        let done = RcBlock::new(load);
        let store = self.store.clone();
        kept::when_clean(move || {
            // SAFETY: Called on the main thread with cookies Foundation made.
            unsafe {
                let jar = store.httpCookieStore();
                match cookies.firstObject() {
                    Some(cookie) => jar.setCookie_completionHandler(&cookie, Some(&done)),
                    None => done.call(()),
                }
            }
        });
    }

    /// Shows given text, once the rules that keep it from the network are there. Without them it is not shown.
    pub fn show(&self, html: &str, pictures: bool) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let (name, rules) = if pictures {
            ("ows-text-pictures", PICTURES_ONLY)
        } else {
            ("ows-text", NOTHING)
        };
        let (view, html, tell) = (
            self.view.clone(),
            NSString::from_str(html),
            self.tell.clone(),
        );
        let ready = RcBlock::new(move |rules: *mut WKContentRuleList, error: *mut NSError| {
            // SAFETY: WebKit passes the compiled rules or an error, on the main thread.
            unsafe {
                let Some(rules) = rules.as_ref() else {
                    let why = error
                        .as_ref()
                        .map(|error| error.localizedDescription().to_string());
                    let fault = Fault::Other(why.unwrap_or_default());
                    let _ = tell.unbounded_send(Told::Failed(fault));
                    return;
                };
                let controller = view.configuration().userContentController();
                controller.removeAllContentRuleLists();
                controller.addContentRuleList(rules);
                view.loadHTMLString_baseURL(&html, None);
            }
        });
        // SAFETY: Called on the main thread with strings, and a block of the documented form.
        unsafe {
            let Some(store) = WKContentRuleListStore::defaultStore(main) else {
                let fault = Fault::Other("no store for rules".into());
                let _ = self.tell.unbounded_send(Told::Failed(fault));
                return;
            };
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str(name)),
                Some(&NSString::from_str(rules)),
                Some(&ready),
            );
        }
    }

    pub fn reload(&self) {
        // SAFETY: On the main thread, as is everything below that calls the view.
        unsafe { self.view.reload() };
    }
    pub fn back(&self) {
        unsafe { self.view.goBack() };
    }

    /// Runs a script of the client's in its own world, and answers what it says as text.
    pub fn run(&self, script: &str) -> oneshot::Receiver<Option<String>> {
        let (send, answer) = oneshot::channel();
        let Some(main) = MainThreadMarker::new() else {
            return answer;
        };
        let send = once(send);
        let done = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            // SAFETY: WebKit passes a live value or null.
            let value = unsafe { value.as_ref() };
            let text = value.and_then(|value| {
                let text = value.downcast_ref::<NSString>().map(NSString::to_string);
                text.or_else(|| {
                    let number = value.downcast_ref::<NSNumber>()?;
                    Some(number.stringValue().to_string())
                })
            });
            send(text);
        });
        unsafe {
            self.view
                .evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                    &NSString::from_str(script),
                    None,
                    &world(main),
                    Some(&done),
                );
        }
        answer
    }

    /// Finds text in the page, on from what was found last, and answers whether it is there.
    pub fn find(&self, text: &str, backwards: bool) -> oneshot::Receiver<bool> {
        let (send, answer) = oneshot::channel();
        let Some(main) = MainThreadMarker::new() else {
            return answer;
        };
        let send = once(send);
        let done = RcBlock::new(move |found: NonNull<WKFindResult>| {
            send(unsafe { found.as_ref().matchFound() });
        });
        unsafe {
            let how = WKFindConfiguration::new(main);
            how.setBackwards(backwards);
            self.view.findString_withConfiguration_completionHandler(
                &NSString::from_str(text),
                Some(&how),
                &done,
            );
        }
        answer
    }

    pub fn zoom(&self, zoom: f64, _cx: &App) {
        unsafe { self.view.setPageZoom(zoom) };
    }
    pub fn print(&self, _window: &mut Window) {
        self.delegate
            .print(&self.view, &panel::page_operation(&self.view));
    }

    /// What `prefers-color-scheme` says to the page.
    pub fn set_dark(&self, dark: bool, _cx: &App) {
        // SAFETY: The names are constants of AppKit.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        self.view
            .setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    }
    /// The color where the page has not drawn yet.
    pub fn set_background(&self, color: Hsla, cx: &mut App) {
        if let Some(element) = &self.element {
            element.set_background(color, cx);
        }
        let gpui::Rgba { r, g, b, .. } = color.into();
        let [r, g, b] = [r, g, b].map(f64::from);
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.);
        unsafe { self.view.setUnderPageBackgroundColor(Some(&color)) };
    }

    pub fn element(&self) -> AnyElement {
        edit::editable(self).into_any_element()
    }
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        let element = self.element.as_ref();
        element.expect("the view is in a window").focus_handle(cx)
    }
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle(cx), cx);
    }

    /// The client shows the workspace at this address. Answers whether its page's files stay on the computer.
    pub fn begin(address: &str) -> bool {
        kept::begin(address);
        kept::keeps()
    }
    /// Gives up the session: its cookie, and all the pages kept with it. Views that are still open lose it too.
    pub fn forget() {
        if let Some(main) = MainThreadMarker::new() {
            kept::forget(main);
        }
    }
}

/// Where the client's scripts run: the page's own see neither them nor the channel they speak through.
fn world(main: MainThreadMarker) -> Retained<WKContentWorld> {
    unsafe { WKContentWorld::worldWithName(&NSString::from_str("open-workspace"), main) }
}

/// The page tells browsers apart by these names; the last one is the client's.
fn agent() -> String {
    format!("Version/18.0 Safari/605.1.15 {}", ows_client::AGENT)
}

/// A block may be called more than once as far as its type says, and a channel sends once.
fn once<T: 'static>(send: oneshot::Sender<T>) -> Rc<dyn Fn(T)> {
    let send = RefCell::new(Some(send));
    Rc::new(move |value| {
        if let Some(send) = send.take() {
            let _ = send.send(value);
        }
    })
}

/// The rules for given text, as WebKit reads them: nothing is fetched, or pictures alone.
const NOTHING: &str = r#"[{"trigger":{"url-filter":".*"},"action":{"type":"block"}}]"#;
const PICTURES_ONLY: &str = r#"[
  {"trigger":{"url-filter":".*"},"action":{"type":"block"}},
  {"trigger":{"url-filter":"^https?://","resource-type":["image"]},"action":{"type":"ignore-previous-rules"}},
  {"trigger":{"url-filter":"^https?://"},"action":{"type":"block-cookies"}}
]"#;
