//! The sites a person has: which ones the side shows, the way to start one, the list, and the chosen one beside it.

use crate::{Sites, copy_link, cover, place, recent::SORT, seen};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, ObjectFit, Role, SharedString, Stateful, Window,
    div, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
};
use ows_api::sites::project_list::Project as Site;
use ows_ui::{
    Loaded, Named, Paints, Route, When, Words, Workspace, beside, lists,
    marks::app_mark,
    parts::{
        Waits, Worded, column, empty, failed, heading, icon_button, main_head, measured,
        menu_danger, menu_item, side, side_head, side_row, side_section, small_button, symbol,
        waiting_rows,
    },
    picture::picture,
    pieces::{finder, star},
    start::{
        EDGE, Grid, Start, Starts, high,
        recent::{
            Owner, Row, Says, Sort, draw_card, draw_layout, draw_line, draw_owner, draw_page,
            draw_sort, draw_title, rows, strip,
        },
    },
    tip::Tip,
    workspace::open_in_browser,
};

const VIEWS: [(&str, &str); 3] = [
    ("all", "app-sites"),
    ("mine", "edit"),
    ("visible", "visibility"),
];
const STATES: [(&str, &str); 2] = [("published", "language"), ("draft", "draft")];
/// Under which name the client keeps whether sites stand in lines.
pub const IN_LINES: &str = "sites in lines";
fn belongs(site: &Site, view: &str) -> bool {
    match view {
        "mine" => site.access.can_edit,
        "visible" => !site.access.can_edit,
        "published" => site.published.is_some(),
        "draft" => site.published.is_none(),
        _ => true,
    }
}
fn has_words(site: &Site, words: &str) -> bool {
    let address = site.address.as_deref().unwrap_or_default();
    site.name.to_lowercase().contains(words) || address.contains(words)
}

