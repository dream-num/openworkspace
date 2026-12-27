//! Sites: the person's sites, starting a new one, and everything about one that is not its content: publishing, who
//! sees it, its versions, its visits and what was proposed for it. A site itself is made of web content: the page draws
//! it (`seen`), and its editor opens as a file does (decision 0139, item 3). Both stand at the right of the sites. The
//! page's app is `modules/sites/client/`.

mod access;
mod company;
mod cover;
mod detail;
mod home;
mod organization;
mod publish;
mod recent;
mod seen;
mod start;

pub use company::company_entry;

use detail::Detail;
use gpui::{
    App, AppContext, ClipboardItem, Context, Div, Entity, IntoElement, ParentElement, Pixels,
    Render, SharedString, Styled, Subscription, Window, div, px,
};
use gpui_component::{
    VirtualListScrollHandle,
    input::{InputEvent, InputState},
};
use organization::Organization;
use ows_api::{
    drive::{FileTrash, FileTrashInput, FileUpdate, FileUpdateInput},
    office::{TemplateBuiltinGallery, TemplateBuiltinGalleryInput, TemplateBuiltinGalleryOutput},
    sites::{ProjectList, ProjectListInput, project_list::Project as Site},
};
use ows_ui::{
    Answer, Calls, Entry, Loaded, Named, Page, Route, Words, Workspace,
    apart::{self, Alone, Kind},
    edge::Limits,
    lists::Lists,
    page,
    pane::{Pane, Room},
    parts::{Ask, confirm, toast, toast_problem},
    workspace::Neighbor,
};
use ows_web::Stand;
use recent::{File, Owner, Sort};
use seen::Seen;
use std::collections::HashMap;

fn add_texts() {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
}

pub fn entry() -> Entry {
    add_texts();
    // The first that fits is taken.
    for under in [&["sites", "view"][..], &["sites", "preview"], &["sites"]] {
        apart::alone(Alone {
            under,
            module: "sites",
            kind: Kind::FILE,
            page: page!(Stand<Seen>),
        });
    }
    Entry {
        id: "sites",
        name: "sites.name",
        module: "sites",
        routes: &["sites"],
        pinned: true,
        page: page!(Sites),
    }
}

/// What a site is edited in before the groups have room beside it as well.
const CONTENT: f32 = 640.;

pub struct Sites {
    sites: Loaded<Vec<Site>>,
    view: &'static str,
    search: Entity<InputState>,
    whole_gallery: bool,
    /// Which templates administrators took out of the gallery, and the groups they made.
    gallery: TemplateBuiltinGalleryOutput,
    /// What is looked for in the gallery, and the kind that is shown.
    seek: Entity<InputState>,
    kind: Option<String>,
    organization: Organization,
    /// No templates stand over the sites.
    no_templates: bool,
    /// How high they stand there, with the gallery when it is open.
    start_high: Pixels,
    /// Why nobody may make a site, where the organization forbids it.
    refusal: Option<SharedString>,
    /// What the catalog of files has of the sites, by their ids.
    files: HashMap<String, File>,
    owner: Owner,
    sort: Sort,
    /// Whether the sites stand in lines, and not as cards with their pictures.
    in_lines: bool,
    width: Pixels,
    scroll: VirtualListScrollHandle,
    lists: Lists,
    /// The site that is open at the right, by its id or its address.
    open: Option<String>,
    /// What there is to know of one, where no site is open.
    detail: Option<Entity<Detail>>,
    pane: Pane,
    /// A site is being made: a second click makes no second one.
    making: bool,
    _subscriptions: Vec<Subscription>,
}

