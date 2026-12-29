//! The tasks of a project as cards in columns, by stage or by another field, and in lanes across them where the view
//! asks for that. The page's side is `WorkBoard.tsx`.

mod card;
mod lane;

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui::{
    AnyElement, App, Bounds, Context, DragMoveEvent, Entity, FocusHandle, IntoElement,
    KeyDownEvent, Pixels, Render, ScrollHandle, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    parts::{Pressed, measured, row, wheeled},
    sides,
};

use super::{
    Opens, Work,
    cells::{Cells, Due},
    changes::Edit,
    label,
    model::{COLORS, Choice, Group, Put},
    names::{Left, Making, Naming, summary},
    table::Moves,
    tone::{chevron, count, dot},
};
use crate::sources::Item;

type Rules = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

/// How many cards of a column are drawn before somebody asks for more.
const MOST: usize = 50;

/// A column of one lane: the lane, where the view has some, and the column.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Slot {
    lane: String,
    column: String,
}
/// One lane across the board. A board without them has one that says nothing of itself.
struct Lane {
    /// What it stands for, with all its tasks.
    head: Option<Group>,
    columns: Vec<Group>,
}
impl Lane {
    fn id(&self) -> &str {
        self.head.as_ref().map_or("", |head| &head.id)
    }
}
/// What a name is written for.
#[derive(Clone, PartialEq)]
enum Title {
    Task(String),
    /// A stage, or a new one where it says none, on this lane.
    Stage(String, Option<String>),
}
struct Writing {
    slot: Slot,
    /// Whether it stands above the cards, or below them.
    is_first: bool,
    form: Entity<Making>,
    _heard: Subscription,
}

pub struct Board {
    work: Entity<Work>,
    cells: Entity<Cells>,
    opens: Opens,
    rules: Rules,
    lanes: Vec<Lane>,
    /// What it is a board of. Another field or view leaves behind what was begun on it.
    stood: (String, String),
    folded: HashSet<String>,
    limits: HashMap<Slot, usize>,
    room: f32,
    window: f32,
    focus: FocusHandle,
    /// The card the keyboard is at.
    at: Option<String>,
    scroll: ScrollHandle,
    slots: HashMap<Slot, ScrollHandle>,
    /// Where each card was drawn, for what is let go between two.
    places: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// The cards that are on their way, and what they would come to stand before.
    moving: Vec<String>,
    target: Option<(Slot, Option<String>)>,
    naming: Option<(Title, Entity<Naming>, Subscription)>,
    writing: Option<Writing>,
    due: Option<(String, Entity<Due>, Subscription)>,
    _heard: Vec<Subscription>,
}
impl Board {
    pub fn new(
        work: Entity<Work>,
        opens: Opens,
        rules: impl Fn(Option<String>, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let cells = cx.new(|cx| Cells::new(work.clone(), cx));
        let mut board = Self {
            _heard: vec![
                cx.observe(&work, |this, _, cx| this.arrange(cx)),
                cx.observe(&cells, |_, _, cx| cx.notify()),
            ],
            work,
            cells,
            opens,
            rules: Rc::new(rules),
            lanes: vec![],
            stood: Default::default(),
            folded: HashSet::new(),
            limits: HashMap::new(),
            room: 0.,
            window: 900.,
            focus: cx.focus_handle().tab_stop(true),
            at: None,
            scroll: ScrollHandle::new(),
            slots: HashMap::new(),
            places: Rc::default(),
            moving: vec![],
            target: None,
            naming: None,
            writing: None,
            due: None,
        };
        board.arrange(cx);
        board
    }
    /// Sorts the tasks into the columns and lanes again.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let work = self.work.read(cx);
        let (view, model, by) = (&work.view, &work.model, work.group());
        let other = || label("ungrouped", cx);
        let columns = model.groups(&work.items, by, &view.hidden, true, other());
        let across = view.swimlane.as_deref().filter(|_| !work.items.is_empty());
        self.lanes = match across {
            None => vec![Lane {
                head: None,
                columns,
            }],
            Some(field) => {
                let hidden = if field == by { &view.hidden[..] } else { &[] };
                let lanes = model.groups(&work.items, field, hidden, false, other());
                let lane = |head: Group| {
                    let own = head.items.iter().copied().collect::<HashSet<_>>();
                    let columns = columns.iter().map(|column| {
                        let items = column.items.iter().copied();
                        Group {
                            items: items.filter(|item| own.contains(item)).collect(),
                            ..column.clone()
                        }
                    });
                    Lane {
                        columns: columns.collect(),
                        head: Some(head),
                    }
                };
                lanes.into_iter().map(lane).collect()
            }
        };
        let stood = (by.to_owned(), work.view.id.clone());
        if self.stood != stood {
            self.stood = stood;
            self.naming = None;
            self.writing = None;
        }
        cx.notify();
    }

