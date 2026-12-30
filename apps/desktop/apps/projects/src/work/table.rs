//! The list of a project's tasks and events, as a table that can be worked in like a spreadsheet: the page's
//! `ScheduleList`. Only what is to be seen of it is drawn, and the title and the columns that were chosen for it stay
//! in place while the rest scrolls.

mod cursor;
mod draw;
mod head;
mod menus;
mod reckon;

use std::collections::HashSet;

use gpui::{
    App, Context, Entity, FocusHandle, KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Render, ScrollHandle, SharedString, Subscription, Task, Window, actions, canvas,
    div, point, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_ui::{
    Named, Paints, Sides, Words, main_key,
    parts::{measured, wheeled},
    sides,
};

use self::{
    cursor::{Range, Writing},
    reckon::{Asks, Columns, HEAD, Lines},
};
use super::{
    Opens, Work,
    cells::Cells,
    changes::Place,
    grid::Area,
    label,
    model::{self, Put, columns_of},
    names::{Left, Making, Naming},
};
use crate::sources::{Item, Kind};

const CONTEXT: &str = "WorkTable";
actions!(
    work_table,
    [
        /// Puts the chosen cells on the clipboard.
        CopyCells,
        /// Fills the chosen cells from the clipboard.
        PasteCells
    ]
);
pub fn keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(main_key!("c"), CopyCells, Some(CONTEXT)),
        KeyBinding::new(main_key!("v"), PasteCells, Some(CONTEXT)),
    ]);
}

/// Where a task is written.
#[derive(Clone, Debug, PartialEq)]
enum Spot {
    In(String),
    Under(String),
}

/// What the pressed mouse does while it moves.
#[derive(Clone, Debug)]
enum Hold {
    /// Chooses cells from one on, beside others that stay chosen.
    Choose {
        from: (usize, usize),
        beside: Vec<Area>,
    },
    /// Fills more cells with what stands in these.
    Fill { source: Area },
    /// Draws the edge of the columns that stay.
    Freeze { by: Pixels },
    /// Draws a column wider or narrower.
    Widen { field: String, width: f32 },
}
#[derive(Clone, Debug)]
struct Held {
    hold: Hold,
    began: Point<Pixels>,
    at: Point<Pixels>,
    /// It went far enough to be more than a click.
    moved: bool,
}

/// A task that is taken to another place, and a column.
#[derive(Clone)]
pub struct Moves {
    pub id: String,
    pub title: SharedString,
}
#[derive(Clone)]
struct MovesColumn {
    field: String,
    name: SharedString,
}
/// What hangs at the mouse meanwhile.
pub struct Ghost(pub SharedString);
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        div()
            .max_w(px(320.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(paint.primary)
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .text_size(px(14.))
            .shadow_md()
            .truncate()
            .child(self.0.clone())
    }
}

type Links = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

pub struct WorkTable {
    work: Entity<Work>,
    cells: Entity<Cells>,
    /// Opens a task or an event, and offers tasks that exist to be linked.
    opens: Opens,
    links: Links,
    focus: FocusHandle,
    scroll: ScrollHandle,
    room: f32,
    /// How high the window is, which says how high the table may be.
    window: f32,
    groups: Vec<model::Group>,
    columns: Columns,
    lines: Lines,
    folded: HashSet<String>,
    range: Option<Range>,
    writing: Option<Writing>,
    naming: Option<(String, Entity<Naming>, Subscription)>,
    making: Option<(Spot, Entity<Making>, Subscription)>,
    held: Option<Held>,
    /// The line a task is held over, or where a column would go.
    over: Option<usize>,
    before: Option<usize>,
    /// Where the edge of what stays would be let go.
    freezes: Option<usize>,
    /// The column of the last press with the other button.
    pressed: Option<usize>,
    creeping: Option<Task<()>>,
    /// What the chosen cells belong to: they go with it.
    stood: (Vec<String>, Vec<String>),
    _heard: Subscription,
}

