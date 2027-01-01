//! The system menu and the in-window menu share the same actions. A window keeps its
//! own editing, panels and window controls. Workspace navigation goes to the client.

use super::*;
use gpui::{AnyWindowHandle, KeyBinding, Menu, MenuItem, SystemMenuType, WeakEntity};
use gpui_component::{
    WindowExt, input,
    menu::{PopupMenu, PopupMenuItem},
};
use ows_client::workspaces;
use ows_ui::{
    files,
    parts::{check, framed, menu_choice},
    shortcuts::{self, FindText, Heading, Print, Quit, SLOTS, Scope, ZoomIn, ZoomNormal, ZoomOut},
};

const MAC: bool = cfg!(target_os = "macos");

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = workspace, no_json)]
enum Choose {
    About,
    Update,
    Workspace(String),
    Add,
    Create(&'static str),
    Local,
    Appearance(Option<bool>),
    Slot(usize),
    All,
    ShowAll,
    Zoom,
    Front,
    Window(AnyWindowHandle),
    Feedback,
}

#[derive(PartialEq)]
struct State {
    language: Language,
    back: bool,
    forward: bool,
    assistant: bool,
    apps: Vec<&'static str>,
}

struct Client {
    shell: WeakEntity<Shell>,
    window: AnyWindowHandle,
    rail: Vec<usize>,
    last: Option<State>,
}
impl gpui::Global for Client {}

pub(super) fn attach(window: &Window, cx: &mut Context<Shell>) {
    cx.set_global(Client {
        shell: cx.weak_entity(),
        window: window.window_handle(),
        rail: vec![],
        last: None,
    });
}

pub(super) fn invalidate(cx: &mut App) {
    if cx.has_global::<Client>() {
        let client = cx.global_mut::<Client>();
        client.last = None;
        client.rail.clear();
    }
}

pub(super) fn tip(at: &At, label: &SharedString, cx: &App) -> Option<SharedString> {
    let key = match at {
        At::Settings => Key::Settings.binding(),
        At::App(at) => {
            let index = cx
                .global::<Client>()
                .rail
                .iter()
                .position(|one| one == at)?;
            SLOTS.get(index)?
        }
        _ => return None,
    };
    Some(format!("{label} ({})", shortcuts::hint(key)).into())
}

fn application_menu(cx: &App, mut items: Vec<MenuItem>) -> Menu {
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    items.extend([
        MenuItem::os_submenu(cx.text("shell.menu.services"), SystemMenuType::Services),
        MenuItem::action(cx.text(Key::Hide.label()), Key::Hide),
        MenuItem::action(cx.text(Key::HideOthers.label()), Key::HideOthers),
        MenuItem::action(cx.text("shell.menu.showAll"), Choose::ShowAll),
        MenuItem::separator(),
        quit(cx),
    ]);
    Menu::new(cx.text("window.title")).items(items)
}

fn quit(cx: &App) -> MenuItem {
    MenuItem::action(cx.text(Key::Quit.label()), Quit)
}

fn set_menus(cx: &App, menus: impl IntoIterator<Item = Menu>) {
    cx.set_menus(menus);
    #[cfg(target_os = "macos")]
    ows_computer::tray::app_menus(&cx.text("shell.menu.services"), 4, 5);
}

/// The menus available before a workspace opens and after it closes.
pub fn signed_out_menus(cx: &App) {
    if MAC {
        set_menus(cx, [application_menu(cx, vec![])]);
    } else {
        cx.set_menus([Menu::new(cx.text("window.title")).items([quit(cx)])]);
    }
}

pub(super) fn keys(cx: &mut App) {
    let keys = Key::ALL.iter().copied().filter(|key| match key.scope() {
        Scope::Global => true,
        Scope::Mac => MAC,
        _ => !MAC && *key == Key::Menu,
    });
    // A binding without a predicate ranks as deep as the focused input in GPUI.
    // Leave link insertion ahead of workspace search in rich text fields.
    cx.bind_keys(keys.map(|key| {
        let context = (key == Key::Search).then_some("Shell || Apart");
        KeyBinding::new(key.binding(), key, context)
    }));
    cx.bind_keys(
        SLOTS
            .iter()
            .enumerate()
            .map(|(i, key)| KeyBinding::new(key, Choose::Slot(i), None)),
    );
    if cfg!(windows) {
        cx.bind_keys([KeyBinding::new("alt", Key::Menu, None)]);
    }
    cx.on_action(|key: &Key, cx| run(*key, cx));
    cx.on_action(|heading: &Heading, cx| {
        let heading = *heading;
        active(cx, move |window, cx| {
            let Some(shell) = cx.try_global::<Client>().and_then(|s| s.shell.upgrade()) else {
                return;
            };
            let menus = shell.read(cx).menus(cx);
            open_heading(menus, heading, window, cx);
        });
    });
    cx.on_action(|choice: &Choose, cx| choose(choice.clone(), cx));
}

// Action dispatch can itself be inside a window update. Re-enter the right window
// after dispatch, without keeping a signed-out shell alive.
fn active(cx: &mut App, action: impl FnOnce(&mut Window, &mut App) + 'static) {
    let Some(window) = cx.active_window().or_else(|| apart::client(cx)) else {
        return;
    };
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, cx| action(window, cx));
    });
}

