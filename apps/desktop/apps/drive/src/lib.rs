//! Drive: the places on the left, the files of the one that is open, and the details of a file beside them. The
//! page's app is `modules/drive/client/Drive.tsx`. Like the page it reads the whole list of the person's files at
//! once and works out each place from it, so that a folder opens without waiting.

mod access;
mod activity;
mod acts;
mod advanced;
mod approve;
mod ask;
mod bar;
mod beside;
mod cards;
mod catalog;
mod choosing;
pub mod computer;
mod content;
mod convert;
mod departments;
mod desk;
mod details;
mod disk;
mod extensions;
mod file;
mod files;
mod find;
mod governance;
mod images;
mod import;
mod labels;
mod lacking;
mod leaving;
mod listing;
mod members;
mod menus;
mod moving;
mod naming;
mod new_drive;
mod notify;
mod overview;
mod pages;
mod panel;
mod place;
mod preview;
mod publish;
mod query;
mod refused;
mod review;
mod roster;
mod settings;
mod share;
mod side;
mod templates;
mod transfers;
mod usage;

use activity::Activity;
use ask::Asking;
use catalog::Catalog;
use computer::{At, Folder, Here, SetsUp, SyncFolder};
use details::{Details, Part, Told};
use extensions::Extension;
use file::File;
use find::Finder;
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, IntoElement,
    Pixels, Render, ScrollStrategy, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::VirtualListScrollHandle;
use listing::{Asked, Found, Listing, Sort};
use overview::Overview;
use ows_api::drive::{
    LabelDefinitionList, LabelDefinitionListInput, PolicyCreationGet, PolicyCreationGetInput,
    PolicyCreationGetOutput, StorageSummary, StorageSummaryInput, StorageSummaryOutput,
    label_definition_list::Definition,
};
use ows_ui::{
    Answer, CallError, Calls, Entry, Loaded, Page, Paints, Route, Words, Workspace,
    apart::{self, Alone, Kind},
    beside::Leaves,
    edge::Limits,
    lists::Lists,
    open, page,
    pane::{Pane, Room},
    parts::column,
    workspace::Neighbor,
};
use place::{Also, Place};
use preview::Preview;
use query::Query;
use roster::Roster;
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc};
use transfers::{Over, State, Transfers, Way};
use usage::Holding;

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    desk::offer();
    ows_ui::share::draws(share::dialog);
    // A file that is shown here stands alone as a document does: at the right of the list, or in a window.
    apart::alone(Alone {
        under: &["drive", "preview"],
        module: "drive",
        kind: Kind::FILE,
        page: page!(Drive),
    });
    // The files of a request, as they were submitted.
    apart::alone(Alone {
        under: &ows_ui::review::UNDER,
        module: "drive",
        kind: Kind::FILE,
        page: page!(review::place::Files),
    });
    Entry {
        id: "drive",
        name: "drive.name",
        module: "files",
        routes: place::ROUTES,
        pinned: true,
        page: page!(Drive),
    }
}

/// How many files the home shows at first.
const HOME: usize = 14;
/// The list of files in what the client keeps, and the layout among its choices.
const FILES: &str = "/workspace-api/files";
const GRID: &str = "files as cards";

