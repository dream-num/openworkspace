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
    Animation, AnimationExt, AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context, Div,
    Entity, FocusHandle, FontWeight, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Role,
    ScrollHandle, SharedString, Stateful, Subscription, Window, canvas, div, prelude::*, px,
};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
pub use hold::margin;
use hold::{Hand, Held, Motion, grid_of};
use ows_ui::{
    Calls, Loaded, Named, News, Paints, Route, When, Words, Workspace,
    desk::{
        Frame, Grid, Laid, Put, Size, Widget, card, ground, moved, place_all, resized, round,
        widget, with_hidden,
    },
    look::over,
    open,
    parts::{
        base_button, button, column, failed, glyph, lifted, measured, menu_item, on_row, row,
        symbol, toast, waiting,
    },
    said::{self, Kind, Said},
};
use scene::{Glass, Picture, Scenes, Under};
use state::{CALM, Declared, Keep, Look, State, puts};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// The offer to put the desk back, of which there is one at a time.
const UNDO: &str = "workbench-desk";
/// A desk that was left for so long is read again by its widgets when the person comes back.
const AWAY: Duration = Duration::from_secs(120);
/// The empty place at the end of a desk that is arranged.
const PLUS: &str = "+";

/// A widget as it stands on the desk.
struct Tile {
    id: String,
    frame: Frame,
    laid: Box<dyn Laid>,
    focus: FocusHandle,
    motion: Motion,
    /// It has a place now. One with nothing to show has none, except while the desk is arranged.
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
    /// Where the dashed place is while the desk is arranged.
    plus: [f32; 4],
    editing: bool,
    held: Option<Held>,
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
            plus: [0.; 4],
            editing: false,
            held: None,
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
    /// What stands on the desk, in its order.
    fn order(&self) -> Vec<Put> {
        let Some(state) = self.state.ready() else {
            return vec![];
        };
        let mut order = puts(&state.widgets);
        order.retain(|(id, _)| self.declared(id).is_some() && widget(id).is_some());
        order
    }

    /// Brings every widget to its place and its size, and makes those that are new.
    fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (grid, order) = (self.grid(), self.order());
        let at_once = self.placed != self.room;
        self.placed = self.room;
        self.tiles
            .retain(|tile| order.iter().any(|(id, _)| *id == tile.id));
        let held = self.held.as_ref().filter(|held| held.begun);
        let now = held.map_or_else(|| order.clone(), |held| held.order.clone());
        for (id, size) in &now {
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
        // One with nothing to show leaves its place to the next, except while the desk is arranged.
        let mut resting = now;
        if self.editing {
            resting.push((PLUS.to_owned(), Size::Small));
        } else {
            resting.retain(|(id, _)| {
                let tile = self.tiles.iter().find(|tile| tile.id == *id);
                tile.is_some_and(|tile| !tile.laid.is_empty(cx))
            });
        }
        let (spots, rows) = place_all(&resting, grid.columns);
        self.rows = rows;
        for tile in &mut self.tiles {
            let at = resting.iter().position(|(id, _)| *id == tile.id);
            if let Some(at) = at {
                // One that was not there comes to its place at once, and does not fly in from the corner.
                tile.motion
                    .go(grid.bounds(spots[at]), at_once || !tile.stands);
            }
            tile.stands = at.is_some();
        }
        if let Some(at) = resting.iter().position(|(id, _)| id == PLUS) {
            self.plus = grid.bounds(spots[at]);
        }
    }

