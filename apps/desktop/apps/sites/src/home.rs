//! The sites a person has: which ones the side shows, the way to start one, the list, and the chosen one beside it.

use crate::{
    Sites, copy_link, cover, place,
    recent::{Owner, Sort},
    seen,
    start::{GAP, Grid, high},
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, FontWeight, KeyDownEvent, ObjectFit, Pixels,
    Role, SharedString, Size, Stateful, Window, div, prelude::*, px, size,
};
use gpui_component::{
    button::{Button, ButtonVariants},
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
    v_virtual_list,
};
use ows_api::sites::project_list::Project as Site;
use ows_ui::{
    Loaded, Named, Paints, Route, When, Words, Workspace, beside, lists,
    marks::app_mark,
    parts::{
        Waits, Worded, column, empty, failed, heading, holds, icon_button, large, main_head,
        measured, menu_choice, menu_danger, menu_item, menu_words, row, side, side_head, side_row,
        side_section, small_button, symbol, waiting_rows,
    },
    picture::picture,
    pieces::{finder, star},
    tip::Tip,
    workspace::open_in_browser,
};
use std::{ops::Range, rc::Rc};

const VIEWS: [(&str, &str); 3] = [
    ("all", "app-sites"),
    ("mine", "edit"),
    ("visible", "visibility"),
];
const STATES: [(&str, &str); 2] = [("published", "language"), ("draft", "draft")];
/// The space beside what the page holds.
pub const EDGE: f32 = 16.;
/// The heights of what stands under each other: only what is seen is drawn. `FOOT` is what a card says under its
/// picture.
const TITLE: f32 = 52.;
const SECTION: f32 = 40.;
const LINE: f32 = 44.;
const FOOT: f32 = 65.;
const STATE: f32 = 320.;
/// The columns of a line behind the name, and how little room leaves them out.
const COLUMN: f32 = 156.;
const NARROW: f32 = 600.;
/// Under which name the client keeps whether sites stand in lines.
pub const IN_LINES: &str = "sites in lines";
/// And whether the templates are not shown over them.
pub const NO_TEMPLATES: &str = "sites without templates";

