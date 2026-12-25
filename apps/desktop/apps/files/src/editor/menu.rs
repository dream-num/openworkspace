//! A menu of an editor: what stands in one of its menus or in a list of its toolbar, as many levels deep as the page
//! says. It is drawn here and not with the components' menu, which knows no second line, no pictures of list styles, no
//! grid for the size of a table, and no reason why something is off.

use super::{Lies, drawing, lies_here};
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, EventEmitter, FocusHandle, Focusable, FontStyle,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Task, Window, anchored, canvas,
    deferred, div, point, prelude::FluentBuilder, px,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Paints, Words,
    parts::{column, lifted, row, symbol},
};
use ows_web::frame::{Choice, Entry, Frame, Item, Layout, Panel};
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

/// What the person did in a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Chose {
    Entry(String),
    Table {
        id: String,
        rows: usize,
        columns: usize,
    },
    /// Something that the page shows.
    Panel(String),
    /// To the menu before or after this one, with the keyboard.
    Beside(isize),
    Nothing,
}

/// How many cells of a table are offered at first, and at most.
const CELLS: (usize, usize) = (5, 11);
const MOST_CELLS: usize = 20;
/// How long the pointer may cross other entries on its way into what is open beside.
const CROSSING: Duration = Duration::from_millis(160);
const LINE: f32 = 30.;

/// One menu that is open. The first is the menu itself, and each other stands beside the entry it belongs to.
#[derive(Default)]
struct Level {
    chosen: Option<usize>,
    /// How far a table's grid is chosen, in rows and columns.
    cells: (usize, usize),
    scroll: ScrollHandle,
}

pub struct Menu {
    entries: Rc<[Entry]>,
    layout: Layout,
    /// The menu is nothing but the size of a table, for the entry of this id.
    table: Option<String>,
    /// How the names of the first level are written.
    looks: Option<Arc<[Choice]>>,
    drawings: Drawings,
    levels: Vec<Level>,
    /// Where the levels beside the first lie: a press there is one within the menu.
    lies: Lies,
    /// Closes what is open beside once the pointer has stayed elsewhere.
    crossing: Task<()>,
    focus: FocusHandle,
}
impl EventEmitter<Chose> for Menu {}
impl Focusable for Menu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The drawings of all entries, however deep: the frame may be another one while the menu is still open.
pub type Drawings = HashMap<SharedString, Arc<[u8]>>;
pub fn drawings(entries: &[Entry], frame: &Frame) -> Drawings {
    let mut drawings = Drawings::new();
    gather(entries, frame, &mut drawings);
    drawings
}