fn client(
    cx: &mut App,
    action: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) {
    let Some(client) = cx.try_global::<Client>() else {
        return;
    };
    let (shell, window) = (client.shell.clone(), client.window);
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, cx| {
            if let Some(shell) = shell.upgrade() {
                if !window.is_window_active() {
                    window.activate_window();
                }
                shell.update(cx, |this, cx| action(this, window, cx));
            }
        });
    });
}

fn run(key: Key, cx: &mut App) {
    match key {
        Key::Hide => cx.hide(),
        Key::HideOthers => cx.hide_other_apps(),
        Key::Close | Key::Minimize | Key::Fullscreen => active(cx, move |window, cx| {
            shortcuts::window_action(&key, window, cx)
        }),
        Key::Assistant => active(cx, |window, cx| {
            if Workspace::try_of(cx).is_none() {
                return;
            }
            let Some(panel) = beside::all(cx)
                .into_iter()
                .find(|one| one.id == summon::PANEL)
            else {
                return;
            };
            let now = beside::now(window, cx);
            if now.read(cx).has_in_it(&panel) {
                return;
            }
            if now.read(cx).beside == Some(panel.id) {
                beside::close(window, cx);
            } else {
                beside::ask(Route::of([panel.id]), window, cx);
            }
        }),
        Key::Shortcuts | Key::Menu | Key::New => active(cx, move |window, cx| {
            let Some(shell) = cx.try_global::<Client>().and_then(|s| s.shell.upgrade()) else {
                return;
            };
            match key {
                Key::Shortcuts => {
                    let lines = shell.read(cx).lines(cx);
                    show(lines, window, cx);
                }
                Key::Menu => {
                    // A page in its own window can supply a custom head with no menu bar.
                    let menus = shell
                        .read(cx)
                        .menus(cx)
                        .into_iter()
                        .map(MenuItem::submenu)
                        .collect();
                    popup(menus, window, cx);
                }
                _ => shell.update(cx, |shell, cx| shell.create_here(window, cx)),
            }
        }),
        _ => client(cx, move |shell, window, cx| match key {
            Key::Search | Key::Jump => shell.find(window, cx),
            Key::Settings => shell.open(At::Settings, None, window, cx),
            Key::Help => shell.go(Route::of(["help"]), window, cx),
            Key::Back => shell.walk(-1, window, cx),
            Key::Forward => shell.walk(1, window, cx),
            _ => {}
        }),
    }
}