/// What stands under each other on the first page.
enum Row {
    Start,
    Title,
    Space(f32),
    Cards(Range<usize>),
    Section(&'static str),
    Line(usize),
    /// What stands in the place of the sites where there are none.
    State,
}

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
            .waits(self.refusal.is_some(), cx)
            .when_some(self.refusal.clone(), |make, reason| make.tip(reason))
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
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
        let paint = cx.paint();
        let searches = !self.search.read(cx).value().trim().is_empty();
        let title = match searches {
            true => cx.text("sites.searchResults"),
            false => cx.text("sites.recent"),
        };
        let title = div()
            .min_w_0()
            .mr(px(20.))
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(FontWeight::BOLD)
            .child(ows_ui::cut::cut(title));
        let columns = self.in_lines && width >= NARROW;
        let owner = self.draw_owner(cx);
        let by = columns.then(|| {
            div()
                .flex_none()
                .w(px(COLUMN))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.on_surface_variant)
                .child(self.sort.text(cx))
        });
        let tools = row()
            .flex_none()
            .gap(px(4.))
            .child(self.draw_layout(cx))
            .child(self.draw_sort(cx))
            // Without the templates there is no line of theirs for it.
            .children(self.no_templates.then(|| self.draw_templates_menu(cx)));
        row()
            .w_full()
            .h(px(TITLE))
            .px(px(EDGE))
            .bg(paint.surface)
            .map(|line| match columns {
                true => line
                    .child(title.flex_1())
                    .child(div().flex_none().w(px(COLUMN)).child(owner)),
                false => line
                    .child(title)
                    .child(row().flex_1().justify_end().mr(px(16.)).child(owner)),
            })
            .children(by)
            .child(tools)
    }
    fn draw_owner(&self, cx: &mut Context<Self>) -> Div {
        let (this, owner) = (cx.entity(), self.owner);
        let button = holds(small_button("owner").ghost(), owner.text(cx))
            .ml(px(-10.))
            .pl(px(10.))
            .pr(px(8.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(cx.paint().on_surface_variant)
            .dropdown_menu(move |menu, _, cx| {
                Owner::ALL.into_iter().fold(menu, |menu, one| {
                    let this = this.clone();
                    let name = format!("owner {}", one.name());
                    let item = menu_choice(name, one.text(cx), one == owner);
                    menu.item(item.on_click(move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.owner = one;
                            cx.notify();
                        });
                    }))
                })
            });
        place("owner", button)
    }
    fn draw_sort(&self, cx: &mut Context<Self>) -> Div {
        let (this, sort) = (cx.entity(), self.sort);
        let button = tool("sort", "sort_by_alpha", cx.text("sites.sort"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                Sort::ALL.into_iter().fold(menu, |menu, one| {
                    let this = this.clone();
                    let name = format!("sort {}", one.name());
                    let item = menu_choice(name, one.text(cx), one == sort);
                    menu.item(item.on_click(move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.sort = one;
                            one.keep(cx);
                            cx.notify();
                        });
                    }))
                })
            });
        place("sort", button)
    }
    /// Whether sites stand as cards or in lines: the button names the other.
    fn draw_layout(&self, cx: &mut Context<Self>) -> Div {
        let (name, icon, text) = match self.in_lines {
            true => ("layout cards", "grid_view", "sites.layoutCards"),
            false => ("layout lines", "format_list_bulleted", "sites.layoutLines"),
        };
        let button = tool("layout", icon, cx.text(text)).on_click(cx.listener(|this, _, _, cx| {
            this.in_lines = !this.in_lines;
            Workspace::of(cx).store.choose(IN_LINES, &this.in_lines);
            cx.notify();
        }));
        place(name, button)
    }
    /// The way to take the templates off the page, and to get them back.
    pub(crate) fn draw_templates_menu(&self, cx: &mut Context<Self>) -> Div {
        let (this, hidden) = (cx.entity(), self.no_templates);
        let button = icon_button("templates", "more_vert", cx.text("sites.moreOptions"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                let item = match hidden {
                    true => menu_choice("show-templates", cx.text("sites.showTemplates"), false),
                    false => menu_words("hide-templates", cx.text("sites.hideTemplates")),
                };
                let this = this.clone();
                menu.item(item.on_click(move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        this.no_templates = !hidden;
                        this.whole_gallery = false;
                        Workspace::of(cx).store.choose(NO_TEMPLATES, &!hidden);
                        cx.notify();
                    });
                }))
            });
        place("templates", button)
    }
    /// The sites at the left of the one that is open.
    pub(crate) fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("sites.view.{}", self.view));
        let make = icon_button("make", "add", cx.text("sites.create"))
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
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
            None => cover::drawn(self.template_of(site), wide, (3., 3.)),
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
        self.files.get(&site.id)?.template.as_deref()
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
        side_row(view, open, cx)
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
        let starts = self.view == "all" && words.is_empty() && !self.no_templates;
        let mut sites = self.listed(cx);
        sites.retain(|site| self.is_of(site, self.owner));
        let grid = Grid::of(width);
        let rows = self.rows(&sites, starts, grid.cards, cx);
        let heights: Rc<Vec<Size<Pixels>>> = Rc::new(
            rows.iter()
                .map(|row| {
                    let height = match row {
                        // As high as it was drawn: what the gallery holds has lines of its own.
                        Row::Start if self.start_high > px(0.) => {
                            return size(px(0.), self.start_high);
                        }
                        Row::Start => grid.strip(),
                        Row::Title => TITLE,
                        Row::Space(space) => *space,
                        Row::Cards(_) => high(grid.card) + FOOT + GAP,
                        Row::Section(_) => SECTION,
                        Row::Line(_) => LINE,
                        Row::State => STATE,
                    };
                    size(px(0.), px(height))
                })
                .collect(),
        );
        let list = v_virtual_list(
            cx.entity(),
            "sites",
            heights,
            move |this, range, window, cx| {
                range
                    .map(|at| match &rows[at] {
                        Row::Start => {
                            let measured = measured(
                                |this: &mut Self, room, cx| {
                                    if (this.start_high - room.height).abs() > px(0.5) {
                                        this.start_high = room.height;
                                        cx.notify();
                                    }
                                },
                                cx,
                            );
                            let start = this.draw_start(width, window, cx).child(measured);
                            column().w_full().child(start).into_any_element()
                        }
                        Row::Title => this.draw_title(width, cx).into_any_element(),
                        Row::Space(_) => div().into_any_element(),
                        Row::Section(name) => div()
                            .h(px(SECTION))
                            .px(px(EDGE + 12.))
                            .text_size(px(13.))
                            .line_height(px(36.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.paint().on_surface_variant)
                            .child(cx.text(&format!("sites.section.{name}")))
                            .into_any_element(),
                        Row::Cards(shown) => {
                            let cards: Vec<_> = sites[shown.clone()]
                                .iter()
                                .map(|site| this.draw_card(site, grid.card, window, cx))
                                .collect();
                            row()
                                .w_full()
                                .items_start()
                                .px(px(EDGE))
                                .gap(px(GAP))
                                .children(cards)
                                .into_any_element()
                        }
                        Row::Line(at) => div()
                            .px(px(EDGE))
                            .child(this.draw_line(&sites[*at], width, cx))
                            .into_any_element(),
                        Row::State => {
                            let state = this.state(&sites, cx);
                            column().h(px(STATE)).children(state).into_any_element()
                        }
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.scroll)
        .pb(px(24.));
        div()
            .id("sites")
            .size_full()
            .child(list)
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "down" => window.focus_next(cx),
                    "up" => window.focus_prev(cx),
                    _ => return,
                }
                cx.stop_propagation();
            })
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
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
                    .worded(cx.text("sites.clearSearch"))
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

    fn rows(&self, sites: &[Site], starts: bool, many: usize, cx: &App) -> Vec<Row> {
        let mut rows = vec![];
        if starts {
            rows.push(Row::Start);
        }
        rows.push(Row::Title);
        if sites.is_empty() {
            rows.push(Row::State);
        } else if self.in_lines {
            rows.push(Row::Space(6.));
            let mut section = None;
            for (at, site) in sites.iter().enumerate() {
                // By their names they stand under no day.
                let own = (self.sort != Sort::Title).then(|| self.section_of(site, cx));
                if own != section {
                    rows.extend(own.map(Row::Section));
                    section = own;
                }
                rows.push(Row::Line(at));
            }
        } else {
            rows.push(Row::Space(8.));
            let shown = |at: usize| Row::Cards(at..(at + many).min(sites.len()));
            rows.extend((0..sites.len()).step_by(many).map(shown));
        }
        rows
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
        let paint = cx.paint();
        let chosen = self.is_chosen(site, cx);
        let version = site.updated_at.unwrap_or_default() as i64;
        let sheet = match picture(&cover_of(&site.id, version), window, cx) {
            Some(picture) => div().size_full().child(
                picture
                    .w(px(width - 2.))
                    .h(px(high(width) - 2.))
                    .rounded_t(px(7.))
                    .object_fit(ObjectFit::Fill),
            ),
            None => cover::drawn(self.template_of(site), width - 2., (7., 0.)),
        };
        let card = column()
            .id(SharedString::from(site.id.clone()))
            .flex_none()
            .w(px(width))
            .h(px(high(width) + FOOT))
            .rounded(px(8.))
            .border_1()
            .border_color(if chosen {
                paint.primary
            } else {
                paint.card_outline
            })
            .map(|card| {
                if chosen {
                    card.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                } else {
                    card.bg(paint.card)
                        .hover(|card| card.border_color(paint.primary))
                }
            })
            .focus_visible(|card| card.border_color(paint.focus_ring))
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(high(width) - 1.))
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(paint.divider_soft)
                    .child(sheet.rounded_t(px(7.))),
            )
            .child(
                column()
                    .relative()
                    .flex_1()
                    .pl(px(12.))
                    .pr(px(8.))
                    .pt(px(12.))
                    .child(self.draw_name(site, cx))
                    .child(
                        row()
                            .h(px(24.))
                            .pt(px(2.))
                            .pr(px(32.))
                            .gap(px(6.))
                            .child(app_mark("sites", 20., cx))
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .line_height(px(20.))
                                    .text_color(paint.on_surface_variant)
                                    .child(ows_ui::cut::cut(self.happened(site, cx))),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .bottom(px(8.))
                            .child(self.draw_more(site, cx)),
                    ),
            );
        self.active(card, site, cx)
    }

    /// The name. Under the pointer it says whether the site is out and where, which stands in its details as well.
    fn draw_name(&self, site: &Site, cx: &App) -> Stateful<Div> {
        let state = match site.published {
            Some(_) => cx.text("sites.published"),
            None => cx.text("sites.draft"),
        };
        let address = match &site.address {
            Some(address) => format!("/s/{address}").into(),
            None => cx.text("sites.noAddress"),
        };
        let says = SharedString::from(format!("{state} \u{b7} {address}"));
        div()
            .id("name")
            .min_w_0()
            .line_height(px(18.))
            .font_weight(ows_ui::MEDIUM)
            .child(ows_ui::cut::cut(site.name.clone()))
            .tip(says)
    }

    fn draw_line(&self, site: &Site, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let chosen = self.is_chosen(site, cx);
        let owner = match self.files.get(&site.id) {
            Some(file) if file.mine => cx.text("sites.me"),
            Some(file) => file.owner.clone().into(),
            None => SharedString::default(),
        };
        let column_of = |text: SharedString| {
            div()
                .flex_none()
                .w(px(COLUMN))
                .pr(px(8.))
                .text_color(paint.on_surface_variant)
                .child(ows_ui::cut::cut(text))
        };
        let owner = (width >= NARROW).then(|| column_of(owner));
        let line = row()
            .id(SharedString::from(site.id.clone()))
            .h(px(LINE))
            .w_full()
            .pl(px(12.))
            .rounded(px(6.))
            .when(!chosen, |line| {
                line.hover(|line| line.bg(paint.state_hover))
            })
            .when(chosen, |line| {
                line.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .focus_visible(|line| line.bg(paint.state_hover))
            .child(app_mark("sites", 20., cx))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .pl(px(14.))
                    .pr(px(8.))
                    .child(self.draw_name(site, cx)),
            )
            .children(owner)
            .child(column_of(self.when(site, cx)))
            .child(
                row()
                    .flex_none()
                    .w(px(64.))
                    .pr(px(8.))
                    .justify_end()
                    .child(self.draw_more(site, cx)),
            );
        self.active(line, site, cx)
    }
}

/// A button of the line over the sites, in the page's larger size.
fn tool(id: &'static str, icon: &str, label: SharedString) -> Button {
    icon_button(id, icon, label)
        .size(px(32.))
        .icon(large(icon).min_size(px(24.)))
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
