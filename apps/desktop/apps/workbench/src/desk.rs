//! The person's desk: widgets of every app on a grid, which they arrange, on a ground they choose. What is inside of a
//! widget is its app's (`ows_ui::desk`); what is around it, its place, its size, its card and its menu, is here. The
//! page's side is `modules/workbench/client/desk/Desk.tsx`.

mod gallery;
mod hold;
mod looks;
mod pick;
pub mod rhythm;
mod scene;
mod state;

use crate::{held::waits_for_me, rows::bar};
use gpui::{
    Anchor, Animation, AnimationExt, AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context,
    Div, Entity, FocusHandle, FontWeight, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Role, ScrollHandle, SharedString, Stateful, Subscription, Window, canvas, div, prelude::*, px,
};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
pub use hold::margin;
use hold::{Held, Motion, grid_of};
use ows_ui::{
    Calls, Loaded, Named, News, Paints, Route, Sides, When, Words, Workspace,
    cut::cut,
    desk::{
        Frame, Grid, Laid, Put, Size, Step, Widget, card, edge, ground, moved, place_all,
        reordered, resized, round, scaled, step, widget,
    },
    look::over,
    open,
    parts::{
        base_button, button, check, column, failed, glyph, measured, menu_danger, menu_item,
        menu_line, raised, resting, row, symbol, waiting,
    },
    said::{self, Kind, Said},
    tip::Tip,
};
use scene::{Glass, Picture, Scenes, Under};
use state::{CALM, Declared, Keep, Kept, Look, State, puts};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// How high the menu of a widget is at most.
const MENU: f32 = 310.;
/// How much larger the widget in the hand is.
const HELD: f32 = 1.02;
/// The offer to put the desk back, of which there is one at a time.
const UNDO: &str = "workbench-desk";
/// A desk that was left for so long is read again by its widgets when the person comes back.
const AWAY: Duration = Duration::from_secs(120);
/// How long the edge of the cards takes to grow quiet once the desk is arranged: the pack's `motion.duration.long`.
const SHOWS: Duration = Duration::from_millis(350);
/// For so long the word about a widget that was added is there, and says it when that one turns out to have nothing.
const NEW: Duration = Duration::from_secs(9);

/// A widget as it stands on the desk.
struct Tile {
    id: String,
    frame: Frame,
    laid: Box<dyn Laid>,
    focus: FocusHandle,
    motion: Motion,
    /// It has a place now. One with nothing to show has none.
    stands: bool,
    _heard: Subscription,
}

pub struct Desk {
    window: AnyWindowHandle,
    focus: FocusHandle,
    edit: FocusHandle,
    scroll: ScrollHandle,
    state: Loaded<State>,
    keep: Keep,
    tiles: Vec<Tile>,
    /// How wide the page is. Nothing stands on it until that is known.
    room: f32,
    /// How wide its window is, which is what the page goes by for its margins and for what its head has room for.
    wide: f32,
    /// The width the cards were last placed for.
    placed: f32,
    /// How many rows there are.
    rows: usize,
    editing: bool,
    held: Option<Held>,
    /// Where the held one will stand once it is let go.
    landing: Option<[f32; 4]>,
    /// The widget whose menu is open.
    menu: Option<String>,
    /// What was added last, how the desk was before, and when.
    added: Option<(String, Look, Instant)>,
    /// Someone waits for the person's decision about what they answer for.
    waiting: bool,
    scenes: Entity<Scenes>,
    glass: Option<Glass>,
    under: Under,
    board: Rc<Cell<Bounds<Pixels>>>,
    /// Which widget the focus goes to once it is drawn, or the button that arranges the desk.
    next: Option<Option<String>>,
    left: Option<Instant>,
    _heard: Vec<Subscription>,
}

