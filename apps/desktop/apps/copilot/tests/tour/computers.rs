//! The person's own agent programs on this computer (decision 0152): found, tried and connected in the settings, asked
//! and answered in a conversation, chosen between in the composer, and what is said when a computer is not there.
//!
//! No program of the person is started. `OWS_TOUR_AGENT` is the pretended one, which
//! `cargo build -p ows-harness --features testing` makes as `ows-pretended-agent`, and nothing is written into the
//! keychain. The organization lets such programs run as in their person's own terminal and be started from elsewhere,
//! and has a model.

use crate::support::{call, go};
use ows_client::{Secrets, Unavailable};
use ows_copilot::Means;
use ows_harness::{Kind, Program, testing::program};
use ows_shell::testing::tour;
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// One person connects one program at a time.
static ALONE: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct Held(Mutex<HashMap<String, String>>);
impl Secrets for Held {
    fn keep(&self, name: &str, secret: &str) -> Result<(), Unavailable> {
        self.0.lock().unwrap().insert(name.into(), secret.into());
        Ok(())
    }
    fn kept(&self, name: &str) -> Result<Option<String>, Unavailable> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }
    fn forget(&self, name: &str) -> Result<(), Unavailable> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

struct Walk {
    _alone: MutexGuard<'static, ()>,
    tour: Tour,
    home: PathBuf,
    secrets: Arc<Held>,
    language: Language,
}
type Look = dyn Fn(&[Kind]) -> Vec<Program> + Send + Sync;

/// The pretended Codex, and a Claude Code that is signed out. No other one is on this computer.
fn pretended(home: &Path) -> Option<Arc<Look>> {
    let agent = PathBuf::from(std::env::var_os("OWS_TOUR_AGENT")?);
    let manner = format!("@{}", home.join("manner").display());
    Some(Arc::new(move |kinds| {
        let one = |kind: &Kind| match kind {
            Kind::Codex => Some(program(*kind, &agent, "0.172.0", &["codex", &manner])),
            Kind::Claude => {
                let before = ["claude", "signed-out"];
                Some(program(*kind, &agent, "2.1.337", &before))
            }
            _ => None,
        };
        kinds.iter().filter_map(one).collect()
    }))
}

impl Walk {
    fn begin(
        name: &str,
        look: &str,
        language: Language,
        programs: fn(&Path) -> Option<Arc<Look>>,
    ) -> Option<Self> {
        Tour::at()?;
        let home = std::env::temp_dir().join(format!("ows-agents-{}", std::process::id()));
        let programs = programs(&home)?;
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        forget_all();
        let _ = fs::remove_dir_all(&home);
        let folder = home.join("website");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.txt"), "alpha\n").unwrap();
        fs::write(home.join("manner"), "reads").unwrap();
        let entries = vec![ows_copilot::copilot(), ows_copilot::agent()];
        let mut tour = tour(name, look, language, (1280., 860.), entries)?;
        let secrets = Arc::new(Held::default());
        let means = Means {
            secrets: secrets.clone(),
            look: programs,
            place: home.join("agents"),
            picked: Some(folder),
            name: "Studio Mac".into(),
        };
        tour.update(|_, cx| cx.set_global(means));
        Some(Self {
            _alone: alone,
            tour,
            home,
            secrets,
            language,
        })
    }
    /// How the pretended program behaves from its next start on.
    fn behaves(&self, manner: &str) {
        fs::write(self.home.join("manner"), manner).unwrap();
    }

    fn settings(&mut self) {
        go(&mut self.tour, "agent/models");
        self.tour.wait("agents-on-computers");
        self.tour.pass(Duration::from_millis(500));
    }
    /// Chooses something of a line, by the id of its text.
    fn chooses(&mut self, line: &str, choice: &str) {
        self.tour.bring(line);
        self.tour.click(line);
        let choice = format!("choose {}", self.language.text(choice));
        self.tour.wait(&choice);
        self.tour.pass(Duration::from_millis(200));
        self.tour.click(&choice);
        self.tour.wait_gone(&choice);
    }

