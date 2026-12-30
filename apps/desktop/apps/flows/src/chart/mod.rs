//! The flowchart of a definition as the page draws it: cards one under the other, the paths of a choice in boxes, what
//! repeats in a frame, and a place between any two steps where one is put in. The editor and a run's page show the same
//! picture; only the editor changes it.

mod cards;
mod sequence;

use crate::{
    model::tree::{self, Kind, Node, STARTER, Slot, walk},
    words,
};
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Hsla, IntoElement, KeyDownEvent,
    Pixels, Point, Render, ScrollEvent, ScrollHandle, SharedString, Window, canvas, div, point,
    prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides,
    palette::Paint,
    parts::{column, row, symbol},
    sides,
};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// What the person did on the chart.
#[derive(Clone, Debug)]
pub enum Act {
    Select(String),
    /// To put a step in at a place.
    Insert(Slot),
    Move(String, Slot),
    Remove(String),
}

/// How a step went in a run, or what is wrong with it.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub label: SharedString,
    pub kind: String,
}
#[derive(Clone, Debug, Default)]
pub struct Face {
    pub line: SharedString,
    /// A line of its own under the first, such as what an approval asks.
    pub note: SharedString,
    pub state: Option<State>,
    /// The paths a run took here, by the names of their cases.
    pub taken: Vec<String>,
    /// An error keeps the flow from being turned on; the rest are advice.
    pub problem: Option<Problem>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub error: bool,
    pub said: SharedString,
}

/// Where the cards stand, from the corner of all that is scrolled.
type Places = Rc<RefCell<HashMap<String, Bounds<Pixels>>>>;

pub struct Chart {
    nodes: Vec<Node>,
    /// The values the flow asks for, which its conditions name.
    asked: Value,
    starter: (&'static str, SharedString),
    faces: HashMap<String, Face>,
    folded: HashSet<String>,
    /// A choice deep in others stands alone, under the way that leads to it.
    alone: Option<String>,
    places: Places,
    /// The card that comes into view as soon as it is known where it stands.
    wanted: Rc<RefCell<Option<String>>>,
    selected: Option<String>,
    inserting: Option<Slot>,
    /// Whether steps are put in, moved and taken out here.
    pub editable: bool,
    zoom: f32,
    scroll: ScrollHandle,
    /// How high the whole chart is.
    high: Rc<RefCell<Pixels>>,
    focus: FocusHandle,
}
impl EventEmitter<Act> for Chart {}
impl Focusable for Chart {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A card on its way to another place.
#[derive(Clone)]
struct Carried {
    pointer: String,
    icon: &'static str,
    title: SharedString,
}
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        row()
            .gap(px(8.))
            .px(px(12.))
            .h(px(40.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.primary)
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .shadow_md()
            .child(symbol(self.icon).size(px(18.)))
            .says(self.title.clone())
    }
}

const LEAST: f32 = 0.3;
const MOST: f32 = 1.5;
/// The least an overview of a long flow is drawn at.
const FARTHEST: f32 = 0.1;

impl Chart {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            nodes: vec![],
            asked: Value::Null,
            starter: ("play_arrow", SharedString::default()),
            faces: HashMap::new(),
            folded: HashSet::new(),
            alone: None,
            places: Places::default(),
            wanted: Rc::default(),
            selected: None,
            inserting: None,
            editable: false,
            zoom: 1.,
            scroll: ScrollHandle::new(),
            high: Rc::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn show(
        &mut self,
        definition: &Value,
        event: Option<&str>,
        faces: HashMap<String, Face>,
        cx: &mut Context<Self>,
    ) {
        self.nodes = tree::read(definition);
        self.asked = words::asked_for(definition).clone();
        self.starter = (
            words::starter_icon(definition),
            words::starter_title(definition, event, cx),
        );
        self.faces = faces;
        self.places.borrow_mut().clear();
        cx.notify();
    }

    /// Marks a step and brings it into view, out of any choice that is folded over it.
    pub fn select(&mut self, pointer: Option<String>, cx: &mut Context<Self>) {
        if self.selected == pointer {
            return;
        }
        if let Some(pointer) = &pointer {
            self.folded
                .retain(|folded| !pointer.starts_with(&format!("{folded}/")));
            self.bring(pointer);
        }
        self.selected = pointer;
        cx.notify();
    }
    pub fn insert_at(&mut self, slot: Option<Slot>, cx: &mut Context<Self>) {
        self.inserting = slot;
        cx.notify();
    }