impl Sites {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = cx.text("sites.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let placeholder = cx.text("sites.templates.search");
        let seek = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let [typed, sought] = [&search, &seek].map(|field| {
            cx.subscribe(field, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            })
        });
        let changed = cx.follow(
            &["sites.", "files.file.", "authorization.access."],
            Self::read,
        );
        let mut this = Self {
            sites: Loaded::Waiting,
            view: "all",
            search,
            whole_gallery: false,
            gallery: Default::default(),
            seek,
            kind: None,
            organization: Organization::default(),
            no_templates: Workspace::of(cx)
                .store
                .choice(home::NO_TEMPLATES)
                .unwrap_or(false),
            start_high: px(0.),
            refusal: None,
            files: HashMap::new(),
            owner: Owner::default(),
            sort: Sort::kept(cx),
            in_lines: Workspace::of(cx)
                .store
                .choice(home::IN_LINES)
                .unwrap_or(false),
            width: px(0.),
            scroll: VirtualListScrollHandle::new(),
            lists: Lists::kept("sites", CONTENT, cx),
            open: None,
            detail: None,
            pane: Pane::kept("sites", Room::DETAILS, cx),
            making: false,
            _subscriptions: vec![typed, sought, changed],
        };
        this.read(cx);
        this.read_templates(cx);
        this.read_policy(cx);
        let input = TemplateBuiltinGalleryInput {
            kind: "site".into(),
        };
        cx.read::<TemplateBuiltinGallery>("site", input, |this, answer, cx| {
            if let Ok(gallery) = answer {
                this.gallery = gallery;
                cx.notify();
            }
        });
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.read_files(cx);
        cx.read::<ProjectList>("", ProjectListInput {}, |this, answer, cx| {
            this.sites.take(answer);
            this.complete(cx);
            cx.notify();
        });
    }

    /// Where the details of a site are.
    fn about(id: &str) -> Route {
        Route::of(["sites"]).with("details", id)
    }
    fn select(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let same = |open: &Entity<Detail>| open.read(cx).site() == id;
        if self.detail.as_ref().is_some_and(same) {
            return;
        }
        let (this, id) = (cx.entity().downgrade(), id.to_owned());
        self.detail = Some(cx.new(|cx| Detail::new(this, id, window, cx)));
        cx.notify();
    }

    fn rename(&mut self, site: &Site, window: &mut Window, cx: &mut Context<Self>) {
        let name = site.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let (shown, this, id) = (input.clone(), cx.entity(), site.id.clone());
        Ask::new(cx.text("sites.rename"), cx.text("sites.save"))
            .width(420.)
            .open(
                move |_, cx| ows_ui::parts::input(&shown, cx).into_any_element(),
                move |window, cx| {
                    let name = input.read(cx).value().trim().to_owned();
                    if name.is_empty() {
                        return false;
                    }
                    let input = FileUpdateInput {
                        id: id.clone(),
                        name: Some(name),
                        ..Default::default()
                    };
                    this.update(cx, |_, cx| {
                        cx.call_in::<FileUpdate>(window, input, |this, answer, window, cx| {
                            this.took(answer.map(|_| ()), "sites.renamed", window, cx);
                        });
                    });
                    true
                },
                window,
                cx,
            );
    }

    fn trash(&mut self, site: &Site, window: &mut Window, cx: &mut Context<Self>) {
        let (this, id) = (cx.entity(), site.id.clone());
        let lead = if site.published.is_some() {
            "sites.trashPublishedLead"
        } else {
            "sites.trashLead"
        };
        confirm(
            cx.text_with("sites.trashNamed", &[("name", (&site.name).into())]),
            cx.text(lead),
            cx.text("sites.trash"),
            true,
            move |window, cx| {
                let input = FileTrashInput { id: id.clone() };
                let id = id.clone();
                this.update(cx, |_, cx| {
                    cx.call_in::<FileTrash>(window, input, move |this, answer, window, cx| {
                        if answer.is_ok()
                            && let Some(open) = &this.detail
                            && open.read(cx).site() == id
                        {
                            this.detail = None;
                        }
                        this.took(answer.map(|_| ()), "sites.trashed", window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    fn took(
        &mut self,
        answer: Answer<()>,
        said: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(()) => toast(cx.text(said), window, cx),
            Err(error) => toast_problem(&error, window, cx),
        }
        self.read(cx);
    }
}

/// The address others open the published site at, `<workspace>/s/<name>`.
fn published_at(address: &str, cx: &App) -> String {
    format!("{}/s/{address}", Workspace::of(cx).api.address())
}
fn copy_link(address: &str, window: &mut Window, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(published_at(address, cx)));
    toast(cx.text("sites.linkCopied"), window, cx);
}

/// A control the tour finds by its name.
fn place(name: impl Into<String>, control: impl IntoElement) -> Div {
    div().relative().child(control).named(name)
}

/// Who did something, and through which program.
fn with(name: &str, via: Option<&str>, cx: &App) -> SharedString {
    match via {
        Some(via) => cx.text_with("sites.byVia", &[("name", name.into()), ("via", via.into())]),
        None => name.to_owned().into(),
    }
}
/// What is said of a time and of who did it: `9:46 PM · Ada`.
fn by(at: f64, (name, via): (&str, Option<&str>), cx: &App) -> SharedString {
    use ows_ui::When;
    let who = with(name, via, cx);
    format!("{} \u{b7} {who}", cx.clock().short(at as i64)).into()
}

impl Page for Sites {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(site) = route.get("details") {
            self.select(site, window, cx);
        }
        cx.notify();
    }
    /// Coming back from a site, it was opened just now.
    fn shown(&mut self, shown: bool, _: &mut Window, cx: &mut Context<Self>) {
        if shown && self.sites.ready().is_some() {
            self.read_files(cx);
            self.read_policy(cx);
            // Nothing tells of a template that was published meanwhile.
            self.read_templates(cx);
        }
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        // The files open the editor of a site, and of much else.
        let open = other.and_then(|other| {
            let named = seen::site_of(other.place)?;
            let known = self.sites.ready().into_iter().flatten();
            let mut known = known.filter(|site| seen::is(site, named));
            let own = other.place.part(0) == Some("sites") || known.next().is_some();
            own.then(|| named.to_owned())
        });
        let other = other.filter(|_| open.is_some());
        let stands = self.lists.beside(other.as_ref(), cx);
        if self.open != open || was != stands.is_some() {
            self.open = open;
            let sites = self.listed(cx);
            if let Some(line) = sites.iter().position(|site| self.is_open(site)) {
                self.lists.sees(line);
            }
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        route.path.len() == 1 && route.get("details").is_none()
    }
}

impl Render for Sites {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.lists.is_beside() {
            self.draw_list(cx)
        } else {
            let detail = self.detail.clone().map(IntoElement::into_any_element);
            let home = self.draw_home(cx);
            self.pane
                .draw(|this: &mut Self| &mut this.pane, home, detail, cx)
                .into_any_element()
        };
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists.draw(|this| &mut this.lists, side, content, cx)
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
                include_str!("access.rs"),
                include_str!("company.rs"),
                include_str!("cover.rs"),
                include_str!("detail.rs"),
                include_str!("home.rs"),
                include_str!("organization.rs"),
                include_str!("publish.rs"),
                include_str!("recent.rs"),
                include_str!("seen.rs"),
                include_str!("start.rs"),
            ],
            &["sites."],
        );
    }
}
