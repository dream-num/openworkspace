//! What a file that was found is, by its mark and in words, and the types of files to choose from. The page's `FileMark`
//! and `otherTypes` in `platform/client-core/src/SearchControls.tsx`.

use crate::search::files::File;
use gpui::{AnyElement, App, SharedString, prelude::*, px};
use ows_ui::{
    Paints, Words, Workspace,
    kind::{mark, of, of_media},
    parts::symbol,
};

/// What each app of the workspace makes, by the module that has it on.
const MADE: [(&str, &str); 9] = [
    ("doc", "office"),
    ("smartdoc", "office"),
    ("sheet", "office"),
    ("slide", "office"),
    ("base", "office"),
    ("board", "office"),
    ("pdf", "office"),
    ("form", "forms"),
    ("site", "sites"),
];
/// The other types, which no app makes, with the icons they have.
const OTHERS: [(&str, &str); 6] = [
    ("image", "image"),
    ("video", "videocam"),
    ("audio", "audio_file"),
    ("archive", "folder_zip"),
    ("folder", "folder-fill"),
    ("file", "draft"),
];
/// The other kinds of files that have a name.
const NAMED: [&str; 4] = ["flow", "image", "project", "recording"];

/// The formats of files whose names do not say them.
const MEDIA: [(&str, &str); 21] = [
    (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xlsx",
    ),
    ("application/vnd.ms-excel", "xls"),
    (
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "docx",
    ),
    ("application/msword", "doc"),
    (
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "pptx",
    ),
    ("application/vnd.ms-powerpoint", "ppt"),
    ("text/csv", "csv"),
    ("text/markdown", "md"),
    ("text/plain", "txt"),
    ("text/html", "html"),
    ("text/calendar", "ics"),
    ("application/pdf", "pdf"),
    ("application/json", "json"),
    ("application/zip", "zip"),
    ("image/svg+xml", "svg"),
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("video/mp4", "mp4"),
    ("video/quicktime", "mov"),
    ("audio/mpeg", "mp3"),
];

/// The types a search can be narrowed to, in the order of the page's menu.
pub fn types(cx: &App) -> Vec<&'static str> {
    let workspace = Workspace::of(cx);
    let made = MADE.iter().filter(|(_, module)| workspace.has(module));
    let made = made.map(|(kind, _)| *kind);
    made.chain(OTHERS.iter().map(|(kind, _)| *kind)).collect()
}
/// What the files of a type are called.
pub fn plural(kind: &str, cx: &App) -> SharedString {
    cx.text(&format!("knowledge.types.{kind}"))
}
/// The mark of a type.
pub fn mark_of(kind: &str, size: f32, cx: &App) -> AnyElement {
    let kind = if kind == "project" { "folder" } else { kind };
    match OTHERS.iter().find(|(other, _)| *other == kind) {
        Some((_, icon)) => symbol(icon).size(px(size)).flex_none().into_any_element(),
        None => mark(kind, size, cx),
    }
}

/// The mark of a file: an uploaded one has the picture of its format.
pub fn mark_of_file(file: &File, size: f32, cx: &App) -> AnyElement {
    if file.is_upload() {
        return mark(of_media(file.media(), &file.name), size, cx);
    }
    gpui::div()
        .flex_none()
        .text_color(cx.paint().on_surface)
        .child(mark_of(&file.kind, size, cx))
        .into_any_element()
}
/// What a file is, in words: an uploaded one is its format, `DOCX`. None where nobody knows it.
pub fn name(file: &File, cx: &App) -> Option<SharedString> {
    if file.is_upload() {
        return format(file).map(|format| format.to_uppercase().into());
    }
    let kind = file.kind.as_str();
    let named = MADE.iter().any(|(made, _)| *made == kind) || kind == "folder";
    let named = named || NAMED.contains(&kind);
    Some(cx.text(&if named {
        format!("knowledge.kind.{kind}")
    } else {
        "knowledge.kind.file".to_owned()
    }))
}
fn format(file: &File) -> Option<String> {
    let end = file.extension();
    if file.name.to_lowercase().ends_with(".tar.gz") {
        return Some("tar.gz".into());
    }
    // What the marks know is a format.
    if !end.is_empty() && of("upload", &file.name) != of("upload", "") {
        return Some(end);
    }
    let media = file.media().split(';').next().unwrap_or_default().trim();
    let known = MEDIA.iter().find(|(known, _)| *known == media);
    known.map(|(_, format)| (*format).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_is_called_by_its_format() {
        let of = |name: &str, media: &str| {
            format(&File {
                name: name.into(),
                media_type: Some(media.into()),
                ..File::default()
            })
        };
        assert_eq!(of("Plan.DOCX", "").as_deref(), Some("docx"));
        assert_eq!(of("logs.tar.gz", "").as_deref(), Some("tar.gz"));
        assert_eq!(of("scan", "application/pdf").as_deref(), Some("pdf"));
        assert_eq!(
            of("notes.v2", "text/plain; charset=utf-8").as_deref(),
            Some("txt")
        );
        assert_eq!(of("model.blend", "application/octet-stream"), None);
    }
}
