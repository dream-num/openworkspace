//! The person's own files under the templates: as cards with a picture or in lines by day, whose they are and in which
//! order. The list is the catalog of files, as on the page, whose routes say when somebody opened a file and what they
//! may do with it.

use super::{GAP, NAMES, Starts, Tiles, gallery::Start};
use crate::{
    Language, Named, Paints, When, Words, Workspace,
    cut::cut,
    parts::{column, holds, icon_button, large, measured, menu_choice, row, small_button},
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, FontWeight, KeyDownEvent, Pixels, SharedString, Size,
    Stateful, Window, div, prelude::*, px, size,
};
use gpui_component::{
    VirtualListScrollHandle,
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
    scroll::ScrollableElement,
    v_virtual_list,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, ops::Range, rc::Rc};

/// The heights of what stands under each other: only what is seen is drawn. `FOOT` is what a card says under its
/// picture, and `STATE` what stands in the place of the files where there are none.
const TITLE: f32 = 52.;
const SECTION: f32 = 40.;
const LINE: f32 = 44.;
const FOOT: f32 = 65.;
const STATE: f32 = 320.;
/// The columns of a line behind the name, and how little room leaves out the one that says whose it is.
const COLUMN: f32 = 156.;
const NARROW: f32 = 600.;

/// A file as the catalog has it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub id: String,
    pub kind: String,
    pub name: String,
    parent_id: Option<String>,
    trashed_at: Option<f64>,
    pub created_at: f64,
    pub modified_at: f64,
    pub opened_at: Option<f64>,
    saved_at: Option<f64>,
    owner: Option<Person>,
    /// The template it was made from.
    pub template_id: Option<String>,
    /// The first words of what is in it.
    pub preview: Option<String>,
    protected: Option<bool>,
    capabilities: Option<HashMap<String, Value>>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Person {
    name: String,
    me: bool,
}

impl File {
    /// The files of a kind among all of them, but those in the trash.
    pub fn all(files: &[Value], kind: &str) -> Vec<Self> {
        let files = files.iter().map(Self::deserialize);
        let files: Vec<_> = files.filter_map(Result::ok).collect();
        let by_id: HashMap<_, _> = files.iter().map(|one| (one.id.as_str(), one)).collect();
        let is_kept = |file: &&Self| {
            let up = |file: &&Self| by_id.get(file.parent_id.as_deref()?).copied();
            // A folder takes what is in it along.
            let mut line = std::iter::successors(Some(*file), up).take(100);
            line.all(|one| one.trashed_at.is_none())
        };
        let own = files.iter().filter(|file| file.kind == kind);
        own.filter(is_kept).cloned().collect()
    }
    /// What the person may do with it, such as `canEdit`. A workspace without accounts says nothing about it.
    pub fn may(&self, what: &str) -> bool {
        let said = self.capabilities.as_ref();
        said.is_none_or(|said| said.get(what) == Some(&Value::Bool(true)))
    }
    /// It is known by its name alone until the person has shown who they are.
    pub fn is_protected(&self) -> bool {
        self.protected == Some(true)
    }
    /// Somebody has written in it.
    pub fn is_saved(&self) -> bool {
        self.saved_at.is_some()
    }
    /// The picture the workspace keeps of its first page. There is none of a file that nobody has written in, and none
    /// that would show what is protected.
    pub fn cover(&self) -> Option<String> {
        if self.is_protected() {
            return None;
        }
        let version = self.saved_at? as i64;
        let id = crate::route::encode(&self.id);
        Some(format!("/workspace-api/files/{id}/cover?v={version}"))
    }
    /// A workspace that names no owner has one person.
    pub fn is_mine(&self) -> bool {
        self.owner.as_ref().is_none_or(|owner| owner.me)
    }
    pub fn owner(&self, cx: &App) -> SharedString {
        match &self.owner {
            Some(owner) if !owner.me => owner.name.clone().into(),
            _ => cx.text("ui.start.me"),
        }
    }
    /// The time it is ordered by and that stands on it.
    pub fn activity(&self, sort: Sort) -> i64 {
        let at = match sort.by_opening() {
            true => self.opened_at.unwrap_or(self.created_at),
            false => self.modified_at,
        };
        at as i64
    }
    /// The same in words, with what happened then.
    pub fn happened(&self, sort: Sort, cx: &App) -> SharedString {
        let what = match self.opened_at {
            _ if !sort.by_opening() => "ui.start.modified",
            Some(_) => "ui.start.opened",
            None => "ui.start.created",
        };
        happened(what, self.activity(sort), cx)
    }
}
/// What happened to a file and when: "Opened 6:11 PM".
pub fn happened(what: &str, at: i64, cx: &App) -> SharedString {
    format!("{} {}", cx.text(what), when(at, cx)).into()
}
/// The time of today, or the day.
pub fn when(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    let day = clock.at(at);
    if day.date() == clock.now().date() {
        return clock.time(at).into();
    }
    // With the year, whichever it is.
    let pattern = match cx.language() {
        Language::English => "%b %-d, %Y",
        Language::Chinese => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
    };
    day.strftime(pattern).to_string().into()
}
/// Under which heading a time stands in the lines.
pub fn section_of(at: i64, cx: &App) -> &'static str {
    let clock = cx.clock();
    let days = clock.now().date() - clock.at(at).date();
    section(days.get_days())
}
fn section(days_ago: i32) -> &'static str {
    match days_ago {
        ..=0 => "today",
        1 => "yesterday",
        2..=7 => "week",
        8..=30 => "month",
        _ => "earlier",
    }
}

