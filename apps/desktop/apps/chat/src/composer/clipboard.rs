//! The HTML flavor GPUI does not include in ClipboardItem. Only read it in response to Paste in the message field.

use crate::looks::MAX_HTML;

/// A host with its own clipboard, such as a headless tour, supplies the HTML alongside GPUI's plain text.
pub struct HtmlClipboard(pub fn() -> Option<String>);
impl gpui::Global for HtmlClipboard {}

impl HtmlClipboard {
    pub(super) fn read(cx: &gpui::App) -> Option<String> {
        if let Some(source) = cx.try_global::<Self>() {
            return (source.0)();
        }
        if cx.is_test() {
            return None;
        }
        html()
    }
}

#[cfg(windows)]
fn html() -> Option<String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{
                CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
                RegisterClipboardFormatW,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
    };

    // SAFETY: HTML Format is an HGLOBAL owned by the clipboard. Copy its bounded contents while it is
    // locked and the clipboard is open. Never free the handle or keep a reference to its storage.
    unsafe {
        let format = RegisterClipboardFormatW(windows::core::w!("HTML Format"));
        IsClipboardFormatAvailable(format).ok()?;
        OpenClipboard(None).ok()?;
        let bytes = GetClipboardData(format).ok().and_then(|handle| {
            let memory = HGLOBAL(handle.0);
            let size = GlobalSize(memory);
            if size == 0 || size > MAX_HTML {
                return None;
            }
            let data = GlobalLock(memory).cast::<u8>();
            if data.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(data, size).to_vec();
            let _ = GlobalUnlock(memory);
            Some(bytes)
        });
        let _ = CloseClipboard();
        fragment(&bytes?).map(str::to_owned)
    }
}

/// CF_HTML offsets count UTF-8 bytes from the beginning of the header. Context outside the selection is private.
#[cfg(any(windows, test))]
fn fragment(bytes: &[u8]) -> Option<&str> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let html = std::str::from_utf8(&bytes[..end]).ok()?;
    let header = html.split_once('<')?.0;
    let offset = |key| {
        header
            .lines()
            .find_map(|line| line.strip_prefix(key))?
            .trim()
            .parse::<usize>()
            .ok()
    };
    if let (Some(start), Some(end)) = (offset("StartFragment:"), offset("EndFragment:")) {
        if start < header.len() || start >= end {
            return None;
        }
        return html.get(start..end);
    }
    let (_, after) = html.split_once("<!--StartFragment-->")?;
    Some(after.split_once("<!--EndFragment-->")?.0)
}

#[cfg(target_os = "macos")]
fn html() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeHTML};

    // SAFETY: AppKit's public HTML pasteboard type is a constant string.
    let value = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeHTML })?;
    (value.length() <= MAX_HTML).then(|| value.to_string())
}

#[cfg(target_os = "linux")]
fn html() -> Option<String> {
    use gtk::{Clipboard, gdk};

    if !gtk::is_initialized_main_thread() {
        gdk::set_allowed_backends("x11");
        gtk::init().ok()?;
    }
    let clipboard = Clipboard::get(&gdk::Atom::intern("CLIPBOARD"));
    let data = clipboard.wait_for_contents(&gdk::Atom::intern("text/html"))?;
    if data.length() <= 0 || data.length() as usize > MAX_HTML {
        return None;
    }
    String::from_utf8(data.data()).ok()
}

#[test]
fn only_the_selected_utf8_fragment_leaves_the_windows_clipboard() {
    let html = "<html>before<!--StartFragment--><b>\u{4e2d}</b><!--EndFragment-->after</html>";
    let data =
        format!("Version:1.0\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n{html}\0");
    let start = data.find("<b>").unwrap();
    let end = data.find("<!--End").unwrap();
    let offsets = data
        .replacen("0000000000", &format!("{start:010}"), 1)
        .replacen("0000000000", &format!("{end:010}"), 1);
    assert_eq!(fragment(offsets.as_bytes()), Some("<b>\u{4e2d}</b>"));
    assert_eq!(fragment(html.as_bytes()), Some("<b>\u{4e2d}</b>"));
    let broken = offsets.replace(&format!("{start:010}"), &format!("{:010}", start + 4));
    assert_eq!(fragment(broken.as_bytes()), None);
    assert_eq!(fragment(b"StartFragment:20\nEndFragment:999\n<html>"), None);
    assert_eq!(fragment(b"StartFragment:0\nEndFragment:9\n<html>"), None);
}
