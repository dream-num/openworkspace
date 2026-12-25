//! The frame around an editor: its menus, its toolbar and what stands beside them, drawn by the client. The page draws
//! the document, says what the frame holds and does what is chosen in it (`ows_web::frame`). The menus and what is done
//! with the file stand in the window's bar, beside its name.

mod bar;
mod colors;
mod find;
mod menu;
mod tools;

use crate::outline::{breathing, pill};
pub(crate) use bar::{Bar, MENUS};
use colors::{Colors, Took};
use find::{Find, Found};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, Focusable, Hsla, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, SharedString, Styled,
    Subscription, Task, Window, anchored, canvas, deferred, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Icon,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::InputState,
};
use menu::{Chose, Menu};
use ows_ui::{
    Named, Paints, Words, Workspace,
    look::over,
    parts::{self, column, row},
};
use ows_web::{
    Happened, WebPage,
    frame::{self, Command, Entry, Frame, Item, Kept, Kind, Layout, Panel, Place, Tool, Value},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

/// Where the lists that are open lie, as they were drawn last. Whatever is pressed elsewhere closes them.
type Lies = Rc<RefCell<Vec<Bounds<Pixels>>>>;
/// Keeps where the element lies that this stands in.
fn lies_here(lies: &Lies) -> impl IntoElement + use<> {
    let lies = lies.clone();
    let keep = move |bounds, _: &mut Window, _: &mut App| lies.borrow_mut().push(bounds);
    canvas(keep, |_, _, _, _| {}).absolute().inset_0()
}

/// How long a page that has drawn may take to say what its frame holds. One that says nothing until then shows something
/// else than the file.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How long a page that has its document may take to say all of its frame.
const SAYS: Duration = Duration::from_millis(400);
/// How long after that the frame is kept, with everything that came later.
const SETTLES: Duration = Duration::from_secs(2);
thread_local! {
    /// Whether the pages of this server speak of their frames, as far as is known. Those of an older one draw them.
    static SPEAKS: Cell<bool> = const { Cell::new(true) };
}

/// The kinds of files whose page has an editor with a frame.
const EDITED: [&str; 7] = ["doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"];
pub fn is_edited(kind: &str) -> bool {
    frame::DRAWN && EDITED.contains(&kind)
}

/// Whether the page draws the name, the menus and the tools of this kind itself, as far as is known before it is there.
pub fn heads_itself(kind: &str) -> bool {
    EDITED.contains(&kind) && kind != "pdf" && !(frame::DRAWN && SPEAKS.get())
}

/// Whether there are menus of an editor over this kind, the client's or the page's.
pub fn has_menus(kind: &str) -> bool {
    is_edited(kind) || heads_itself(kind)
}

/// How high the row over a kind is. A base and a board have tools of their own in the page.
fn row_of(kind: &str) -> f32 {
    let tools = !matches!(kind, "base" | "board");
    if tools { tools::HEIGHT } else { 0. }
}

/// The control whose menu is open.
#[derive(Clone, Debug, PartialEq)]
enum At {
    /// One of the menus.
    Menu(String),
    /// A list, a palette or an arrow of the toolbar.
    Tool(String),
    /// The menus that have no room.
    Menus,
    /// The tools that have no room.
    Rest,
    Find,
    People,
}
enum Shown {
    Menu(Entity<Menu>),
    Colors(Entity<Colors>),
    Find(Entity<Find>),
    /// Drawn with the frame itself.
    Own,
}
struct Open {
    at: At,
    shown: Shown,
    /// It stands within the tools that had no room.
    within: Option<Box<Open>>,
    _heard: Option<Subscription>,
}

pub struct Editor {
    page: Entity<WebPage>,
    open: Option<Open>,
    /// Where the row of the tools lies, as it was drawn last.
    lies: Rc<Cell<Bounds<Pixels>>>,
    /// How much of the window's bar is the menus' and of what stands beside them.
    wide: f32,
    /// The fields of the numbers in the toolbar, by the control's id.
    numbers: HashMap<String, (Entity<InputState>, Subscription)>,
    lists: Lies,
    /// Counts what was asked for, so that an answer to an earlier question opens nothing.
    asked: usize,
    /// Whose list the page was asked for and has not said yet.
    coming: Option<At>,
    /// One of the frame's own controls was pressed, and does what it does.
    pressed: bool,
    /// The row has its place, this high, before the page says what stands in it.
    waits: bool,
    /// Whether the page has said anything of its frame.
    said: bool,
    /// The frame of the last file of this kind, until this one's page says its own.
    kept: Option<Frame>,
    /// What that is called in the store.
    known_as: String,
    settles: Option<Task<()>>,
    high: f32,
    patience: Option<Task<()>>,
    _heard: [Subscription; 2],
}

impl Editor {
    pub fn new(
        kind: &str,
        page: Entity<WebPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let framed = cx.subscribe_in(&page, window, |this, page, happened, _, cx| {
            if let Happened::Framed = happened {
                let frame = page.read(cx).frame();
                if let Some(head) = &frame.head {
                    SPEAKS.set(true);
                    this.patience = None;
                    (this.waits, this.said) = (true, true);
                    if this
                        .kept
                        .as_ref()
                        .is_some_and(|kept| frame.takes_over(kept))
                    {
                        this.kept = None;
                    } else if let Some(kept) =
                        this.kept.as_mut().and_then(|kept| kept.head.as_mut())
                    {
                        // What is said of the file holds already.
                        (kept.file, kept.has) = (head.file.clone(), head.has);
                    }
                    if frame.is_whole() {
                        this.settle(cx);
                    }
                } else {
                    // A menu of what is gone. A page that begins says that it has no head yet.
                    this.open = None;
                    if std::mem::take(&mut this.said) {
                        this.kept = None;
                    }
                }
                cx.notify();
            }
        });
        let shown = cx.observe(&page, |this, page, cx| {
            let page = page.read(cx);
            if page.heads() == Some(true) && this.waits {
                SPEAKS.set(false);
                (this.waits, this.kept) = (false, None);
                return cx.notify();
            }
            if page.is_drawn() && page.frame().head.is_none() && this.waits {
                this.patience.get_or_insert_with(|| {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(PATIENCE).await;
                        let _ = this.update(cx, |this, cx| {
                            (this.waits, this.kept) = (false, None);
                            cx.notify();
                        });
                    })
                });
            }
        });
        // A PDF is shown as it is, without a frame, until the person chooses to edit it.
        let waits = SPEAKS.get() && kind != "pdf";
        let known_as = format!("frame {kind} {}", cx.language().tag());
        let workspace = Workspace::of(cx);
        let kept = || {
            let kept = workspace
                .store
                .answer::<Kept>(&workspace.account(), &known_as);
            kept.map(Frame::from)
        };
        let kept = waits.then(kept).flatten();
        Self {
            page,
            open: None,
            lies: Rc::default(),
            wide: 0.,
            numbers: HashMap::new(),
            lists: Lies::default(),
            asked: 0,
            coming: None,
            pressed: false,
            waits,
            said: false,
            kept,
            known_as,
            settles: None,
            high: row_of(kind),
            patience: None,
            _heard: [framed, shown],
        }
    }

    /// What stands around the document: what its page says, and until then what stood around the last one.
    fn frame<'a>(&'a self, cx: &'a App) -> &'a Frame {
        match &self.kept {
            Some(kept) if self.is_expected(cx) => kept,
            _ => self.page.read(cx).frame(),
        }
    }
    /// Whether the page may still say what its frame holds.
    fn is_expected(&self, cx: &App) -> bool {
        self.waits && self.page.read(cx).is_coming()
    }
    /// Whether the document is there, so that the menus and tools do what they say.
    fn is_ready(&self, cx: &App) -> bool {
        self.kept.is_none() && self.page.read(cx).frame().is_whole()
    }
    /// The page has said that the document is there. What it does not say in a moment, this file does not have. What it
    /// has said then is kept for the next file.
    fn settle(&mut self, cx: &mut Context<Self>) {
        if self.settles.is_some() {
            return;
        }
        self.settles = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAYS).await;
            let _ = this.update(cx, |this, cx| {
                this.kept = None;
                cx.notify();
            });
            cx.background_executor().timer(SETTLES).await;
            let _ = this.update(cx, |this, cx| {
                let Some(frame) = this.page.read(cx).frame().keep() else {
                    return;
                };
                let workspace = Workspace::of(cx);
                let (store, account) = (workspace.store.clone(), workspace.account());
                let name = this.known_as.clone();
                let keep = async move { store.keep(&account, &name, &frame) };
                cx.background_executor().spawn(keep).detach();
            });
        }));
    }

    /// Whether a list of this control is open.
    fn is_open(&self, at: &At) -> bool {
        let Some(open) = &self.open else { return false };
        open.at == *at || open.within.as_ref().is_some_and(|within| within.at == *at)
    }

    /// Tells the page what was chosen, and gives it the keyboard back.
    fn tell(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        if self.is_ready(cx) {
            self.page.read(cx).tell(&command);
        }
    }
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self.coming = None;
        self.asked += 1;
        self.page
            .update(cx, |page, cx| page.take_keyboard(window, cx));
        cx.notify();
    }

    fn show(&mut self, at: At, shown: Shown, heard: Option<Subscription>, cx: &mut Context<Self>) {
        self.coming = None;
        let next = Open {
            at,
            shown,
            within: None,
            _heard: heard,
        };
        // A list of a tool that had no room stands within the others that had none.
        let within = matches!(&next.at, At::Tool(id)
            if self.room(cx).rest.iter().any(|tool| tool.id == *id));
        if let Some(open) = &mut self.open
            && open.at == At::Rest
            && within
        {
            open.within = Some(Box::new(next));
        } else {
            self.open = Some(next);
        }
        cx.notify();
    }

    /// Opens what belongs to a control, or closes it where it is open.
    fn toggle(&mut self, at: At, with_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(&at) {
            return self.close(window, cx);
        }
        if self.is_ready(cx) {
            self.unfold(at, with_keys, window, cx);
        }
    }
    fn unfold(&mut self, at: At, with_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.asked += 1;
        self.coming = Some(at.clone());
        match at.clone() {
            At::Menu(id) => self.ask(at, Place::Menu, id, Layout::List, with_keys, window, cx),
            At::Tool(id) => self.unfold_tool(id, with_keys, window, cx),
            At::Menus => {
                let menus = self.frame(cx).head.iter().flat_map(|head| &head.menus);
                let entries = menus
                    .skip(self.room(cx).menus)
                    .map(|menu| {
                        Some(Item {
                            id: menu.id.clone(),
                            label: menu.label.clone(),
                            ..Item::default()
                        })
                    })
                    .collect();
                self.list(at, entries, Layout::List, with_keys, window, cx);
            }
            At::Find => {
                let page = self.page.clone();
                let find = cx.new(|cx| Find::new(page, window, cx));
                let heard =
                    cx.subscribe_in(&find, window, |this, _, found, window, cx| match found {
                        Found::Entry(id) => this.tell(Command::Run { id: id.clone() }, window, cx),
                        Found::Nothing => this.close(window, cx),
                    });
                find.focus_handle(cx).focus(window, cx);
                self.show(at, Shown::Find(find), Some(heard), cx);
            }
            At::Rest | At::People => self.show(at, Shown::Own, None, cx),
        }
    }

    fn tool(&self, id: &str, cx: &App) -> Option<Tool> {
        let frame = self.page.read(cx).frame();
        let actions = frame.head.iter().flat_map(|head| &head.actions);
        let mut all = frame
            .tools
            .iter()
            .flatten()
            .chain(&frame.side)
            .chain(actions);
        all.find(|tool| tool.id == id).cloned()
    }

    fn unfold_tool(
        &mut self,
        id: String,
        with_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tool) = self.tool(&id, cx) else {
            return;
        };
        let at = At::Tool(id.clone());
        let frame = self.page.read(cx).frame();
        let value = frame.stand(&id).value;
        match tool.kind {
            Kind::Select { options, .. } => {
                let value = value.map(|value| written(&value));
                let lies = self.lists.clone();
                let menu = cx.new(|cx| Menu::choices(&options, value.as_deref(), lies, cx));
                self.list_of(at, menu, with_keys, window, cx);
            }
            Kind::Color { reset, custom, .. } => {
                let (rows, value) = (frame.colors.clone(), value.map(|value| written(&value)));
                let colors = cx.new(|cx| Colors::new(rows, reset, custom, value, window, cx));
                let heard = cx.subscribe_in(&colors, window, move |this, _, took, window, cx| {
                    let id = id.clone();
                    match took {
                        Took::Color(value) => {
                            let value = value.clone();
                            this.tell(Command::Choose { id, value }, window, cx)
                        }
                        Took::Reset => this.tell(Command::Reset { id }, window, cx),
                        Took::Nothing => this.close(window, cx),
                    }
                });
                colors.focus_handle(cx).focus(window, cx);
                self.show(at, Shown::Colors(colors), Some(heard), cx);
            }
            Kind::Menu {
                panel: Some(Panel::Table),
                ..
            } => {
                let lies = self.lists.clone();
                let menu = cx.new(|cx| Menu::table(id, lies, cx));
                self.list_of(at, menu, with_keys, window, cx);
            }
            Kind::Menu {
                panel: Some(Panel::Page),
                ..
            } => self.panel(Place::Tool, id, window, cx),
            Kind::Menu { layout, .. } => {
                self.ask(at, Place::Tool, id, layout, with_keys, window, cx)
            }
            _ => {}
        }
    }

    /// Something of the page's under the pointer.
    fn panel(&mut self, place: Place, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let x = window.mouse_position().x - self.lies.get().left() - px(24.);
        let x = f32::from(x).max(0.);
        self.tell(Command::Panel { place, id, x }, window, cx);
    }

    /// Asks the page what stands in a menu now, and shows it.
    #[allow(clippy::too_many_arguments)]
    fn ask(
        &mut self,
        at: At,
        place: Place,
        id: String,
        layout: Layout,
        with_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = self.asked;
        let answer = self.page.update(cx, |page, _| {
            page.ask(|ask| Command::List { ask, place, id })
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(entries) = answer.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.asked == asked {
                    this.list(at, entries, layout, with_keys, window, cx);
                }
            });
        })
        .detach();
    }
    fn list(
        &mut self,
        at: At,
        entries: Vec<Entry>,
        layout: Layout,
        with_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drawings = menu::drawings(&entries, self.page.read(cx).frame());
        let lies = self.lists.clone();
        let menu = cx.new(|cx| Menu::new(entries, layout, drawings, lies, cx));
        self.list_of(at, menu, with_keys, window, cx);
    }
    fn list_of(
        &mut self,
        at: At,
        menu: Entity<Menu>,
        with_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if with_keys {
            menu.update(cx, |menu, cx| menu.begin(cx));
        }
        let from = at.clone();
        let heard = cx.subscribe_in(&menu, window, move |this, _, chose, window, cx| {
            this.chosen(&from, chose, window, cx);
        });
        menu.focus_handle(cx).focus(window, cx);
        self.show(at, Shown::Menu(menu), Some(heard), cx);
    }

    fn chosen(&mut self, from: &At, chose: &Chose, window: &mut Window, cx: &mut Context<Self>) {
        let place = match from {
            At::Tool(_) => Place::Tool,
            _ => Place::Menu,
        };
        match (chose, from) {
            (Chose::Nothing, _) => self.close(window, cx),
            (Chose::Entry(id), At::Menus) => self.unfold(At::Menu(id.clone()), false, window, cx),
            (Chose::Entry(item), At::Tool(id)) => {
                let (id, item) = (id.clone(), item.clone());
                let is_list = self
                    .tool(&id, cx)
                    .is_some_and(|tool| matches!(tool.kind, Kind::Select { .. }));
                let command = if is_list {
                    Command::Choose { id, value: item }
                } else {
                    Command::Pick { id, item }
                };
                self.tell(command, window, cx);
            }
            (Chose::Entry(id), _) => self.tell(Command::Run { id: id.clone() }, window, cx),
            (Chose::Table { id, rows, columns }, _) => {
                let (id, rows, columns) = (id.clone(), *rows, *columns);
                self.tell(
                    Command::Table {
                        place,
                        id,
                        rows,
                        columns,
                    },
                    window,
                    cx,
                );
            }
            (Chose::Panel(id), _) => self.panel(place, id.clone(), window, cx),
            (Chose::Beside(by), At::Menu(id)) => {
                let menus: Vec<_> = {
                    let head = &self.page.read(cx).frame().head;
                    let menus = head.iter().flat_map(|head| &head.menus);
                    menus.map(|menu| menu.id.clone()).collect()
                };
                let Some(at) = menus.iter().position(|menu| menu == id) else {
                    return;
                };
                let next = (at as isize + by).rem_euclid(menus.len() as isize) as usize;
                self.unfold(At::Menu(menus[next].clone()), true, window, cx);
            }
            (Chose::Beside(_), _) => {}
        }
    }

    /// A press beside a list closes it, whether it is meant for the document or for anything else of the client.
    fn press_outside(
        &mut self,
        press: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let within = |lies: &Bounds<Pixels>| lies.contains(&press.position);
        if self.lists.borrow().iter().any(within) {
            return;
        }
        // The control that is pressed hears of it after this.
        cx.defer_in(window, |this, window, cx| {
            if !this.pressed && this.open.is_some() {
                this.close(window, cx);
            }
        });
    }
    /// What was pressed is one of the frame's own controls: it says itself what becomes of the open list.
    fn takes_press(&mut self, cx: &mut Context<Self>) {
        self.pressed = true;
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = this.update(cx, |this, _| this.pressed = false);
        });
    }

    // How it looks.

    /// A control with what it opens under it. It opens where it is pressed, as a menu does, and with the keyboard.
    fn opener(&self, at: At, button: Button, off: bool, cx: &mut Context<Self>) -> gpui::Div {
        let open = self.is_open(&at);
        let (pressed, over) = (at.clone(), at.clone());
        let under = open.then(|| self.under(&at, cx)).flatten();
        div()
            .relative()
            .flex_none()
            .child(button)
            .when(!off, |place| {
                place
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.takes_press(cx);
                            this.toggle(pressed.clone(), false, window, cx);
                        }),
                    )
                    // Along the menus the pointer opens the next one, once one is open.
                    .on_mouse_move(cx.listener(move |this, _, window, cx| {
                        let menus = matches!(over, At::Menu(_))
                            && matches!(
                                &this.open,
                                Some(Open {
                                    at: At::Menu(_),
                                    ..
                                })
                            );
                        if menus && !this.is_open(&over) && this.coming.as_ref() != Some(&over) {
                            this.unfold(over.clone(), false, window, cx);
                        }
                    }))
            })
            .children(under)
    }

    fn under(&self, at: &At, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut open = self.open.as_ref()?;
        let mut depth = 1;
        if open.at != *at {
            open = open.within.as_deref()?;
            depth = 2;
        }
        let content = match &open.shown {
            Shown::Menu(menu) => menu.clone().into_any_element(),
            Shown::Colors(colors) => colors.clone().into_any_element(),
            Shown::Find(find) => find.clone().into_any_element(),
            Shown::Own => match at {
                At::Rest => self.rest(cx),
                _ => self.people(cx),
            },
        };
        Some(
            div()
                .absolute()
                .left_0()
                .top_full()
                .pt(px(2.))
                .child(
                    deferred(
                        anchored().snap_to_window_with_margin(px(8.)).child(
                            div()
                                .occlude()
                                .relative()
                                .child(content)
                                .child(lies_here(&self.lists))
                                .on_mouse_down_out(cx.listener(Self::press_outside)),
                        ),
                    )
                    .with_priority(depth),
                )
                .into_any_element(),
        )
    }
}

