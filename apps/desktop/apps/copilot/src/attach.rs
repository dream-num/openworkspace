//! Files on their way into a question: chosen, pasted, dropped, or taken from Drive. They are sent to the workspace
//! at once, into the conversation's own folder of the person's Drive, and the question waits for them.

use crate::{composer::Composer, drive};
use gpui::{
    AnyElement, App, ClickEvent, Context, Image, Img, IntoElement, ObjectFit, ParentElement, Role,
    SharedString, Styled, Window, div, img, prelude::*, px,
};
use gpui_component::{Sizable, spinner::Spinner};
use ows_api::copilot;
use ows_client::{
    CallError,
    transfer::{self, Destination, media_type},
};
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, When, Words, Workspace, files, kind,
    parts::{column, row, symbol, tiny_button, toast_note, toast_problem},
    picture::picture,
    pieces::soft_tile,
    when, work,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

/// As many as one question carries.
pub const MOST: usize = 10;

/// A file of the workspace, by what the person knows it by.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Default)]
struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    stop: AtomicBool,
}
enum Step {
    Going(Arc<Progress>),
    There(String),
    Failed(CallError),
}
pub struct Attached {
    key: u64,
    name: String,
    kind: String,
    /// Where it lies on this computer. One from Drive has none.
    path: Option<PathBuf>,
    size: u64,
    step: Step,
}
impl Attached {
    /// One that is in the workspace already.
    pub fn there(file: File) -> Self {
        Self {
            key: key(),
            name: file.name,
            kind: file.kind,
            path: None,
            size: 0,
            step: Step::There(file.id),
        }
    }
    pub fn ready(&self) -> Option<File> {
        let Step::There(id) = &self.step else {
            return None;
        };
        Some(File {
            id: id.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
        })
    }
}
impl Drop for Attached {
    fn drop(&mut self) {
        if let Step::Going(progress) = &self.step {
            progress.stop.store(true, Relaxed);
        }
    }
}
fn key() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

/// The icon of a file, by its kind in Drive and the end of its name.
pub fn icon_of(name: &str, kind: &str) -> &'static str {
    let end = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match (kind, end.as_str()) {
        ("folder", _) => "folder",
        ("sheet", _) | (_, "xlsx" | "xls" | "csv") => "table_chart",
        ("slide", _) | (_, "pptx" | "ppt") => "slideshow",
        ("doc", _) | (_, "docx" | "doc" | "md" | "txt") => "description",
        (_, "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg") => "image",
        (_, "pdf") => "picture_as_pdf",
        _ => "draft",
    }
}

/// What a file is, and how large: `attachmentMeta` of the page.
pub fn meta(name: &str, kind: &str, size: Option<i64>, cx: &App) -> SharedString {
    if !matches!(kind, "" | "upload" | "file") {
        let named = cx.language().text_if(&format!("copilot.fileKind.{kind}"));
        if let Some(named) = named {
            return named;
        }
    }
    let end = name.rsplit_once('.').map(|(_, end)| end.to_uppercase());
    let label: SharedString = match end.filter(|end| !end.is_empty()) {
        Some(end) => end.into(),
        None => cx.text("copilot.attachments.file"),
    };
    match size.filter(|size| *size >= 0) {
        Some(size) => format!("{label} \u{b7} {}", when::size(size)).into(),
        None => label,
    }
}
/// The sign of a file: on a tile for what an app of the workspace made, and by its format for what was uploaded. In a
/// line or a small card there is no room for the tile.
pub fn sign(name: &str, kind: &str, size: f32, cx: &App) -> AnyElement {
    let of = kind::of(kind, name);
    if size <= 20. || matches!(kind, "" | "upload" | "file") {
        return kind::mark(of, size, cx);
    }
    let (sign, color) = kind::look(of, cx);
    soft_tile(sign, color, size, cx).into_any_element()
}