impl WorkTable {
    pub fn new(
        work: Entity<Work>,
        opens: Opens,
        links: impl Fn(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let cells = cx.new(|cx| Cells::new(work.clone(), cx));
        cx.observe(&cells, |_, _, cx| cx.notify()).detach();
        let mut table = Self {
            _heard: cx.observe(&work, |this, _, cx| this.arrange(cx)),
            work,
            cells,
            opens,
            links: std::rc::Rc::new(links),
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            room: 0.,
            window: 900.,
            groups: vec![],
            columns: Columns::default(),
            lines: Lines::default(),
            folded: HashSet::new(),
            range: None,
            writing: None,
            naming: None,
            making: None,
            held: None,
            over: None,
            before: None,
            freezes: None,
            pressed: None,
            creeping: None,
            stood: Default::default(),
        };
        table.arrange(cx);
        table
    }
    /// Lays the lines and the columns out again.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let view = &work.view;
        let by = work.group();
        let columns = columns_of(view, &work.model.fields);
        self.columns = Columns::new(&columns, &work.model, work.can_edit(), self.room);
        self.groups =
            work.model
                .list_groups(&work.items, view, &work.folded, label("ungrouped", cx));
        let can_add = work.can_edit()
            && work.list().is_some()
            && !work.grouped_by("state")
            && view.scope != "event";
        let adds = |group: &model::Group| {
            can_add
                && group
                    .path
                    .iter()
                    .all(|(field, id)| field != "owner" || work.model.person(id))
        };
        let by = if work.grouped_by("parentTask") {
            "parentTask"
        } else {
            by
        };
        self.lines = Lines::new(&Asks {
            model: &work.model,
            items: &work.items,
            by,
            depth: model::levels(view).len(),
            groups: &self.groups,
            closed: &work.folded,
            folded: &self.folded,
            writes: self.making.as_ref().map(|(spot, ..)| spot),
            adds: &adds,
            is_compact: view.compact == Some(true),
            is_narrow: self.room <= reckon::NARROW,
        });
        let rows = self.lines.rows.iter();
        let rows = rows.map(|(_, item)| work.items[*item].key()).collect();
        let stood = (rows, self.columns.keys.clone());
        if stood != self.stood {
            self.range = None;
            self.writing = None;
            self.stood = stood;
        }
        cx.notify();
    }
    /// The task or event of a row.
    fn item<'a>(&self, row: usize, cx: &'a App) -> Option<&'a Item> {
        let (_, item) = self.lines.rows.get(row)?;
        self.work.read(cx).items.get(*item)
    }
    fn scrolled(&self) -> (f32, f32) {
        let offset = self.scroll.offset();
        (f32::from(-offset.x).max(0.), f32::from(-offset.y).max(0.))
    }
    /// How high the table is: as its lines are, up to what the window leaves of a page.
    fn high(&self) -> f32 {
        self.window
    }
    fn scroll_to(&self, x: f32, y: f32) {
        let far = (self.columns.total - self.room).max(0.);
        let low = (HEAD + self.lines.high - self.high()).max(0.);
        let to = point(px(-x.clamp(0., far)), px(-y.clamp(0., low)));
        self.scroll.set_offset(to);
    }
    /// Brings a cell into what is to be seen.
    fn reveal(&mut self, (row, column): (usize, usize), cx: &mut Context<Self>) {
        let (mut x, mut y) = self.scrolled();
        if let Some((line, _)) = self.lines.rows.get(row) {
            let line = &self.lines.lines[*line];
            let below = self.high() - HEAD;
            y = y.min(line.top).max(line.top + line.high - below);
        }
        if column >= self.columns.frozen {
            let edges = &self.columns.edges;
            let boundary = self.columns.boundary();
            x = x.max(edges[column + 1] - self.room);
            x = x.min(edges[column] - boundary);
        }
        self.scroll_to(x, y);
        cx.notify();
    }
    /// The place of the mouse in what is to be seen of the table.
    fn inside(&self, at: Point<Pixels>) -> (f32, f32) {
        let bounds = self.scroll.bounds();
        (
            f32::from(at.x - bounds.left()),
            f32::from(at.y - bounds.top()),
        )
    }
    /// The cell under the mouse, or the nearest that is to be seen.
    fn cell_at(&self, at: Point<Pixels>) -> Option<(usize, usize)> {
        let (x, y) = self.inside(at);
        let (left, top) = self.scrolled();
        let room = self.room;
        let y = y.clamp(HEAD + 3., (self.high() - 5.).max(HEAD + 3.));
        let x = x.clamp(4., (room - 4.).max(4.));
        let row = self.lines.row_at(y - HEAD + top)?;
        let columns = &self.columns;
        let column = columns.at(x, left).or_else(|| {
            let near = if x <= columns.boundary().max(columns.edges[0]) {
                columns.boundary().max(columns.edges[0]) + 6.
            } else {
                room - 6.
            };
            columns.at(near, left)
        });
        let last = columns.keys.len().checked_sub(1)?;
        Some((row, column.unwrap_or(last)))
    }

    fn hold(&mut self, hold: Hold, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.held = Some(Held {
            hold,
            began: at,
            at,
            moved: false,
        });
        cx.notify();
    }
    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return self.let_go(cx);
        }
        let Some(held) = &mut self.held else { return };
        held.at = event.position;
        let gone = held.at - held.began;
        held.moved |= f32::from(gone.x).hypot(f32::from(gone.y)) >= 4.;
        if !held.moved {
            return;
        }
        match held.hold.clone() {
            Hold::Choose { .. } | Hold::Fill { .. } => {
                self.stretch(cx);
                self.creep(cx);
            }
            Hold::Freeze { by } => {
                let to = self.columns.boundary() + f32::from(event.position.x - by);
                self.freezes = Some(self.columns.frozen_at(to));
            }
            Hold::Widen { .. } => {}
        }
        cx.notify();
    }
    /// Chooses up to the cell under the mouse.
    fn stretch(&mut self, cx: &mut Context<Self>) {
        let Some((held, to)) = self
            .held
            .as_ref()
            .and_then(|held| Some((held, self.cell_at(held.at)?)))
        else {
            return;
        };
        let range = match &held.hold {
            Hold::Choose { from, beside } => Range {
                start: *from,
                end: to,
                beside: beside.clone(),
            },
            Hold::Fill { source } => {
                let grown = source.grown(to);
                Range {
                    start: (grown.top, grown.left),
                    end: (grown.bottom, grown.right),
                    beside: vec![],
                }
            }
            _ => return,
        };
        self.range = Some(range);
        cx.notify();
    }
    /// Scrolls on while the mouse is held near an edge.
    fn creep(&mut self, cx: &mut Context<Self>) {
        if self.creeping.is_some() || self.speed() == (0., 0.) {
            return;
        }
        let step = std::time::Duration::from_millis(16);
        self.creeping = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(step).await;
                let on = this.update(cx, |this, cx| {
                    let (dx, dy) = this.speed();
                    let before = this.scroll.offset();
                    let (x, y) = this.scrolled();
                    this.scroll_to(x + dx, y + dy);
                    this.stretch(cx);
                    let on = this.held.is_some() && this.scroll.offset() != before;
                    if !on {
                        this.creeping = None;
                    }
                    on
                });
                if !on.unwrap_or(false) {
                    break;
                }
            }
        }));
    }
    fn speed(&self) -> (f32, f32) {
        let Some(held) = &self.held else {
            return (0., 0.);
        };
        let (x, y) = self.inside(held.at);
        (
            super::creeps(x, self.columns.boundary(), self.room),
            super::creeps(y, HEAD, self.high()),
        )
    }
    /// The button was let go somewhere else, where nothing told of it.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.held = None;
        self.creeping = None;
        self.freezes = None;
        cx.notify();
    }
    fn drop_held(&mut self, _: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (held, freezes) = (self.held.take(), self.freezes.take());
        self.creeping = None;
        cx.notify();
        let Some(held) = held.filter(|held| held.moved) else {
            return;
        };
        match held.hold {
            Hold::Widen { field, width } => {
                self.widen(&field, width + f32::from(held.at.x - held.began.x), cx)
            }
            Hold::Fill { source } => {
                if let Some(range) = self.range.clone() {
                    self.fill(source, range.area(), window, cx);
                }
            }
            Hold::Freeze { .. } => {
                if let Some(count) = freezes {
                    self.freeze(count, cx);
                }
            }
            _ => {}
        }
    }

    fn update_columns(
        &self,
        change: impl FnOnce(Vec<model::Column>) -> Vec<model::Column>,
        cx: &mut Context<Self>,
    ) {
        self.work.update(cx, |work, cx| {
            let columns = change(columns_of(&work.view, &work.model.fields));
            work.update(|view| view.columns = columns, cx);
        });
    }
    /// So many columns stay in place, or none.
    fn freeze(&self, count: usize, cx: &mut Context<Self>) {
        if count != self.columns.frozen {
            self.update_columns(|columns| model::freeze(&columns, count), cx);
        }
    }
    fn widen(&self, field: &str, width: f32, cx: &mut Context<Self>) {
        let width = width.round().clamp(96., 480.) as i64;
        self.update_columns(
            |mut columns| {
                for one in columns.iter_mut().filter(|one| one.field == field) {
                    one.width = Some(width);
                }
                columns
            },
            cx,
        );
    }
    fn fold_task(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.folded.remove(id) {
            self.folded.insert(id.to_owned());
        }
        self.work.update(cx, |work, cx| work.select(vec![], cx));
        self.arrange(cx);
    }
    fn fold_group(&mut self, id: &str, cx: &mut Context<Self>) {
        self.work.update(cx, |work, cx| {
            let mut folded = work.folded.clone();
            if !folded.remove(id) {
                folded.insert(id.to_owned());
            }
            work.fold(folded, cx);
        });
    }
    /// Closes all groups, or opens them if one is closed.
    fn fold_all(&mut self, cx: &mut Context<Self>) {
        let groups = self.groups.iter().map(|group| group.key.clone());
        let all = groups.collect::<HashSet<_>>();
        self.work.update(cx, |work, cx| {
            let next = match work.folded.is_empty() {
                true => all,
                false => HashSet::new(),
            };
            work.fold(next, cx);
        });
    }

    fn rename(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.work.read(cx).task(id).cloned() else {
            return;
        };
        let (work, title) = (self.work.clone(), item.title.clone());
        let this = cx.entity().downgrade();
        let naming = cx.new(|cx| {
            let name = label("title", cx);
            let save = move |title: String, window: &mut Window, cx: &mut App| {
                let this = this.clone();
                let edit = super::changes::Edit {
                    title: Some(title),
                    ..Default::default()
                };
                work.update(cx, |work, cx| {
                    work.edit(&item, edit, window, cx, move |_, window, cx| {
                        window.defer(cx, move |window, cx| {
                            let _ = this.update(cx, |this, cx| this.end_naming(window, cx));
                        });
                    });
                });
            };
            Naming::new(self.work.clone(), &title, name, save, window, cx)
        });
        let heard = cx.subscribe_in(&naming, window, |this, _, _: &Left, window, cx| {
            this.end_naming(window, cx);
        });
        self.naming = Some((id.to_owned(), naming, heard));
        cx.notify();
    }
    fn end_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
    fn make(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let place = match &spot {
            Spot::In(group) => Place {
                path: self
                    .groups
                    .iter()
                    .find(|g| &g.key == group)
                    .map(|g| g.path.clone())
                    .unwrap_or_default(),
                ..Place::default()
            },
            Spot::Under(parent) => {
                self.folded.remove(parent);
                let line = self.lines.lines.iter().find(|line| {
                    let reckon::What::Row { stands, .. } = &line.what else {
                        return false;
                    };
                    self.work.read(cx).items[stands.item].id == *parent
                });
                let group = line.map(|line| self.groups[line.group].path.clone());
                Place {
                    path: group.unwrap_or_default(),
                    parent: Some(parent.clone()),
                    ..Place::default()
                }
            }
        };
        let work = self.work.clone();
        let making = cx.new(|cx| Making::new(work, true, move |_| place.clone(), window, cx));
        let heard = cx.subscribe(&making, |this, _, _: &Left, cx| {
            this.making = None;
            this.arrange(cx);
        });
        self.making = Some((spot, making, heard));
        self.arrange(cx);
    }
    /// Takes a task, or all that are chosen with it, to a group and before the one it was let go on.
    fn put(&mut self, id: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let Some(line) = self.lines.lines.get(line).cloned() else {
            return;
        };
        let before = match &line.what {
            reckon::What::Row { stands, .. } => Some(&work.items[stands.item])
                .filter(|item| item.kind == Kind::Task)
                .map(|item| item.id.clone()),
            _ => None,
        };
        let path = &self.groups[line.group].path;
        if !work.can_edit() || work.grouped_by("state") {
            return;
        }
        let visible: HashSet<_> = self
            .lines
            .rows
            .iter()
            .map(|(_, i)| &work.items[*i])
            .filter(|item| item.kind == Kind::Task)
            .map(|item| item.id.as_str())
            .collect();
        if !visible.contains(id) {
            return;
        }
        let ids = if work.selected.iter().any(|one| one == id) && !work.grouped_by("owner") {
            work.selected
                .iter()
                .filter(|task| visible.contains(task.as_str()))
                .cloned()
                .collect()
        } else {
            vec![id.to_owned()]
        };
        if before.as_ref().is_some_and(|id| ids.contains(id)) {
            return;
        }
        let put = match (work.view.sorts.is_empty(), before) {
            (false, _) => Put::Stay,
            (true, Some(before)) => Put::Before(before),
            (true, None) => Put::Last,
        };
        self.work.update(cx, |work, cx| {
            work.move_to_group(ids, path, put, window, cx)
        });
    }
}