    fn bring(&self, pointer: &str) {
        let at = self.places.borrow().get(pointer).copied();
        match at {
            Some(at) => into_view(&self.scroll, at),
            None => *self.wanted.borrow_mut() = Some(pointer.to_owned()),
        }
    }

    pub fn zoom(&self) -> i64 {
        (self.zoom * 100.).round() as i64
    }
    pub fn zoom_by(&mut self, steps: i32, cx: &mut Context<Self>) {
        let tens = (self.zoom * 10.).round() + steps as f32;
        self.zoom_to(tens / 10., cx);
    }
    fn zoom_to(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let zoom = zoom.clamp(LEAST, MOST);
        let seen = self.scroll.bounds().size;
        let offset = self.scroll.offset();
        // What is in the middle of the window stays there.
        let ratio = zoom / self.zoom;
        let kept =
            |offset: Pixels, room: Pixels| (offset * ratio - room / 2. * (ratio - 1.)).min(px(0.));
        self.scroll.set_offset(point(
            kept(offset.x, seen.width),
            kept(offset.y, seen.height),
        ));
        self.zoom = zoom;
        self.places.borrow_mut().clear();
        cx.notify();
    }
    /// Shows the whole chart, as large as it can be.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        let (seen, high) = (self.scroll.bounds().size.height, *self.high.borrow());
        if seen <= px(0.) || high <= px(0.) {
            return;
        }
        let part = (seen - px(32.)) / high * self.zoom;
        self.zoom = ((part * 100.).floor() / 100.).clamp(FARTHEST, 1.);
        self.scroll.set_offset(Point::default());
        self.places.borrow_mut().clear();
        cx.notify();
    }

    pub fn fold(&mut self, pointer: &str, cx: &mut Context<Self>) {
        if !self.folded.remove(pointer) {
            self.folded.insert(pointer.to_owned());
            // A step is not put in where nobody sees it.
            let hidden = |slot: &Slot| slot.sequence.starts_with(&format!("{pointer}/"));
            if self.inserting.as_ref().is_some_and(hidden) {
                cx.emit(Act::Select(pointer.to_owned()));
            }
        }
        self.places.borrow_mut().clear();
        cx.notify();
    }
    /// Shows a choice alone, or the whole flow around it again.
    fn enter(&mut self, pointer: &str, whole: bool, cx: &mut Context<Self>) {
        self.alone = (!whole).then(|| pointer.to_owned());
        self.folded.remove(pointer);
        self.places.borrow_mut().clear();
        cx.emit(Act::Select(pointer.to_owned()));
        cx.notify();
    }

    /// How many steps stand in the sequence of a step.
    fn beside(&self, slot: &Slot) -> usize {
        if slot.sequence == tree::ROOT {
            return self.nodes.len();
        }
        let all = walk(&self.nodes);
        let mut inside = all.iter().flat_map(|node| node.inside());
        let steps = inside.find(|(at, _)| *at == slot.sequence);
        steps.map_or(0, |(_, steps)| steps.len())
    }

    /// The choices a step stands in, from the outermost, each with the path that leads on.
    fn trail(&self, pointer: &str) -> Vec<(&Node, &tree::Path)> {
        trail(&self.nodes, pointer)
    }
    /// The choice that is shown alone, if any.
    fn shown_alone(&self) -> Option<&Node> {
        let (entered, selected) = (self.alone.as_deref(), self.selected.as_deref());
        alone(&self.nodes, entered, selected).filter(|_| self.editable)
    }

    fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let secondary = modifiers.secondary(cx);
        let from = self.selected.clone();
        let steps = from.as_ref().filter(|from| *from != STARTER).cloned();
        let direction = match key {
            "up" => (0., -1.),
            "down" => (0., 1.),
            "left" => (-1., 0.),
            "right" => (1., 0.),
            _ => (0., 0.),
        };
        if direction != (0., 0.) && !secondary {
            if modifiers.alt {
                let (true, Some(pointer)) = (self.editable && direction.1 != 0., steps) else {
                    return;
                };
                let slot = tree::slot(&pointer);
                let index = if direction.1 < 0. {
                    slot.index.checked_sub(1)
                } else {
                    (slot.index + 1 < self.beside(&slot)).then_some(slot.index + 2)
                };
                if let Some(index) = index {
                    cx.emit(Act::Move(pointer, Slot { index, ..slot }));
                }
            } else {
                let next = match &from {
                    Some(from) => towards(&self.places.borrow(), from, direction),
                    None => Some(STARTER.to_owned()),
                };
                if let Some(next) = next {
                    cx.emit(Act::Select(next));
                }
            }
        } else if secondary && matches!(key, "=" | "+") {
            self.zoom_by(1, cx);
        } else if secondary && key == "-" {
            self.zoom_by(-1, cx);
        } else if secondary && key == "0" {
            self.fit(cx);
        } else if self.editable && matches!(key, "delete" | "backspace") {
            if let Some(pointer) = steps {
                cx.emit(Act::Remove(pointer));
            }
        } else if self.editable && matches!(key, "a" | "insert") && !secondary {
            // After the marked step, and at the start of the flow after what starts it.
            let slot = match steps {
                Some(pointer) => {
                    let slot = tree::slot(&pointer);
                    Slot {
                        index: slot.index + 1,
                        ..slot
                    }
                }
                None => tree::slot(""),
            };
            cx.emit(Act::Insert(slot));
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn scrolled(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.secondary(cx) {
            return;
        }
        let turned = event.delta.pixel_delta(window.line_height()).y / px(1.);
        self.zoom_to(self.zoom * (1. + turned / 400.), cx);
        cx.stop_propagation();
    }
}

fn trail<'a>(nodes: &'a [Node], pointer: &str) -> Vec<(&'a Node, &'a tree::Path)> {
    let choices = walk(nodes).into_iter();
    choices
        .filter_map(|node| {
            let Kind::Branch(_, paths) = &node.kind else {
                return None;
            };
            let leads = |path: &&tree::Path| pointer.starts_with(&format!("{}/", path.sequence));
            Some((node, paths.iter().find(leads)?))
        })
        .collect()
}
/// The choice that was entered, or the one around a chosen step that lies too deep to be drawn in the whole. A choice
/// of the flow's own sequence is never alone: the whole shows it.
fn alone<'a>(nodes: &'a [Node], entered: Option<&str>, selected: Option<&str>) -> Option<&'a Node> {
    let within = |one: &str, of: &str| one == of || one.starts_with(&format!("{of}/"));
    // Whoever chooses a step outside of it has left it.
    let entered = entered.filter(|alone| selected.is_none_or(|one| within(one, alone)));
    let mut around = selected.map(|one| trail(nodes, one)).unwrap_or_default();
    around.retain(|(node, _)| entered.is_none_or(|alone| within(&node.pointer, alone)));
    let alone = match around.last().filter(|_| around.len() > 2) {
        Some((node, _)) => *node,
        None => walk(nodes)
            .into_iter()
            .find(|node| Some(node.pointer.as_str()) == entered)?,
    };
    (!trail(nodes, &alone.pointer).is_empty()).then_some(alone)
}

/// The nearest card in a direction, for the arrow keys. The way there counts double across it.
fn towards(
    places: &HashMap<String, Bounds<Pixels>>,
    from: &str,
    (right, down): (f32, f32),
) -> Option<String> {
    let start = places.get(from)?.center();
    let away = |at: &Bounds<Pixels>| {
        let (x, y) = (
            (at.center().x - start.x) / px(1.),
            (at.center().y - start.y) / px(1.),
        );
        let (along, across) = if down == 0. {
            (x * right, y)
        } else {
            (y * down, x)
        };
        (along > 1.).then_some(along + 2. * across.abs())
    };
    places
        .iter()
        .filter_map(|(pointer, at)| Some((away(at)?, pointer)))
        .min_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, pointer)| pointer.clone())
}

/// Scrolls no more than it takes to see a card.
fn into_view(scroll: &ScrollHandle, at: Bounds<Pixels>) {
    let (seen, mut offset) = (scroll.bounds().size, scroll.offset());
    let within = |offset: &mut Pixels, start: Pixels, length: Pixels, room: Pixels| {
        if start + *offset < px(16.) {
            *offset = px(16.) - start;
        } else if start + length + *offset > room - px(16.) {
            *offset = (room - px(16.) - start - length).max(px(16.) - start);
        }
        *offset = (*offset).min(px(0.));
    };
    within(&mut offset.y, at.origin.y, at.size.height, seen.height);
    if at.size.width < seen.width {
        within(&mut offset.x, at.origin.x, at.size.width, seen.width);
    }
    scroll.set_offset(offset);
}

pub fn state_colors(kind: &str, paint: &Paint) -> (Hsla, Hsla) {
    match kind {
        "done" => (paint.success_container, paint.on_success_container),
        "failed" | "confirm" => (paint.error_container, paint.on_error_container),
        "waiting" | "running" | "retrying" | "queued" | "preview" => {
            (paint.secondary_container, paint.on_secondary_container)
        }
        _ => (paint.surface_container, paint.on_surface_variant),
    }
}

