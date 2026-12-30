//! Pictures of the pages in a window, and keys and clicks for it, without the screen, the keyboard or the focus of
//! whoever is at the computer: every event is made in this process and given to this window alone.

use block2::{Block, RcBlock};
use futures_channel::oneshot;
use gpui::{Bounds, Pixels, point, px, size};
use objc2::{
    MainThreadOnly, class, ffi, msg_send,
    rc::{Retained, Weak},
    runtime::*,
    sel,
};
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSImage, NSPasteboard, NSPasteboardNameGeneral,
    NSPasteboardTypeString, NSPrintOperation, NSPrintSaveJob, NSView, NSWindow,
};
use objc2_foundation::{
    MainThreadMarker, NSDefaultRunLoopMode, NSDictionary, NSError, NSNotFound,
    NSNotificationCenter, NSPoint, NSProcessInfo, NSRange, NSRect, NSString, NSURL,
};
use objc2_web_kit::{
    WKContentWorld, WKUserContentController, WKUserScript, WKUserScriptInjectionTime, WKWebView,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;

pub(crate) type Page = Retained<WKWebView>;

/// The window as AppKit has it.
#[derive(Clone)]
pub(crate) struct Screen(Retained<NSWindow>);

impl Screen {
    pub fn of(window: &gpui::Window) -> Self {
        let handle = HasWindowHandle::window_handle(window).expect("the window has a handle");
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            panic!("the window is not AppKit's");
        };
        // SAFETY: The handle names the window's live view, and this is the main thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        Self(view.window().expect("the view is in a window"))
    }

    /// Makes the window believe that it is the one in front, without a word to the system. A click then counts at
    /// once, where AppKit would take the first one for a wish to bring the window forward. The one that was in front
    /// before hears that it is not any more.
    pub fn pretend_active(&self) {
        extern "C-unwind" fn yes(_: &AnyObject, _: Sel) -> Bool {
            Bool::YES
        }
        extern "C-unwind" fn is_front(window: &AnyObject, _: Sel) -> Bool {
            let front = FRONT.with_borrow(|front| front.load());
            front
                .is_some_and(|front| std::ptr::eq(Retained::as_ptr(&front).cast(), window))
                .into()
        }
        // The input method of whoever is at the computer would take the letters. They go on as if it had not wanted them.
        extern "C-unwind" fn not_wanted(
            _: &AnyObject,
            _: Sel,
            _: *mut AnyObject,
            done: &Block<dyn Fn(Bool)>,
        ) {
            done.call((Bool::NO,));
        }
        // The client's own fields ask in one go, and are given the letters as the plain keyboard does.
        extern "C-unwind" fn writes(input: &AnyObject, _: Sel, event: &NSEvent) -> Bool {
            if event.r#type() != NSEventType::KeyDown {
                return Bool::NO;
            }
            let letters = event.characters().unwrap_or_default();
            let plain =
                |letter: char| !letter.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&letter);
            let text = letters.to_string();
            let command = event
                .modifierFlags()
                .contains(NSEventModifierFlags::Command);
            if text.is_empty() || command || !text.chars().all(plain) {
                return Bool::NO;
            }
            let nowhere = NSRange::new(NSNotFound as usize, 0);
            // SAFETY: Whom an input context writes for takes text this way.
            unsafe {
                let field: Option<Retained<AnyObject>> = msg_send![input, client];
                let Some(field) = field else { return Bool::NO };
                let () = msg_send![&field, insertText: &*letters, replacementRange: nowhere];
            }
            Bool::YES
        }
        let before = FRONT.with_borrow(|front| front.load());
        if before.as_ref() == Some(&self.0) {
            return;
        }
        FRONT.set(Weak::from_retained(&self.0));
        extern "C-unwind" fn yes_to(_: &AnyObject, _: Sel, _: *mut AnyObject) -> Bool {
            Bool::YES
        }
        let main = MainThreadMarker::new().expect("the main thread");
        let application = NSApplication::sharedApplication(main);
        let gpui = self.0.contentView().map(|view| view.subviews());
        // SAFETY: Each stands in for a method that takes and answers the same. The classes are changed in this process.
        unsafe {
            let yes: Imp = std::mem::transmute(yes as extern "C-unwind" fn(_, _) -> _);
            let is_front: Imp = std::mem::transmute(is_front as extern "C-unwind" fn(_, _) -> _);
            let yes_to: Imp = std::mem::transmute(yes_to as extern "C-unwind" fn(_, _, _) -> _);
            let answer = |class: &AnyClass, name: Sel, answer: Imp, kind: &std::ffi::CStr| {
                ffi::class_replaceMethod(
                    std::ptr::from_ref(class).cast_mut(),
                    name,
                    answer,
                    kind.as_ptr(),
                );
            };
            answer(
                AnyObject::class(&self.0),
                sel!(isKeyWindow),
                is_front,
                c"B@:",
            );
            answer(AnyObject::class(&application), sel!(isActive), yes, c"B@:");
            let not_wanted: Imp =
                std::mem::transmute(not_wanted as extern "C-unwind" fn(_, _, _, _) -> _);
            let writes: Imp = std::mem::transmute(writes as extern "C-unwind" fn(_, _, _) -> _);
            let input = class!(NSTextInputContext);
            let by_method = sel!(handleEventByInputMethod:completionHandler:);
            answer(input, by_method, not_wanted, c"v@:@@?");
            answer(input, sel!(handleEvent:), writes, c"B@:@");
            let first = sel!(acceptsFirstMouse:);
            answer(class!(WKWebView), first, yes_to, c"B@:@");
            for view in gpui.iter().flatten() {
                if view.class().instance_method(first).is_some() {
                    answer(view.class(), first, yes_to, c"B@:@");
                }
            }
        }
        if let Some(before) = before {
            Self(before).tell("NSWindowDidResignKeyNotification");
        }
        self.tell("NSWindowDidBecomeKeyNotification");
    }
    fn tell(&self, name: &str) {
        // SAFETY: The window is what these notifications are about.
        unsafe {
            NSNotificationCenter::defaultCenter()
                .postNotificationName_object(&NSString::from_str(name), Some(&self.0));
        }
    }

    /// Puts the window among those that are shown, behind all of them and wholly clear: it is there for AppKit, and
    /// neither the eye nor the mouse of whoever is at the computer meets it.
    pub fn show_out_of_sight(&self) {
        self.0.setAlphaValue(0.);
        self.0.setIgnoresMouseEvents(true);
        self.0.setHasShadow(false);
        self.0.orderBack(None);
    }

    /// Takes the window from the screen, as minimizing it does, or brings it back to its place behind all others. For
    /// its pages it is the same as a window that is wholly covered, on another space or behind the lock.
    pub fn set_away(&self, away: bool) {
        if away {
            self.0.orderOut(None);
        } else {
            self.0.orderBack(None);
        }
    }

    /// Has the window drawn now, the way AppKit asks for it. A display that sleeps has no beat to draw to.
    pub fn draw(&self) {
        let content = self.0.contentView().expect("a window has a content view");
        let draws = sel!(displayLayer:);
        let views = content.subviews().to_vec();
        for view in [content].into_iter().chain(views) {
            if view.class().instance_method(draws).is_some() {
                // SAFETY: GPUI's view answers to it, and does not look at the layer it is given.
                let () =
                    unsafe { msg_send![&view, displayLayer: std::ptr::null_mut::<AnyObject>()] };
            }
        }
    }

    /// The pages that are to be seen, each with its place.
    pub fn pages(&self) -> Vec<(Page, Bounds<Pixels>)> {
        fn seek(view: &NSView, found: &mut Vec<Page>) {
            for view in view.subviews() {
                if view.isHidden() {
                    continue;
                }
                match view.downcast::<WKWebView>() {
                    Ok(page) => found.push(page),
                    Err(view) => seek(&view, found),
                }
            }
        }
        let content = self.0.contentView().expect("a window has a content view");
        let mut found = vec![];
        seek(&content, &mut found);
        let height = content.frame().size.height;
        found
            .into_iter()
            .map(|page| {
                let NSRect {
                    origin,
                    size: large,
                } = page.convertRect_toView(page.bounds(), Some(&content));
                let top = height - origin.y - large.height;
                let bounds = Bounds::new(
                    point(px(origin.x as f32), px(top as f32)),
                    size(px(large.width as f32), px(large.height as f32)),
                );
                (page, bounds)
            })
            .collect()
    }

    pub fn move_mouse(&self, x: f64, y: f64) {
        self.mouse(NSEventType::MouseMoved, x, y);
    }
    /// The same for the client's own surface. AppKit tells it of every move over the window, whoever has the keyboard,
    /// where a move that is made here would only reach who has it.
    pub fn move_over_client(&self, x: f64, y: f64) {
        let event = self.mouse_event(NSEventType::MouseMoved, x, y, 1);
        let content = self.0.contentView();
        for view in content.iter().flat_map(|view| view.subviews()) {
            if !view.isKindOfClass(class!(WKWebView)) {
                // SAFETY: Every view answers it.
                let _: () = unsafe { msg_send![&view, mouseMoved: &*event] };
            }
        }
    }
    /// `count` is 2 for the second press of a double click. A press brings the window to the front.
    pub fn click(&self, x: f64, y: f64, count: isize) {
        self.pretend_active();
        for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
            self.post(&self.mouse_event(kind, x, y, count));
        }
    }
    /// One part of a drag: the press, the way, and the end of it.
    pub fn press(&self, x: f64, y: f64) {
        self.pretend_active();
        self.mouse(NSEventType::LeftMouseDown, x, y);
    }
    pub fn drag(&self, x: f64, y: f64) {
        self.mouse(NSEventType::LeftMouseDragged, x, y);
    }
    pub fn release(&self, x: f64, y: f64) {
        self.mouse(NSEventType::LeftMouseUp, x, y);
    }
    /// Presses the button that closes the window.
    pub fn press_close(&self) {
        self.0.performClose(None);
    }
    fn mouse(&self, kind: NSEventType, x: f64, y: f64) {
        self.post(&self.mouse_event(kind, x, y, 1));
    }
    fn mouse_event(&self, kind: NSEventType, x: f64, y: f64, count: isize) -> Retained<NSEvent> {
        let height = self
            .0
            .contentView()
            .map_or(0., |view| view.frame().size.height);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            NSPoint::new(x, height - y),
            NSEventModifierFlags::empty(),
            NSProcessInfo::processInfo().systemUptime(),
            self.0.windowNumber(),
            None,
            0,
            count,
            1.,
        );
        event.expect("an event")
    }

    /// Lets an event through this process's own queue, as the application takes one of the system's: only then is it
    /// the current event for whoever asks.
    fn post(&self, event: &NSEvent) {
        let main = MainThreadMarker::new().expect("the main thread");
        let application = NSApplication::sharedApplication(main);
        application.postEvent_atStart(event, true);
        // SAFETY: The mode is a constant of Foundation.
        let next = unsafe {
            application.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::from_type(event.r#type()),
                None,
                NSDefaultRunLoopMode,
                true,
            )
        };
        if let Some(event) = next {
            application.sendEvent(&event);
        }
    }

    /// A key with its letters, for the window in front.
    pub fn key(&self, letters: &str, code: u16, command: bool) {
        self.pretend_active();
        let flags = if command {
            NSEventModifierFlags::Command
        } else {
            NSEventModifierFlags::empty()
        };
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let letters = NSString::from_str(letters);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::new(0., 0.),
                flags,
                NSProcessInfo::processInfo().systemUptime(),
                self.0.windowNumber(),
                None,
                &letters,
                &letters,
                false,
                code,
            )
            .expect("an event");
            if command {
                self.post(&event);
            } else {
                self.0.sendEvent(&event);
            }
        }
    }

    /// Whether the keyboard goes to a page.
    pub fn keyboard_is_in(&self, page: &Page) -> bool {
        let first = self.0.firstResponder();
        // SAFETY: `isDescendantOf:` is asked of views alone.
        first.is_some_and(|first| unsafe {
            let is_view: bool = msg_send![&first, isKindOfClass: class!(NSView)];
            is_view && msg_send![&first, isDescendantOf: &**page]
        })
    }
}