    /// Whether the lanes, or the columns, are the people or the states: what is kept in Tasks and not here.
    fn is_kept_elsewhere(work: &Work) -> bool {
        matches!(work.view.swimlane.as_deref(), Some("owner" | "state"))
    }
    fn may_move(work: &Work, item: &Item) -> bool {
        let is_own = || item.editable && item.status == "open" && work.is_own(item);
        work.can_edit()
            && match work.group() {
                "state" => false,
                "owner" => is_own(),
                _ => true,
            }
    }
    /// Whether these may be put into a column: where the lanes cannot be changed here, only within their own.
    fn may_take(&self, ids: &[String], slot: &Slot, cx: &App) -> bool {
        let work = self.work.read(cx);
        let is_owner = work.group() == "owner";
        if is_owner && !work.model.person(&slot.column) {
            return false;
        }
        if !is_owner && !Self::is_kept_elsewhere(work) {
            return true;
        }
        let Some(lane) = self.lanes.iter().find(|lane| lane.id() == slot.lane) else {
            return false;
        };
        let has = |id: &String| {
            let mut all = lane.columns.iter().flat_map(|column| &column.items);
            all.any(|at| work.items[*at].id == *id)
        };
        ids.iter().all(has)
    }
    /// The cards that go along with this one.
    fn along(&self, id: &str, cx: &App) -> Vec<String> {
        let work = self.work.read(cx);
        let is_alone = !work.selected.iter().any(|one| one == id)
            || work.group() == "owner"
            || Self::is_kept_elsewhere(work);
        if is_alone {
            return vec![id.to_owned()];
        }
        let chosen = work.items.iter().map(|item| &item.id);
        chosen
            .filter(|id| work.selected.contains(id))
            .cloned()
            .collect()
    }
    fn stop(&mut self) {
        self.moving.clear();
        self.target = None;
    }
    /// Puts cards into a column, before another or at its end.
    fn put(
        &mut self,
        ids: Vec<String>,
        slot: &Slot,
        before: Option<String>,
        by_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop();
        cx.notify();
        let is_on_itself = before.as_ref().is_some_and(|before| ids.contains(before));
        if ids.is_empty() || is_on_itself || !self.may_take(&ids, slot, cx) {
            return;
        }
        let work = self.work.read(cx);
        let by = work.group().to_owned();
        let is_loop = |id: &String| !work.model.can_parent(id, &slot.column);
        if by == "parentTask" && ids.iter().any(is_loop) {
            return;
        }
        let put = match (work.view.sorts.is_empty(), before) {
            (false, _) => Put::Stay,
            (true, Some(before)) => Put::Before(before),
            (true, None) => Put::Last,
        };
        let is_plain = Self::is_kept_elsewhere(work) || by == "owner";
        let lane = work.view.swimlane.is_some() && !is_plain;
        let lane = lane.then(|| slot.lane.clone());
        let values = Some(slot.column.clone()).filter(|column| !column.is_empty());
        let values = values.into_iter().collect();
        let (board, first) = (cx.entity().downgrade(), ids[0].clone());
        self.work.update(cx, |work, cx| {
            work.change(
                ids,
                &by,
                values,
                put,
                lane,
                window,
                cx,
                move |_, window, _| {
                    if by_keys {
                        let show = move |_: &mut Window, cx: &mut App| {
                            let _ = board.update(cx, |board, cx| {
                                board.at = Some(first);
                                cx.notify();
                            });
                        };
                        window.on_next_frame(show);
                    }
                },
            );
        });
    }