/// A value of a control as the page writes it.
fn written(value: &Value) -> SharedString {
    match value {
        Value::Number(number) => number.to_string().into(),
        Value::Text(text) => text.clone(),
    }
}

/// An icon of the page's own set, or the mark of a kind of file.
fn drawing(
    icon: &str,
    drawn: Option<&Arc<[u8]>>,
    size: f32,
    color: Hsla,
    cx: &App,
) -> Option<AnyElement> {
    if let Some(kind) = icon.strip_prefix("kind:") {
        return Some(ows_ui::kind::mark(kind, size, cx));
    }
    let icon = Icon::empty().data(drawn?).size(px(size)).flex_none();
    Some(icon.text_color(color).into_any_element())
}

/// A button of the frame: without a ground until the pointer is on it, and in the color of what is chosen while its
/// format is on.
fn quiet_button(id: impl Into<gpui::ElementId>, on: bool, cx: &App) -> Button {
    let paint = cx.paint();
    let button = parts::small_button(id).px(px(8.)).text_size(px(13.));
    if !on {
        return button.ghost();
    }
    let (ground, ink) = (paint.primary_container, paint.on_primary_container);
    let own = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(ink)
        .hover(over(ink, 0.08, ground))
        .active(over(ink, 0.16, ground));
    button.custom(own).bg(ground)
}