fn choose(choice: Choose, cx: &mut App) {
    match choice {
        Choose::ShowAll => cx.unhide_other_apps(),
        Choose::Zoom => active(cx, |window, _| window.zoom_window()),
        Choose::Window(handle) => cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        }),
        Choose::Front => {
            let active = cx.active_window();
            let mut all = vec![cx.global::<Client>().window];
            all.extend(apart::titles(cx).into_iter().map(|(_, handle)| handle));
            all.sort_by_key(|window| Some(*window) == active);
            for window in all {
                choose(Choose::Window(window), cx);
            }
        }
        Choose::Feedback => active(cx, crate::feedback::ask),
        Choose::About => active(cx, |window, cx| {
            let version = cx.text_with(
                "shell.computer.version",
                &[("version", ows_client::VERSION.into())],
            );
            window.open_dialog(cx, move |dialog, _, cx| {
                framed(dialog, cx.text("shell.menu.about"), 400.)
                    .child(column().py(px(16.)).items_center().says(version.clone()))
            });
        }),
        _ => client(cx, move |shell, window, cx| match choice {
            Choose::Update => {
                shell.go(Route::of(["settings", "computer"]), window, cx);
                shell.updates.update(cx, |updates, cx| updates.look(cx));
            }
            Choose::Workspace(_) | Choose::Add => {
                let to = if let Choose::Workspace(address) = choice {
                    let all = workspaces::all(&Workspace::of(cx).store);
                    let Some(one) = all
                        .into_iter()
                        .find(|one| one.address.to_string() == address)
                    else {
                        return;
                    };
                    Elsewhere::Known(one)
                } else {
                    Elsewhere::New
                };
                shell
                    .settings
                    .update(cx, |settings, cx| settings.go_elsewhere(to, window, cx));
            }
            Choose::Create(id) => shell.create(id, window, cx),
            Choose::Local => files::choose(false, window, cx, |_, paths, window, cx| {
                for path in paths {
                    files::preview(path, window, cx);
                }
            }),
            Choose::Appearance(dark) => {
                let store = &Workspace::of(cx).store;
                let mut look = Appearance::kept(store);
                look.dark = dark;
                look.keep(store);
                look.apply(cx);
                cx.notify();
            }
            Choose::Slot(index) => {
                if let Some(&at) = cx.global::<Client>().rail.get(index) {
                    shell.open(At::App(at), None, window, cx);
                }
            }
            Choose::All => shell.open(At::All, None, window, cx),
            _ => {}
        }),
    }
}

const CREATE: &[(&str, &str)] = &[
    ("chat", "shell.find.new.message"),
    ("mail", "shell.find.new.mail"),
    ("calendar", "shell.find.new.event"),
    ("tasks", "shell.menu.task"),
    ("meet", "shell.find.new.meeting"),
    ("doc", "shell.menu.doc"),
    ("sheet", "shell.menu.sheet"),
    ("slide", "shell.menu.slide"),
    ("projects", "shell.find.new.project"),
];

fn create_in(app: &str, page: &dyn Opened, window: &mut Window, cx: &mut App) {
    let route = Route::of([app]);
    let route = match app {
        "mail" => route.with("compose", "1"),
        "calendar" => route.with("create", "event"),
        "projects" => route.with("create", "project"),
        _ => return page.create(window, cx),
    };
    page.go(&route, window, cx);
}

impl Shell {
    fn create_here(&self, window: &mut Window, cx: &mut App) {
        let detached = apart::current_page(window, cx);
        let here = if let Some((route, page)) = &detached {
            let first = route.part(0).unwrap_or_default();
            self.entries
                .iter()
                .find(|entry| entry.routes.contains(&first))
                .filter(|_| alone_at(route, cx).is_none())
                .map(|entry| (entry.id, page.as_ref()))
        } else if let At::App(at) = self.at {
            self.pages
                .get(&at)
                .map(|page| (self.entries[at].id, page.as_ref()))
        } else {
            None
        };
        match here {
            Some((app @ ("chat" | "calendar" | "mail" | "tasks" | "drive"), page)) => {
                create_in(app, page, window, cx);
            }
            _ => popup(self.creations(cx), window, cx),
        }
    }