    /// Another order or other sizes of what is shown. An older offer to undo would take this back too, so it goes.
    fn change(&mut self, shown: Vec<Put>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut look) = self.state.ready().map(State::look) else {
            return;
        };
        said::over(UNDO, window, cx);
        look.widgets = with_hidden(&look.widgets, shown, |id| {
            self.declared(id).is_some() && widget(id).is_some()
        });
        self.set(look, window, cx);
    }
    /// Says what was done, and offers to put back the whole desk as it was before.
    fn done(&self, said: SharedString, before: Look, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        Said::new(Kind::Done, said)
            .only(UNDO)
            .action(cx.text("workbench.desk.undo"), move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.set(before.clone(), window, cx);
                    this.edit.focus(window, cx);
                });
            })
            .say(window, cx);
    }
    fn move_to(&mut self, id: &str, to: isize, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.order();
        let Some(to) = usize::try_from(to).ok().filter(|to| *to < order.len()) else {
            return;
        };
        self.change(moved(&order, id, to), window, cx);
        self.next = self.editing.then(|| Some(id.to_owned()));
    }
    fn size(&mut self, id: &str, size: Size, window: &mut Window, cx: &mut Context<Self>) {
        self.change(resized(&self.order(), id, size), window, cx);
    }
    fn remove(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.order();
        let (Some(at), Some(before)) = (
            order.iter().position(|(one, _)| one == id),
            self.state.ready().map(State::look),
        ) else {
            return;
        };
        let beside = order.get(at + 1).or(at.checked_sub(1).map(|at| &order[at]));
        self.next = Some(beside.map(|(id, _)| id.clone()).filter(|_| self.editing));
        let left = order.iter().filter(|(one, _)| one != id).cloned().collect();
        self.change(left, window, cx);
        let name = [("widget", name_of(id, cx).into())];
        let said = cx.text_with("workbench.desk.removed", &name);
        self.done(said, before, window, cx);
    }
    /// Puts a widget on the desk, or shows it in another size.
    fn put(&mut self, id: &str, size: Size, window: &mut Window, cx: &mut Context<Self>) {
        let mut order = self.order();
        let there = order.iter().any(|(one, _)| one == id);
        if there {
            order = resized(&order, id, size);
        } else {
            order.push((id.to_owned(), size));
        }
        self.change(order, window, cx);
        self.next = self.editing.then(|| Some(id.to_owned()));
        let given = [
            ("widget", name_of(id, cx).into()),
            ("size", size_name(size, cx).into()),
        ];
        let said = if there { "sized" } else { "added" };
        toast(
            cx.text_with(&format!("workbench.desk.{said}"), &given),
            window,
            cx,
        );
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
        if !self.editing || keys.platform || keys.control || keys.alt {
            return;
        }
        let order = self.order();
        let Some(at) = order.iter().position(|(one, _)| one == id) else {
            return;
        };
        let sizes = self.sizes(id);
        let size = sizes.iter().position(|size| *size == order[at].1);
        let step = |by: isize| {
            let next = size?.checked_add_signed(by)?;
            sizes.get(next).copied()
        };
        let at = at as isize;
        match event.keystroke.key.as_str() {
            "right" | "down" => self.move_to(id, at + 1, window, cx),
            "left" | "up" => self.move_to(id, at - 1, window, cx),
            key @ ("+" | "=" | "-") => {
                if let Some(size) = step(if key == "-" { -1 } else { 1 }) {
                    self.size(id, size, window, cx);
                }
            }
            "delete" | "backspace" => self.remove(id, window, cx),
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
        let (wide, narrow) = (self.wide > 820., self.wide <= 640.);
        let today = cx.clock().now().date();
        let headline = (self.tiles.iter())
            .filter(|_| !self.editing && wide)
            .find_map(|tile| tile.laid.headline(cx));
        let there = self.state.ready().is_some();
        let label = cx.text("workbench.manage.title");
        let duties = Button::new("responsibilities")
            .h(px(36.))
            .px(px(12.))
            .ghost()
            .accessibility_label(label.clone())
            .tooltip(label.clone())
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
        let actions = row()
            .ml_auto()
            .gap(px(8.))
            .children((!editing).then_some(duties))
            .when(there && editing, |actions| {
                actions
                    .child(
                        tonal("desk-looks", cx)
                            .icon(glyph("space_dashboard"))
                            .label(cx.text("workbench.desk.looks"))
                            .on_click(cx.listener(|this, _, window, cx| this.ask_look(window, cx)))
                            .named("desk-looks"),
                    )
                    .child(
                        tonal("desk-add", cx)
                            .icon(glyph("add"))
                            .label(cx.text("workbench.desk.add"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.ask_widget(window, cx)),
                            )
                            .named("desk-add"),
                    )
            })
            .children(there.then_some(edit));
        row()
            .flex_none()
            .flex_wrap()
            .min_h(px(if narrow { 64. } else { 88. }))
            .gap_x(px(14.))
            .gap_y(px(6.))
            .child(
                div()
                    .id("desk-title")
                    .role(Role::Heading)
                    .text_size(px(if narrow { 20. } else { 26. }))
                    .line_height(px(38.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(cx.text("workbench.desk.title")),
            )
            .children((self.wide > 520.).then(|| {
                div()
                    .text_color(paint.on_surface_variant)
                    .child(cx.clock().day_of(today))
            }))
            .children(headline.map(|said| {
                div()
                    .relative()
                    .font_weight(ows_ui::MEDIUM)
                    .child(said)
                    .named("headline")
            }))
            .child(actions)
    }

    fn draw_menu(&self, tile: &Tile, editing: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let order = self.order();
        let at = order.iter().position(|(id, _)| *id == tile.id).unwrap_or(0);
        let (first, last) = (at == 0, at + 1 == order.len());
        let (sizes, now, columns) = (self.sizes(&tile.id), order[at].1, self.grid().columns);
        let name = [("widget", name_of(&tile.id, cx).into())];
        let label = cx.text_with("workbench.desk.options", &name);
        let (this, id) = (cx.entity(), tile.id.clone());
        let circle = |ground: Hsla, ink: Hsla, hover: Hsla, cx: &App| {
            ButtonCustomVariant::new(cx)
                .color(ground)
                .foreground(ink)
                .hover(hover)
                .active(hover)
        };
        let (size, look, ground) = if editing {
            let (ground, ink) = (paint.inverse_surface, paint.on_inverse_surface);
            (
                30.,
                circle(ground, ink, over(ink, 0.14, ground), cx),
                ground,
            )
        } else {
            let (ground, ink) = (paint.surface, paint.on_surface_variant);
            let hover = over(paint.on_surface, 0.08, ground);
            (28., circle(ground, ink, hover, cx), ground)
        };
        let button = base_button(SharedString::from(format!("options {}", tile.id)))
            .custom(look)
            .bg(ground)
            .size(px(size))
            .p_0()
            .rounded_full()
            .when(!editing, |button| {
                button
                    .border_1()
                    .border_color(paint.on_surface.opacity(0.07))
                    .shadow(lifted())
            })
            .icon(symbol("more_horiz").size(px(20.)))
            .tooltip(label.clone())
            .accessibility_label(label);
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let act = |what: fn(&mut Self, &str, &mut Window, &mut Context<Self>)| {
                let (this, id) = (this.clone(), id.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |this, cx| what(this, &id, window, cx));
                }
            };
            let menu = sizes.iter().fold(menu, |menu, size| {
                let (this, id, size) = (this.clone(), id.clone(), *size);
                let label = size_name(size, cx);
                let read = label.clone();
                menu.item(
                    PopupMenuItem::element(move |_, cx| {
                        row()
                            .relative()
                            .gap(px(12.))
                            .child(shape(size, columns, cx))
                            .child(label.clone())
                            .named(format!("size {}", size.name()))
                    })
                    .accessibility_label(read)
                    .checked(size == now)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.size(&id, size, window, cx));
                    }),
                )
            });
            let error = cx.paint().error;
            let remove = cx.text("workbench.desk.remove");
            let said = remove.clone();
            menu.separator()
                .item(
                    menu_item("earlier", "arrow_upward", cx.text("workbench.desk.earlier"))
                        .disabled(first)
                        .on_click(act(|this, id, window, cx| this.step(id, -1, window, cx))),
                )
                .item(
                    menu_item("later", "arrow_downward", cx.text("workbench.desk.later"))
                        .disabled(last)
                        .on_click(act(|this, id, window, cx| this.step(id, 1, window, cx))),
                )
                .separator()
                .when(!editing, |menu| {
                    menu.item(
                        menu_item("edit", "edit", cx.text("workbench.desk.edit")).on_click(act(
                            |this, _, window, cx| this.arrange_by_hand(true, window, cx),
                        )),
                    )
                })
                .item(
                    PopupMenuItem::element(move |_, _| {
                        row()
                            .relative()
                            .gap(px(10.))
                            .text_color(error)
                            .child(symbol("close").size(px(18.)))
                            .child(said.clone())
                            .named("remove")
                    })
                    .accessibility_label(remove)
                    .on_click(act(Self::remove)),
                )
        };
        let name = format!("options {}", tile.id);
        if editing {
            return div()
                .relative()
                .child(button.dropdown_menu(menu))
                .named(name)
                .into_any_element();
        }
        on_row("options", group_of(&tile.id), move |focus| {
            div()
                .relative()
                .child(button.track_focus(focus).dropdown_menu(menu))
                .named(name)
                .into_any_element()
        })
        .into_any_element()
    }
    fn step(&mut self, id: &str, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.order().iter().position(|(one, _)| one == id);
        if let Some(at) = at {
            self.move_to(id, at as isize + by, window, cx);
        }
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
        let is_carried = held.is_some_and(|held| held.hand == Hand::Move);
        if let Some((held_x, held_y)) = held.and_then(|held| held.at) {
            // A little larger than it is, as if it were nearer.
            (x, y) = (held_x - wide * 0.01, held_y - high * 0.01);
            (wide, high) = (wide * 1.02, high * 1.02);
        }
        let name = name_of(&tile.id, cx);
        let id = tile.id.clone();
        let keyed = tile.focus.is_focused(window) && window.last_input_was_keyboard();
        let body = card(&tile.frame, cx)
            .size_full()
            .when(is_carried, |body| body.shadow(lifted()))
            .children(
                (self.glass.as_ref())
                    .map(|glass| glass.draw(&self.under, round(tile.frame.compact))),
            )
            .child(tile.laid.view());
        let take = {
            let (id, focus) = (tile.id.clone(), tile.focus.clone());
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                focus.focus(window, cx);
                this.take(&id, Hand::Move, event.position, cx);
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
            .child(body)
            // Nothing in a widget is pressed while the desk is arranged: the whole of it is what is held.
            .when(editing, |place| {
                place.child(
                    div()
                        .id("hold")
                        .absolute()
                        .inset_0()
                        .block_mouse_except_scroll()
                        .map(|hold| {
                            if is_carried {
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
            .children(editing.then(|| self.draw_remove(&tile.id, &name, cx)))
            .child(
                div()
                    .absolute()
                    .top(px(if editing { -10. } else { -9. }))
                    .right(px(if editing { -10. } else { -9. }))
                    .block_mouse_except_scroll()
                    .child(self.draw_menu(tile, editing, cx)),
            )
            .children(
                (editing && self.sizes(&tile.id).len() > 1).then(|| self.draw_corner(&tile.id, cx)),
            )
            .children(held.filter(|held| held.hand == Hand::Size).map(|_| {
                row()
                    .absolute()
                    .top(px(-13.))
                    .w_full()
                    .justify_center()
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(2.))
                            .rounded_full()
                            .bg(paint.inverse_surface)
                            .text_color(paint.on_inverse_surface)
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .child(size_name(tile.frame.size, cx)),
                    )
            }))
    }
    fn focused(&self, id: &str, window: &Window) -> bool {
        let tile = self.tiles.iter().find(|tile| tile.id == id);
        tile.is_some_and(|tile| tile.focus.is_focused(window))
    }
    fn draw_remove(&self, id: &str, name: &SharedString, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (ground, ink) = (paint.inverse_surface, paint.on_inverse_surface);
        let hover = over(ink, 0.14, ground);
        let look = ButtonCustomVariant::new(cx)
            .color(ground)
            .foreground(ink)
            .hover(hover)
            .active(hover);
        let given = [("widget", name.clone().into())];
        let label = cx.text_with("workbench.desk.removeOne", &given);
        let (gone, named) = (id.to_owned(), format!("remove {id}"));
        div()
            .absolute()
            .top(px(-6.))
            .left(px(-6.))
            .block_mouse_except_scroll()
            .child(
                base_button("remove")
                    .custom(look)
                    .bg(ground)
                    .size(px(24.))
                    .p_0()
                    .rounded_full()
                    .icon(symbol("close").size(px(16.)))
                    .tooltip(cx.text("workbench.desk.remove"))
                    .accessibility_label(label)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.remove(&gone, window, cx)),
                    )
                    .named(named),
            )
    }
    fn draw_corner(&self, id: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let (taken, named) = (id.to_owned(), format!("corner {id}"));
        div()
            .id("corner")
            .absolute()
            .right(px(-8.))
            .bottom(px(-8.))
            .size(px(44.))
            .block_mouse_except_scroll()
            .cursor_nwse_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.take(&taken, Hand::Size, event.position, cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .size(px(28.))
                    .border_r(px(3.))
                    .border_b(px(3.))
                    .rounded_br(px(28.))
                    .border_color(cx.paint().on_surface),
            )
            .named(named)
    }
    /// Where the next widget would stand.
    fn draw_plus(&self, on_picture: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let [x, y, wide, high] = self.plus;
        let wash = paint.on_surface.opacity(0.06);
        let label = cx.text("workbench.desk.add");
        column()
            .id("plus")
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(wide))
            .h(px(high))
            .items_center()
            .justify_center()
            .gap(px(4.))
            .rounded(px(round(self.grid().compact)))
            .border_2()
            .border_dashed()
            .border_color(paint.on_surface.opacity(0.26))
            .text_color(paint.on_surface_variant)
            .cursor_pointer()
            // On a picture its words need a ground of their own, whatever the picture is.
            .when(on_picture, |plus| plus.bg(paint.surface.opacity(0.84)))
            .hover(|plus| {
                let ground = if on_picture { paint.surface } else { wash };
                plus.bg(ground).text_color(paint.on_surface)
            })
            .focus_visible(|plus| plus.border_color(paint.focus_ring))
            .child(symbol("add").size(px(24.)))
            .child(label)
            .on_click(cx.listener(|this, _, window, cx| this.ask_widget(window, cx)))
            .named("plus")
    }
    /// In place of the widgets, where there are none.
    fn draw_empty(&self, on_picture: bool, cx: &mut Context<Self>) -> Option<Div> {
        if self.editing || self.tiles.iter().any(|tile| tile.stands) {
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
                    .child(cx.text("workbench.desk.quiet"))
                    .named("nothing-now"),
            );
        }
        Some(
            empty
                .child(cx.text("workbench.desk.empty"))
                .child(
                    button("empty-looks")
                        .primary()
                        .icon(glyph("space_dashboard"))
                        .label(cx.text("workbench.desk.looks"))
                        .on_click(cx.listener(|this, _, window, cx| this.ask_look(window, cx)))
                        .named("empty-looks"),
                )
                .child(
                    tonal("empty-add", cx)
                        .icon(glyph("add"))
                        .label(cx.text("workbench.desk.add"))
                        .on_click(cx.listener(|this, _, window, cx| this.ask_widget(window, cx)))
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
        let wash = cx.paint().on_surface.opacity(0.036);
        let lanes = self.editing.then(|| {
            row().absolute().inset_0().gap(px(grid.gap)).children(
                (0..grid.columns).map(|_| div().flex_1().h_full().rounded(px(16.)).bg(wash)),
            )
        });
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
            .children(lanes)
            .children(tiles)
            .children(self.editing.then(|| self.draw_plus(on_picture, cx)))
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
            let tile = next.and_then(|id| self.tiles.iter().find(|tile| tile.id == id));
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
            .children(self.hears(cx))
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
/// The outline of a size on the grid it will stand on.
fn shape(size: Size, columns: usize, cx: &App) -> Div {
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
                .border_color(cx.paint().on_surface_variant),
        )
}
