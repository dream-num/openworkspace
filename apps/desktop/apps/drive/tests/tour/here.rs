//! What Drive's own list says of the files that are on this computer, with the workspace itself behind the sync folder.

use super::*;
use ows_drive::computer::{self, Means};
use ows_sync::{disk::Disk, drive::Drive};
use ows_ui::{Words, Workspace};
use std::{fs, sync::Arc};

const SETTLE: Duration = Duration::from_millis(500);

fn act(tour: &mut Tour, file: &str, act: &str) {
    tour.right_click(&format!("file {file}"));
    tour.wait("trash");
    tour.open_level(act);
    tour.pass(Duration::from_millis(200));
    tour.click(act);
}

fn here(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-here", look, language) else {
        return;
    };
    let tag = language.tag();
    let home = std::env::temp_dir().join(format!("ows-here-{tag}-{}", std::process::id()));
    fs::create_dir_all(home.join("place")).unwrap();
    let means = |cx: &gpui::App| Means {
        data: home.join("data"),
        place: home.join("place"),
        files: Arc::new(Disk::with_trash(home.join("trash"))),
        remote: Arc::new(Drive::new(Workspace::of(cx).api.fresh())),
        picked: None,
    };
    let mine = tour.update(|_, cx| {
        let means = means(cx);
        cx.set_global(means);
        computer::begin(cx);
        cx.text("drive.sync.myFiles").to_string()
    });
    // The first of the person's folders, so that it is seen without going down the list.
    let mark = mark().replace("Drive tour", "Aa here");
    folder(&mut tour, &mark);
    send(&mut tour, "Agenda.txt", "What the meeting is about.");
    send(&mut tour, "Plan.txt", "What happens next.");
    // Nothing is said of this computer before there is a folder on it.
    tour.right_click("file Plan.txt");
    tour.wait("trash");
    tour.open_level("notify");
    assert!(!tour.sees("always-here"));
    tour.keys("escape");
    tour.keys("escape");

    // This one folder, and its files only once they are opened.
    tour.click("place sync");
    tour.wait(&format!("keep {mine}"));
    tour.click(&format!("keep {mine}"));
    tour.wait(&format!("keep {mark}"));
    tour.bring(&format!("keep {mark}"));
    tour.click(&format!("keep {mark}"));
    tour.bring("choice fetched");
    tour.click("choice fetched");
    tour.bring("begin");
    tour.click("begin");
    tour.wait("state even");
    let folder = home.join("place/Open Workspace").join(&mark);
    let folder = if folder.exists() {
        folder
    } else {
        home.join("place/Open Workspace").join(&mine).join(&mark)
    };
    let agenda = folder.join("Agenda.txt");
    assert!(folder.exists() && !agenda.exists(), "{folder:?}");

    tour.click("place files");
    tour.click(&format!("file {mark}"));
    tour.wait("file Agenda.txt");
    tour.pass(SETTLE);
    // What is only in Drive has no sign: everything in this list is there.
    assert!(!tour.sees("always Agenda.txt"));
    tour.right_click("file Agenda.txt");
    tour.wait("always-here");
    tour.pass(Duration::from_millis(200));
    assert!(!tour.sees("free-up"));
    tour.shot("menu");
    tour.click("always-here");
    tour.wait("always Agenda.txt");
    tour.until("the agenda", |_| agenda.exists().then_some(()));
    tour.shot("signs");
    tour.right_click("file Agenda.txt");
    tour.wait("trash");
    tour.open_level("free-up");
    assert!(tour.sees("reveal") && !tour.sees("always-here"));
    tour.pass(Duration::from_millis(200));
    tour.shot("menu-here");
    tour.click("free-up");
    tour.wait_gone("always Agenda.txt");
    tour.until("the agenda's room", |_| (!agenda.exists()).then_some(()));

    // The folder with everything in it.
    tour.click("place files");
    act(&mut tour, &mark, "always-here");
    tour.wait(&format!("always {mark}"));
    tour.click(&format!("file {mark}"));
    tour.wait("always Agenda.txt");
    tour.wait("always Plan.txt");
    assert!(agenda.exists() && folder.join("Plan.txt").exists());

    let id = Person::me().file(&mark).unwrap()["id"].clone();
    Person::me().destroy(id.as_str().unwrap());
    drop(tour);
    let _ = fs::remove_dir_all(home);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_english() {
    here("clear:light", Language::English);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_chinese() {
    here("slack.emerald:dark", Language::Chinese);
}
