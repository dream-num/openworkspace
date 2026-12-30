//! The notification area of Windows. The sign belongs to a window that nobody sees, on a thread of its own: its menu
//! waits there for the person, and the client goes on.

use super::{Heard, Line, OPENED, Shown, Sign};
use std::{
    cell::RefCell,
    mem::size_of,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Sender, channel},
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NIN_POPUPCLOSE, NIN_POPUPOPEN, NIN_SELECT, NOTIFY_ICON_MESSAGE,
                NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
                Shell_NotifyIconGetRect, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW,
                DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
                GetMessageW, HICON, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
                PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_HIDE, SW_SHOW,
                SetForegroundWindow, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
                TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_CLOSE,
                WM_CONTEXTMENU, WM_DESTROY, WM_NULL, WNDCLASSW, WS_POPUP,
            },
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

/// Something else is shown.
const CHANGED: u32 = WM_APP + 1;
/// The person did something with the sign.
const PRESSED: u32 = WM_APP + 2;
/// As `NIN_SELECT`, with the keyboard.
const KEYED: u32 = NIN_SELECT | 1;

pub struct Tray {
    /// The window, whose handle may go to any thread.
    window: isize,
    shown: Arc<Mutex<Shown>>,
}

impl Tray {
    pub fn new(name: &str, shown: &Shown, heard: Heard) -> Option<Self> {
        let shown = Arc::new(Mutex::new(shown.clone()));
        let (tell, told) = channel();
        let own = Own {
            shown: shown.clone(),
            heard,
            // SAFETY: It only asks for the number of a message.
            anew: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            icon: 0,
        };
        let name = HSTRING::from(name);
        let thread = std::thread::Builder::new().name("tray".into());
        thread.spawn(move || run(&name, own, &tell)).ok()?;
        let window = told.recv().ok()?;
        Some(Self { window, shown })
    }

    pub fn show(&self, shown: &Shown) {
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = shown.clone();
        self.post(CHANGED);
    }

    pub fn anchor(&self) -> Option<(u64, f32, f32)> {
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: HWND(self.window as _),
            uID: 1,
            ..Default::default()
        };
        // SAFETY: The taskbar copies the bounds of our icon and the display writes into a sized buffer.
        unsafe {
            let rect = Shell_NotifyIconGetRect(&icon).ok()?;
            let center = POINT {
                x: (rect.left + rect.right) / 2,
                y: (rect.top + rect.bottom) / 2,
            };
            let monitor = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok().ok()?;
            let area = info.rcMonitor;
            Some((
                monitor.0 as u64,
                (center.x - area.left) as f32 / (area.right - area.left).max(1) as f32,
                (center.y - area.top) as f32 / (area.bottom - area.top).max(1) as f32,
            ))
        }
    }

    fn post(&self, message: u32) {
        let window = HWND(self.window as _);
        // SAFETY: A message without anything in it may go to any window, also to one that is gone.
        let _ = unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.post(WM_CLOSE);
    }
}

/// Takes a window of the client off the screen and off the taskbar, or brings it back. On the window's own thread.
pub fn show_window(window: isize, shown: bool) {
    // SAFETY: The handle is of a window of this program, which is open.
    let _ = unsafe { ShowWindow(HWND(window as _), if shown { SW_SHOW } else { SW_HIDE }) };
}

struct Own {
    shown: Arc<Mutex<Shown>>,
    heard: Heard,
    /// The taskbar came anew, and knows nothing of the signs that were there.
    anew: u32,
    /// The picture that stands there, to be given back once there is another.
    icon: isize,
}
impl Own {
    fn shown(&self) -> Shown {
        let shown = self.shown.lock();
        shown.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

thread_local! {
    /// What the window's thread knows.
    static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
}

fn run(name: &HSTRING, own: Own, tell: &Sender<isize>) {
    OWN.set(Some(own));
    let Ok(window) = window(name) else { return };
    put(window, NIM_ADD);
    let _ = tell.send(window.0 as isize);
    let mut message = MSG::default();
    // SAFETY: The messages of this thread's own window.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// A window that is never shown. One that is for messages alone would not hear that the taskbar came anew.
fn window(name: &HSTRING) -> Result<HWND> {
    let class = w!("OpenWorkspaceTray");
    // SAFETY: The class and its procedure are the program's own and stay until it ends.
    unsafe {
        let program = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: program.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let hidden = WINDOW_EX_STYLE::default();
        CreateWindowExW(
            hidden,
            class,
            name,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(program.into()),
            None,
        )
    }
}

/// Tells the taskbar what stands there now.
fn put(window: HWND, how: NOTIFY_ICON_MESSAGE) {
    OWN.with_borrow_mut(|own| {
        let Some(own) = own else { return };
        let shown = own.shown();
        let mut told = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: PRESSED,
            ..Default::default()
        };
        if !shown.preview {
            told.uFlags |= NIF_SHOWTIP;
        }
        // The last place stays a zero, which ends the words.
        let place = told.szTip.len() - 1;
        for (place, unit) in told.szTip[..place]
            .iter_mut()
            .zip(shown.words.encode_utf16())
        {
            *place = unit;
        }
        // SAFETY: The structure says its size and is read before the call returns. The icon that was there before goes
        // only after the taskbar has the new one.
        unsafe {
            // 0x00030000 is the only version of icons there is.
            let picture = picture(shown.sign);
            let icon =
                CreateIconFromResourceEx(picture, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR);
            told.hIcon = icon.unwrap_or_default();
            let _ = Shell_NotifyIconW(how, &told);
            if how == NIM_ADD {
                told.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &told);
            }
            let before = std::mem::replace(&mut own.icon, told.hIcon.0 as isize);
            let before = HICON(before as _);
            if !before.is_invalid() {
                let _ = DestroyIcon(before);
            }
        }
    });
}

/// The menu at a place of the screen, and what was pressed in it.
fn menu(window: HWND, x: i32, y: i32) -> Option<&'static str> {
    let shown = OWN.with_borrow(|own| own.as_ref().map(Own::shown))?;
    // SAFETY: The menu is made, shown and taken away here. The window has to be in front, or the menu would stay when
    // the person presses beside it, and the empty message ends it for good.
    let pressed = unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (at, line) in shown.lines.iter().enumerate() {
            let _ = match line {
                Line::Does(_, words) => AppendMenuW(menu, MF_STRING, at + 1, &HSTRING::from(words)),
                Line::Apart => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
            };
        }
        let _ = SetForegroundWindow(window);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let pressed = TrackPopupMenu(menu, how, x, y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        pressed.0
    };
    match shown
        .lines
        .get(usize::try_from(pressed).ok()?.checked_sub(1)?)?
    {
        Line::Does(name, _) => Some(name),
        _ => None,
    }
}