impl Render for Chart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _fixed = sides::fixed();
        let paint = cx.paint();
        let room = self.scroll.bounds().size.width;
        // How much there is of what is measured as on the page: at a smaller scale as much, only smaller.
        let narrow = room > px(0.) && room <= px(660.);
        let zoom = self.zoom;
        let at = |length: f32| px(length * zoom);
        let around = if narrow { 16. } else { 24. };
        // Before the first drawing nobody knows, and there is room.
        let wide = match room > px(0.) {
            true => room / px(1.) - 2. * around,
            false => f32::MAX,
        };
        let whole = self.whole(narrow, wide, cx);
        let high = self.high.clone();
        let measured = canvas(
            move |bounds, _, _| *high.borrow_mut() = bounds.size.height,
            |_, (), _, _| {},
        );
        div()
            .id("chart")
            .text_left()
            .key_context("Chart")
            .track_focus(&self.focus)
            .tab_index(0)
            .relative()
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            .bg(paint.surface_container)
            .on_key_down(cx.listener(Self::pressed))
            .on_scroll(cx.listener(Self::scrolled))
            .on_pinch(cx.listener(|this, event: &gpui::PinchEvent, _, cx| {
                this.zoom_to(this.zoom * (1. + event.delta), cx);
            }))
            .child(
                row()
                    .items_start()
                    .justify_center()
                    .min_w_full()
                    .when(zoom > 1., |all| all.w(room * zoom))
                    .child(
                        column()
                            .relative()
                            .flex_none()
                            .items_center()
                            .w(if zoom == 1. || room <= px(0.) {
                                gpui::relative(1.)
                            } else {
                                gpui::DefiniteLength::from(room * zoom)
                            })
                            .px(at(around))
                            .pt(at(12.))
                            .pb(at(32.))
                            .child(measured.absolute().size_full())
                            .child(whole),
                    ),
            )
            .named("chart")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{bounds, size};

    #[test]
    fn the_arrows_find_the_next_card() {
        let card = |x: f32, y: f32| bounds(point(px(x), px(y)), size(px(200.), px(64.)));
        let places = HashMap::from([
            (STARTER.to_owned(), card(0., 0.)),
            ("choice".to_owned(), card(0., 100.)),
            ("yes".to_owned(), card(-110., 250.)),
            ("no".to_owned(), card(110., 250.)),
        ]);
        let next = |from, direction| towards(&places, from, direction);
        assert_eq!(next("choice", (0., -1.)).as_deref(), Some(STARTER));
        assert_eq!(next("yes", (1., 0.)).as_deref(), Some("no"));
        assert_eq!(next("no", (0., -1.)).as_deref(), Some("choice"));
        assert_eq!(next(STARTER, (0., 1.)).as_deref(), Some("choice"));
        assert_eq!(next(STARTER, (0., -1.)), None);
    }

    #[test]
    fn a_choice_deep_inside_others_is_shown_alone() {
        let mut definition = serde_json::json!({ "do": [] });
        // Four choices, each in the first path of the one before.
        let mut slot = tree::slot("");
        let mut choices = vec![];
        for _ in 0..4 {
            let paths = ("Yes", "No");
            let (name, task) = tree::control(&definition, tree::Control::Choice, None, paths);
            let choice = tree::insert(&mut definition, &slot, &name, task).unwrap();
            let nodes = tree::read(&definition);
            let node = walk(&nodes).into_iter().find(|one| one.pointer == choice);
            let Some(Kind::Branch(_, paths)) = node.map(|node| &node.kind) else {
                panic!("no choice at {choice}");
            };
            slot.sequence = paths[0].sequence.clone();
            slot.index = 0;
            choices.push(choice);
        }
        let nodes = tree::read(&definition);
        let [first, second, third, last] = [0, 1, 2, 3].map(|at| choices[at].as_str());
        let shown =
            |entered, selected| alone(&nodes, entered, selected).map(|node| node.pointer.as_str());
        assert_eq!(trail(&nodes, last).len(), 3);
        assert_eq!(shown(None, None), None);
        assert_eq!(shown(None, Some(third)), None, "the whole still shows it");
        assert_eq!(shown(None, Some(last)), Some(third));
        assert_eq!(shown(Some(second), Some(third)), Some(second));
        assert_eq!(shown(Some(second), Some(first)), None, "it was left");
        assert_eq!(
            shown(Some(first), Some(first)),
            None,
            "nothing is around it"
        );
    }
}