pub struct Drive {
    catalog: Loaded<Arc<Catalog>>,
    place: Place,
    /// The chips over the list, of every place but a search.
    filter: Query,
    sorts: HashMap<&'static str, Sort>,
    grid: bool,
    home: usize,
    /// What a search found beside the names here, and what kept it from looking.
    found: Found,
    problem: Option<CallError>,
    finder: Entity<Finder>,
    overview: Option<Entity<Overview>>,
    /// The labels of the organization a file can have.
    labels: Vec<Definition>,
    /// What this installation adds to Drive.
    extensions: Vec<Extension>,
    listing: Listing,
    rows: files::Rows,
    /// How wide the list was when it was last drawn, for the cards of a row.
    width: Pixels,
    scroll: VirtualListScrollHandle,
    choice: choosing::Choice,
    focus: FocusHandle,
    new_button: Rc<Cell<Option<Bounds<Pixels>>>>,
    transfers: Entity<Transfers>,
    creation: Loaded<PolicyCreationGetOutput>,
    storage: Loaded<StorageSummaryOutput>,
    holding: Holding,
    roster: Roster,
    /// What happened with the files, on the page of its own.
    activity: Option<Entity<Activity>>,
    /// The sync folder, where the client has one, what of the list is in it, and its own place.
    synced: Option<Entity<Folder>>,
    here: Here,
    computer: Option<Entity<SyncFolder>>,
    /// Copies of the files that are being dragged, for when they leave the window.
    leaving: leaving::Leaving,
    /// The details of a file beside the list, which follow the one that is chosen.
    details: Option<Entity<Details>>,
    details_at: Pane,
    /// The places at the left, as wide as the person draws them.
    lists: Lists,
    /// The file that is shown, where this page stands alone for one.
    preview: Option<Entity<Preview>>,
    /// The file that is open at the right of the list.
    beside: Option<beside::Open>,
    /// Stands in place of the files where an address leads to nothing the person can open.
    asking: Option<Entity<Asking>>,
    /// The shared drives in the list on the left are shown.
    drives_shown: bool,
    /// Raised by each change made here. A list that was asked for before it is out of date, and another follows.
    turn: usize,
    /// A file that was just made or sent, to be chosen as soon as it is in the list.
    wanted: Option<String>,
    /// The shared drive that is open is to be managed as soon as it is in the list.
    managed: bool,
    /// The file an address asked to share, until the list says where it lies.
    to_share: Option<String>,
    /// Where one types which of the shared drives to list.
    drive_name: Option<naming::Naming>,
    /// The file that was just sent, for which a copy to edit is offered as soon as it is in the list.
    offered: Option<String>,
    /// The transfer whose file is to be chosen so.
    awaited: Option<usize>,
    /// What comes from another tool. It goes on while its dialog is closed.
    importing: Option<Entity<import::Import>>,
    _subscriptions: Vec<Subscription>,
}

