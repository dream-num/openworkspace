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

// Another process can briefly own the clipboard between GPUI reading text and
// our HTML read. Retry only opening it, never a missing or invalid fragment.
#[cfg(any(windows, test))]
fn read_html<T>(
    mut sequence: impl FnMut() -> u32,
    mut read: impl FnMut(u32) -> Result<Option<T>, ()>,
    mut pause: impl FnMut(),
) -> Option<T> {
    let original = sequence();
    for attempt in 0..=2 {
        if attempt > 0 {
            pause();
            if original == 0 || sequence() != original {
                return None;
            }
        }
        if let Ok(result) = read(original) {
            return result;
        }
    }
    None
}

// CF_HTML offsets count UTF-8 bytes from the start of the header, excluding the trailing NUL.
#[cfg(any(windows, test))]
fn windows_html(body: &str) -> String {
    let header = |start, end, from, to| {
        format!(
            "Version:1.0\r\nStartHTML:{start:010}\r\nEndHTML:{end:010}\r\nStartFragment:{from:010}\r\nEndFragment:{to:010}\r\n"
        )
    };
    let before = "<html><body><!--StartFragment-->";
    let after = "<!--EndFragment--></body></html>";
    let start = header(0, 0, 0, 0).len();
    let from = start + before.len();
    let to = from + body.len();
    let header = header(start, to + after.len(), from, to);
    format!("{header}{before}{body}{after}\0")
}

#[cfg(windows)]
pub(super) fn add_html(body: &str, sequence: u32) {
    use windows::{
        Win32::{
            Foundation::HANDLE,
            System::{
                DataExchange::{
                    CloseClipboard, GetClipboardSequenceNumber, OpenClipboard,
                    RegisterClipboardFormatW, SetClipboardData,
                },
                Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            },
        },
        core::Owned,
    };

    let data = windows_html(body);
    // SAFETY: Only append to the copy GPUI just published. Hold the clipboard through the
    // sequence check and transfer. On failure Owned frees the allocation and the text survives.
    unsafe {
        if sequence == 0 || OpenClipboard(None).is_err() {
            return;
        }
        let publish = || -> Option<()> {
            if GetClipboardSequenceNumber() != sequence {
                return None;
            }
            let format = RegisterClipboardFormatW(windows::core::w!("HTML Format"));
            if format == 0 {
                return None;
            }
            let memory = Owned::new(GlobalAlloc(GMEM_MOVEABLE, data.len()).ok()?);
            let target = GlobalLock(*memory);
            if target.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), target.cast(), data.len());
            let _ = GlobalUnlock(*memory);
            SetClipboardData(format, Some(HANDLE(memory.0))).ok()?;
            std::mem::forget(memory);
            Some(())
        };
        publish();
        let _ = CloseClipboard();
    }
}

#[test]
fn html_offsets_count_utf8_bytes_in_an_office_selection() {
    let body = "<p>预算 📊</p><table><tr><td>A</td><td></td></tr></table>";
    assert_eq!(fragment(windows_html(body).as_bytes()), Some(body));
}

#[cfg(windows)]
fn html() -> Option<String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{
                CloseClipboard, GetClipboardData, GetClipboardSequenceNumber,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
    };

    // SAFETY: HTML Format is an HGLOBAL owned by the clipboard. Copy its bounded contents while it is
    // locked and the clipboard is open. Never free the handle or keep a reference to its storage.
    unsafe {
        let format = RegisterClipboardFormatW(windows::core::w!("HTML Format"));
        IsClipboardFormatAvailable(format).ok()?;
        let copy = || {
            let handle = GetClipboardData(format).ok()?;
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
        };
        let bytes = read_html(
            || GetClipboardSequenceNumber(),
            |original| {
                OpenClipboard(None).map_err(|_| ())?;
                let bytes = (GetClipboardSequenceNumber() == original)
                    .then(copy)
                    .flatten();
                let _ = CloseClipboard();
                Ok(bytes)
            },
            || std::thread::sleep(std::time::Duration::from_millis(2)),
        )?;
        fragment(&bytes).map(str::to_owned)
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
    let (start, end) = match (offset("StartFragment:"), offset("EndFragment:")) {
        (Some(start), Some(end)) => (start, end),
        _ => {
            let (_, after) = html.split_once("<!--StartFragment-->")?;
            let start = html.len() - after.len();
            (start, start + after.find("<!--EndFragment-->")?)
        }
    };
    if start < header.len() || start >= end {
        return None;
    }
    let fragment = html.get(start..end)?;
    // A source can supply a wider fragment for formatting context around the selected words.
    if header.contains("StartSelection:") || header.contains("EndSelection:") {
        let from = offset("StartSelection:")?;
        let to = offset("EndSelection:")?;
        if from < start || from >= to || to > end {
            return None;
        }
        return html.get(from..to);
    }
    Some(fragment)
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
fn windows_retries_contention_only_for_the_same_copy() {
    for (busy, changed, expected, delays) in [
        (0, false, Some("html"), 0),
        (1, false, Some("html"), 1),
        (2, false, Some("html"), 2),
        (3, false, None, 2),
        (1, true, None, 1),
    ] {
        let mut sequence = 1;
        let mut reads = 0;
        let mut pauses = 0;
        let result = read_html(
            || {
                sequence += u32::from(changed);
                sequence
            },
            |_| {
                reads += 1;
                if reads <= busy {
                    Err(())
                } else {
                    Ok(Some("html"))
                }
            },
            || pauses += 1,
        );
        assert_eq!((result, pauses), (expected, delays));
        assert_eq!(reads, if changed { 1 } else { (busy + 1).min(3) });
    }
    assert_eq!(read_html(|| 1, |_| Ok(None::<()>), || panic!()), None);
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

#[test]
fn a_narrower_selection_does_not_include_the_surrounding_words() {
    let source = "StartSelection:0000000000\r\nEndSelection:0000000000\r\n<html><!--StartFragment--><b>before \u{4e2d} after</b><!--EndFragment--></html>";
    let start = source.find('\u{4e2d}').unwrap();
    let selection = |from, to| {
        source
            .replacen("0000000000", &format!("{from:010}"), 1)
            .replacen("0000000000", &format!("{to:010}"), 1)
    };
    assert_eq!(
        fragment(selection(start, start + 3).as_bytes()),
        Some("\u{4e2d}")
    );
    assert_eq!(fragment(selection(start + 1, start + 3).as_bytes()), None);
    assert_eq!(fragment(selection(start, source.len()).as_bytes()), None);
    assert_eq!(fragment(selection(1, start).as_bytes()), None);
    assert_eq!(
        fragment(source.replace("EndSelection:", "Missing:").as_bytes()),
        None
    );
}
