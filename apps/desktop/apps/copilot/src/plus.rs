//! What can be added to a question: the menu of the button at the left of the field. Files, and one step further the
//! projects, the skills, the apps and the connections it is about. The page's is `ComposerMenu.tsx`.

use crate::{
    bounds::sign,
    composer::Composer,
    frame::is_member,
    sources::{self, Kind, Source},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, IntoElement, KeyBinding,
    KeyDownEvent, MouseButton, ParentElement, Role, ScrollHandle, SharedString, Stateful, Styled,
    Subscription, Window, actions, deferred, div, prelude::*, px, relative,
};
use gpui_component::{
    Sizable,
    input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp},
    spinner::Spinner,
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words, Workspace,
    cut::cut,
    look::over,
    open,
    parts::{bare_input, column, icon_button, large, lifted, quiet, row, symbol},
    tip::Tip,
};
use std::rc::Rc;

/// How high an entry is, and how many of them are seen at once: more where the editors stand over the apps.
const ROW: f32 = 37.;
const SEEN: f32 = 6.;
const SEEN_WITH_EDITORS: f32 = 8.;

actions!(assistant, [LeaveAdds]);
const CONTEXT: &str = "AssistantAdds";

/// Escape leaves the menu before it closes the panel that the menu stands in, whose key it is as well.
pub fn keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", LeaveAdds, Some(CONTEXT))]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Branch {
    Projects,
    Skills,
    Apps,
    Connectors,
}
impl Branch {
    fn name(self) -> &'static str {
        match self {
            Self::Projects => "projects",
            Self::Skills => "skills",
            Self::Apps => "apps",
            Self::Connectors => "connectors",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Projects => "copilot.project.group",
            Self::Skills => "copilot.composer.skills",
            Self::Apps => "copilot.composer.apps",
            Self::Connectors => "copilot.bp29.mode.connectors",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Projects => "folder_special",
            Self::Skills => "menu_book",
            Self::Apps => "flip_to_front",
            Self::Connectors => "link",
        }
    }
    fn finds(self) -> &'static str {
        match self {
            Self::Projects => "copilot.project.find",
            Self::Skills => "copilot.composer.findSkill",
            Self::Apps | Self::Connectors => "copilot.source.find",
        }
    }
    /// What is said where there is nothing to choose.
    fn nothing(self, looks: bool) -> &'static str {
        match self {
            Self::Projects => "copilot.project.empty",
            Self::Skills => "copilot.composer.noSkills",
            Self::Connectors if !looks => "copilot.composer.noConnections",
            Self::Apps | Self::Connectors => "copilot.source.empty",
        }
    }
}

/// The menu while it is open.
pub struct Adds {
    branch: Option<Branch>,
    find: Option<Entity<InputState>>,
    /// Which entry the arrows have come to.
    at: Option<usize>,
    projects: Loaded<Vec<Source>>,
    /// Raised by each question for projects: an answer to an older one is out of date.
    turn: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _heard: Option<Subscription>,
}

type Press = Rc<dyn Fn(&mut Composer, &mut Window, &mut Context<Composer>)>;

/// One entry, as it is drawn and as the keyboard takes it.
struct Item {
    name: String,
    icon: &'static str,
    words: SharedString,
    /// More about it, behind its name; for a connection under it.
    detail: String,
    chosen: bool,
    /// Whether it leads one step further.
    leads: bool,
    /// Why it cannot be chosen now.
    off: Option<SharedString>,
    press: Press,
    /// Whether a line stands over it.
    apart: bool,
    /// Whether it is an editor: they stand over the other entries, two beside each other.
    makes: bool,
}
impl Item {
    fn new(
        name: impl Into<String>,
        icon: &'static str,
        words: SharedString,
        press: impl Fn(&mut Composer, &mut Window, &mut Context<Composer>) + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            icon,
            words,
            detail: String::new(),
            chosen: false,
            leads: false,
            off: None,
            press: Rc::new(press),
            apart: false,
            makes: false,
        }
    }
    fn off(mut self, why: Option<SharedString>) -> Self {
        self.off = why;
        self
    }
    fn apart(mut self) -> Self {
        self.apart = true;
        self
    }
}

