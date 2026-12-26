//! The screens of Windows, by the functions every version of it has. A window of our own can be left out of whatever
//! reads the screen since Windows 10, 2004. An older one paints it black, or takes it along.

use gpui::Window;
use ows_ui::capture::{Over, Permission, Picture, Standing, Still, Stills, Trouble};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
                CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors,
                GetDC, GetDIBits, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
                MONITORINFO, MonitorFromWindow, ReleaseDC, SRCCOPY, SelectObject,
            },
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, HWND_TOPMOST,
            IsIconic, IsWindowVisible, SWP_NOACTIVATE, SetWindowDisplayAffinity, SetWindowPos,
            WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
        },
    },
    core::BOOL,
};

pub const LEAVES_US_OUT: bool = true;

pub fn all(without_us: bool) -> Result<Stills, Trouble> {
    let windows = windows();
    let ours = |window: &HWND| {
        let mut process = 0;
        // SAFETY: it writes one number.
        unsafe { GetWindowThreadProcessId(*window, Some(&mut process)) };
        process == std::process::id()
    };
    let hidden: Vec<_> = windows
        .iter()
        .copied()
        .filter(|window| without_us && ours(window))
        .collect();
    let hide = |how| {
        for window in &hidden {
            // SAFETY: a window of our own. An older Windows refuses, and the window is seen.
            let _ = unsafe { SetWindowDisplayAffinity(*window, how) };
        }
    };
    hide(WDA_EXCLUDEFROMCAPTURE);
    if !hidden.is_empty() {
        // The next two pictures of the screen are made without them.
        // SAFETY: it only waits.
        let _ = unsafe { DwmFlush().and_then(|()| DwmFlush()) };
    }
    let seen: Vec<_> = windows
        .iter()
        .filter(|window| !hidden.contains(window))
        .filter_map(standing)
        .collect();
    let stills = displays()
        .into_iter()
        .map(|(display, place)| still(display, place, &seen));
    let stills = stills.collect::<Result<Vec<_>, _>>();
    hide(WDA_NONE);
    Ok(Stills::Displays(stills?))
}

/// The displays, and where each is among them.
fn displays() -> Vec<(HMONITOR, RECT)> {
    unsafe extern "system" fn found(display: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> BOOL {
        // SAFETY: `to` leads to the list below, which outlives the call.
        unsafe { (*(to.0 as *mut Vec<HMONITOR>)).push(display) };
        true.into()
    }
    let mut all: Vec<HMONITOR> = vec![];
    // SAFETY: `found` is only called during the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(found), LPARAM(&raw mut all as isize)) };
    all.into_iter()
        .filter_map(|display| Some((display, place_of(display)?)))
        .collect()
}
fn place_of(display: HMONITOR) -> Option<RECT> {
    let mut about = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: it fills the description, whose size it is told.
    unsafe { GetMonitorInfoW(display, &mut about) }
        .as_bool()
        .then_some(about.rcMonitor)
}

/// The windows there are, the one in front first.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn found(window: HWND, to: LPARAM) -> BOOL {
        // SAFETY: `to` leads to the list below, which outlives the call.
        unsafe { (*(to.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    // SAFETY: `found` is only called during the call. The others are plain questions.
    unsafe {
        let _ = EnumWindows(Some(found), LPARAM(&raw mut all as isize));
        all.retain(|window| IsWindowVisible(*window).as_bool() && !IsIconic(*window).as_bool());
    }
    all
}

/// Where a window stands among the displays, or nothing where a person sees none: one on another desktop, or the
/// desktop itself.
fn standing(window: &HWND) -> Option<Standing> {
    let (mut away, mut at) = (0_u32, RECT::default());
    // SAFETY: each writes one value, whose size it is told, or a text no longer than its place.
    unsafe {
        let _ = DwmGetWindowAttribute(*window, DWMWA_CLOAKED, (&raw mut away).cast(), 4);
        let (to, long) = ((&raw mut at).cast(), size_of::<RECT>() as u32);
        DwmGetWindowAttribute(*window, DWMWA_EXTENDED_FRAME_BOUNDS, to, long).ok()?;
        let mut kind = [0; 64];
        let long = GetClassNameW(*window, &mut kind) as usize;
        let kind = String::from_utf16_lossy(&kind[..long]);
        let mut name = [0; 256];
        let long = GetWindowTextW(*window, &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..long]);
        let desktop = matches!(kind.as_str(), "Progman" | "WorkerW");
        (away == 0 && !desktop && !name.is_empty()).then(|| Standing {
            name,
            left: at.left,
            top: at.top,
            width: at.right - at.left,
            height: at.bottom - at.top,
        })
    }
}

fn still(display: HMONITOR, place: RECT, windows: &[Standing]) -> Result<Still, Trouble> {
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    let failed = |error: windows::core::Error| Trouble::Other(error.to_string());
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
    // SAFETY: everything that is made is given back, and `points` has a place for each row that is asked for.
    let (copied, rows) = unsafe {
        let screen = GetDC(None);
        let (memory, bitmap) = (
            CreateCompatibleDC(Some(screen)),
            CreateCompatibleBitmap(screen, width, height),
        );
        let before = SelectObject(memory, bitmap.into());
        let from = Some(screen);
        let copied = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            from,
            place.left,
            place.top,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memory, before);
        let to = Some(points.as_mut_ptr().cast());
        let rows = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            to,
            &mut about,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        (copied, rows)
    };
    copied.map_err(failed)?;
    if rows != height {
        return Err(Trouble::Other("the screen could not be read".into()));
    }
    // It says nothing about opacity.
    let all = points.as_chunks_mut::<4>().0;
    all.iter_mut().for_each(|point| point[3] = 255);
    let on = windows.iter().filter_map(|window| {
        let (left, top) = (window.left - place.left, window.top - place.top);
        let seen =
            left < width && top < height && left + window.width > 0 && top + window.height > 0;
        seen.then(|| Standing {
            left,
            top,
            ..window.clone()
        })
    });
    Ok(Still {
        display: display.0 as u64,
        windows: on.collect(),
        picture: Picture::new(width as u32, height as u32, points),
    })
}

pub fn place(over: Over, window: &Window) {
    let Ok(RawWindowHandle::Win32(handle)) =
        HasWindowHandle::window_handle(window).map(|it| it.as_raw())
    else {
        return;
    };
    let own = HWND(handle.hwnd.get() as *mut _);
    // SAFETY: a window of our own that is open.
    unsafe {
        match over {
            Over::Recording => drop(SetWindowDisplayAffinity(own, WDA_EXCLUDEFROMCAPTURE)),
            Over::Display => {
                if let Some(at) = place_of(MonitorFromWindow(own, MONITOR_DEFAULTTONEAREST)) {
                    let (width, height) = (at.right - at.left, at.bottom - at.top);
                    let _ = SetWindowPos(
                        own,
                        Some(HWND_TOPMOST),
                        at.left,
                        at.top,
                        width,
                        height,
                        SWP_NOACTIVATE,
                    );
                }
            }
        }
    }
}

pub fn settings(of: Permission) -> Option<&'static str> {
    match of {
        Permission::Camera => Some("ms-settings:privacy-webcam"),
        Permission::Microphone => Some("ms-settings:privacy-microphone"),
        // Nobody is asked for the screen.
        Permission::Screen => None,
    }
}
