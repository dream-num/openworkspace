//! Read-only preview of an explicitly chosen local file. The path lives only in this window.
use gpui::{
    AnyElement, App, Context, Entity, Render, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_client::{
    gate::local::{Stage, kind},
    transfer::{self, Destination},
};
use ows_ui::{
    Named, Page, Paints, Route, Sides, Words, Workspace, apart,
    files::LocalFiles,
    loading,
    parts::{Waits, Worded, column, progress, quiet, row, small_button, toast_note},
    work,
    workspace::open as go,
};
use ows_web::WebPage;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

pub fn open(path: PathBuf, window: &mut Window, cx: &mut App) {
    let Some(kind) = kind(&path) else {
        return toast_note(cx.text("files.local.types"), window, cx);
    };
    let name: SharedString = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
        .into();
    // Reopening a file brings its own window forward without disclosing the path in a route.
    use std::hash::{BuildHasher, RandomState};
    static IDS: std::sync::LazyLock<RandomState> = std::sync::LazyLock::new(RandomState::new);
    let path = std::path::absolute(&path).unwrap_or(path);
    let route = Route::of(["local-file", &format!("{:016x}", IDS.hash_one(&path))]);
    apart::open_apart(
        route,
        name.clone(),
        apart::Kind::FILE,
        move |window, cx| {
            Box::new(cx.new(|cx| {
                let mut view = Local {
                    path,
                    kind,
                    name,
                    stage: Stage::Queued,
                    digest: None,
                    page: None,
                    stop: Arc::new(AtomicBool::new(false)),
                    uploading: false,
                };
                view.start(window, cx);
                view
            }))
        },
        window,
        cx,
    );
}

struct Local {
    path: PathBuf,
    name: SharedString,
    kind: &'static str,
    stage: Stage,
    digest: Option<[u8; 32]>,
    page: Option<(Entity<WebPage>, Subscription)>,
    uploading: bool,
    stop: Arc<AtomicBool>,
}
impl Drop for Local {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

impl Local {
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Queued;
        self.digest = None;
        self.page = None;
        let Some(files) = cx.try_global::<LocalFiles>() else {
            self.stage = Stage::Unsupported;
            return;
        };
        let importer = files.importer.clone();
        let (path, stop) = (self.path.clone(), self.stop.clone());
        let progress = Arc::new(Mutex::new(Stage::Queued));
        let status = progress.clone();
        let language = cx.language().tag().to_owned();
        let mut job = work::preview(move || {
            if stop.load(Relaxed) {
                return Err(Stage::Stopped);
            }
            importer.open(&path, &language, &|stage| {
                *status.lock().unwrap() = stage;
                !stop.load(Relaxed)
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let mut reading = None;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let stage = *progress.lock().unwrap();
                let answer = job.try_recv();
                let retry = matches!(answer, Ok(Some(Err(Stage::Offline))));
                let done = this.update_in(cx, |view, window, cx| {
                    match answer {
                        Ok(Some(Ok(local))) => {
                            view.digest = Some(local.digest);
                            view.stage = Stage::Reading;
                            let page = cx.new(|cx| WebPage::local(local, window, cx));
                            let seen = cx.observe(&page, |_, _, cx| cx.notify());
                            view.page = Some((page, seen));
                        }
                        Ok(Some(Err(problem))) => view.stage = problem,
                        Err(_) => view.stage = Stage::Failed,
                        Ok(None) => {
                            let next = if stage == Stage::Reading
                                && reading.get_or_insert_with(Instant::now).elapsed()
                                    < Duration::from_secs(1)
                            {
                                Stage::Preparing
                            } else {
                                stage
                            };
                            if next != view.stage {
                                view.stage = next;
                                cx.notify();
                            }
                            return false;
                        }
                    }
                    cx.notify();
                    true
                });
                if retry && matches!(done, Ok(true)) {
                    cx.background_executor().timer(Duration::from_secs(5)).await;
                    let _ = this.update_in(cx, |view, window, cx| {
                        if view.stage == Stage::Offline && !view.uploading {
                            view.start(window, cx);
                        }
                    });
                }
                if !matches!(done, Ok(false)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// Only this button allows the original to leave the computer.
    fn upload(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.uploading {
            return;
        }
        self.uploading = true;
        let path = self.path.clone();
        let target = Destination {
            name: Some(
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
            kind: Some(self.kind.to_owned()),
            import_name: Some(self.name.to_string()),
            media_type: transfer::media_type(&self.name).map(str::to_owned),
            ..Destination::default()
        };
        let api = Workspace::of(cx).api.clone();
        let stop = self.stop.clone();
        let digest = self.digest;
        let sent = work::aside(move || {
            let progress = |_, _| !stop.load(Relaxed);
            match digest {
                Some(expected) => {
                    transfer::upload_preview(&api, &path, &expected, &target, progress)
                }
                None => transfer::upload(&api, &path, &target, progress).map_err(|_| Stage::Failed),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = sent.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.uploading = false;
                if let Ok(Ok(Some(id))) = result {
                    go(Route::of(["file", &id]), window, cx);
                } else if matches!(result, Ok(Err(Stage::Changed))) {
                    view.page = None;
                    view.digest = None;
                    view.stage = Stage::Changed;
                } else {
                    toast_note(cx.text("files.local.uploadFailed"), window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
impl Page for Local {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
    fn title(&self, _: &App) -> Option<SharedString> {
        Some(self.name.clone())
    }
    fn bar(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let upload = small_button("local-upload")
            .primary()
            .worded(cx.text(if self.uploading {
                "files.local.uploading"
            } else {
                "files.local.upload"
            }))
            .disabled(
                self.uploading
                    || (self.digest.is_none()
                        && !matches!(self.stage, Stage::Unsupported | Stage::Incompatible)),
            )
            .waits(self.uploading, cx)
            .on_click(cx.listener(|view, _, window, cx| view.upload(window, cx)));
        Some(
            apart::bar(cx)
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .px(px(12.))
                        .gap(px(12.))
                        .child(div().flex_1().truncate().says(self.name.clone()))
                        .child(quiet(cx.text("files.local.readOnly"), cx))
                        .child(div().occlude().child(upload)),
                )
                .into_any_element(),
        )
    }
}
impl Render for Local {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let waiting = matches!(
            self.stage,
            Stage::Queued
                | Stage::Preparing
                | Stage::Download(..)
                | Stage::Reading
                | Stage::Offline
        );
        let label = match self.stage {
            Stage::Queued => "files.local.queued",
            Stage::Incompatible => "files.local.incompatible",
            Stage::Changed => "files.local.changed",
            Stage::Offline => "files.local.offline",
            Stage::Unsupported => "files.local.unsupported",
            Stage::Reading => "files.local.reading",
            Stage::Invalid => "files.local.invalid",
            Stage::Password => "files.local.password",
            Stage::TooLarge => "files.local.large",
            Stage::Timeout => "files.local.timeout",
            Stage::Preparing | Stage::Download(..) => "files.local.preparing",
            _ => "files.local.failed",
        };
        let paint = cx.paint();
        let mut ground = column()
            .named("local-preview")
            .relative()
            .size_full()
            .bg(paint.surface);
        if let Some((page, _)) = &self.page {
            ground = ground.child(page.clone());
            if page.read(cx).is_drawn() {
                return ground;
            }
        }
        if waiting {
            ground = ground.child(crate::outline::outline(self.kind, false, cx));
        }
        let mut state = column()
            .relative()
            .items_center()
            .max_w(px(420.))
            .p(px(20.))
            .rounded(px(8.))
            .gap(px(12.))
            .bg(paint.surface)
            .child(div().text_color(paint.on_surface).says(cx.text(label)));
        if let Stage::Download(done, total) = self.stage
            && total > 0
        {
            let percent = 100 * done / total;
            state = state
                .child(
                    row()
                        .gap(px(8.))
                        .w(px(240.))
                        .child(progress("preview-progress", percent, cx))
                        .child(quiet(ows_ui::money::percent(percent as f64, 0), cx)),
                )
                .child(quiet(
                    cx.text_with(
                        "files.local.remaining",
                        &[(
                            "size",
                            ows_ui::when::size(total.saturating_sub(done) as i64).into(),
                        )],
                    ),
                    cx,
                ));
        } else if waiting {
            state = state.child(
                div()
                    .w(px(210.))
                    .h(px(4.))
                    .relative()
                    .child(loading::Bar::on_side(false)),
            );
        } else {
            let other = small_button("other")
                .worded(cx.text(if cfg!(target_os = "linux") {
                    "web.show"
                } else {
                    "files.local.other"
                }))
                .on_click(cx.listener(|view, _, _, cx| other(&view.path, cx)));
            let retry = small_button("retry")
                .worded(cx.text("files.local.retry"))
                .on_click(cx.listener(|view, _, window, cx| view.start(window, cx)));
            state = state.child(row().gap(px(8.)).child(other).child(retry));
        }
        ground.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(state),
        )
    }
}

// Asking the default handler to open this file would reopen the same failed preview.
fn other(path: &std::path::Path, cx: &App) {
    #[cfg(windows)]
    let picker = std::process::Command::new("OpenWith.exe").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let picker = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            r#"on run argv
        set selected to choose application
        tell selected to open (POSIX file (item 1 of argv))
    end run"#,
        ])
        .arg(path)
        .spawn();
    #[cfg(any(windows, target_os = "macos"))]
    if let Ok(mut child) = picker {
        drop(work::apart(move || child.wait()));
        return;
    }
    cx.reveal_path(path);
}
