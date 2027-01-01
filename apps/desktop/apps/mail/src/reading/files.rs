//! The files that came with a message: listed under it, looked at and saved.

mod look;

use crate::known::{Attachment, Card};
use crate::pages::Key;
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{
    AnyElement, App, AppContext, Div, Hsla, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::WindowExt;
use look::Look;
use ows_api::mail::{AttachmentGet, AttachmentGetInput, AttachmentGetOutput};
use ows_client::{Api, CallError};
use ows_ui::markdown::{AttachmentPart, Document, RANGE_LENGTH};
use ows_ui::{
    Answer, MEDIUM, Named, Paints, Sides, Words, Workspace, kind, open_link,
    parts::{column, icon_button, quiet, row, toast, toast_problem},
    pieces::{app_color, app_symbol},
    when, work,
};
use std::path::{Path, PathBuf};

/// What the computer's own viewer is given. The name alone decides: what calls itself a document and ends in anything
/// else could be a program, and opening it would run it.
const VIEWED: [&str; 14] = [
    "pdf", "mp4", "webm", "mov", "m4v", "ogv", "mp3", "wav", "ogg", "oga", "m4a", "aac", "flac",
    "opus",
];
const WRITING: [&str; 10] = [
    "txt", "log", "csv", "tsv", "json", "xml", "yaml", "yml", "ini", "ics",
];

/// A file of a message, or of a message that is attached to it.
#[derive(Clone)]
pub struct Wanted {
    pub mailbox: String,
    pub message: String,
    pub attachment: String,
    pub part: Option<String>,
    pub name: String,
    pub kind: String,
}
impl Wanted {
    pub fn of(key: &Key, file: &Attachment) -> Self {
        Self {
            mailbox: key.0.clone(),
            message: key.1.clone(),
            attachment: file.blob_id.clone(),
            part: None,
            name: file.name.clone(),
            kind: file.r#type.to_lowercase(),
        }
    }
    fn read(&self, api: &Api, range: Option<(i64, i64)>) -> Answer<AttachmentGetOutput> {
        let (offset, length) = range.unzip();
        let input = AttachmentGetInput {
            mailbox: self.mailbox.clone(),
            message: self.message.clone(),
            attachment: self.attachment.clone(),
            part: self.part.clone(),
            offset,
            length,
        };
        let file = api.call::<AttachmentGet>(&input)?;
        if file.blob_id != self.attachment || file.part != self.part {
            return Err(CallError::Unreadable(self.name.clone()));
        }
        Ok(file)
    }
    fn text(self, api: &Api) -> Answer<Document> {
        let part = |file: AttachmentGetOutput| AttachmentPart {
            size: file.size,
            offset: file.offset,
            content: file.content,
        };
        let first = self.read(api, Some((0, RANGE_LENGTH)))?;
        let markdown = kind::is_markdown(&self.kind, &self.name)
            || kind::is_markdown(&first.r#type, &self.name);
        Document::ranged(part(first), markdown, move |api, offset, length| {
            self.read(api, Some((offset, length))).map(part)
        })
    }
    fn get(&self, api: &Api) -> Answer<(String, Vec<u8>)> {
        let file = self.read(api, None)?;
        Ok((file.r#type, bytes(&file.content)?))
    }
    fn extension(&self) -> String {
        let end = self
            .name
            .rsplit_once('.')
            .map(|(_, end)| end.to_lowercase());
        end.unwrap_or_default()
    }
    /// Whether it is a message itself.
    fn is_message(&self) -> bool {
        ["message/rfc822", "application/vnd.ms-outlook"].contains(&self.kind.as_str())
            || ["eml", "msg"].contains(&self.extension().as_str())
    }
    fn is_text(&self) -> bool {
        kind::is_markdown(&self.kind, &self.name)
            || self.kind.starts_with("text/") && !self.kind.starts_with("text/html")
            || WRITING.contains(&self.extension().as_str())
    }
    /// Its icon and its color.
    pub fn sign(&self, cx: &App) -> (&'static str, Hsla) {
        if self.is_message() {
            (app_symbol("mail"), app_color("mail"))
        } else {
            sign(&self.kind, &self.name, cx)
        }
    }
}
/// The icon and the color of what a letter carries, by its media type and its name.
pub fn sign(media: &str, name: &str, cx: &App) -> (&'static str, Hsla) {
    if name.to_lowercase().ends_with(".ics") {
        ("file-calendar", app_color("calendar"))
    } else {
        kind::look(kind::of_media(media, name), cx)
    }
}
/// The same as it stands before a name.
pub fn mark((icon, color): (&'static str, Hsla), size: f32, cx: &App) -> AnyElement {
    ows_ui::pieces::mark(icon, color, size, cx)
}
/// The bytes of what an answer carries.
pub fn bytes(content: &str) -> Answer<Vec<u8>> {
    STANDARD
        .decode(content)
        .map_err(|error| CallError::Unreadable(error.to_string()))
}

/// Does something with the workspace beside the interface, and comes back to the window with what came of it.
fn aside<T: Send + 'static>(
    window: &Window,
    cx: &App,
    work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
    then: impl FnOnce(T, &mut Window, &mut App) + 'static,
) {
    let api = Workspace::of(cx).api.clone();
    let answer = work::apart(move || work(&api));
    window
        .spawn(cx, async move |cx| {
            let Ok(answer) = answer.await else { return };
            let _ = cx.update(|window, cx| match answer {
                Ok(answer) => then(answer, window, cx),
                Err(error) => toast_problem(&error, window, cx),
            });
        })
        .detach();
}
fn unwritten(error: std::io::Error) -> CallError {
    CallError::Unreadable(error.to_string())
}

/// Asks where to put a file and saves it there. `get` is called once the place is known.
pub fn save(
    name: &str,
    get: impl FnOnce(&Api) -> Answer<Vec<u8>> + Send + 'static,
    window: &Window,
    cx: &App,
) {
    ows_ui::files::ask_place(name, window, cx, move |path, window, cx| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        aside(
            window,
            cx,
            move |api| std::fs::write(&path, get(api)?).map_err(unwritten),
            move |(), window, cx| {
                toast(
                    cx.text_with("mail.files.saved", &[("name", name.into())]),
                    window,
                    cx,
                );
            },
        );
    });
}

impl Wanted {
    fn save(&self, window: &Window, cx: &App) {
        let file = self.clone();
        save(&self.name, move |api| Ok(file.get(api)?.1), window, cx);
    }

    /// Opens a document, a sound or a film in the computer's own viewer.
    fn view(&self, window: &Window, cx: &App) {
        let file = self.clone();
        aside(
            window,
            cx,
            // The viewer reads the file for as long as it likes: the system clears the folder away later.
            move |api| file.keep(&folder()?.keep(), api),
            |path, _, cx| ows_ui::files::view(&path, cx),
        );
    }
    fn keep(&self, folder: &Path, api: &Api) -> Answer<PathBuf> {
        let path = folder.join(ows_ui::files::plain(&self.name));
        std::fs::write(&path, self.get(api)?.1).map_err(unwritten)?;
        Ok(path)
    }
}
/// A folder of its own that only the person can read, for a file on its way.
fn folder() -> Answer<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix("open-workspace-")
        .tempdir()
        .map_err(unwritten)
}

/// The files under a message.
pub fn draw(files: &[&Attachment], key: &Key, cx: &App) -> Option<Div> {
    if files.is_empty() {
        return None;
    }
    let paint = cx.paint();
    let chips = files.iter().map(|file| {
        let wanted = Wanted::of(key, file);
        let (looked, seen, saved) = (wanted.clone(), wanted.clone(), wanted.clone());
        let given = [("name", (&file.name).into())];
        let read = cx.text_with("mail.read.openMessage", &given);
        let eye = wanted.is_message().then(|| {
            icon_button("file-read", "visibility", read.clone())
                .on_click(move |_, window, cx| look(seen.clone(), window, cx))
                .named(format!("file-read {}", file.name))
        });
        let save = icon_button(
            "file-save",
            "download",
            cx.text_with("mail.web.download", &given),
        )
        .on_click(move |_, window, cx| saved.save(window, cx))
        .named(format!("file-save {}", file.name));
        row()
            .id(SharedString::from(file.blob_id.clone()))
            .relative()
            .max_w(px(280.))
            .h(px(48.))
            .ps(px(12.))
            .pe(px(8.))
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(read)
            .hover(|chip| chip.bg(paint.state_hover))
            .on_click(move |_, window, cx| look(looked.clone(), window, cx))
            .child(mark(wanted.sign(cx), 20., cx))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(file.name.clone())),
            )
            .child(
                quiet(when::size(file.size), cx)
                    .flex_none()
                    .text_color(paint.on_surface_muted),
            )
            .child(
                row()
                    .flex_none()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(eye)
                    .child(save),
            )
            .named(format!("file {}", file.name))
    });
    Some(under(chips.collect::<Vec<_>>()))
}
/// What stands under the words of a message, as many beside each other as there is room for.
fn under(all: Vec<impl IntoElement>) -> Div {
    row().flex_wrap().pt(px(12.)).gap(px(8.)).children(all)
}

