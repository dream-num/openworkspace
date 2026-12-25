//! One file that is open.

use crate::{
    Files,
    editor::{Editor, is_edited},
};
use gpui::{App, AppContext, Context, Entity, Hsla, SharedString, Subscription, Window};
use ows_ui::{
    Route,
    kind::{look, of},
};
use ows_web::{Happened, Part, WebPage};

pub struct Tab {
    pub id: String,
    /// Where in the file it stands: at a comment, or on a slide.
    pub route: Route,
    /// Empty until the server or the page says it.
    pub name: SharedString,
    pub kind: SharedString,
    /// None until the file is known, and while it is put away.
    pub page: Option<Entity<WebPage>>,
    /// Its menus and tools, where the client draws them.
    pub editor: Option<Entity<Editor>>,
    pub looked: usize,
    heard: Option<Subscription>,
}

/// What a recording's page has besides the recording (`modules/meet/client/RecordingFile.tsx`): the bar of the app it
/// belongs to and the way back to it. The client has its own.
const RECORDING_BAR: &[&str] = &[".ph-bar", ".mr-file-back"];

impl Tab {
    pub fn new(id: String, route: Route) -> Self {
        Self {
            id,
            route,
            name: SharedString::default(),
            kind: SharedString::default(),
            page: None,
            editor: None,
            looked: 0,
            heard: None,
        }
    }

    pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Files>) {
        // A link to the file and nothing in it leaves the person where they are.
        if route.query.is_empty() && route.path.len() == 2 {
            return;
        }
        self.route = route.clone();
        if let Some(page) = &self.page {
            page.update(cx, |page, cx| page.go(route, window, cx));
        }
    }

    pub fn wake(&mut self, frames: Vec<String>, window: &mut Window, cx: &mut Context<Files>) {
        let place = format!("file/{}", self.id);
        let route = self.route.clone();
        let page = cx.new(|cx| match self.kind.as_str() {
            "recording" => {
                let part = Part {
                    hides: RECORDING_BAR,
                    ..Part::default()
                };
                WebPage::within(&[&place], route, part, window, cx)
            }
            kind if is_edited(kind) => {
                let part = Part {
                    framed: true,
                    ..Part::default()
                };
                WebPage::within(&[&place], route, part, window, cx)
            }
            _ => WebPage::framing(&[&place], route, frames, window, cx),
        });
        let id = self.id.clone();
        self.heard = Some(cx.subscribe_in(
            &page,
            window,
            move |this, page, happened, window, cx| match happened {
                Happened::Titled(_) => this.name_again(&id, cx),
                Happened::Framed => {
                    let head = page.read(cx).frame().head.as_ref();
                    if let Some(name) = head.map(|head| head.file.name.clone())
                        && let Some(tab) = this.tab_mut(&id).filter(|tab| tab.name != name)
                    {
                        tab.name = name;
                        cx.notify();
                    }
                }
                Happened::Rename => this.rename(&id, window, cx),
                Happened::Moved(route) => {
                    if let Some(tab) = this.tab_mut(&id) {
                        tab.route = route.clone();
                    }
                }
            },
        ));
        self.editor = is_edited(&self.kind)
            .then(|| cx.new(|cx| Editor::new(&self.kind, page.clone(), window, cx)));
        self.page = Some(page);
    }

    pub fn sleep(&mut self) {
        self.page = None;
        self.editor = None;
        self.heard = None;
    }

    /// Whether its name can be written in the tab.
    pub fn can_rename(&self, cx: &App) -> bool {
        let page = self.page.as_ref().map(|page| page.read(cx));
        let head = page.and_then(|page| page.frame().head.as_ref());
        head.is_some_and(|head| head.off.rename.is_none())
    }

    /// The icon of its kind, filled, and its color, both as Drive shows them.
    pub fn look(&self, cx: &App) -> (&'static str, Hsla) {
        look(of(&self.kind, &self.name), cx)
    }
}