    fn create(&mut self, app: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.entries.iter().position(|one| one.id == app) else {
            return;
        };
        // Remember the visit without the request. Back and Forward must never create another item.
        if self.at != At::App(at) {
            self.open(At::App(at), None, window, cx);
        }
        if let Some(page) = self.pages.get(&at) {
            create_in(app, page.as_ref(), window, cx);
        }
    }

    fn has_app(&self, id: &str) -> bool {
        self.entries.iter().any(|one| one.id == id)
    }

    fn creations(&self, cx: &App) -> Vec<MenuItem> {
        CREATE
            .iter()
            .filter(|(id, _)| self.has_app(id))
            .map(|&(id, label)| MenuItem::action(cx.text(label), Choose::Create(id)))
            .collect()
    }

    pub(super) fn refresh_menu(&self, shown: &[usize], rest: &[usize], cx: &mut Context<Self>) {
        let language = cx.language();
        let back = self.step > 0;
        let forward = self.step + 1 < self.trail.len();
        let assistant = self.besides.iter().any(|panel| panel.id == summon::PANEL);
        let apps = self.entries.iter().map(|one| one.id);
        let client = cx.global_mut::<Client>();
        let rail = shown.iter().chain(rest).copied();
        if let Some(last) = &client.last
            && last.language == language
            && last.back == back
            && last.forward == forward
            && last.assistant == assistant
            && last.apps.iter().copied().eq(apps.clone())
            && client.rail.iter().copied().eq(rail.clone())
        {
            return;
        }
        client.last = Some(State {
            language,
            back,
            forward,
            assistant,
            apps: apps.collect(),
        });
        client.rail.clear();
        client.rail.extend(rail);
        if MAC {
            set_menus(cx, self.menus(cx));
        }
    }

