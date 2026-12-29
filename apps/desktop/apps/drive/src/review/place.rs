//! The files of a request, read before it is decided: each as it was submitted, one after the other, with the decision
//! beside them where the request is about a file. The page's are `FileReviewDialog.tsx`, `ReviewFiles.tsx` and
//! `ReviewPreview.tsx`. It is a place and no dialog: where the system draws a page of the workspace in front of
//! everything, that page could not stand in a dialog.

use super::{Reads, Review};
use crate::{
    Drive, acts::open_in_the_browser, content::is_shown_here, file::File, place::Seen,
    preview::Preview,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::drive::{FileVersions, FileVersionsInput};
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, Named, Page, Paints, Route, Sides, Words, Workspace, apart,
    beside::Leaves,
    pane::{Pane, Room},
    parts::{
        Pressed, Worded, chip, column, empty, failed, heading, icon_button, large, main_head,
        quiet, row, small_button, tiny_button, waiting,
    },
    review::{Reading, Submitted},
    workspace::open_in_browser,
};
use ows_web::{Part, WebPage};

/// The kinds whose editor shows an older version (`modules/office/client/historical-snapshot.ts`).
pub const KEEPS: [&str; 6] = ["sheet", "doc", "smartdoc", "slide", "base", "board"];
/// The kinds that have an editor and keep no older version in it.
const NEWEST: &str = "pdf";

/// The steps of a picture's zoom, in percent: `ReviewFiles.tsx`.
const NORMAL: u32 = 100;
const STEP: u32 = 25;
const LEAST: u32 = 50;
const MOST: u32 = 200;

/// The approval beside the files (`.dr-review-body`), and what these are read in at least.
const BESIDE: Room = Room {
    least: 320.,
    usual: 408.,
    most: 620.,
    content: 420.,
};

/// An older version in its editor: only that, without a way to the file as it is now.
///
/// `heads` says here that the page has not got the version. It then shows the file as it is now, which must not be taken
/// for what was submitted, so that it is never seen.
const OLDER: Part = Part {
    still: false,
    framed: false,
    hides: &[
        ".editor-shell > :not(.univer-host)",
        ".univer-host:not(.office-historical-canvas) > :not(.office-historical-overlay)",
        ".office-historical-banner",
        // What a narrow page has to write with. Nothing is written here.
        ".office-historical-canvas [data-u-comp=mobile-compact-top-bar]",
        ".office-historical-canvas [data-u-comp=app-layout] .univer-shrink-0 > .univer-pointer-events-none",
    ],
    until: Some(concat!(
        ".office-historical-canvas canvas, .office-historical-canvas [contenteditable], ",
        ".editor-toast[data-anchor-reason], .message, .editor-lost"
    )),
    doubts: Some(".message"),
    waits: None,
    heads: Some(".editor-toast[data-anchor-reason], .message, .editor-lost"),
};
/// The same for an Office file that was uploaded: its own page, of which the bar is left out. A page of the workspace
/// that does not know versions of them leaves the sign away.
const OLDER_UPLOAD: Part = Part {
    still: false,
    framed: false,
    hides: &[".dv-bar", ".dv-stage:not([data-version])"],
    until: Some(concat!(
        ".dv-office-host:is([data-state=ready], [data-state=error]), .dv-card, .dv-error, ",
        ".dv-stage:not([data-version]), .message"
    )),
    doubts: Some(".message"),
    waits: None,
    heads: Some(".dv-stage:not([data-version]), .dv-error, .message"),
};
/// The file as it is now, to be looked at.
const NOW: Part = Part {
    still: true,
    framed: false,
    hides: &[
        ".dv-bar",
        ".editor-shell > :not(.univer-host, .editor-lost, .message)",
    ],
    until: Some(concat!(
        ".univer-host canvas, .univer-host [contenteditable=true], ",
        ".dv-office-host:is([data-state=ready], [data-state=error]), .dv-card, .message, .editor-lost"
    )),
    doubts: Some(".message"),
    waits: Some("[data-u-comp=workbench-skeleton-content]"),
    heads: None,
};