/// The keys that are held, as the page names them, in the order in which the Mac writes them.
const HELD: [(&str, &str); 4] = [("Ctrl", "⌃"), ("Option", "⌥"), ("Shift", "⇧"), ("⌘", "⌘")];
/// Keys as the Mac writes them. The page has a sign for one of them and names the others: `⌘+Shift+X`.
fn keys(written: &str) -> String {
    let mut held: Vec<_> = written.split('+').collect();
    let key = held.pop().unwrap_or_default();
    if key.is_empty()
        || !held
            .iter()
            .all(|name| HELD.iter().any(|one| one.0 == *name))
    {
        return written.into();
    }
    let signs = HELD.iter().filter(|(name, _)| held.contains(name));
    signs.map(|(_, sign)| *sign).chain([key]).collect()
}

/// What does nothing yet, since the document is not there.
fn muted(part: gpui::Div, is_muted: bool) -> gpui::Div {
    part.when(is_muted, |part| part.opacity(0.45))
}

/// How wide a text of the frame is, near enough to know how much has room.
fn wide(text: &str) -> f32 {
    text.chars()
        .map(|letter| match letter {
            '%' | '@' | 'M' | 'W' | 'm' | 'w' => 12.,
            '0'..='9' | 'A'..='Z' => 9.,
            letter if letter.is_ascii() => 7.,
            _ => 13.,
        })
        .sum()
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_numbers(window, cx);
        let paint = cx.paint();
        let has_head = self.frame(cx).head.is_some();
        let (lies, this) = (self.lies.clone(), cx.weak_entity());
        // How much has room is known once the rows were drawn, and again when the window is another size.
        let keep = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            if lies.replace(bounds).size.width != bounds.size.width {
                let this = this.clone();
                window.on_next_frame(move |_, cx| {
                    let _ = this.update(cx, |_, cx| cx.notify());
                });
            }
        };
        let rows = column()
            .relative()
            .flex_none()
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .child(canvas(keep, |_, _, _, _| {}).absolute().inset_0());
        if !has_head {
            // The row has its place before the page says what stands in it, so that the document does not jump.
            return rows.when(self.is_expected(cx) && self.high > 0., |rows| {
                let tools = [22., 60., 46., 22., 22., 84., 72., 22., 22., 22., 64.];
                let tools = tools.map(|width| pill(width, 12., cx));
                rows.h(px(self.high))
                    .border_b_1()
                    .border_color(paint.divider_soft)
                    .child(breathing(
                        "tools-come",
                        row().h_full().px(px(16.)).gap(px(16.)).children(tools),
                    ))
            });
        }
        let room = self.room(cx);
        let ready = self.is_ready(cx);
        rows.when(room.has_tools(), |rows| {
            let tools = muted(div().relative(), !ready).child(self.toolbar(&room, cx));
            rows.child(tools.named(if ready { "tools" } else { "tools-waiting" }))
        })
    }
}
