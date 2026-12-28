//! The synced folder, walked through as a person, on a real folder of the test's own. Drive is a stand-in, so that
//! everything that can go wrong does: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-drive --test computer -- --ignored`.
//! The engine against a workspace that runs is `sync/tests/workspace.rs`.

use ows_drive::computer::{self, Folder, Means};
use ows_shell::testing::tour;
use ows_sync::{
    disk::Disk,
    remote::{Kept, MINE, Sort},
    testing::{Fuse, cloud::Cloud},
};
use ows_ui::{Language, Words, tour::Tour};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

struct Walk {
    tour: Tour,
    cloud: Arc<Cloud>,
    home: PathBuf,
}
impl Drop for Walk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

impl Walk {
    /// Opens its place in Drive. The shared drives stand over it and may come a moment later.
    fn opens(&mut self) {
        self.until("the shared drives", |at| at.tour.first("drive ").is_some());
        self.tour.click("place sync");
    }
    fn begin(name: &str, look: &str, language: Language) -> Option<Self> {
        let entries = vec![ows_drive::entry()];
        let mut tour = tour(name, look, language, (1280., 860.), entries)?;
        let home = std::env::temp_dir().join(format!(
            "ows-{name}-{}-{}",
            language.tag(),
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("place")).unwrap();
        let cloud = Arc::new(Cloud::new(Arc::new(Fuse::new()), 1));
        cloud.options.lock().unwrap().part = 256 * 1024;
        let means = Means {
            data: home.join("data"),
            place: home.join("place"),
            files: Arc::new(Disk::with_trash(home.join("trash"))),
            remote: cloud.clone(),
            picked: None,
        };
        tour.update(|_, cx| {
            cx.set_global(means);
            computer::begin(cx);
        });
        Some(Self { tour, cloud, home })
    }
    fn folder(&self) -> PathBuf {
        self.home.join("place/Open Workspace")
    }
    /// The system's dialog would answer with this folder.
    fn picks(&mut self, folder: &Path) {
        let folder = folder.to_owned();
        self.tour.update(|_, cx| {
            Folder::of(cx).update(cx, |synced, _| synced.means.picked = Some(folder));
        });
    }
    /// What the person's own files are called in the folder.
    fn my_files(&mut self) -> String {
        self.tour
            .update(|_, cx| cx.text("drive.sync.myFiles").to_string())
    }
    /// What moves takes its time from now on, or no longer, so that there is something on its way to be seen.
    fn slow(&self, is_slow: bool) {
        let slowly = move |_: &str| {
            if is_slow {
                std::thread::sleep(Duration::from_millis(150));
            }
        };
        *self.cloud.fuse.meanwhile.lock().unwrap() = Some(Box::new(slowly));
    }
    /// Opens a menu and lets it come to rest.
    fn menu(&mut self, name: &str, entry: &str) {
        self.tour.click(name);
        self.tour.wait(entry);
        self.tour.pass(Duration::from_millis(200));
    }
    /// What is set of the folder, in Drive's settings.
    fn settings(&mut self) {
        self.menu("menu", "settings");
        self.tour.click("settings");
        self.tour.wait("limit-up");
        self.tour.pass(Duration::from_millis(400));
    }
    fn done(&mut self) {
        self.tour.bring("done");
        self.tour.click("done");
        self.tour.wait_gone("limit-up");
    }
    /// Lets the engine's threads and the window go on until something is so.
    fn until(&mut self, what: &str, so: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !so(self) {
            assert!(
                start.elapsed() < Duration::from_secs(40),
                "it never came: {what}"
            );
            std::thread::sleep(Duration::from_millis(30));
            self.tour.pass(Duration::from_millis(30));
        }
    }
    fn drive(&self, name: &str) -> Option<String> {
        let items = self.cloud.items();
        let (id, _) = items
            .iter()
            .find(|(id, item)| item.name == name && !self.cloud.is_gone(id))?;
        Some(String::from_utf8_lossy(&self.cloud.bytes(id)?).into_owned())
    }
    /// What the live channel says, which the stand-in does not have.
    fn hear(&mut self) {
        let news = self.cloud.news();
        self.tour.update(|_, cx| {
            if let computer::Stands::On(sync, _) = &Folder::of(cx).read(cx).stands {
                news.iter().for_each(|id| sync.changed_there(Some(id)));
            }
        });
    }
}

fn walk(look: &str, language: Language) {
    let Some(mut at) = Walk::begin("sync", look, language) else {
        return;
    };
    let my_files = at.my_files();
    let (mine, home) = (at.folder().join(&my_files), at.home.clone());
    let campaign = at.cloud.folder(MINE, "Spring campaign");
    let pictures = at.cloud.folder(&campaign, "Pictures");
    for number in 1..=4 {
        at.cloud.file(
            &pictures,
            &format!("Booth {number}.jpg"),
            &vec![number; 700_000],
        );
    }
    let brief = at.cloud.file(&campaign, "Brief.md", b"The first brief");
    let contracts = at.cloud.folder(MINE, "Contracts");
    let signed = at.cloud.file(&contracts, "Signed.pdf", b"Signed");
    at.cloud
        .change(&signed, |item| item.kept_there = Some(Kept::Protected));
    at.cloud.folder(MINE, "Archive");
    let shared = at.cloud.folder("elsewhere", "Brand assets");
    at.cloud.file(&shared, "Logo.svg", b"<svg/>");

    // Setting it up, from Drive's settings and in its own place.
    at.tour.wait("preferences");
    at.tour.click("preferences");
    at.tour.wait("set-up");
    at.tour.pass(Duration::from_millis(400));
    at.tour.shot("settings-off");
    at.tour.click("set-up");
    at.tour.wait_gone("done");
    at.tour.wait("keep Brand assets");
    at.tour.click("fold Spring campaign");
    at.tour.shot("begin");
    let taken = home.join("Dropbox");
    fs::create_dir_all(&taken).unwrap();
    at.picks(&taken);
    at.tour.click("place");
    at.tour.pass(Duration::from_millis(200));
    at.tour.click("begin");
    at.tour.wait("unfit");
    at.tour.shot("other-cloud");
    fs::create_dir_all(at.folder()).unwrap();
    fs::write(at.folder().join("Notes.txt"), "from before").unwrap();
    at.picks(&home.join("place"));
    at.tour.click("place");
    at.tour.pass(Duration::from_millis(200));
    at.tour.click("begin");
    at.tour.wait("unfit");
    at.tour.wait("first");
    at.tour.shot("not-empty");
    at.slow(true);
    at.tour.click("begin");
    at.tour.wait("state working");
    at.until("a file on its way", |at| {
        at.tour
            .names()
            .iter()
            .any(|name| name.starts_with("moving "))
    });
    at.tour.shot("working");
    at.slow(false);
    at.tour.wait("state even");
    assert_eq!(
        fs::read(mine.join("Spring campaign/Pictures/Booth 3.jpg")).unwrap(),
        vec![3; 700_000]
    );
    assert!(!mine.join("Contracts/Signed.pdf").exists());
    assert!(!at.folder().join("Brand assets").exists());
    at.tour.wait("line Notes.txt");
    at.tour.shot("even");

    // Both change the same file, and more that does not go.
    fs::write(mine.join("Spring campaign/Brief.md"), "Ada's brief").unwrap();
    at.cloud.save(&brief, b"Grace's brief");
    at.cloud.options.lock().unwrap().largest = Some(1_000_000);
    fs::write(mine.join("Film.mov"), vec![0; 1_500_000]).unwrap();
    at.hear();
    at.until("the copy in Drive", |at| {
        at.cloud
            .items()
            .values()
            .any(|item| item.name.starts_with("Brief ("))
    });
    assert_eq!(at.drive("Brief.md").unwrap(), "Grace's brief");
    assert_eq!(
        fs::read_to_string(mine.join("Spring campaign/Brief.md")).unwrap(),
        "Grace's brief"
    );
    at.until("what is too large", |at| {
        at.tour
            .names()
            .iter()
            .any(|name| name.ends_with("Film.mov"))
    });
    at.until("the two versions", |at| at.tour.first("mine ").is_some());
    at.tour.shot("conflict");
    fs::remove_file(mine.join("Film.mov")).unwrap();
    // Ada's version is the one after all, and Grace's is put by here.
    let of = at.tour.first("mine ").unwrap();
    at.tour.click(&of);
    at.until("Ada's version in Drive", |at| {
        at.drive("Brief.md").unwrap() == "Ada's brief"
    });
    at.tour.wait_gone(&of);
    at.tour.wait("state even");
    assert!(
        !at.cloud
            .items()
            .values()
            .any(|item| { item.name.starts_with("Brief (") && !item.trashed })
    );
    at.tour.shot("resolved");

    // Paused for an hour, without a connection, signed out.
    at.tour.click("pause");
    at.tour.wait("pause hour");
    at.tour.pass(Duration::from_millis(200));
    at.tour.shot("pause");
    at.tour.click("pause hour");
    at.tour.wait("state paused");
    at.tour.shot("paused");
    at.tour.click("resume");
    at.tour.wait("state even");
    at.cloud.options.lock().unwrap().offline = true;
    fs::write(
        mine.join("On the train.txt"),
        "written without a connection",
    )
    .unwrap();
    at.tour.wait("state offline");
    at.tour.shot("offline");
    at.cloud.options.lock().unwrap().offline = false;
    at.cloud.options.lock().unwrap().signed_out = true;
    at.tour.click("menu");
    at.tour.wait("look-again");
    at.tour.shot("menu");
    at.tour.click("look-again");
    at.tour.wait("state signed-out");
    at.tour.shot("signed-out");
    at.cloud.options.lock().unwrap().signed_out = false;
    at.tour.click("menu");
    at.tour.wait("look-again");
    at.tour.click("look-again");
    at.until("what was written on the train", |at| {
        at.drive("On the train.txt").is_some()
    });

    // Another folder is kept, and one no longer.
    at.tour.wait("state even");
    at.tour.click("choose");
    at.tour.wait("keep Brand assets");
    // The dialog has to come to rest first.
    at.tour.pass(Duration::from_millis(400));
    at.tour.click("keep Brand assets");
    at.tour.pass(Duration::from_millis(100));
    at.tour.shot("choose");
    at.tour.click("confirm");
    let logo = at.folder().join("Brand assets/Logo.svg");
    at.until("the shared folder", |_| logo.exists());
    at.tour.wait("kept Brand assets");
    at.tour.click("choose");
    at.tour.wait("keep Brand assets");
    // The dialog has to come to rest first.
    at.tour.pass(Duration::from_millis(400));
    at.tour.click("keep Brand assets");
    at.tour.wait("leaves");
    at.tour.shot("leave");
    at.tour.click("confirm");
    at.until("its end", |_| !logo.exists());
    assert_eq!(at.drive("Logo.svg").unwrap(), "<svg/>");
    at.tour.wait("state even");

    // Not all of a folder: the pictures stay in Drive alone, until they are wanted again.
    let booth = mine.join("Spring campaign/Pictures/Booth 1.jpg");
    assert!(booth.exists());
    at.tour.click("choose");
    at.tour.wait("fold Spring campaign");
    at.tour.pass(Duration::from_millis(400));
    at.tour.click("fold Spring campaign");
    at.tour.wait("keep Pictures");
    at.tour.click("keep Pictures");
    at.tour.wait("leaves");
    at.tour.shot("without");
    at.tour.click("confirm");
    at.until("the pictures' end here", |_| !booth.exists());
    assert!(mine.join("Spring campaign/Brief.md").exists());
    at.tour.wait("state even");
    at.tour.click(&format!("kept {my_files}"));
    at.tour.wait("kept Spring campaign");
    at.tour.click("kept Spring campaign");
    at.tour.wait("kept Brief.md");
    assert!(!at.tour.sees("kept Pictures"));
    at.tour.click("up");
    at.tour.wait("kept Contracts");
    at.tour.click("up");
    at.tour.wait("choose");
    at.tour.click("choose");
    at.tour.wait("fold Spring campaign");
    at.tour.pass(Duration::from_millis(400));
    at.tour.click("fold Spring campaign");
    at.tour.wait("keep Pictures");
    at.tour.click("keep Pictures");
    at.tour.click("confirm");
    at.until("the pictures again", |_| booth.exists());
    at.tour.wait("state even");

    // How fast, and what stays out by its name.
    at.settings();
    at.tour.click("limit-up");
    at.tour.wait("limit-up 1048576");
    at.tour.pass(Duration::from_millis(200));
    at.tour.click("limit-up 1048576");
    at.tour.pass(Duration::from_millis(200));
    at.tour.bring("ignored");
    at.tour.click("ignored");
    at.tour.wait("confirm");
    at.tour.pass(Duration::from_millis(400));
    at.tour.shot("ignored-empty");
    at.tour.click("ignored-names");
    at.tour.write("*.log");
    at.tour.keys("enter");
    at.tour.write("node_modules");
    at.tour.shot("ignored");
    at.tour.click("confirm");
    at.tour.wait_gone("confirm");
    fs::write(mine.join("build.log"), "nobody's business").unwrap();
    fs::write(mine.join("Agenda.txt"), "the next meeting").unwrap();
    at.until("the agenda", |at| at.drive("Agenda.txt").is_some());
    assert!(at.drive("build.log").is_none());
    at.tour.shot("settings");
    // As narrow as the window gets.
    at.tour.resize(1000., 700.);
    at.tour.shot("settings-narrow");
    at.done();
    at.tour.click("part activity");
    at.tour.bring(&format!("line {my_files}/build.log"));
    at.tour.shot("activity-narrow");
}

/// Files that are here only once they were opened: where their bytes are, and what can be done about it.
fn space(look: &str, language: Language) {
    let Some(mut at) = Walk::begin("sync-space", look, language) else {
        return;
    };
    let my_files = at.my_files();
    let mine = at.folder().join(&my_files);
    let campaign = at.cloud.folder(MINE, "Spring campaign");
    let pictures = at.cloud.folder(&campaign, "Pictures");
    for number in 1..=4 {
        let name = format!("Booth {number}.jpg");
        at.cloud.file(&pictures, &name, &vec![number; 700_000]);
    }
    let brief = "What the spring campaign is about, and for whom. ".repeat(80);
    at.cloud.file(&campaign, "Brief.md", brief.as_bytes());
    let offer = at
        .cloud
        .file(&campaign, "Offer for the hall.pdf", &vec![7; 1_840_000]);
    at.cloud
        .add(&campaign, "Budget", Sort::Document("sheet".into()));
    let signed = at.cloud.file(&campaign, "Signed contract.pdf", b"Signed");
    at.cloud
        .change(&signed, |item| item.kept_there = Some(Kept::Protected));
    let minutes = at.cloud.folder(MINE, "Minutes");
    at.cloud.file(&minutes, "Kick-off.docx", &vec![3; 48_000]);
    at.cloud.folder(MINE, "Archive");
    let brand = at.cloud.folder("elsewhere", "Brand assets");
    at.cloud.file(&brand, "Logo.svg", &vec![1; 12_000]);
    at.cloud.file(&brand, "Guidelines.pdf", &vec![2; 5_200_000]);

    // One choice, and what suits this computer is chosen already.
    at.opens();
    at.tour.wait("keep Brand assets");
    at.tour.click("keep Brand assets");
    at.tour.shot("kept");
    at.tour.click("choice fetched");
    at.tour.shot("fetched");
    at.tour.click("begin");
    at.tour.wait("state even");
    let booth = |number: usize| mine.join(format!("Spring campaign/Pictures/Booth {number}.jpg"));
    let stands = |number: usize| booth(number).with_extension("jpg.indrive");
    assert!(stands(1).exists() && !booth(1).exists());
    at.tour.wait("away Brand assets");
    at.tour.shot("files");
    at.tour.click("part activity");
    assert!(!at.tour.sees("happened"));
    at.tour.shot("activity-empty");
    at.tour.click("part files");

    // Into a folder, whose files say each where they are.
    at.tour.click(&format!("kept {my_files}"));
    at.tour.wait("away Spring campaign");
    at.tour.shot("mine");
    at.tour.click("kept Spring campaign");
    at.tour.wait("away Signed contract.pdf");
    at.tour.hover("away Signed contract.pdf");
    at.tour.pass(Duration::from_millis(900));
    at.tour.shot("inside");
    at.tour.click("kept Pictures");
    at.tour.wait("away Booth 1.jpg");
    at.menu("menu Booth 1.jpg", "fetch");
    at.tour.shot("menu-away");
    at.slow(true);
    at.tour.click("fetch");
    at.tour.wait("going Booth 1.jpg");
    at.until("the picture on its way", |at| {
        at.tour.first("moving ").is_some()
    });
    at.tour.shot("comes");
    at.slow(false);
    at.until("the picture", |_| booth(1).exists() && !stands(1).exists());
    at.tour.wait("here Booth 1.jpg");

    // One is always here, and one gives its space back.
    at.menu("menu Booth 2.jpg", "always here");
    at.tour.click("always here");
    at.until("the second picture", |_| booth(2).exists());
    at.tour.wait("always Booth 2.jpg");
    at.tour.wait("state even");
    at.menu("menu Booth 2.jpg", "free up");
    at.tour.shot("menu-here");
    at.tour.keys("escape");
    at.tour.wait_gone("free up");
    at.menu("menu Booth 1.jpg", "free up");
    at.tour.click("free up");
    at.until("the space", |_| stands(1).exists() && !booth(1).exists());
    at.tour.wait("away Booth 1.jpg");
    assert_eq!(at.drive("Booth 1.jpg").unwrap().len(), 700_000);
    at.tour.shot("pictures");
    at.tour.click(&format!("step {my_files}"));
    at.tour.wait("menu Minutes");
    at.menu("menu Minutes", "always here");
    at.tour.click("always here");
    at.tour.wait("always Minutes");
    at.tour.click("up");
    at.tour.wait("own");
    at.tour.click("own");
    at.tour.wait("own Minutes");
    at.tour.shot("own");

    // With the keyboard alone, from the tabs over the list.
    at.tour.click("part files");
    at.tour.keys("tab tab tab");
    at.tour.shot("keyboard");
    at.tour.keys("enter");
    at.tour.wait("kept Minutes");
    at.tour.click("up");

    // While it is paused nothing comes, and that can be ended where it is said.
    at.menu("pause", "pause open");
    at.tour.click("pause open");
    at.tour.wait("state paused");
    at.tour.click("kept Brand assets");
    at.tour.wait("menu Logo.svg");
    at.menu("menu Logo.svg", "fetch");
    at.tour.click("fetch");
    at.tour.shot("paused");
    at.tour.click("resume");
    let logo = at.folder().join("Brand assets/Logo.svg");
    at.until("the logo after the pause", |_| logo.exists());
    at.tour.wait("state even");

    // The small file that stands for one was opened in the system: the file comes, and is said to where it takes long.
    at.slow(true);
    at.tour
        .update(|window, cx| computer::open_file(&offer, window, cx));
    at.until("the offer on its way", |at| {
        at.tour.first("moving ").is_some()
    });
    at.tour.pass(Duration::from_millis(900));
    at.tour.shot("opens");
    at.slow(false);
    let offer = mine.join("Spring campaign/Offer for the hall.pdf");
    at.until("the offer", |_| offer.exists());
    at.tour.wait("state even");

    // Links that a program removes without the bin are no wish to remove the files from Drive.
    let is_there = |at: &Walk, number: usize| at.drive(&format!("Booth {number}.jpg")).is_some();
    fs::remove_file(stands(3)).unwrap();
    fs::remove_file(stands(4)).unwrap();
    at.tour.wait("bin there");
    at.until("the links again", |_| {
        stands(3).exists() && stands(4).exists()
    });
    at.tour.shot("taken-out");
    at.tour.click("keep there");
    at.tour.wait_gone("bin there");
    fs::remove_file(stands(4)).unwrap();
    at.tour.wait("bin there");
    at.tour.shot("one-taken-out");
    at.tour.click("bin there");
    at.until("Drive's trash", |at| {
        !is_there(at, 4) && !stands(4).exists()
    });
    at.tour.wait("state even");
    assert!(is_there(&at, 3) && stands(3).exists());

    // Files from computers nearby are off until the person wants them.
    at.tour.click("part activity");
    at.tour.wait("happened");
    at.tour.shot("activity");
    at.settings();
    at.tour.wait("nearby");
    at.tour.shot("nearby-off");
    at.tour.click("nearby");
    at.tour.pass(Duration::from_millis(400));
    at.tour.shot("nearby-on");
    at.tour.click("nearby");
    at.tour.pass(Duration::from_millis(200));
    at.done();
}

/// What the engine asks before it goes on.
fn answers(look: &str, language: Language) {
    let Some(mut at) = Walk::begin("sync-answers", look, language) else {
        return;
    };
    let plans = at.cloud.folder(MINE, "Plans");
    for number in 1..=14 {
        at.cloud.file(
            &plans,
            &format!("Plan {number}.txt"),
            format!("plan {number}").as_bytes(),
        );
    }
    at.opens();
    at.tour.wait("begin");
    at.tour.wait("keep Plans");
    // This organization wants no files from computers nearby, so nobody is asked about them.
    at.cloud.judge.rules.lock().unwrap().allowed = false;
    at.tour.click("begin");
    at.tour.wait("state even");
    at.settings();
    at.tour.wait_gone("nearby");
    at.tour.shot("nearby-not-allowed");
    at.done();
    let mine = fs::read_dir(at.folder())
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path());
    let mine = mine
        .into_iter()
        .find(|path| path.join("Plans").exists())
        .unwrap();
    let plans = mine.join("Plans");
    let count = move || fs::read_dir(&plans).map_or(0, Iterator::count);
    assert_eq!(count(), 14);

