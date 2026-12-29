//! "Import from other tools": what another suite exported, or any files and folders, becomes files here, events of the
//! calendar and contacts. The workspace first says what would become of each thing and writes nothing; it imports in the
//! background once the person agrees. The page's `platform/client-core/src/export-import/ImportWizard.tsx`, as a member
//! has it.

mod chosen;
mod report;

use crate::{Drive, disk::local};
use chosen::{Chosen, LARGEST, MOST, TOGETHER, TooMuch};
use gpui::{
    App, AppContext, Context, Div, Entity, ExternalPaths, IntoElement, Point, Render, ScrollHandle,
    ScrollStrategy, SharedString, Task, UniformListScrollHandle, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, input::InputState};
use ows_api::Capability;
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Named, Off, Paints, Sides, Words, Workspace,
    cards::{Tone, note},
    cut::cut,
    fields::{hint, problem, tick},
    files,
    frame::inner,
    parts::{Waits, button, column, field, framed, glyph, input, quiet, row},
    pick::choice_line,
    said::Said,
    when::size,
    work,
};
use report::{Job, Shows};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};

/// Where an export can come from. The first finds out by itself.
const SOURCES: [&str; 5] = ["auto", "google_takeout", "feishu", "dingtalk", "files"];
/// A capability like any other, but its question is as long as what it carries: it is written once, and not made of
/// values first.
const PREVIEW: &str = "/workspace-api/capabilities/admin.import.preview";
/// How often a run is asked about, as the page asks.
const SOON: Duration = Duration::from_millis(750);
/// As many earlier runs as the page lists.
const EARLIER: usize = 20;

macro_rules! calls {
    ($($name:ident = $id:literal => $answer:ty,)*) => {$(
        struct $name;
        impl Capability for $name {
            const ID: &'static str = $id;
            type Input = Value;
            type Output = $answer;
        }
    )*};
}
calls! {
    Start = "admin.import.start" => Job,
    Get = "admin.import.get" => Job,
    Cancel = "admin.import.cancel" => Job,
    List = "admin.import.list" => Vec<Job>,
}

impl Drive {
    /// Whether the person can import. A guest cannot.
    pub fn may_import(cx: &App) -> bool {
        let mine = Workspace::of(cx).me.workspace.as_ref();
        mine.is_some_and(|workspace| workspace.role != "guest")
    }
    /// Opens the dialog, with whatever was going on in it when it was closed.
    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.importing.take();
        let view = held
            .filter(|view| view.read(cx).goes_on())
            .unwrap_or_else(|| {
                let drive = cx.entity().downgrade();
                cx.new(|cx| Import::new(drive, window, cx))
            });
        view.update(cx, |view, _| view.untold = false);
        self.importing = Some(view.clone());
        let place = view.read(cx).place.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let most = inner(window).size.height - px(200.);
            framed(dialog, cx.text("drive.importFromTools"), 880.).child(
                div()
                    .id("import-dialog")
                    .relative()
                    .pt(px(8.))
                    .max_h(most)
                    .overflow_y_scroll()
                    .track_scroll(&place)
                    .child(view.clone())
                    .named("import-dialog"),
            )
        });
    }
}

/// What the dialog waits for.
#[derive(Clone, Copy, PartialEq)]
enum Doing {
    /// Looks through what was chosen.
    Look,
    Preview,
    Act,
}

pub struct Import {
    drive: WeakEntity<Drive>,
    source: &'static str,
    folder: Entity<InputState>,
    converts: bool,
    chosen: Option<Chosen>,
    doing: Option<Doing>,
    /// The import that is shown in place of what there is to choose.
    job: Option<Job>,
    shows: Shows,
    /// How far the dialog is scrolled, and the list of things in it.
    place: ScrollHandle,
    scroll: UniformListScrollHandle,
    earlier: Vec<Job>,
    /// Asks how the import goes, for as long as it does.
    follows: Option<Task<()>>,
    /// It ended while nobody looked.
    untold: bool,
    notice: Option<&'static str>,
    problem: Option<SharedString>,
}

