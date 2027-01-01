//! Windows needs a native graphics device even for an offscreen tour. Draw the real first
//! window with DirectWrite and D3D, without taking focus, capturing the desktop or opening a server.
use super::*;
use gpui::{
    AsyncApp, Bounds, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, WindowBounds, WindowOptions, point, size,
};
use ows_ui::{assets::Assets, tour::Stands};
use std::path::PathBuf;

fn draw(handle: AnyWindowHandle, cx: &mut AsyncApp) {
    Stands::begin_drawing(handle);
    handle
        .update(cx, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
}

fn press(handle: AnyWindowHandle, id: &str, cx: &mut AsyncApp) {
    let position = Stands::place(id)
        .unwrap_or_else(|| panic!("no {id}"))
        .center();
    let button = MouseButton::Left;
    let modifiers = Modifiers::none();
    let down = MouseDownEvent {
        position,
        button,
        modifiers,
        click_count: 1,
        first_mouse: false,
    };
    let up = MouseUpEvent {
        position,
        button,
        modifiers,
        click_count: 1,
    };
    let away = MouseMoveEvent {
        position: point(px(1.), px(1.)),
        modifiers,
        pressed_button: None,
    };
    for event in [
        PlatformInput::MouseDown(down),
        PlatformInput::MouseUp(up),
        PlatformInput::MouseMove(away),
    ] {
        handle
            .update(cx, |_, window, cx| {
                window.dispatch_event(event, cx);
            })
            .unwrap();
    }
}

fn type_in(handle: AnyWindowHandle, text: &str, cx: &mut AsyncApp) {
    handle
        .update(cx, |_, window, cx| {
            for letter in text.chars() {
                window.dispatch_keystroke(
                    Keystroke {
                        modifiers: Modifiers::none(),
                        key: if letter == ' ' {
                            "space".into()
                        } else {
                            letter.to_string()
                        },
                        key_char: Some(letter.to_string()),
                    },
                    cx,
                );
            }
        })
        .unwrap();
}

async fn pictures(folder: PathBuf, cx: &mut AsyncApp) {
    let size = size(px(1440.), px(935.));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size,
        ))),
        titlebar: None,
        focus: false,
        show: false,
        ..Default::default()
    };
    let handle: AnyWindowHandle = cx
        .open_window(options, |window, cx| {
            let store = Store::in_memory();
            let given = services(Arc::default(), store.clone(), Language::English);
            let home = cx.new(|cx| crate::home::Home::new(given, store, None, window, cx));
            cx.set_global(First(home.read(cx).first_run()));
            cx.new(|cx| Root::new(home, window, cx))
        })
        .await
        .unwrap()
        .into();
    handle
        .update(cx, |_, window, _| window.resize(size))
        .unwrap();
    let view = cx.update(|cx| cx.global::<First>().0.clone());
    let mut misses = Vec::new();
    let chosen = std::env::var("OWS_LANGUAGES").unwrap_or_default();
    for tag in chosen.split_whitespace() {
        assert!(Language::ALL.iter().any(|language| language.tag() == tag));
    }
    for language in Language::ALL {
        if !chosen.is_empty() && !chosen.split_whitespace().any(|tag| tag == language.tag()) {
            continue;
        }
        view.update(cx, |view, cx| view.speak(language, cx));
        drop(ows_ui::texts::foreign());
        drop(ows_ui::texts::lost());
        let tag = language.tag();
        if std::env::var_os("OWS_SETUP_PICTURES").is_some() {
            use local::{Stage, State, Trouble};
            let offer = ows_computer::local::Offer::pretended(196 << 20, 724 << 20);
            let fetching = Stage::Fetching {
                had: 81 << 20,
                size: 196 << 20,
                left: Some(26),
            };
            let trouble = Trouble {
                text: "shell.local.error.unreachable",
                names: String::new(),
            };
            let address = Address::parse("127.0.0.1:3480").unwrap();
            for (step, state, page, ready) in [
                (
                    "welcome",
                    State::Offered(offer.clone()),
                    Step::Address,
                    "try-local",
                ),
                ("install", State::Offered(offer), Step::Local, "get-local"),
                (
                    "download",
                    State::Under {
                        stage: fetching,
                        part: 29,
                    },
                    Step::Local,
                    "cancel",
                ),
                ("retry", State::Failed(trouble), Step::Local, "again-local"),
                (
                    "browser",
                    State::Runs(address.clone()),
                    Step::Browser {
                        address,
                        page: String::new(),
                        setup: true,
                    },
                    "again",
                ),
            ] {
                view.update(cx, |view, cx| {
                    Here::pretend(state, None, cx);
                    view.go(page, cx);
                });
                for _ in 0..4 {
                    cx.background_executor()
                        .timer(Duration::from_millis(45))
                        .await;
                    draw(handle, cx);
                }
                assert!(Stands::place(ready).is_some(), "{tag} {step} lacks {ready}");
                let image = handle
                    .update(cx, |_, window, _| window.render_to_image().unwrap())
                    .unwrap();
                image
                    .save(folder.join(format!("{tag}-{step}.png")))
                    .unwrap();
                println!("{tag} {step}");
            }
            assert!(ows_ui::texts::foreign().is_empty());
            assert!(ows_ui::texts::lost().is_empty());
            continue;
        }
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../shell/demo")
            .join(format!("{tag}.json"));
        let story: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let word = |key: &str| story[key].as_str().unwrap();
        let launch = word("launch");
        let title = word("budget");
        let decide = format!("approved {title}");
        let poster = format!("file {launch}.jpg");
        let brief = format!("file {}.md", word("brief"));
        let budget = format!("file {title}.md");
        let minutes = format!("file {}.md", word("minutes"));
        let meeting = format!("meeting {}", word("rehearsal"));
        let event = format!("event {}", word("rehearsal"));
        let letter = format!("message {}", word("rehearsal"));
        let saved = format!("message {launch}");
        let project = format!("project {launch}");
        let session = format!("session {}", word("question"));
        let summary = format!("session {}", word("progress"));
        let today = format!("session {}", word("today"));
        let actions = format!("session {}", word("actions"));
        let checked = format!("link {}", word("testSound"));
        let files = format!("file {}", word("brand"));
        let progress = format!("link {launch} · 33% → 67%");
        let rehearsal = format!("link {} · 14:00", word("rehearsal"));
        let typing = format!("message {}", word("typing"));
        // Wait for content, then press a control as a person would. Empty
        // names are navigation steps that do not need a second picture.
        for (step, ready, action) in [
            ("start", "try-demo", "try-demo"),
            ("typing", &typing, ""),
            ("chat", decide.as_str(), "app workbench"),
            ("before", "projects.progress", "app chat"),
            ("", decide.as_str(), decide.as_str()),
            ("approved", &progress, &progress),
            ("progress", "plan-summary", "app workbench"),
            ("workbench", "projects.progress", "app chat"),
            ("", &rehearsal, &rehearsal),
            ("", "detail", "close-detail"),
            ("", &meeting, "app tasks"),
            ("tasks", "new-list", "app drive"),
            ("drive", &poster, "new"),
            ("", "upload-files", "upload-files"),
            ("upload-limit", "connection-required", "cancel"),
            ("", &poster, "place files"),
            ("folders", &files, &files),
            ("brand", &poster, "place home"),
            ("", &poster, &poster),
            ("poster", "picture", &brief),
            ("brief", "text-block-0", "browser"),
            ("browser-limit", "connection-required", "dialog-close"),
            ("", "text-block-0", &budget),
            ("cost", "text-block-0", &minutes),
            ("minutes", "text-block-0", "app meet"),
            ("meet", &meeting, &meeting),
            ("details", "detail", "join-meeting"),
            ("call-limit", "connection-required", "cancel"),
            ("", "detail", "tab agenda"),
            ("agenda", "tab about", "tab about"),
            ("", &budget, &budget),
            ("", "text-block-0", "app meet"),
            ("", "place notes", "place notes"),
            ("notes", "note notes", "read-minutes"),
            ("minutes-detail", "point 1", "propose"),
            ("created", "open-todo", "app chat"),
            ("notice", &checked, &checked),
            ("task-detail", "close-detail", "finish"),
            ("", "new-list", "app workbench"),
            ("after-task", "projects.progress", "app calendar"),
            ("calendar", &event, "app mail"),
            ("mail", &letter, &letter),
            ("letter", "subject", "compose"),
            ("compose", "compose-title", "subject"),
            ("", "compose-title", "send"),
            ("mail-limit", "connection-required", "cancel"),
            ("", "compose-title", "attach"),
            ("attachment-limit", "connection-required", "cancel"),
            ("draft", "compose-title", "save-close"),
            ("", "folder drafts", "folder drafts"),
            ("drafts", &saved, "app projects"),
            ("projects", &project, &project),
            ("project", "plan-summary", "app copilot"),
            ("copilot", &summary, "suggest progress"),
            ("status", "turn progress", &today),
            ("today", "turn today", &actions),
            ("actions", "turn actions", &session),
            ("answer", "turn answer", "field"),
            ("", "field", "send"),
            ("assistant-limit", "connection-required", "cancel"),
            ("question", "field", "app chat"),
            ("", "open-request", "open-request"),
            ("budget", "leave-place", "app mail"),
            ("", "compose", "compose"),
            ("", "compose-title", "send"),
            ("", "connection-required", "confirm"),
            ("returned", "try-demo", ""),
        ] {
            for _ in 0..70 {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                draw(handle, cx);
                if Stands::place(ready).is_some()
                    && (action.is_empty() || Stands::place(action).is_some())
                    && (ready == "connection-required"
                        || Stands::place("connection-required").is_none())
                {
                    break;
                }
            }
            // The image decoder and the reader lay out a second frame after loading.
            let frames = match step {
                "" => 1,
                "before" | "workbench" | "after-task" => 12,
                "poster" | "brief" | "cost" | "minutes" | "brand" | "drive" => 5,
                _ => 3,
            };
            for _ in 0..frames {
                cx.background_executor()
                    .timer(Duration::from_millis(55))
                    .await;
                draw(handle, cx);
            }
            if !step.is_empty() || Stands::place(ready).is_none() {
                let image = handle
                    .update(cx, |_, window, _| window.render_to_image().unwrap())
                    .unwrap();
                let file = folder.join(format!("{tag}-{step}.png"));
                image.save(&file).unwrap();
                println!("{}", file.display());
            }
            if Stands::place(ready).is_none()
                || (!action.is_empty() && Stands::place(action).is_none())
            {
                println!("FOREIGN {:?}", ows_ui::texts::foreign());
                println!("LOST {:?}", ows_ui::texts::lost());
            }
            assert!(
                Stands::place(ready).is_some(),
                "{tag} {step} lacks {ready} in {:?}",
                Stands::names()
            );
            if step == "approved" {
                assert!(Stands::place(&decide).is_none());
            }
            assert_eq!(
                Stands::place("connection-required").is_some(),
                ready == "connection-required",
                "{tag} {step}: unexpected connection prompt"
            );
            if !action.is_empty() {
                press(handle, action, cx);
            }
            if step == "compose" {
                type_in(handle, launch, cx);
            } else if step == "answer" {
                type_in(handle, "Atlas?", cx);
            }
        }
        let fallback = ows_ui::texts::foreign();
        let missing = ows_ui::texts::lost();
        if !fallback.is_empty() || !missing.is_empty() {
            println!("FOREIGN {fallback:?}");
            println!("LOST {missing:?}");
            misses.push(tag);
        }
    }
    assert!(misses.is_empty(), "missing translations in {misses:?}");
}

struct First(Entity<FirstRun>);
impl gpui::Global for First {}

#[test]
#[ignore = "run alone with OWS_PICTURES and a Windows graphics device"]
fn offline_demo_windows() {
    let folder = PathBuf::from(std::env::var_os("OWS_PICTURES").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            crate::texts();
            ows_shell::init();
            ows_shell::keys(cx);
            crate::begin(cx);
            let look = std::env::var("OWS_DEMO_LOOK").unwrap_or_else(|_| "clear:light".into());
            Look::parse(&look).unwrap().apply(cx);
            ows_ui::begin_in(Language::English, cx);
            cx.spawn(async move |cx| {
                pictures(folder, cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}