/// How a file is shown in the version that was submitted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Drive draws it.
    Own,
    /// The page of the workspace shows that version.
    Older,
    /// The page shows it as it is now, which is all there is to show.
    Now,
    /// The same, where that is the version. Otherwise nothing can show it.
    OnlyNewest,
    Protected,
    /// Nothing here shows such a file.
    None,
}
fn way(file: &File, version: Option<i64>) -> Way {
    if file.is_protected() {
        return Way::Protected;
    }
    if is_shown_here(file) {
        return Way::Own;
    }
    let edited = file.kind == "upload" || KEEPS.contains(&file.kind.as_str());
    match version {
        Some(_) if edited => Way::Older,
        None if edited || file.kind == NEWEST => Way::Now,
        Some(_) if file.kind == NEWEST => Way::OnlyNewest,
        _ => Way::None,
    }
}

/// The file that is seen.
struct Shown {
    one: Submitted,
    view: View,
}
enum View {
    /// It is asked whether the version is the newest.
    Asks,
    Own(Entity<Preview>),
    Page {
        page: Entity<WebPage>,
        _heard: Subscription,
    },
    Protected,
    /// The version cannot be shown.
    Missing,
    None,
}

pub struct Files {
    reading: Reading,
    drive: Entity<Drive>,
    review: Option<Entity<Review>>,
    at: Pane,
    /// The files have the place for themselves, and the decision is out of sight.
    alone: bool,
    shown: Option<Shown>,
    zoom: u32,
    focus: FocusHandle,
    heard: Vec<Subscription>,
}