/// The workspace's files a message links to, each as the reader may see it now.
pub fn draw_cards(cards: &[Card], cx: &App) -> Option<Div> {
    if cards.is_empty() {
        return None;
    }
    let paint = cx.paint();
    let cards = cards.iter().map(|card| {
        let (icon, color, name) = if card.access == "open" {
            let name = card.name.clone().unwrap_or_default();
            let kind = kind::of(card.kind.as_deref().unwrap_or_default(), &name);
            let (icon, color) = kind::look(kind, cx);
            (icon, color, name.into())
        } else {
            let name = cx.text("mail.card.restricted");
            ("lock", paint.on_surface_muted, name)
        };
        let link = card.link.clone();
        column()
            .id(SharedString::from(card.file.clone()))
            .relative()
            .w(px(200.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .overflow_hidden()
            .cursor_pointer()
            .role(Role::Link)
            .aria_label(name.clone())
            .hover(|card| card.border_color(paint.primary))
            .on_click(move |_, window, cx| open_link(&link, window, cx))
            .child(
                row()
                    .h(px(120.))
                    .justify_center()
                    .bg(paint.page)
                    .child(mark((icon, color), 40., cx)),
            )
            .child(
                row()
                    .min_h(px(40.))
                    .px(px(12.))
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(paint.divider_soft)
                    .font_weight(MEDIUM)
                    .child(mark((icon, color), 16., cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .map(|words| match card.access == "open" {
                                true => words.truncate().child(ows_ui::cut::cut(name.clone())),
                                false => words.py(px(6.)).says(name.clone()),
                            }),
                    ),
            )
            .named(format!("card {name}"))
    });
    Some(under(cards.collect::<Vec<_>>()))
}

/// Shows a file over the window.
pub fn look(file: Wanted, window: &mut Window, cx: &mut App) {
    let title: SharedString = file.name.clone().into();
    let given = [("name", (&file.name).into())];
    let (label, saved) = (cx.text_with("mail.web.download", &given), file.clone());
    let look = cx.new(|cx| Look::new(file, cx));
    ows_ui::said::done(window, cx);
    window.open_dialog(cx, move |dialog, window, _| {
        let height = f32::from(ows_ui::frame::inner(window).size.height) - 160.;
        let saved = saved.clone();
        // What saves it stands beside its name, before the cross.
        let head = row()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(ows_ui::cut::cut(title.clone())),
            )
            .child(
                icon_button("look-save", "download", label.clone())
                    .on_click(move |_, window, cx| saved.save(window, cx))
                    .named("look-save"),
            );
        ows_ui::parts::framed(dialog, head, 860.)
            .child(div().h(px(height.clamp(240., 760.))).child(look.clone()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, kind: &str) -> Wanted {
        Wanted {
            mailbox: String::new(),
            message: String::new(),
            attachment: String::new(),
            part: None,
            name: name.into(),
            kind: kind.into(),
        }
    }

    #[test]
    fn a_name_decides_what_may_open_outside() {
        assert!(
            !VIEWED.contains(
                &file("plan.pdf.command", "application/pdf")
                    .extension()
                    .as_str()
            )
        );
        assert!(
            VIEWED.contains(
                &file("Plan.PDF", "application/octet-stream")
                    .extension()
                    .as_str()
            )
        );
    }

    #[test]
    fn a_file_is_shown_by_its_kind() {
        assert!(file("forwarded.eml", "application/octet-stream").is_message());
        assert!(file("numbers.csv", "application/vnd.ms-excel").is_text());
        assert!(!file("page.html", "text/html").is_text());
    }
}