thread_local! {
    /// The window that a walk has in front.
    static FRONT: RefCell<Weak<NSWindow>> = RefCell::new(Weak::default());
    static CLIPBOARD: Retained<NSPasteboard> = NSPasteboard::pasteboardWithUniqueName();
}

/// Gives this process a clipboard of its own, so that a test neither reads nor replaces what a person copied. It is
/// called before GPUI starts, which keeps the clipboard it finds then. It ends the process where it does not work.
pub(crate) fn use_own_clipboard() {
    extern "C-unwind" fn own(_: &AnyClass, _: Sel) -> *mut NSPasteboard {
        CLIPBOARD.with(|own| Retained::as_ptr(own).cast_mut())
    }
    extern "C-unwind" fn named(this: &AnyClass, it: Sel, name: &NSString) -> *mut NSPasteboard {
        // SAFETY: The name is a constant of AppKit.
        if name.isEqualToString(unsafe { NSPasteboardNameGeneral }) {
            return own(this, it);
        }
        // SAFETY: The class method of AppKit, under the name it was moved to.
        unsafe { msg_send![this, ows_pasteboardWithName: name] }
    }
    // Made while the system's own methods are still in place.
    let mine = CLIPBOARD.with(|own| own.name());
    // SAFETY: Both answer a pasteboard as the methods they stand in for do, in this process alone.
    unsafe {
        let class = class!(NSPasteboard);
        let meta = std::ptr::from_ref(class.metaclass()).cast_mut();
        let names = sel!(pasteboardWithName:);
        let own: Imp = std::mem::transmute(own as extern "C-unwind" fn(_, _) -> _);
        let named: Imp = std::mem::transmute(named as extern "C-unwind" fn(_, _, _) -> _);
        let kept = class.class_method(names).map(Method::implementation);
        let kept = kept.expect("AppKit finds a pasteboard by its name");
        ffi::class_addMethod(meta, sel!(ows_pasteboardWithName:), kept, c"@@:@".as_ptr());
        ffi::class_replaceMethod(meta, names, named, c"@@:@".as_ptr());
        ffi::class_replaceMethod(meta, sel!(generalPasteboard), own, c"@@:".as_ptr());
        let general = NSPasteboard::pasteboardWithName(NSPasteboardNameGeneral);
        assert!(
            general.name() == mine,
            "a test would use the person's clipboard"
        );
        assert!(
            NSPasteboard::generalPasteboard().name() == mine,
            "a test would use the person's clipboard"
        );
    }
}

