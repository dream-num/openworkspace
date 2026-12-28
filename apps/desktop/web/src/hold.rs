//! While WebView2 makes a view, `wry` waits for it and gives out this thread's messages meanwhile. GPUI's tasks come as
//! such messages. One that ran then would find the client busy making the view: a caret that blinks ended the client,
//! and what listens for the workspace's news took its window for gone and stopped. So whatever is for GPUI's windows
//! waits here until the view is made.

use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        CallNextHookEx, GetClassNameW, HC_ACTION, HHOOK, MSG, PM_REMOVE, PostMessageW,
        SetWindowsHookExW, UnhookWindowsHookEx, WH_GETMESSAGE, WM_NULL, WM_PAINT,
    },
};

thread_local! {
    static HELD: RefCell<Vec<MSG>> = const { RefCell::new(Vec::new()) };
}

/// Holds the messages for GPUI's windows back for as long as it lives, and gives them out in their order afterwards.
pub(crate) struct Hold(Option<HHOOK>);
impl Hold {
    pub fn new() -> Self {
        // SAFETY: the hook sees the messages of this thread alone, and goes with this value on the same thread.
        let hook =
            unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(keep), None, GetCurrentThreadId()) };
        Self(hook.ok())
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(hook) = self.0.take() {
            // SAFETY: it was set by this value, on this thread.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }
        for held in HELD.take() {
            // SAFETY: the message is as it was posted. A window that is gone meanwhile makes this fail.
            let _ =
                unsafe { PostMessageW(Some(held.hwnd), held.message, held.wParam, held.lParam) };
        }
    }
}

unsafe extern "system" fn keep(code: i32, taken: WPARAM, message: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && taken.0 == PM_REMOVE.0 as usize {
        // SAFETY: for this code the system gives the message that is about to be handed out, to be changed as well.
        let message = unsafe { &mut *(message.0 as *mut MSG) };
        // What asks to be painted is asked again until it is, and is skipped by GPUI while it is busy.
        if message.message != WM_PAINT && is_gpuis(message.hwnd) {
            HELD.with_borrow_mut(|held| held.push(*message));
            message.message = WM_NULL;
        }
    }
    // SAFETY: the values are those that were given.
    unsafe { CallNextHookEx(None, code, taken, message) }
}

/// GPUI's windows, and the one that is never seen and brings its tasks, are of classes with its own names.
fn is_gpuis(window: HWND) -> bool {
    let mut name = [0; 32];
    // SAFETY: it writes no more than the room it is given.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let name = String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)]);
    name.starts_with("Zed::")
}
