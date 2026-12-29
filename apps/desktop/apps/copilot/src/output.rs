//! A file the assistant made or changed, as it is now: its name, its cover, whether the work is a draft still, and the
//! ways to take it along (`modules/copilot/client/OutputFile.tsx`). What the person may no longer read is not shown.

use crate::{attach, forward};
use gpui::{
    AnyElement, App, AvailableSpace, ClipboardItem, Context, IntoElement, ObjectFit, ParentElement,
    Render, Role, SharedString, Styled, Subscription, Transformation, Window, div, prelude::*, px,
    size,
};
use gpui_component::{Disableable, Icon};
use ows_client::{Api, CallError, UNIVER_RELEASE, transfer};
use ows_ui::{
    Answer, Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words, files, kind, open,
    parts::{button, column, icon_button, quiet, row, symbol, tiny_icon_button, toast, tonal},
    picture::picture,
    workspace::Workspace,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

/// How high a preview is: of a file by itself, and of one among others.
const HIGH: f32 = 168.;
const LOW: f32 = 114.;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct File {
    name: String,
    kind: String,
    size: Option<i64>,
    trashed_at: Option<f64>,
    protected: bool,
    capabilities: May,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct May {
    can_download: bool,
}
/// A draft beside the file: the file itself is unchanged until it is taken over.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Draft {
    id: String,
    state: String,
    can_read: bool,
    sibling_conflict: Value,
    pending_change_id: Option<String>,
}
#[derive(Clone, Debug)]
struct Found {
    file: File,
    draft: Option<Draft>,
    /// Whether its content may leave the workspace, and be shown outside of its editor.
    leaves: bool,
}

pub struct Output {
    id: String,
    worktree: Option<String>,
    /// Whether it stands among others, where there is less room.
    among: bool,
    read: Loaded<Option<Found>>,
    saving: bool,
    wrong: Option<SharedString>,
    _changed: Subscription,
}

/// Whether a label on the file keeps its content where it is.
fn is_kept(labels: &Value) -> bool {
    let labels = labels.as_array().into_iter().flatten();
    let mut rules = labels.map(|label| &label["rules"]);
    rules.any(|rules| rules["noDownload"] == true || rules["noPreview"] == true)
}

fn find(api: &Api, id: &str, worktree: Option<&str>) -> Answer<Option<Found>> {
    let file: File = api.get(&format!("/workspace-api/files/{id}"))?;
    if file.trashed_at.is_some() {
        return Ok(None);
    }
    let draft = match worktree {
        Some(worktree) => {
            let input = json!({ "id": id, "worktree": worktree });
            let draft = api.call_value("office.worktree.get", &input)?;
            Some(serde_json::from_value::<Draft>(draft).unwrap_or_default())
        }
        None => None,
    };
    if draft.as_ref().is_some_and(|draft| !draft.can_read) {
        return Ok(None);
    }
    let labels = || api.call_value("drive.file.label.list", &json!({ "id": id }));
    let leaves = !file.protected
        && file.capabilities.can_download
        && labels().is_ok_and(|labels| !is_kept(&labels));
    Ok(Some(Found {
        file,
        draft,
        leaves,
    }))
}

/// How a file is kept on this computer. What the workspace edits itself comes as its portable copy.
fn name_on_disk(file: &File) -> String {
    match file.kind.as_str() {
        "upload" => file.name.clone(),
        _ => format!("{}.univer.json", file.name),
    }
}

/// What came of taking a file along.
enum Taken {
    Saved,
    Denied,
    Empty,
}
fn save(api: &Api, id: &str, to: &Path) -> Answer<Taken> {
    // Who may take it can have changed while the card stood there.
    let Some(found) = find(api, id, None)?.filter(|found| found.leaves) else {
        return Ok(Taken::Denied);
    };
    let (route, file) = (transfer::content_of(id), found.file);
    if file.kind == "upload" {
        transfer::download(api, &route, to, |_, _| true)?;
        return Ok(Taken::Saved);
    }
    let data: Value = api.get(&route)?;
    if data.is_null() {
        return Ok(Taken::Empty);
    }
    let copy = json!({ "sdk": UNIVER_RELEASE, "kind": file.kind, "name": file.name, "data": data });
    let words = serde_json::to_vec_pretty(&copy).unwrap_or_default();
    std::fs::write(to, words).map_err(|error| CallError::Unreadable(error.to_string()))?;
    Ok(Taken::Saved)
}

impl Output {
    pub fn new(id: String, worktree: Option<String>, among: bool, cx: &mut Context<Self>) -> Self {
        let kinds = &[
            "files.file.",
            "authorization.",
            "drive.label.",
            "drive.file.label.",
            "office.worktree.",
        ];
        let mut this = Self {
            id,
            worktree,
            among,
            read: Loaded::Waiting,
            saving: false,
            wrong: None,
            _changed: cx.follow(kinds, Self::read),
        };
        this.read(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let (id, worktree) = (self.id.clone(), self.worktree.clone());
        cx.work(
            move |api| find(&api, &id, worktree.as_deref()),
            // A file that is gone, or no longer the person's to read, is said to be unavailable either way.
            |this, answer, cx| {
                this.read = Loaded::Ready(answer.unwrap_or(None));
                cx.notify();
            },
        );
    }

    fn save(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        self.wrong = None;
        cx.notify();
        files::place(&name_on_disk(file), window, cx, |this, path, window, cx| {
            this.saving = true;
            cx.notify();
            let id = this.id.clone();
            cx.work_in(
                window,
                move |api| save(&api, &id, &path),
                |this, answer, window, cx| {
                    this.saving = false;
                    let wrong = match answer {
                        Ok(Taken::Saved) => {
                            toast(cx.text("copilot.downloaded"), window, cx);
                            None
                        }
                        Ok(Taken::Denied) => {
                            this.read(cx);
                            Some("copilot.output.denied")
                        }
                        Ok(Taken::Empty) => Some("copilot.output.empty"),
                        Err(_) => Some("copilot.output.failed"),
                    };
                    this.wrong = wrong.map(|wrong| cx.text(wrong));
                    cx.notify();
                },
            );
        });
    }

    /// The first page of the file, or its sign while there is no picture of it.
    fn preview(
        &self,
        found: &Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !found.leaves {
            return None;
        }
        let paint = cx.paint();
        let file = &found.file;
        let worktree = found.draft.as_ref().map(|draft| &draft.id);
        let worktree = worktree.map(|id| format!("?worktree={id}"));
        let path = format!(
            "/workspace-api/files/{}/cover{}",
            self.id,
            worktree.clone().unwrap_or_default()
        );
        let high = if self.among { LOW } else { HIGH };
        let cover = picture(&path, window, cx).and_then(|shown| {
            let (wide, tall) = size_of(&path, window, cx)?;
            let whole = matches!(
                kind::of(&file.kind, &file.name),
                "slide" | "board" | "file-slide"
            ) || kind::of(&file.kind, &file.name) == "file-pdf" && wide > tall;
            Some((shown, wide / tall, whole))
        });
        // A draft's picture is private, and nothing stands for it.
        if cover.is_none() && worktree.is_some() {
            return None;
        }
        let frame = div()
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant);
        Some(match cover {
            Some((shown, _, true)) => frame
                .bg(paint.surface_container_low)
                .aspect_ratio(16. / 9.)
                .child(shown.size_full().object_fit(ObjectFit::Contain))
                .into_any_element(),
            Some((shown, shape, false)) => {
                let page = div().w_full().flex_none().aspect_ratio(shape);
                // The frame around it cuts its corners off straight.
                let shown = shown.size_full().rounded_t(px(7.));
                frame
                    .h(px(high + 2.))
                    .child(page.child(shown))
                    .into_any_element()
            }
            None => frame
                .h(px(high + 2.))
                .items_center()
                .justify_center()
                .bg(paint.surface_container_low)
                .child(attach::sign(&file.name, &file.kind, 48., cx))
                .into_any_element(),
        })
    }
}

/// How large a picture is by itself.
fn size_of(path: &str, window: &mut Window, cx: &mut App) -> Option<(f32, f32)> {
    let mut drawn = picture(path, window, cx)?.into_any_element();
    let size = drawn.layout_as_root(AvailableSpace::min_size(), window, cx);
    let (wide, high) = (f32::from(size.width), f32::from(size.height));
    (wide >= 1. && high >= 1.).then_some((wide, high))
}

impl Render for Output {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let word = |id: &str, cx: &mut Context<Self>| quiet(cx.text(id), cx).into_any_element();
        let found = match &self.read {
            Loaded::Ready(Some(found)) => found.clone(),
            Loaded::Ready(None) => return word("copilot.output.unavailable", cx),
            _ => return word("copilot.loading", cx),
        };
        let mut found = found;
        found.draft = found.draft.filter(|draft| draft.state != "merged");
        let (file, draft) = (found.file.clone(), found.draft.clone());
        let is = |state: &str| draft.as_ref().is_some_and(|draft| draft.state == state);
        if is("discarded") {
            return word("copilot.output.discarded", cx);
        }
        let paint = cx.paint();
        let approvals = || Route::of(["copilot", "approvals"]);
        let to = match &draft {
            Some(_) if is("submitted") => approvals(),
            Some(draft) => Route::of(["file", &self.id, "worktree", &draft.id]),
            None => Route::of(["file", &self.id]),
        };
        let lead = match &draft {
            Some(draft) if !matches!(draft.sibling_conflict, Value::Null | Value::Bool(false)) => {
                cx.text("copilot.output.conflict")
            }
            Some(_) if is("submitted") => cx.text("copilot.output.submitted"),
            Some(_) => cx.text("copilot.output.draft"),
            None => attach::meta(&file.name, &file.kind, file.size, cx),
        };
        let preview = self.preview(&found, window, cx);
        let name = file.name.clone();
        let link = format!("{}/{}", Workspace::of(cx).api.address(), to);
        let copy_words = cx.text_with("copilot.copyLink", &[("name", (&name).into())]);
        let copy = draft.is_none().then(|| {
            let button = tiny_icon_button("copy-output", "content_copy", copy_words).on_click(
                move |_, window, cx| {
                    cx.stop_propagation();
                    cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                    toast(cx.text("copilot.linkCopied"), window, cx);
                },
            );
            div()
                .opacity(0.)
                .group_hover("output", |button| button.opacity(1.))
                .child(button.named("copy-output"))
        });
        let head = row()
            .gap(px(10.))
            .child(attach::sign(&file.name, &file.kind, 24., cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(20.))
                    .child(
                        div()
                            .font_weight(MEDIUM)
                            .line_clamp(if self.among { 2 } else { 6 })
                            .text_ellipsis()
                            .says(file.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(paint.on_surface_variant)
                            .says(lead),
                    ),
            )
            .children(copy)
            .children((draft.is_some()).then(|| {
                symbol("open_in_new")
                    .size(px(18.))
                    .flex_none()
                    .text_color(paint.on_surface_variant)
            }));
        let opens = column()
            .id("open")
            .relative()
            .role(Role::Link)
            .aria_label(cx.text_with("copilot.attachments.openFile", &[("name", (&name).into())]))
            .tab_index(0)
            .gap(px(12.))
            .p(px(12.))
            .cursor_pointer()
            .hover(|part| part.bg(paint.surface_container_low))
            .child(head)
            .children(preview)
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named(format!("output {name}"));
        let mut actions: Vec<AnyElement> = vec![];
        if let Some(draft) = &draft {
            if !is("submitted") && draft.pending_change_id.is_some() {
                let review = tonal(button("review-output"), cx)
                    .label(cx.text("copilot.reference.review"))
                    .on_click(move |_, window, cx| open(approvals(), window, cx));
                actions.push(review.named("review-output").into_any_element());
            }
        } else {
            // A site and a form keep their content where no portable copy holds it.
            if found.leaves && file.kind != "site" && file.kind != "form" {
                let (icon, words) = match self.saving {
                    true => ("progress_activity", "copilot.output.downloading"),
                    false => ("download", "copilot.output.download"),
                };
                let file = file.clone();
                let save = icon_button("save-output", icon, cx.text(words))
                    .size(px(36.))
                    .icon(act(icon, cx))
                    .disabled(self.saving)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.save(&file, window, cx);
                    }));
                actions.push(save.named("save-output").into_any_element());
            }
            if Workspace::of(cx).modules.contains("chat") {
                let given = attach::File {
                    id: self.id.clone(),
                    name: file.name.clone(),
                    kind: file.kind.clone(),
                };
                let forward =
                    icon_button("forward-output", "reply", cx.text("copilot.output.chat"))
                        .size(px(36.))
                        .icon(act("reply", cx).transform(Transformation::scale(size(-1., 1.))))
                        .on_click(move |_, window, cx| forward::ask(given.clone(), window, cx));
                actions.push(forward.named("forward-output").into_any_element());
            }
        }
        let wrong = self.wrong.clone().map(|wrong| {
            div()
                .id("output-wrong")
                .role(Role::Alert)
                .px(px(12.))
                .pb(px(12.))
                .text_color(paint.error)
                .child(wrong)
        });
        column()
            .group("output")
            .w_full()
            .max_w(px(424.))
            .overflow_hidden()
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(12.))
            .child(opens)
            .when(!actions.is_empty(), |card| {
                let actions = row()
                    .justify_to_end()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(actions);
                card.child(actions.px(px(8.)).pb(px(8.)))
            })
            .children(wrong)
            .into_any_element()
    }
}

/// The sign of what can be done with the file. A reply the other way round sends it on.
fn act(icon: &str, cx: &App) -> Icon {
    symbol(icon)
        .min_size(px(20.))
        .text_color(cx.paint().on_surface_variant)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_can_keep_a_file_where_it_is() {
        assert!(!is_kept(&json!([])));
        assert!(!is_kept(&json!([{ "name": "Internal" }, { "rules": {} }])));
        assert!(is_kept(&json!([{ "rules": { "noDownload": true } }])));
        assert!(is_kept(
            &json!([{ "rules": {} }, { "rules": { "noPreview": true } }])
        ));
    }
    #[test]
    fn a_document_is_kept_as_its_portable_copy() {
        let file = |kind: &str, name: &str| File {
            kind: kind.into(),
            name: name.into(),
            ..Default::default()
        };
        assert_eq!(name_on_disk(&file("sheet", "Budget")), "Budget.univer.json");
        assert_eq!(name_on_disk(&file("upload", "a.pdf")), "a.pdf");
    }
}
