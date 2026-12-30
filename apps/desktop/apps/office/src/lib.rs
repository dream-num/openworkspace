//! The homes of the files that Office edits: Docs, Smart Docs, Sheets, Slides, Smart Tables, Whiteboard and PDF. Each
//! is an app of its own, as on the page, where one begins a file from a template and comes back to the last ones. A
//! file itself is the page's editor and opens as every file does. The page's are `ProductHome.tsx` with the kinds of
//! `modules/office/client/manifest.tsx`.

mod acts;
mod draw;
mod kinds;
mod mini;

use gpui::{
    App, AppContext, Context, Entity, IntoElement, Pixels, Render, Subscription, Window, px,
};
use gpui_component::{
    VirtualListScrollHandle,
    input::{InputEvent, InputState},
};
use kinds::{KINDS, Office};
use ows_ui::{
    Calls, Entry, Loaded, Page, Route, Words, Workspace,
    edge::Limits,
    lists::Lists,
    start::{
        Start, Starter, Starts, Tiles,
        recent::{File, Owner, Sort},
    },
    workspace::{Neighbor, Opened},
};

/// Under which names the client keeps how the files stand. All homes have the same, as on the page.
const SORT: &str = "office sort";
const IN_LINES: &str = "office in lines";

pub fn entries() -> Vec<Entry> {
    ows_ui::texts::add(
        include_str!(concat!(env!("OUT_DIR"), "/en.json")),
        include_str!(concat!(env!("OUT_DIR"), "/zh-CN.json")),
    );
    let entry = |office: &'static Office| Entry {
        id: office.kind(),
        name: office.name,
        module: "office",
        routes: office.routes,
        pinned: false,
        page: office.page,
    };
    KINDS.iter().map(entry).collect()
}
fn home<const AT: usize>(window: &mut Window, cx: &mut App) -> Box<dyn Opened> {
    Box::new(cx.new(|cx| Home::new(&KINDS[AT], window, cx)))
}

pub struct Home {
    office: &'static Office,
    /// Those of its kind, from the catalog of files.
    files: Loaded<Vec<File>>,
    search: Entity<InputState>,
    /// The templates over them.
    start: Start,
    owner: Owner,
    sort: Sort,
    /// Whether they stand in lines, and not as cards with their pictures.
    in_lines: bool,
    width: Pixels,
    scroll: VirtualListScrollHandle,
    /// The list beside the file that is open. There are no groups beside it.
    lists: Lists,
    open: Option<String>,
    /// The person is here: a change is read at once then, and otherwise when they come back.
    is_shown: bool,
    /// A file of another program is on its way.
    bringing: bool,
    _subscriptions: Vec<Subscription>,
}

impl Home {
    fn new(office: &'static Office, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("office.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe(&search, |_, _, event, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let changed = cx.follow(&["files.file.", "authorization.access."], |this, cx| {
            if this.is_shown || this.open.is_some() {
                this.read(cx);
            }
        });
        let mut this = Self {
            office,
            files: Loaded::Waiting,
            search,
            start: Start::new(office.about, window, cx),
            owner: Owner::default(),
            sort: Sort::default(),
            in_lines: false,
            width: px(0.),
            scroll: VirtualListScrollHandle::new(),
            lists: Lists::kept(office.kind(), 0., cx),
            open: None,
            is_shown: true,
            bringing: false,
            _subscriptions: vec![typed, changed],
        };
        this.recall(cx);
        this.read(cx);
        this
    }

    /// Takes how the person left the files the last time, in this home or in another.
    fn recall(&mut self, cx: &App) {
        self.start.recall(cx);
        self.sort = Sort::kept(SORT, cx);
        let store = &Workspace::of(cx).store;
        self.in_lines = store.choice(IN_LINES).unwrap_or(false);
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let kind = self.office.kind();
        cx.work(
            move |api| {
                let files: Vec<serde_json::Value> = api.get("/workspace-api/files")?;
                Ok(File::all(&files, kind))
            },
            |this, answer, cx| {
                this.files.take(answer);
                cx.notify();
            },
        );
    }

    /// The files the search and the choice of their owner leave, in the order the person chose.
    fn listed(&self, cx: &App) -> Vec<File> {
        let words = self.words(cx);
        let fits = |file: &&File| {
            self.owner.has(Some(file.is_mine())) && file.name.to_lowercase().contains(&words)
        };
        let files = self.files.ready().into_iter().flatten();
        let mut files: Vec<_> = files.filter(fits).cloned().collect();
        if self.sort == Sort::Title {
            files.sort_by_cached_key(|file| file.name.to_lowercase());
        } else {
            files.sort_by_key(|file| {
                std::cmp::Reverse((file.activity(self.sort), file.modified_at as i64))
            });
        }
        files
    }
    /// What is looked for among the files.
    fn words(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }
}