unsafe extern "system" fn hear(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    let anew = OWN.with_borrow(|own| own.as_ref().is_some_and(|own| own.anew == message));
    match message {
        _ if anew => put(window, NIM_ADD),
        CHANGED => put(window, NIM_MODIFY),
        PRESSED => {
            // The half words of what comes with it: the event, and where the pointer was.
            let (event, x, y) = (
                second.0 as u32 & 0xffff,
                i32::from(first.0 as u16 as i16),
                i32::from((first.0 >> 16) as u16 as i16),
            );
            let heard = OWN.with_borrow(|own| own.as_ref().map(|own| own.heard.clone()));
            let pressed = match event {
                NIN_POPUPOPEN => Some("hover"),
                NIN_POPUPCLOSE => Some("leave"),
                NIN_SELECT | KEYED => Some(OPENED),
                WM_CONTEXTMENU => {
                    if let Some(heard) = &heard {
                        heard("menu");
                    }
                    menu(window, x, y)
                }
                _ => None,
            };
            if let (Some(name), Some(heard)) = (pressed, heard) {
                heard(name);
            }
        }
        WM_CLOSE => {
            put(window, NIM_DELETE);
            // SAFETY: The thread's own window.
            let _ = unsafe { DestroyWindow(window) };
        }
        WM_DESTROY => {
            OWN.set(None);
            // SAFETY: It ends this thread's loop alone.
            unsafe { PostQuitMessage(0) };
        }
        // SAFETY: What is not heard here goes on as it came.
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}

fn picture(sign: Sign) -> &'static [u8] {
    match sign {
        Sign::Chat => include_bytes!("../../tray/chat-color.png"),
        Sign::Even => include_bytes!("../../tray/even-color.png"),
        Sign::Works => include_bytes!("../../tray/works-color.png"),
        Sign::Paused => include_bytes!("../../tray/paused-color.png"),
        Sign::Troubled => include_bytes!("../../tray/troubled-color.png"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pictures are ones Windows takes. Whether the taskbar draws them needs a person's own session.
    #[test]
    fn the_signs_are_icons() {
        for sign in [
            Sign::Chat,
            Sign::Even,
            Sign::Works,
            Sign::Paused,
            Sign::Troubled,
        ] {
            // SAFETY: The icon is given back at once.
            unsafe {
                let icon = CreateIconFromResourceEx(
                    picture(sign),
                    true,
                    0x0003_0000,
                    32,
                    32,
                    LR_DEFAULTCOLOR,
                );
                DestroyIcon(icon.unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn it_comes_changes_and_goes() {
        let shown = |sign| Shown {
            sign,
            preview: false,
            words: "Everything is up to date. ".repeat(12),
            lines: vec![Line::Does("state", "Up to date".into()), Line::Apart],
        };
        let (tell, told) = channel();
        let heard: Heard = Arc::new(move |name| {
            let _ = tell.send(name);
        });
        let tray = Tray::new("Open Workspace", &shown(Sign::Even), heard).unwrap();
        tray.show(&shown(Sign::Paused));
        tray.show(&Shown {
            preview: true,
            ..shown(Sign::Chat)
        });
        let window = HWND(tray.window as _);
        for (event, action) in [
            (NIN_POPUPOPEN, "hover"),
            (NIN_POPUPCLOSE, "leave"),
            (NIN_SELECT, OPENED),
            (KEYED, OPENED),
        ] {
            let message = LPARAM(((1 << 16) | event) as isize);
            // SAFETY: The callback carries only the icon number and the event, with no pointer.
            unsafe { PostMessageW(Some(window), PRESSED, WPARAM(0), message) }.unwrap();
            assert_eq!(
                told.recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap(),
                action
            );
        }
        drop(tray);
    }
}