impl Composer {
    pub fn ask_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(true, window, cx, Self::attach);
    }

    /// Files of Drive, chosen in a dialog.
    pub fn ask_drive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        let room = MOST.saturating_sub(self.files.len());
        drive::choose(
            room,
            move |files, window, cx| {
                _ = view.update(cx, |this, cx| this.take_files(files, window, cx));
            },
            window,
            cx,
        );
    }

    pub fn take_files(&mut self, files: Vec<File>, window: &mut Window, cx: &mut Context<Self>) {
        for file in files {
            let known = |one: &Attached| one.ready().is_some_and(|one| one.id == file.id);
            if self.files.len() < MOST && !self.files.iter().any(known) {
                self.files.push(Attached::there(file));
            }
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// A file of Drive by its id, where another app's page leads here to ask about it.
    pub fn take_file(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let path = format!("/workspace-api/files/{id}");
        cx.work_in(
            window,
            move |api| api.get::<Value>(&path),
            |this, answer: Answer<Value>, window, cx| match answer {
                Ok(file) => {
                    let text = |name: &str| file[name].as_str().unwrap_or_default().to_owned();
                    let file = File {
                        id: text("id"),
                        name: text("name"),
                        kind: text("kind"),
                    };
                    this.take_files(vec![file], window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            },
        );
    }

    pub fn attach(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let named = paths.into_iter().filter(|path| path.is_file()).map(|path| {
            let name = path.file_name().unwrap_or_default();
            (name.to_string_lossy().into_owned(), path)
        });
        let named = named.collect();
        self.add_files(named, window, cx);
    }

    /// Pictures from the clipboard have no file yet. Answers how many there were.
    pub fn attach_pictures(
        &mut self,
        pictures: &[Image],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let folder = std::env::temp_dir().join("open-workspace-pasted");
        let label = cx.text("copilot.attachments.pastedImage");
        let stamp = cx.clock().now().strftime("%Y-%m-%d %H.%M.%S").to_string();
        let named = pictures.iter().enumerate().filter_map(|(at, picture)| {
            let end = picture.format().extension();
            let more = if at > 0 {
                format!(" ({})", at + 1)
            } else {
                String::new()
            };
            let name = format!("{label} {stamp}{more}.{end}");
            let path = folder.join(format!("{}-{name}", key()));
            std::fs::create_dir_all(&folder).ok()?;
            std::fs::write(&path, picture.bytes()).ok()?;
            Some((name, path))
        });
        let named: Vec<_> = named.collect();
        let count = named.len();
        self.add_files(named, window, cx);
        count
    }

    fn add_files(
        &mut self,
        files: Vec<(String, PathBuf)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if files.is_empty() {
            return;
        }
        if let Some(why) = self.closed_to_files(cx) {
            return toast_note(why, window, cx);
        }
        let room = MOST - self.files.len().min(MOST);
        if files.len() > room {
            let most = [("max", MOST.into())];
            toast_note(
                cx.text_with("copilot.attachments.maxTrimmed", &most),
                window,
                cx,
            );
        }
        for (name, path) in files.into_iter().take(room) {
            let size = path.metadata().map_or(0, |about| about.len());
            let mut file = Attached {
                key: key(),
                name,
                kind: "upload".into(),
                path: Some(path),
                size,
                step: Step::Going(Arc::default()),
            };
            self.start_file(&mut file, cx);
            self.files.push(file);
        }
        self.focus(window, cx);
        cx.notify();
    }

    fn start_file(&self, file: &mut Attached, cx: &mut Context<Self>) {
        let Some(path) = file.path.clone() else {
            return;
        };
        let progress: Arc<Progress> = Arc::default();
        file.step = Step::Going(progress.clone());
        let api = Workspace::of(cx).api.clone();
        let (name, place) = (file.name.clone(), self.place.clone());
        let input = copilot::UploadPrepareInput {
            conversation: self.session.clone(),
        };
        let job = work::apart(move || -> Answer<Option<String>> {
            // The first file of a new conversation gives it its id, and the others wait for that.
            let folder = {
                let mut place = place.lock().unwrap();
                if place.is_none() {
                    *place = Some(api.call::<copilot::UploadPrepare>(&input)?);
                }
                place.as_ref().map(|place| place.folder.clone())
            };
            let to = Destination {
                media_type: media_type(&name).map(str::to_owned),
                name: Some(name),
                folder,
                ..Destination::default()
            };
            transfer::upload(&api, &path, &to, |done, total| {
                progress.done.store(done, Relaxed);
                progress.total.store(total, Relaxed);
                !progress.stop.load(Relaxed)
            })
        });
        let key = file.key;
        cx.spawn(async move |this, cx| {
            let answer = job.await;
            this.update(cx, |this, cx| {
                if let Some(file) = this.files.iter_mut().find(|file| file.key == key) {
                    file.step = match answer {
                        Ok(Ok(Some(id))) => Step::There(id),
                        Ok(Err(error)) => Step::Failed(error),
                        _ => Step::Failed(CallError::Unreadable(String::new())),
                    };
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        // How far it is changes on another thread.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let goes = this.update(cx, |this, cx| {
                    cx.notify();
                    let mut files = this.files.iter();
                    files.any(|file| file.key == key && matches!(file.step, Step::Going(_)))
                });
                if !matches!(goes, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    fn retry_file(&mut self, key: u64, cx: &mut Context<Self>) {
        let Some(at) = self.files.iter().position(|file| file.key == key) else {
            return;
        };
        let mut file = self.files.remove(at);
        self.start_file(&mut file, cx);
        self.files.insert(at, file);
        cx.notify();
    }

    /// The files of the question, with how far each one is (`PendingAttachmentTray`).
    pub fn attached(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.files.is_empty() {
            return None;
        }
        let shown = (0..self.files.len()).map(|at| self.one_attached(at, window, cx));
        let shown: Vec<_> = shown.collect();
        let strip = row().flex_wrap().items_start().gap(px(8.)).p(px(8.));
        Some(strip.children(shown).into_any_element())
    }

    fn one_attached(&self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let file = &self.files[at];
        let (key, name) = (file.key, file.name.clone());
        let named = match &file.step {
            Step::There(_) => format!("attached {name}"),
            Step::Going(_) => format!("sending {name}"),
            Step::Failed(_) => format!("failed {name}"),
        };
        let words = [("name", (&name).into())];
        let words = cx.text_with("copilot.attachments.remove", &words);
        let away = move |size: f32| {
            row()
                .id(("take-out", key))
                .relative()
                .role(Role::Button)
                .aria_label(words.clone())
                .tab_index(0)
                .flex_none()
                .size(px(size))
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .child(symbol("close").size(px(14.)))
        };
        let remove = cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.files.retain(|file| file.key != key);
            cx.notify();
        });
        let of = kind::of(&file.kind, &name);
        if matches!(of, "file-image" | "file-svg")
            && let Some(shown) = file.pictured(window, cx)
        {
            let going = matches!(file.step, Step::Going(_));
            let ink = paint.on_surface;
            let cover = going.then(|| {
                row()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .bg(paint.surface.opacity(0.58))
                    .child(Spinner::new().small())
            });
            let away = away(20.)
                .bg(ink.opacity(0.72))
                .text_color(paint.surface)
                .hover(|away| away.bg(ink))
                .on_click(remove);
            let away = div()
                .absolute()
                .top(px(3.))
                .right(px(3.))
                .opacity(0.)
                .group_hover("thumb", |away| away.opacity(1.))
                .child(away.named(format!("take-out {name}")));
            let shown = shown
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(px(9.));
            return div()
                .id(("thumb", key))
                .group("thumb")
                .relative()
                .flex_none()
                .size(px(56.))
                .overflow_hidden()
                .rounded(px(10.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_container_low)
                .child(shown.when(going, |shown| shown.opacity(0.55)))
                .children(cover)
                .child(away)
                .named(named)
                .into_any_element();
        }
        let failed = matches!(file.step, Step::Failed(_));
        let (icon, lead) = match &file.step {
            Step::Going(_) => {
                let spin = Spinner::new().small().color(paint.primary);
                (
                    spin.into_any_element(),
                    cx.text("copilot.attachments.uploading"),
                )
            }
            Step::There(_) => {
                let size = (file.size > 0).then_some(file.size as i64);
                (
                    sign(&name, &file.kind, 20., cx),
                    meta(&name, &file.kind, size, cx),
                )
            }
            Step::Failed(error) => {
                let sign = symbol("error").size(px(18.)).text_color(paint.error);
                (sign.into_any_element(), cx.problem(error))
            }
        };
        let again = failed.then(|| {
            tiny_button(("again", key))
                .label(cx.text("copilot.attachments.retry"))
                .on_click(cx.listener(move |this, _, _, cx| this.retry_file(key, cx)))
                .named(format!("again {name}"))
        });
        let (ground, edge, ink, quiet) = match failed {
            true => (
                paint.error_container,
                paint.error,
                paint.on_error_container,
                paint.on_error_container,
            ),
            false => (
                paint.surface_container_low,
                paint.outline_variant,
                paint.on_surface,
                paint.on_surface_variant,
            ),
        };
        let away = away(22.)
            .text_color(paint.on_surface_variant)
            .hover(|away| away.bg(paint.surface_hover).text_color(paint.on_surface))
            .on_click(remove);
        row()
            .relative()
            .max_w(px(224.))
            .gap(px(8.))
            .py(px(6.))
            .pl(px(10.))
            .pr(px(6.))
            .rounded(px(12.))
            .border_1()
            .border_color(edge)
            .bg(ground)
            .text_color(ink)
            .child(row().flex_none().size(px(24.)).justify_center().child(icon))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(MEDIUM)
                            .child(ows_ui::cut::cut(name.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(quiet)
                            .child(ows_ui::cut::cut(lead)),
                    ),
            )
            .children(again)
            .child(away.named(format!("take-out {name}")))
            .named(named)
            .into_any_element()
    }
}

impl Attached {
    /// The picture itself: from this computer while it is on its way, else from the workspace.
    fn pictured(&self, window: &mut Window, cx: &mut App) -> Option<Img> {
        match (&self.step, &self.path) {
            (Step::Failed(_), _) => None,
            (_, Some(path)) => Some(img(path.clone())),
            (Step::There(id), None) => {
                picture(&format!("/workspace-api/files/{id}/content"), window, cx)
            }
            _ => None,
        }
    }
}