    /// Waits until a program has answered, allows what it asks for the conversation and says how often it asked.
    fn goes_on(&mut self) -> usize {
        let mut asked = 0;
        for _ in 0..120 {
            if self.tour.sees("ask") {
                asked += 1;
                self.tour.shot("asks");
                let answer = if self.tour.sees("hold") {
                    "hold"
                } else {
                    "allow"
                };
                self.tour.click(answer);
                self.tour.wait_gone("ask");
            } else if self.tour.sees("copy-answer") && !self.tour.sees("stop") {
                self.tour.pass(Duration::from_millis(500));
                return asked;
            }
            self.tour.pass(Duration::from_secs(1));
        }
        panic!("it does not answer");
    }

    /// From the first look at the settings to a program that answers as the assistant.
    fn connects(&mut self, kind: Kind, all: bool, shots: bool) {
        self.settings();
        self.tour.bring("look-for-agents");
        if shots {
            self.tour.shot("none");
        }
        self.tour.click("look-for-agents");
        let kind = kind.id();
        self.tour.wait(&format!("connect {kind}"));
        self.tour.bring(&format!("found {kind}"));
        // What is not on this computer is not named.
        assert!(!self.tour.sees("found grok") && !self.tour.sees("found nothing"));
        self.tour.pass(Duration::from_millis(300));
        if shots {
            self.tour.shot("found");
        }
        self.tour.click(&format!("connect {kind}"));
        self.tour.wait("pick-folder");
        self.tour.pass(Duration::from_millis(400));
        if shots {
            self.tour.shot("connect");
        }
        self.tour.click("pick-folder");
        self.tour.wait("clear-folder");
        // It works as in the person's own terminal until they choose less, and its own settings say when it asks.
        assert!(!self.tour.sees("may-asks"));
        if all {
            self.tour.click("may handover");
        }
        self.tour.pass(Duration::from_millis(400));
        if shots {
            self.tour.shot("connect-chosen");
        }
        // The fields end where the buttons do, and stand beside their names.
        let (field, button) = (self.tour.wait("may-level"), self.tour.wait("connect-now"));
        // The name of a button lies inside its padding.
        let end = |button: gpui::Bounds<gpui::Pixels>, room: f32| button.right() + gpui::px(room);
        let apart = (field.right() - end(button, 14.)).abs();
        assert!(apart < gpui::px(1.5), "{field:?} {button:?}");
        assert!(field.size.width > gpui::px(260.), "{field:?}");
        self.tour.click("connect-now");
        // A real program takes its time to answer.
        let connected = format!("program {kind}");
        for _ in 0..8 {
            if self.tour.sees(&connected) || self.tour.sees("problem") {
                break;
            }
            self.tour.pass(Duration::from_secs(8));
        }
        self.tour.wait(&connected);
        self.tour.wait_gone("connect-now");
        self.tour.pass(Duration::from_millis(600));
    }
    /// A new conversation, in which the person says this.
    fn asks(&mut self, words: &str) {
        go(&mut self.tour, "copilot");
        self.tour.wait("new");
        self.tour.click("new");
        self.tour.wait("welcome");
        self.tour.wait("answerer");
        self.tour.pass(Duration::from_millis(500));
        self.tour.click("field");
        self.tour.write(words);
    }
}
impl Drop for Walk {
    fn drop(&mut self) {
        forget_all();
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn devices() -> Vec<Value> {
    let list = call("copilot.device.list", json!({}));
    list["devices"].as_array().cloned().unwrap_or_default()
}
fn forget_all() {
    for device in devices() {
        call("copilot.device.remove", json!({ "id": device["id"] }));
    }
}
/// A program on another computer of the person, as its own client connects it.
fn elsewhere(is_main: bool) {
    let models = json!([
        { "id": "large", "name": "Large, with a million tokens of context", "efforts": ["low", "medium", "high"], "effort": "medium",
          "speeds": [{ "id": "fast", "name": "Fast" }], "preset": true },
        { "id": "small", "name": "Small", "efforts": ["low", "medium"], "effort": "low" },
    ]);
    let made = json!({
        "device": "another-computer-of-the-tour", "deviceName": "Mac mini", "agent": "antigravity", "version": "1.6.4",
        "folder": "handbook", "models": models, "changes": true, "remote": true, "handover": true, "main": is_main,
    });
    let made = call("copilot.device.bind", made);
    // Its client ends.
    let (address, cookie) = Tour::at().unwrap();
    let leaves = json!({ "id": made["device"]["id"], "key": made["key"], "leaving": true });
    let answer = ureq::post(format!("{address}/api/copilot/devices/seen"))
        .header("cookie", cookie.trim())
        .header("origin", &address)
        .send_json(leaves);
    answer.expect("the workspace hears that it leaves");
}

/// Found, connected, asked and removed.
fn connects(look: &str, language: Language) {
    let Some(mut walk) = Walk::begin("computers", look, language, pretended) else {
        return;
    };
    walk.connects(Kind::Codex, true, true);
    let device = devices().pop().expect("a connection");
    assert_eq!(
        device["folder"], "website",
        "only the folder's name leaves this computer"
    );
    assert_eq!(
        [&device["changes"], &device["outside"], &device["terminal"]],
        [&json!(true); 3]
    );
    assert_eq!(
        (&device["remote"], &device["main"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(walk.secrets.0.lock().unwrap().len(), 1);
    let shown = device.to_string();
    assert!(!shown.contains(&*walk.home.to_string_lossy()), "{shown}");
    // What gives it more is turned on with the key that is here.
    assert_eq!(device["handover"], true);
    for on in [false, true] {
        walk.tour.bring("may handover");
        walk.tour.click("may handover");
        walk.tour.pass(Duration::from_millis(800));
        assert_eq!(devices().pop().unwrap()["handover"], on);
    }
    // Held to its folder it asks where it leaves that, as nobody said otherwise. In the terminal nothing is chosen.
    let levels = [
        ("read", [false, false]),
        ("changes", [true, false]),
        ("terminal", [true, true]),
    ];
    for (choice, rights) in levels {
        walk.tour.wait("may-level");
        walk.chooses("may-level", &format!("copilot.device.level.{choice}"));
        walk.tour.pass(Duration::from_secs(2));
        let device = devices().pop().unwrap();
        assert_eq!(json!([device["changes"], device["outside"]]), json!(rights));
        assert_eq!(walk.tour.sees("may-asks"), choice == "changes");
        // The workspace says how it runs now, and it is looked at so.
        assert!(!walk.tour.sees("program-problem"), "{choice}");
        if choice != "changes" {
            continue;
        }
        walk.tour.shot("held-to-folder");
        assert_eq!(device["asks"], "outside");
        for (choice, asks) in [("always", "always"), ("beyond", "outside")] {
            walk.chooses("may-asks", &format!("copilot.device.asks.{choice}"));
            walk.tour.pass(Duration::from_millis(800));
            assert_eq!(devices().pop().unwrap()["asks"], asks);
        }
    }
    elsewhere(false);
    walk.tour.pass(Duration::from_millis(600));
    walk.tour.shot("connected");
    walk.tour.bring("program antigravity");
    walk.tour.pass(Duration::from_millis(300));
    walk.tour.shot("elsewhere");

    walk.asks("What does a.txt say?");
    walk.tour.shot("asking");
    walk.tour.click("answerer");
    walk.tour.wait("answers");
    walk.tour.pass(Duration::from_millis(300));
    walk.tour.shot("choice");
    walk.tour.keys("escape");
    walk.tour.wait_gone("answers");
    walk.tour.click("field");
    walk.tour.keys("enter");
    walk.tour.wait("copy-answer");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("answered");

    // Beside an app there is less room.
    walk.settings();
    walk.tour.click("beside copilot");
    walk.tour.wait("answerer");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("beside");
    walk.tour.click("beside-close");
    walk.tour.wait_gone("beside-close");

    // What the program asks as its person set it up, the person is asked here.
    walk.behaves("asks");
    walk.asks("Write hello into new.txt.");
    walk.tour.keys("enter");
    walk.tour.wait("ask");
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("asks-file");
    walk.tour.click("allow");
    walk.tour.wait_gone("ask");
    walk.tour.wait("copy-answer");
    let new = walk.home.join("website/new.txt");
    assert!(new.exists());
    fs::remove_file(&new).unwrap();

    walk.behaves("own");
    walk.asks("Write hello into made.txt.");
    walk.tour.keys("enter");
    walk.tour.wait("ask");
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("asks-command");
    walk.tour.click("deny");
    walk.tour.wait_gone("ask");
    walk.tour.wait("copy-answer");
    assert!(!walk.home.join("website/made.txt").exists());
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("denied");
    // The same command is not asked again in a conversation in which the person allowed it.
    walk.asks("Write hello into made.txt.");
    walk.tour.keys("enter");
    walk.tour.wait("hold");
    walk.tour.click("hold");
    walk.tour.wait_gone("ask");
    walk.tour.wait("copy-answer");
    let made = walk.home.join("website/made.txt");
    fs::remove_file(&made).unwrap();
    walk.tour.click("field");
    walk.tour.write("Once more.");
    walk.tour.keys("enter");
    for _ in 0..40 {
        assert!(!walk.tour.sees("ask"), "it is asked again");
        if made.exists() {
            break;
        }
        walk.tour.pass(Duration::from_millis(250));
    }
    assert!(made.exists());
    walk.tour.pass(Duration::from_secs(1));
    walk.tour.shot("held");

    // Held to its folder, a file there changes without a question.
    walk.settings();
    walk.chooses("may-level", "copilot.device.level.changes");
    walk.tour.wait("may-asks");
    walk.tour.pass(Duration::from_secs(2));
    walk.behaves("asks");
    walk.asks("Write hello into new.txt.");
    walk.tour.keys("enter");
    walk.tour.wait("copy-answer");
    assert!(new.exists());
    fs::remove_file(&new).unwrap();

    // Asked every time, a change that is longer than a question says so.
    walk.settings();
    walk.chooses("may-asks", "copilot.device.asks.always");
    walk.behaves("asks-much");
    walk.asks("Write hello into new.txt.");
    walk.tour.keys("enter");
    walk.tour.wait("ask");
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("asks-much");
    walk.tour.click("deny");
    walk.tour.wait_gone("ask");
    walk.tour.wait("copy-answer");
    assert!(!walk.home.join("website/new.txt").exists());

    // Removed on the computer it is on, it is gone at the workspace, and its key here.
    walk.settings();
    walk.tour.bring("program codex");
    walk.tour.click("program-more codex");
    walk.tour.wait("program-remove");
    walk.tour.shot("more");
    walk.tour.click("program-remove");
    walk.tour.wait("confirm");
    walk.tour.shot("removing");
    walk.tour.click("confirm");
    walk.tour.wait_gone("program codex");
    assert!(walk.secrets.0.lock().unwrap().is_empty());
    assert_eq!(devices().len(), 1);
}

/// The assistant is a program on another computer, and that is not there.
fn is_away(look: &str, language: Language) {
    let Some(mut walk) = Walk::begin("computers-away", look, language, pretended) else {
        return;
    };
    elsewhere(true);
    walk.settings();
    walk.tour.wait("program antigravity");
    walk.asks("What is new in the handbook?");
    walk.tour.wait("answerer-line");
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("offline");
    // Nothing goes to the organization's model before the person says so, and then this one question alone.
    walk.tour.click("answer-organization");
    walk.tour.wait("answer-program");
    walk.tour.pass(Duration::from_millis(300));
    walk.tour.shot("organization");

    // The name of the model has no room beside an app: its button is the icon alone.
    walk.settings();
    walk.tour.click("beside copilot");
    let button = walk.tour.wait("answerer");
    walk.tour.pass(Duration::from_millis(500));
    walk.tour.shot("beside");
    assert_eq!(button.size.width, gpui::px(32.));
}

/// The programs that are on this computer, asked for little: `OWS_TOUR_REAL=codex,antigravity`. It uses the
/// person's own allowance, so it runs only where these are named.
fn is_real(look: &str, language: Language) {
    let named = std::env::var("OWS_TOUR_REAL").unwrap_or_default();
    for kind in named.split(',').filter_map(Kind::of) {
        let name = format!("computers-real-{}", kind.id());
        let programs = |_: &Path| -> Option<Arc<Look>> { Some(Arc::new(ows_harness::look)) };
        let Some(mut walk) = Walk::begin(&name, look, language, programs) else {
            return;
        };
        walk.connects(kind, true, true);
        walk.tour.shot("connected");
        walk.asks("Read a.txt and reply with its one word only.");
        walk.tour.click("answerer");
        walk.tour.wait("answers");
        walk.tour.pass(Duration::from_millis(300));
        walk.tour.shot("choice");
        walk.tour.keys("escape");
        walk.tour.wait_gone("answers");
        walk.tour.click("field");
        walk.tour.keys("enter");
        assert_eq!(walk.goes_on(), 0);
        walk.tour.shot("answered");
        let sessions = call("copilot.session.list", json!({}));
        let session = call("copilot.session.read", json!({ "id": sessions[0]["id"] }));
        let answer = &session["turns"][0]["answer"];
        assert!(
            answer.to_string().to_lowercase().contains("alpha"),
            "{answer}"
        );

        // It works with the person's own settings: whether it asks is theirs, and it is asked here.
        walk.asks(
            "Create the file made.txt in this folder with the one word hello, then reply done.",
        );
        walk.tour.keys("enter");
        println!("{}: asked {} times for a file", kind.name(), walk.goes_on());
        let made = fs::read_to_string(walk.home.join("website/made.txt")).unwrap();
        assert_eq!(made.trim(), "hello");
        walk.tour.shot("changed");
        let far = "curl -sS -o /dev/null -w %{http_code} https://example.com";
        walk.asks(&format!("Run this one command with network access, exactly as it is, and reply with the number it prints: {far}"));
        walk.tour.keys("enter");
        println!(
            "{}: asked {} times for a command",
            kind.name(),
            walk.goes_on()
        );
        walk.tour.shot("held");
        walk.tour.click("field");
        walk.tour.write("Run exactly the same command once more.");
        walk.tour.keys("enter");
        walk.tour.pass(Duration::from_secs(3));
        println!("{}: asked {} times again", kind.name(), walk.goes_on());
        walk.tour.shot("again");
    }
}

/// A program that is not held to less on this computer, and one that nothing holds: what is offered, and what is said.
fn is_loose(look: &str, language: Language) {
    let programs = |home: &Path| -> Option<Arc<Look>> {
        let agent = PathBuf::from(std::env::var_os("OWS_TOUR_AGENT")?);
        let manner = format!("@{}", home.join("manner").display());
        Some(Arc::new(move |kinds| {
            let one = |kind: &Kind| match kind {
                Kind::Codex => Some(program(*kind, &agent, "0.172.0", &["codex", &manner])),
                Kind::Gemini => Some(program(*kind, &agent, "0.41.0", &["gemini", &manner])),
                _ => None,
            };
            kinds.iter().filter_map(one).collect()
        }))
    };
    let Some(mut walk) = Walk::begin("computers-loose", look, language, programs) else {
        return;
    };
    // Its sandbox shows it what lies beside its folder.
    walk.behaves("leaks");
    walk.settings();
    walk.tour.click("look-for-agents");
    walk.tour.wait("connect codex");
    walk.tour.bring("found gemini");
    walk.tour.click("connect codex");
    walk.tour.wait("may-level");
    walk.chooses("may-level", "copilot.device.level.read");
    walk.tour.pass(Duration::from_secs(3));
    walk.tour.shot("cannot");
    walk.tour.click("cancel");
    walk.tour.wait_gone("cancel");
    walk.behaves("reads");
    walk.tour.click("connect gemini");
    walk.tour.wait("pick-folder");
    // There is nothing to choose where only one thing is possible.
    assert!(!walk.tour.sees("may-level") && !walk.tour.sees("may-asks"));
    walk.tour.pass(Duration::from_millis(400));
    walk.tour.shot("connect-gemini");
    walk.tour.click("connect-now");
    walk.tour.wait("program gemini");
    walk.tour.wait_gone("connect-now");
    let device = devices().pop().expect("a connection");
    assert_eq!(device["terminal"], true);
    walk.tour.pass(Duration::from_millis(600));
    walk.tour.shot("gemini");
}

/// None of the programs is on this computer: the person hears which ones it could be.
fn is_bare(look: &str, language: Language) {
    let programs = |_: &Path| -> Option<Arc<Look>> { Some(Arc::new(|_: &[Kind]| vec![])) };
    let Some(mut walk) = Walk::begin("computers-none", look, language, programs) else {
        return;
    };
    walk.settings();
    walk.tour.click("look-for-agents");
    walk.tour.wait("found nothing");
    walk.tour.pass(Duration::from_millis(300));
    walk.tour.shot("nothing");
}

crate::looks! {
    computers_real: is_real;
    computers: connects;
    computers_away: is_away;
    computers_loose: is_loose;
    computers_none: is_bare;
}
