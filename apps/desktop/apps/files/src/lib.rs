//! A file that is open: the page's own editor or view of it, in the client's window or in one of its own (decision
//! 0145). A file is content of the web, so the workspace's page draws it (decision 0139, item 3). The client draws the
//! bar over it with the file's name, the menus and the tools of its editor, and brings what a browser would have around
//! the page.
//!
//! A file opens in stages, each as soon as it can be: its name, its menus and its tools as the last file of its kind had
//! them, with the outline of such a file under them; then the file itself, which the outline gives way to.

mod editor;
mod head;
mod outline;

use editor::{Editor, is_edited};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, ClipboardItem, Context, Entity, FocusHandle,
    Focusable, Global, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Subscription, Task, WeakEntity, Window, div,
};
use ows_api::drive::{FileVersions, FileVersionsInput};
use ows_ui::{
    Calls, Named, Page, Paints, Route, Words, Workspace,
    apart::{self, Alone, Kind},
    page,
    parts::{column, measured, toast},
};
use ows_web::{Happened, Part, WebPage, origins_of_site};

/// Lets the client open files. Once, when it starts.
pub fn offer() {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    apart::alone(Alone {
        under: &["file"],
        module: "drive",
        kind: Kind::FILE,
        page: page!(File),
    });
}

/// What the page of a file draws once the file is there, or what it says instead: an editor's document, the preview of
/// something else, a recording, a site.
const DRAWS: &str = concat!(
    ".univer-host canvas, .univer-host [contenteditable=true], .mi-host, .message, .editor-lost, ",
    ".dv-stage :is(canvas, img, video, audio, iframe), .dv-card, .dv-paper, .mr-transcript, ",
    ".mr-file-body video, .mr-file-body audio, .ss-app"
);
/// What Univer has over a document until it is loaded.
const WAITS: &str = "[data-u-comp=workbench-skeleton-content]";
/// The head of an editor that draws it itself, and of a site's: with the name, a way back and what is done with the file.
/// The client has none over it then.
const HEADS: &str = "a.editor-home, .editor-float, .ss-bar";
/// What the page has over a file that the window's bar has already: the way back, the file's mark and its name
/// (`modules/drive/client/Preview.tsx`).
const HEAD: &[&str] = &[
    ".dv-bar > a.dv-button:first-child",
    ".dv-bar > .dv-kind",
    ".dv-bar > h1",
];
/// The same over a recording: the bar of the app it belongs to, and the way back to it
/// (`modules/meet/client/RecordingFile.tsx`).
const RECORDING_HEAD: &[&str] = &[".ph-bar", ".mr-file-back"];

pub struct File {
    id: String,
    /// Where in the file it stands: at a comment, or on a slide.
    route: Route,
    /// Empty until the server or the page says it.
    name: SharedString,
    kind: SharedString,
    /// None until the file is known.
    page: Option<Entity<WebPage>>,
    /// Its menus and tools, where the client draws them.
    editor: Option<Entity<Editor>>,
    /// Its name while it is written.
    renames: Option<head::Renames>,
    /// What stands in the file's place.
    cover: Cover,
    /// Whether the person looks at it. What comes while they are elsewhere takes no keyboard from them.
    seen: bool,
    rest: Rest,
    /// How wide the place of the head is, in the client's window.
    wide: Pixels,
    focus: FocusHandle,
    heard: Vec<Subscription>,
}

/// The outline of the file over its page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cover {
    Stands,
    Fades,
    Gone,
}

