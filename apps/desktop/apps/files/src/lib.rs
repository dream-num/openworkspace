//! A file that is open: the page's own editor or view of it, in the client's window or in one of its own (decision
//! 0145). A file is content of the web, so the workspace's page draws it (decision 0139, item 3). The client draws the
//! bar over it with the file's name, the menus and the tools of its editor, and brings what a browser would have around
//! the page. What another app draws itself, as a form, is that app's page in the same place (`apart::draws`).
//!
//! A file opens in stages, each as soon as it can be: its name, its menus and its tools as the last file of its kind had
//! them, with the outline of such a file under them; then the file itself, which the outline gives way to.

mod editor;
mod head;
mod local;
pub use local::open as open_local;
mod outline;
mod projects;

use editor::{Editor, is_edited};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, ClipboardItem, Context, Entity, FocusHandle,
    Focusable, Global, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Subscription, Task, WeakEntity, Window, div,
};
use ows_api::drive::{FileVersions, FileVersionsInput};
use ows_ui::{
    Calls, Named, Page, Paints, Route, Words, Workspace,
    apart::{self, Alone, Drawn, Kind},
    beside, page,
    parts::{column, measured, toast},
    workspace::{News, Opened},
};
use ows_web::{Happened, Part, WebPage, loose, origins_of_sites};
use std::time::Duration;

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

/// Has a page ready for the first file, some time after the start, where the computer has the memory for one that may
/// never be needed.
pub fn make_ready(window: &mut Window, cx: &mut App) {
    if apart::awake() > 2 {
        loose::make_ahead(AHEAD, START, window, cx);
    }
}
/// How long the client is left alone with its own start, and with a file that has just been drawn.
const START: Duration = Duration::from_secs(5);
const DRAWN: Duration = Duration::from_millis(800);

/// The page that is made ahead has what the editors are made of.
const AHEAD: loose::Ahead = loose::Ahead {
    kind: "file",
    at: ows_web::editors,
    part: || part(""),
};
fn place_of(id: &str) -> String {
    format!("file/{id}")
}
/// Whether a file that sends the person there is left: its page goes back to the files once it is in the trash, and from
/// the words that stand in the place of one that is not there. The list is beside the file already, so that opening it
/// closes nothing.
fn is_list(to: &Route) -> bool {
    matches!(to.part(0), Some("files" | "folder" | "project"))
}

/// What the page of a file is asked to leave out and to tell.
fn part(kind: &str) -> Part {
    Part {
        // One that is made ahead is for the editors.
        framed: is_edited(kind) || kind.is_empty(),
        hides: match kind {
            "recording" => RECORDING_HEAD,
            _ => HEAD,
        },
        until: Some(DRAWS),
        doubts: Some(".message"),
        waits: Some(WAITS),
        heads: Some(HEADS),
        ..Part::default()
    }
}