impl Import {
    fn new(drive: WeakEntity<Drive>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let empty = cx.text("drive.import.destinationFolderPlaceholder");
        // A run that this client knows nothing of, as one of before it was started, is shown as well.
        cx.call_in::<List>(
            window,
            json!({ "limit": EARLIER }),
            |this, answer, window, cx| {
                this.earlier = answer.unwrap_or_default();
                let me = &Workspace::of(cx).me.user.id;
                let mut runs = this.earlier.iter();
                let runs = runs.find(|job| job.runs() && job.requested_by.id == *me);
                if let Some(id) = runs.map(|job| job.id.clone())
                    && this.is_untouched()
                {
                    this.show(id, window, cx);
                }
            },
        );
        Self {
            drive,
            source: SOURCES[0],
            folder: cx.new(|cx| InputState::new(window, cx).placeholder(empty)),
            converts: true,
            chosen: None,
            doing: None,
            job: None,
            shows: Shows::All,
            place: ScrollHandle::new(),
            scroll: UniformListScrollHandle::new(),
            earlier: vec![],
            follows: None,
            untold: false,
            notice: None,
            problem: None,
        }
    }
    fn is_untouched(&self) -> bool {
        self.job.is_none() && self.chosen.is_none() && self.doing.is_none()
    }
    /// There is something in it that the person comes back for.
    fn goes_on(&self) -> bool {
        let waits = |job: &Job| job.runs() || job.is_preview();
        self.doing.is_some() || self.untold || self.job.as_ref().is_some_and(waits)
    }

    fn begin(&mut self, doing: Doing, cx: &mut Context<Self>) {
        (self.doing, self.problem, self.notice) = (Some(doing), None, None);
        cx.notify();
    }

    fn take(&mut self, paths: Vec<PathBuf>, window: &Window, cx: &mut Context<Self>) {
        if self.doing.is_some() || paths.is_empty() {
            return;
        }
        self.begin(Doing::Look, cx);
        cx.work_in(
            window,
            move |_| Chosen::of(local(&paths)),
            |this, chosen, _, cx| {
                this.doing = None;
                this.problem = if chosen.files.is_empty() {
                    Some(cx.text("drive.import.pickFilesFirst"))
                } else {
                    chosen.too_much().map(|much| said_of(&much, cx))
                };
                this.chosen = (!chosen.files.is_empty()).then_some(chosen);
            },
        );
    }

