//! The screens of a Mac, by ScreenCaptureKit. It takes a picture of a display without the windows of one program, and
//! asks the person whether this one may see the others' (macOS 14 and later).

use block2::RcBlock;
use dispatch2::DispatchQueue;
use gpui::Window;
use objc2::{
    AnyThread, MainThreadMarker,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
};
use objc2_app_kit::{NSScreen, NSView, NSWindow, NSWindowSharingType, NSWindowStyleMask};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGWindowID, CGWindowListCreate, CGWindowListOption, kCGColorSpaceSRGB,
    kCGNullWindowID,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration, SCWindow,
};
use ows_ui::capture::{Over, Permission, Picture, Standing, Still, Stills, Trouble};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::mpsc::channel;

pub const LEAVES_US_OUT: bool = true;

/// What the system answers where the person did not allow it (`SCStreamErrorUserDeclined`).
const DECLINED: isize = -3801;

fn trouble(error: *mut NSError) -> Trouble {
    // SAFETY: the system hands over an error that lasts for the call, or none.
    match unsafe { error.as_ref() } {
        Some(error) if error.code() == DECLINED => Trouble::Denied(Permission::Screen),
        Some(error) => Trouble::Other(error.localizedDescription().to_string()),
        None => Trouble::Missing,
    }
}

/// Waits for what the system tells a block.
fn answer<T: objc2::Message + 'static>(
    ask: impl FnOnce(&block2::DynBlock<dyn Fn(*mut T, *mut NSError)>),
) -> Result<Ours<T>, Trouble> {
    let (told, answered) = channel();
    let block = RcBlock::new(move |made: *mut T, error: *mut NSError| {
        // SAFETY: what is handed over lasts for the call, and is held from here on.
        let made = unsafe { Retained::retain(made) };
        let _ = told.send(made.map(Ours).ok_or_else(|| trouble(error)));
    });
    ask(&block);
    answered.recv().map_err(|_| Trouble::Missing)?
}
/// Handed from the system's thread to ours, and used there alone.
struct Ours<T>(Retained<T>);
// SAFETY: by the above. These are descriptions nobody changes.
unsafe impl<T> Send for Ours<T> {}

pub fn all(without_us: bool) -> Result<Stills, Trouble> {
    if AnyClass::get(c"SCScreenshotManager").is_none() {
        return Err(Trouble::Unsupported);
    }
    // SAFETY: plain questions about descriptions the system made for us.
    unsafe {
        let content = answer(|block| {
            SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(true, true, block);
        })?;
        let content: Retained<SCShareableContent> = content.0;
        let ours = |of: &SCRunningApplication| {
            let process: i32 = objc2::msg_send![of, processID];
            process == std::process::id() as i32
        };
        let us: Vec<_> = content
            .applications()
            .iter()
            .filter(|it| without_us && ours(it))
            .collect();
        let us = NSArray::from_retained_slice(&us);
        let is_ours = |window: &SCWindow| window.owningApplication().is_some_and(|it| ours(&it));
        let windows = content.windows();
        let mut windows: Vec<_> = windows
            .iter()
            .filter(|window| window.windowLayer() == 0 && !(without_us && is_ours(window)))
            .collect();
        let order = in_front_first();
        let place = |id: CGWindowID| order.iter().position(|it| *it == id).unwrap_or(usize::MAX);
        windows.sort_by_key(|window| place(window.windowID()));
        let displays = content.displays();
        let stills = displays
            .iter()
            .map(|display| still(&display, &us, &windows));
        Ok(Stills::Displays(stills.collect::<Result<_, _>>()?))
    }
}

/// The ids of the windows there are, the one in front first.
fn in_front_first() -> Vec<CGWindowID> {
    let which = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(all) = CGWindowListCreate(which, kCGNullWindowID) else {
        return vec![];
    };
    // SAFETY: the ids themselves stand where an array usually has pointers.
    (0..all.count())
        .map(|at| unsafe { all.value_at_index(at) } as usize as CGWindowID)
        .collect()
}

