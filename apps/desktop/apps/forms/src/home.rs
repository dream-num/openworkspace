//! The forms a person has: which ones the side shows, the way to start one, and the list.

use crate::{
    Forms,
    cover::{self, Cover},
    place, place_of,
    start::color,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, KeyDownEvent, ObjectFit, Pixels, Role,
    SharedString, Size, Stateful, Window, div, prelude::*, px, size,
};
use gpui_component::{
    button::ButtonVariants,
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
    v_virtual_list,
};
use ows_api::forms::form_list::Form;
use ows_ui::{
    Loaded, Named, Paints, Route, Sides, When, Words, Workspace,
    cards::{Tone, state},
    lists,
    look::over,
    parts::{
        Worded, chip, column, count, empty, failed, heading, icon_button, lifted, main_head,
        measured, menu_danger, menu_item, quiet, row, side, side_head, side_row, side_section,
        small_button, symbol, waiting_rows,
    },
    picture::picture,
    pieces::{finder, segment, segments, soft_tile},
    start::{GAP, Grid, high},
    tip::Tip,
    workspace::open_in_browser,
};
use std::{ops::Range, rc::Rc};

/// The views of the side, by what the person may do and by how far the form is.
const ROLES: [(&str, &str); 4] = [
    ("all", "app-forms"),
    ("editor", "edit"),
    ("reader", "insert_chart"),
    ("respondent", "assignment"),
];
const STATES: [(&str, &str); 3] = [
    ("draft", "draft"),
    ("published", "send"),
    ("closed", "lock"),
];
/// The space beside what the page holds.
pub const EDGE: f32 = 16.;
/// The height of a line, and of what a card says under its picture: only those that are seen are drawn.
const LINE: f32 = 60.;
const FOOT: f32 = 68.;
const TITLE: f32 = 40.;
/// Under which name the client keeps whether forms stand in lines.
pub const IN_LINES: &str = "forms in lines";

/// What stands under each other on the first page.
enum Row {
    Start,
    Title,
    Cards(Range<usize>),
    Line(usize),
}

fn belongs(form: &Form, view: &str) -> bool {
    match view {
        "all" => true,
        "draft" | "published" | "closed" => form.status == view,
        role => form.role == role,
    }
}
fn has_words(form: &Form, words: &str) -> bool {
    let about = form.description.as_deref().unwrap_or_default();
    form.title.to_lowercase().contains(words) || about.to_lowercase().contains(words)
}

impl Forms {
    pub(crate) fn listed(&self, cx: &App) -> Vec<Form> {
        let words = self.search.read(cx).value().trim().to_lowercase();
        let forms = self.forms.ready().into_iter().flatten();
        forms
            .filter(|form| belongs(form, self.view) && has_words(form, &words))
            .cloned()
            .collect()
    }

    pub(crate) fn draw_home(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("forms.view.{}", self.view));
        let make = small_button("make")
            .primary()
            .icon(symbol("add").size(px(16.)))
            .worded(cx.text("forms.create"))
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
            .named("make");
        let head = main_head(cx)
            .child(div().flex_1().min_w_0().child(heading(title)))
            .child(place("search", finder(&self.search, cx)))
            .child(self.draw_layouts(cx))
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