impl Files {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let drive = cx.new(|cx| Drive::new(window, cx));
        let heard = vec![cx.observe(&drive, |_, _, cx| cx.notify())];
        Self {
            reading: Reading::default(),
            drive,
            review: None,
            at: Pane::kept("file review", BESIDE, cx),
            alone: false,
            shown: None,
            zoom: NORMAL,
            focus: cx.focus_handle(),
            heard,
        }
    }

    /// The files that can be read here, in their order. As on the page, one that is hidden from the person, protected
    /// or of another system is left out, unless the request is about it.
    fn files(&self, cx: &App) -> Loaded<Vec<(File, Submitted)>> {
        let submitted = match &self.review {
            Some(review) => review.read(cx).submitted(),
            None if self.reading.approval.is_some() => Loaded::Waiting,
            None => Loaded::Ready(self.reading.files.clone()),
        };
        let drive = self.drive.read(cx);
        match (submitted, &drive.catalog) {
            (Loaded::Failed(error), _) => Loaded::Failed(error),
            (_, Loaded::Failed(error)) => Loaded::Failed(error.clone()),
            (Loaded::Ready(all), Loaded::Ready(_)) => {
                let read = all.into_iter().filter_map(|one| {
                    let file = drive.get(&one.file)?;
                    let main = self.reading.main.as_ref() == Some(&one.file);
                    let reads = main || (!file.is_protected() && file.source.is_none());
                    (reads && file.trashed_at.is_none()).then(|| (file.clone(), one))
                });
                Loaded::Ready(read.collect())
            }
            _ => Loaded::Waiting,
        }
    }

    /// The approval beside the files, as soon as its file is in the list.
    fn settle_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(approval), Some(main)) = (&self.reading.approval, &self.reading.main) else {
            return;
        };
        let file = self.drive.read(cx).get(main).cloned();
        match (&self.review, file) {
            (Some(review), Some(file)) => {
                if review.read(cx).file != file {
                    review.update(cx, |review, cx| review.tell(file, cx));
                }
            }
            (None, Some(file)) => {
                let (drive, approval) = (self.drive.downgrade(), approval.clone());
                let review = cx.new(|cx| {
                    let mut review = Review::new(file, drive, window, cx);
                    review.about(approval);
                    review
                });
                self.heard.truncate(1);
                self.heard.extend([
                    cx.observe(&review, |_, _, cx| cx.notify()),
                    cx.subscribe_in(&review, window, |this, _, Reads(file), window, cx| {
                        this.turn_to(file, window, cx);
                    }),
                ]);
                self.review = Some(review);
            }
            _ => {}
        }
    }

    /// Shows the file that is wanted, in its version.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle_review(window, cx);
        let Loaded::Ready(files) = self.files(cx) else {
            return;
        };
        let at = files.iter().find(|(file, _)| file.id == self.reading.at);
        let Some((file, one)) = at.or(files.first()).cloned() else {
            self.shown = None;
            return;
        };
        self.reading.at = file.id.clone();
        match &self.shown {
            Some(shown) if shown.one == one => {
                if let View::Own(preview) = &shown.view {
                    preview.update(cx, |preview, cx| preview.tell(file, cx));
                }
            }
            _ => {
                let view = self.view(&file, &one, window, cx);
                self.shown = Some(Shown { one, view });
                self.zoom = NORMAL;
            }
        }
    }

    fn view(
        &self,
        file: &File,
        one: &Submitted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> View {
        match way(file, one.version) {
            Way::Own => {
                let seen = Seen {
                    id: file.id.clone(),
                    version: one.version.map(|version| version.to_string()),
                    cited: None,
                };
                let drive = self.drive.clone();
                View::Own(cx.new(|cx| {
                    let mut preview = Preview::new(file.clone(), seen, drive, window, cx);
                    preview.zoom_to(NORMAL, cx);
                    preview
                }))
            }
            Way::Older => {
                let part = match file.kind.as_str() {
                    "upload" => OLDER_UPLOAD,
                    _ => OLDER,
                };
                self.page(one, part, window, cx)
            }
            Way::Now => self.page(one, NOW, window, cx),
            Way::OnlyNewest => {
                self.ask_whether_newest(one.clone(), window, cx);
                View::Asks
            }
            Way::Protected => View::Protected,
            Way::None => View::None,
        }
    }
    fn page(
        &self,
        one: &Submitted,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> View {
        let place = format!("file/{}", one.file);
        let route = address(one);
        let page = cx.new(|cx| WebPage::within(&[&place], route, part, window, cx));
        let _heard = cx.observe(&page, |_, _, cx| cx.notify());
        View::Page { page, _heard }
    }
    fn ask_whether_newest(&self, one: Submitted, window: &Window, cx: &mut Context<Self>) {
        let input = FileVersionsInput {
            id: one.file.clone(),
        };
        cx.call_in::<FileVersions>(window, input, move |this, answer, window, cx| {
            let still = this.shown.as_ref().is_some_and(|shown| shown.one == one);
            if !still {
                return;
            }
            let newest = answer.is_ok_and(|known| Some(known.current_version) == one.version);
            let view = match newest {
                true => this.page(&Submitted::new(&one.file, None), NOW, window, cx),
                false => View::Missing,
            };
            this.shown = Some(Shown { one, view });
            cx.notify();
        });
    }

    fn turn_to(&mut self, file: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.reading.at = file.to_owned();
        // Where there is room for one of both only, the person asked for the file.
        self.alone |= self.at.is_alone();
        self.settle(window, cx);
        cx.notify();
    }
    fn zoom_to(&mut self, zoom: u32, cx: &mut Context<Self>) {
        self.zoom = zoom.clamp(LEAST, MOST);
        if let Some(Shown {
            view: View::Own(preview),
            ..
        }) = &self.shown
        {
            preview.update(cx, |preview, cx| preview.zoom_to(self.zoom, cx));
        }
        cx.notify();
    }

    /// Its head, which is the bar of its window where it has one of its own.
    fn draw_head(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let files = self.files(cx).ready().cloned().unwrap_or_default();
        let several = files.len() > 1;
        let shown = files.into_iter().find(|(file, _)| {
            let shown = self.shown.as_ref();
            shown.is_some_and(|shown| shown.one.file == file.id)
        });
        let front = row().flex_1().min_w_0().gap(px(8.));
        let front = match &shown {
            Some((file, one)) => {
                let is_main = self.reading.main.as_ref() == Some(&file.id);
                let role = cx.text(if is_main {
                    "drive.review.current"
                } else {
                    "drive.review.attachment"
                });
                let version = match one.version {
                    Some(version) => {
                        cx.text_with("drive.approvals.versionTag", &[("version", version.into())])
                    }
                    None => cx.text("drive.review.live"),
                };
                let name = format!("version {}", one.version.unwrap_or_default());
                let version = chip(version, paint.surface_container_high, paint.on_surface);
                front
                    .child(file.mark(20., cx))
                    .child(div().min_w_0().truncate().child(heading(file.name.clone())))
                    .child(div().relative().flex_none().child(version).named(name))
                    .when(several, |front| {
                        front.child(chip(
                            role,
                            paint.primary_container,
                            paint.on_primary_container,
                        ))
                    })
            }
            None => front.child(heading(cx.text("drive.review.view"))),
        };
        let browser = shown.map(|(file, one)| {
            icon_button("browser", "open_in_new", cx.text("drive.openInBrowser"))
                .on_click(move |_, _, cx| match one.version {
                    // The page has a place for a version of these.
                    Some(_) if way(&file, one.version) == Way::Older => {
                        open_in_browser(&address(&one), cx)
                    }
                    _ => open_in_the_browser(&file, cx),
                })
                .named("browser")
        });
        let turns = self.review.is_some().then(|| {
            let (icon, words) = match (self.alone, self.at.is_alone()) {
                (true, _) => ("fact_check", "drive.review.return"),
                (false, true) => ("visibility", "drive.review.view"),
                (false, false) => ("fullscreen", "drive.review.expand"),
            };
            icon_button("expand", icon, cx.text(words))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.alone = !this.alone;
                    cx.notify();
                }))
                .named("expand")
        });
        let end = row()
            .flex_none()
            .occlude()
            .gap(px(4.))
            .children(browser)
            .children(turns)
            .children(apart::marks(false, window, cx))
            .children(apart::leave(false, window, cx));
        if apart::is_apart(window, cx) {
            let bar = apart::bar(cx).child(front).child(end.pe(px(8.)));
            return bar.into_any_element();
        }
        main_head(cx)
            .pe(px(8.))
            .child(front)
            .child(end)
            .into_any_element()
    }

    /// The files of the request by their names, where there are several.
    fn draw_names(
        &self,
        files: &[(File, Submitted)],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let paint = cx.paint();
        let names = files.iter().map(|(file, _)| {
            let open = self.reading.at == file.id;
            let id = file.id.clone();
            row()
                .id(SharedString::from(format!("file {}", file.id)))
                .role(gpui::Role::Tab)
                .aria_selected(open)
                .aria_label(file.name.clone())
                .relative()
                .flex_none()
                .max_w(px(180.))
                .h(px(28.))
                .px(px(10.))
                .rounded_full()
                .pressed(paint.focus_ring)
                .map(|name| match open {
                    true => name
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container),
                    false => name.hover(|name| name.bg(paint.state_hover)),
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(file.name.clone())),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.turn_to(&id, window, cx)))
                .named(format!("read {}", file.name))
        });
        (files.len() > 1).then(|| {
            row()
                .id("names")
                .role(gpui::Role::TabList)
                .flex_none()
                .gap(px(6.))
                .in_order()
                .overflow_x_scroll()
                .children(names.collect::<Vec<_>>())
                .into_any_element()
        })
    }

    /// The way from one to the next, and the zoom of a picture.
    fn draw_tools(&self, files: &[(File, Submitted)], cx: &mut Context<Self>) -> Option<Div> {
        let at = files
            .iter()
            .position(|(file, _)| file.id == self.reading.at)?;
        let is_picture = files[at].0.kind == "upload" && files[at].0.type_of() == "image";
        let steps = files.len() > 1;
        if !steps && !is_picture {
            return None;
        }
        let to = |name: &'static str,
                  icon: &str,
                  words: &str,
                  to: Option<usize>,
                  cx: &mut Context<Self>| {
            let id = to
                .and_then(|to| files.get(to))
                .map(|(file, _)| file.id.clone());
            icon_button(name, icon, cx.text(words))
                .disabled(id.is_none())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(id) = &id {
                        this.turn_to(id, window, cx);
                    }
                }))
                .named(name)
        };
        let count = format!("{} / {}", at + 1, files.len());
        let ways = steps.then(|| {
            row()
                .gap(px(6.))
                .child(to(
                    "previous",
                    "chevron_left",
                    "drive.review.previous",
                    at.checked_sub(1),
                    cx,
                ))
                .child(
                    div()
                        .relative()
                        .says(count.clone())
                        .named(format!("at {count}")),
                )
                .child(to(
                    "next",
                    "chevron_right",
                    "drive.review.next",
                    Some(at + 1),
                    cx,
                ))
        });
        let zoom = self.zoom;
        let zooms = is_picture.then(|| {
            let step =
                |name: &'static str, icon: &str, words: &str, to: u32, cx: &mut Context<Self>| {
                    icon_button(name, icon, cx.text(words))
                        .disabled(!(LEAST..=MOST).contains(&to))
                        .on_click(cx.listener(move |this, _, _, cx| this.zoom_to(to, cx)))
                        .named(name)
                };
            row()
                .gap(px(4.))
                .child(step(
                    "zoom-out",
                    "zoom_out",
                    "drive.review.zoomOut",
                    zoom - STEP,
                    cx,
                ))
                .child(
                    tiny_button("zoom-reset")
                        .worded(format!("{zoom}%"))
                        .tooltip(cx.text("drive.review.resetZoom"))
                        .on_click(cx.listener(|this, _, _, cx| this.zoom_to(NORMAL, cx)))
                        .named("zoom-reset"),
                )
                .child(step(
                    "zoom-in",
                    "zoom_in",
                    "drive.review.zoomIn",
                    zoom + STEP,
                    cx,
                ))
        });
        Some(
            row()
                .flex_none()
                .text_size(px(13.))
                .children(ways)
                .child(div().flex_1())
                .children(zooms),
        )
    }

    fn draw_file(&self, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let again = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.shown = None;
            cx.notify();
        });
        let says = |icon: &str, words: &str, cx: &App| {
            column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .p(px(24.))
                .child(large(icon).size(px(48.)))
                .child(div().text_center().says(cx.text(words)))
        };
        let missing = |cx: &App| {
            let again = small_button("again")
                .worded(cx.text("drive.preview.retry"))
                .on_click(again)
                .named("again");
            says("history", "drive.review.versionMissing", cx)
                .child(again)
                .named("version-missing")
                .into_any_element()
        };
        match &shown.view {
            View::Asks => waiting(cx).into_any_element(),
            View::Own(preview) => preview.clone().into_any_element(),
            View::Protected => says("lock", "drive.protected", cx)
                .named("protected")
                .into_any_element(),
            View::Missing => missing(cx),
            View::None => says("draft", "drive.noPreviewAvailable", cx)
                .named("no-preview")
                .into_any_element(),
            View::Page { page, .. } => {
                let (drawn, other) = {
                    let page = page.read(cx);
                    (page.is_drawn(), page.heads() == Some(true))
                };
                if other {
                    return missing(cx);
                }
                let cover = (!drawn).then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .bg(cx.paint().surface)
                        .child(waiting(cx))
                });
                div()
                    .relative()
                    .size_full()
                    .child(page.clone())
                    .children(cover)
                    .named(if drawn { "page-drawn" } else { "page-comes" })
                    .into_any_element()
            }
        }
    }

    fn draw_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let files = match self.files(cx) {
            Loaded::Waiting => return waiting(cx).into_any_element(),
            Loaded::Failed(error) => return self.draw_failed(&error, cx),
            Loaded::Ready(files) => files,
        };
        let Some(shown) = &self.shown else {
            return empty("draft", cx.text("drive.noPreviewAvailable"), None, cx)
                .into_any_element();
        };
        let unpinned = shown.one.version.is_none().then(|| {
            div()
                .relative()
                .flex_none()
                .child(quiet(cx.text("drive.review.unpinned"), cx))
                .named("unpinned")
        });
        column()
            .size_full()
            .p(px(12.))
            .gap(px(10.))
            .children(self.draw_names(&files, cx))
            .children(unpinned)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(cx.paint().divider_soft)
                    .child(self.draw_file(shown, cx)),
            )
            .children(self.draw_tools(&files, cx))
            .into_any_element()
    }
    fn draw_failed(&self, error: &CallError, cx: &mut Context<Self>) -> AnyElement {
        let again = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.drive.update(cx, |drive, cx| drive.read(cx));
            if let Some(review) = &this.review {
                review.update(cx, |review, cx| review.read(cx));
            }
        });
        failed(error, again, cx).into_any_element()
    }

    /// What was asked, by whom, and the decision under it.
    fn draw_review(&self, review: &Entity<Review>, cx: &mut Context<Self>) -> AnyElement {
        let line = cx.paint().outline_variant;
        let foot = review.update(cx, |review, cx| review.draw_foot(cx));
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(
                div()
                    .id("approval")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(review.clone()),
            )
            .children(foot.map(|foot| {
                foot.flex_none()
                    .px(px(16.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(line)
            }))
            .named("approval")
            .into_any_element()
    }
}

/// Where the page of the workspace shows that version.
fn address(one: &Submitted) -> Route {
    let route = Route::of(["file", &one.file]);
    match one.version {
        Some(version) => route
            .with("viewSnapshot", "1")
            .with("docVersion", version.to_string()),
        None => route,
    }
}

impl Focusable for Files {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Page for Files {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reading) = Reading::read(route) else {
            return;
        };
        if reading.approval != self.reading.approval || reading.main != self.reading.main {
            self.review = None;
            self.heard.truncate(1);
        }
        if reading != self.reading {
            (self.reading, self.alone) = (reading, false);
            self.focus.focus(window, cx);
            cx.notify();
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let main = self.reading.main.as_ref().unwrap_or(&self.reading.at);
        let file = self.drive.read(cx).get(main)?;
        Some(file.name.clone().into())
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(self.draw_head(window, cx))
    }
}

impl Render for Files {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle(window, cx);
        let apart = apart::is_apart(window, cx);
        let review = self.review.clone().filter(|_| !self.alone);
        let review = review.map(|review| self.draw_review(&review, cx));
        let files = self.draw_files(cx);
        let body = self
            .at
            .draw(|this: &mut Self| &mut this.at, files, review, cx);
        column()
            .size_full()
            .bg(cx.paint().surface)
            .track_focus(&self.focus)
            .on_key_down(move |event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && !apart {
                    Workspace::now(cx).update(cx, |_, cx| cx.emit(Leaves));
                }
            })
            .children((!apart).then(|| self.draw_head(window, cx)))
            .child(div().flex_1().min_h_0().child(body))
            .named("file-review")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_never_shown_as_the_file_is_now() {
        let file = |kind: &str, name: &str| File {
            kind: kind.into(),
            name: name.into(),
            ..File::default()
        };
        // Drive reads the bytes of that version.
        assert_eq!(way(&file("upload", "a.png"), Some(2)), Way::Own);
        assert_eq!(way(&file("upload", "a.pdf"), Some(2)), Way::Own);
        // The editors have it.
        for kind in KEEPS {
            assert_eq!(way(&file(kind, "a"), Some(2)), Way::Older);
            assert_eq!(way(&file(kind, "a"), None), Way::Now);
        }
        assert_eq!(way(&file("upload", "a.docx"), Some(2)), Way::Older);
        assert_eq!(way(&file("upload", "a.docx"), None), Way::Now);
        // These have no older version to show.
        assert_eq!(way(&file("pdf", "a"), Some(2)), Way::OnlyNewest);
        assert_eq!(way(&file("form", "a"), Some(2)), Way::None);
        let mut kept = file("doc", "a");
        kept.protected = Some(true);
        assert_eq!(way(&kept, Some(2)), Way::Protected);
        assert_eq!(
            address(&Submitted::new("a", Some(2))).to_string(),
            "#/file/a?viewSnapshot=1&docVersion=2"
        );
    }
}