    fn menus(&self, cx: &App) -> Vec<Menu> {
        let item = |key: Key| MenuItem::action(cx.text(key.label()), key);
        let menu = |id: &str| Menu::new(cx.text(id));
        let here = Workspace::of(cx);
        let current = here.api.address();
        let mut workspaces: Vec<_> = workspaces::all(&here.store)
            .iter()
            .map(|known| {
                let label = if known.local {
                    cx.text("shell.local.title")
                } else {
                    known.name().into()
                };
                MenuItem::action(label, Choose::Workspace(known.address.to_string()))
                    .checked(&known.address == current)
                    .disabled(&known.address == current)
            })
            .collect();
        workspaces.push(MenuItem::action(
            cx.text("shell.account.addWorkspace"),
            Choose::Add,
        ));
        let new = self.creations(cx);
        let mut file = vec![
            item(Key::New),
            MenuItem::submenu(menu("shell.menu.other").disabled(new.is_empty()).items(new)),
            MenuItem::action(cx.text("shell.menu.open"), Choose::Local),
            MenuItem::separator(),
            item(Key::Close),
            MenuItem::action(cx.text(Key::Print.label()), Print),
        ];
        let mut help = vec![
            item(Key::Shortcuts),
            item(Key::Help),
            MenuItem::action(cx.text("shell.feedback"), Choose::Feedback),
        ];
        let about = MenuItem::action(cx.text("shell.menu.about"), Choose::About);
        let update = MenuItem::action(cx.text("shell.update.look"), Choose::Update);
        let settings = item(Key::Settings);
        let switch = MenuItem::submenu(menu("shell.account.workspaces").items(workspaces));
        let mut menus = vec![];
        if MAC {
            menus.push(application_menu(
                cx,
                vec![about, update, MenuItem::separator(), settings, switch],
            ));
        } else {
            file.extend([MenuItem::separator(), quit(cx)]);
            help.extend([
                MenuItem::separator(),
                settings,
                switch,
                MenuItem::separator(),
                update,
                about,
            ]);
        }
        let edit = vec![
            MenuItem::action(cx.text(Key::Undo.label()), input::Undo),
            MenuItem::action(cx.text(Key::Redo.label()), input::Redo),
            MenuItem::separator(),
            MenuItem::action(cx.text(Key::Cut.label()), input::Cut),
            MenuItem::action(cx.text(Key::Copy.label()), input::Copy),
            MenuItem::action(cx.text(Key::Paste.label()), input::Paste),
            MenuItem::action(cx.text(Key::SelectAll.label()), input::SelectAll),
            MenuItem::separator(),
            MenuItem::action(cx.text(Key::Find.label()), FindText),
        ];
        let dark = Appearance::kept(&here.store).dark;
        let modes = [
            ("shell.look.auto", None),
            ("shell.look.light", Some(false)),
            ("shell.look.dark", Some(true)),
        ];
        let modes = modes.map(|(id, mode)| {
            MenuItem::action(cx.text(id), Choose::Appearance(mode)).checked(dark == mode)
        });
        let mut view = vec![
            MenuItem::action(cx.text(Key::ZoomIn.label()), ZoomIn),
            MenuItem::action(cx.text(Key::ZoomOut.label()), ZoomOut),
            MenuItem::action(cx.text(Key::Reset.label()), ZoomNormal),
            MenuItem::separator(),
            MenuItem::submenu(menu("shell.look.title").items(modes)),
        ];
        if self.besides.iter().any(|panel| panel.id == summon::PANEL) {
            view.push(item(Key::Assistant));
        }
        view.push(item(Key::Fullscreen));
        let mut go = vec![
            item(Key::Back).disabled(self.step == 0),
            item(Key::Forward).disabled(self.step + 1 >= self.trail.len()),
            item(Key::Search),
            MenuItem::separator(),
        ];
        for (i, &at) in cx.global::<Client>().rail.iter().enumerate() {
            go.push(MenuItem::action(
                cx.text(self.entries[at].name),
                Choose::Slot(i),
            ));
        }
        go.push(MenuItem::action(cx.text("shell.all"), Choose::All));
        let mut windows = vec![
            item(Key::Minimize),
            MenuItem::action(cx.text("shell.menu.zoom"), Choose::Zoom),
            MenuItem::separator(),
        ];
        if !MAC {
            windows.push(MenuItem::action(
                cx.text("window.title"),
                Choose::Window(cx.global::<Client>().window),
            ));
            for (title, handle) in apart::titles(cx) {
                windows.push(
                    MenuItem::action(title, Choose::Window(handle))
                        .checked(cx.active_window() == Some(handle)),
                );
            }
            windows.push(MenuItem::separator());
        }
        windows.push(MenuItem::action(cx.text("shell.menu.front"), Choose::Front));
        menus.extend(
            shortcuts::HEADINGS
                .into_iter()
                .zip([file, edit, view, go, windows, help])
                .map(|(id, items)| menu(id).items(items)),
        );
        menus
    }