impl Starts for Home {
    fn start(&self) -> &Start {
        &self.start
    }
    fn start_mut(&mut self) -> &mut Start {
        &mut self.start
    }
    fn starters(&self) -> &'static [Starter] {
        self.office.starters()
    }
    fn tiles(&self, width: f32) -> Tiles {
        self.office.frame.tiles(width)
    }
    fn look(&self, window: &Window) -> (f32, f32) {
        self.office.frame.look(window.viewport_size().height.into())
    }
    fn edge(&self) -> f32 {
        (f32::from(self.width) - kinds::width(self.width.into())) / 2.
    }
    fn unseen(&self, words: &str, (width, _): (f32, f32), cx: &App) -> gpui::Div {
        mini::drawn(
            self.office.kind(),
            self.office.margins,
            words,
            None,
            width - 2.,
            cx,
        )
    }
    fn made(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

impl Page for Home {
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Start::make_blank(self, window, cx);
    }

    fn go(&mut self, _: &Route, _: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
    /// Coming back from a file, it was opened just now. Another home may have been told how files stand meanwhile, and
    /// nothing tells of a template that was published.
    fn shown(&mut self, shown: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.is_shown = shown;
        if shown && !matches!(self.files, Loaded::Waiting) {
            self.recall(cx);
            self.read(cx);
            self.start.read(cx);
            self.start.fold();
            cx.notify();
        }
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let kind = self.office.kind();
        let open = other.as_ref().and_then(|other| {
            let id = other.place.part(1)?;
            let known = Workspace::file(id, cx).is_some_and(|(_, own)| own == kind);
            let mut files = self.files.ready().into_iter().flatten();
            let own = known || files.any(|file| file.id == id);
            (other.place.part(0) == Some("file") && own).then(|| id.to_owned())
        });
        if self.open != open {
            self.open = open;
            self.start.fold();
            let files = self.listed(cx);
            let open = self.open.as_deref();
            if let Some(line) = files.iter().position(|file| Some(&*file.id) == open) {
                self.lists.sees(line);
            }
            cx.notify();
        }
        let other = other.filter(|_| self.open.is_some())?;
        Some(other.leaves(px(300.), 240., 520.))
    }
    fn keeps(&self, route: &Route) -> bool {
        route.path.len() == 1
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.open {
            Some(_) => self.draw_list(cx),
            None => self.draw_home(cx),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!(concat!(env!("OUT_DIR"), "/en.json")),
            include_str!(concat!(env!("OUT_DIR"), "/zh-CN.json")),
            &[
                include_str!("lib.rs"),
                include_str!("acts.rs"),
                include_str!("draw.rs"),
                include_str!("kinds.rs"),
                include_str!("mini.rs"),
            ],
            &["office."],
        );
    }

    #[test]
    fn every_home_is_an_app_of_its_own() {
        let entries = super::entries();
        let ids: Vec<_> = entries.iter().map(|entry| entry.id).collect();
        let page = ["doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"];
        assert_eq!(ids, page);
        assert!(entries.iter().all(|entry| entry.routes == [entry.id]));
    }
}