impl Desk {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scenes = cx.new(|_| Scenes::default());
        let hub = Workspace::hub(cx);
        let heard = vec![
            cx.observe(&scenes, |_, _, cx| cx.notify()),
            cx.subscribe(&hub, |this, _, news, cx| match news {
                News::Event(event) if event.kind == "workbench.desk.changed" => {
                    this.heard(event.data["version"].as_i64(), cx);
                }
                News::Reread => this.heard(None, cx),
                _ => {}
            }),
            cx.follow(
                &["workspace.request.", "organization."],
                Self::look_for_duties,
            ),
        ];
        let mut this = Self {
            window: window.window_handle(),
            focus: cx.focus_handle(),
            edit: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            state: Loaded::Waiting,
            keep: Keep::default(),
            tiles: vec![],
            room: 0.,
            wide: 0.,
            placed: 0.,
            rows: 0,
            editing: false,
            held: None,
            landing: None,
            menu: None,
            added: None,
            waiting: false,
            scenes,
            glass: None,
            under: Under::default(),
            board: Rc::default(),
            next: None,
            left: None,
            _heard: heard,
        };
        this.read(cx);
        this.look_for_duties(cx);
        this
    }

    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }
    pub fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown {
            self.left = Some(Instant::now());
        } else if self.left.take().is_some_and(|left| left.elapsed() >= AWAY) {
            for tile in &self.tiles {
                tile.laid.back(window, cx);
            }
            self.look_for_duties(cx);
        }
    }
    fn look_for_duties(&mut self, cx: &mut Context<Self>) {
        let has = |module| Workspace::of(cx).has(module);
        let (requests, groups) = (has("authorization"), has("organization"));
        cx.work(
            move |api| waits_for_me(requests, groups, &api),
            |this, waits, cx| {
                this.waiting = waits;
                cx.notify();
            },
        );
    }

    fn grid(&self) -> Grid {
        grid_of(self.room, self.wide)
    }
    fn declared(&self, id: &str) -> Option<&Declared> {
        let available = &self.state.ready()?.available;
        available.iter().find(|one| one.id == id)
    }
    /// The widgets that can be shown: the server offers them, and this client draws them.
    fn known(&self) -> Vec<(Declared, Widget)> {
        let available = self.state.ready().map(|state| &state.available);
        let known = available.into_iter().flatten();
        known
            .filter_map(|one| Some((one.clone(), widget(&one.id)?)))
            .collect()
    }
    fn sizes(&self, id: &str) -> Vec<Size> {
        self.declared(id)
            .map(|one| one.sizes.clone())
            .unwrap_or_default()
    }
    /// What is on the desk, in its order, also what has nothing to show now.
    fn order(&self) -> Vec<Put> {
        let Some(state) = self.state.ready() else {
            return vec![];
        };
        let mut order = puts(&state.widgets);
        order.retain(|(id, _)| self.declared(id).is_some() && widget(id).is_some());
        order
    }
    /// It keeps listening for something to show, and leaves its place to the others until then.
    fn is_empty(&self, id: &str, cx: &App) -> bool {
        let tile = self.tiles.iter().find(|tile| tile.id == id);
        tile.is_some_and(|tile| tile.laid.is_empty(cx))
    }
    /// What is seen of it.
    fn seen(&self, cx: &App) -> Vec<Put> {
        let mut order = self.order();
        order.retain(|(id, _)| !self.is_empty(id, cx));
        order
    }

    /// Brings every widget to its place and its size, and makes those that are new.
    fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (grid, order) = (self.grid(), self.order());
        let at_once = self.placed != self.room;
        self.placed = self.room;
        self.tiles
            .retain(|tile| order.iter().any(|(id, _)| *id == tile.id));
        for (id, size) in &order {
            let Some(widget) = widget(id) else {
                continue;
            };
            let frame = grid.frame(&widget, *size, false);
            if let Some(tile) = self.tiles.iter_mut().find(|tile| tile.id == *id) {
                if tile.frame != frame {
                    tile.frame = frame;
                    tile.laid.frame(frame, window, cx);
                }
                continue;
            }
            let laid = (widget.view)(frame, window, cx);
            let this = cx.weak_entity();
            let heard = laid.watch(
                Box::new(move |cx| {
                    let _ = this.update(cx, |_, cx| cx.notify());
                }),
                cx,
            );
            self.tiles.push(Tile {
                id: id.clone(),
                frame,
                laid,
                focus: cx.focus_handle(),
                motion: Motion::new([0.; 4]),
                stands: false,
                _heard: heard,
            });
        }
        let held = self.held.as_ref().filter(|held| held.begun);
        let seen = held.map_or_else(|| self.seen(cx), |held| held.order.clone());
        let (spots, rows) = place_all(&seen, grid.columns);
        self.rows = rows;
        let spot = |id: &str| {
            let at = seen.iter().position(|(one, _)| one == id)?;
            Some(grid.bounds(spots[at]))
        };
        self.landing = held.and_then(|held| spot(&held.id));
        for tile in &mut self.tiles {
            let at = spot(&tile.id);
            if let Some(at) = at {
                // One that was not there comes to its place at once, and does not fly in from the corner.
                tile.motion.go(at, at_once || !tile.stands);
            }
            tile.stands = at.is_some();
        }
        self.say_it_waits(window, cx);
    }

    /// What was added has nothing to show yet: the word about it says so.
    fn say_it_waits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, before, _)) = self.added.take_if(|(id, _, since)| {
            since.elapsed() > NEW
                || self
                    .tiles
                    .iter()
                    .any(|tile| tile.id == *id && tile.laid.is_empty(cx))
        }) else {
            return;
        };
        if self.is_empty(&id, cx) {
            let said = cx.text_with(
                "workbench.desk.hidden",
                &[("widget", name_of(&id, cx).into())],
            );
            let this = cx.entity();
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| this.done(said, before, None, window, cx));
            });
        }
    }

    /// Another order or other sizes. An older offer to undo would take this back too, so it goes.
    fn change(&mut self, widgets: Vec<Put>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(look) = self.look() else {
            return;
        };
        self.added = None;
        said::over(UNDO, window, cx);
        self.set(Look { widgets, ..look }, window, cx);
    }
    fn look(&self) -> Option<Look> {
        self.state.ready().map(State::look)
    }
    /// Says what was done, and offers to put back the whole desk as it was before. The focus then goes to the widget
    /// that it was about, where that is seen.
    fn done(
        &self,
        said: SharedString,
        before: Look,
        about: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        Said::new(Kind::Done, said)
            .only(UNDO)
            .action(cx.text("workbench.desk.undo"), move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.added = None;
                    this.set(before.clone(), window, cx);
                    this.next = Some(about.clone());
                });
            })
            .say(window, cx);
    }
    /// The widgets that are seen stand in another order.
    fn reorder(&mut self, seen: &[Put], id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(before) = self.look() else {
            return;
        };
        self.change(reordered(&before.widgets, seen), window, cx);
        // The grid fills earlier gaps: what is said is the position that people see.
        let (spots, _) = place_all(seen, self.grid().columns);
        let Some(here) = seen.iter().position(|(one, _)| one == id) else {
            return;
        };
        let before_it =
            |spot: &&ows_ui::desk::Spot| (spot.y, spot.x) < (spots[here].y, spots[here].x);
        let position = 1 + spots.iter().filter(before_it).count();
        let given = [
            ("widget", name_of(id, cx).into()),
            ("position", position.into()),
            ("count", seen.len().into()),
        ];
        let said = cx.text_with("workbench.desk.moved", &given);
        self.done(said, before, Some(id.to_owned()), window, cx);
    }
    fn step(&mut self, id: &str, later: bool, window: &mut Window, cx: &mut Context<Self>) {
        let seen = self.seen(cx);
        if let Some(step) = step(&seen, id, self.grid().columns, later) {
            self.reorder(&moved(&seen, id, step.to), id, window, cx);
        }
    }
    fn size(&mut self, id: &str, size: Size, window: &mut Window, cx: &mut Context<Self>) {
        let Some(before) = self.look() else {
            return;
        };
        self.change(resized(&before.widgets, id, size), window, cx);
        let given = [
            ("widget", name_of(id, cx).into()),
            ("size", size_name(size, cx).into()),
        ];
        let said = cx.text_with("workbench.desk.sized", &given);
        self.done(said, before, Some(id.to_owned()), window, cx);
    }
    fn remove(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(before) = self.look() else {
            return;
        };
        let seen = self.seen(cx);
        let at = seen.iter().position(|(one, _)| one == id);
        let beside = at.and_then(|at| seen.get(at + 1).or(at.checked_sub(1).map(|at| &seen[at])));
        let mut left = before.widgets.clone();
        left.retain(|(one, _)| one != id);
        self.change(left, window, cx);
        self.next = Some(beside.map(|(id, _)| id.clone()));
        let name = [("widget", name_of(id, cx).into())];
        let said = cx.text_with("workbench.desk.removed", &name);
        self.done(said, before, Some(id.to_owned()), window, cx);
    }
    /// Puts a widget on the desk, or shows it in another size.
    fn put(&mut self, id: &str, size: Size, window: &mut Window, cx: &mut Context<Self>) {
        if self.order().iter().any(|(one, _)| one == id) {
            self.size(id, size, window, cx);
        } else if let Some(before) = self.look() {
            let mut widgets = before.widgets.clone();
            widgets.push((id.to_owned(), size));
            self.change(widgets, window, cx);
            let name = [("widget", name_of(id, cx).into())];
            let said = cx.text_with("workbench.desk.added", &name);
            self.done(said, before.clone(), None, window, cx);
            self.added = Some((id.to_owned(), before, Instant::now()));
        }
        self.next = Some(self.editing.then(|| id.to_owned()));
        self.bring(id.to_owned(), cx);
    }
    /// Scrolls to a widget once it has its place.
    fn bring(&self, id: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(60))
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(tile) = this.tiles.iter().find(|tile| tile.id == id) else {
                    return;
                };
                let [_, y, _, high] = tile.motion.at(Instant::now() + Duration::from_secs(1));
                let (view, board) = (this.scroll.bounds(), this.board.get());
                let (top, foot) = (board.top() + px(y - 20.), board.top() + px(y + high + 20.));
                let by = if top < view.top() {
                    view.top() - top
                } else if foot > view.bottom() {
                    view.bottom() - foot
                } else {
                    return;
                };
                let mut to = this.scroll.offset();
                to.y = (to.y + by).clamp(-this.scroll.max_offset().y, px(0.));
                this.scroll.set_offset(to);
                cx.notify();
            });
        })
        .detach();
    }

    fn arrange_by_hand(&mut self, editing: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = editing;
        self.menu = None;
        if !editing {
            self.let_go(false, window, cx);
        }
        self.edit.focus(window, cx);
        cx.notify();
    }
    fn on_escape(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" || !self.editing {
            return;
        }
        cx.stop_propagation();
        if self.held.is_some() {
            self.let_go(false, window, cx);
        } else {
            self.arrange_by_hand(false, window, cx);
        }
    }
    /// The keys of a widget while the desk is arranged.
    fn on_key(
        &mut self,
        id: &str,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = event.keystroke.modifiers;
        if !self.editing || self.held.is_some() || keys.platform || keys.control || keys.alt {
            return;
        }
        match event.keystroke.key.as_str() {
            "right" | "down" => self.step(id, true, window, cx),
            "left" | "up" => self.step(id, false, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// What the desk stands on: none where that is the clean ground, or the picture is still on its way.
    fn stand_on(&mut self, cx: &mut Context<Self>) -> Option<Rc<scene::Scene>> {
        let state = self.state.ready()?;
        let picture = Picture::of(&state.backdrop, state.own().as_ref());
        let frosted = state.glass;
        if self.is_without_own() {
            scene::forget(cx);
        }
        let Some(picture) = picture else {
            self.glass = None;
            return None;
        };
        let scene = self.scenes.read(cx).ready(&picture);
        let Some(scene) = scene else {
            if self.scenes.read(cx).get(&picture).is_none() {
                self.scenes
                    .update(cx, |scenes, cx| scenes.load(&picture, true, cx));
            }
            return None;
        };
        self.scenes
            .update(cx, |scenes, cx| scenes.keep(&picture, cx));
        if !frosted {
            self.glass = None;
        } else if self
            .glass
            .as_ref()
            .is_none_or(|glass| !glass.fits(&scene, cx))
        {
            self.glass = Some(Glass::of(&scene, plain_card(cx), cx));
        }
        Some(scene)
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (wide, narrow) = (self.wide > 860., self.wide <= 640.);
        let today = cx.clock().now().date();
        // What waits is said by the first widget too: a narrow head keeps its room for what can be done here.
        let line = if !wide {
            None
        } else if self.editing {
            Some(cx.text("workbench.desk.arrange"))
        } else {
            self.tiles.iter().find_map(|tile| tile.laid.headline(cx))
        };
        let there = self.state.ready().is_some();
        let label = cx.text("workbench.manage.title");
        let duties = Button::new("responsibilities")
            .h(px(36.))
            .px(px(12.))
            .ghost()
            .accessibility_label(label.clone())
            .tip(label.clone())
            .child(
                row()
                    .gap(px(8.))
                    .font_weight(ows_ui::MEDIUM)
                    .text_color(paint.on_surface_variant)
                    .child(glyph("group"))
                    .children((!narrow).then_some(label))
                    .children(self.waiting.then(|| {
                        div()
                            .id("waits")
                            .role(Role::Image)
                            .aria_label(cx.text("workbench.manage.pending"))
                            .relative()
                            .size(px(7.))
                            .rounded_full()
                            .bg(paint.error)
                            .named("duties-wait")
                    })),
            )
            .on_click(|_, window, cx| {
                let route = Route::of(["workbench"]).with("view", "management");
                open(route, window, cx);
            })
            .named("responsibilities");
        let edit = if self.editing {
            button("edit-layout")
                .primary()
                .icon(glyph("check"))
                .label(cx.text("workbench.desk.done"))
        } else {
            tonal("edit-layout", cx)
                .icon(glyph("grid_view"))
                .label(cx.text("workbench.desk.edit"))
        };
        let editing = self.editing;
        let edit = edit
            .track_focus(&self.edit)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.arrange_by_hand(!editing, window, cx);
            }))
            .named("edit-layout");
        let kept = self.keep.kept.filter(|_| editing);
        let actions = row()
            .ms_auto()
            .flex_none()
            .gap(px(8.))
            .children((!editing).then_some(duties))
            .children(kept.map(|kept| self.draw_kept(kept, cx)))
            .when(there && editing, |actions| {
                actions
                    .child(
                        self.tool("desk-looks", "space_dashboard", "workbench.desk.looks", cx)
                            .on_click(cx.listener(|this, _, window, cx| this.ask_look(window, cx)))
                            .named("desk-looks"),
                    )
                    .child(
                        self.tool("desk-add", "add", "workbench.desk.add", cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.ask_widget(None, window, cx);
                            }))
                            .named("desk-add"),
                    )
            })
            .children(there.then_some(edit));
        let has_day = self.wide > 520. && !(narrow && kept.is_some());
        row()
            .flex_none()
            .min_h(px(if narrow { 64. } else { 88. }))
            .gap(px(if self.wide > 520. { 14. } else { 8. }))
            .child(
                div()
                    .id("desk-title")
                    .flex_none()
                    .role(Role::Heading)
                    .text_size(px(if narrow { 20. } else { 26. }))
                    .line_height(px(if narrow { 22. } else { 38. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .says(cx.text("workbench.desk.title")),
            )
            .children(has_day.then(|| {
                div()
                    .flex_none()
                    .text_color(paint.on_surface_variant)
                    .child(cx.clock().day_of(today))
            }))
            .children(line.map(|said| {
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(20.))
                    .map(|line| {
                        if editing {
                            line.text_color(paint.on_surface_variant)
                        } else {
                            line.font_weight(ows_ui::MEDIUM)
                        }
                    })
                    .child(cut(said))
                    .named("headline")
            }))
            .child(actions)
    }
    /// One of the two that arrange the desk. In a narrow window its sign stands alone.
    fn tool(&self, id: &'static str, icon: &'static str, label: &str, cx: &App) -> Button {
        let label = cx.text(label);
        let tool = tonal(id, cx).icon(glyph(icon)).tip(label.clone());
        if self.wide > 860. {
            tool.label(label)
        } else {
            tool.accessibility_label(label).w(px(40.)).p_0()
        }
    }
    /// Whether the last change has reached the workspace.
    fn draw_kept(&self, kept: Kept, cx: &App) -> AnyElement {
        let (icon, words) = match kept {
            Kept::Saving => ("cloud_upload", "ui.saving"),
            Kept::Saved => ("cloud_done", "ui.saved"),
        };
        let words = cx.text(words);
        row()
            .id("kept")
            .role(Role::Status)
            .aria_label(words.clone())
            .flex_none()
            .me(px(if self.wide > 520. { 6. } else { 0. }))
            .gap(px(6.))
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(cx.paint().on_surface_variant)
            .child(symbol(icon).size(px(18.)))
            .children((self.wide > 520.).then_some(words))
            .named(match kept {
                Kept::Saving => "saving",
                Kept::Saved => "saved",
            })
            .into_any_element()
    }

    fn draw_menu(&self, tile: &Tile, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (sizes, now, columns) = (self.sizes(&tile.id), tile.frame.size, self.grid().columns);
        let seen = self.seen(cx);
        let earlier = step(&seen, &tile.id, columns, false);
        let later = step(&seen, &tile.id, columns, true);
        let name = [("widget", name_of(&tile.id, cx).into())];
        let label = cx.text_with("workbench.desk.options", &name);
        let (this, id) = (cx.entity(), tile.id.clone());
        let is_open = self.menu.as_ref() == Some(&tile.id);
        let (ground, ink) = if is_open {
            (paint.primary_container, paint.on_primary_container)
        } else {
            (paint.surface, paint.on_surface_variant)
        };
        let look = ButtonCustomVariant::new(cx)
            .color(ground)
            .foreground(ink)
            .hover(paint.primary_container)
            .active(paint.primary_container);
        let button = base_button(SharedString::from(format!("options {}", tile.id)))
            .custom(look)
            .bg(ground)
            .size(px(28.))
            .p_0()
            .rounded_full()
            .border_1()
            .border_color(paint.on_surface.opacity(0.09))
            .shadow(resting())
            .icon(symbol("more_horiz").size(px(20.)))
            .tip(label.clone())
            .accessibility_label(label);
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let act = |what: fn(&mut Self, &str, &mut Window, &mut Context<Self>)| {
                let (this, id) = (this.clone(), id.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |this, cx| what(this, &id, window, cx));
                }
            };
            let menu = sizes.iter().fold(menu.min_w(px(220.)), |menu, size| {
                let (this, id, size) = (this.clone(), id.clone(), *size);
                let (label, (wide, high)) = (size_name(size, cx), size.span(columns));
                let read = SharedString::from(format!("{label} {wide} \u{d7} {high}"));
                menu.item(
                    PopupMenuItem::element(move |_, cx| {
                        menu_line()
                            .gap(px(16.))
                            .child(div().flex_1().says(label.clone()))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .child(format!("{wide} \u{d7} {high}")),
                            )
                            .child(shape(size, columns, cx.paint().on_surface))
                            .named(format!("size {}", size.name()))
                    })
                    .accessibility_label(read)
                    .icon(check(size == now))
                    .checked(size == now)
                    .on_click(move |_, window, cx| {
                        if size != now {
                            this.update(cx, |this, cx| this.size(&id, size, window, cx));
                        }
                    }),
                )
            });
            let remove = cx.text("workbench.desk.remove");
            let arrow = |step: Option<Step>, beside: &'static str, across: &'static str| {
                if step.is_some_and(|step| step.beside) {
                    beside
                } else {
                    across
                }
            };
            let (before, after) = (
                arrow(earlier, "arrow_back", "arrow_upward"),
                arrow(later, "arrow_forward", "arrow_downward"),
            );
            menu.item(
                menu_item(
                    "preview",
                    "visibility",
                    cx.text("workbench.desk.previewSizes"),
                )
                .on_click(act(|this, id, window, cx| {
                    this.ask_widget(Some(id), window, cx);
                })),
            )
            .separator()
            .item(
                menu_item("earlier", before, cx.text("workbench.desk.earlier"))
                    .disabled(earlier.is_none())
                    .on_click(act(|this, id, window, cx| this.step(id, false, window, cx))),
            )
            .item(
                menu_item("later", after, cx.text("workbench.desk.later"))
                    .disabled(later.is_none())
                    .on_click(act(|this, id, window, cx| this.step(id, true, window, cx))),
            )
            .separator()
            .item(menu_danger("remove", "remove", remove, cx).on_click(act(Self::remove)))
        };
        let (named, this, id) = (
            format!("options {}", tile.id),
            cx.weak_entity(),
            tile.id.clone(),
        );
        // It opens over the button where there is no room under it.
        let under = self.board.get().top() + px(tile.motion.at(Instant::now())[1] + 24.);
        let corner = if under + px(MENU) > window.viewport_size().height {
            Anchor::BottomRight
        } else {
            Anchor::TopRight
        };
        let menu = button
            .dropdown_menu_with_anchor(corner, menu)
            .on_open_change(move |open, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.menu = open.then(|| id.clone());
                    cx.notify();
                });
            });
        div().relative().child(menu).named(named).into_any_element()
    }

    fn draw_tile(
        &self,
        tile: &Tile,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let editing = self.editing;
        let held = self
            .held
            .as_ref()
            .filter(|held| held.begun && held.id == tile.id);
        let [mut x, mut y, mut wide, mut high] = tile.motion.at(now);
        if let Some((held_x, held_y)) = held.and_then(|held| held.at) {
            // A little larger than it is, as if it were nearer. All of it grows, and no word finds another line.
            (x, y) = (
                held_x - wide * (HELD - 1.) / 2.,
                held_y - high * (HELD - 1.) / 2.,
            );
            (wide, high) = (wide * HELD, high * HELD);
        }
        let is_held = held.is_some();
        // While one is held, the others are neither pointed at nor offer anything.
        let is_quiet = self.held.as_ref().is_some_and(|held| held.begun);
        let is_open = self.menu.as_ref() == Some(&tile.id);
        let name = name_of(&tile.id, cx);
        let id = tile.id.clone();
        let keyed = tile.focus.is_focused(window) && window.last_input_was_keyboard();
        let line = edge(cx);
        let body = card(&tile.frame, cx)
            .size_full()
            .when(is_held, |body| {
                body.shadow([line].into_iter().chain(raised()).collect())
            })
            .children(
                (self.glass.as_ref())
                    .map(|glass| glass.draw(&self.under, round(tile.frame.compact))),
            )
            .child(tile.laid.view());
        let take = {
            let (id, focus) = (tile.id.clone(), tile.focus.clone());
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                focus.focus(window, cx);
                this.take(&id, event.position, cx);
            })
        };
        div()
            .id(SharedString::from(format!("tile {}", tile.id)))
            .group(group_of(&tile.id))
            .role(Role::Group)
            .aria_label(name.clone())
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(wide))
            .h(px(high))
            .when(editing, |place| {
                place
                    .track_focus(&tile.focus)
                    .tab_index(0)
                    .aria_description(cx.text("workbench.desk.help"))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if this.focused(&id, window) {
                            this.on_key(&id, event, window, cx);
                        }
                    }))
            })
            .child(scaled(if is_held { HELD } else { 1. }, body))
            // Nothing in a widget is pressed while the desk is arranged: the whole of it is what is held.
            .when(editing, |place| {
                place.child(
                    div()
                        .id("hold")
                        .absolute()
                        .inset_0()
                        .block_mouse_except_scroll()
                        .map(|hold| {
                            if is_quiet {
                                hold.cursor_grabbing()
                            } else {
                                hold.cursor_grab()
                            }
                        })
                        .on_mouse_down(MouseButton::Left, take)
                        .named(tile.id.clone()),
                )
            })
            .when(!editing, |place| place.named(tile.id.clone()))
            .children(keyed.then(|| {
                div()
                    .absolute()
                    .inset(px(-4.))
                    .rounded(px(round(tile.frame.compact) + 4.))
                    .border_2()
                    .border_color(paint.focus_ring)
            }))
            .children(editing.then(|| {
                let (line, clear) = (paint.primary, tile.focus.contains_focused(window, cx));
                // It lies on the card, so that nothing in the widget moves.
                let edge = div()
                    .id("edge")
                    .absolute()
                    .inset_0()
                    .rounded(px(round(tile.frame.compact)))
                    .border_1();
                if clear || is_held || is_open {
                    return edge.border_color(line).into_any_element();
                }
                edge.when(!is_quiet, |edge| {
                    edge.group_hover(group_of(&tile.id), move |edge| edge.border_color(line))
                })
                .with_animation("edits", Animation::new(SHOWS), move |edge, way| {
                    let on = 1. - ((way - 0.25) / 0.75).clamp(0., 1.);
                    edge.border_color(line.opacity(0.32 + 0.48 * on))
                })
                .into_any_element()
            }))
            .children((editing && !is_quiet).then(|| {
                let shows = is_open || tile.focus.contains_focused(window, cx);
                div()
                    .absolute()
                    .top(px(-4.))
                    .ends_at(px(-4.))
                    .block_mouse_except_scroll()
                    .when(!shows, |menu| {
                        menu.opacity(0.)
                            .group_hover(group_of(&tile.id), |menu| menu.opacity(1.))
                    })
                    .child(self.draw_menu(tile, window, cx))
            }))
    }
    fn focused(&self, id: &str, window: &Window) -> bool {
        let tile = self.tiles.iter().find(|tile| tile.id == id);
        tile.is_some_and(|tile| tile.focus.is_focused(window))
    }
    /// A row can be full also under the pointer: this is the one place where the held widget will stand.
    fn draw_landing(&self, cx: &App) -> Option<Stateful<Div>> {
        let [x, y, wide, high] = self.landing?;
        let line = cx.paint().primary;
        Some(
            div()
                .id("landing")
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(wide))
                .h(px(high))
                .rounded(px(round(self.grid().compact)))
                .bg(line.opacity(0.08))
                .border_2()
                .border_dashed()
                .border_color(line.opacity(0.6))
                .named("landing"),
        )
    }
    /// In place of the widgets, where there are none.
    fn draw_empty(&self, on_picture: bool, cx: &mut Context<Self>) -> Option<Div> {
        if self.tiles.iter().any(|tile| tile.stands) {
            return None;
        }
        let paint = cx.paint();
        let empty = column()
            .absolute()
            .inset_0()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_dashed()
            .border_color(paint.on_surface.opacity(0.2))
            .text_color(paint.on_surface_variant)
            .text_size(px(15.))
            .when(on_picture, |empty| empty.bg(paint.surface.opacity(0.84)));
        if !self.tiles.is_empty() {
            return Some(
                empty
                    .says(cx.text("workbench.desk.quiet"))
                    .named("nothing-now"),
            );
        }
        let empty = empty.says(cx.text("workbench.desk.empty"));
        if self.editing {
            return Some(empty.named("no-widgets"));
        }
        Some(
            empty
                .child(
                    button("empty-looks")
                        .primary()
                        .icon(glyph("space_dashboard"))
                        .label(cx.text("workbench.desk.looks"))
                        .on_click(cx.listener(|this, _, window, cx| this.ask_look(window, cx)))
                        .named("empty-looks"),
                )
                .child(
                    ows_ui::parts::tonal(button("empty-add"), cx)
                        .icon(glyph("add"))
                        .label(cx.text("workbench.desk.add"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_widget(None, window, cx);
                        }))
                        .named("empty-add"),
                )
                .named("no-widgets"),
        )
    }

    fn draw_board(
        &self,
        on_picture: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let grid = self.grid();
        let now = Instant::now();
        let mut tiles: Vec<_> = self.tiles.iter().filter(|tile| tile.stands).collect();
        if tiles.iter().any(|tile| !tile.motion.rests(now)) {
            window.request_animation_frame();
        }
        // The one that is held lies over the others.
        let is_held = |tile: &Tile| self.held.as_ref().is_some_and(|held| held.id == tile.id);
        tiles.sort_by_key(|tile| is_held(tile));
        let tiles: Vec<_> = tiles
            .into_iter()
            .map(|tile| self.draw_tile(tile, now, window, cx))
            .collect();
        let board = self.board.clone();
        div()
            .id("board")
            .relative()
            .w_full()
            .h(px(grid.high(self.rows).max(200.)))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, _| board.set(bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .children(self.draw_landing(cx))
            .children(tiles)
            .children(self.draw_empty(on_picture, cx))
            .named(if self.editing {
                "board-editing"
            } else {
                "board"
            })
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.wide = f32::from(ows_ui::frame::inner(window).size.width);
        let measures = measured(
            |this: &mut Self, size, cx| {
                let room = f32::from(size.width);
                if this.room != room {
                    this.room = room;
                    cx.notify();
                }
            },
            cx,
        );
        let scene = self.stand_on(cx);
        let there = self.room > 0. && self.state.ready().is_some();
        if there {
            self.arrange(window, cx);
        }
        if let Some(next) = self.next.take() {
            let is_there =
                |tile: &&Tile| self.editing && tile.stands && Some(&tile.id) == next.as_ref();
            let tile = self.tiles.iter().find(is_there);
            tile.map_or(&self.edit, |tile| &tile.focus)
                .focus(window, cx);
        }
        let body = match &self.state {
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.state = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) if there => {
                let board = self.draw_board(scene.is_some(), window, cx);
                board.into_any_element()
            }
            _ => div().h(px(200.)).child(waiting(cx)).into_any_element(),
        };
        let own = self
            .state
            .ready()
            .is_some_and(|state| state.backdrop != CALM);
        let desk = div()
            .id("desk")
            .track_focus(&self.focus)
            .role(Role::Main)
            .aria_label(cx.text("workbench.desk.title"))
            .on_key_down(cx.listener(Self::on_escape))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(if scene.is_some() {
                cx.paint().surface
            } else {
                ground(cx)
            })
            .children(scene.map(|scene| {
                // It comes after the page, once it is read.
                let shows = Animation::new(Duration::from_millis(400));
                div()
                    .absolute()
                    .inset_0()
                    .child(scene::backdrop(&scene, &self.under, true, 0., cx))
                    .with_animation("shows", shows, move |picture, way| {
                        if own { picture.opacity(way) } else { picture }
                    })
            }))
            .child(measures)
            .child(
                div()
                    .id("desk-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        column()
                            .w_full()
                            .px(px(margin(self.wide)))
                            .pb(px(72.))
                            .child(self.draw_head(cx))
                            .child(body),
                    ),
            )
            .vertical_scrollbar(&self.scroll)
            .child(Self::hears(cx))
            .named("desk");
        column().size_full().child(bar(cx)).child(desk)
    }
}