impl Drive {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let transfers = cx.new(|_| Transfers::default());
        let _subscriptions = vec![
            cx.follow(&["files.", "drive.", "authorization."], Self::read),
            cx.follow(&roster::CHANGES, |this, cx| this.keep_roster(true, cx)),
            cx.observe(&transfers, |_, _, cx| cx.notify()),
            cx.subscribe_in(&transfers, window, Self::transferred),
        ];
        let mut this = Self {
            catalog: Loaded::Waiting,
            place: Place::Home,
            details_at: Pane::kept("drive", Room::DETAILS, cx),
            lists: Lists::kept("drive", 0., cx),
            filter: Query::default(),
            sorts: HashMap::new(),
            grid: Workspace::of(cx)
                .store
                .choice(GRID)
                .unwrap_or_else(|| Workspace::of(cx).api.is_offline()),
            home: HOME,
            found: Found::default(),
            problem: None,
            finder: Finder::new(window, cx),
            overview: None,
            labels: vec![],
            extensions: vec![],
            listing: Listing::default(),
            rows: files::Rows::default(),
            width: px(0.),
            scroll: VirtualListScrollHandle::new(),
            choice: choosing::Choice::default(),
            focus: cx.focus_handle(),
            new_button: Rc::default(),
            transfers,
            creation: Loaded::Waiting,
            storage: Loaded::Waiting,
            holding: Holding::default(),
            roster: Roster::default(),
            activity: None,
            synced: None,
            here: Here::default(),
            computer: None,
            leaving: leaving::Leaving::default(),
            details: None,
            preview: None,
            beside: None,
            asking: None,
            drives_shown: true,
            turn: 0,
            wanted: None,
            managed: false,
            to_share: None,
            drive_name: None,
            offered: None,
            awaited: None,
            importing: None,
            _subscriptions,
        };
        this.follow_folder(cx);
        this.read_kept(cx);
        this.read_extensions(cx);
        this.read(cx);
        this
    }

    /// The list as it was last, for the moment until the workspace answers, and for when it does not.
    fn read_kept(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.last_of::<Vec<File>>(FILES),
            |this, kept, cx| {
                if let (Some(files), None) = (kept, this.catalog.ready()) {
                    this.take(Ok(files), cx);
                }
            },
        );
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let turn = self.turn;
        cx.work(
            |api| api.get::<Vec<File>>(FILES),
            move |this, answer, cx| {
                if this.turn == turn {
                    this.take(answer, cx);
                }
            },
        );
        cx.read::<PolicyCreationGet>("", PolicyCreationGetInput {}, |this, answer, _| {
            this.creation.take(answer);
        });
        let input = LabelDefinitionListInput {
            include_archived: None,
        };
        cx.read::<LabelDefinitionList>("", input, |this, answer, _| {
            if let Ok(all) = answer {
                this.labels = all;
                this.labels.retain(|one| one.state == "active");
            }
        });
        cx.read::<StorageSummary>("", StorageSummaryInput {}, |this, answer, _| {
            this.storage.take(answer);
        });
        self.keep_holding(true, cx);
    }

    fn take(&mut self, answer: Answer<Vec<File>>, cx: &mut Context<Self>) {
        self.catalog
            .take(answer.map(|files| Arc::new(Catalog::new(files))));
        self.arrange_again(cx);
    }

    /// Changes the list here at once, before the workspace has. What it answers comes after.
    fn alter(&mut self, ids: &[String], change: impl Fn(&mut File), cx: &mut Context<Self>) {
        self.turn += 1;
        if let Some(catalog) = self.catalog.ready() {
            let mut files = catalog.all().to_vec();
            files
                .iter_mut()
                .filter(|file| ids.contains(&file.id))
                .for_each(change);
            self.catalog = Loaded::Ready(Arc::new(Catalog::new(files)));
            self.arrange_again(cx);
        }
    }

    fn transferred(
        &mut self,
        transfers: &Entity<Transfers>,
        over: &Over,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let transfers = transfers.read(cx);
        let Some(transfer) = transfers.get(over.id) else {
            return;
        };
        if let State::Failed(error) = &transfer.state {
            let error = error.clone();
            return refused::offer(&error, window, cx);
        }
        if transfer.job.way == Way::Up && transfer.state == State::Done {
            if self.awaited == Some(over.id) {
                self.wanted = transfer.made.file.clone();
                self.offered = self.wanted.clone();
            }
            // Of many the list is read once, and whenever the workspace tells of one.
            if transfers.going() == 0 {
                self.turn += 1;
                self.read(cx);
            }
        }
    }

    fn sort(&self) -> Sort {
        self.sorts
            .get(self.place.name())
            .copied()
            .unwrap_or_else(|| Sort::of(&self.place))
    }

    /// Works out what is shown anew, after the place, a filter or the order changed.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        self.arrange_as(false, cx);
    }
    /// The same after the files alone changed. Beside a document the lines stay where they are: the person goes from one
    /// to the next.
    fn arrange_again(&mut self, cx: &mut Context<Self>) {
        self.arrange_as(self.beside.is_some(), cx);
    }
    fn arrange_as(&mut self, stay: bool, cx: &mut Context<Self>) {
        if let Some(catalog) = self.catalog.ready() {
            let listing = listing::list(&Asked {
                catalog,
                place: &self.place,
                filter: &self.filter,
                sort: self.sort(),
                found: &self.found,
                clock: &Workspace::of(cx).clock,
                most: self.home,
            });
            let before = std::mem::take(&mut self.listing);
            self.listing = if stay {
                listing.staying(&before)
            } else {
                listing
            };
            self.choice.keep(&self.listing);
            self.look_here(cx);
            self.keep_roster(false, cx);
        }
        self.lay_out();
        if let Some(id) = &self.wanted
            && let Some(row) = self.rows.of(id)
        {
            self.choice.only(id);
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            self.wanted = None;
        }
        cx.notify();
    }

    /// Shows the details of a file, or another part of those that are shown.
    fn inform(&mut self, file: &File, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        // Beside a document there is no room for them.
        if self.beside.is_some() {
            Workspace::now(cx).update(cx, |_, cx| cx.emit(Leaves));
        }
        let told = self.told(file, cx);
        let (file, drive) = (file.clone(), cx.entity().downgrade());
        self.details = Some(cx.new(|cx| Details::new(file, told, part, drive, window, cx)));
        cx.notify();
    }
    fn told(&self, file: &File, cx: &App) -> Told {
        let over = self.files().map(|files| files.path(file));
        let mut path: Vec<String> = over
            .into_iter()
            .flatten()
            .map(|folder| folder.name.clone())
            .collect();
        path.reverse();
        if file.drive_id.is_none() && !file.is_shared() {
            path.insert(0, cx.text("drive.page.files").to_string());
        }
        Told {
            location: if path.is_empty() {
                self.location_of(file, cx)
            } else {
                path.join(" / ").into()
            },
            owner: self.owner_of(file, cx),
        }
    }
    /// Asks for access in place of a folder that is not among the person's files, and opens the management of a shared
    /// drive an address asked for, once the list says which it is.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offered = self.offered.as_ref().and_then(|id| self.get(id)).cloned();
        if let Some(file) = offered {
            self.offered = None;
            self.offer_a_copy(&file, window, cx);
        }
        let id = match (&self.to_share, &self.place) {
            (Some(id), _) | (None, Place::Folder(id)) => id.clone(),
            (None, Place::Preview(seen)) => seen.id.clone(),
            _ => String::new(),
        };
        let Some(files) = self.files().filter(|_| !id.is_empty()) else {
            self.asking = None;
            return;
        };
        match files.get(&id).cloned() {
            Some(file) if self.to_share.is_some() => {
                (self.to_share, self.asking) = (None, None);
                self.share_where_it_lies(&file, window, cx);
            }
            Some(file) if matches!(self.place, Place::Preview(_)) => {
                self.asking = None;
                self.keep_preview(file, window, cx);
            }
            Some(folder) => {
                self.asking = None;
                if std::mem::take(&mut self.managed) && folder.is_drive() {
                    self.manage(&folder, window, cx);
                }
            }
            None if self
                .asking
                .as_ref()
                .is_none_or(|asking| asking.read(cx).id != id) =>
            {
                if self.to_share.is_some() {
                    // As for a folder that is not here: nothing of the place before stays around it.
                    self.show(Place::Folder(id.clone()), window, cx);
                }
                self.asking = Some(cx.new(|cx| Asking::new(id, window, cx)));
            }
            None => {}
        }
    }

    /// Shows the file the place names, and tells the one that is shown what the list has of it now.
    fn keep_preview(&mut self, file: File, window: &mut Window, cx: &mut Context<Self>) {
        let Place::Preview(seen) = self.place.clone() else {
            return;
        };
        match self.preview.clone() {
            Some(preview) if preview.read(cx).seen == seen => {
                preview.update(cx, |preview, cx| preview.tell(file, cx));
            }
            _ => {
                let drive = cx.entity();
                self.preview = Some(cx.new(|cx| Preview::new(file, seen, drive, window, cx)));
            }
        }
    }

    /// The details that are open go with the one file that is chosen, and take what the list has of it now.
    fn keep_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(details) = self.details.clone() else {
            return;
        };
        let (shown, part) = {
            let details = details.read(cx);
            (details.file.id.clone(), details.part)
        };
        let chosen = self.chosen();
        match chosen.as_slice() {
            [one] if one.id != shown => self.inform(&one.clone(), part, window, cx),
            _ => {
                let Some(file) = self.get(&shown).cloned() else {
                    // It was deleted, or is no longer shared.
                    if self.files().is_some() {
                        self.details = None;
                    }
                    return;
                };
                let told = self.told(&file, cx);
                details.update(cx, |details, cx| details.tell(file, told, cx));
            }
        }
    }

    fn files(&self) -> Option<&Catalog> {
        self.catalog.ready().map(Arc::as_ref)
    }
    fn get(&self, id: &str) -> Option<&File> {
        self.files()?.get(id)
    }
    /// The folder that is open: where a new file goes. None at the top of the person's own files.
    fn folder(&self) -> Option<&File> {
        match &self.place {
            Place::Folder(id) => self.get(id),
            _ => None,
        }
    }

    fn show(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        if self.place == place {
            return;
        }
        self.place = place;
        self.preview = None;
        self.filter = Query::default();
        self.drive_name = self.name_drives(window, cx);
        self.home = HOME;
        self.choice = choosing::Choice::default();
        self.scroll = VirtualListScrollHandle::new();
        self.focus.focus(window, cx);
        let words = match &self.place {
            Place::Search(query) => Some((query.line_of_words(), query.words.join(" "))),
            _ => None,
        };
        let (line, question) = words.unwrap_or_default();
        self.finder
            .update(cx, |finder, cx| finder.tell(line, window, cx));
        self.overview = match self.overview.take().filter(|_| !question.is_empty()) {
            Some(overview) => {
                overview.update(cx, |overview, cx| overview.tell(question, cx));
                Some(overview)
            }
            None if question.is_empty() => None,
            None => {
                let drive = cx.entity();
                Some(cx.new(|cx| Overview::new(drive, question, cx)))
            }
        };
        self.activity = (self.place == Place::Activity).then(|| {
            let drive = cx.entity().downgrade();
            cx.new(|cx| Activity::new(drive, cx))
        });
        self.computer = (self.place == Place::Computer).then(|| {
            let computer = cx.new(|cx| SyncFolder::new(At::Drive, cx));
            cx.subscribe_in(&computer, window, |this, _, _: &SetsUp, window, cx| {
                this.open_settings(window, cx);
            })
            .detach();
            computer
        });
        self.follow_folder(cx);
        self.look_for(cx);
        self.arrange(cx);
    }
}