/// One display, and where the windows stand on it.
unsafe fn still(
    display: &SCDisplay,
    us: &NSArray<SCRunningApplication>,
    windows: &[Retained<SCWindow>],
) -> Result<Still, Trouble> {
    // SAFETY: as in `all`.
    unsafe {
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            us,
            &NSArray::new(),
        );
        let place = display.frame();
        let scale = f64::from(filter.pointPixelScale()).max(1.);
        let wish = SCStreamConfiguration::new();
        wish.setWidth((place.size.width * scale).round() as usize);
        wish.setHeight((place.size.height * scale).round() as usize);
        wish.setShowsCursor(false);
        let image = answer_image(&filter, &wish)?;
        let picture = points(&image).ok_or(Trouble::Other("no picture".into()))?;
        let scale = f64::from(picture.width) / place.size.width.max(1.);
        let on = |window: &Retained<SCWindow>| {
            let at = window.frame();
            let standing = Standing {
                name: window
                    .title()
                    .map(|title| title.to_string())
                    .unwrap_or_default(),
                left: ((at.origin.x - place.origin.x) * scale).round() as i32,
                top: ((at.origin.y - place.origin.y) * scale).round() as i32,
                width: (at.size.width * scale).round() as i32,
                height: (at.size.height * scale).round() as i32,
            };
            let across = standing.left < picture.width as i32 && standing.left + standing.width > 0;
            let down = standing.top < picture.height as i32 && standing.top + standing.height > 0;
            (across && down).then_some(standing)
        };
        Ok(Still {
            display: display.displayID().into(),
            windows: windows.iter().filter_map(on).collect(),
            picture,
        })
    }
}

/// As `answer`, for a picture, which is none of Objective-C's own objects.
unsafe fn answer_image(
    filter: &SCContentFilter,
    wish: &SCStreamConfiguration,
) -> Result<CFRetained<CGImage>, Trouble> {
    struct Shown(CFRetained<CGImage>);
    // SAFETY: a picture never changes.
    unsafe impl Send for Shown {}
    let (told, answered) = channel();
    let block = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        let image = std::ptr::NonNull::new(image);
        // SAFETY: what is handed over lasts for the call, and is held from here on.
        let image = image.map(|image| Shown(unsafe { CFRetained::retain(image) }));
        let _ = told.send(image.ok_or_else(|| trouble(error)));
    });
    // SAFETY: the system keeps the block for as long as it needs it.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            filter,
            wish,
            Some(&block),
        );
    }
    Ok(answered.recv().map_err(|_| Trouble::Missing)??.0)
}

/// The points of a picture in the colours every program knows, whatever the display's own are.
pub fn points(image: &CGImage) -> Option<Picture> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let mut points = vec![0; width * height * 4];
    // SAFETY: a constant of the system.
    let colours = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // Blue, green, red and opacity.
    let order = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // SAFETY: the memory has as many rows of as many bytes, and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            points.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&colours),
            order,
        )
    }?;
    let all = CGRect::new(CGPoint::ZERO, CGSize::new(width as f64, height as f64));
    CGContext::draw_image(Some(&context), all, Some(image));
    drop(context);
    Some(Picture::new(width as u32, height as u32, points))
}

/// Lets a window cover its display with the menu bar, or keeps it out of recordings.
pub fn place(over: Over, window: &Window) {
    let Ok(RawWindowHandle::AppKit(handle)) =
        HasWindowHandle::window_handle(window).map(|it| it.as_raw())
    else {
        return;
    };
    // SAFETY: GPUI's view of a window that is open.
    let view: Option<Retained<NSView>> =
        unsafe { Retained::retain(handle.ns_view.as_ptr().cast()) };
    let Some(own) = view.and_then(|view| view.window()) else {
        return;
    };
    match over {
        // A Mac before 15 leaves such a window out.
        Over::Recording => own.setSharingType(NSWindowSharingType::None),
        Over::Display => {
            struct Own(Retained<NSWindow>);
            // SAFETY: it goes to the main thread, where it is from.
            unsafe impl Send for Own {}
            let own = Own(own);
            // Not now: GPUI is told of the new size and has its hands full while it draws.
            DispatchQueue::main().exec_async(move || {
                let own = own;
                let Some(screen) = own
                    .0
                    .screen()
                    .or_else(|| MainThreadMarker::new().and_then(NSScreen::mainScreen))
                else {
                    return;
                };
                // A window with a title is kept below the menu bar, even where the title is not shown.
                own.0.setStyleMask(
                    NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                );
                own.0.setFrame_display(screen.frame(), true);
                let nobody: Option<&AnyObject> = None;
                own.0.makeKeyAndOrderFront(nobody);
            });
        }
    }
}

pub fn settings(of: Permission) -> Option<&'static str> {
    Some(match of {
        Permission::Camera => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera"
        }
        Permission::Microphone => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        Permission::Screen => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        }
    })
}
