use super::*;
use ows_api::copilot::device_list;
use ows_client::{Address, Client, testing};
use serde_json::json;

const KEY: &str = "key-of-this-computer";
const ASKED: &str = "what the person asked it";

/// Every file under a folder, as bytes.
fn files(folder: &std::path::Path) -> Vec<Vec<u8>> {
    let entries = std::fs::read_dir(folder).unwrap().flatten();
    let files = entries.flat_map(|entry| match entry.path() {
        path if path.is_dir() => files(&path),
        path => vec![std::fs::read(path).unwrap()],
    });
    files.collect()
}
fn holds(folder: &std::path::Path, word: &str) -> bool {
    let has = |file: &Vec<u8>| file.windows(word.len()).any(|part| part == word.as_bytes());
    files(folder).iter().any(has)
}

/// Every read is kept on the computer by itself. The key of a connection and what a turn is about are not.
#[test]
fn neither_the_key_nor_the_work_lies_in_a_file() {
    let said = |body: &serde_json::Value| {
        testing::answer(
            "200 OK",
            "Content-Type: application/json\r\n",
            &body.to_string(),
        )
    };
    let device = json!({
        "id": "one", "device": "here", "deviceName": "Study", "agent": "codex", "name": "Codex",
        "changes": false, "outside": false, "remote": false, "handover": false, "main": true, "models": [], "choice": {},
        "online": true, "createdAt": 1,
    });
    let work = json!({ "over": false, "work": { "prompt": ASKED } });
    let (address, asked) = testing::workspace(vec![
        said(&json!({ "sessions": [] })),
        said(
            &json!({ "allowed": { "agents": [], "reach": "full", "changes": true, "outside": true, "remote": true },
            "devices": [device] }),
        ),
        said(&json!({ "device": device, "key": KEY })),
        said(&json!({ "waiting": [] })),
        said(&work),
    ]);
    ask_all(&address);
    let asked: Vec<String> = asked.iter().take(5).collect();
    assert!(asked[4].contains(KEY), "the key goes to the workspace");
}

fn ask_all(address: &Address) {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(folder.path()).unwrap();
    let kept = ows_client::Kept::new(store.clone(), "ada".into(), || {});
    let api =
        Api::with_cookie(&Client::default(), address.clone(), "session=1", "en-US").keeping(kept);
    // Something that is kept, to see that this looks in the right place.
    let list = api.call_value("copilot.session.list", &json!({})).unwrap();
    assert!(list["sessions"].is_array());
    assert!(holds(folder.path(), "sessions"));
    api.call::<DeviceList>(&DeviceListInput {}).unwrap();
    let bound = api.call::<DeviceBind>(&DeviceBindInput::default()).unwrap();
    assert_eq!(bound.key, KEY);
    let desk = Wire(api);
    let ask = |key: &str| json!({ "id": "one", "key": key });
    let answer: serde_json::Value = desk.0.post(SEEN_ROUTE, &ask(KEY)).unwrap();
    assert!(answer["waiting"].is_array());
    let answer: serde_json::Value = desk.0.post(WORK_ROUTE, &ask(KEY)).unwrap();
    assert_eq!(answer["work"]["prompt"], ASKED);
    for word in [KEY, ASKED, "Study"] {
        assert!(!holds(folder.path(), word), "{word}");
    }
    assert!(ows_api::kept("copilot.device.bind").is_none());
    assert!(ows_api::kept("copilot.device.list").is_none());
}

#[test]
fn a_key_is_not_told() {
    let key = Key::new(KEY.into());
    let bound = Bound {
        kept: Kept::default(),
        key: key.clone(),
    };
    let written = format!("{key:?} {bound:?}");
    assert!(!written.contains(KEY), "{written}");
}