impl Focusable for Drive {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Page for Drive {
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let button = self.new_button.get();
        // The menu reads the current folder and its permissions from this same view.
        window.defer(cx, move |window, cx| {
            ows_ui::shortcuts::popup(window, cx, button, |menu, window, cx| {
                menus::new_files(menu, &view, window, cx)
            });
        });
    }

    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some((place, also)) = Place::of(route) else {
            return;
        };
        let shared = match &also {
            Also::Share(id) => Some(id.clone()),
            _ => None,
        };
        // What stands in place of a file that is not here says it in other words than for a folder.
        if self.to_share != shared {
            (self.to_share, self.asking) = (shared, None);
            cx.notify();
        }
        // Where that file lies is known once the list is there: `settle` goes there.
        if matches!(also, Also::Share(_)) {
            return;
        }
        self.show(place, window, cx);
        match also {
            Also::NewDrive if Self::makes_drives(cx) => self.new_drive(window, cx),
            Also::Members => self.managed = true,
            Also::NewDrive | Also::Share(_) | Also::Nothing => {}
        }
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        self.stand_beside(other, cx)
    }
    fn waiting(&self, cx: &App) -> Option<usize> {
        Some(self.decides(cx))
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        let preview = self.preview.as_ref()?.read(cx);
        Some(preview.file.name.clone().into())
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let preview = self.preview.clone().filter(|_| self.asking.is_none())?;
        Some(preview.update(cx, |preview, cx| preview.draw_bar(window, cx)))
    }
    fn keeps(&self, route: &Route) -> bool {
        matches!(Place::of(route), Some((place, Also::Nothing)) if place.lists_files())
    }
}

