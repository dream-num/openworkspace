//! An uploaded file is edited in a copy of its own, which the workspace makes from it: the upload stays as it is. The
//! page's `OpenAsCopyDialog`.

use crate::{
    Drive,
    acts::path_of,
    file::{File, editors},
    images,
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*,
    px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_client::Api;
use ows_ui::{
    Answer, Named, Route, Sides, Words, Workspace,
    fields::{panel, problem},
    open,
    parts::{Waits, bare, button, column, field, input, row},
    radio::Radio,
    said::{Kind, Said},
    work,
};
use serde_json::{Value, json};

/// "Edit in Docs (create copy)".
pub fn edit_in(kind: &str, cx: &App) -> SharedString {
    let app = cx.text(&format!("drive.app.{kind}"));
    cx.text_with("drive.preview.editAsCopy", &[("app", app.as_ref().into())])
}

/// Asks for the name of the copy an uploaded file is edited in, makes it and opens it. The upload stays as it is.
pub fn ask_for_copy(file: &File, kind: &'static str, window: &mut Window, cx: &mut App) {
    let file = file.clone();
    let view = cx.new(|cx| Copying::new(file, kind, window, cx));
    panel(
        |cx| cx.text("drive.copyDialog.title"),
        460.,
        view,
        window,
        cx,
    );
}

impl Drive {
    /// Says of a file that was just sent that it stays as it is, and offers a copy to edit where an editor can make one.
    pub fn offer_a_copy(&self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = editors(file, cx).first().copied() else {
            return;
        };
        let name = [("name", file.name.as_str().into())];
        let text = cx.text_with("drive.uploadToast.originalKept", &name);
        let (view, file) = (cx.entity().downgrade(), file.clone());
        let copied = file.clone();
        let mut said = Said::new(Kind::Done, text).action(
            cx.text("drive.uploadToast.preview"),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| this.open_file(&file, window, cx));
            },
        );
        if copied.capabilities.can_duplicate {
            let words = cx.text("drive.uploadToast.editCopy");
            said = said.action(words, move |window, cx| {
                ask_for_copy(&copied, kind, window, cx);
            });
        }
        // It says what the line of the transfer says, and would stand over it.
        if self.transfers.read(cx).were_all_sent() {
            self.transfers
                .update(cx, |transfers, cx| transfers.close(cx));
        }
        said.say(window, cx);
    }
}

/// Makes a file of an app from an uploaded one, and answers its id.
pub fn copy_as(api: &Api, file: &File, wish: &Value, name: &str) -> Answer<String> {
    let path = format!("{}/conversion", path_of(&file.id));
    let made: File = api.post(&path, wish)?;
    if made.name != name {
        api.patch::<Value>(&path_of(&made.id), &json!({ "name": name }))?;
    }
    Ok(made.id)
}

struct Copying {
    file: File,
    kind: &'static str,
    name: Entity<InputState>,
    busy: bool,
    problem: Option<SharedString>,
}
impl Copying {
    fn new(file: File, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let stem = file
            .name
            .rsplit_once('.')
            .map_or(file.name.as_str(), |(stem, _)| stem)
            .to_owned();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(stem));
        cx.subscribe_in(&name, window, |this: &mut Self, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.make(window, cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            file,
            kind,
            name,
            busy: false,
            problem: None,
        }
    }
    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() || self.busy {
            return;
        }
        let (file, kind) = (self.file.clone(), self.kind);
        (self.busy, self.problem) = (true, None);
        let (api, vectors) = (Workspace::of(cx).api.clone(), cx.svg_renderer());
        // A picture is looked at first, and some are read by a service of the workspace, which takes its time.
        let made = work::apart(move || match kind {
            "image" => images::make(&api, &file, &name, &vectors),
            _ => copy_as(&api, &file, &json!({ "kind": kind }), &name).map(Ok),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = made.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match answer {
                    Ok(Ok(id)) => {
                        window.close_dialog(cx);
                        open(Route::of(["file", &id]), window, cx);
                    }
                    Ok(Err(why)) => this.problem = Some(cx.text(why)),
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
impl Render for Copying {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = cx.text(&format!("drive.app.{}", self.kind));
        let name = self.file.name.as_str();
        let body = cx.text_with(
            "drive.copyDialog.body",
            &[("name", name.into()), ("app", app.as_ref().into())],
        );
        let kinds = editors(&self.file, cx);
        let empty = self.name.read(cx).value().trim().is_empty();
        let choices: Vec<_> = kinds
            .iter()
            .map(|kind| {
                Radio::new(*kind)
                    .label(cx.text(&format!("drive.app.{kind}")))
                    .checked(*kind == self.kind)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.kind = kind;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .zip(kinds)
            .map(|(radio, kind)| {
                div()
                    .relative()
                    .child(radio)
                    .named(format!("copy-to {kind}"))
            })
            .collect();
        column()
            .gap(px(14.))
            .child(div().says(body))
            .child(field(
                cx.text("drive.copyDialog.nameLabel"),
                div()
                    .relative()
                    .child(input(&self.name, cx))
                    .named("copy-name"),
                cx,
            ))
            .when(kinds.len() > 1, |form| {
                form.child(field(
                    cx.text("drive.copyDialog.appLabel"),
                    row().gap(px(16.)).children(choices),
                    cx,
                ))
            })
            .children(self.problem.clone().map(|text| problem(text, cx)))
            .child(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(
                        bare(button("cancel"), cx)
                            .label(cx.text("drive.approvals.cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .named("cancel"),
                    )
                    .child(
                        button("make-copy")
                            .primary()
                            .label(cx.text(if self.busy {
                                "drive.copyDialog.creating"
                            } else {
                                "drive.copyDialog.confirm"
                            }))
                            .waits(self.busy || empty, cx)
                            .on_click(cx.listener(|this, _, window, cx| this.make(window, cx)))
                            .named("make-copy"),
                    ),
            )
    }
}