pub struct File {
    id: String,
    /// Where in the file it stands: at a comment, or on a slide.
    route: Route,
    /// Empty until the server or the page says it.
    name: SharedString,
    kind: SharedString,
    /// None until the file is known.
    page: Option<Entity<WebPage>>,
    /// A read-only viewer of the cached original while Drive is unreachable.
    offline: Option<local::Offline>,
    /// The page of the app that draws such a file, in the place of the workspace's page.
    drawn: Option<(Drawn, Box<dyn Opened>)>,
    /// Its menus and tools, where the client draws them.
    editor: Option<Entity<Editor>>,
    /// The projects it belongs to, over an editor.
    projects: Option<Entity<projects::Linked>>,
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
    /// Asks what the file is once the workspace is back, where it was not there to say it.
    asks_again: Option<Subscription>,
    _goes: Subscription,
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

/// The files that are open and the windows they are in, the one that was left last at the end. Each keeps its page while
/// nobody looks at it, so that coming back to it is at once. Where a window has as many as the computer has memory for
/// (`apart::awake`), the next file gets the page of the one that was left first, and shows in it in a fraction of the
/// time that a new page takes.
#[derive(Default)]
struct Files(Vec<(AnyWindowHandle, WeakEntity<File>)>);
impl Global for Files {}

impl File {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::is_last(window, cx);
        Self {
            id: String::new(),
            route: Route::default(),
            name: SharedString::default(),
            kind: SharedString::default(),
            page: None,
            offline: None,
            drawn: None,
            editor: None,
            projects: None,
            renames: None,
            cover: Cover::Stands,
            seen: false,
            rest: Rest::None,
            wide: Pixels::ZERO,
            focus: cx.focus_handle(),
            heard: vec![],
            asks_again: None,
            _goes: cx.on_release(|this, cx| {
                if let Some(page) = this.page.take().filter(|_| is_edited(&this.kind)) {
                    loose::leave(&place_of(&this.id), page, cx);
                }
            }),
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
                if this.page.is_none() && this.drawn.is_none() && this.offline.is_none() {
                    this.show_kind(window, cx);
                }
                if this.kind.is_empty() {
                    this.ask_again(window, cx);
                }
                return;
            };
            store.keep(&account, &known_as, &(&file.file_name, &file.file_kind));
            this.name = file.file_name.into();
            let none = this.page.is_none() && this.drawn.is_none() && this.offline.is_none();
            if none || *this.kind != *file.file_kind {
                let was_unknown = this.kind.is_empty();
                this.kind = file.file_kind.into();
                let page = this.page.clone();
                match page.filter(|_| was_unknown && is_edited(&this.kind)) {
                    // It is made as one for the editors, and may show the file by now.
                    Some(page) => this.has(page, window, cx),
                    None => this.show_kind(window, cx),
                }
            }
            cx.notify();
        });
    }
    fn ask_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hub = Workspace::hub(cx);
        let again = cx.subscribe_in(&hub, window, |this, _, news, window, cx| {
            if matches!(news, News::Online(true) | News::Reread) {
                this.asks_again = None;
                this.ask(window, cx);
            }
        });
        self.asks_again = Some(again);
    }

    /// Opens the page, once it is known whose frames it may show.
    fn show_kind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.offline = None;
        if self.show_cached(false, window, cx) {
            return;
        }
        if let Some(drawn) = apart::drawn(&self.kind) {
            return self.draw(drawn, window, cx);
        }
        self.drawn = None;
        if self.kind != "site" {
            return self.show(vec![], window, cx);
        }
        self.has_assistant(window, cx);
        let frames = origins_of_sites(cx);
        cx.spawn_in(window, async move |this, cx| {
            let frames = frames.await;
            let _ = this.update_in(cx, |this, window, cx| this.show(frames, window, cx));
        })
        .detach();
        cx.notify();
    }

    /// The editor of a site has the assistant beside it in its page.
    fn has_assistant(&self, window: &Window, cx: &mut Context<Self>) {
        if self.seen && self.kind == "site" {
            let id = self.id.clone();
            window.defer(cx, move |window, cx| beside::has_own(&id, window, cx));
        }
    }

    /// Has the app draw it that such files belong to.
    fn draw(&mut self, drawn: Drawn, window: &mut Window, cx: &mut Context<Self>) {
        if self.drawn.is_some() {
            return;
        }
        let page = (drawn.page)(window, cx);
        page.go(&drawn.route(&self.route), window, cx);
        if self.seen {
            page.shown(true, window, cx);
        }
        self.drawn = Some((drawn, page));
        cx.notify();
    }

    fn show(&mut self, frames: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let place = place_of(&self.id);
        let route = self.route.clone();
        let edited = is_edited(&self.kind);
        let own = edited.then(|| self.own_page(cx)).flatten();
        let page = if let Some(page) = own {
            page.update(cx, |page, cx| {
                page.moves_to(window, cx);
                if !route.query.is_empty() {
                    page.go(route, window, cx);
                }
            });
            page
        } else if let Some(page) = edited.then(|| Self::other_page(window, cx)).flatten() {
            page.update(cx, |page, cx| {
                page.moves_to(window, cx);
                page.turn(&place, route, cx);
            });
            page
        } else {
            let part = part(&self.kind);
            cx.new(|cx| WebPage::framing(&[&place], route, frames, part, window, cx))
        };
        self.has(page, window, cx);
    }

    /// Shows the file in this page, with the menus and the tools of its editor.
    fn has(&mut self, page: Entity<WebPage>, window: &mut Window, cx: &mut Context<Self>) {
        let edited = is_edited(&self.kind);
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
                    Happened::Sent(to) => {
                        if is_list(to) {
                            apart::closes(window, cx);
                        }
                    }
                    // The next one will not wait for what the editors are made of.
                    Happened::Drawn if edited => {
                        if Self::others(window, cx).len() + 1 < apart::awake() {
                            loose::make_ahead(AHEAD, DRAWN, window, cx);
                        }
                    }
                    Happened::Drawn => {}
                    // Drive can already be serving the original while the live channel
                    // is still reconnecting. Do not replace a working preview then.
                    Happened::PreviewStarted => this.prepare_offline(window, cx),
                    Happened::PreviewOffline => {
                        this.show_cached(true, window, cx);
                    }
                },
            );
        self.heard = vec![told, cx.observe(&page, Self::uncover)];
        self.editor =
            edited.then(|| cx.new(|cx| Editor::new(&self.kind, page.clone(), window, cx)));
        if edited && self.projects.is_none() {
            let (id, name) = (self.id.clone(), self.name.clone());
            let linked = cx.new(|cx| projects::Linked::new(id, name, cx));
            self.heard.push(cx.observe(&linked, |_, _, cx| cx.notify()));
            self.projects = Some(linked);
        }
        if self.seen {
            page.update(cx, |page, cx| page.take_keyboard(window, cx));
        }
        self.cover = match page.read(cx).is_drawn() {
            true => Cover::Gone,
            false => Cover::Stands,
        };
        self.page = Some(page);
        cx.notify();
    }

    /// Lets another file have the page once this one has saved.
    fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page.clone().filter(|_| is_edited(&self.kind)) else {
            return;
        };
        Self::is_last(window, cx);
        self.rest = match page.update(cx, |page, cx| page.rests(window, cx)) {
            None => Rest::Rests,
            Some(saves) => Rest::Comes(cx.spawn(async move |this, cx| {
                if saves.await {
                    let _ = this.update(cx, |this, _| this.rest = Rest::Rests);
                }
            })),
        };
    }
    /// Puts this one at the end of the files.
    fn is_last(window: &Window, cx: &mut Context<Self>) {
        let (here, own) = (window.window_handle(), cx.weak_entity());
        let files = &mut cx.default_global::<Files>().0;
        files.retain(|(_, file)| *file != own && file.upgrade().is_some());
        files.push((here, own));
    }

    /// The page this file has in another window, which it leaves now, or had until a moment ago. It goes on in this one
    /// with all that was done in it.
    fn own_page(&self, cx: &mut Context<Self>) -> Option<Entity<WebPage>> {
        let own = cx.entity_id();
        let files = cx.try_global::<Files>()?.0.iter();
        let mut others = files.filter_map(|(_, file)| file.upgrade());
        let other = others.find(|file| file.entity_id() != own && file.read(cx).id == self.id);
        let page = other.and_then(|file| {
            let page = file.read(cx).page.as_ref()?;
            let can = page.read(cx).can_turn();
            can.then(|| file.update(cx, |file, _| file.gives_page()))?
        });
        page.or_else(|| loose::left_by(&place_of(&self.id), cx))
    }
    /// A page that has what the editors are made of: of the file that was left first, where no more pages are to stay,
    /// and otherwise the one that was made ahead.
    fn other_page(window: &Window, cx: &mut Context<Self>) -> Option<Entity<WebPage>> {
        let others = Self::others(window, cx);
        if others.len() < apart::awake() {
            return loose::made_ahead(AHEAD.kind, cx);
        }
        others.iter().find_map(|file| {
            let rests = {
                let file = file.read(cx);
                let page = file.page.as_ref();
                matches!(file.rest, Rest::Rests) && page.is_some_and(|it| it.read(cx).can_turn())
            };
            rests.then(|| file.update(cx, |file, _| file.gives_page()))?
        })
    }
    /// The files that were left in this window and have a page.
    fn others(window: &Window, cx: &Context<Self>) -> Vec<Entity<Self>> {
        let (here, own) = (window.window_handle(), cx.entity_id());
        let files = cx.try_global::<Files>();
        let files = files.into_iter().flat_map(|files| &files.0);
        files
            .filter(|(window, file)| *window == here && file.entity_id() != own)
            .filter_map(|(_, file)| file.upgrade())
            .filter(|file| file.read(cx).page.is_some())
            .collect()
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
    cx.write_to_clipboard(ClipboardItem::new_string(ows_ui::share::link(id, cx)));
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
        if self.offline.take().is_some() {
            return self.show_kind(window, cx);
        }
        if let Some((drawn, page)) = &self.drawn {
            page.go(&drawn.route(route), window, cx);
        }
        if let Some(page) = &self.page {
            page.update(cx, |page, cx| page.go(route.clone(), window, cx));
        }
    }

    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.seen = shown;
        if let Some((_, page)) = &self.drawn {
            return page.shown(shown, window, cx);
        }
        if !shown {
            return self.rest(window, cx);
        }
        self.has_assistant(window, cx);
        if matches!(std::mem::take(&mut self.rest), Rest::Gave) {
            self.show_kind(window, cx);
        }
        match &self.page {
            Some(page) => page.update(cx, |page, cx| page.resume_file(window, cx)),
            None => self.focus.focus(window, cx),
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let drawn = self.drawn.as_ref();
        drawn.map_or_else(|| Some(self.called(cx)), |(_, page)| page.title(cx))
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.drawn {
            Some((_, page)) => page.bar(window, cx),
            None => Some(self.head(window, cx)),
        }
    }
    fn aside(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some((_, page)) = &self.drawn {
            return page.aside(window, cx);
        }
        self.heads_itself(cx).then(|| self.buttons(window, cx))
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        if let Some((_, page)) = &self.drawn {
            return page.leave(window, cx);
        }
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
        if let Some((_, page)) = &self.drawn {
            return div().size_full().child(page.view());
        }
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
                    .children(self.offline.as_ref().map(|offline| offline.view.clone()))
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
    use super::*;

    #[test]
    fn a_file_is_left_for_the_list_and_not_for_another_place() {
        let left = |to: &str| is_list(&Route::parse(to, "").expect("a place"));
        assert!(left("#/files") && left("#/folder/one") && left("#/project/one"));
        assert!(!left("#/file/two") && !left("#/chat/room"));
    }

    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("lib.rs"),
                include_str!("head.rs"),
                include_str!("local.rs"),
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