/// Goes to a place as a link does, so that the arrows of the bar lead back.
fn go(place: &Place, window: &mut Window, cx: &mut App) {
    open(place.route(), window, cx);
}

impl Render for Drive {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.new_button.set(None);
        self.settle(window, cx);
        self.keep_holding(false, cx);
        self.keep_details(window, cx);
        if matches!(self.place, Place::Preview(_)) {
            return self.draw_alone(window, cx);
        }
        if let Some(open) = &self.beside {
            return self.draw_beside(open, cx);
        }
        let list = column().relative().size_full();
        let list = match self.computer.clone() {
            // It has a head of its own, without what narrows a list of files.
            Some(computer) => list.child(computer),
            None => list
                .child(self.draw_head(window, cx))
                .child(div().flex_1().min_h_0().child(match &self.activity {
                    Some(activity) => activity.clone().into_any_element(),
                    None => self.draw_files(cx),
                })),
        };
        let list = list.child(self.transfers.clone());
        let details = self.details.clone().map(IntoElement::into_any_element);
        let content =
            self.details_at
                .draw(|this: &mut Self| &mut this.details_at, list, details, cx);
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists
            .draw(|this| &mut this.lists, side, content, cx)
            .bg(cx.paint().surface)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    /// Every text the code names is there, in both languages.
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("computer/activity.rs"),
                include_str!("computer/begin.rs"),
                include_str!("computer/choose.rs"),
                include_str!("computer/folder.rs"),
                include_str!("computer/here.rs"),
                include_str!("computer/kept.rs"),
                include_str!("computer/on.rs"),
                include_str!("computer/open.rs"),
                include_str!("computer/settings.rs"),
                include_str!("computer/trouble.rs"),
                include_str!("computer/view.rs"),
                include_str!("activity.rs"),
                include_str!("acts.rs"),
                include_str!("advanced.rs"),
                include_str!("approve.rs"),
                include_str!("approve/attached.rs"),
                include_str!("approve/who.rs"),
                include_str!("ask.rs"),
                include_str!("bar.rs"),
                include_str!("beside.rs"),
                include_str!("content.rs"),
                include_str!("convert.rs"),
                include_str!("departments.rs"),
                include_str!("desk.rs"),
                include_str!("desk/layouts.rs"),
                include_str!("desk/page.rs"),
                include_str!("details.rs"),
                include_str!("disk.rs"),
                include_str!("extensions.rs"),
                include_str!("files.rs"),
                include_str!("find.rs"),
                include_str!("governance.rs"),
                include_str!("images.rs"),
                include_str!("import.rs"),
                include_str!("import/chosen.rs"),
                include_str!("import/report.rs"),
                include_str!("labels.rs"),
                include_str!("lacking.rs"),
                include_str!("lib.rs"),
                include_str!("members.rs"),
                include_str!("leaving.rs"),
                include_str!("menus.rs"),
                include_str!("moving.rs"),
                include_str!("naming.rs"),
                include_str!("new_drive.rs"),
                include_str!("notify.rs"),
                include_str!("overview.rs"),
                include_str!("pages.rs"),
                include_str!("pages/find.rs"),
                include_str!("panel.rs"),
                include_str!("place.rs"),
                include_str!("preview.rs"),
                include_str!("preview/play.rs"),
                include_str!("preview/zoom.rs"),
                include_str!("publish.rs"),
                include_str!("refused.rs"),
                include_str!("review.rs"),
                include_str!("review/approval.rs"),
                include_str!("review/place.rs"),
                include_str!("roster.rs"),
                include_str!("settings.rs"),
                include_str!("share.rs"),
                include_str!("share/adding.rs"),
                include_str!("share/field.rs"),
                include_str!("share/found.rs"),
                include_str!("share/general.rs"),
                include_str!("share/look.rs"),
                include_str!("share/names.rs"),
                include_str!("share/panel.rs"),
                include_str!("share/people.rs"),
                include_str!("share/public.rs"),
                include_str!("share/rules.rs"),
                include_str!("share/send.rs"),
                include_str!("share/settings.rs"),
                include_str!("side.rs"),
                include_str!("templates.rs"),
                include_str!("usage.rs"),
            ],
            &["drive."],
        );
    }
}