    fn lines(&self, cx: &App) -> Vec<(SharedString, SharedString)> {
        let mut lines = vec![];
        for (section, app) in [
            (Scope::Global, None),
            (Scope::Edit, None),
            (Scope::Page, None),
            (Scope::Chat, Some("chat")),
            (Scope::Mail, Some("mail")),
            (Scope::Calendar, Some("calendar")),
            (Scope::Drive, Some("drive")),
            (Scope::Meet, Some("meet")),
        ] {
            let title = match app {
                Some(app) => {
                    let Some(entry) = self.entries.iter().find(|entry| entry.id == app) else {
                        continue;
                    };
                    entry.name
                }
                None if section == Scope::Edit => "shell.menu.edit",
                None if section == Scope::Page => "shell.menu.view",
                _ => "window.title",
            };
            lines.push((cx.text(title), SharedString::default()));
            for &key in Key::ALL {
                let show = match key.scope() {
                    Scope::Mac => section == Scope::Global && MAC,
                    Scope::Menu => section == Scope::Global && (key == Key::Quit || !MAC),
                    scope => scope == section,
                };
                if show
                    && (key != Key::Assistant
                        || self.besides.iter().any(|one| one.id == summon::PANEL))
                {
                    let label = cx.text(key.label());
                    if let Some((previous, hint)) = lines.last_mut()
                        && *previous == label
                        && !hint.is_empty()
                    {
                        *hint = format!("{hint}   {}", key.hint()).into();
                    } else {
                        lines.push((label, key.hint()));
                    }
                }
            }
            if section == Scope::Global {
                for (key, &at) in SLOTS.iter().zip(&cx.global::<Client>().rail) {
                    lines.push((cx.text(self.entries[at].name), shortcuts::hint(key)));
                }
            }
        }
        lines
    }
}

fn show(lines: Vec<(SharedString, SharedString)>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, window, cx| {
        let paint = cx.paint();
        let rows = lines.iter().map(|(label, key)| {
            if key.is_empty() {
                return row()
                    .pt(px(12.))
                    .pb(px(6.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(label.clone());
            }
            row()
                .gap(px(12.))
                .py(px(5.))
                .child(div().flex_1().says(label.clone()))
                .child(
                    div()
                        .rounded(px(4.))
                        .px(px(8.))
                        .bg(paint.state_hover)
                        .says(key.clone()),
                )
        });
        let height = (inner(window).size.height - px(160.)).clamp(px(120.), px(580.));
        framed(dialog, cx.text(Key::Shortcuts.label()), 540.).child(
            div()
                .relative()
                .child(
                    column()
                        .id("shortcuts")
                        .h(height)
                        .overflow_y_scrollbar()
                        .children(rows),
                )
                .named("keyboard-shortcuts"),
        )
    });
}

fn open_heading(menus: Vec<Menu>, heading: Heading, window: &mut Window, cx: &mut App) {
    let mut menus = menus.into_iter();
    let items = match heading {
        Heading::Menu(i) => {
            let Some(menu) = menus.nth(i) else { return };
            menu.items
        }
        Heading::More => menus.map(MenuItem::submenu).collect(),
    };
    shortcuts::menu_popup(window, cx, heading, |menu, window, cx| {
        fill(menu, items, window, cx)
    });
}

fn popup(items: Vec<MenuItem>, window: &mut Window, cx: &mut App) {
    shortcuts::popup(window, cx, None, |menu, window, cx| {
        fill(menu, items, window, cx)
    });
}

fn fill(
    mut menu: PopupMenu,
    items: Vec<MenuItem>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    // Commands and submenus share a text column. Reserve room for a tick
    // only on a level that actually shows one.
    let ticks = items.iter().any(MenuItem::is_checked);
    for item in items {
        menu = match item {
            MenuItem::Separator => menu.separator(),
            MenuItem::Action {
                name,
                action,
                disabled,
                checked,
                ..
            } => {
                let off = disabled || !window.is_action_available(action.as_ref(), cx);
                if ticks {
                    menu.item(
                        menu_choice(name.clone(), name, checked)
                            .disabled(off)
                            .action(action),
                    )
                } else {
                    menu.menu_with_disabled(name, action, off)
                }
            }
            MenuItem::Submenu(sub) => {
                let child = PopupMenu::build(window, cx, |menu, window, cx| {
                    fill(menu, sub.items, window, cx)
                });
                let item = PopupMenuItem::submenu(sub.name, child).disabled(sub.disabled);
                menu.item(item.when(ticks, |item| item.icon(check(false).my(px(6.)).me(px(6.)))))
            }
            MenuItem::SystemMenu(_) => menu,
        }
    }
    menu
}