/// What a level shows.
enum Shown<'a> {
    Entries(&'a [Entry], Layout),
    Table(&'a str),
}

impl Menu {
    pub fn new(
        entries: Vec<Entry>,
        layout: Layout,
        drawings: Drawings,
        lies: Lies,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            entries: entries.into(),
            layout,
            table: None,
            looks: None,
            drawings,
            levels: vec![Level::default()],
            lies,
            crossing: Task::ready(()),
            focus: cx.focus_handle(),
        }
    }

    /// The size of a table alone.
    pub fn table(id: String, lies: Lies, cx: &mut Context<Self>) -> Self {
        let mut menu = Self::new(vec![], Layout::List, Drawings::new(), lies, cx);
        menu.table = Some(id);
        menu.levels[0].cells = (1, 1);
        menu
    }

    /// The choices of a list, each written as it looks, with the chosen one in sight.
    pub fn choices(
        choices: &Arc<[Choice]>,
        value: Option<&str>,
        lies: Lies,
        cx: &mut Context<Self>,
    ) -> Self {
        let item = |choice: &Choice| {
            Some(Item {
                id: choice.value.clone(),
                label: choice.label.clone(),
                checked: Some(Some(choice.value.as_str()) == value),
                ..Item::default()
            })
        };
        let entries = choices.iter().map(item).collect();
        let mut menu = Self::new(entries, Layout::List, Drawings::new(), lies, cx);
        menu.looks = Some(choices.clone());
        let at = choices
            .iter()
            .position(|choice| Some(choice.value.as_str()) == value);
        if let Some(at) = at {
            menu.levels[0].chosen = Some(at);
            menu.levels[0].scroll.scroll_to_item(at);
        }
        menu
    }

    /// Begins at the first entry, for whoever came with the keyboard.
    pub fn begin(&mut self, cx: &mut Context<Self>) {
        if self.levels[0].chosen.is_none() {
            self.move_by(1, cx);
        }
    }

    fn shown(&self, level: usize) -> Shown<'_> {
        if let Some(id) = &self.table {
            return Shown::Table(id);
        }
        let mut shown = Shown::Entries(&self.entries, self.layout);
        for level in &self.levels[..level] {
            let Shown::Entries(entries, _) = shown else {
                break;
            };
            let Some(item) = level.chosen.and_then(|at| entries.get(at)?.as_ref()) else {
                break;
            };
            shown = match (&item.items, item.panel) {
                (Some(items), _) => Shown::Entries(items, item.layout),
                (None, _) => Shown::Table(&item.id),
            };
        }
        shown
    }
    fn item(&self, level: usize, at: usize) -> Option<&Item> {
        match self.shown(level) {
            Shown::Entries(entries, _) => entries.get(at)?.as_ref(),
            Shown::Table(_) => None,
        }
    }

    /// Opens what stands under the chosen entry of the last level.
    fn open(&mut self, with_keys: bool, cx: &mut Context<Self>) -> bool {
        let last = self.levels.len() - 1;
        let Some(item) = self.levels[last].chosen.and_then(|at| self.item(last, at)) else {
            return false;
        };
        if !opens(item) || item.off.is_some() {
            return false;
        }
        self.levels.push(Level {
            cells: (1, 1),
            ..Level::default()
        });
        if with_keys {
            self.move_by(1, cx);
        }
        cx.notify();
        true
    }

    /// The pointer is on an entry.
    fn point(&mut self, level: usize, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .levels
            .get(level)
            .is_none_or(|one| one.chosen == Some(at))
        {
            // Back on the entry whose own entries are open.
            self.crossing = Task::ready(());
            return;
        }
        if self.levels.len() > level + 1 {
            self.crossing = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(CROSSING).await;
                let _ = this.update(cx, |this, cx| this.take(level, at, cx));
            });
            return;
        }
        self.take(level, at, cx);
    }
    fn take(&mut self, level: usize, at: usize, cx: &mut Context<Self>) {
        if level >= self.levels.len() {
            return;
        }
        self.levels.truncate(level + 1);
        self.levels[level].chosen = Some(at);
        self.open(false, cx);
        cx.notify();
    }

    fn activate(&mut self, level: usize, cx: &mut Context<Self>) {
        if let Shown::Table(id) = self.shown(level) {
            let (rows, columns) = self.levels[level].cells;
            let id = id.to_owned();
            return cx.emit(Chose::Table { id, rows, columns });
        }
        let Some(item) = self.levels[level]
            .chosen
            .and_then(|at| self.item(level, at))
        else {
            return;
        };
        if item.off.is_some() {
            return;
        }
        if item.items.is_none() && item.panel == Some(Panel::Page) {
            return cx.emit(Chose::Panel(item.id.clone()));
        }
        if !opens(item) {
            return cx.emit(Chose::Entry(item.id.clone()));
        }
        if self.levels.len() == level + 1 {
            self.open(true, cx);
        }
    }

    /// To the next entry that can be chosen, around the ends.
    fn move_by(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.levels.len() - 1;
        let Shown::Entries(entries, _) = self.shown(last) else {
            return;
        };
        let count = entries.len() as isize;
        let can = |at: isize| {
            entries[at as usize]
                .as_ref()
                .is_some_and(|item| item.off.is_none())
        };
        let from = match self.levels[last].chosen {
            Some(at) => at as isize,
            None if by > 0 => -by,
            None => count,
        };
        let next = (1..=count)
            .map(|step| (from + by * step).rem_euclid(count.max(1)))
            .find(|&at| can(at));
        if let Some(next) = next {
            self.levels[last].chosen = Some(next as usize);
            self.levels[last].scroll.scroll_to_item(next as usize);
            cx.notify();
        }
    }
    /// To the next entry whose name begins with a letter.
    fn letter(&mut self, letter: &str, cx: &mut Context<Self>) {
        let last = self.levels.len() - 1;
        let Shown::Entries(entries, _) = self.shown(last) else {
            return;
        };
        let begins = |entry: &Entry| {
            entry.as_ref().is_some_and(|item| {
                item.off.is_none() && item.label.to_lowercase().starts_with(letter)
            })
        };
        let from = self.levels[last].chosen.map_or(0, |at| at + 1);
        let next = (0..entries.len())
            .map(|step| (from + step) % entries.len())
            .find(|&at| begins(&entries[at]));
        if let Some(next) = next {
            self.levels[last].chosen = Some(next);
            self.levels[last].scroll.scroll_to_item(next);
            cx.notify();
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.levels.len() - 1;
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
            return;
        }
        let is_table = matches!(self.shown(last), Shown::Table(_));
        let columns = match self.shown(last) {
            Shown::Entries(entries, Layout::Row) => entries.len(),
            Shown::Entries(_, Layout::Grid) => GRID,
            _ => 1,
        };
        match key {
            "escape" => cx.emit(Chose::Nothing),
            "enter" | "space" => self.activate(last, cx),
            "up" | "down" | "left" | "right" if is_table => {
                let cells = &mut self.levels[last].cells;
                match key {
                    "up" => cells.0 = cells.0.saturating_sub(1).max(1),
                    "down" => cells.0 = (cells.0 + 1).min(MOST_CELLS),
                    "right" => cells.1 = (cells.1 + 1).min(MOST_CELLS),
                    _ if cells.1 > 1 => cells.1 -= 1,
                    _ => self.back(cx),
                }
                cx.notify();
            }
            "down" => self.move_by(columns as isize, cx),
            "up" => self.move_by(-(columns as isize), cx),
            "home" | "end" => {
                self.levels[last].chosen = None;
                self.move_by(if key == "home" { 1 } else { -1 }, cx);
            }
            "right" if columns > 1 => self.move_by(1, cx),
            "left"
                if columns > 1 && self.levels[last].chosen.is_some_and(|at| at % columns > 0) =>
            {
                self.move_by(-1, cx)
            }
            "right" => {
                if !self.open(true, cx) {
                    cx.emit(Chose::Beside(1));
                }
            }
            "left" => self.back(cx),
            _ => {
                let Some(typed) = event
                    .keystroke
                    .key_char
                    .as_deref()
                    .filter(|key| *key != " ")
                else {
                    return;
                };
                self.letter(&typed.to_lowercase(), cx);
            }
        }
        cx.stop_propagation();
    }
    /// Out of a level, or to the menu before this one.
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.levels.len() > 1 {
            self.levels.pop();
            cx.notify();
        } else {
            cx.emit(Chose::Beside(-1));
        }
    }

    // How it looks.

    fn level(&self, level: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let content =
            match self.shown(level) {
                Shown::Table(id) => self.cells(level, id.to_owned(), cx),
                Shown::Entries(entries, Layout::List) => {
                    let room = ows_ui::frame::inner(window).size.height - px(96.);
                    let marks = entries
                        .iter()
                        .flatten()
                        .any(|item| item.icon.is_some() || item.checked.is_some());
                    div()
                        .id(("level", level))
                        .py(px(6.))
                        .min_w(px(if self.looks.is_some() { 160. } else { 220. }))
                        .max_w(px(380.))
                        .max_h(room.min(px(if self.looks.is_some() { 420. } else { 720. })))
                        .overflow_y_scroll()
                        .track_scroll(&self.levels[level].scroll)
                        .children(entries.iter().enumerate().map(|(at, entry)| {
                            self.line(level, at, entry.as_ref(), marks, window, cx)
                        }))
                        .into_any_element()
                }
                Shown::Entries(entries, layout) => {
                    let columns = if layout == Layout::Row {
                        entries.len()
                    } else {
                        GRID
                    };
                    let tiles = entries.iter().flatten().enumerate();
                    let tiles: Vec<_> = tiles
                        .map(|(at, item)| self.tile(level, at, item, cx))
                        .collect();
                    let wide = tiles_width(columns, layout);
                    row()
                        .flex_wrap()
                        .w(px(wide))
                        .p(px(8.))
                        .gap(px(6.))
                        .children(tiles)
                        .into_any_element()
                }
            };
        div()
            .occlude()
            .relative()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.card_outline)
            .bg(paint.raised())
            .shadow(lifted())
            .text_size(px(13.))
            .text_color(paint.on_surface)
            .child(content)
            .child(lies_here(&self.lies))
            .into_any_element()
    }

    fn line(
        &self,
        level: usize,
        at: usize,
        item: Option<&Item>,
        marks: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let Some(item) = item else {
            let line = div().h(px(1.)).bg(paint.divider_soft);
            return div().py(px(5.)).child(line).into_any_element();
        };
        let look = self
            .looks
            .as_ref()
            .filter(|_| level == 0)
            .map(|looks| &looks[at]);
        let off = item.off.is_some();
        let chosen = self.levels[level].chosen == Some(at);
        let open = chosen && self.levels.len() > level + 1;
        let ink = if off {
            paint.on_surface.opacity(0.4)
        } else {
            paint.on_surface
        };
        let quiet = if off { ink } else { paint.on_surface_variant };
        let mark = match (item.checked, &item.icon) {
            (Some(true), _) => Some(
                symbol("check")
                    .size(px(18.))
                    .text_color(ink)
                    .into_any_element(),
            ),
            (_, Some(icon)) => drawing(icon, self.drawings.get(icon), 18., quiet, cx),
            _ => None,
        };
        let label = div()
            .min_w_0()
            .truncate()
            .child(ows_ui::cut::cut(item.label.clone()))
            .when_some(look, |label, look| {
                label
                    .when_some(look.size, |label, size| {
                        label.text_size(px(size.clamp(11., 24.)))
                    })
                    .when_some(look.weight, |label, weight| {
                        label.font_weight(FontWeight(weight))
                    })
                    .when_some(look.family.clone(), |label, family| {
                        label.font_family(family)
                    })
                    .when(look.italic, |mut label| {
                        label.text_style().font_style = Some(FontStyle::Italic);
                        label
                    })
                    .when(look.quiet, |label| label.text_color(quiet))
            });
        let name = item.id.clone();
        let why = item.off.clone();
        row()
            .id((SharedString::from(format!("line-{level}")), at))
            .role(match item.checked {
                Some(_) => Role::MenuItemCheckBox,
                None => Role::MenuItem,
            })
            .aria_label(item.label.clone())
            .relative()
            .flex_none()
            .min_h(px(LINE))
            .when_some(look.and_then(|look| look.size), |line, size| {
                line.min_h(px((size * 1.35 + 10.).max(LINE)))
            })
            .mx(px(6.))
            .px(px(8.))
            .gap(px(10.))
            .rounded(px(5.))
            .text_color(ink)
            .when(chosen && !off, |line| line.bg(paint.state_hover))
            .when(marks, |line| {
                line.child(div().size(px(18.)).flex_none().children(mark))
            })
            .child(match &item.note {
                Some(note) => column()
                    .flex_1()
                    .min_w_0()
                    .py(px(5.))
                    .child(label)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(quiet)
                            .child(note.clone()),
                    )
                    .into_any_element(),
                None => div().flex_1().min_w_0().child(label).into_any_element(),
            })
            .children(item.path.clone().map(|path| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(quiet)
                    .child(path)
            }))
            .children(item.shortcut.as_deref().map(|shortcut| {
                div()
                    .flex_none()
                    .pl(px(12.))
                    .text_size(px(12.))
                    .text_color(quiet)
                    .child(super::keys(shortcut))
            }))
            .when(opens(item) || item.panel == Some(Panel::Page), |line| {
                line.child(symbol("chevron_right").size(px(16.)).text_color(quiet))
            })
            .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                if *over {
                    this.point(level, at, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                if this.levels.len() > level + 1 && this.levels[level].chosen == Some(at) {
                    return;
                }
                this.levels.truncate(level + 1);
                this.levels[level].chosen = Some(at);
                this.activate(level, cx);
            }))
            .when_some(why, |line, why| {
                line.tooltip(move |window, cx| Tooltip::new(why.clone()).build(window, cx))
            })
            .when(open, |line| line.child(self.beside(level + 1, window, cx)))
            .named(name)
            .into_any_element()
    }

    /// The next level beside an entry, on its other side where the window ends.
    fn beside(&self, level: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let content = self.level(level, window, cx);
        let content = Cell::new(Some(content));
        canvas(
            move |line: Bounds<Pixels>, window, cx| {
                let target = Bounds::new(
                    point(line.left() - px(4.), line.top() - px(7.)),
                    line.size + gpui::size(px(8.), px(14.)),
                );
                let mut next = deferred(
                    anchored()
                        .attach(target, Anchor::TopRight)
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .children(content.take()),
                )
                .with_priority(level + 1)
                .into_any_element();
                next.prepaint_as_root(line.origin, gpui::AvailableSpace::min_size(), window, cx);
                next
            },
            |_, mut next, window, cx| next.paint(window, cx),
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    /// An entry as a picture: three levels of a list style, or its icon.
    fn tile(&self, level: usize, at: usize, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let off = item.off.is_some();
        let chosen = self.levels[level].chosen == Some(at);
        let on = item.checked == Some(true);
        let ink = if off {
            paint.on_surface.opacity(0.4)
        } else {
            paint.on_surface
        };
        let tip = item.off.clone().unwrap_or_else(|| item.label.clone());
        let picture = match &item.preview {
            Some(marks) => column()
                .gap(px(6.))
                .children(marks.iter().enumerate().map(|(step, mark)| {
                    row()
                        .gap(px(5.))
                        .pl(px(step as f32 * 8.))
                        .text_size(px(10.))
                        .child(div().min_w(px(10.)).child(mark.clone()))
                        .child(div().flex_1().h(px(1.)).bg(paint.outline_variant))
                }))
                .into_any_element(),
            None => row()
                .size_full()
                .justify_center()
                .children(
                    item.icon
                        .as_ref()
                        .and_then(|icon| drawing(icon, self.drawings.get(icon), 18., ink, cx)),
                )
                .into_any_element(),
        };
        div()
            .id((SharedString::from(format!("tile-{level}")), at))
            .role(Role::MenuItemCheckBox)
            .aria_label(item.label.clone())
            .relative()
            .map(|tile| match item.preview {
                Some(_) => tile.w(px(84.)).p(px(10.)).border_1(),
                None => tile.size(px(28.)),
            })
            .rounded(px(5.))
            .border_color(if on {
                paint.primary
            } else {
                paint.divider_soft
            })
            .text_color(ink)
            .when(on, |tile| tile.bg(paint.primary_container))
            .when(chosen && !off && !on, |tile| tile.bg(paint.state_hover))
            .child(picture)
            .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                if *over {
                    this.point(level, at, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.levels[level].chosen = Some(at);
                this.activate(level, cx);
            }))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .named(item.id.clone())
            .into_any_element()
    }

    /// Rows and columns under the pointer, and their number in words.
    fn cells(&self, level: usize, id: String, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (rows, columns) = self.levels[level].cells;
        let shown = |chosen: usize, least: usize| (chosen + 1).clamp(least, MOST_CELLS);
        let cell = |at_row: usize, at_column: usize, cx: &mut Context<Self>| {
            let inside = at_row <= rows && at_column <= columns;
            let id = id.clone();
            div()
                .id(("cell", at_row * 100 + at_column))
                .p(px(1.))
                .child(div().size(px(15.)).rounded(px(2.)).border_1().map(|cell| {
                    if inside {
                        cell.bg(paint.primary_container).border_color(paint.primary)
                    } else {
                        cell.border_color(paint.outline_variant)
                    }
                }))
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if *over && let Some(level) = this.levels.get_mut(level) {
                        level.cells = (at_row, at_column);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    let (id, rows, columns) = (id.clone(), at_row, at_column);
                    cx.emit(Chose::Table { id, rows, columns });
                }))
                .relative()
                .named(format!("cell {at_row} {at_column}"))
        };
        column()
            .p(px(10.))
            .gap(px(8.))
            .children((1..=shown(rows, CELLS.0)).map(|at_row| {
                row().mb(px(-8.)).children(
                    (1..=shown(columns, CELLS.1)).map(|at_column| cell(at_row, at_column, cx)),
                )
            }))
            .child(
                div()
                    .pt(px(8.))
                    .text_color(paint.on_surface_variant)
                    .text_center()
                    .child(cx.text_with(
                        "files.editor.cells",
                        &[("rows", rows.into()), ("columns", columns.into())],
                    )),
            )
            .into_any_element()
    }
}

/// How many list styles stand beside each other.
const GRID: usize = 3;
fn tiles_width(columns: usize, layout: Layout) -> f32 {
    let one = if layout == Layout::Row { 28. } else { 84. };
    columns as f32 * (one + 6.) - 6. + 18.
}

/// Whether more stands under an entry, here and not in the page.
fn opens(item: &Item) -> bool {
    item.items.is_some() || item.panel == Some(Panel::Table)
}

fn gather(entries: &[Entry], frame: &Frame, into: &mut Drawings) {
    for item in entries.iter().flatten() {
        if let Some(icon) = &item.icon
            && let Some(drawn) = frame.drawing(icon)
        {
            into.insert(icon.clone(), drawn.clone());
        }
        gather(item.items.as_deref().unwrap_or_default(), frame, into);
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("editor-menu")
            .role(Role::Menu)
            // A web view that stands in front of everything goes out of sight for what has this name.
            .key_context("Popover")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.level(0, window, cx))
    }
}