/// A quiet button that has a ground, in the ink's own shade: it is seen on the clean ground and on a picture.
fn tonal(id: &'static str, cx: &App) -> Button {
    let ink = cx.paint().on_surface;
    let look = ButtonCustomVariant::new(cx)
        .color(ink.opacity(0.08))
        .foreground(ink)
        .hover(ink.opacity(0.13))
        .active(ink.opacity(0.18));
    button(id).custom(look).bg(ink.opacity(0.08))
}
fn group_of(id: &str) -> SharedString {
    format!("tile {id}").into()
}
fn name_of(id: &str, cx: &App) -> SharedString {
    widget(id).map_or_else(|| id.to_owned().into(), |widget| cx.text(widget.label))
}
fn size_name(size: Size, cx: &App) -> SharedString {
    cx.text(&format!("workbench.desk.size.{}", size.name()))
}
/// The color of a card that lets nothing through.
fn plain_card(cx: &App) -> Hsla {
    let paint = cx.paint();
    if cx.global::<ows_ui::Look>().dark {
        over(paint.on_surface, 0.08, paint.surface)
    } else {
        paint.surface
    }
}
/// The outline of a size on the grid it will stand on, in the color of the words beside it.
fn shape(size: Size, columns: usize, ink: Hsla) -> Div {
    let (wide, high) = size.span(columns);
    row()
        .flex_none()
        .w(px(28.))
        .h(px(22.))
        .justify_center()
        .child(
            div()
                .w(px(wide as f32 * 4. + 2.))
                .h(px(high as f32 * 3. + 3.))
                .rounded(px(3.))
                .border(px(1.5))
                .border_color(ink),
        )
}