    /// Sends what was chosen and shows what would become of it.
    fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chosen) = self.chosen.clone().filter(|_| self.doing.is_none()) else {
            return;
        };
        self.begin(Doing::Preview, cx);
        let mut wish = json!({ "source": self.source, "convertOffice": self.converts });
        let folder: String = self
            .folder
            .read(cx)
            .value()
            .trim()
            .chars()
            .take(200)
            .collect();
        if !folder.is_empty() {
            wish["destinationFolderName"] = folder.into();
        }
        let count = [("count", chosen.files.len().into())];
        let several = cx.text_with("drive.import.filesName", &count);
        let api = Workspace::of(cx).api.clone();
        let sent = work::apart(move || -> Answer<Job> {
            let question = chosen.question(wish, &several);
            let question = question.map_err(|error| CallError::Unreadable(error.to_string()))?;
            api.send_bytes(PREVIEW, "application/json", question)
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(answer) = sent.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.heard(answer, Some("drive.import.previewReadyNotice"), window, cx);
                });
            }
        })
        .detach();
    }

    /// Starts the import that is shown, or cancels it.
    fn act<C: Capability<Input = Value, Output = Job>>(
        &mut self,
        said: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(job) = self.job.as_ref().filter(|_| self.doing.is_none()) else {
            return;
        };
        let input = json!({ "id": job.id });
        self.begin(Doing::Act, cx);
        cx.call_in::<C>(window, input, move |this, answer, window, cx| {
            this.heard(answer, Some(said), window, cx);
        });
    }
    /// Shows one of before.
    fn show(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.begin(Doing::Act, cx);
        cx.call_in::<Get>(window, json!({ "id": id }), |this, answer, window, cx| {
            this.heard(answer, None, window, cx);
        });
    }
    fn heard(
        &mut self,
        answer: Answer<Job>,
        said: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.doing = None;
        match answer {
            Ok(job) => {
                self.notice = said;
                self.hold(job);
            }
            Err(error) => self.problem = Some(cx.problem(&error)),
        }
        self.read_earlier(cx);
        self.follow(window, cx);
        cx.notify();
    }
    /// Takes how an import stands. An answer to a cancellation leaves out its items, which are known.
    fn hold(&mut self, mut job: Job) {
        match self.job.take_if(|known| known.id == job.id) {
            Some(known) => job.items = job.items.or(known.items),
            None => self.at_the_top(),
        }
        self.job = Some(job);
    }
    /// What is shown now begins at its beginning, wherever the person was in what they saw before.
    fn at_the_top(&mut self) {
        self.shows = Shows::All;
        self.place.set_offset(Point::default());
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
    fn read_earlier(&self, cx: &mut Context<Self>) {
        cx.call::<List>(json!({ "limit": EARLIER }), |this, answer, _| {
            if let Ok(earlier) = answer {
                this.earlier = earlier;
            }
        });
    }

    /// Asks how the import goes until it has ended, also while the dialog is closed.
    fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        let runs = self.job.as_ref().filter(|job| job.runs());
        let api = Workspace::of(cx).api.fresh();
        self.follows = runs.map(|job| json!({ "id": job.id })).map(|input| {
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor().timer(SOON).await;
                    let (api, input) = (api.clone(), input.clone());
                    let Ok(answer) = work::aside(move || api.call::<Get>(&input)).await else {
                        return;
                    };
                    let on = this.update_in(cx, |this, window, cx| this.went(answer, window, cx));
                    if !on.unwrap_or(false) {
                        return;
                    }
                }
            })
        });
    }
    /// Whether it goes on.
    fn went(&mut self, answer: Answer<Job>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let job = match answer {
            Ok(job) => job,
            // The client says itself that the workspace is out of reach, and the import does not need the client.
            Err(error) if error.passes() => return true,
            Err(error) => {
                self.problem = Some(cx.problem(&error));
                return false;
            }
        };
        let runs = job.runs();
        self.hold(job);
        if !runs {
            self.notice = None;
            self.read_earlier(cx);
            let _ = self.drive.update(cx, |drive, cx| drive.read(cx));
            if !window.has_active_dialog(cx) {
                self.tell(window, cx);
            }
        }
        runs
    }
    /// Says that it has ended to the person who does something else meanwhile.
    fn tell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = &self.job else {
            return;
        };
        self.untold = true;
        let words = [
            ("name", job.archive_name.as_str().into()),
            ("result", job.counted(cx).into()),
        ];
        let kind = job.kind();
        let drive = self.drive.clone();
        Said::new(kind, cx.text_with("drive.import.ended", &words))
            .only("import")
            .action(cx.text("drive.import.viewReport"), move |window, cx| {
                let _ = drive.update(cx, |drive, cx| drive.import(window, cx));
            })
            .say(window, cx);
    }

    /// Back to choosing. An import that runs goes on, and is among the earlier ones.
    fn begin_anew(&mut self, cx: &mut Context<Self>) {
        (self.job, self.chosen, self.follows) = (None, None, None);
        (self.problem, self.notice) = (None, None);
        self.at_the_top();
        cx.notify();
    }

    fn draw_choosing(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.doing.is_some();
        let view = cx.entity();
        let sources = SOURCES.map(|source| {
            let text = cx.text(&format!("drive.import.source.{source}"));
            (source, text, false)
        });
        let label = cx.text("drive.import.sourceLabel");
        let choose = {
            let view = view.clone();
            move |source, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.source = source;
                    cx.notify();
                });
            }
        };
        let source = choice_line(
            "import-source",
            label.clone(),
            &self.source,
            sources.into(),
            busy,
            choose,
        );
        let folder = div()
            .relative()
            .child(input(&self.folder, cx).off(busy, cx))
            .named("import-folder");
        let fits = self
            .chosen
            .as_ref()
            .is_some_and(|chosen| chosen.too_much().is_none());
        column()
            .gap(px(14.))
            .child(quiet(cx.text("drive.import.lead"), cx))
            .child(
                row()
                    .items_start()
                    .gap(px(12.))
                    .child(field(label, source, cx).flex_1().min_w_0())
                    .child(
                        field(cx.text("drive.import.destinationFolder"), folder, cx)
                            .flex_1()
                            .min_w_0(),
                    ),
            )
            .child(field(
                cx.text("drive.import.filePickerLabel"),
                self.draw_place(busy, cx),
                cx,
            ))
            .child(row().child(tick(
                "import-converts",
                cx.text("drive.import.convertOffice"),
                self.converts,
                busy,
                move |on, _, cx| {
                    view.update(cx, |this, cx| {
                        this.converts = on;
                        cx.notify();
                    });
                },
            )))
            .child(hint(cx.text("drive.import.chatExcludedNote"), cx))
            .child(
                row().justify_to_end().child(
                    button("import-preview")
                        .primary()
                        .label(cx.text(if self.doing == Some(Doing::Preview) {
                            "drive.import.previewing"
                        } else {
                            "drive.import.runPreview"
                        }))
                        .waits(busy || !fits, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.preview(window, cx)))
                        .named("import-preview"),
                ),
            )
    }
    /// Where files are dropped, or chosen in the system's dialog. Not every system lets one choose files and folders at
    /// once, so each has its button.
    fn draw_place(&self, busy: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let held = paint.primary_container;
        let chosen = self.chosen.as_ref().map(|chosen| {
            let bytes = chosen.bytes().try_into().unwrap_or(i64::MAX);
            let words = [
                ("count", chosen.files.len().to_string().into()),
                ("size", size(bytes).into()),
            ];
            column()
                .relative()
                .gap(px(2.))
                .child(div().truncate().child(cut(chosen.names.clone())))
                .child(hint(
                    cx.text_with("drive.import.selectedSummary", &words),
                    cx,
                ))
                .named("import-chosen")
        });
        column()
            .relative()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_dashed()
            .border_color(paint.outline)
            .bg(paint.surface_container)
            .when(!busy, |place| {
                place
                    .drag_over::<ExternalPaths>(move |place, _, _, _| place.bg(held))
                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                        this.take(dropped.paths().to_vec(), window, cx);
                    }))
            })
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        button("import-files")
                            .icon(glyph("upload_file").size(px(18.)))
                            .label(cx.text("drive.import.chooseFiles"))
                            .disabled(busy)
                            .on_click(cx.listener(|_, _, window, cx| {
                                files::choose(
                                    true,
                                    window,
                                    cx,
                                    |this: &mut Self, paths, window, cx| {
                                        this.take(paths, window, cx);
                                    },
                                );
                            }))
                            .named("import-files"),
                    )
                    .child(
                        button("import-from-folder")
                            .icon(glyph("drive_folder_upload").size(px(18.)))
                            .label(cx.text("drive.import.chooseFolder"))
                            .disabled(busy)
                            .on_click(cx.listener(|_, _, window, cx| {
                                files::folder(window, cx, |this: &mut Self, path, window, cx| {
                                    this.take(vec![path], window, cx);
                                });
                            }))
                            .named("import-from-folder"),
                    )
                    .child(quiet(cx.text("drive.import.dropHere"), cx)),
            )
            .children(chosen)
            .named("import-place")
    }
}