/// Which line of a list an entry is on. The editors come first, two on a line; a heading stands over them and another
/// over what follows.
fn line_of(at: usize, editors: usize) -> usize {
    match at < editors {
        true => 1 + at / 2,
        false if editors == 0 => at,
        false => 2 + editors.div_ceil(2) + at - editors,
    }
}

fn heading(id: &str, cx: &App) -> AnyElement {
    let words = quiet(cx.text(id), cx).font_weight(MEDIUM);
    let words = words.text_size(px(12.)).line_height(px(16.));
    let words = words.flex_none().px(px(10.)).py(px(4.));
    words.into_any_element()
}

impl Composer {
    /// The round button, which opens the menu over the field and closes it.
    pub fn plus(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
        let pressed = over(ink, 0.14, ground);
        let words = cx.text("copilot.composer.add");
        let is_open = self.adds.is_some();
        let tip = words.clone();
        row()
            .id("add")
            .role(Role::Button)
            .aria_label(words)
            .aria_expanded(is_open)
            .tab_index(0)
            .relative()
            .flex_none()
            .justify_center()
            .size(px(32.))
            .rounded_full()
            .border_2()
            .border_color(gpui::transparent_black())
            .bg(if is_open { pressed } else { ground })
            .text_color(ink)
            .cursor_pointer()
            .hover(|plus| plus.bg(pressed))
            .focus_visible(|plus| plus.border_color(paint.focus_ring))
            .when(!is_open, |plus| plus.tip(tip))
            .child(large("add").size(px(24.)))
            // The press that closes the menu does not open it again.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.closes = this.just_closed),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                if !std::mem::take(&mut this.closes) {
                    this.open_adds(window, cx);
                }
            }))
            .named("add")
            .into_any_element()
    }

    fn open_adds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.adds = Some(Adds {
            branch: None,
            find: None,
            at: None,
            projects: Loaded::Waiting,
            turn: 0,
            focus,
            scroll: ScrollHandle::new(),
            _heard: None,
        });
        self.offers.leave();
        cx.notify();
    }
    fn close_adds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adds = None;
        self.focus(window, cx);
        cx.notify();
    }
    /// Goes into one of the lists, or back out of it.
    fn branch(&mut self, branch: Option<Branch>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adds) = &mut self.adds else {
            return;
        };
        adds.branch = branch;
        adds.at = None;
        adds.scroll = ScrollHandle::new();
        self.find_adds(false, window, cx);
        if branch == Some(Branch::Projects) {
            self.ask_projects(cx);
        }
    }
    /// Opens the search of a list, or closes it.
    fn find_adds(&mut self, finds: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adds) = &mut self.adds else {
            return;
        };
        let had = adds.find.take().is_some();
        let Some(branch) = adds.branch.filter(|_| finds) else {
            adds._heard = None;
            adds.focus.focus(window, cx);
            // The whole list again.
            if had && adds.branch == Some(Branch::Projects) {
                self.ask_projects(cx);
            }
            return cx.notify();
        };
        let hint = cx.text(branch.finds());
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        find.update(cx, |find, cx| find.focus(window, cx));
        adds._heard = Some(cx.subscribe(&find, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(adds) = &mut this.adds {
                    adds.at = None;
                    if adds.branch == Some(Branch::Projects) {
                        this.ask_projects(cx);
                    }
                }
                cx.notify();
            }
        }));
        adds.find = Some(find);
        cx.notify();
    }
    fn looks_for(&self, cx: &App) -> String {
        let find = self.adds.as_ref().and_then(|adds| adds.find.as_ref());
        find.map_or_else(String::new, |find| {
            find.read(cx).value().trim().to_lowercase()
        })
    }
    fn ask_projects(&mut self, cx: &mut Context<Self>) {
        let (query, recent) = (self.looks_for(cx), sources::recent(cx));
        let Some(adds) = &mut self.adds else {
            return;
        };
        adds.turn += 1;
        adds.projects = Loaded::Waiting;
        let turn = adds.turn;
        cx.work(
            move |api| sources::projects(&api, &query, &recent, 20),
            move |this, answer, cx| {
                if let Some(adds) = this.adds.as_mut().filter(|adds| adds.turn == turn) {
                    adds.projects.take(answer);
                    cx.notify();
                }
            },
        );
    }

    /// The first step: what kind of thing is added.
    fn roots(&self, cx: &App) -> Vec<Item> {
        let mut items = vec![];
        let closed = self.closed_to_files(cx);
        // An answer that is being written takes words alone.
        if !self.busy {
            let upload = Item::new(
                "add-file",
                "attach_file",
                cx.text("copilot.composer.uploadFromComputer"),
                |this, window, cx| {
                    this.close_adds(window, cx);
                    this.ask_files(window, cx);
                },
            );
            let drive = Item::new(
                "add-drive",
                "folder_open",
                cx.text("copilot.composer.addFromDrive"),
                |this, window, cx| {
                    this.close_adds(window, cx);
                    this.ask_drive(window, cx);
                },
            );
            items.push(upload.off(closed.clone()));
            items.push(drive.off(closed.clone()));
        }
        let workspace = Workspace::of(cx);
        let about_projects = self.about_projects();
        let connected = |one: &Source| matches!(one.kind, Kind::Connection { .. });
        let with_files = (!self.files.is_empty()).then(|| cx.text("copilot.source.removeFiles"));
        let mut lead = |branch: Branch, off: Option<SharedString>, apart: bool| {
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.branch(Some(branch), window, cx);
            };
            let words = cx.text(branch.title());
            let name = format!("add-{}", branch.name());
            let mut item = Item::new(name, branch.icon(), words, press).off(off);
            item.leads = true;
            item.apart = apart;
            items.push(item);
        };
        let has_projects = !self.busy
            && self.files.is_empty()
            && workspace.has("projects")
            && !self.sources.iter().any(connected);
        if has_projects {
            lead(Branch::Projects, None, true);
        }
        let limited = !self.busy && !self.sources.is_empty() && !about_projects;
        let off = limited.then(|| cx.text("copilot.source.removeSources"));
        lead(Branch::Skills, off, !self.busy && !has_projects);
        if !self.busy {
            lead(Branch::Apps, with_files.clone(), false);
            if workspace.has("automation") {
                let off = match about_projects {
                    true => Some(cx.text("copilot.composer.leaveProject")),
                    false => with_files,
                };
                lead(Branch::Connectors, off, false);
            }
        }
        if workspace.has("calendar") && workspace.has("meet") && is_member(cx) {
            let one = self.sources.iter().filter(|one| one.is_project()).count() == 1;
            let words = match one {
                true => "copilot.composer.scheduleProject",
                false => "copilot.composer.schedule",
            };
            let schedule = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.close_adds(window, cx);
                let to = Route::of(["calendar"]).with("create", "meeting");
                open(to, window, cx);
            };
            let item = Item::new("add-meeting", "calendar_month", cx.text(words), schedule);
            items.push(item.apart());
        }
        items
    }

    /// What one of the lists offers, as far as it fits what is looked for.
    fn choices(&self, branch: Branch, cx: &App) -> Vec<Item> {
        let query = self.looks_for(cx);
        let fits = |text: &str| text.to_lowercase().contains(&query);
        let full = self.sources.len() >= sources::MOST;
        let most = [("count", sources::MOST.into())];
        let full = full.then(|| cx.text_with("copilot.project.limit", &most));
        let connected = |one: &&Source| matches!(one.kind, Kind::Connection { .. });
        let list: Vec<&Source> = match branch {
            Branch::Skills => {
                let words = self.text(cx);
                let skills = self.skills().iter();
                let skills = skills.filter(|one| fits(&one.name) || fits(&one.description));
                let skills = skills.map(|skill| {
                    let word = format!("@{} ", skill.name);
                    let chosen = words.contains(word.trim_end());
                    let write =
                        move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                            this.name_it(&word, window, cx);
                        };
                    let name = format!("choose {}", skill.name);
                    let mut item = Item::new(name, branch.icon(), (&skill.name).into(), write);
                    item.chosen = chosen;
                    item
                });
                return skills.collect();
            }
            Branch::Projects => {
                let projects = self.adds.as_ref().and_then(|adds| adds.projects.ready());
                projects.into_iter().flatten().collect()
            }
            Branch::Connectors => self.known().iter().filter(connected).collect(),
            Branch::Apps => {
                let own = self.known().iter().filter(|one| !connected(one));
                // An app is offered once. What has a sign of its own is a source, but no app: a search finds it.
                let is_app = |one: &&Source| !query.is_empty() || one.is_app();
                own.filter(is_app).collect()
            }
        };
        let list = list
            .into_iter()
            .filter(|one| one.is_project() || one.fits(&query, cx.language()));
        let editors = match branch {
            Branch::Apps => self.editors(&query, cx),
            _ => vec![],
        };
        let editors = editors.into_iter().map(|editor| {
            let (name, icon) = (format!("make {}", editor.id), editor.icon);
            let words = editor.name.clone().into();
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.editor = Some(editor.clone());
                this.name_it(&editor.mention(), window, cx);
            };
            let mut item = Item::new(name, icon, words, press);
            item.makes = true;
            item
        });
        let items = list.map(|source| {
            let chosen = self.sources.iter().any(|one| one.kind == source.kind);
            let one = source.clone();
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.turn_source(&one, window, cx);
            };
            let name = format!("choose {}", source.name);
            let mut item = Item::new(name, source.icon, (&source.name).into(), press);
            item.detail.clone_from(&source.detail);
            item.chosen = chosen;
            item.off(full.clone().filter(|_| !chosen))
        });
        editors.chain(items).collect()
    }

    /// A project is named in the question itself. An app or a connection stands over the field, and is taken away by the
    /// same press again.
    fn turn_source(&mut self, source: &Source, window: &mut Window, cx: &mut Context<Self>) {
        let there = self.sources.iter().position(|one| one.kind == source.kind);
        match there {
            Some(_) if source.is_project() => self.close_adds(window, cx),
            Some(at) => {
                self.sources.remove(at);
            }
            None => {
                self.choose_source(source.clone(), window, cx);
                let taken = self.sources.iter().any(|one| one.kind == source.kind);
                if taken && source.is_project() {
                    self.name_it(&format!("{} ", source.mention()), window, cx);
                }
            }
        }
        cx.notify();
    }
    /// Puts a name where the person writes, once.
    fn name_it(&mut self, word: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_adds(window, cx);
        if self.text(cx).contains(word.trim_end()) {
            return;
        }
        self.field.update(cx, |field, cx| {
            field.insert(word.to_owned(), window, cx);
        });
        self.offers.leave();
    }

    fn items(&self, cx: &App) -> Vec<Item> {
        match self.adds.as_ref().and_then(|adds| adds.branch) {
            Some(branch) => self.choices(branch, cx),
            None => self.roots(cx),
        }
    }
    fn walk_adds(&mut self, by: isize, cx: &mut Context<Self>) {
        let items = self.items(cx);
        let editors = items.iter().filter(|item| item.makes).count();
        let can: Vec<_> = (items.iter().enumerate())
            .filter(|(_, item)| item.off.is_none())
            .map(|(at, _)| at)
            .collect();
        let Some(adds) = &mut self.adds else {
            return;
        };
        if can.is_empty() {
            return;
        }
        let now = adds.at.and_then(|at| can.iter().position(|one| *one == at));
        let next = match now {
            Some(now) => (now as isize + by).rem_euclid(can.len() as isize) as usize,
            None if by < 0 => can.len() - 1,
            None => 0,
        };
        adds.at = Some(can[next]);
        adds.scroll.scroll_to_item(line_of(can[next], editors));
        cx.notify();
    }
    fn take_adds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adds) = &self.adds else {
            return;
        };
        let at = adds.at.or(adds.find.as_ref().map(|_| 0));
        let items = self.items(cx);
        let item = at.and_then(|at| items.get(at));
        if let Some(item) = item.filter(|item| item.off.is_none()) {
            let press = item.press.clone();
            press(self, window, cx);
        }
    }
    /// One step back: out of the search, out of the list, and out of the menu.
    fn leave_adds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.adds {
            Some(adds) if adds.find.is_some() => self.find_adds(false, window, cx),
            Some(adds) if adds.branch.is_some() => self.branch(None, window, cx),
            _ => self.close_adds(window, cx),
        }
    }
    fn key_in_adds(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adds) = &self.adds else {
            return;
        };
        // What is written into the search is the search's.
        if adds.find.is_some() {
            return;
        }
        let key = &event.keystroke;
        let in_list = adds.branch.is_some();
        match key.key.as_str() {
            "down" => self.walk_adds(1, cx),
            "up" => self.walk_adds(-1, cx),
            "left" if in_list => self.leave_adds(window, cx),
            "right" => {
                let leads = |at: usize| self.items(cx).get(at).is_some_and(|item| item.leads);
                if adds.at.is_some_and(leads) {
                    self.take_adds(window, cx);
                }
            }
            "enter" | "space" => self.take_adds(window, cx),
            _ => {
                // A letter begins the search.
                let letter = key.key_char.clone().filter(|letter| {
                    in_list
                        && !key.modifiers.platform
                        && !key.modifiers.control
                        && !letter.trim().is_empty()
                });
                let Some(letter) = letter else {
                    return;
                };
                self.find_adds(true, window, cx);
                let find = self.adds.as_ref().and_then(|adds| adds.find.clone());
                if let Some(find) = find {
                    find.update(cx, |find, cx| find.insert(letter, window, cx));
                }
            }
        }
        cx.stop_propagation();
    }

    /// The menu over the field.
    pub fn adding(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let adds = self.adds.as_ref()?;
        let paint = cx.paint();
        let line = || {
            div()
                .h(px(1.))
                .flex_none()
                .my(px(4.))
                .bg(paint.outline_variant)
        };
        let mut parts: Vec<AnyElement> = vec![];
        let connections = adds.branch == Some(Branch::Connectors);
        let mut rows: Vec<AnyElement> = vec![];
        let mut items = self.items(cx);
        let others = items.split_off(items.iter().take_while(|item| item.makes).count());
        let editors = items.len();
        let mut items = items.into_iter().enumerate().peekable();
        if editors > 0 {
            rows.push(heading("copilot.composer.editors", cx));
        }
        while items.peek().is_some() {
            let pair = items.by_ref().take(2).collect::<Vec<_>>();
            let pair = pair.into_iter().map(|(at, item)| {
                let entry = self.entry(at, item, adds.at == Some(at), false, cx);
                div().w(relative(0.5)).min_w_0().child(entry)
            });
            let pair = row()
                .flex_none()
                .w_full()
                .children(pair.collect::<Vec<_>>());
            rows.push(pair.into_any_element());
        }
        if editors > 0 && !others.is_empty() {
            rows.push(heading("copilot.source.workspace", cx));
        }
        for (at, item) in (editors..).zip(others) {
            // With the line over it an entry is one child still: the arrows scroll to it by its number.
            let over = (item.apart && at > 0).then(line);
            let row = self.entry(at, item, adds.at == Some(at), connections, cx);
            rows.push(
                column()
                    .flex_none()
                    .children(over)
                    .child(row)
                    .into_any_element(),
            );
        }
        let list = |rows: Vec<AnyElement>| {
            column()
                .id("adds")
                .min_h_0()
                .track_scroll(&adds.scroll)
                .overflow_y_scroll()
                .children(rows)
        };
        match adds.branch {
            None => parts.push(list(rows).into_any_element()),
            Some(branch) => {
                parts.push(self.branch_head(branch, adds, cx));
                parts.push(line().into_any_element());
                let state = self.standing(branch, rows.is_empty(), cx);
                let seen = if editors > 0 { SEEN_WITH_EDITORS } else { SEEN };
                let list = list(rows).children(state).max_h(px(ROW * seen));
                // While one looks for something the menu stays as high as it is.
                let list = list.when(adds.find.is_some(), |list| list.h(px(ROW * SEEN)));
                parts.push(list.into_any_element());
                if connections {
                    let words = cx.text("copilot.source.manage");
                    let manage = Item::new("add-manage", "settings", words, |this, window, cx| {
                        this.close_adds(window, cx);
                        open(Route::of(["agent", "apps"]), window, cx);
                    });
                    parts.push(line().into_any_element());
                    parts.push(self.entry(usize::MAX, manage, false, false, cx));
                }
            }
        }
        let menu = column()
            .id("adding")
            .role(Role::Menu)
            .aria_label(cx.text("copilot.composer.add"))
            .occlude()
            .track_focus(&adds.focus)
            .absolute()
            .bottom(relative(1.))
            .starts_at(px(-1.))
            .mb(px(9.))
            .w(px(if editors > 0 { 300. } else { 244. }))
            .max_w_full()
            .max_h(px(420.))
            .p(px(5.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(16.))
            .shadow(lifted())
            .children(parts)
            .key_context(CONTEXT)
            .on_key_down(cx.listener(Self::key_in_adds))
            .on_action(cx.listener(|this, _: &LeaveAdds, window, cx| this.leave_adds(window, cx)))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.walk_adds(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.walk_adds(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                this.take_adds(window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.leave_adds(window, cx);
                cx.stop_propagation();
            }))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.adds = None;
                this.just_closed = true;
                cx.defer_in(window, |this, _, _| this.just_closed = false);
                cx.notify();
            }));
        Some(deferred(menu).with_priority(1).into_any_element())
    }

    fn branch_head(&self, branch: Branch, adds: &Adds, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let title = cx.text(branch.title());
        let back = row()
            .id("add-back")
            .role(Role::Button)
            .aria_label(title.clone())
            .relative()
            .h(px(ROW))
            .px(px(if adds.find.is_some() { 8. } else { 10. }))
            .gap(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .font_weight(MEDIUM)
            .hover(|back| back.bg(paint.state_hover))
            .child(
                symbol("chevron_left")
                    .size(px(18.))
                    .text_color(paint.on_surface_variant),
            )
            .on_click(cx.listener(|this, _, window, cx| this.leave_adds(window, cx)));
        let back = match &adds.find {
            Some(_) => back,
            None => back.says(title),
        };
        let finds = adds.find.is_some();
        let (icon, words) = match finds {
            true => ("close", "ui.close"),
            false => ("search", branch.finds()),
        };
        let find = icon_button("add-find", icon, cx.text(words))
            .on_click(cx.listener(move |this, _, window, cx| this.find_adds(!finds, window, cx)))
            .named("add-find");
        let field = adds.find.as_ref().map(|field| {
            let label = cx.text(branch.finds());
            let field = bare_input(field, cx).appearance(false).aria_label(label);
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(field)
                .named("add-query")
        });
        row()
            .flex_none()
            .justify_between()
            .pe(px(4.))
            .child(back.named("add-back"))
            .children(field)
            .child(find)
            .into_any_element()
    }

    /// What a list says in place of its entries: that it is read, that it could not be, or that nothing fits.
    fn standing(
        &self,
        branch: Branch,
        is_empty: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = match branch {
            Branch::Projects => match &self.adds.as_ref()?.projects {
                Loaded::Waiting => Some(false),
                Loaded::Failed(_) => Some(true),
                Loaded::Ready(_) => None,
            },
            Branch::Skills => self.unread.0,
            Branch::Apps | Branch::Connectors => self.unread.1,
        };
        let ink = cx.paint().on_surface_variant;
        let said = |part: Div| {
            part.px(px(10.))
                .py(px(9.))
                .text_size(px(13.))
                .text_color(ink)
        };
        match state {
            Some(true) => {
                let again = Item::new("add-again", "refresh", cx.text("ui.retry"), {
                    move |this, _, cx| match branch {
                        Branch::Projects => this.ask_projects(cx),
                        _ => this.read(cx),
                    }
                });
                Some(self.entry(usize::MAX - 1, again, false, false, cx))
            }
            Some(false) if is_empty => {
                let wait = Spinner::new().small();
                let words = cx.text("copilot.loading");
                Some(said(row().gap(px(10.)).child(wait).says(words)).into_any_element())
            }
            None if is_empty => {
                let looks = !self.looks_for(cx).is_empty();
                Some(said(div().says(cx.text(branch.nothing(looks)))).into_any_element())
            }
            _ => None,
        }
    }

    fn entry(
        &self,
        at: usize,
        item: Item,
        reached: bool,
        under: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let detail = Some(item.detail).filter(|detail| !detail.is_empty());
        let quiet = |text: String| {
            div()
                .truncate()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .child(cut(text))
        };
        let (below, behind) = match under {
            true => (detail.map(quiet), None),
            false => (None, detail.map(|text| quiet(text).max_w(relative(0.45)))),
        };
        let role = match item.leads || self.adds.as_ref().is_none_or(|adds| adds.branch.is_none()) {
            true => Role::MenuItem,
            false => Role::MenuItemCheckBox,
        };
        let line: Stateful<Div> = row()
            .id(("adding", at))
            .role(role)
            .aria_label(item.words.clone())
            .relative()
            .w_full()
            .flex_none()
            .min_h(px(ROW))
            .px(px(10.))
            .py(px(4.))
            .gap(px(10.))
            .rounded(px(8.))
            .when(reached, |line| line.bg(paint.state_hover))
            .child(
                div()
                    .flex_none()
                    .text_color(paint.on_surface_variant)
                    .child(sign(item.icon, 18., cx)),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(cut(item.words)))
                    .children(below),
            )
            .children(behind)
            .when(item.chosen, |line| {
                line.child(
                    symbol("check")
                        .size(px(16.))
                        .flex_none()
                        .text_color(paint.primary),
                )
            })
            .when(item.leads, |line| {
                line.child(
                    symbol("chevron_right")
                        .size(px(16.))
                        .flex_none()
                        .text_color(paint.on_surface_variant),
                )
            });
        let press = item.press;
        let line = match item.off {
            Some(why) => line.opacity(0.5).tip(why),
            None => line
                .cursor_pointer()
                .hover(|line| line.bg(paint.state_hover))
                .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx))),
        };
        line.named(item.name).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::line_of;

    #[test]
    fn the_arrows_scroll_to_the_line_an_entry_is_on() {
        let lines: Vec<_> = (0..8).map(|at| line_of(at, 6)).collect();
        assert_eq!(lines, [1, 1, 2, 2, 3, 3, 5, 6]);
        assert_eq!(line_of(2, 1), 4);
        assert_eq!(line_of(2, 0), 2);
    }
}