/// Keeps the test from opening the person's browser and Finder: an address is noted instead.
pub(crate) fn keep_to_itself() {
    extern "C-unwind" fn opens(_: &AnyObject, _: Sel, url: *mut NSURL) -> Bool {
        // SAFETY: AppKit's method takes an address, which lives as long as the call.
        let address = unsafe { url.as_ref() }.and_then(NSURL::absoluteString);
        crate::testing::note_browsed(address.map(|text| text.to_string()).unwrap_or_default());
        Bool::YES
    }
    extern "C-unwind" fn selects(
        _: &AnyObject,
        _: Sel,
        _: *mut NSString,
        _: *mut NSString,
    ) -> Bool {
        Bool::YES
    }
    // SAFETY: Both take and answer what the methods they stand in for do, in this process alone.
    unsafe {
        let class = std::ptr::from_ref(class!(NSWorkspace)).cast_mut();
        let opens: Imp = std::mem::transmute(opens as extern "C-unwind" fn(_, _, _) -> _);
        let selects: Imp = std::mem::transmute(selects as extern "C-unwind" fn(_, _, _, _) -> _);
        ffi::class_replaceMethod(class, sel!(openURL:), opens, c"B@:@".as_ptr());
        let select = sel!(selectFile:inFileViewerRootedAtPath:);
        ffi::class_replaceMethod(class, select, selects, c"B@:@@".as_ptr());
    }
}