    fs::remove_dir_all(mine.join("Plans")).unwrap();
    at.tour.wait("question");
    assert!(at.drive("Plan 3.txt").is_some());
    // The question stands for how things are, and the folder's menu is in it.
    assert!(at.tour.sees("menu") && !at.tour.sees("open-folder"));
    at.tour.shot("many-gone");
    at.tour.click("back");
    at.until("the files", |_| count() == 14);
    at.tour.wait("state even");
    fs::remove_dir_all(mine.join("Plans")).unwrap();
    at.tour.wait("question");
    at.tour.click("go");
    at.until("Drive's trash", |at| at.drive("Plan 3.txt").is_none());
    at.tour.wait("state even");
    at.tour.shot("trashed");

    #[cfg(unix)]
    {
        // Moved to another place, with a link where it was.
        let brand = mine.join("Brand assets");
        fs::create_dir(&brand).unwrap();
        for name in ["Logo.svg", "Colors.txt", "Fonts.txt"] {
            fs::write(brand.join(name), name).unwrap();
        }
        at.until("the new folder", |at| at.drive("Fonts.txt").is_some());
        at.tour.wait("state even");
        let away = at.home.join("Brand assets");
        fs::rename(&brand, &away).unwrap();
        std::os::unix::fs::symlink(&away, &brand).unwrap();
        at.tour.wait("question");
        at.tour.shot("link");
        fs::remove_file(&brand).unwrap();
        fs::rename(&away, &brand).unwrap();
        at.tour.wait_gone("question");
        at.tour.wait("state even");
        assert!(at.drive("Logo.svg").is_some());
    }

