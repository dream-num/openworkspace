//! The client answers again what it read, for the time without a network. The synced folder must never act on that: an
//! old list of Drive's files looks like files that were removed there, or came back.

use ows_client::{
    Address, Api, Client, Kept, Store,
    testing::{answer, session, workspace},
};
use ows_sync::{
    drive::Drive,
    engine::{Engine, Options},
    known::Known,
    names::System,
    remote::{MINE, Remote},
    report::State,
    testing::{
        Fuse,
        cloud::Cloud,
        desk::{ROOT, words},
        memory::{Memory, Shared},
    },
};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};

/// The connection of a client that read these answers once and has had no network since.
fn cut_off(answers: &[&str], read: impl Fn(&Api) -> Vec<Value>) -> Api {
    let all = answers.iter().map(|text| answer("200 OK", "", text));
    let (address, _asked): (Address, _) = workspace(all.collect());
    let session = session(address.clone(), "a cookie");
    let api = Api::new(&Client::default(), address, Some(&session), "en-US");
    let api = api.keeping(Kept::new(Store::in_memory(), "a 1".into(), || {}));
    let first = read(&api);
    let answers = answers
        .iter()
        .map(|text| serde_json::from_str(text).unwrap());
    assert_eq!(first, answers.collect::<Vec<Value>>());
    // What the apps show from now on is what was read then.
    assert_eq!(read(&api), first);
    api
}
fn files(api: &Api) -> Value {
    api.get("/workspace-api/files").unwrap()
}
fn view(id: &str, name: &str, saved: i64) -> String {
    format!(
        r#"{{"id":"{id}","name":"{name}","kind":"upload","createdAt":1,"modifiedAt":1,"savedAt":{saved},"size":1,
        "owner":{{"me":true}},"capabilities":{{"canEdit":true,"canMove":true,"canTrash":true,"canDownload":true}}}}"#
    )
}

#[test]
fn an_old_list_is_no_list() {
    let list = format!("[{}]", view("a", "a.txt", 1));
    let api = cut_off(&[&list], |api| vec![files(api)]);
    assert!(Drive::new(api).list().is_err());
}

#[test]
fn no_question_of_the_engine_has_an_old_answer() {
    let versions = r#"{"versions":[{"contentRevision":1,"contentHash":"aa"}]}"#;
    let api = cut_off(
        &[&view("a", "a.txt", 1), versions, r#"{"allowed":true}"#],
        |api| {
            let id = json!({ "id": "a" });
            vec![
                api.get("/workspace-api/files/a").unwrap(),
                api.call_value("drive.file.versions", &id).unwrap(),
                api.call_value("drive.nearby.get", &json!({})).unwrap(),
            ]
        },
    );
    let drive = Drive::new(api);
    assert!(drive.one("a").is_err());
    assert!(drive.hash("a", 1).is_err());
    assert!(drive.revision_of("a", "aa").is_err());
    assert!(drive.follows("a", 2, 1).is_err());
    assert!(drive.blocks("a", 1).is_err());
    assert!(drive.nearby_allowed().is_err());
    assert!(drive.nearby_ask("a", 1, "one", "192.168.1.2").is_err());
    let mut bytes = vec![];
    let part = drive.part("a", 1, 0..1, &mut bytes, &mut |_| true);
    let whole = drive.fetch("a", 0, &mut |_| true, &mut bytes, &mut |_| true);
    assert!(part.is_err() && whole.is_err() && bytes.is_empty());
}

#[test]
fn nothing_is_done_on_either_side_without_a_network() {
    let fuse = Arc::new(Fuse::new());
    let (cloud, memory) = (
        Arc::new(Cloud::new(fuse.clone(), 1)),
        Arc::new(Memory::new(System::Mac, fuse)),
    );
    let folder = std::env::temp_dir().join(format!("ows-offline-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let store = folder.join("sync.sqlite");
    let options = |remote: Arc<dyn Remote>| Options {
        files: Arc::new(Shared(memory.clone())),
        remote,
        known: Known::open(&store).unwrap(),
        words: words(),
        clock: Arc::new(|| 1_699_956_800_000),
    };
    let old = cloud.file(MINE, "old.txt", b"1");
    cloud.file(MINE, "new.txt", b"2");
    let mut engine = Engine::found(options(cloud.clone()), Path::new(ROOT), false).unwrap();
    engine.keep(MINE).unwrap();
    for _ in 0..20 {
        engine.step();
        while let Some(job) = engine.next_job() {
            let outcome = engine.carrier().run(job);
            engine.finish(outcome);
        }
    }
    assert_eq!(engine.status().state, State::Even);
    drop(engine);
    let here = || memory.all(Path::new(ROOT));
    let is_there = |name: &str| here().iter().any(|(path, _)| path.ends_with(name));
    assert!(is_there("old.txt") && is_there("new.txt"));

    // The list that was kept is older than one of the files, and knows one that is gone since.
    let list = [view(&old, "old.txt", 1), view("gone", "gone.txt", 1)];
    let api = cut_off(&[&format!("[{}]", list.join(","))], |api| vec![files(api)]);
    let mut engine = Engine::open(options(Arc::new(Drive::new(api))))
        .unwrap()
        .unwrap();
    memory
        .save(&Path::new(ROOT).join("My files/mine.txt"), b"3")
        .unwrap();
    let before = here();
    for _ in 0..20 {
        engine.changed_here(None);
        engine.changed_there(None);
        engine.step();
        assert!(engine.next_job().is_none());
    }
    assert_eq!(engine.status().state, State::Offline);
    assert_eq!(here(), before);
    assert!(engine.status().troubles.is_empty());
    drop(engine);
    std::fs::remove_dir_all(&folder).unwrap();
}