impl Sites {
    pub(crate) fn draw_home(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("sites.view.{}", self.view));
        let make = small_button("make")
            .primary()
            .icon(symbol("add").size(px(16.)))
            .worded(cx.text("sites.create"))
            .waits(self.start.refusal().is_some(), cx)
            .when_some(self.start.refusal(), |make, reason| make.tip(reason))
            .on_click(cx.listener(|this, _, window, cx| Start::make_blank(this, window, cx)))
            .named("make");
        // The assistant builds a site with the person, where the workspace has one.
        let helps = beside::all(cx).iter().any(|one| one.id == "copilot");
        let build = helps.then(|| {
            small_button("build")
                .child(star(16.))
                .worded(cx.text("sites.buildWithAi"))
                .on_click(|_, window, cx| {
                    let prompt = cx.text("sites.buildPrompt");
                    let route = Route::of(["copilot"]).with("prompt", prompt.as_ref());
                    beside::ask(route, window, cx);
                })
                .named("build")
        });
        let head = main_head(cx)
            .child(div().flex_1().min_w_0().child(heading(title)))
            .child(place("search", finder(&self.search, cx)))
            .children(build)
            .child(make);
        // How many cards stand beside each other is a matter of the width there is.
        let measured = measured(
            |this: &mut Self, room, cx| {
                if (this.width - room.width).abs() > px(1.) {
                    this.width = room.width;
                    cx.notify();
                }
            },
            cx,
        );
        let width = f32::from(self.width) - 2. * EDGE;
        column()
            .size_full()
            .bg(cx.paint().content)
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(measured)
                    .children((width > 0.).then(|| self.draw_page(width, cx))),
            )
            .into_any_element()
    }

    /// The sites that the side and the search leave.
    pub(crate) fn listed(&self, cx: &App) -> Vec<Site> {
        let words = self.search.read(cx).value().trim().to_lowercase();
        let shown = |site: &&Site| belongs(site, self.view) && has_words(site, &words);
        let sites = self.sites.ready().into_iter().flatten();
        let mut sites: Vec<_> = sites.filter(shown).cloned().collect();
        if self.sort == Sort::Title {
            sites.sort_by_cached_key(|site| site.name.to_lowercase());
        } else {
            // They come with the last changed first, which decides between two of the same time.
            sites.sort_by_key(|site| std::cmp::Reverse(self.activity(site)));
        }
        sites
    }
    /// The line over the sites: whose they are, how they stand and in which order.
    fn draw_title(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let searches = !self.search.read(cx).value().trim().is_empty();
        let title = match searches {
            true => cx.text("ui.start.searchResults"),
            false => cx.text("sites.recent"),
        };
        let owner = draw_owner(self.owner, |this: &mut Self, owner| this.owner = owner, cx);
        let layout = |this: &mut Self, in_lines, cx: &App| {
            this.in_lines = in_lines;
            Workspace::of(cx).store.choose(IN_LINES, &in_lines);
        };
        let sort = |this: &mut Self, sort: Sort, cx: &App| {
            this.sort = sort;
            sort.keep(SORT, cx);
        };
        let mut tools = vec![
            draw_layout(self.in_lines, layout, cx).into_any_element(),
            draw_sort(self.sort, sort, cx).into_any_element(),
        ];
        // Without the templates there is no line of theirs for it.
        if self.start.is_away() {
            tools.push(Start::draw_menu(self, cx).into_any_element());
        }
        let by = self.in_lines.then(|| self.sort.text(cx));
        draw_title(title, None, owner, by, tools, (width, EDGE), cx)
    }
    /// The sites at the left of the one that is open.
    pub(crate) fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("sites.view.{}", self.view));
        let make = icon_button("make", "add", cx.text("sites.create"))
            .on_click(cx.listener(|this, _, window, cx| Start::make_blank(this, window, cx)))
            .named("make");
        let head = self.lists.head(|this| &mut this.lists, title, make, cx);
        let sites = self.listed(cx);
        let list = if let Some(state) = self.state(&sites, cx) {
            div().flex_1().min_h_0().child(state)
        } else {
            let count = sites.len();
            let line =
                move |this: &mut Self, at: usize, window: &mut Window, cx: &mut Context<Self>| {
                    this.draw_short(&sites[at], window, cx)
                };
            self.lists.lines(count, line, cx)
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(lists::search(&self.search, cx))
            .child(list)
            .into_any_element()
    }
    fn draw_short(&self, site: &Site, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = match &site.published {
            Some(_) => cx.text("sites.published"),
            None => cx.text("sites.draft"),
        };
        let more = match (&site.address, site.updated_at) {
            (Some(address), _) => format!(" \u{b7} /s/{address}"),
            (None, Some(at)) => format!(" \u{b7} {}", cx.clock().short(at as i64)),
            _ => String::new(),
        };
        let id = SharedString::from(site.id.clone());
        // Its name: `active` gives it.
        let item = lists::item(id, self.is_open(site), cx)
            .child(self.draw_sheet(site, (44., 32.), window, cx))
            .child(lists::words(
                site.name.clone(),
                format!("{state}{more}"),
                cx,
            ));
        self.active(item, site, cx)
    }
    pub(crate) fn is_open(&self, site: &Site) -> bool {
        self.open
            .as_deref()
            .is_some_and(|open| seen::is(site, open))
    }
    /// The small picture of a site before its name.
    fn draw_sheet(
        &self,
        site: &Site,
        (wide, high): (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let version = site.updated_at.unwrap_or_default() as i64;
        let sheet = match picture(&cover_of(&site.id, version), window, cx) {
            Some(picture) => div().size_full().child(
                picture
                    .size_full()
                    .rounded(px(3.))
                    .object_fit(ObjectFit::Cover),
            ),
            None => cover::drawn(self.template_of(site), wide, (3., 3.), window, cx),
        };
        div()
            .flex_none()
            .w(px(wide))
            .h(px(high))
            .overflow_hidden()
            .rounded(px(4.))
            .border_1()
            .border_color(cx.paint().card_outline)
            .child(sheet)
    }

    pub(crate) fn template_of(&self, site: &Site) -> Option<&str> {
        self.files.get(&site.id)?.template_id.as_deref()
    }

    pub(crate) fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        side(cx)
            .child(side_head(cx.text("sites.name"), div()))
            .children(VIEWS.map(|view| self.draw_view(view, cx)))
            .child(side_section(cx.text("sites.states")))
            .children(STATES.map(|view| self.draw_view(view, cx)))
    }

    fn draw_view(&self, (view, icon): (&'static str, &str), cx: &mut Context<Self>) -> AnyElement {
        let open = self.view == view;
        // The open one is filled where its icon has a filled form.
        let icon = match icon {
            "visibility" | "draft" if open => symbol(&format!("{icon}-fill")),
            icon => symbol(icon),
        };
        side_row(view, cx.text(&format!("sites.view.{view}")), open, cx)
            .child(icon.size(px(18.)))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(ows_ui::cut::cut(cx.text(&format!("sites.view.{view}")))),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view = view;
                this.lists.chose();
                // The details beside the list are those of a site in it.
                let open = this
                    .detail
                    .as_ref()
                    .map(|open| open.read(cx).site().to_owned());
                let mut sites = this.sites.ready().into_iter().flatten();
                if open.is_some_and(|open| !sites.any(|one| one.id == open && belongs(one, view))) {
                    this.detail = None;
                }
                cx.notify();
            }))
            .named(format!("view {view}"))
            .into_any_element()
    }

    fn draw_page(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let words = self.search.read(cx).value().trim().to_lowercase();
        let starts = self.view == "all" && words.is_empty() && !self.start.is_away();
        let mut sites = self.listed(cx);
        sites.retain(|site| {
            let file = self.files.get(&site.id);
            self.owner.has(file.map(|file| file.is_mine()))
        });
        let grid = Grid::of(width);
        let rows = rows(
            starts,
            sites.len(),
            (!self.in_lines).then_some(grid.cards),
            // By their names they stand under no day.
            |at| (self.sort != Sort::Title).then(|| self.section_of(&sites[at], cx)),
        );
        let draw = move |this: &Self,
                         row: &Row,
                         at: usize,
                         window: &mut Window,
                         cx: &mut Context<Self>| match row {
            Row::Title => this.draw_title(width, cx).into_any_element(),
            Row::Cards(_) => this.draw_card(&sites[at], grid.card, window, cx),
            Row::Line(_) => this.draw_line(&sites[at], width, cx),
            _ => div()
                .children(this.state(&sites, cx))
                .size_full()
                .into_any_element(),
        };
        let measures = (width, high(grid.card), strip(self.tiles(width)));
        draw_page(self, rows, measures, &self.scroll, draw, cx)
    }

    /// What stands in the place of the sites where there are none.
    fn state(&self, sites: &[Site], cx: &mut Context<Self>) -> Option<AnyElement> {
        let words = self.search.read(cx).value().trim().to_lowercase();
        match &self.sites {
            Loaded::Waiting => Some(waiting_rows(6).into_any_element()),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.sites = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                Some(failed(error, retry, cx).into_any_element())
            }
            Loaded::Ready(_) if sites.is_empty() => {
                if words.is_empty() {
                    let lead = match self.view {
                        "all" if self.owner != Owner::Others => "sites.noneLead",
                        _ => "sites.noneInView",
                    };
                    let empty = empty("app-sites", cx.text("sites.none"), Some(cx.text(lead)), cx);
                    return Some(empty.named("empty").into_any_element());
                }
                let clear = small_button("clear-search")
                    .worded(cx.text("ui.start.clearSearch"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search
                            .update(cx, |field, cx| field.set_value("", window, cx));
                        cx.notify();
                    }))
                    .named("clear-search");
                let empty = empty("app-sites", cx.text("sites.noneFound"), None, cx);
                let empty = empty.child(div().pt(px(6.)).child(clear));
                Some(empty.named("empty").into_any_element())
            }
            Loaded::Ready(_) => None,
        }
    }

    fn is_chosen(&self, site: &Site, cx: &App) -> bool {
        let detail = self.detail.as_ref();
        detail.is_some_and(|detail| detail.read(cx).site() == site.id)
    }

    /// What every site does wherever it stands: a click opens it at the right, and the second press of a double click
    /// takes it from there into a window of its own.
    fn active(&self, stands: Stateful<Div>, site: &Site, cx: &mut Context<Self>) -> AnyElement {
        let (this, context_of, opened) = (cx.entity(), site.clone(), place_of(site));
        stands
            .role(Role::Button)
            .aria_label(site.name.clone())
            .aria_selected(self.is_chosen(site, cx))
            .tab_index(0)
            .relative()
            .cursor_pointer()
            .on_click(move |_, window, cx| ows_ui::open(opened.clone(), window, cx))
            .context_menu(move |menu, _, cx| menu_of_site(menu, &this, &context_of, cx))
            .named(format!("site {}", site.name))
            .into_any_element()
    }

    fn draw_more(&self, site: &Site, cx: &mut Context<Self>) -> Div {
        let (this, menu_of) = (cx.entity(), site.clone());
        let more = div().named(format!("more {}", site.name)).child(
            icon_button("more", "more_vert", cx.text("sites.more"))
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                    menu_of_site(menu, &this, &menu_of, cx)
                }),
        );
        // The menu is its own: a click on it does not choose the site behind it.
        div().flex_none().occlude().child(more)
    }

    fn draw_card(
        &self,
        site: &Site,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let version = site.updated_at.unwrap_or_default() as i64;
        let sheet = match picture(&cover_of(&site.id, version), window, cx) {
            Some(picture) => div().size_full().child(
                picture
                    .w(px(width - 2.))
                    .h(px(high(width) - 2.))
                    .rounded_t(px(7.))
                    .object_fit(ObjectFit::Fill),
            ),
            None => cover::drawn(self.template_of(site), width - 2., (7., 0.), window, cx),
        };
        let says = self.says(site, self.happened(site, cx), cx);
        let card = draw_card(says, sheet, (width, high(width)), cx);
        self.active(card, site, cx)
    }

    /// What a card and a line show. Under the pointer the name says whether the site is out and where, which stands in
    /// its details as well.
    fn says(&self, site: &Site, when: SharedString, cx: &mut Context<Self>) -> Says {
        let state = match site.published {
            Some(_) => cx.text("sites.published"),
            None => cx.text("sites.draft"),
        };
        let address = match &site.address {
            Some(address) => format!("/s/{address}").into(),
            None => cx.text("sites.noAddress"),
        };
        let about = SharedString::from(format!("{state} \u{b7} {address}"));
        Says {
            id: site.id.clone().into(),
            name: Says::name(site.name.clone()).tip(about).into_any_element(),
            mark: app_mark("sites", 20., cx),
            when,
            more: self.draw_more(site, cx).into_any_element(),
            chosen: self.is_chosen(site, cx),
        }
    }

    fn draw_line(&self, site: &Site, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let owner = self.files.get(&site.id).map(|file| file.owner(cx));
        let says = self.says(site, self.when(site, cx), cx);
        let line = draw_line(says, owner.unwrap_or_default(), width, cx);
        self.active(line, site, cx)
    }
}

