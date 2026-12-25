//! A file that is open: the page's own editor or view of it, in a window of its own (decision 0143). A file is content
//! of the web, so the workspace's page draws it (decision 0139, item 3). The client draws the window's bar with the
//! file's name, the menus and the tools of its editor, and brings what a browser would have around the page.

mod editor;
mod head;

use editor::{Editor, is_edited};
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Task, Window, div, prelude::FluentBuilder,
};
use ows_api::drive::{FileVersions, FileVersionsInput};
use ows_ui::{
    Calls, Named, Page, Paints, Route, Words, Workspace,
    apart::{self, Alone, Kind},
    page,
    parts::{column, toast, waiting},
};
use ows_web::{Happened, Part, WebPage, origins_of_site};

/// Lets every file open in a window of its own. Once, when the client starts.
pub fn offer() {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    apart::alone(Alone {
        first: "file",
        module: "drive",
        kind: Kind::FILE,
        page: page!(File),
    });
}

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
    focus: FocusHandle,
    heard: Option<Subscription>,
}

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
            focus: cx.focus_handle(),
            heard: None,
        }
    }

    /// What the file is, before its page is opened: its name for the window, and whose frames the page may show.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = FileVersionsInput {
            id: self.id.clone(),
        };
        cx.call_in::<FileVersions>(window, input, move |this, answer, window, cx| {
            // What the server does not say, the page says itself, such as why the file cannot be opened.
            let (name, kind) = answer
                .map(|file| (file.file_name, file.file_kind))
                .unwrap_or_default();
            this.name = name.into();
            this.kind = kind.into();
            if this.kind != "site" {
                return this.show(vec![], window, cx);
            }
            let frames = origins_of_site(&this.id, cx);
            cx.spawn_in(window, async move |this, cx| {
                let frames = frames.await;
                let _ = this.update_in(cx, |this, window, cx| this.show(frames, window, cx));
            })
            .detach();
        });
    }

    fn show(&mut self, frames: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let place = format!("file/{}", self.id);
        let route = self.route.clone();
        let edited = is_edited(&self.kind);
        let hides = match self.kind.as_str() {
            "recording" => RECORDING_HEAD,
            _ => HEAD,
        };
        let page = cx.new(|cx| {
            if frames.is_empty() {
                let part = Part {
                    framed: edited,
                    hides,
                    ..Part::default()
                };
                WebPage::within(&[&place], route, part, window, cx)
            } else {
                WebPage::framing(&[&place], route, frames, window, cx)
            }
        });
        self.heard = Some(cx.subscribe_in(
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
                Happened::Rename => this.rename(window, cx),
                Happened::Moved(route) => this.route = route.clone(),
            },
        ));
        self.editor =
            edited.then(|| cx.new(|cx| Editor::new(&self.kind, page.clone(), window, cx)));
        page.update(cx, |page, cx| page.take_keyboard(window, cx));
        self.page = Some(page);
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
        let route = Route::of(["file", &self.id]);
        let link = format!("{}/{route}", Workspace::of(cx).api.address());
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        toast(cx.text("files.linkCopied"), window, cx);
    }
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

    fn title(&self, cx: &App) -> Option<SharedString> {
        Some(self.called(cx))
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(self.head(window, cx))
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        column()
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.paint().surface)
            .children(self.editor.clone())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .map(|place| match self.page.clone() {
                        Some(page) => place.child(page),
                        None => place.child(waiting(cx)),
                    })
                    .named("page"),
            )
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
                include_str!("editor/mod.rs"),
                include_str!("editor/bar.rs"),
                include_str!("editor/find.rs"),
                include_str!("editor/menu.rs"),
                include_str!("editor/tools.rs"),
            ],
            &["files."],
        );
    }
}