    /// The forms at the left of the one that is open.
    pub(crate) fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("forms.view.{}", self.view));
        let make = icon_button("make", "add", cx.text("forms.create"))
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
            .named("make");
        let head = self.lists.head(|this| &mut this.lists, title, make, cx);
        let forms = self.listed(cx);
        let list = if let Some(state) = self.state(&forms, cx) {
            div().flex_1().min_h_0().child(state)
        } else {
            let line = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
                this.draw_short(&forms[at], cx)
            };
            self.lists.lines(self.listed(cx).len(), line, cx)
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(lists::search(&self.search, cx))
            .child(list)
            .into_any_element()
    }
    fn draw_short(&self, form: &Form, cx: &mut Context<Self>) -> AnyElement {
        let status = cx.text(&format!("forms.status.{}", form.status));
        let lead = format!("{status} \u{b7} {}", self.about(form, cx));
        let id = SharedString::from(form.id.clone());
        // Its name: `active` gives it.
        let item = lists::item(id, self.is_open(form), cx)
            .child(soft_tile("app-forms", accent_of(form, cx), 32., cx))
            .child(lists::words(form.title.clone(), lead, cx));
        self.active(item, form, cx)
    }
    pub(crate) fn is_open(&self, form: &Form) -> bool {
        let open = self.open.as_deref();
        open.is_some() && (open == Some(&form.id) || open == form.public_token.as_deref())
    }

    /// Whether forms stand as cards or in lines.
    fn draw_layouts(&self, cx: &mut Context<Self>) -> Div {
        let layouts = [
            ("cards", "grid_view", "forms.layoutCards", false),
            ("lines", "format_list_bulleted", "forms.layoutLines", true),
        ];
        segments(cx).children(layouts.map(|(name, icon, text, in_lines)| {
            let text = cx.text(text);
            segment(name, "", self.in_lines == in_lines, cx)
                .gap_0()
                .px(px(6.))
                .aria_label(text.clone())
                .child(symbol(icon).size(px(18.)))
                .tip(text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.in_lines = in_lines;
                    Workspace::of(cx).store.choose(IN_LINES, &in_lines);
                    cx.notify();
                }))
                .named(format!("layout {name}"))
        }))
    }

    pub(crate) fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        side(cx)
            .child(side_head(cx.text("forms.name"), div()))
            .children(ROLES.map(|view| self.draw_view(view, cx)))
            .child(side_section(cx.text("forms.states")))
            .children(STATES.map(|view| self.draw_view(view, cx)))
    }

    fn draw_view(&self, (view, icon): (&'static str, &str), cx: &mut Context<Self>) -> AnyElement {
        let open = self.view == view;
        let forms = self.forms.ready().into_iter().flatten();
        // What waits to be filled in is worth a number; the rest is only where it is.
        let waits = match view {
            "respondent" => forms
                .filter(|form| belongs(form, view) && form.status == "published")
                .count(),
            _ => 0,
        };
        // The open one is filled where its icon has a filled form.
        let icon = match icon {
            "assignment" | "draft" | "send" | "lock" if open => symbol(&format!("{icon}-fill")),
            icon => symbol(icon),
        };
        side_row(view, cx.text(&format!("forms.view.{view}")), open, cx)
            .child(icon.size(px(18.)))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(ows_ui::cut::cut(cx.text(&format!("forms.view.{view}")))),
            )
            .children(count(waits, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view = view;
                this.lists.chose();
                cx.notify();
            }))
            .named(format!("view {view}"))
            .into_any_element()
    }

    fn draw_page(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let searches = !self.search.read(cx).value().trim().is_empty();
        let starts = self.view == "all" && !searches;
        let forms = self.listed(cx);
        if let Some(state) = self.state(&forms, cx) {
            let start = starts.then(|| self.draw_start(width, cx));
            return column()
                .size_full()
                .children(start.map(|start| div().flex_none().px(px(EDGE)).child(start)))
                .child(div().flex_1().min_h_0().child(state))
                .into_any_element();
        }
        let grid = Grid::of(width);
        let rows = self.rows(forms.len(), starts, grid.cards);
        let start = self.start_height(width, cx);
        let heights: Rc<Vec<Size<Pixels>>> = Rc::new(
            rows.iter()
                .map(|row| {
                    let height = match row {
                        Row::Start => start,
                        Row::Title => TITLE,
                        Row::Cards(_) => high(grid.card) + FOOT + GAP,
                        Row::Line(_) => LINE,
                    };
                    size(px(0.), px(height))
                })
                .collect(),
        );
        let list = v_virtual_list(
            cx.entity(),
            "forms",
            heights,
            move |this, range, window, cx| {
                range
                    .map(|at| match &rows[at] {
                        Row::Start => this.draw_start(width, cx).into_any_element(),
                        Row::Title => row()
                            .w_full()
                            .h(px(TITLE))
                            .font_weight(FontWeight::BOLD)
                            .says(cx.text("forms.recent"))
                            .into_any_element(),
                        Row::Cards(shown) => {
                            let cards: Vec<_> = forms[shown.clone()]
                                .iter()
                                .map(|form| this.draw_card(form, grid.card, window, cx))
                                .collect();
                            row()
                                .w_full()
                                .items_start()
                                .gap(px(GAP))
                                .children(cards)
                                .into_any_element()
                        }
                        Row::Line(at) => {
                            let ends = (*at == 0, at + 1 == forms.len());
                            this.draw_line(&forms[*at], ends, cx)
                        }
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.scroll)
        .px(px(EDGE))
        .pt(px(if starts { 0. } else { 16. }))
        .pb(px(24.));
        div()
            .id("forms")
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

    /// What stands in the place of the forms where there are none.
    fn state(&self, forms: &[Form], cx: &mut Context<Self>) -> Option<AnyElement> {
        let searches = !self.search.read(cx).value().trim().is_empty();
        match &self.forms {
            Loaded::Waiting => Some(waiting_rows(6).into_any_element()),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.forms = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                Some(failed(error, retry, cx).into_any_element())
            }
            Loaded::Ready(_) if forms.is_empty() => {
                let (title, lead) = if searches {
                    ("forms.noneFound", Some("forms.noneFoundLead"))
                } else if self.view == "all" {
                    ("forms.home.emptyList", None)
                } else {
                    ("forms.none", Some("forms.noneLead"))
                };
                let lead = lead.map(|lead| cx.text(lead));
                let empty = empty("app-forms", cx.text(title), lead, cx);
                Some(empty.named("empty").into_any_element())
            }
            Loaded::Ready(_) => None,
        }
    }

    fn rows(&self, forms: usize, starts: bool, many: usize) -> Vec<Row> {
        let mut rows = vec![];
        if starts {
            rows.extend([Row::Start, Row::Title]);
        }
        if self.in_lines {
            rows.extend((0..forms).map(Row::Line));
        } else {
            let shown = |at: usize| Row::Cards(at..(at + many).min(forms));
            rows.extend((0..forms).step_by(many).map(shown));
        }
        rows
    }

    /// What every form does wherever it stands: a click opens it, and its menu is under the other button.
    fn active(&self, stands: Stateful<Div>, form: &Form, cx: &mut Context<Self>) -> AnyElement {
        let (this, context_of, opened) = (cx.entity(), form.clone(), form.clone());
        stands
            .role(Role::Button)
            .aria_label(form.title.clone())
            .tab_index(0)
            .relative()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| this.open(&opened, window, cx)))
            .context_menu(move |menu, _, cx| menu_of_form(menu, &this, &context_of, cx))
            .named(format!("form {}", form.title))
            .into_any_element()
    }

    fn draw_more(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let (this, menu_of) = (cx.entity(), form.clone());
        let more = div().named(format!("more {}", form.title)).child(
            icon_button("more", "more_vert", cx.text("forms.more"))
                .dropdown_menu(move |menu, _, cx| menu_of_form(menu, &this, &menu_of, cx)),
        );
        // The menu is its own: a click on it does not open the form behind it.
        div().flex_none().occlude().child(more)
    }

    fn draw_card(
        &self,
        form: &Form,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let accent = accent_of(form, cx);
        let id = ows_ui::route::encode(&form.id);
        let path = format!("/workspace-api/files/{id}/cover?v={}", form.updated_at);
        let sheet = match picture(&path, window, cx) {
            Some(picture) => div().size_full().child(
                picture
                    .w(px(width - 2.))
                    .h(px(high(width) - 2.))
                    .rounded_t(px(7.))
                    .object_fit(ObjectFit::Fill),
            ),
            None => Cover {
                title: form.title.clone().into(),
                accent,
                ground: over(accent, 0.12, gpui::white()),
                picture: None,
                asks: vec![],
            }
            .draw(width - 2.),
        };
        let card = column()
            .id(SharedString::from(form.id.clone()))
            .flex_none()
            .w(px(width))
            .h(px(high(width) + FOOT))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.card_outline)
            .bg(paint.card)
            .hover(|card| card.bg(paint.card_hover).shadow(lifted()))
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
                row()
                    .flex_1()
                    // The name begins where the sheet of the picture does.
                    .ps(px(cover::EDGE * width / cover::SHEET))
                    .pe(px(8.))
                    .gap(px(8.))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(ows_ui::MEDIUM)
                                    .child(ows_ui::cut::cut(form.title.clone())),
                            )
                            .child(
                                row()
                                    .gap(px(8.))
                                    .child(state_of(form, cx).flex_none())
                                    .child(
                                        quiet(self.about(form, cx), cx)
                                            .flex_1()
                                            .min_w_0()
                                            .truncate(),
                                    ),
                            ),
                    )
                    .child(self.draw_more(form, cx)),
            );
        self.active(card, form, cx)
    }

    /// How many answered, for those who may read that, and what the person does with the form for the others.
    fn about(&self, form: &Form, cx: &App) -> SharedString {
        match form.response_count {
            Some(count) => cx.text_with("forms.answers", &[("count", count.into())]),
            None => cx.text(&format!("forms.role.{}", form.role)),
        }
    }

    /// The lines are one card together: the first and the last have its corners.
    fn draw_line(
        &self,
        form: &Form,
        (first, last): (bool, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let lead = form.description.clone();
        let lead = lead.filter(|lead| !lead.trim().is_empty());
        let lead = lead.map_or_else(|| cx.text(&format!("forms.role.{}", form.role)), Into::into);
        let answers = form
            .response_count
            .map(|count| cx.text_with("forms.answers", &[("count", count.into())]));
        let fact = |wide: f32| row().flex_none().w(px(wide));
        let line = row()
            .id(SharedString::from(form.id.clone()))
            .h(px(LINE))
            .w_full()
            .ps(px(16.))
            .pe(px(8.))
            .gap(px(12.))
            .bg(paint.card)
            .border_x_1()
            .border_color(paint.card_outline)
            .when(first, |line| line.border_t_1().rounded_t(px(8.)))
            .when(last, |line| line.rounded_b(px(8.)))
            .border_b_1()
            .hover(|line| line.bg(paint.card_hover))
            .focus_visible(|line| line.bg(paint.state_hover))
            .child(soft_tile("app-forms", accent_of(form, cx), 36., cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(ows_ui::MEDIUM)
                                    .child(ows_ui::cut::cut(form.title.clone())),
                            )
                            .children(form.quiz_enabled.then(|| {
                                let words = cx.text("forms.quiz");
                                chip(words, paint.tertiary_container, paint.on_surface).flex_none()
                            })),
                    )
                    .child(quiet(lead, cx).truncate()),
            )
            .child(fact(96.).children(answers.map(|answers| quiet(answers, cx))))
            .child(fact(76.).child(state_of(form, cx)))
            .child(fact(92.).child(quiet(cx.clock().short(form.updated_at), cx)))
            .child(self.draw_more(form, cx));
        self.active(line, form, cx)
    }
}

