//! What the client's windows need on Windows beyond what GPUI does.

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{IsIconic, SIZE_MINIMIZED, WM_NCDESTROY, WM_SIZE},
    },
};

const ID: usize = 1;

/// Lets a window hear only once that it was minimized. GPUI puts away what draws the window when it hears so, and loses
/// it when it hears so again before the window is back: the window stays empty from then on. Windows says it twice of
/// one that is hidden while it is minimized, as after a start with the computer. On the window's own thread.
pub fn is_minimized_once(window: isize) {
    let window = HWND(window as _);
    // SAFETY: The handle is of a window of this program, which is open, and the procedure stays until the program ends.
    unsafe {
        let _ = SetWindowSubclass(window, Some(hear), ID, IsIconic(window).0 as usize);
    }
}

unsafe extern "system" fn hear(
    window: HWND,
    message: u32,
    kind: WPARAM,
    size: LPARAM,
    id: usize,
    minimized: usize,
) -> LRESULT {
    // SAFETY: The system calls it with a window that is there, and what it is given goes on as it came.
    unsafe {
        match message {
            WM_SIZE => {
                let now = usize::from(kind.0 == SIZE_MINIMIZED as usize);
                if now == 1 && minimized == 1 {
                    return LRESULT(0);
                }
                let _ = SetWindowSubclass(window, Some(hear), id, now);
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(window, Some(hear), id);
            }
            _ => {}
        }
        DefSubclassProc(window, message, kind, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use windows::{
        Win32::{
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SIZE_RESTORED,
                SendMessageW, WINDOW_EX_STYLE, WNDCLASSW, WS_POPUP,
            },
        },
        core::w,
    };

    thread_local!(static HEARD: Cell<usize> = const { Cell::new(0) });

    unsafe extern "system" fn count(
        window: HWND,
        message: u32,
        kind: WPARAM,
        size: LPARAM,
    ) -> LRESULT {
        if message == WM_SIZE && kind.0 == SIZE_MINIMIZED as usize {
            HEARD.set(HEARD.get() + 1);
        }
        // SAFETY: As it came from the system.
        unsafe { DefWindowProcW(window, message, kind, size) }
    }

    #[test]
    fn a_window_hears_once_that_it_was_minimized() {
        let class = w!("OpenWorkspaceMinimized");
        // SAFETY: The class and its procedure are the test's own, and the window is closed at its end.
        unsafe {
            let program = GetModuleHandleW(None).unwrap();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(count),
                hInstance: program.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let plain = WINDOW_EX_STYLE::default();
            let window = CreateWindowExW(
                plain, class, class, WS_POPUP, 0, 0, 9, 9, None, None, None, None,
            )
            .unwrap();
            is_minimized_once(window.0 as isize);
            let say = |kind: u32| {
                SendMessageW(
                    window,
                    WM_SIZE,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(0)),
                );
            };
            say(SIZE_MINIMIZED);
            say(SIZE_MINIMIZED);
            assert_eq!(HEARD.get(), 1);
            say(SIZE_RESTORED);
            say(SIZE_MINIMIZED);
            assert_eq!(HEARD.get(), 2);
            DestroyWindow(window).unwrap();
        }
    }
}
