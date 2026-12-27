//! A picture of the person's own for the desk: one of their Drive, or one from this computer, which goes to the desk's
//! own place in their Drive first.

use super::{looks::Looks, scene::LARGEST, state::Own};
use gpui::{AppContext, Context, Window, div, prelude::*, px};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_api::workbench::{UploadPrepare, UploadPrepareInput};
use ows_client::{
    Api, CallError,
    api::Answer,
    transfer::{Destination, media_type, upload},
};
use ows_ui::{
    Calls, Named, Words,
    drive::Shelf,
    files,
    parts::{Waits, bare, button, framed, glyph, row, toast_note},
    route::encode,
};
use serde::Deserialize;
use std::path::PathBuf;

/// The kinds of picture that every client can show.
fn is_picture(name: &str) -> bool {
    matches!(
        media_type(name),
        Some("image/jpeg" | "image/png" | "image/webp")
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    size: Option<u64>,
    saved_at: Option<f64>,
    created_at: f64,
}
/// What a desk keeps of a picture: which file, and as it is now.
fn read(id: &str, api: &Api) -> Answer<Result<Own, &'static str>> {
    let file: File = api.get(&format!("/workspace-api/files/{}", encode(id)))?;
    if file.size.is_some_and(|size| size > LARGEST) {
        return Ok(Err("tooLarge"));
    }
    Ok(Ok(Own {
        file: id.to_owned(),
        version: file.saved_at.unwrap_or(file.created_at) as i64,
    }))
}
fn send(path: &std::path::Path, api: &Api) -> Answer<Result<Own, &'static str>> {
    let size = std::fs::metadata(path).map(|file| file.len());
    if size.is_ok_and(|size| size > LARGEST) {
        return Ok(Err("tooLarge"));
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let folder = api.call::<UploadPrepare>(&UploadPrepareInput {})?.folder;
    let to = Destination {
        media_type: name.as_deref().and_then(media_type).map(str::to_owned),
        name,
        folder: Some(folder),
        ..Destination::default()
    };
    let sent = upload(api, path, &to, |_, _| true)?;
    let Some(id) = sent else {
        return Err(CallError::Unreadable(path.display().to_string()));
    };
    read(&id, api)
}

impl Looks {
    pub(super) fn ask_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shelf = cx.new(|cx| {
            Shelf::new(false, &["upload"], vec![], window, cx).named_as("image", is_picture)
        });
        let title = cx.text("workbench.desk.pickTitle");
        let this = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let chosen = shelf.read(cx).chosen().first().map(|file| file.id.clone());
            let (sends, takes) = (this.clone(), this.clone());
            let from_here = button("picture-upload")
                .icon(glyph("upload"))
                .label(cx.text("workbench.desk.upload"))
                .on_click(move |_, window, cx| {
                    sends.update(cx, |this, cx| this.ask_computer(window, cx));
                });
            let choose = button("confirm")
                .primary()
                .label(cx.text("ui.choose"))
                .waits(chosen.is_none(), cx)
                .on_click(move |_, window, cx| {
                    let Some(id) = chosen.clone() else {
                        return;
                    };
                    window.close_dialog(cx);
                    takes.update(cx, |this, cx| {
                        this.take_from(move |api| read(&id, &api), window, cx);
                    });
                });
            let cancel = bare(button("cancel"), cx)
                .label(cx.text("ui.cancel"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            framed(dialog, title.clone(), 560.)
                .child(shelf.clone())
                .footer(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .child(from_here.named("picture-upload"))
                        .child(div().flex_1())
                        .child(cancel.named("cancel"))
                        .child(choose.named("confirm")),
                )
        });
    }
    fn ask_computer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(false, window, cx, |this, mut paths, window, cx| {
            if let Some(path) = paths.pop() {
                window.close_dialog(cx);
                this.send(path, window, cx);
            }
        });
    }
    /// Sends a picture of this computer, and stands the desk on it.
    pub(super) fn send(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let named = path
            .file_name()
            .is_some_and(|name| is_picture(&name.to_string_lossy()));
        if !named {
            self.refusal = Some("unreadable");
            cx.notify();
            return;
        }
        self.take_from(move |api| send(&path, &api), window, cx);
    }
    fn take_from(
        &mut self,
        from: impl FnOnce(Api) -> Answer<Result<Own, &'static str>> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sending = true;
        self.refusal = None;
        cx.notify();
        cx.work_in(window, from, |this, picture, window, cx| {
            this.sending = false;
            match picture {
                Ok(Ok(own)) => this.pick(own, cx),
                Ok(Err(refusal)) => this.refusal = Some(refusal),
                Err(error) => toast_note(cx.problem(&error), window, cx),
            }
            cx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_every_client_shows_are_offered() {
        for name in ["a.jpg", "b.JPEG", "c.png", "d.webp"] {
            assert!(is_picture(name), "{name}");
        }
        for name in ["a.gif", "b.svg", "c.heic", "d.pdf", "e"] {
            assert!(!is_picture(name), "{name}");
        }
    }
}
