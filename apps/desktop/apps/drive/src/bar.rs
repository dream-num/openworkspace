//! What stands over the files: where one is, the filters or what can be done with the chosen files, and the heads of
//! the columns.

use crate::{
    Drive, GRID,
    advanced::location_text,
    files::{Dragged, HEADS},
    go,
    listing::{By, Sort},
    menus,
    place::Place,
    query::{DAYS, LOCATIONS, Query, days_named, days_of},
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, Pixels, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
};
use ows_ui::{
    Named, Paints, Sides, When, Words, Workspace,
    parts::{
        Worded, banner, column, glyph, heading, icon_button, main_head, menu_choice, menu_item,
        quiet, row, small_button, symbol, tonal,
    },
    pieces::{segment, segments},
    share::{Size, split},
    tip::Tip,
};

/// A list with less room than this has the action of its head on a line of its own.
const NARROW: Pixels = px(600.);
/// What the name of a place keeps of the head before the field beside it.
const NAMED: Pixels = px(140.);
/// The types the filter offers: those that are made here, and those that are uploaded. Texts: `drive.kind.<type>`.
pub const TYPES: [&str; 14] = [
    "folder", "doc", "smartdoc", "sheet", "slide", "base", "board", "pdf", "form", "site", "image",
    "video", "audio", "archive",
];
/// The apps a file can have been sent in. Texts: `drive.source.<app>`.
pub const SOURCES: [&str; 6] = ["chat", "mail", "copilot", "meet", "calendar", "projects"];

/// A value a filter can have, as its menu offers it. Most have no icon, as on the page: the tick stands in its place.
struct Filter {
    value: String,
    text: SharedString,
    icon: &'static str,
}
impl Filter {
    fn new(value: impl Into<String>, text: impl Into<SharedString>, icon: &'static str) -> Self {
        Self {
            value: value.into(),
            text: text.into(),
            icon,
        }
    }
}

/// A filter: a pill that fills while it holds, like [`ows_ui::pieces::filter`]. It is a button, since most open a menu.
pub fn pill(id: &'static str, on: bool, cx: &App) -> Button {
    let paint = cx.paint();
    small_button(id).rounded(px(14.)).px(px(12.)).map(|pill| {
        if on {
            pill.bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .border_color(paint.primary_container)
        } else {
            pill.border_color(paint.soft_line())
        }
    })
}

impl Drive {
    /// The filters that hold: a search's own, or the chips over a place.
    pub fn filters(&self) -> &Query {
        match &self.place {
            Place::Search(query) => query,
            _ => &self.filter,
        }
    }
    /// Changes the filters. A search with other filters is another place, with an address of its own.
    pub fn refine(
        &mut self,
        change: impl FnOnce(&mut Query),
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let mut query = self.filters().clone();
        change(&mut query);
        if matches!(self.place, Place::Search(_)) {
            go(&Place::Search(query), window, cx);
        } else {
            self.filter = query;
            self.arrange(cx);
        }
    }

    pub fn draw_head(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let lists = self.place.lists_files() && self.asking.is_none();
        // Where the list is narrow the button stands under its name, as on the page.
        let narrow = self.width > px(0.) && self.width < NARROW;
        let (under, beside): (Vec<_>, Vec<_>) =
            self.draw_new_drive(cx).into_iter().partition(|_| narrow);
        let head = main_head(cx)
            .child(
                div().flex_1().min_w(NAMED).child(
                    row()
                        .gap(px(2.))
                        .children(self.draw_path(cx))
                        .children(beside.into_iter().map(|button| button.ms(px(8.)))),
                ),
            )
            .child(div().w(px(260.)).min_w(px(120.)).child(self.finder.clone()))
            .when(lists, |head| head.child(self.draw_layouts(cx).flex_none()));
        let tools = if !lists {
            None
        } else if self.choice.count() > 0 {
            Some(self.draw_chosen(window, cx))
        } else if let Some(naming) = &self.drive_name {
            Some(naming.draw(cx).child(self.draw_order(self.sort(), cx)))
        } else {
            Some(self.draw_filters(cx))
        };
        column()
            .flex_none()
            .child(head)
            .children(
                under
                    .into_iter()
                    .map(|button| row().px(px(16.)).pt(px(8.)).child(button)),
            )
            .children(self.draw_notes(cx))
            .children(self.overview.clone())
            .children(tools.map(|tools| {
                tools
                    .flex_none()
                    .min_h(px(44.))
                    .py(px(6.))
                    .px(px(16.))
                    .gap(px(8.))
                    .relative()
            }))
            .when(
                lists && !self.grid && !self.listing.is_empty() && !self.rows.has_heads(),
                |head| head.child(self.draw_columns(cx)),
            )
    }