/// Work from elsewhere is what the person starts from the web, and what their assistant hands over.
#[test]
fn what_gives_a_program_more_takes_the_key_and_the_leave_of_the_organization() {
    type Turns = fn(&mut DeviceUpdateInput) -> &mut Option<bool>;
    let more: [Turns; 4] = [
        |update| &mut update.changes,
        |update| &mut update.outside,
        |update| &mut update.remote,
        |update| &mut update.handover,
    ];
    for turns in more {
        for on in [true, false] {
            let mut update = DeviceUpdateInput::default();
            *turns(&mut update) = Some(on);
            assert_eq!(gives_more(&update), on);
        }
    }
    let main = DeviceUpdateInput {
        main: Some(true),
        ..Default::default()
    };
    assert!(!gives_more(&main));
    // To be asked less often is more for the program.
    for (asks, more) in [(OUTSIDE, true), (ALWAYS, false)] {
        let update = DeviceUpdateInput {
            asks: Some(asks.into()),
            ..Default::default()
        };
        assert_eq!(gives_more(&update), more);
    }

    let wanted = |allowed: Option<serde_json::Value>| {
        let allowed: Option<Allowed> =
            allowed.map(|allowed| serde_json::from_value(allowed).unwrap());
        let all = Wanted {
            kind: Kind::Codex,
            version: "1".into(),
            untested: false,
            models: vec![],
            choice: Choice::default(),
            terminal: false,
            can: ows_harness::Can::default(),
            name: "Study".into(),
            folder: None,
            changes: true,
            outside: true,
            always: false,
            remote: true,
            handover: true,
            main: true,
        };
        let kept = all.within(allowed.as_ref());
        assert!(kept.main);
        [kept.changes, kept.outside, kept.remote, kept.handover]
    };
    let allowed = |changes: bool, outside: bool, remote: bool| json!({ "agents": ["codex"], "reach": "full", "changes": changes, "outside": outside, "remote": remote });
    assert_eq!(wanted(Some(allowed(true, true, true))), [true; 4]);
    assert_eq!(
        wanted(Some(allowed(true, false, false))),
        [true, false, false, false]
    );
    assert_eq!(
        wanted(Some(allowed(false, false, true))),
        [false, false, true, true]
    );
    // What leaves the sandbox may change files too.
    assert_eq!(wanted(Some(allowed(false, true, false))), [false; 4]);
    assert_eq!(wanted(None), [false; 4]);
}

#[test]
fn every_end_is_said_in_words_of_the_person() {
    crate::copilot();
    let whys = [
        Why::Problem(Problem::Missing),
        Why::Problem(Problem::SignedOut),
        Why::Problem(Problem::Busy),
        Why::Problem(Problem::Folder),
        Why::Problem(Problem::Unfit),
        Why::Problem(Problem::Slow),
        Why::Problem(Problem::Loose),
        Why::Reason(Reason::Limit),
        Why::Reason(Reason::Unreachable),
        Why::Reason(Reason::TooLong),
        Why::Reason(Reason::TooMuch),
        Why::Reason(Reason::Broke),
        Why::Reason(Reason::Silent),
        Why::Reason(Reason::Said("no such thing".into())),
        Why::Leaves,
    ];
    for (language, wanted) in [
        (Language::English, "12"),
        (Language::Chinese, "12 \u{4e2a}"),
    ] {
        let said = says(Kind::Codex, &Why::Cut(12), language);
        assert!(said.contains(wanted), "{said}");
    }
    for language in [Language::English, Language::Chinese] {
        for why in &whys {
            let said = says(Kind::Codex, why, language);
            assert!(
                said.contains("Codex") && !said.contains("copilot."),
                "{said}"
            );
        }
    }
}

#[test]
fn a_refusal_of_the_workspace_is_told_apart() {
    let refused = |status: u16| {
        let mut refused: ows_client::api::Refused = serde_json::from_value(json!({
            "code": "no", "message": "no", "detail": null, "retryable": false,
        }))
        .unwrap();
        refused.status = status;
        unheard(&CallError::Refused(Box::new(refused)))
    };
    assert_eq!(refused(404), Unheard::Gone);
    assert_eq!(refused(403), Unheard::Refused);
    assert_eq!(refused(400), Unheard::Wrong);
    assert_eq!(refused(503), Unheard::Offline);
    assert_eq!(unheard(&CallError::Offline), Unheard::Offline);
}

#[test]
fn a_change_shows_before_it_is_answered() {
    let device = |id: &str, main: bool| device_list::Device {
        id: id.into(),
        main,
        ..Default::default()
    };
    let mut devices = vec![device("one", true), device("two", false)];
    let update = DeviceUpdateInput {
        id: "two".into(),
        main: Some(true),
        folder: Some(None),
        device_name: Some("Study".into()),
        asks: Some(OUTSIDE.into()),
        ..Default::default()
    };
    shows(&mut devices, &update);
    let mains: Vec<bool> = devices.iter().map(|one| one.main).collect();
    // One program is the assistant.
    assert_eq!(mains, [false, true]);
    assert_eq!(
        (devices[1].device_name.as_str(), devices[1].folder.as_ref()),
        ("Study", None)
    );
    assert_eq!(devices[1].asks, OUTSIDE);
}

#[test]
fn the_workspace_hears_the_name_of_a_folder_alone() {
    let name = |path: &str| folder_name(std::path::Path::new(path));
    assert_eq!(name("/work/notes").as_deref(), Some("notes"));
    assert_eq!(name("/"), None);
    assert_eq!(
        name(&format!("/work/{}", "x".repeat(300))).unwrap().len(),
        100
    );
}