/// Whether GPUI reads the test's clipboard too. What it reads otherwise is neither kept nor said.
pub(crate) fn assert_own_clipboard(cx: &mut gpui::App) {
    let mark = "ows-own-clipboard";
    CLIPBOARD.with(|own| {
        own.clearContents();
        // SAFETY: The kind is a constant of AppKit.
        own.setString_forType(&NSString::from_str(mark), unsafe { NSPasteboardTypeString });
    });
    let read = cx.read_from_clipboard().and_then(|item| item.text());
    assert!(
        read.as_deref() == Some(mark),
        "GPUI uses the person's clipboard"
    );
}

/// Keeps a page drawing while its window is where nobody sees it. WebKit asks for this when the page comes into the
/// window and not again, so it has to be said before.
pub(super) fn pretend_seen(page: &WKWebView) {
    // SAFETY: A switch of WebKit's own for its tests, used only where the view answers to it.
    unsafe {
        if msg_send![page, respondsToSelector: sel!(_setWindowOcclusionDetectionEnabled:)] {
            let _: () = msg_send![page, _setWindowOcclusionDetectionEnabled: false];
        }
    }
}

/// Gives a page that is seen a timer to draw to where WebKit has no frames for it, as while the display sleeps: an
/// editor would wait for its first one. Nobody's screen has to be woken for a test. A page out of sight gets no frames,
/// as in the client.
pub(super) fn draw_without_display(controller: &WKUserContentController, main: MainThreadMarker) {
    const FRAMES: &str = r#"(() => {
  // A test can listen before the editor's own capture handlers have consumed the key.
  window.addEventListener("keydown", (event) => {
    if (event.metaKey && window.editorKeys) {
      window.editorKeys.push(event.key);
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  }, true);
  const ask = window.requestAnimationFrame.bind(window);
  const forget = window.cancelAnimationFrame.bind(window);
  const waiting = new Map();
  let patience = 100;
  const end = (frame) => {
    const wait = waiting.get(frame);
    clearInterval(wait?.timer);
    waiting.delete(frame);
    return wait;
  };
  window.requestAnimationFrame = (draw) => {
    const frame = ask((now) => { patience = 100; end(frame)?.draw(now); });
    const timer = setInterval(() => {
      if (document.visibilityState !== "visible") return;
      patience = 16;
      forget(frame);
      end(frame)?.draw(performance.now());
    }, patience);
    waiting.set(frame, { draw, timer });
    return frame;
  };
  window.cancelAnimationFrame = (frame) => { end(frame); forget(frame); };
})();"#;
    // SAFETY: On the main thread, with a script of our own.
    unsafe {
        controller.addUserScript(
            &WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(main),
                &NSString::from_str(FRAMES),
                WKUserScriptInjectionTime::AtDocumentStart,
                false,
            ),
        );
    }
}