    /// Where a card stands: its lane, its column and its place there.
    fn found(&self, id: &str, cx: &App) -> Option<(usize, usize, usize)> {
        let items = &self.work.read(cx).items;
        self.lanes.iter().enumerate().find_map(|(lane, across)| {
            let mut columns = across.columns.iter().enumerate();
            columns.find_map(|(column, group)| {
                let at = group.items.iter().position(|at| items[*at].id == id)?;
                Some((lane, column, at))
            })
        })
    }
    fn go_to(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal(&id, cx);
        self.at = Some(id);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    /// Scrolls until a card is to be seen.
    fn reveal(&self, id: &str, cx: &App) {
        let Some(place) = self.places.borrow().get(id).copied() else {
            return;
        };
        if let Some((lane, column, _)) = self.found(id, cx) {
            let slot = Slot {
                lane: self.lanes[lane].id().to_owned(),
                column: self.lanes[lane].columns[column].id.clone(),
            };
            if let Some(scroll) = self.slots.get(&slot) {
                bring(scroll, place, false);
            }
        }
        bring(&self.scroll, place, true);
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let is_alt = event.keystroke.modifiers.alt;
        let known = [
            "left", "right", "up", "down", "home", "end", "enter", "space", "f2",
        ];
        if !known.contains(&key) {
            return;
        }
        cx.stop_propagation();
        let here = self.at.as_deref().and_then(|id| self.found(id, cx));
        let work = self.work.read(cx);
        let id_of = |at: usize| work.items[at].id.clone();
        let Some((lane, column, at)) = here else {
            let mut columns = self.lanes.iter().flat_map(|lane| &lane.columns);
            let first = columns.find_map(|column| column.items.first().copied());
            if let Some(first) = first.map(id_of) {
                self.go_to(first, window, cx);
            }
            return;
        };
        let columns = &self.lanes[lane].columns;
        let items = &columns[column].items;
        let item = work.items[items[at]].clone();
        let slot = |column: usize| Slot {
            lane: self.lanes[lane].id().to_owned(),
            column: columns[column].id.clone(),
        };
        match key {
            "enter" | "space" => return (self.opens.clone())(&item, window, cx),
            "f2" => return self.rename(&item, window, cx),
            "home" => {
                let first = id_of(items[0]);
                return self.go_to(first, window, cx);
            }
            "end" => {
                let most = self.limits.get(&slot(column)).copied().unwrap_or(MOST);
                let last = id_of(items[items.len().min(most) - 1]);
                return self.go_to(last, window, cx);
            }
            _ => {}
        }
        let is_back = matches!(key, "left" | "up");
        let is_across = matches!(key, "left" | "right");
        let next = |at: usize, len: usize| match is_back {
            true => at.checked_sub(1),
            false => Some(at + 1).filter(|next| *next < len),
        };
        let (to, line) = if is_across {
            let is_shown = |at: &usize| {
                !work.folded.contains(&columns[*at].id)
                    && (is_alt || !columns[*at].items.is_empty())
            };
            let shown = (0..columns.len()).filter(is_shown).collect::<Vec<_>>();
            let here = shown.iter().position(|one| *one == column);
            let Some(to) = here.and_then(|here| next(here, shown.len())) else {
                return;
            };
            (shown[to], Some(at))
        } else {
            (column, next(at, items.len()))
        };
        let others = &columns[to].items;
        if !is_alt {
            let line = line.map(|line| line.min(others.len().saturating_sub(1)));
            if let Some(next) = line.and_then(|line| others.get(line)).copied().map(id_of) {
                self.go_to(next, window, cx);
            }
            return;
        }
        if !Self::may_move(work, &item) || work.is_busy(cx) {
            return;
        }
        let before = if is_across {
            others.get(at).copied().map(id_of)
        } else {
            let Some(line) = line.filter(|_| work.view.sorts.is_empty()) else {
                return;
            };
            let before = if is_back { line } else { line + 1 };
            others.get(before).copied().map(id_of)
        };
        let to = slot(to);
        self.put(vec![item.id], &to, before, true, window, cx);
    }

    /// Follows what is held over a column: where it would go, and past the edges what is hidden there.
    fn carry(&mut self, slot: &Slot, event: &DragMoveEvent<Moves>, cx: &mut Context<Self>) {
        let (at, column) = (event.event.position, event.bounds);
        let board = self.scroll.bounds();
        if !column.contains(&at) || !board.contains(&at) {
            if self.target.as_ref().is_some_and(|(there, _)| there == slot) {
                self.target = None;
                cx.notify();
            }
            return;
        }
        let creep = |at: Pixels, from: Pixels, to: Pixels| {
            super::creeps(f32::from(at), f32::from(from), f32::from(to))
        };
        let across = creep(at.x, board.left(), board.right());
        if across != 0. {
            pull(&self.scroll, across, 0.);
            cx.notify();
        }
        if let Some(scroll) = self.slots.get(slot) {
            let cards = scroll.bounds();
            let down = creep(at.y, cards.top(), cards.bottom());
            if down != 0. {
                pull(scroll, 0., down);
                cx.notify();
            }
        }
        let ids = match self.moving.is_empty() {
            true => vec![event.drag(cx).id.clone()],
            false => self.moving.clone(),
        };
        if !self.may_take(&ids, slot, cx) {
            self.target = None;
            return cx.notify();
        }
        let items = &self.work.read(cx).items;
        let group = self.lanes.iter().find(|lane| lane.id() == slot.lane);
        let group = group.and_then(|lane| lane.columns.iter().find(|one| one.id == slot.column));
        let places = self.places.borrow();
        let most = self.limits.get(slot).copied().unwrap_or(MOST);
        let mut cards = group.iter().flat_map(|group| group.items.iter().take(most));
        let before = cards.find_map(|card| {
            let id = &items[*card].id;
            let is_above = at.y < places.get(id)?.center().y;
            (is_above && !ids.contains(id)).then(|| id.clone())
        });
        drop(places);
        let target = Some((slot.clone(), before));
        if self.target != target {
            self.target = target;
            cx.notify();
        }
    }

    fn name(
        &mut self,
        what: Title,
        before: &str,
        words: SharedString,
        save: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.work.update(cx, |work, cx| work.fail(None, cx));
        let (work, board) = (self.work.clone(), cx.entity().downgrade());
        let save = move |name: String, window: &mut Window, cx: &mut App| {
            let _ = board.update(cx, |board, cx| save(board, name, window, cx));
        };
        let form = cx.new(|cx| Naming::new(work, before, words, save, window, cx));
        let heard = cx.subscribe_in(&form, window, |this, _, _: &Left, window, cx| {
            this.named(window, cx);
        });
        self.naming = Some((what, form, heard));
        cx.notify();
    }
    /// Takes the field of a name away, and gives the keyboard back.
    fn named(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
    /// What to do once a name is saved.
    fn left(cx: &Context<Self>) -> impl FnOnce(&mut Work, &mut Window, &mut Context<Work>) + use<> {
        let board = cx.entity().downgrade();
        move |_, window, cx| {
            window.defer(cx, move |window, cx| {
                let _ = board.update(cx, |board, cx| board.named(window, cx));
            });
        }
    }
    fn rename(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let may = item.editable && item.status == "open" && self.work.read(cx).can_edit();
        if !may {
            return;
        }
        self.at = Some(item.id.clone());
        let task = item.clone();
        let save = move |this: &mut Self, name, window: &mut Window, cx: &mut Context<Self>| {
            let edit = Edit {
                title: Some(name),
                ..Edit::default()
            };
            let left = Self::left(cx);
            this.work
                .update(cx, |work, cx| work.edit(&task, edit, window, cx, left));
        };
        let what = Title::Task(item.id.clone());
        self.name(what, &item.title, label("title", cx), save, window, cx);
    }
    /// Names a stage anew, or adds one.
    fn name_stage(
        &mut self,
        lane: &str,
        stage: Option<(String, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, before) = stage.unzip();
        let known = id.clone();
        let save =
            move |this: &mut Self, name: String, window: &mut Window, cx: &mut Context<Self>| {
                let mut table = (*this.work.read(cx).table).clone();
                let mut others = table.stages.iter();
                let same = |one: &Choice| one.name.to_lowercase() == name.to_lowercase();
                if others.any(|one| Some(&one.id) != known.as_ref() && same(one)) {
                    let words = label("duplicate", cx);
                    return this.work.update(cx, |work, cx| work.fail(Some(words), cx));
                }
                match &known {
                    Some(id) => {
                        let stage = table.stages.iter_mut().find(|stage| stage.id == *id);
                        if let Some(stage) = stage {
                            stage.name = name;
                        }
                    }
                    None => table.stages.push(Choice {
                        id: crate::bits::new_id(),
                        name,
                        color: COLORS[table.stages.len() % COLORS.len()].into(),
                    }),
                }
                let (left, is_new) = (Self::left(cx), known.is_none());
                let scroll = this.scroll.clone();
                this.work.update(cx, |work, cx| {
                    work.write(table, window, cx, move |work, window, cx| {
                        left(work, window, cx);
                        if is_new {
                            // The new column stands at the end.
                            window.on_next_frame(move |window, _| {
                                window.on_next_frame(move |window, _| {
                                    pull(&scroll, f32::from(scroll.max_offset().x), 0.);
                                    window.refresh();
                                });
                            });
                        }
                    });
                });
            };
        let what = Title::Stage(lane.to_owned(), id);
        let before = before.unwrap_or_default();
        self.name(what, &before, label("stage", cx), save, window, cx);
    }
    fn write(&mut self, slot: &Slot, is_first: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.work.update(cx, |work, cx| work.fail(None, cx));
        let (work, board, place) = (self.work.clone(), cx.entity().downgrade(), slot.clone());
        let put = move |cx: &App| {
            let first = board.upgrade().filter(|_| is_first);
            let before = first.and_then(|board| board.read(cx).first(&place, cx));
            super::changes::Place {
                group: place.column.clone(),
                path: vec![],
                lane: Some(place.lane.clone()).filter(|lane| !lane.is_empty()),
                parent: None,
                before,
            }
        };
        let form = cx.new(|cx| Making::new(work, false, put, window, cx));
        let heard = cx.subscribe(&form, |this, _, _: &Left, cx| {
            this.writing = None;
            cx.notify();
        });
        self.writing = Some(Writing {
            slot: slot.clone(),
            is_first,
            form,
            _heard: heard,
        });
        if let Some(scroll) = self.slots.get(slot).filter(|_| is_first) {
            scroll.set_offset(gpui::Point::default());
        }
        cx.notify();
    }
    /// The task that stands first in a column, unless the order is a sort's.
    fn first(&self, slot: &Slot, cx: &App) -> Option<String> {
        let work = self.work.read(cx);
        let lane = self.lanes.iter().find(|lane| lane.id() == slot.lane)?;
        let mut columns = lane.columns.iter();
        let first = *columns.find(|one| one.id == slot.column)?.items.first()?;
        let is_free = work.view.sorts.is_empty();
        is_free.then(|| work.items[first].id.clone())
    }

    fn draw_heading(&self, head: &Group, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let is_closed = self.folded.contains(&head.id);
        let items = head.items.iter().map(|at| &work.items[*at]);
        let items = items.collect::<Vec<_>>();
        let sum = work.view.aggregate.as_ref();
        let sum = sum.and_then(|_| summary(work, &items, false, cx));
        let id = head.id.clone();
        row()
            .id(SharedString::from(format!("lane {id}")))
            .relative()
            // It stays where it is while the columns move across.
            .left(-self.scroll.offset().x)
            .w(px(self.room))
            .min_h(px(42.))
            .px(px(12.))
            .py(px(4.))
            .gap(px(8.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .text_color(paint.on_surface)
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(head.name.clone())
            .aria_expanded(!is_closed)
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .child(chevron(!is_closed))
            .child(dot(&head.color, cx))
            .child(
                div()
                    .min_w_0()
                    .max_w(px((self.room * 0.45).min(280.)))
                    .truncate()
                    .child(cut(head.name.clone())),
            )
            .child(count(items.len().to_string(), cx))
            .children(sum)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.folded.remove(&id) {
                    this.folded.insert(id.clone());
                }
                cx.notify();
            }))
            .named(format!("lane {}", head.name))
            .into_any_element()
    }
}
/// Moves what scrolls by so much, as far as it goes.
fn pull(scroll: &ScrollHandle, across: f32, down: f32) {
    let (now, most) = (scroll.offset(), scroll.max_offset());
    let to = |now: Pixels, by: f32, most: Pixels| (now - px(by)).clamp(-most.abs(), px(0.));
    scroll.set_offset(gpui::point(
        to(now.x, across, most.x),
        to(now.y, down, most.y),
    ));
}
/// Scrolls as little as shows this place.
fn bring(scroll: &ScrollHandle, place: Bounds<Pixels>, is_across: bool) {
    let seen = scroll.bounds();
    let gap = |from: Pixels, to: Pixels, start: Pixels, end: Pixels| {
        let (before, after) = (from - start - px(8.), to - end + px(8.));
        f32::from(match (before < px(0.), after > px(0.)) {
            (true, _) => before,
            (_, true) => after,
            _ => px(0.),
        })
    };
    match is_across {
        true => pull(
            scroll,
            gap(place.left(), place.right(), seen.left(), seen.right()),
            0.,
        ),
        false => pull(
            scroll,
            0.,
            gap(place.top(), place.bottom(), seen.top(), seen.bottom()),
        ),
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _fixed = sides::fixed();
        let paint = cx.paint();
        self.window = f32::from(ows_ui::frame::inner(window).size.height);
        if !cx.has_active_drag() {
            self.stop();
        }
        self.places.borrow_mut().clear();
        for lane in &self.lanes {
            for column in &lane.columns {
                let slot = Slot {
                    lane: lane.id().to_owned(),
                    column: column.id.clone(),
                };
                self.slots.entry(slot).or_default();
            }
        }
        let is_plain = self.lanes.iter().all(|lane| lane.head.is_none());
        let is_empty = self.lanes.iter().all(|lane| lane.columns.is_empty());
        let empty = is_empty.then(|| {
            div()
                .p(px(24.))
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("projects.plan.noResults"))
        });
        let rows = (0..self.lanes.len()).map(|at| {
            let lane = &self.lanes[at];
            let head = lane.head.as_ref().map(|head| self.draw_heading(head, cx));
            let is_open = !self.folded.contains(lane.id()) || lane.head.is_none();
            let columns = is_open.then(|| self.draw_lane(at, window, cx));
            div().flex().flex_col().children(head).children(columns)
        });
        let rows = rows.collect::<Vec<_>>();
        let has_focus = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .relative()
            .w_full()
            .track_focus(&self.focus)
            .id("board")
            .text_left()
            .key_context("WorkBoard")
            .on_key_down(cx.listener(Self::key))
            .aria_label(label("board", cx))
            .child(measured(
                |this: &mut Self, size, cx| {
                    let room = f32::from(size.width);
                    if (this.room - room).abs() > 0.5 {
                        this.room = room;
                        cx.notify();
                    }
                },
                cx,
            ))
            .child(wheeled(
                "board-wheel",
                &self.scroll,
                div()
                    .id("board-scroll")
                    .w_full()
                    .map(|scroll| match is_plain {
                        true => scroll.overflow_x_scroll().min_h(px(320.)).pb(px(20.)),
                        false => scroll.overflow_scroll().max_h(px(self.window * 0.72)),
                    })
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .children(empty),
            ))
            // A shadow here would fill what the columns leave free, so the ring is a line around it.
            .when(has_focus && self.at.is_none(), |board| {
                let ring = div().absolute().inset(px(-2.)).rounded(px(10.));
                board.child(ring.border_2().border_color(paint.focus_ring))
            })
            .named("board")
    }
}