/// The picture the workspace makes of a site as its draft stood then.
pub fn cover_of(site: &str, version: i64) -> String {
    let site = ows_ui::route::encode(site);
    format!("/workspace-api/files/{site}/cover?v={version}")
}

/// Where the site is opened: its editor for those who may edit it, and the published site for everyone else.
pub fn place_of(site: &Site) -> Route {
    if site.access.can_edit {
        Route::of(["file", &site.id])
    } else {
        Route::of(["sites", "view", &site.id])
    }
}

/// What can be done with a site, by what the person may do.
fn menu_of_site(menu: PopupMenu, sites: &Entity<Sites>, site: &Site, cx: &mut App) -> PopupMenu {
    let act = |item: PopupMenuItem,
               act: fn(&mut Sites, &Site, &mut Window, &mut Context<Sites>)| {
        let (sites, site) = (sites.clone(), site.clone());
        item.on_click(move |_, window, cx| {
            sites.update(cx, |sites, cx| act(sites, &site, window, cx));
        })
    };
    let to = |item: PopupMenuItem, route: Route| {
        item.on_click(move |_, window, cx| ows_ui::open(route.clone(), window, cx))
    };
    let mut menu = menu.item(to(
        menu_item("site-details", "info", cx.text("sites.details")),
        Sites::about(&site.id),
    ));
    if site.access.can_edit {
        menu = menu.item(to(
            menu_item("edit-site", "edit", cx.text("sites.edit")),
            Route::of(["file", &site.id]),
        ));
        if site.version > 0 {
            menu = menu.item(to(
                menu_item("preview-site", "visibility", cx.text("sites.preview")),
                preview_of(&site.id, site.version),
            ));
        }
    }
    if site.published.is_some() {
        menu = menu.item(to(
            menu_item("view-site", "language", cx.text("sites.viewPublished")),
            Route::of(["sites", "view", &site.id]),
        ));
        if let Some(address) = site.address.clone() {
            menu = menu.item(
                menu_item("copy-link", "link", cx.text("sites.copyLink"))
                    .on_click(move |_, window, cx| copy_link(&address, window, cx)),
            );
        }
    }
    let route = place_of(site);
    menu = menu.item(
        menu_item("open-browser", "open_in_new", cx.text("sites.browser"))
            .on_click(move |_, _, cx| open_in_browser(&route, cx)),
    );
    if site.access.can_edit {
        menu = menu.separator().item(act(
            menu_item("rename-site", "text_fields", cx.text("sites.rename")),
            Sites::rename,
        ));
    }
    if site.access.can_manage {
        menu = menu.item(act(
            menu_danger("trash-site", "delete", cx.text("sites.trash"), cx),
            Sites::trash,
        ));
    }
    menu
}

pub fn preview_of(site: &str, version: i64) -> Route {
    Route::of(["sites", "preview", site, &version.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_shows_what_belongs_there() {
        let mut site = Site {
            id: "s1".into(),
            name: "Team home".into(),
            address: Some("team".into()),
            ..Default::default()
        };
        assert!(belongs(&site, "visible") && belongs(&site, "draft") && !belongs(&site, "mine"));
        assert_eq!(place_of(&site).to_string(), "#/sites/view/s1");
        site.access.can_edit = true;
        assert!(belongs(&site, "mine") && !belongs(&site, "published"));
        assert_eq!(place_of(&site).to_string(), "#/file/s1");
        assert!(has_words(&site, "team h") && !has_words(&site, "shop"));
        assert_eq!(preview_of("s1", 4).to_string(), "#/sites/preview/s1/4");
    }
}