    let moved = at.home.join("Elsewhere");
    fs::rename(at.folder(), &moved).unwrap();
    at.tour.wait("question");
    at.tour.shot("folder-gone");
    at.picks(&moved);
    at.tour.click("where");
    at.tour.wait("state even");
    fs::write(
        moved.join(mine.file_name().unwrap()).join("New.txt"),
        "after the move",
    )
    .unwrap();
    at.until("the new file", |at| at.drive("New.txt").is_some());

    // A fault of the client's own, at the next thing the engine asks Drive.
    at.tour.wait("state even");
    *at.cloud.fuse.meanwhile.lock().unwrap() = Some(Box::new(|step| {
        panic!("the fault in {step} that the tour wants")
    }));
    at.cloud.file(MINE, "Later.txt", b"later");
    at.hear();
    at.tour.wait("state broken");
    at.tour.shot("broken");
    at.tour.click("again");
    at.until("the file after the fault", |_| {
        moved
            .join(mine.file_name().unwrap())
            .join("Later.txt")
            .exists()
    });

    at.tour.wait("state even");
    at.tour.click("menu");
    at.tour.wait("stop");
    at.tour.click("stop");
    at.tour.wait("confirm");
    at.tour.shot("stop");
    at.tour.click("confirm");
    at.tour.wait("begin");
    assert!(
        moved
            .join(mine.file_name().unwrap())
            .join("New.txt")
            .exists()
    );
    assert!(!moved.join(".open-workspace").exists());
}

const LIGHT: &str = "clear:light";
const DARK: &str = "slack.emerald:dark";

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_english() {
    walk(LIGHT, Language::English);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_chinese() {
    walk(DARK, Language::Chinese);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn space_in_english() {
    space(LIGHT, Language::English);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn space_in_chinese() {
    space(DARK, Language::Chinese);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn answers_in_english() {
    answers(LIGHT, Language::English);
}
#[test]
#[ignore = "needs a workspace that runs"]
fn answers_in_chinese() {
    answers(DARK, Language::Chinese);
}
