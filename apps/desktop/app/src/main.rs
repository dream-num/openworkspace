//! The desktop client of Open Workspace. `README.md` and `DESIGN.md` beside this crate say what it is.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod apps;
mod arriving;
mod begin;
mod first_run;
mod home;
mod motion;
mod place;
mod tray;

use arriving::Arriving;
use begin::begin;
use first_run::Services;
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{
    AnyWindowHandle, App, AppContext, KeyBinding, TitlebarOptions, Window, WindowBounds,
    WindowOptions, point, px,
};
use gpui_component::{Root, TitleBar};
use home::Front;
use ows_client::{Address, Client, Keychain, Store, Vault, workspaces};
use ows_computer::{Installed, again, once, reports, start_up, update};
use ows_shell::{Appearance, keeps_running};
use ows_ui::{
    Language, Look,
    assets::Assets,
    frame::{on_close, window_options},
    shortcuts::{Key, Quit},
};
use std::{path::PathBuf, sync::Arc};

/// The client's name for the system: its bundle, its windows and its notifications go by it.
const ID: &str = "io.openworkspace.desktop";
const NAME: &str = "Open Workspace";

/// How the client was started.
#[derive(Default)]
struct Start {
    /// The page's link or a document, where the system hands it over as an argument (Windows and Linux).
    links: Vec<String>,
    /// With the computer: no window comes up before the person asks for it.
    background: bool,
    /// For trying a language or a palette without changing the system's.
    language: Option<Language>,
    look: Option<Look>,
    /// Takes the update of the workspace at this address and ends, without a window: for scripts, and the workflow.
    update: Option<String>,
    /// Lets the system forget the synced folders and the sessions, and ends: for the program that removes the client.
    forget: bool,
    /// Says which version this is and ends.
    version: bool,
    /// Ends once the window has been drawn: the workflow's proof that the client starts on a system.
    once: bool,
    /// It takes the place of one that ended unexpectedly.
    again: bool,
}

impl Start {
    fn read(arguments: impl Iterator<Item = String>) -> Self {
        let mut start = Self::default();
        let mut arguments = arguments.peekable();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--language" => start.language = arguments.next().map(|tag| Language::of([tag])),
                "--look" => start.look = arguments.next().and_then(|look| Look::parse(&look)),
                "--update" => start.update = arguments.next(),
                "--forget-folders" => start.forget = true,
                "--version" => start.version = true,
                "--once" => start.once = true,
                again::AGAIN => start.again = true,
                start_up::BACKGROUND => start.background = true,
                _ => start.links.extend(Arriving::words(argument)),
            }
        }
        start
    }
}

/// The texts of the first run in the languages whose others come from the workspace: this window is there before one is
/// known.
const FIRST: [(Language, &str); 17] = [
    (Language::Taiwanese, include_str!("../texts/zh-TW.json")),
    (Language::HongKong, include_str!("../texts/zh-HK.json")),
    (Language::Japanese, include_str!("../texts/ja-JP.json")),
    (Language::Korean, include_str!("../texts/ko-KR.json")),
    (Language::French, include_str!("../texts/fr-FR.json")),
    (Language::German, include_str!("../texts/de-DE.json")),
    (Language::Spanish, include_str!("../texts/es-ES.json")),
    (Language::Catalan, include_str!("../texts/ca-ES.json")),
    (Language::Italian, include_str!("../texts/it-IT.json")),
    (Language::Portuguese, include_str!("../texts/pt-BR.json")),
    (Language::Russian, include_str!("../texts/ru-RU.json")),
    (Language::Polish, include_str!("../texts/pl-PL.json")),
    (Language::Slovak, include_str!("../texts/sk-SK.json")),
    (Language::Indonesian, include_str!("../texts/id-ID.json")),
    (Language::Vietnamese, include_str!("../texts/vi-VN.json")),
    (Language::Arabic, include_str!("../texts/ar-SA.json")),
    (Language::Persian, include_str!("../texts/fa-IR.json")),
];