impl Render for WorkTable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _fixed = sides::fixed();
        let paint = cx.paint();

        if !cx.has_active_drag() {
            self.over = None;
            self.before = None;
        }
        let is_empty = self.work.read(cx).items.is_empty();
        let table = cx.entity();
        let (scroll, _) = self.scrolled();
        let resizing = self
            .held
            .as_ref()
            .filter(|held| held.moved)
            .and_then(|held| {
                let Hold::Widen { field, width } = &held.hold else {
                    return None;
                };
                let index = self.columns.keys.iter().position(|key| key == field)?;
                let width = (width + f32::from(held.at.x - held.began.x))
                    .round()
                    .clamp(96., 480.);
                Some((self.columns.left(index, scroll) + width, width))
            });
        let edge = resizing
            .map(|(x, _)| x)
            .or_else(|| self.before.map(|index| self.columns.left(index, scroll)));
        let guide = edge.map(|x| {
            div()
                .absolute()
                .left(px(x - 1.))
                .top_0()
                .bottom_0()
                .w(px(3.))
                .bg(paint.primary)
        });
        let pixels = resizing.map(|(x, width)| {
            div()
                .absolute()
                .top(px(HEAD + 4.))
                .left(px((x - 40.).clamp(0., (self.room - 84.).max(0.))))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(4.))
                .text_size(px(12.))
                .bg(paint.primary)
                .text_color(paint.on_primary)
                .says(cx.text_with(
                    "projects.work.columnPixels",
                    &[("width", (width as i64).into())],
                ))
        });
        let body = match is_empty {
            true => self.draw_empty(window, cx),
            false => self.draw_rows(window, cx),
        };
        let head = self.draw_head(window, cx);
        let content = div()
            .relative()
            .w(px(self.columns.total.max(self.room)))
            .map(|content| match is_empty {
                true => content.pt(px(HEAD)),
                false => content.h(px(HEAD + self.lines.high)),
            })
            .children(body)
            .child(head);
        // The mouse is followed everywhere while something is held: also above and below the table.
        let follows = self.held.is_some().then(|| {
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    let moves = table.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.capture() {
                            moves.update(cx, |this, cx| this.drag(event, cx));
                        }
                    });
                    let drops = table.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase.capture() {
                            drops.update(cx, |this, cx| this.drop_held(event, window, cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        div()
            .text_left()
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .rounded(px(10.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .overflow_hidden()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_drag_move(cx.listener(Self::carry_task))
            .on_drop(cx.listener(|this, moves: &Moves, window, cx| {
                if let Some(over) = this.over.take() {
                    this.put(&moves.id, over, window, cx);
                }
            }))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                let is_used = this.writing.is_some() || this.cells.read(cx).is_open();
                if !is_used && this.range.take().is_some() {
                    cx.notify();
                }
            }))
            .child(wheeled(
                "work-wheel",
                &self.scroll,
                div()
                    .id("work-scroll")
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .child(content),
            ))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .scrollbar(&self.scroll, gpui_component::scroll::ScrollbarAxis::Both),
            )
            .children(self.draw_freeze(cx))
            .children(guide)
            .children(pixels)
            .children(follows)
            .child(measured(
                |this: &mut Self, size, cx| {
                    let room = f32::from(size.width);
                    let height = f32::from(size.height);
                    if (room - this.room).abs() > 0.5 || (height - this.window).abs() > 0.5 {
                        this.window = height;
                        this.room = room;
                        this.arrange(cx);
                    }
                },
                cx,
            ))
            .named("work-table")
    }
}