/// Whose files are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Owner {
    #[default]
    Anyone,
    Me,
    Others,
}
impl Owner {
    const ALL: [Self; 3] = [Self::Anyone, Self::Me, Self::Others];
    fn name(self) -> &'static str {
        match self {
            Self::Anyone => "anyone",
            Self::Me => "me",
            Self::Others => "others",
        }
    }
    /// Whether a file is shown. One whose owner nobody knows is only among all of them.
    pub fn has(self, mine: Option<bool>) -> bool {
        match self {
            Self::Anyone => true,
            Self::Me => mine == Some(true),
            Self::Others => mine == Some(false),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sort {
    #[default]
    Opened,
    Mine,
    Modified,
    Title,
}
impl Sort {
    const ALL: [Self; 4] = [Self::Opened, Self::Mine, Self::Modified, Self::Title];
    fn name(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Mine => "mine",
            Self::Modified => "modified",
            Self::Title => "title",
        }
    }
    pub fn text(self, cx: &App) -> SharedString {
        cx.text(&format!("ui.start.sort.{}", self.name()))
    }
    /// The one the person chose last, under the name that the client keeps it.
    pub fn kept(key: &str, cx: &App) -> Self {
        let kept: Option<String> = Workspace::of(cx).store.choice(key);
        let mut all = Self::ALL.into_iter();
        let kept = all.find(|sort| kept.as_deref() == Some(sort.name()));
        kept.unwrap_or_default()
    }
    pub fn keep(self, key: &str, cx: &App) {
        Workspace::of(cx).store.choose(key, &self.name());
    }
    pub fn by_opening(self) -> bool {
        matches!(self, Self::Opened | Self::Title)
    }
}

/// Offers whose files are shown.
pub fn draw_owner<V: 'static>(owner: Owner, choose: fn(&mut V, Owner), cx: &Context<V>) -> Div {
    let this = cx.entity();
    let text = |owner: Owner, cx: &App| cx.text(&format!("ui.start.owner.{}", owner.name()));
    let button = holds(small_button("owner").ghost(), text(owner, cx))
        .ml(px(-10.))
        .pl(px(10.))
        .pr(px(8.))
        .font_weight(crate::MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .dropdown_menu(move |menu, _, cx| {
            Owner::ALL.into_iter().fold(menu, |menu, one| {
                let this = this.clone();
                let name = format!("owner {}", one.name());
                let item = menu_choice(name, text(one, cx), one == owner);
                menu.item(item.on_click(move |_, _, cx| {
                    this.update(cx, |view, cx| {
                        choose(view, one);
                        cx.notify();
                    });
                }))
            })
        });
    div().relative().child(button).named("owner")
}
/// Offers in which order they stand.
pub fn draw_sort<V: 'static>(sort: Sort, choose: fn(&mut V, Sort, &App), cx: &Context<V>) -> Div {
    let this = cx.entity();
    let button = tool("sort", "sort_by_alpha", cx.text("ui.start.sort")).dropdown_menu_with_anchor(
        Anchor::TopRight,
        move |menu, _, cx| {
            Sort::ALL.into_iter().fold(menu, |menu, one| {
                let this = this.clone();
                let name = format!("sort {}", one.name());
                let item = menu_choice(name, one.text(cx), one == sort);
                menu.item(item.on_click(move |_, _, cx| {
                    this.update(cx, |view, cx| {
                        choose(view, one, cx);
                        cx.notify();
                    });
                }))
            })
        },
    );
    div().relative().child(button).named("sort")
}
/// Whether files stand as cards or in lines: the button names the other.
pub fn draw_layout<V: 'static>(
    in_lines: bool,
    choose: fn(&mut V, bool, &App),
    cx: &Context<V>,
) -> Div {
    let (name, icon, text) = match in_lines {
        true => ("layout cards", "grid_view", "ui.start.cards"),
        false => ("layout lines", "format_list_bulleted", "ui.start.lines"),
    };
    let button = tool(name, icon, cx.text(text)).on_click(cx.listener(move |view, _, _, cx| {
        choose(view, !in_lines, cx);
        cx.notify();
    }));
    div().relative().child(button).named(name)
}
/// A button of the line over the files, in the page's larger size.
pub fn tool(id: &'static str, icon: &str, label: SharedString) -> Button {
    icon_button(id, icon, label)
        .size(px(32.))
        .icon(large(icon).min_size(px(24.)))
}