/// Adds the texts of the first run.
fn texts() {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    for (language, file) in FIRST {
        ows_ui::texts::add_in(language, file);
    }
}

/// What the person sees this computer as in their list of programs. On Linux the shell knows the name as a variable and
/// tells it to no program that it starts.
fn device() -> String {
    let name = if cfg!(windows) {
        std::env::var("COMPUTERNAME").ok()
    } else {
        std::fs::read_to_string("/proc/sys/kernel/hostname").ok()
    };
    let name = name.map(|name| name.trim().to_owned());
    let name = name.filter(|name| !name.is_empty());
    name.unwrap_or_else(|| match ows_client::SYSTEM {
        "macos" => "Mac".into(),
        "windows" => "Windows".into(),
        _ => "Linux".into(),
    })
}

fn main() {
    // The Windows uninstaller asks before removing the server. This entry point always keeps the data.
    #[cfg(windows)]
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new("--remove-local-server")])
    {
        use ows_computer::local::{Local, Maintenance};
        if Local::of_this_computer()
            .maintain(&Maintenance::Remove { data: false })
            .is_err()
        {
            std::process::exit(1);
        }
        return;
    }
    let start = Start::read(std::env::args().skip(1));
    if start.version {
        return println!("{}", ows_client::VERSION);
    }
    let folder = Store::folder();
    if start.forget {
        // Whoever removes the client removes it also where this fails. The sessions lie in the system's own store, which
        // is not of the client's folder.
        if let Ok(store) = Store::open(&folder) {
            for known in workspaces::all(&store) {
                let _ = Keychain.forget(&known.address);
            }
        }
        return drop(ows_sync::disk::forget_others(&[]));
    }
    if let Some(address) = &start.update {
        std::process::exit(take_update(address, &folder));
    }
    if start.again {
        again::came_back();
        once::wait(&folder);
    }
    // One client runs for a person. A second start hands its link to it, and brings it to the front.
    let first = match once::start(&folder, start.links.first().map_or("", String::as_str)) {
        Ok(once::Start::Handed) if !start.once => {
            for words in start.links.iter().skip(1) {
                if !matches!(once::start(&folder, words), Ok(once::Start::Handed)) {
                    break;
                }
            }
            return;
        }
        Ok(once::Start::First(first)) => Some(first),
        _ => None,
    };
    if let Some(installed) = Installed::here() {
        // Links lead here from the first start on, also for a client that no package manager put here.
        let _ = start_up::register(&installed);
    }
    let left = reports::left(&folder);
    // A library that ended the client wrote nothing down.
    let ended = (start.again || left.is_some()).then_some(left);
    if !start.once {
        again::prepare();
    }
    // The workflow's proof ends where it fails.
    let ends = if start.once { || {} } else { again::come_back };
    let _watch = reports::watch(&folder, ends);
    // AppKit reads the menu defaults when it creates the application.
    #[cfg(target_os = "macos")]
    ows_computer::tray::menu_defaults();
    let application = gpui_platform::application().with_assets(Assets);
    #[cfg(target_os = "linux")]
    let application = application.with_windowing(ows_web::windowing());
    let (links, mut arriving) = mpsc::unbounded();
    let from_system = links.clone();
    // macOS hands a link over as an event, also to the client that is running already.
    application.on_open_urls(move |urls| {
        for link in urls.iter().filter_map(|url| Arriving::read(url)) {
            let _ = from_system.unbounded_send(link);
        }
    });
    let (asked, mut asks) = mpsc::unbounded();
    if let Some(first) = first {
        let links = links.clone();
        first.listen(move |words| {
            if let Some(link) = Arriving::read(&words) {
                return links.unbounded_send(link).is_ok();
            }
            asked.unbounded_send(()).is_ok()
        });
    }
    // The person opens an application that has no window in front: from the Dock, or by starting it again.
    application.on_reopen(show);
    for link in start.links.iter().filter_map(|words| Arriving::read(words)) {
        let _ = links.unbounded_send(link);
    }
    application.run(move |cx: &mut App| {
        // Kept here, so that the channel stays open while the client runs.
        let _links = &links;
        // A computer whose disk takes nothing still runs the client: it only forgets.
        let store = Store::open(&folder).unwrap_or_else(|_| Store::in_memory());
        let language = start.language;
        let language = language.unwrap_or_else(|| first_run::language(&store));
        let services = Services {
            client: Client::default(),
            vault: Arc::new(Keychain),
            store: store.clone(),
            language,
            preset: ows_computer::preset::address(),
            device: device(),
        };
        texts();
        ows_shell::init();
        let opening = if ended.is_none() {
            home::Opening::start(&services)
        } else {
            None
        };
        gpui_component::init(cx);
        ows_ui::written::begin(cx);
        #[cfg(windows)]
        cx.observe_new(|_: &mut Root, window, _| {
            if let Some(handle) = window.and_then(|window| handle(window)) {
                ows_computer::window::is_minimized_once(handle);
            }
        })
        .detach();
        cx.set_app_identity(ID, NAME);
        // After the components, which would hear the clicks on the system's notifications otherwise.
        ows_shell::announce::begin(ID, NAME, cx);
        ows_ui::voice::use_sound(ows_sound::devices(), cx);
        ows_ui::voice::summon::use_keys(ows_sound::keys(), cx);
        ows_ui::capture::use_capture(ows_capture::devices(), cx);
        ows_ui::capture::use_calls(ows_meet::call::goes_on, cx);
        // Menu equivalents are looked up when the menu is built, before the first page opens.
        ows_web::get_ready(cx);
        ows_shell::keys(cx);
        if ows_computer::command_line::brought().is_some() {
            ows_ui::command::brings(cx);
        }
        if let Some(memory) = ows_computer::memory() {
            ows_ui::apart::has_memory(memory);
        }
        match start.look {
            Some(look) => look.apply(cx),
            None => Appearance::kept(&store).apply(cx),
        }
        ows_ui::begin_in(language, cx);
        let title = language.text("window.title");
        cx.on_action(|_: &Quit, cx| quit(cx));
        ows_ui::offer::before_leaving(ows_web::leave_all, cx);
        begin(cx);
        cx.bind_keys([KeyBinding::new(Key::Quit.binding(), Quit, None)]);
        ows_shell::signed_out_menus(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let (bounds, display) = place::kept(&store, cx);
        let is_whole = matches!(bounds, WindowBounds::Maximized(_));
        let options = WindowOptions {
            window_bounds: Some(bounds),
            display_id: display,
            window_min_size: Some(place::LEAST),
            // A 30 Hz limit skips every other scroll update even when drawing takes
            // much less than a frame. Keep the main window capped at 60 Hz on power
            // saving Macs. Idle, inactive and thermal pacing remain in effect.
            #[cfg(target_os = "macos")]
            low_power_frame_interval: Some(std::time::Duration::from_micros(16_667)),
            app_id: Some(ID.into()),
            show: !start.background,
            focus: !start.background,
            titlebar: Some(TitlebarOptions {
                // In the middle of the shell's bar, which is higher than the components'.
                traffic_light_position: Some(point(px(13.), px(12.))),
                ..TitleBar::title_bar_options()
            }),
            ..window_options()
        };
        let quits = folder.clone();
        let (once, look, background) = (start.once, start.look, start.background);
        let opened = cx.open_window(options, move |window, cx| {
            window.set_window_title(&title);
            let kept = store.clone();
            let choices = store.clone();
            on_close(window, cx, move |window, cx| {
                let stays = keeps_running(&choices, cx) && !once;
                if stays {
                    put_away(window, cx);
                    return false;
                }
                // A page with changes saves them first, and the window goes after that.
                ows_web::may_close(window, cx, |window, _| window.remove_window())
            });
            let places = store.clone();
            let home = cx.new(|cx| Front::new(services, store, ended, opening, window, cx));
            if is_whole {
                place::fills(window, cx);
            }
            place::follow(&home, places, window, cx);
            motion::follow(&home, window, cx);
            // Links wait in the channel until there is a window to ask in.
            let view = home.downgrade();
            window
                .spawn(cx, async move |cx| {
                    while asks.next().await.is_some() {
                        // Once this update of the window is over: `show` needs the window as well.
                        if cx.update(|_, cx| cx.defer(show)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
            if background && !cfg!(target_os = "macos") {
                window.minimize_window();
            }
            tray::begin(background, cx);
            window
                .spawn(cx, async move |cx| {
                    while let Some(link) = arriving.next().await {
                        let taken =
                            view.update_in(cx, |home, window, cx| home.arrive(link, window, cx));
                        if taken.is_err() {
                            break;
                        }
                    }
                })
                .detach();
            if look.is_none() {
                window
                    .observe_window_appearance(move |_, cx| Appearance::kept(&kept).apply(cx))
                    .detach();
            }
            if once {
                window.on_next_frame(|window, _| {
                    window.on_next_frame(|_, cx| {
                        println!("The first window was drawn.");
                        cx.quit();
                    });
                });
            }
            cx.new(|cx| Root::new(home, window, cx))
        });
        cx.spawn(async move |_| {
            if let Err(error) = opened.await {
                eprintln!("The window could not be opened: {error}");
                std::process::exit(1);
            }
        })
        .detach();
        cx.on_app_quit(move |cx| {
            ows_shell::announce::end(cx);
            reports::ended_well(&quits);
            if let Some(Gone(Some(folder))) = cx.try_global() {
                ows_computer::forget_all(folder, ID);
            }
            async {}
        })
        .detach();
        if !start.background {
            cx.activate(true);
        }
    });
}

fn take_update(address: &str, folder: &std::path::Path) -> i32 {
    let client = Client::default();
    let take = || {
        let installed = Installed::here().ok_or("this client was not installed from a package")?;
        let address = Address::parse(address).map_err(|_| "that is no address")?;
        let said = |error: update::Failed| format!("{error:?}");
        let Some(found) = update::find(&client, &address, &installed).map_err(said)? else {
            return Ok(None);
        };
        let package = update::fetch(&client, &address, &found, folder, |_| true).map_err(said)?;
        update::install(&package, &installed).map_err(said)?;
        Ok::<_, String>(Some(found.version))
    };
    match take() {
        Ok(Some(version)) => println!("Open Workspace {version} is in its place."),
        Ok(None) => println!("Open Workspace {} is up to date.", ows_client::VERSION),
        Err(why) => {
            eprintln!("The update could not be taken: {why}");
            return 1;
        }
    }
    0
}

/// The client's folder, once nothing of the client is to stay on this computer: it goes last.
struct Gone(Option<PathBuf>);
impl gpui::Global for Gone {}

/// Ends the client and takes what it kept off this computer.
fn end_for_good(folder: Option<PathBuf>, cx: &mut App) {
    let _ = start_up::set(false);
    start_up::unregister();
    let _ = ows_computer::command_line::remove();
    let _ = ows_sync::disk::forget_others(&[]);
    cx.set_global(Gone(folder));
    cx.quit();
}

/// Ends the client, once every page that is open has saved.
fn quit(cx: &mut App) {
    let Some(window) = own_window(cx) else {
        return cx.quit();
    };
    let asked = window.update(cx, |_, window, cx| {
        if ows_web::may_close(window, cx, |_, cx| cx.quit()) {
            cx.quit();
        } else {
            // It may have to ask, and the person may have put the window away.
            window.activate_window();
        }
    });
    if asked.is_err() {
        cx.quit();
    }
}

/// The client's own window, whatever other windows of files and of conversations there are.
fn own_window(cx: &App) -> Option<AnyWindowHandle> {
    ows_ui::apart::client(cx).or_else(|| cx.windows().first().copied())
}

/// Closing the window leaves the client running: macOS hides an application, elsewhere it goes to the taskbar. The
/// files and the conversations that have windows of their own stay where they are.
fn put_away(window: &Window, cx: &App) {
    #[cfg(target_os = "macos")]
    if ows_ui::apart::any(cx) {
        return take_from_screen(window);
    }
    if cfg!(target_os = "macos") {
        return cx.hide();
    }
    #[cfg(windows)]
    if tray::is_there(cx)
        && let Some(handle) = handle(window)
    {
        return ows_computer::tray::show_window(handle, false);
    }
    window.minimize_window();
}
/// What Windows calls the window.
#[cfg(windows)]
fn handle(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
/// `show` brings it back.
#[cfg(target_os = "macos")]
fn take_from_screen(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    if let Ok(RawWindowHandle::AppKit(handle)) = handle {
        // SAFETY: the handle is of a window that is open, and this is the main thread.
        let view: &objc2_app_kit::NSView = unsafe { handle.ns_view.cast().as_ref() };
        if let Some(window) = view.window() {
            window.orderOut(None);
        }
    }
}

/// Brings the client's window to the front, from wherever it was put away. Only macOS brings a program there, every other
/// system one window of it. Whoever asks may be at work in that window, which nobody else has until they are done.
fn show(cx: &mut App) {
    cx.activate(true);
    cx.defer(|cx| {
        if let Some(window) = own_window(cx) {
            let _ = window.update(cx, |_, window, _| {
                #[cfg(windows)]
                if let Some(handle) = handle(window) {
                    ows_computer::tray::show_window(handle, true);
                }
                window.activate_window();
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource;
    use ows_ui::{Language, assets::Assets, pieces::app_symbol};
    use std::{
        collections::{BTreeSet, HashSet},
        path::{Path, PathBuf},
    };

    /// A second start is heard by a task of the window, and nobody else has the window as long as that is at work.
    #[gpui::test]
    fn the_window_comes_to_the_front_for_one_at_work_in_it(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|_, _| gpui::Empty);
        let is_in_front = |cx: &mut gpui::TestAppContext| {
            let asked = window.update(cx, |_, window, _| window.is_window_active());
            asked.unwrap()
        };
        assert!(!is_in_front(cx));
        window.update(cx, |_, _, cx| super::show(cx)).unwrap();
        cx.run_until_parked();
        assert!(is_in_front(cx));
    }

    /// What the rail draws of an app is there, and no two apps answer to one address.
    #[test]
    fn every_app_is_whole() {
        let (mut ids, mut routes) = (HashSet::new(), HashSet::new());
        for app in crate::apps::all() {
            assert!(ids.insert(app.id), "two apps are called {}", app.id);
            let icon = app_symbol(app.id);
            assert_ne!(icon, "apps", "{} has no mark of its own", app.id);
            let drawn = Assets.load(&format!("symbols/{icon}.svg")).unwrap();
            assert!(drawn.is_some(), "{} has no icon {icon}", app.id);
            for route in app.routes {
                assert!(routes.insert(*route), "two apps answer to {route}");
            }
            for language in [Language::English, Language::Chinese] {
                assert_ne!(language.text(app.name), app.name, "{} has a name", app.id);
            }
        }
    }

    /// The client draws every widget that a module of the server declares for the Workbench's desk, by the same name.
    /// One that nobody draws would leave its place on a person's desk empty without a word.
    #[test]
    fn every_widget_of_the_server_is_drawn() {
        super::texts();
        crate::apps::all();
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../modules");
        let mut drawn = BTreeSet::new();
        for module in std::fs::read_dir(modules).unwrap().flatten() {
            let declared = std::fs::read_to_string(module.path().join("server/index.ts"));
            let declared = declared.unwrap_or_default();
            let declared = ows_page::flat(&declared);
            for (at, _) in declared.match_indices(", sizes: [") {
                let begins = declared[..at].rfind("{ id: ").unwrap_or(at);
                let one = &declared[begins..at];
                let said = |name: &str| ows_page::text_after(one, &format!("{name}: "));
                let (Some(id), Some(label)) = (said("id"), said("label")) else {
                    let near = &declared[at..declared.len().min(at + 200)];
                    panic!(
                        "a widget of {:?} is declared another way: {near}",
                        module.path()
                    );
                };
                let widget = ows_ui::desk::widget(&id);
                let widget = widget.unwrap_or_else(|| panic!("no app draws {id}"));
                assert_eq!(Language::English.text(widget.label), label, "{id}");
                assert!(Language::Chinese.has(widget.label), "{id}");
                assert!(Language::Chinese.has(widget.about), "{id}");
                drawn.insert(id);
            }
        }
        assert!(
            drawn.len() > 10,
            "the widgets are declared where they were: {drawn:?}"
        );
    }

    /// The code of every crate, without its tests' folders.
    fn code() -> Vec<(PathBuf, String)> {
        fn sources(folder: &Path, all: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                let name = entry.file_name();
                if path.is_dir() {
                    if name != "target" && name != "tests" {
                        sources(&path, all);
                    }
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    all.push(path);
                }
            }
        }
        let mut all = vec![];
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), &mut all);
        assert!(all.len() > 200, "the code is where it was");
        let read = |path: PathBuf| {
            let code = std::fs::read_to_string(&path).unwrap();
            (path, code)
        };
        all.into_iter().map(read).collect()
    }

    /// The second part of an address that names a place inside an app, for the apps that take no thing there. An app
    /// that gets another opens where it was, and nobody is told.
    const PLACES: [(&str, &[&str]); 6] = [
        (
            "calendar",
            &["tasks", "booking", "event", "events", "day", "month"],
        ),
        (
            "chat",
            &[
                "agent", "apps", "browse", "c", "mentions", "search", "starred", "threads",
            ],
        ),
        ("drive", &["folder", "preview", "share"]),
        (
            "flows",
            &[
                "activity",
                "approvals",
                "catalog",
                "connections",
                "external-ref",
                "f",
                "mine",
                "r",
                "report",
                "skills",
                "traces",
            ],
        ),
        ("projects", &["focus", "p", "policies", "portfolio", "team"]),
        ("tasks", &["item", "list"]),
    ];

    /// An app opens another by an address, which no compiler reads.
    #[test]
    fn every_way_leads_somewhere() {
        let mut lost = BTreeSet::new();
        for (path, code) in code() {
            for way in code.split("Route::of([").skip(1) {
                let parts = way.split(']').next().unwrap_or_default();
                let mut parts = parts.split(',').map(str::trim);
                let (Some(app), Some(place)) = (parts.next(), parts.next()) else {
                    continue;
                };
                let known = PLACES
                    .iter()
                    .find(|(name, _)| app.trim_matches('"') == *name);
                let is_known = known.is_none_or(|(_, places)| {
                    place.is_empty() || places.contains(&place.trim_matches('"'))
                });
                // Studio's own ways, one of them by a name of its own, the page's address of a decision, which has no
                // place of its own there either, what an agent was asked in a conversation, which stands after the
                // conversation's id, and the view a calendar is seen in, which it reads by the same names.
                let excepted = [
                    "place",
                    "SKILLS",
                    "self.say(\"decisionId\")?",
                    "&self.room",
                    "self.view.name()",
                ];
                if !is_known && !excepted.contains(&place) {
                    lost.insert(format!("{app}, {place} in {}", path.display()));
                }
            }
        }
        assert!(lost.is_empty(), "these addresses lead nowhere: {lost:#?}");
    }

    /// What has one of these is pressed or chosen, and a screen reader says what it is called.
    const ROLES: [&str; 14] = [
        "Button",
        "CheckBox",
        "ComboBox",
        "Link",
        "ListBoxOption",
        "ListItem",
        "MenuItem",
        "MenuItemCheckBox",
        "MenuItemRadio",
        "RadioButton",
        "Slider",
        "Switch",
        "Tab",
        "TreeItem",
    ];
    /// The parts of `ui` that have one, and leave it to who calls them to say the name.
    const PARTS: [&str; 6] = [
        ".pressed(",
        "list_row(",
        " open_card(",
        "pieces::open_card(",
        "lists::item(",
        "segment_of(",
    ];

    /// Whether a line gives a control its role.
    fn has_role(line: &str) -> bool {
        let role = line.split(".role(").nth(1).and_then(|role| {
            let (role, _) = role.split_once(')')?;
            role.rsplit("::").next()
        });
        let is_part = PARTS.iter().any(|part| line.contains(part)) && !line.contains("fn ");
        // A press that a view hears has the same word.
        role.is_some_and(|role| ROLES.contains(&role)) || is_part && !line.contains("(event")
    }
    /// The lines of the same chain of calls as one of them, by how far in they stand, as `cargo fmt` leaves them.
    fn chain(lines: &[&str], at: usize) -> Vec<usize> {
        let depth = |line: &str| line.len() - line.trim_start().len();
        let goes_on = |line: &str| line.trim_start().starts_with(['.', ')', '}', ']', '/']);
        let line = lines[at];
        let deep = match goes_on(line) || line.ends_with(['(', '{']) {
            true => depth(line),
            false => depth(line) + 4,
        };
        let mut all = vec![at];
        if goes_on(line) {
            for (at, line) in lines[..at].iter().enumerate().rev() {
                all.extend((depth(line) <= deep).then_some(at));
                if depth(line) < deep || depth(line) == deep && !goes_on(line) {
                    break;
                }
            }
        }
        for (at, line) in lines.iter().enumerate().skip(at + 1) {
            if depth(line) < deep || depth(line) == deep && !goes_on(line) {
                break;
            }
            all.extend((depth(line) == deep).then_some(at));
        }
        all
    }

    /// What is pressed or chosen has a name in its own chain of calls: the words in it are not read by themselves. Where
    /// the name comes from somewhere else, the line above the role says so with `// Its name: `.
    #[test]
    fn every_control_has_a_name() {
        let mut nameless = vec![];
        for (path, code) in code() {
            let lines: Vec<_> = code.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                let is_code = !line.trim_start().starts_with(['/', '"']);
                let is_named = |at: usize| {
                    let before = at.checked_sub(1).map_or("", |before| lines[before]);
                    let is_told = before.trim_start().starts_with("// Its name: ");
                    lines[at].contains(".aria_label(") || is_told
                };
                if is_code && has_role(line) && !chain(&lines, at).into_iter().any(is_named) {
                    nameless.push(format!("{}:{}", path.display(), at + 1));
                }
            }
        }
        assert!(
            nameless.is_empty(),
            "a screen reader cannot say what these are until `.aria_label(…)` does: {nameless:#?}"
        );
    }

    /// Arabic and Persian begin at the right, so a line has a beginning and an end and no left and right.
    #[test]
    fn a_line_begins_where_the_language_does() {
        // What stands on the screen itself: the window's own buttons, and a part of the screen that is taken.
        let of_the_screen = [
            "ui/src/sides.rs",
            "ui/src/frame.rs",
            "ui/src/capture/region.rs",
        ];
        let sides = [
            ".pl(",
            ".pr(",
            ".ml(",
            ".mr(",
            ".ml_auto(",
            ".mr_auto(",
            ".left_0(",
            ".right_0(",
            ".border_l_",
            ".border_r_",
            ".border_l(",
            ".border_r(",
            ".rounded_l",
            ".rounded_r(",
            ".rounded_tl(",
            ".rounded_tr(",
            ".rounded_bl(",
            ".rounded_br(",
            ".justify_end(",
        ];
        let mut found = vec![];
        for (path, code) in code() {
            if of_the_screen.iter().any(|one| path.ends_with(one)) {
                continue;
            }
            for (at, line) in code.lines().enumerate() {
                let is_code = !line.trim_start().starts_with(['/', '"']);
                if is_code && sides.iter().any(|side| line.contains(side)) {
                    found.push(format!("{}:{}", path.display(), at + 1));
                }
            }
        }
        assert!(
            found.is_empty(),
            "say `ps`, `at_end` and the like of `ows_ui::Sides` here: {found:#?}"
        );
    }

    /// GPUI would draw an Arabic text of several lines with its end in the first one.
    #[test]
    fn words_are_said() {
        let as_a_child = concat!(".child(", "cx.text");
        let mut found = vec![];
        for (path, code) in code() {
            for (at, line) in code.lines().enumerate() {
                if line.contains(as_a_child) {
                    found.push(format!("{}:{}", path.display(), at + 1));
                }
            }
        }
        assert!(found.is_empty(), "`.says(…)` draws these: {found:#?}");
    }

    /// The last answer of a read is shown before the new one comes, and is kept under the name the read gives it. What
    /// is read by its id has the id in that name, or one thing shows for a moment what another one is.
    #[test]
    fn every_answer_is_kept_for_what_it_is_about() {
        let mut shared = vec![];
        for (path, code) in code() {
            let lines: Vec<_> = code.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                let is_one_name = line.contains(".read::<") && line.contains("Get>(\"");
                // The input stands right above it.
                let mut above = lines[at.saturating_sub(4)..at]
                    .iter()
                    .map(|line| line.trim());
                let has_id = |line: &str| {
                    line.starts_with("id: ") || line.contains(" id: ") || line.contains("\"id\": ")
                };
                if is_one_name && above.any(has_id) {
                    shared.push(format!("{}:{}", path.display(), at + 1));
                }
            }
        }
        assert!(
            shared.is_empty(),
            "these show the answer about another thing: {shared:#?}"
        );
    }

    /// Every text the code of any crate asks for by its id is there. A crate's own test knows the ids of that crate
    /// alone, and a button named by an id that nobody has shows the id.
    #[test]
    fn every_text_is_there() {
        super::texts();
        crate::apps::all();
        ows_shell::init();
        ows_ui::texts::add(
            include_str!("../../web/texts/en.json"),
            include_str!("../../web/texts/zh-CN.json"),
        );
        let mut lost = BTreeSet::new();
        for key in ows_ui::shortcuts::Key::ALL {
            for language in [Language::English, Language::Chinese] {
                if !language.has(key.label()) || language.takes_values(key.label()) {
                    lost.insert(format!("{} for {key:?}", key.label()));
                }
            }
        }
        for (path, code) in code() {
            let mut before = "";
            for (at, word) in code.split('"').enumerate() {
                let asked = [".text(", ".text_with("]
                    .iter()
                    .any(|ask| before.trim_end().ends_with(ask));
                let id = word.contains('.')
                    && word
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
                    && !word.ends_with('.');
                if at % 2 == 1
                    && id
                    && (asked || word.starts_with("ui."))
                    && !Language::English.has(word)
                {
                    lost.insert(format!("{word} in {}", path.display()));
                }
                if at % 2 == 1
                    && before.trim_end().ends_with(".text(")
                    && Language::English.takes_values(word)
                {
                    lost.insert(format!("the values of {word} in {}", path.display()));
                }
                before = word;
            }
        }
        assert!(lost.is_empty(), "these ids have no text: {lost:#?}");
    }

    #[test]
    fn the_first_runs_texts() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("first_run.rs"),
                include_str!("home.rs"),
                include_str!("tray.rs"),
            ],
            &[
                "add.",
                "address.",
                "browser.",
                "cancel",
                "connected.",
                "demo.",
                "error.",
                "known.",
                "link.",
                "local.",
                "none.",
                "plain.",
                "removing",
                "searching",
                "tray.",
                "welcome.",
                "window.",
                "working",
            ],
        );
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn the_application_menu_before_sign_in_in_every_language(cx: &mut gpui::TestAppContext) {
        super::texts();
        ows_shell::init();
        cx.update(|cx| {
            for language in Language::ALL {
                ows_ui::begin_in(language, cx);
                drop(ows_ui::texts::foreign());
                ows_shell::signed_out_menus(cx);
                let menus = cx.get_menus().expect("native menus");
                assert_eq!(menus.len(), 1);
                let Some(gpui::OwnedMenuItem::Action { name, .. }) = menus[0].items.last() else {
                    panic!("expected Quit at the end of the application menu");
                };
                assert_eq!(name.as_str(), language.text("window.quit").as_ref());
                let missing = ows_ui::texts::foreign();
                assert!(missing.is_empty(), "{language:?} lacks {missing:?}");
            }
        });
    }
}