/// Why it cannot be imported, in the page's words.
fn said_of(much: &TooMuch, cx: &App) -> SharedString {
    let room = |bytes: u64| ("limit", size(bytes as i64).into());
    match much {
        TooMuch::Archive => cx.text_with("drive.import.archiveTooLarge", &[room(LARGEST)]),
        TooMuch::Files => {
            let most = [("limit", MOST.to_string().into())];
            cx.text_with("drive.import.tooManyFiles", &most)
        }
        TooMuch::Together => cx.text_with("drive.import.batchTooLarge", &[room(TOGETHER)]),
        TooMuch::One(name) => {
            let words = [("name", name.into()), room(LARGEST)];
            cx.text_with("drive.import.fileTooLarge", &words)
        }
    }
}

impl Render for Import {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let said = match (&self.problem, self.notice) {
            (Some(why), _) => Some(problem(why.clone(), cx).into_any_element()),
            (None, Some(said)) => {
                Some(note("info", cx.text(said), Tone::Plain, cx).into_any_element())
            }
            _ => None,
        };
        let shown = match &self.job {
            Some(job) => self.draw_report(job, cx),
            None => self.draw_choosing(cx),
        };
        column()
            .gap(px(16.))
            .children(said)
            .child(shown)
            .children((!self.earlier.is_empty()).then(|| self.draw_earlier(cx)))
    }
}