/// The line over the files: what they are, `more` that begins with one from elsewhere, whose they are, and `tools`. In
/// lines the columns have their names here, of which `by` is the last.
pub fn draw_title(
    title: SharedString,
    more: Option<AnyElement>,
    owner: Div,
    by: Option<SharedString>,
    tools: Vec<AnyElement>,
    (width, edge): (f32, f32),
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let by = by.filter(|_| width >= NARROW);
    let title = div()
        .min_w_0()
        .mr(px(20.))
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .child(cut(title));
    row()
        .w_full()
        .h(px(TITLE))
        .px(px(edge))
        .bg(paint.surface)
        .map(|line| match by {
            Some(_) => line
                .child(title.flex_1())
                .children(more)
                .child(div().flex_none().w(px(COLUMN)).child(owner)),
            None => line
                .child(title)
                .children(more)
                .child(div().flex_1())
                .child(row().mr(px(16.)).child(owner)),
        })
        .children(by.map(|by| {
            div()
                .flex_none()
                .w(px(COLUMN))
                .font_weight(crate::MEDIUM)
                .text_color(paint.on_surface_variant)
                .child(by)
        }))
        .child(row().flex_none().gap(px(4.)).children(tools))
}

/// What a card and a line of a file show of it.
pub struct Says {
    pub id: SharedString,
    pub name: AnyElement,
    /// The mark of its app, 20 pixels large.
    pub mark: AnyElement,
    /// What it stands under in this order, as "Opened 6:11 PM" on a card and the time alone in a line.
    pub when: SharedString,
    /// The button of its menu.
    pub more: AnyElement,
    pub chosen: bool,
}
impl Says {
    /// The name as it is written, with what a resting pointer is told.
    pub fn name(name: impl Into<SharedString>) -> Stateful<Div> {
        div()
            .id("name")
            .min_w_0()
            .line_height(px(18.))
            .font_weight(crate::MEDIUM)
            .child(cut(name))
    }
}
/// A file as a card: `sheet` is what stands for its picture, and has the frame without its lower line.
pub fn draw_card(says: Says, sheet: Div, (width, high): (f32, f32), cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let chosen = says.chosen;
    let border = if chosen {
        paint.primary
    } else {
        paint.card_outline
    };
    let when = div()
        .min_w_0()
        .text_size(px(12.))
        .line_height(px(20.))
        .text_color(paint.on_surface_variant)
        .child(cut(says.when));
    let when = row()
        .h(px(24.))
        .pt(px(2.))
        .pr(px(32.))
        .gap(px(6.))
        .child(says.mark)
        .child(when);
    column()
        .id(says.id)
        .flex_none()
        .w(px(width))
        .h(px(high + FOOT))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .map(|card| match chosen {
            true => card
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container),
            false => card
                .bg(paint.card)
                .hover(|card| card.border_color(paint.primary)),
        })
        .focus_visible(|card| card.border_color(paint.focus_ring))
        .child(
            div()
                .flex_none()
                .w_full()
                .h(px(high - 1.))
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
                .child(says.name)
                .child(when)
                .child(
                    div()
                        .absolute()
                        .right(px(6.))
                        .bottom(px(8.))
                        .child(says.more),
                ),
        )
}
/// A file as a line. `owner` is left out where there is little room.
pub fn draw_line(says: Says, owner: SharedString, width: f32, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let chosen = says.chosen;
    let column_of = |text: SharedString| {
        div()
            .flex_none()
            .w(px(COLUMN))
            .pr(px(8.))
            .text_color(paint.on_surface_variant)
            .child(cut(text))
    };
    let name = row()
        .flex_1()
        .min_w_0()
        .pl(px(14.))
        .pr(px(8.))
        .child(says.name);
    row()
        .id(says.id)
        .h(px(LINE))
        .w_full()
        .pl(px(12.))
        .rounded(px(6.))
        .map(|line| match chosen {
            true => line
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container),
            false => line.hover(|line| line.bg(paint.state_hover)),
        })
        .focus_visible(|line| line.bg(paint.state_hover))
        .child(says.mark)
        .child(name)
        .children((width >= NARROW).then(|| column_of(owner)))
        .child(column_of(says.when))
        .child(
            row()
                .flex_none()
                .w(px(64.))
                .pr(px(8.))
                .justify_end()
                .child(says.more),
        )
}

