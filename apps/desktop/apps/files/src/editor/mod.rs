//! The frame around an editor: its menus, its toolbar and what stands beside them, drawn by the client. The page draws
//! the document, says what the frame holds and does what is chosen in it (`ows_web::frame`). The menus and what is done
//! with the file stand in the window's bar, beside its name.

mod bar;
mod colors;
mod find;
mod menu;
mod pieces;
mod tools;

use crate::outline::{breathing, pill};
pub(crate) use bar::{Bar, Shape, between};
use colors::{Colors, Took};
use find::{Find, Found};
use gpui::{
    Anchor, AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Task, Window, anchored, canvas, deferred,
    div, prelude::FluentBuilder, px,
};
use gpui_component::{button::Button, input::InputState};
use menu::{Chose, Menu, Wears};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    parts::{column, row},
    share::{self, Action, Shared},
};
use ows_web::{
    Happened, WebPage,
    frame::{
        self, Command, Entry, Frame, Head, Item, Kept, Keys, Kind, Layout, Panel, Place, Tool,
        Value,
    },
};
pub(crate) use pieces::{bare, small_caret, tile};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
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

/// How long a page that has drawn may take to say what its frame holds, on a slow or a busy computer. One that says
/// nothing until then shows something else than the file. The row keeps its place that long: a document that lost it and
/// got it back would jump twice.
const PATIENCE: Duration = Duration::from_secs(5);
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
/// An entry of the client's own: the star among the menus of a board.
const STAR: &str = "own.star";
/// Entries of the page's menu that the client does itself, over its own window.
const SHARE: &str = "file.share.people";
const CHAT: &str = "file.share.chat";
const EMAIL: &str = "file.email";
const LINK: &str = "file.share.link";
/// The one that lists the protected parts of a file, and the kinds of files that have it.
const PARTS: &str = "file.parts";
const WITH_PARTS: [&str; 6] = ["doc", "smartdoc", "sheet", "slide", "board", "base"];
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
    shape: Shape,
    /// The person has put the name and the menus away.
    hidden: bool,
    /// The keys that were pressed in the page last and are done.
    keyed: Option<(u64, Keys)>,
    /// The field of a number that is typed in.
    typed_in: Option<FocusHandle>,
    /// What is open and drawn with the frame itself has the keyboard with this.
    focus: FocusHandle,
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
        let framed = cx.subscribe_in(&page, window, |this, page, happened, window, cx| {
            if let Happened::Framed = happened {
                let keyed = page.read(cx).frame().keys;
                if std::mem::replace(&mut this.keyed, keyed) != keyed
                    && let Some((_, keys)) = keyed
                {
                    return this.heed(keys, window, cx);
                }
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
        // One that comes from another window has said everything already.
        let said = page.read(cx).frame().is_whole();
        let kept = (waits && !said).then(kept).flatten();
        let keyed = page.read(cx).frame().keys;
        Self {
            page,
            shape: Shape::of(kind),
            hidden: false,
            keyed,
            typed_in: None,
            focus: cx.focus_handle(),
            open: None,
            lies: Rc::default(),
            wide: 0.,
            numbers: HashMap::new(),
            lists: Lies::default(),
            asked: 0,
            coming: None,
            pressed: false,
            waits,
            said,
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
    /// The file as sharing takes it, with the way to its protected parts.
    fn shared(&self, head: &Head, cx: &mut Context<Self>) -> Shared {
        let file = &head.file;
        let mut shared = Shared::new(&file.id, &file.kind, file.name.to_string());
        if WITH_PARTS.contains(&file.kind.as_str()) {
            let view = cx.weak_entity();
            shared.parts = Some(Rc::new(move |window, cx| {
                let _ = view.update(cx, |this, cx| {
                    let id = PARTS.to_owned();
                    this.tell(Command::Run { id }, window, cx);
                });
            }));
        }
        shared
    }
    /// Shares the file where an entry of the page's own menu says so.
    fn shares(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let way = match id {
            SHARE => Action::Manage,
            CHAT => Action::Chat,
            EMAIL => Action::Mail,
            LINK => Action::Copy,
            _ => return false,
        };
        let Some(head) = self.frame(cx).head.clone() else {
            return false;
        };
        let shared = self.shared(&head, cx);
        share::run(way, shared, window, cx);
        true
    }

    fn tell(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        if let Command::Run { id } = &command
            && self.shares(id, window, cx)
        {
            return;
        }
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
            if self.room(cx).rest.iter().flatten().any(|tool| tool.id == *id));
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
                let (page, lies) = (self.page.clone(), self.lists.clone());
                let find = cx.new(|cx| Find::new(page, lies, window, cx));
                let heard =
                    cx.subscribe_in(&find, window, |this, _, found, window, cx| match found {
                        Found::Entry(id) => this.tell(Command::Run { id: id.clone() }, window, cx),
                        Found::Panel(id) => {
                            let left = this.lists.borrow().first().map(|list| list.left());
                            let left = left.unwrap_or(window.mouse_position().x);
                            this.panel(Place::Menu, id.clone(), left, window, cx)
                        }
                        Found::Nothing => this.close(window, cx),
                    });
                find.focus_handle(cx).focus(window, cx);
                self.show(at, Shown::Find(find), Some(heard), cx);
            }
            At::Rest | At::People => {
                self.focus.focus(window, cx);
                self.show(at, Shown::Own, None, cx);
            }
        }
    }
    /// The search of the menus, while it is open.
    fn finding(&self) -> Option<Entity<Find>> {
        match &self.open {
            Some(Open {
                shown: Shown::Find(find),
                ..
            }) => Some(find.clone()),
            _ => None,
        }
    }

    /// Keys that the person pressed in the document, for something of the frame.
    fn heed(&mut self, keys: Keys, window: &mut Window, cx: &mut Context<Self>) {
        match keys {
            Keys::Search if self.has_tools(cx) && !self.is_open(&At::Find) => {
                self.toggle(At::Find, true, window, cx);
            }
            Keys::Hide if self.has_tools(cx) => self.hide_menus(!self.hidden, window, cx),
            _ => {}
        }
    }
    /// Whether the name and the menus are away, so that the document has their room.
    pub(crate) fn is_hidden(&self) -> bool {
        self.hidden
    }
    pub(crate) fn hide_menus(&mut self, hidden: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.hidden = hidden;
        self.close(window, cx);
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
                let drawings = menu::drawings(&[], frame);
                let wears = self.wears(&at, cx);
                let menu = cx.new(|cx| {
                    Menu::choices(&options, value.as_deref(), drawings, lies, cx).wearing(wears)
                });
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
            } => {
                let left = window.mouse_position().x - px(24.);
                self.panel(Place::Tool, id, left, window, cx)
            }
            Kind::Menu { layout, .. } => {
                self.ask(at, Place::Tool, id, layout, with_keys, window, cx)
            }
            _ => {}
        }
    }

    /// Something of the page's, which begins at this place of the window.
    fn panel(
        &mut self,
        place: Place,
        id: String,
        left: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let x = f32::from(left - self.lies.get().left()).max(0.);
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
        let mut entries = entries;
        if self.shape == Shape::Board
            && at == At::Menu(bar::ALL.to_owned())
            && let Some(head) = &self.frame(cx).head
        {
            // A board has no place for the star but this.
            let (icon, text) = bar::star_of(head);
            let star = Item {
                id: STAR.into(),
                label: cx.text(text),
                icon: Some(icon.into()),
                ..Item::default()
            };
            entries.splice(0..0, [Some(star), None]);
        }
        let drawings = menu::drawings(&entries, self.page.read(cx).frame());
        let (lies, wears) = (self.lists.clone(), self.wears(&at, cx));
        let menu = cx.new(|cx| Menu::new(entries, layout, drawings, lies, cx).wearing(wears));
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

    /// Whether a control stands in the head and not in the toolbar.
    fn is_action(&self, id: &str, cx: &App) -> bool {
        let head = self.frame(cx).head.as_ref();
        head.is_some_and(|head| head.actions.iter().any(|tool| tool.id == id))
    }
    /// What the list of a control is drawn like.
    fn wears(&self, at: &At, cx: &App) -> Wears {
        match at {
            At::Tool(id) => {
                let frame = self.frame(cx);
                let tool = self.tool(id, cx);
                let width = tool.map(|tool| tools::button_width(&tool, &frame.stand(id), cx));
                Wears::List(width.unwrap_or_default())
            }
            _ => Wears::Menu,
        }
    }

    fn chosen(&mut self, from: &At, chose: &Chose, window: &mut Window, cx: &mut Context<Self>) {
        let place = match from {
            At::Tool(_) => Place::Tool,
            _ => Place::Menu,
        };
        match (chose, from) {
            (Chose::Nothing, _) => self.close(window, cx),
            (Chose::Entry(id), At::Menu(_)) if id == STAR => self.tell(Command::Star, window, cx),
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
            (Chose::Panel(id), _) => {
                // Under the pointer, or where the menu begins that was gone through with the keys.
                let pointer = window.mouse_position();
                let left = {
                    let lists = self.lists.borrow();
                    let pressed = lists.iter().any(|list| list.contains(&pointer));
                    let last = lists.last().filter(|_| !pressed);
                    last.map_or(pointer.x - px(24.), |list| list.left())
                };
                self.panel(place, id.clone(), left, window, cx)
            }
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
        if self.lists.borrow().iter().any(within)
            || (self.is_open(&At::People) && ows_ui::who::is_on(window, cx))
        {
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
            // It stands in the row of the tools, and not under its button.
            Shown::Find(_) => return None,
            Shown::Own => {
                let own = match at {
                    At::Rest => self.rest(cx),
                    _ => self.people(cx),
                };
                div()
                    .key_context("Popover")
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|this, press: &KeyDownEvent, window, cx| {
                        if press.keystroke.key == "escape" {
                            this.close(window, cx);
                        }
                    }))
                    .child(own)
                    .into_any_element()
            }
        };
        let apart = match (at, &open.shown) {
            (_, Shown::Colors(_)) => 4.,
            (At::People, _) => 5.,
            (At::Menu(id), _) if id == bar::ALL && self.shape == Shape::Board => 12.,
            (At::Menu(id), _) if id == bar::ALL => 10.,
            (At::Menu(_) | At::Menus, _) => 0.,
            (At::Tool(id), _) if self.is_action(id, cx) => 4.,
            _ => 2.,
        };
        // What stands at the end of its row opens towards the middle.
        let at_end = match at {
            At::People | At::Rest => true,
            At::Menu(id) => id == bar::ALL && self.shape != Shape::Board,
            At::Tool(id) => {
                let frame = self.frame(cx);
                let mut in_row = frame.tools.iter().flatten();
                !in_row.any(|tool| tool.id == *id)
            }
            _ => false,
        };
        Some(
            div()
                .absolute()
                .map(|place| match at_end {
                    true => place.at_end(),
                    false => place.at_start(),
                })
                .top_full()
                .pt(px(apart))
                .child(
                    deferred(
                        anchored()
                            .anchor(if at_end {
                                Anchor::TopRight
                            } else {
                                Anchor::TopLeft
                            })
                            .snap_to_window_with_margin(px(8.))
                            .child(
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

/// The keys that are held, as the page names them, in the order in which they are written: on the Mac by their signs, and
/// elsewhere by their names.
const HELD: [(&str, &str, &str); 5] = [
    ("Ctrl", "⌃", "Ctrl"),
    ("Option", "⌥", "Alt"),
    ("Alt", "⌥", "Alt"),
    ("Shift", "⇧", "Shift"),
    ("⌘", "⌘", "Ctrl"),
];
/// Keys as the computer writes them. The page has a sign for one of them and names the others: `⌘+Shift+X`.
fn keys(written: &str) -> String {
    keys_of(written, cfg!(target_os = "macos"))
}
fn keys_of(written: &str, is_mac: bool) -> String {
    let mut held: Vec<_> = written.split('+').collect();
    let key = held.pop().unwrap_or_default();
    if key.is_empty()
        || !held
            .iter()
            .all(|name| HELD.iter().any(|one| one.0 == *name))
    {
        return written.into();
    }
    let keys = HELD.iter().filter(|(name, ..)| held.contains(name));
    let keys = keys.map(|(_, sign, name)| if is_mac { *sign } else { *name });
    let keys: Vec<_> = keys.chain([key]).collect();
    keys.join(if is_mac { "" } else { "+" })
}

/// What does nothing yet, since the document is not there.
fn muted(part: gpui::Div, is_muted: bool) -> gpui::Div {
    part.when(is_muted, |part| part.opacity(0.45))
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
            .text_color(paint.on_surface)
            .child(canvas(keep, |_, _, _, _| {}).absolute().inset_0());
        if !has_head {
            // The row has its place before the page says what stands in it, so that the document does not jump.
            return rows.when(self.is_expected(cx) && self.high > 0., |rows| {
                let tools = [22., 60., 46., 22., 22., 84., 72., 22., 22., 22., 64.];
                let tools = tools.map(|width| pill(width, 12., cx));
                rows.h(px(self.high))
                    .bg(paint.surface_container_low)
                    .border_b_1()
                    .border_color(paint.outline_variant)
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