/// The color its owner gave the form.
fn accent_of(form: &Form, cx: &App) -> Hsla {
    color(form.theme_accent_color.clone()).unwrap_or(cx.paint().primary)
}
fn state_of(form: &Form, cx: &App) -> Div {
    let tone = match form.status.as_str() {
        "published" => Tone::Good,
        "closed" => Tone::Bad,
        _ => Tone::Plain,
    };
    state(cx.text(&format!("forms.status.{}", form.status)), tone, cx)
}

/// What can be done with a form, by what the person may do.
fn menu_of_form(
    menu: PopupMenu,
    forms: &gpui::Entity<Forms>,
    form: &Form,
    cx: &mut App,
) -> PopupMenu {
    let edits = form.role == "editor";
    let act = |item: PopupMenuItem,
               act: fn(&mut Forms, &Form, &mut Window, &mut Context<Forms>)| {
        let (forms, form) = (forms.clone(), form.clone());
        item.on_click(move |_, window, cx| {
            forms.update(cx, |forms, cx| act(forms, &form, window, cx));
        })
    };
    let to = |item: PopupMenuItem, route: Route| {
        item.on_click(move |_, window, cx| ows_ui::open(route.clone(), window, cx))
    };
    let mut fill = Route::of(["forms", &form.id]);
    fill.path.push("respond".into());
    let mut menu = menu.item(
        menu_item(
            "open-form",
            if edits { "edit" } else { "visibility" },
            cx.text("forms.open"),
        )
        .on_click({
            let route = place_of(form);
            move |_, window, cx| ows_ui::open(route.clone(), window, cx)
        }),
    );
    if form.role != "respondent" {
        menu = menu.item(to(
            menu_item("fill-form", "assignment", cx.text("forms.fill")),
            fill,
        ));
    }
    if form.status == "published" {
        menu = menu.item(act(
            menu_item("copy-link", "content_copy", cx.text("forms.copyLink")),
            |forms, form, window, cx| forms.copy_link(form, window, cx),
        ));
    }
    if edits {
        menu = menu
            .separator()
            .item(act(
                menu_item("publish-form", "send", cx.text("forms.publishAndShare")),
                Forms::publish,
            ))
            .item(act(
                menu_item("rename-form", "text_fields", cx.text("forms.rename")),
                Forms::rename,
            ));
    }
    if let Some(base) = form
        .base_file_id
        .as_ref()
        .filter(|_| form.role != "respondent")
    {
        menu = menu.item(to(
            menu_item("open-table", "app-tables", cx.text("forms.table")),
            Route::of(["file", base]),
        ));
    }
    let route = place_of(form);
    menu = menu.item(
        menu_item("open-browser", "open_in_new", cx.text("forms.browser"))
            .on_click(move |_, _, cx| open_in_browser(&route, cx)),
    );
    if edits {
        menu = menu.separator().item(act(
            menu_danger("delete-form", "delete", cx.text("forms.delete"), cx),
            Forms::delete,
        ));
    }
    menu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_shows_what_belongs_there() {
        let form = Form {
            title: "Lunch orders".into(),
            description: Some("For Friday".into()),
            role: "editor".into(),
            status: "draft".into(),
            ..Default::default()
        };
        let shown = |view| belongs(&form, view);
        assert!(shown("all") && shown("editor") && shown("draft"));
        assert!(!shown("respondent") && !shown("published"));
        assert!(has_words(&form, "friday") && has_words(&form, "lunch") && has_words(&form, ""));
        assert!(!has_words(&form, "dinner"));
    }
}