/// What stands under each other on the first page.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Start,
    Title,
    Space(f32),
    Cards(Range<usize>),
    Section(&'static str),
    Line(usize),
    /// What stands in the place of the files where there are none.
    State,
}
/// The rows of `count` files. `many` cards stand beside each other; without it they are in lines, under the headings
/// that `section` says of each.
pub fn rows(
    starts: bool,
    count: usize,
    many: Option<usize>,
    section: impl Fn(usize) -> Option<&'static str>,
) -> Vec<Row> {
    let mut rows = vec![];
    if starts {
        rows.push(Row::Start);
    }
    rows.push(Row::Title);
    if count == 0 {
        rows.push(Row::State);
    } else if let Some(many) = many {
        rows.push(Row::Space(8.));
        let shown = |at: usize| Row::Cards(at..(at + many).min(count));
        rows.extend((0..count).step_by(many).map(shown));
    } else {
        rows.push(Row::Space(6.));
        let mut before = None;
        for at in 0..count {
            let own = section(at);
            if own != before {
                rows.extend(own.map(Row::Section));
                before = own;
            }
            rows.push(Row::Line(at));
        }
    }
    rows
}

/// The page under the head: the rows, of which only those that are seen are drawn. `card` is how high the picture of a
/// card is and `strip` how high the templates are until they were drawn. `draw` gives a title, a card or a line by its
/// place among the files, and the state.
pub fn draw_page<V: Starts + Render>(
    view: &V,
    rows: Vec<Row>,
    (width, card, strip): (f32, f32, f32),
    scroll: &VirtualListScrollHandle,
    draw: impl Fn(&V, &Row, usize, &mut Window, &mut Context<V>) -> AnyElement + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let start = view.start().high();
    let heights = rows.iter().map(|row| {
        let height = match row {
            // As high as it was drawn: what the gallery holds has lines of its own.
            Row::Start if start > px(0.) => start,
            Row::Start => px(strip),
            Row::Title => px(TITLE),
            Row::Space(space) => px(*space),
            Row::Cards(_) => px(card + FOOT + GAP),
            Row::Section(_) => px(SECTION),
            Row::Line(_) => px(LINE),
            Row::State => px(STATE),
        };
        size(px(0.), height)
    });
    let heights: Rc<Vec<Size<Pixels>>> = Rc::new(heights.collect());
    let list = v_virtual_list(
        cx.entity(),
        "files",
        heights,
        move |view, range, window, cx| {
            let rows = range.map(|at| draw_row(view, &rows[at], width, &draw, window, cx));
            rows.collect::<Vec<_>>()
        },
    )
    .track_scroll(scroll)
    .pb(px(24.));
    div()
        .id("files")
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
        .vertical_scrollbar(scroll)
        .into_any_element()
}
fn draw_row<V: Starts>(
    view: &V,
    line: &Row,
    width: f32,
    draw: &impl Fn(&V, &Row, usize, &mut Window, &mut Context<V>) -> AnyElement,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    match line {
        Row::Start => {
            let measured = measured(
                |view: &mut V, room, cx| {
                    if view.start_mut().drawn_so_high(room.height) {
                        cx.notify();
                    }
                },
                cx,
            );
            let start = Start::draw(view, width, window, cx).child(measured);
            column().w_full().child(start).into_any_element()
        }
        Row::Space(_) => div().into_any_element(),
        Row::Section(name) => div()
            .h(px(SECTION))
            .px(px(view.edge() + 12.))
            .text_size(px(13.))
            .line_height(px(36.))
            .font_weight(FontWeight::BOLD)
            .text_color(cx.paint().on_surface_variant)
            .child(cx.text(&format!("ui.start.section.{name}")))
            .into_any_element(),
        Row::Cards(shown) => {
            let cards: Vec<_> = shown
                .clone()
                .map(|at| draw(view, line, at, window, cx))
                .collect();
            row()
                .w_full()
                .items_start()
                .px(px(view.edge()))
                .gap(px(GAP))
                .children(cards)
                .into_any_element()
        }
        Row::Line(at) => div()
            .px(px(view.edge()))
            .child(draw(view, line, *at, window, cx))
            .into_any_element(),
        Row::State => {
            let state = draw(view, line, 0, window, cx);
            column()
                .w_full()
                .h(px(STATE))
                .child(state)
                .into_any_element()
        }
        Row::Title => draw(view, line, 0, window, cx),
    }
}
/// How high the templates over the files are, until they were drawn and it is known.
pub fn strip(tiles: Tiles) -> f32 {
    16. + 28. + 12. + tiles.frame.1 + NAMES + tiles.foot + 1.
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_says_whose_it_is_and_when_it_was_opened() {
        let file = json!({
            "id": "s1", "kind": "site", "createdAt": 1.0, "modifiedAt": 3, "openedAt": 2,
            "owner": { "id": "u1", "name": "Grace", "me": false }, "templateId": "folio",
            "capabilities": { "canEdit": true, "canShare": false },
        });
        let file = &File::all(&[file], "site")[0];
        assert_eq!((file.created_at, file.modified_at), (1., 3.));
        assert_eq!(file.activity(Sort::Opened), 2);
        assert_eq!(file.activity(Sort::Modified), 3);
        assert!(!file.is_mine() && file.template_id.as_deref() == Some("folio"));
        assert!(file.may("canEdit") && !file.may("canShare") && !file.may("canTrash"));
        let bare = json!({ "id": "s2", "kind": "site", "createdAt": 1, "modifiedAt": 1 });
        let bare = &File::all(&[bare, json!({ "id": 3 })], "site")[0];
        assert!(bare.is_mine() && bare.may("canTrash") && bare.activity(Sort::Title) == 1);
        assert!(Owner::Me.has(Some(true)) && !Owner::Others.has(None));
    }

    #[test]
    fn what_is_in_the_trash_is_left_out() {
        let of = |id: &str, kind: &str, parent: Value, trashed: Value| json!({ "id": id, "kind": kind, "name": id, "parentId": parent, "trashedAt": trashed });
        let files = [
            of("f1", "folder", Value::Null, json!(5)),
            of("s1", "site", Value::Null, Value::Null),
            of("s2", "site", Value::Null, json!(5)),
            of("s3", "site", json!("f1"), Value::Null),
            of("d1", "doc", Value::Null, Value::Null),
        ];
        let all = File::all(&files, "site");
        let ids: Vec<_> = all.iter().map(|file| file.id.as_str()).collect();
        assert_eq!(ids, ["s1"]);
    }

    #[test]
    fn days_have_the_headings_of_the_page() {
        let all = [
            "today",
            "yesterday",
            "week",
            "week",
            "month",
            "month",
            "earlier",
        ];
        assert_eq!([0, 1, 2, 7, 8, 30, 31].map(section), all);
    }

    #[test]
    fn files_stand_in_rows_of_cards_or_under_their_days() {
        let cards = rows(true, 5, Some(3), |_| None);
        let last = [Row::Space(8.), Row::Cards(0..3), Row::Cards(3..5)];
        assert_eq!(cards[..2], [Row::Start, Row::Title]);
        assert_eq!(cards[2..], last);
        let days = ["today", "today", "week"];
        let lines = rows(false, 3, None, |at| Some(days[at]));
        let last = [
            Row::Section("today"),
            Row::Line(0),
            Row::Line(1),
            Row::Section("week"),
            Row::Line(2),
        ];
        assert_eq!(lines[2..], last);
        assert_eq!(rows(false, 0, None, |_| None), [Row::Title, Row::State]);
    }
}