/// Whether another file may have the page: once nobody looks at this one, and it has saved.
#[derive(Default)]
enum Rest {
    #[default]
    None,
    /// It saves.
    Comes(#[allow(dead_code, reason = "it runs as long as it is held")] Task<()>),
    Rests,
    /// Another file has the page. This one asks for one again when it is looked at.
    Gave,
}

/// The files of a window that nobody looks at. The page of one shows the next file in a fraction of the time that a new
/// page takes, and there is one page in the memory instead of two. Coming back to the first is as fast.
#[derive(Default)]
struct Resting(Vec<(AnyWindowHandle, WeakEntity<File>)>);
impl Global for Resting {}

impl File {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            id: String::new(),
            route: Route::default(),
            name: SharedString::default(),
            kind: SharedString::default(),
            page: None,
            editor: None,
            renames: None,
            cover: Cover::Stands,
            seen: false,
            rest: Rest::None,
            wide: Pixels::ZERO,
            focus: cx.focus_handle(),
            heard: vec![],
        }
    }

    /// Opens the page of the file, at once where its kind is known: from where it was opened, or from the last time.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (store, account) = {
            let workspace = Workspace::of(cx);
            (workspace.store.clone(), workspace.account())
        };
        let known_as = format!("file {}", self.id);
        let known = Workspace::file(&self.id, cx).or_else(|| {
            let (name, kind) = store.answer::<(String, String)>(&account, &known_as)?;
            Some((name.into(), kind.into()))
        });
        if let Some((name, kind)) = known {
            (self.name, self.kind) = (name, kind);
            self.show_kind(window, cx);
        }
        let input = FileVersionsInput {
            id: self.id.clone(),
        };
        cx.call_in::<FileVersions>(window, input, move |this, answer, window, cx| {
            let Ok(file) = answer else {
                // What the server does not say, the page says itself, such as why the file cannot be opened.
                if this.page.is_none() {
                    this.show_kind(window, cx);
                }
                return;
            };
            store.keep(&account, &known_as, &(&file.file_name, &file.file_kind));
            this.name = file.file_name.into();
            if this.page.is_none() || *this.kind != *file.file_kind {
                this.kind = file.file_kind.into();
                this.show_kind(window, cx);
            }
            cx.notify();
        });
    }

    /// Opens the page, once it is known whose frames it may show.
    fn show_kind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind != "site" {
            return self.show(vec![], window, cx);
        }
        let frames = origins_of_site(&self.id, cx);
        cx.spawn_in(window, async move |this, cx| {
            let frames = frames.await;
            let _ = this.update_in(cx, |this, window, cx| this.show(frames, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, frames: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let place = format!("file/{}", self.id);
        let route = self.route.clone();
        let edited = is_edited(&self.kind);
        let part = Part {
            framed: edited,
            hides: match self.kind.as_str() {
                "recording" => RECORDING_HEAD,
                _ => HEAD,
            },
            until: Some(DRAWS),
            waits: Some(WAITS),
            heads: Some(HEADS),
            ..Part::default()
        };
        let rested = edited.then(|| Self::page_at_rest(window, cx)).flatten();
        let page = match rested {
            Some(page) => {
                page.update(cx, |page, cx| page.turn(&place, route, cx));
                page
            }
            None => cx.new(|cx| WebPage::framing(&[&place], route, frames, part, window, cx)),
        };
        let told =
            cx.subscribe_in(
                &page,
                window,
                move |this, page, happened, window, cx| match happened {
                    Happened::Titled(_) => this.name_again(cx),
                    Happened::Framed => {
                        let head = page.read(cx).frame().head.as_ref();
                        if let Some(name) = head.map(|head| head.file.name.clone())
                            && this.name != name
                        {
                            this.name = name;
                        }
                        cx.notify();
                    }
                    Happened::Rename => {
                        // The name is written in the head.
                        if let Some(editor) = &this.editor {
                            editor.update(cx, |editor, cx| {
                                if editor.is_hidden() {
                                    editor.hide_menus(false, window, cx);
                                }
                            });
                        }
                        this.rename(window, cx)
                    }
                    Happened::Moved(route) => this.route = route.clone(),
                    Happened::Drawn => {}
                },
            );
        self.heard = vec![told, cx.observe(&page, Self::uncover)];
        self.editor =
            edited.then(|| cx.new(|cx| Editor::new(&self.kind, page.clone(), window, cx)));
        if self.seen {
            page.update(cx, |page, cx| page.take_keyboard(window, cx));
        }
        self.page = Some(page);
        self.cover = Cover::Stands;
        cx.notify();
    }

    /// Lets another file have the page once this one has saved.
    fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page.clone().filter(|_| is_edited(&self.kind)) else {
            return;
        };
        let (here, own) = (window.window_handle(), cx.weak_entity());
        let resting = &mut cx.default_global::<Resting>().0;
        resting.retain(|(_, file)| file.upgrade().is_some());
        if !resting.iter().any(|(_, file)| *file == own) {
            resting.push((here, own));
        }
        self.rest = match page.update(cx, |page, cx| page.rests(window, cx)) {
            None => Rest::Rests,
            Some(saves) => Rest::Comes(cx.spawn(async move |this, cx| {
                if saves.await {
                    let _ = this.update(cx, |this, _| this.rest = Rest::Rests);
                }
            })),
        };
    }
    /// The page of another file in this window that rests, if there is one.
    fn page_at_rest(window: &Window, cx: &mut Context<Self>) -> Option<Entity<WebPage>> {
        let (here, own) = (window.window_handle(), cx.entity_id());
        let resting = cx.try_global::<Resting>()?.0.iter();
        let others: Vec<_> = resting
            .filter(|(window, file)| *window == here && file.entity_id() != own)
            .filter_map(|(_, file)| file.upgrade())
            .collect();
        others.iter().find_map(|file| {
            let rests = {
                let file = file.read(cx);
                let page = file.page.as_ref();
                matches!(file.rest, Rest::Rests) && page.is_some_and(|it| it.read(cx).can_turn())
            };
            rests.then(|| file.update(cx, |file, _| file.gives_page()))?
        })
    }
    /// What is left is what the file is called.
    fn gives_page(&mut self) -> Option<Entity<WebPage>> {
        self.heard.clear();
        (self.editor, self.cover, self.rest) = (None, Cover::Stands, Rest::Gave);
        self.page.take()
    }

    /// Whether the page has a head of its own over the file. Until it says so, its kind does.
    fn heads_itself(&self, cx: &App) -> bool {
        let said = self.page.as_ref().and_then(|page| page.read(cx).heads());
        said.unwrap_or_else(|| self.kind == "site" || editor::heads_itself(&self.kind))
    }

    /// The outline gives way once the page has drawn, or says what is wrong, and stands again while it loads anew.
    fn uncover(&mut self, page: Entity<WebPage>, cx: &mut Context<Self>) {
        if !page.read(cx).is_drawn() {
            self.cover = Cover::Stands;
            return;
        }
        if self.cover != Cover::Stands {
            return;
        }
        self.cover = Cover::Fades;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(outline::FADES).await;
            let _ = this.update(cx, |this, cx| {
                if this.cover == Cover::Fades {
                    this.cover = Cover::Gone;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The name again, once the page has another title.
    fn name_again(&mut self, cx: &mut Context<Self>) {
        let input = FileVersionsInput {
            id: self.id.clone(),
        };
        cx.call::<FileVersions>(input, move |this, answer, cx| {
            if let Ok(file) = answer {
                this.name = file.file_name.into();
                cx.notify();
            }
        });
    }

    fn copy_link(&self, window: &mut Window, cx: &mut Context<Self>) {
        copy_link(&self.id, window, cx);
    }
}

fn copy_link(id: &str, window: &mut Window, cx: &mut App) {
    let route = Route::of(["file", id]);
    let link = format!("{}/{route}", Workspace::of(cx).api.address());
    cx.write_to_clipboard(ClipboardItem::new_string(link));
    toast(cx.text("files.linkCopied"), window, cx);
}

impl Page for File {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = route.part(1) else { return };
        if self.id.is_empty() {
            self.id = id.to_owned();
            self.route = route.clone();
            return self.ask(window, cx);
        }
        // A link to the file and nothing in it leaves the person where they are.
        if route.query.is_empty() && route.path.len() == 2 {
            return;
        }
        self.route = route.clone();
        if let Some(page) = &self.page {
            page.update(cx, |page, cx| page.go(route.clone(), window, cx));
        }
    }

    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.seen = shown;
        if !shown {
            return self.rest(window, cx);
        }
        if matches!(std::mem::take(&mut self.rest), Rest::Gave) {
            self.show_kind(window, cx);
        }
        match &self.page {
            Some(page) => page.update(cx, |page, cx| page.take_keyboard(window, cx)),
            None => self.focus.focus(window, cx),
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        Some(self.called(cx))
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(self.head(window, cx))
    }
    fn aside(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.heads_itself(cx).then(|| self.buttons(window, cx))
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let page = self.page.clone()?;
        Some(page.update(cx, |page, cx| page.leave(window, cx)))
    }
}

impl Focusable for File {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for File {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // In a window of its own the head is the window's bar. Here the person can put it away.
        let editor = self.editor.as_ref();
        let hidden = editor.is_some_and(|editor| editor.read(cx).is_hidden());
        let heads = !apart::is_apart(window, cx) && !self.heads_itself(cx) && !hidden;
        let head = heads.then(|| self.head(window, cx));
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        let cover = (self.cover != Cover::Gone)
            .then(|| outline::outline(&self.kind, self.cover == Cover::Fades, cx));
        column()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .children(head)
            .children(self.editor.clone())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .children(self.page.clone())
                    .children(cover.map(|cover| {
                        let cover = div().absolute().inset_0().child(cover);
                        let fades = self.cover == Cover::Fades;
                        cover.named(if fades { "outline-fades" } else { "outline" })
                    }))
                    .named("page"),
            )
            .child(measured(wide, cx))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("lib.rs"),
                include_str!("head.rs"),
                include_str!("outline.rs"),
                include_str!("editor/mod.rs"),
                include_str!("editor/bar.rs"),
                include_str!("editor/find.rs"),
                include_str!("editor/menu.rs"),
                include_str!("editor/pieces.rs"),
                include_str!("editor/tools.rs"),
            ],
            &["files."],
        );
    }
}