    /// Makes another shared drive, beside the name of their list.
    fn draw_new_drive(&self, cx: &mut Context<Self>) -> Option<Div> {
        let offered = self.place == Place::Drives && Self::makes_drives(cx) && self.allows_drives();
        offered.then(|| {
            let button = tonal(small_button("create-drive"), cx)
                .icon(glyph("add"))
                .worded(cx.text("drive.newProject"))
                .on_click(cx.listener(|this, _, window, cx| this.new_drive(window, cx)));
            div().flex_none().child(button.named("create-drive"))
        })
    }

    /// Whether files stand as cards or in lines. The one that is not shown is what a click changes to.
    fn draw_layouts(&self, cx: &mut Context<Self>) -> Div {
        let layouts = [
            ("grid_view", "drive.gridLayout", true),
            ("format_list_bulleted", "drive.listLayout", false),
        ];
        segments(cx).children(layouts.map(|(icon, text, grid)| {
            let (text, shown) = (cx.text(text), self.grid == grid);
            segment(icon, "", shown, cx)
                .gap_0()
                .px(px(6.))
                .aria_label(text.clone())
                .child(symbol(icon).size(px(18.)))
                .tip(text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.grid != grid {
                        this.grid = grid;
                        Workspace::of(cx).store.choose(GRID, &grid);
                        this.lay_out();
                        cx.notify();
                    }
                }))
                .named(if shown { "layout-shown" } else { "layout" })
        }))
    }

    /// The way from the top to the folder that is open. Each step leads there, and takes files dragged onto it.
    /// What a place is called.
    pub fn title_of(&self, place: &Place, cx: &App) -> SharedString {
        match place {
            Place::Folder(id) => {
                let folder = self.get(id);
                folder.map_or_else(SharedString::default, |folder| folder.name.clone().into())
            }
            Place::Search(_) => cx.text("drive.searchResults"),
            Place::Drives => cx.text("drive.page.projects"),
            place => cx.text(&format!("drive.page.{}", place.name())),
        }
    }

    fn draw_path(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Place::Folder(id) = &self.place else {
            let title = self.title_of(&self.place, cx);
            return vec![heading(title).into_any_element()];
        };
        let (Some(files), Some(folder)) = (self.files(), self.get(id)) else {
            return vec![];
        };
        let mut over: Vec<_> = files.path(folder).collect();
        over.reverse();
        let top = over.first().copied().unwrap_or(folder);
        let root = if top.is_drive() {
            Place::Drives
        } else if top.is_shared() || !top.owner.me {
            Place::Shared
        } else {
            Place::Mine
        };
        let root_text = match root {
            Place::Drives => "drive.page.projects",
            Place::Shared => "drive.page.shared",
            _ => "drive.page.files",
        };
        // The first word stands on the line that the list begins on.
        let first = div()
            .ms(px(-6.))
            .child(self.draw_step(root, cx.text(root_text), cx));
        let mut out = vec![first.into_any_element()];
        for folder in over {
            out.push(self.draw_step(
                Place::Folder(folder.id.clone()),
                folder.name.clone().into(),
                cx,
            ));
        }
        out.push(heading(folder.name.clone()).into_any_element());
        out
    }

    fn draw_step(&self, place: Place, text: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let folder = match &place {
            Place::Folder(id) => Some(Some(id.clone())),
            Place::Mine => Some(None),
            _ => None,
        };
        let ground = paint.primary_container;
        let name = match &place {
            Place::Folder(_) => format!("step {text}"),
            place => format!("step {}", place.name()),
        };
        row()
            .flex_none()
            .max_w(px(220.))
            .child(
                div()
                    .id(SharedString::from(name.clone()))
                    .role(gpui::Role::Link)
                    .aria_label(text.clone())
                    .relative()
                    .px(px(6.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .truncate()
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .text_color(paint.on_surface_variant)
                    .hover(|step| step.bg(paint.state_hover))
                    .child(ows_ui::cut::cut(text))
                    .on_click(cx.listener(move |_, _, window, cx| go(&place, window, cx)))
                    .when_some(folder, |step, folder| {
                        step.drag_over::<Dragged>(move |step, _, _, _| step.bg(ground))
                            .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                                this.move_to(dragged.files.clone(), folder.clone(), window, cx);
                            }))
                    })
                    .named(name),
            )
            .child(
                symbol("chevron_right")
                    .size(px(16.))
                    .text_color(paint.on_surface_variant),
            )
            .into_any_element()
    }

    /// What there is to say about all of the place.
    fn draw_notes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut notes = vec![];
        notes.extend(self.draw_holding(cx));
        notes.extend(self.draw_scarce(cx));
        if self.place == Place::Storage {
            notes.extend(self.draw_usage(cx));
        }
        if let Some(error) = &self.problem {
            notes.push(banner("error", cx.problem(error), cx).into_any_element());
        }
        if self.place == Place::Trash && !self.listing.is_empty() {
            let deletable = self
                .listing
                .files()
                .any(|file| file.capabilities.can_delete);
            notes.push(
                row()
                    .flex_none()
                    .justify_between()
                    .px(px(16.))
                    .py(px(6.))
                    .bg(cx.paint().surface_container)
                    .child(quiet(cx.text("drive.itemsStayInTheTrashUntil"), cx))
                    .children(deletable.then(|| {
                        small_button("empty-trash")
                            .ghost()
                            .worded(cx.text("drive.emptyTrash"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let files = this.listing.files().cloned().collect();
                                this.ask_to_delete(files, window, cx);
                            }))
                            .named("empty-trash")
                    }))
                    .into_any_element(),
            );
        }
        notes
    }

    fn draw_filters(&self, cx: &mut Context<Self>) -> Div {
        let query = self.filters();
        let searching = matches!(self.place, Place::Search(_));
        let mut chips = vec![];
        if searching {
            chips.push(self.draw_title_only(query, cx));
        }
        let offered = TYPES
            .iter()
            .map(|kind| {
                Filter::new(
                    *kind,
                    cx.text(&format!("drive.kind.{kind}")),
                    ows_ui::kind::look(kind, cx).0,
                )
            })
            .collect();
        chips.push(self.menu_chip(
            "filter-type",
            "drive.type",
            query.kind.as_deref(),
            offered,
            |query, kind| query.kind = kind,
            cx,
        ));
        if searching {
            chips.push(self.draw_people(query, cx));
        }
        chips.push(self.draw_days(query, cx));
        if searching {
            let offered = LOCATIONS
                .iter()
                .map(|place| {
                    let icon = match *place {
                        "my-files" => "folder_open",
                        "shared-with-me" => "group",
                        _ => "folder_special",
                    };
                    Filter::new(*place, cx.text(location_text(place)), icon)
                })
                .collect();
            chips.push(self.menu_chip(
                "filter-location",
                "drive.search.location",
                query.location.as_deref(),
                offered,
                |query, place| query.location = place,
                cx,
            ));
        }
        if !self.labels.is_empty() || query.label.is_some() {
            let offered = self
                .labels
                .iter()
                .map(|label| Filter::new(&*label.id, label.name.clone(), ""))
                .collect();
            chips.push(self.menu_chip(
                "filter-label",
                "drive.labels.filter",
                query.label.as_deref(),
                offered,
                |query, label| query.label = label,
                cx,
            ));
        }
        if searching {
            let offered = SOURCES
                .iter()
                .map(|source| {
                    let text = cx.text(&format!("drive.source.{source}"));
                    Filter::new(*source, text, ows_ui::pieces::app_shape(source))
                })
                .collect();
            chips.push(self.menu_chip(
                "filter-source",
                "drive.search.source",
                query.source.as_deref(),
                offered,
                |query, source| query.source = source,
                cx,
            ));
        }
        let sort = self.sort();
        row()
            .child(row().flex_wrap().gap(px(8.)).children(chips))
            .children(query.has_filters().then(|| {
                small_button("clear-filters")
                    .ghost()
                    .worded(cx.text("drive.clearFilters"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.refine(
                            |query| {
                                *query = Query {
                                    words: std::mem::take(&mut query.words),
                                    title: std::mem::take(&mut query.title),
                                    ..Default::default()
                                };
                            },
                            window,
                            cx,
                        );
                    }))
                    .named("clear-filters")
            }))
            .child(div().flex_1())
            .child(self.draw_order(sort, cx))
    }

    /// Words of a name alone, or of what is in a file as well.
    fn draw_title_only(&self, query: &Query, cx: &mut Context<Self>) -> AnyElement {
        let on = query.words.is_empty() && !query.title.is_empty();
        pill("title-only", on, cx)
            .label(cx.text("drive.search.titleOnly"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.refine(
                    |query| {
                        if query.words.is_empty() {
                            query.words = std::mem::take(&mut query.title);
                        } else {
                            let words = std::mem::take(&mut query.words);
                            query.title.extend(words);
                        }
                    },
                    window,
                    cx,
                );
            }))
            .named("title-only")
            .into_any_element()
    }

    fn draw_people(&self, query: &Query, cx: &mut Context<Self>) -> AnyElement {
        let owners = self.files().map(|files| files.owners()).unwrap_or_default();
        let mut offered = vec![
            Filter::new("me", cx.text("drive.search.ownedByMe"), ""),
            Filter::new("-me", cx.text("drive.search.notOwnedByMe"), ""),
        ];
        offered.extend(
            owners
                .into_iter()
                .map(|owner| Filter::new(&*owner.id, owner.name.clone(), "")),
        );
        let not = if query.not_owner { "-" } else { "" };
        let holds = query.owner.as_ref().map(|owner| format!("{not}{owner}"));
        self.menu_chip(
            "filter-people",
            "drive.search.people",
            holds.as_deref(),
            offered,
            |query, owner| {
                query.not_owner = owner.as_ref().is_some_and(|owner| owner.starts_with('-'));
                query.owner = owner.map(|owner| owner.trim_start_matches('-').to_owned());
            },
            cx,
        )
    }

    fn draw_days(&self, query: &Query, cx: &mut Context<Self>) -> AnyElement {
        let today = cx.clock().now().date();
        let year = i64::from(today.year());
        let text = |name: &str| match name {
            "year" => cx.text_with("drive.days.year", &[("year", year.to_string().into())]),
            "lastYear" => cx.text_with(
                "drive.days.lastYear",
                &[("year", (year - 1).to_string().into())],
            ),
            "custom" => cx.text("drive.search.date.custom"),
            name => cx.text(&format!("drive.days.{name}")),
        };
        let mut offered: Vec<_> = DAYS
            .iter()
            .map(|name| Filter::new(*name, text(name), ""))
            .collect();
        offered.push(Filter::new("custom", text("custom"), ""));
        let holds = days_named(query, &DAYS, today);
        // Days of their own are said as they are.
        let say = |day: jiff::civil::Date| cx.clock().date_of(day);
        let shown = match (holds, query.after, query.before) {
            (Some("custom"), after, before) => {
                let through = before.and_then(|day| day.yesterday().ok());
                Some(match (after, through) {
                    (Some(after), Some(through)) => cx.text_with(
                        "drive.search.between",
                        &[
                            ("after", say(after).into()),
                            ("before", say(through).into()),
                        ],
                    ),
                    (Some(after), None) => {
                        cx.text_with("drive.search.afterDay", &[("day", say(after).into())])
                    }
                    (None, Some(through)) => {
                        cx.text_with("drive.search.beforeDay", &[("day", say(through).into())])
                    }
                    (None, None) => text("custom"),
                })
            }
            _ => None,
        };
        self.chip_menu(
            "filter-days",
            shown.unwrap_or_else(|| holds.map_or(cx.text("drive.modified"), text)),
            holds,
            offered,
            move |this, name, window, cx| match name.as_deref() {
                Some("custom") => this.choose_days(window, cx),
                name => {
                    let days = name.map_or((None, None), |name| days_of(name, today));
                    this.refine(|query| (query.after, query.before) = days, window, cx);
                }
            },
            cx,
        )
    }

    /// A chip whose menu sets a filter, or clears it again.
    fn menu_chip(
        &self,
        id: &'static str,
        text: &str,
        holds: Option<&str>,
        offered: Vec<Filter>,
        set: impl Fn(&mut Query, Option<String>) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said = offered
            .iter()
            .find(|filter| Some(filter.value.as_str()) == holds)
            .map(|filter| filter.text.clone());
        let text = match (said, holds) {
            (Some(said), _) => said,
            // From an address: it holds, though it is not among those that are offered.
            (None, Some(value)) => SharedString::from(value.to_owned()),
            (None, None) => cx.text(text),
        };
        let set = move |this: &mut Self,
                        value: Option<String>,
                        window: &mut gpui::Window,
                        cx: &mut Context<Self>| {
            this.refine(|query| set(query, value), window, cx);
        };
        self.chip_menu(id, text, holds, offered, set, cx)
    }

    fn chip_menu(
        &self,
        id: &'static str,
        text: SharedString,
        holds: Option<&str>,
        offered: Vec<Filter>,
        choose: impl Fn(&mut Self, Option<String>, &mut gpui::Window, &mut Context<Self>)
        + Clone
        + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (view, holds) = (cx.entity(), holds.map(str::to_owned));
        let chip = pill(id, holds.is_some(), cx)
            .label(text)
            .dropdown_caret(true);
        div()
            .relative()
            .child(chip.dropdown_menu(move |menu, _, _| {
                offered
                    .iter()
                    .fold(menu.max_h(px(420.)).scrollable(true), |menu, filter| {
                        let (view, choose) = (view.clone(), choose.clone());
                        let on = holds.as_ref() == Some(&filter.value);
                        // The one that holds is taken off again, but the days of one's own are changed.
                        let value = (!on || filter.value == "custom").then(|| filter.value.clone());
                        menu.item(
                            menu_item(
                                format!("choose {}", filter.value),
                                if on { "check" } else { filter.icon },
                                filter.text.clone(),
                            )
                            .on_click(move |_, window, cx| {
                                let value = value.clone();
                                view.update(cx, |this, cx| choose(this, value, window, cx));
                            }),
                        )
                    })
            }))
            .named(id)
            .into_any_element()
    }

    fn draw_order(&self, sort: Sort, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let offered: Vec<(By, SharedString)> = Sort::offered(&self.place)
            .iter()
            .map(|by| (*by, cx.text(&format!("drive.column.{}", by.name()))))
            .collect();
        row()
            .child(
                div()
                    .relative()
                    .child(
                        small_button("sort")
                            .ghost()
                            .worded(cx.text(&format!("drive.column.{}", sort.by.name())))
                            .dropdown_caret(true)
                            .dropdown_menu(move |menu, _, _| {
                                offered.iter().fold(menu, |menu, (by, text)| {
                                    let (view, by) = (view.clone(), *by);
                                    let item = menu_choice(by.name(), text.clone(), by == sort.by);
                                    menu.item(item.on_click(move |_, _, cx| {
                                        view.update(cx, |this, cx| {
                                            this.sort_by(Sort::new(by), cx);
                                        });
                                    }))
                                })
                            }),
                    )
                    .named("sort"),
            )
            .child(
                icon_button(
                    "reverse",
                    if sort.falls {
                        "arrow_downward"
                    } else {
                        "arrow_upward"
                    },
                    cx.text("drive.reverseSortDirection"),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let falls = !sort.falls;
                    this.sort_by(Sort { falls, ..sort }, cx);
                }))
                .named("reverse"),
            )
    }

    fn sort_by(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.sorts.insert(self.place.name(), sort);
        self.arrange(cx);
    }

    /// What can be done with the chosen files.
    fn draw_chosen(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let chosen = self.chosen();
        let view = cx.entity();
        let count = [("count", chosen.len().into())];
        // The chosen files are what is tinted: over them this is a line of tools like the filters. The cross stands where
        // the files begin.
        let mut tools = row()
            .flex_1()
            .h(px(32.))
            .mx(px(-6.))
            .child(
                icon_button("clear-chosen", "close", cx.text("drive.clearSelection"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice.clear();
                        cx.notify();
                    }))
                    .named("clear-chosen"),
            )
            .child(
                div()
                    .ps(px(2.))
                    .pe(px(12.))
                    .text_size(px(13.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text_with("drive.selected", &count)),
            );
        // Who has a shared drive are its members.
        let trashed = self.place == Place::Trash;
        let shared = match &chosen[..] {
            [file] if !trashed && file.trashed_at.is_none() && !file.is_drive() => {
                Some(Self::shared(file))
            }
            _ => None,
        };
        tools = tools.children(shared.map(|file| {
            let split = split(file, Size::Compact, None, window, cx);
            div().flex_none().me(px(6.)).child(split)
        }));
        for action in menus::toolbar(self, &chosen, cx) {
            let act = action.act.clone();
            let view = view.clone();
            tools = tools.child(
                icon_button(action.name, action.icon, action.text.clone())
                    .disabled(!action.allowed)
                    .on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| act(this, window, cx));
                    })
                    .named(format!("do {}", action.name)),
            );
        }
        let menu_view = view.clone();
        row().child(
            tools.child(
                div()
                    .relative()
                    .child(
                        icon_button("chosen-more", "more_vert", cx.text("drive.moreActions"))
                            .dropdown_menu(move |menu, window, cx| {
                                menus::on_chosen(menu, &menu_view, window, cx)
                            }),
                    )
                    .named("chosen-more"),
            ),
        )
    }

    pub(crate) fn draw_columns(&self, cx: &mut Context<Self>) -> Div {
        let sort = self.sort();
        let paint = cx.paint();
        let offered = Sort::offered(&self.place);
        let head = |column: &'static str, cx: &mut Context<Self>| {
            let by = offered.iter().find(|by| by.name() == column).copied();
            let holds = by == Some(sort.by);
            row()
                .id(SharedString::from(format!("column {column}")))
                .relative()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(if holds {
                    paint.on_surface
                } else {
                    paint.on_surface_variant
                })
                .says(cx.text(&format!("drive.column.{column}")))
                .children(holds.then(|| {
                    symbol(if sort.falls {
                        "arrow_downward"
                    } else {
                        "arrow_upward"
                    })
                    .size(px(14.))
                }))
                .when_some(by, |head, by| {
                    head.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let falls = if holds { !sort.falls } else { by.falls() };
                            this.sort_by(Sort { by, falls }, cx);
                        }))
                })
                .named(format!("column {column}"))
        };
        let mut heads = row()
            .flex_none()
            .h(px(32.))
            .gap(px(12.))
            .ps(px(HEADS.0))
            .pe(px(HEADS.1 + self.quick()))
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(div().flex_1().child(head("name", cx)));
        heads = heads.relative().group("heads").child(self.all_box(cx));
        for (column, width) in self.columns() {
            heads = heads.child(div().w(px(*width)).flex_none().child(head(column, cx)));
        }
        heads
    }
}