/// What the page shows, as a PNG, from WebKit itself: no part of the screen is read.
pub(crate) fn picture(page: &Page) -> oneshot::Receiver<Vec<u8>> {
    let (send, answer) = oneshot::channel();
    let send = super::once(send);
    let done = RcBlock::new(move |image: *mut NSImage, _error: *mut NSError| {
        // SAFETY: WebKit passes a live picture or null.
        let png = unsafe { image.as_ref() }.and_then(|image| {
            let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
            // SAFETY: No properties are given.
            let png = unsafe {
                bitmap.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            };
            Some(png?.to_vec())
        });
        send(png.unwrap_or_default());
    });
    // SAFETY: On the main thread, with a block of the documented form.
    unsafe { page.takeSnapshotWithConfiguration_completionHandler(None, &done) };
    answer
}

/// Runs the body of an asynchronous function in the page's own world, and answers the text it returns.
pub(crate) fn run(page: &Page, body: &str) -> oneshot::Receiver<Result<String, String>> {
    let (send, answer) = oneshot::channel();
    let send = super::once(send);
    let done = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
        // SAFETY: WebKit passes live objects or null.
        let (value, error) = unsafe { (value.as_ref(), error.as_ref()) };
        send(match error {
            Some(error) => Err(format!("{:?}", error.userInfo())),
            None => Ok(value.map_or(String::new(), |value| {
                value
                    .downcast_ref::<NSString>()
                    .map_or_else(|| format!("{value:?}"), NSString::to_string)
            })),
        });
    });
    let main = MainThreadMarker::new().expect("the main thread");
    // SAFETY: On the main thread, with a block of the documented form.
    unsafe {
        page.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
            &NSString::from_str(body),
            None,
            None,
            &WKContentWorld::pageWorld(main),
            Some(&done),
        );
    }
    answer
}

/// What an input method does: letters that are being composed, or what they become.
pub(crate) fn compose(page: &Page, letters: &str, done: bool) {
    let nowhere = NSRange::new(NSNotFound as usize, 0);
    let text = NSString::from_str(letters);
    // SAFETY: The view is an `NSTextInputClient`, whose two methods take these.
    unsafe {
        if done {
            let _: () = msg_send![page, insertText: &*text, replacementRange: nowhere];
        } else {
            let at = NSRange::new(text.length(), 0);
            let _: () = msg_send![page, setMarkedText: &*text, selectedRange: at, replacementRange: nowhere];
        }
    }
}

/// The process that draws a page, for measuring what it takes.
pub(crate) fn process(page: &Page) -> Option<i32> {
    // SAFETY: A property of WebKit's own, asked for only where the view answers to it.
    unsafe {
        let known: bool = msg_send![page, respondsToSelector: sel!(_webProcessIdentifier)];
        known.then(|| msg_send![page, _webProcessIdentifier])
    }
}

/// Prints into a file instead of asking for a printer.
pub(super) fn print_to_file(operation: &NSPrintOperation) {
    let Some(to) = super::stage::print_to() else {
        return;
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(&to.to_string_lossy()));
    let info = operation.printInfo();
    // SAFETY: The disposition is a constant of AppKit, and the dictionary takes an address under this key.
    unsafe {
        info.setJobDisposition(NSPrintSaveJob);
        let settings = info.dictionary();
        let key = NSString::from_str("NSJobSavingURL");
        let _: () = msg_send![&settings, setObject: &*url, forKey: &*key];
    }
    operation.setShowsPrintPanel(false);
    operation.setShowsProgressPanel(false);
}
