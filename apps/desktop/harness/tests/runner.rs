//! The turns of this computer, with a pretended workspace on one side and a pretended program on the other.
//! `cargo test -p ows-harness --features testing`

#![cfg(feature = "testing")]

use ows_harness::{
    Kind, Limits, Program, Reason,
    runner::{Around, Bound, Kept, News, Pace, Runner, Why},
    testing::program,
    work::{
        Desk, Key, Numbered, Ruling, Said, Seen, SeenAnswer, Told, Trouble, Unheard, Work,
        WorkAnswer, WorkAsk,
    },
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// The workspace: it hands out turns, keeps what it is told, and answers what a test wants it to.
#[derive(Default)]
struct Workspace {
    state: Mutex<State>,
    changed: Condvar,
}
#[derive(Default)]
struct State {
    waiting: Vec<(String, String, Value)>,
    claimed: HashMap<String, Turn>,
    seen: Vec<Value>,
    /// Calls that do not arrive, and the answer to every other.
    lost: usize,
    refused: Option<Unheard>,
    versions: Vec<Ruling>,
    /// Whether the person's programs run as in their own terminal.
    terminal: bool,
    /// Whether the administrator does not let them be used.
    closed: bool,
}
#[derive(Default, Clone)]
struct Turn {
    said: Vec<Value>,
    numbers: Vec<u64>,
    told: Vec<Value>,
    over: bool,
}

impl Workspace {
    fn wait(&self, connection: &str, task: &str, work: Value) {
        let mut work = work;
        work["task"] = task.into();
        work["attempt"] = "a".into();
        let mut state = self.state.lock().unwrap();
        state.waiting.push((connection.into(), task.into(), work));
    }
    fn turn(&self, task: &str) -> Turn {
        let state = self.state.lock().unwrap();
        state.claimed.get(task).cloned().unwrap_or_default()
    }
    /// The turn, once it is over.
    fn ended(&self, task: &str) -> Turn {
        self.until(|state| {
            let turn = state.claimed.get(task)?;
            let last = turn.said.last()?;
            (last["type"] == "done").then(|| turn.clone())
        })
    }
    fn until<T>(&self, there: impl Fn(&State) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(20);
        let mut state = self.state.lock().unwrap();
        loop {
            if let Some(found) = there(&state) {
                return found;
            }
            assert!(Instant::now() < until, "{:?} {:?}", state.seen, {
                let turns = state.claimed.iter();
                turns.map(|(id, turn)| (id, &turn.said)).collect::<Vec<_>>()
            });
            state = self
                .changed
                .wait_timeout(state, Duration::from_millis(50))
                .unwrap()
                .0;
        }
    }
    fn tell(&self, task: &str, message: Value) {
        let mut state = self.state.lock().unwrap();
        state.claimed.get_mut(task).unwrap().told.push(message);
        self.changed.notify_all();
    }
    fn stop(&self, task: &str) {
        let mut state = self.state.lock().unwrap();
        state.claimed.get_mut(task).unwrap().over = true;
        self.changed.notify_all();
    }
}

struct Way(Arc<Workspace>);
impl Way {
    fn arrives(state: &mut State) -> Result<(), Unheard> {
        if state.lost > 0 {
            state.lost -= 1;
            return Err(Unheard::Offline);
        }
        state.refused.map_or(Ok(()), Err)
    }
}
impl Desk for Way {
    fn seen(&self, seen: &Seen) -> Result<SeenAnswer, Unheard> {
        assert_eq!(seen.key.say(), "quince");
        let mut state = self.0.state.lock().unwrap();
        Self::arrives(&mut state)?;
        let mut said = serde_json::to_value(seen).unwrap();
        said.as_object_mut().unwrap().remove("key");
        state.seen.push(said);
        self.0.changed.notify_all();
        let tasks = state.waiting.iter().filter(|(id, ..)| *id == seen.id);
        let tasks = tasks.map(|(_, task, _)| task.clone()).collect();
        Ok(SeenAnswer {
            tasks,
            versions: state.versions.clone(),
            terminal: state.terminal && !state.closed,
            refused: state.closed,
        })
    }
    fn work(&self, ask: &WorkAsk) -> Result<WorkAnswer, Unheard> {
        assert_eq!(ask.key.say(), "quince");
        let mut state = self.0.state.lock().unwrap();
        Self::arrives(&mut state)?;
        if ask.attempt.is_none() {
            let place = state
                .waiting
                .iter()
                .position(|(_, task, _)| *task == ask.task);
            let Some(place) = place else {
                return Ok(WorkAnswer {
                    over: true,
                    ..WorkAnswer::default()
                });
            };
            let (_, task, work) = state.waiting.remove(place);
            state.claimed.insert(task, Turn::default());
            let work: Work = serde_json::from_value(work).unwrap();
            return Ok(WorkAnswer {
                work: Some(work),
                ..WorkAnswer::default()
            });
        }
        let turn = state.claimed.get_mut(&ask.task).unwrap();
        for Numbered { seq, message } in &ask.said {
            if turn.numbers.last().is_none_or(|last| seq > last) && !turn.over {
                turn.numbers.push(*seq);
                turn.said.push(serde_json::to_value(message).unwrap());
                turn.over |= matches!(message, Said::Done { .. });
            }
        }
        self.0.changed.notify_all();
        let after = ask.after.unwrap_or_default() as usize;
        let until = Instant::now() + Duration::from_secs(ask.wait.unwrap_or_default().min(1));
        loop {
            let turn = &state.claimed[&ask.task];
            let now = Instant::now();
            if turn.over || turn.told.len() > after || now >= until {
                let told = turn.told.iter().enumerate().skip(after);
                let told = told.map(|(at, message)| Numbered {
                    seq: at as u64 + 1,
                    message: serde_json::from_value::<Told>(message.clone()).unwrap(),
                });
                let (told, over) = (told.collect::<Vec<_>>(), turn.over);
                return Ok(WorkAnswer {
                    work: None,
                    told,
                    over,
                });
            }
            state = self.0.changed.wait_timeout(state, until - now).unwrap().0;
        }
    }
}

struct Computer {
    workspace: Arc<Workspace>,
    runner: Runner,
    news: Arc<Mutex<Vec<News>>>,
    looks: Arc<AtomicUsize>,
    place: TempDir,
}

fn pretended(kind: Kind, manner: &str) -> Program {
    let version = match kind {
        Kind::Codex => "0.172.0",
        Kind::Claude => "2.1.337",
        Kind::Antigravity => "1.6.4",
        _ => "9000.1.0",
    };
    let path = Path::new(env!("CARGO_BIN_EXE_ows-pretended-agent"));
    program(kind, path, version, &[kind.id(), manner])
}

impl Computer {
    fn new(programs: Vec<Program>) -> Self {
        Self::at(Pace::default(), programs)
    }
    fn at(pace: Pace, programs: Vec<Program>) -> Self {
        let place = tempfile::tempdir().unwrap();
        fs::create_dir(place.path().join("plan")).unwrap();
        fs::write(place.path().join("plan/a.txt"), "alpha").unwrap();
        let (workspace, news) = (Arc::new(Workspace::default()), Arc::default());
        let looks = Arc::new(AtomicUsize::new(0));
        let (tell, counts): (Arc<Mutex<Vec<News>>>, _) = (Arc::clone(&news), looks.clone());
        let runner = Runner::new(Around {
            desk: Box::new(Way(workspace.clone())),
            place: place.path().join("agents"),
            look: Box::new(move |kinds| {
                counts.fetch_add(1, Ordering::SeqCst);
                let found = programs.iter().filter(|one| kinds.contains(&one.kind));
                found.cloned().collect()
            }),
            words: Box::new(|kind, why| format!("{}: {why:?}", kind.name())),
            tell: Box::new(move |said| tell.lock().unwrap().push(said)),
            limits: Limits {
                leaving: Duration::from_millis(400),
                ..Limits::default()
            },
            pace,
        });
        Self {
            workspace,
            runner,
            news,
            looks,
            place,
        }
    }
    /// One connection for each kind, in the person's folder.
    fn binds(&self, kinds: &[Kind]) {
        let bound = kinds.iter().map(|kind| Bound {
            kept: Kept {
                id: kind.id().into(),
                agent: kind.id().into(),
                folder: Some(self.place.path().join("plan")),
                ..Kept::default()
            },
            key: Key::new("quince".into()),
        });
        self.runner.set(bound.collect());
    }
    fn kept(&self, kind: Kind) -> Kept {
        let news = self.news.lock().unwrap();
        let last = news.iter().rev().find_map(|news| match news {
            News::Kept(kept) if kept.agent == kind.id() => Some(kept.clone()),
            _ => None,
        });
        last.unwrap()
    }
    /// Until the workspace heard how the program is.
    fn is_known(&self, kind: Kind) {
        self.workspace.until(|state| {
            let known = |seen: &&Value| seen["id"] == kind.id() && seen.get("problem").is_some();
            state.seen.iter().find(known).map(|_| ())
        });
    }
    /// Whether it may do so on this system: a program whose sandbox was not tried here is offered no commands.
    fn may(&self, kind: Kind, manner: &str) -> bool {
        self.is_known(kind);
        let checked = self.kept(kind).checked.unwrap();
        match manner {
            "commands" => checked.command,
            "outside" => checked.outside,
            _ => checked.change,
        }
    }
}

fn conversation(run: &str, previous: Option<&str>) -> Value {
    json!({
        "purpose": "conversation", "run": run, "session": "s", "previous": previous,
        "instructions": "Be brief.", "history": [{ "prompt": "What is it?", "answer": "A plan." }],
        "prompt": "Go on", "tools": [], "choice": {}, "changes": true,
    })
}
fn words(turn: &Turn) -> String {
    let words = turn.said.iter().filter_map(|said| said["delta"].as_str());
    words.collect()
}
fn kinds(turn: &Turn) -> Vec<&str> {
    let kinds = turn.said.iter().filter_map(|said| said["type"].as_str());
    kinds.collect()
}

#[test]
fn a_turn_is_claimed_and_its_answer_told_in_pieces() {
    for kind in Kind::ALL.into_iter().filter(|kind| kind.holds()) {
        let computer = Computer::new(vec![pretended(kind, "well")]);
        computer.binds(&[kind]);
        computer.is_known(kind);
        let mut work = conversation("r1", None);
        work["tools"] = json!([{
            "name": "notes.note", "description": "Notes", "input": { "type": "object" }, "readOnly": false,
        }]);
        computer.workspace.wait(kind.id(), "t1", work);
        computer.runner.asked(kind.id(), "t1");
        let call = computer.workspace.until(|state| {
            let said = &state.claimed.get("t1")?.said;
            said.iter().find(|said| said["type"] == "call").cloned()
        });
        assert_eq!(
            (&call["tool"], &call["input"]),
            (&json!("notes.note"), &json!({ "text": "hello" }))
        );
        let result =
            json!({ "type": "result", "id": call["id"], "text": "noted", "isError": false });
        computer.workspace.tell("t1", result);

        let turn = computer.workspace.ended("t1");
        assert_eq!(words(&turn), "I read a.txt. The workspace says: noted");
        // It comes in pieces of a tenth of a second, and not in the program's own small ones.
        let pieces = kinds(&turn).iter().filter(|kind| **kind == "text").count();
        assert!((1..=4).contains(&pieces), "{pieces}");
        assert_eq!(
            turn.numbers,
            (1..=turn.said.len() as u64).collect::<Vec<_>>()
        );
        assert_eq!(
            *turn.said.last().unwrap(),
            json!({ "type": "done", "state": "done" })
        );
        let step = turn
            .said
            .iter()
            .find(|said| said["type"] == "step")
            .unwrap();
        assert_eq!(
            (&step["kind"], &step["title"]),
            (&json!("read"), &json!("a.txt"))
        );
        let place = computer.place.path().to_str().unwrap();
        assert!(!format!("{:?}", turn.said).contains(place));

        // What the program is was told once, with its models.
        let state = computer.workspace.state.lock().unwrap();
        let told: Vec<_> = state
            .seen
            .iter()
            .filter(|seen| seen.get("models").is_some())
            .collect();
        assert_eq!(told.len(), 1);
        assert!(told[0]["version"].is_string() && told[0]["problem"].is_null());
    }
}

#[test]
fn a_conversation_goes_on_in_the_programs_own_thread() {
    let kind = Kind::Codex;
    let computer = Computer::new(vec![pretended(kind, "tells")]);
    computer.binds(&[kind]);
    computer.is_known(kind);
    let turn = |task: &str, work: Value| {
        computer.workspace.wait(kind.id(), task, work);
        computer.runner.asked(kind.id(), task);
        let turn = computer.workspace.ended(task);
        let said = turn
            .said
            .iter()
            .find(|said| said["type"] == "said")
            .unwrap();
        serde_json::from_str::<Value>(said["text"].as_str().unwrap()).unwrap()
    };
    let first = turn("t1", conversation("r1", None));
    assert!(first["prompt"].as_str().unwrap().contains("A plan."));
    assert!(first["held"]["threadId"].is_null());
    assert_eq!(first["held"]["approvalPolicy"], "on-request");
    assert_eq!(computer.kept(kind).threads[0].thread, "thread-1");

    let second = turn("t2", conversation("r2", Some("r1")));
    assert_eq!(second["held"]["threadId"], "thread-1");
    assert!(!second["prompt"].as_str().unwrap().contains("A plan."));

    // Another program or model answered in between, or the person took back that it may change files.
    let apart = turn("t3", conversation("r3", Some("other")));
    assert!(apart["held"]["threadId"].is_null());
    let mut reads = conversation("r4", Some("r3"));
    reads["changes"] = false.into();
    let reads = turn("t4", reads);
    assert!(reads["held"]["threadId"].is_null());
    assert_eq!(reads["held"]["approvalPolicy"], "never");
    // What it may ask for outside of the sandbox is settled at the beginning of a thread as well.
    let mut leaves = conversation("r4", Some("r4"));
    (leaves["changes"], leaves["outside"]) = (false.into(), true.into());
    let leaves = turn("t4b", leaves);
    assert!(leaves["held"]["threadId"].is_null());
    assert_eq!(
        leaves["held"]["dynamicTools"][0]["name"],
        "run_outside_sandbox"
    );
    // Work that is handed over is no conversation.
    let kept = computer.kept(kind).threads;
    let mut work = conversation("r5", Some("r4"));
    work["purpose"] = "handover".into();
    assert_eq!(turn("t5", work)["held"]["ephemeral"], true);
    assert_eq!(computer.kept(kind).threads, kept);
}

#[test]
fn a_thread_that_the_program_lost_begins_with_what_was_said() {
    let kind = Kind::Claude;
    let computer = Computer::new(vec![pretended(kind, "forgot")]);
    computer.binds(&[kind]);
    computer.is_known(kind);
    for (task, run, previous) in [("t1", "r1", None), ("t2", "r2", Some("r1"))] {
        computer
            .workspace
            .wait(kind.id(), task, conversation(run, previous));
        computer.runner.asked(kind.id(), task);
        let turn = computer.workspace.ended(task);
        assert!(format!("{:?}", turn.said).contains("A plan."));
        assert_eq!(turn.said.last().unwrap()["state"], "done");
    }
}

#[test]
fn a_question_is_answered_by_the_person_wherever_they_are() {
    for kind in Kind::ALL.into_iter().filter(|kind| kind.holds()) {
        for (manner, act, title, made, allow) in [
            (
                "outside",
                "command",
                "echo hello > made.txt",
                "made.txt",
                true,
            ),
            ("asks", "edit", "new.txt", "new.txt", true),
            ("asks", "edit", "new.txt", "new.txt", false),
            (
                "commands",
                "command",
                "echo hello > made.txt",
                "made.txt",
                true,
            ),
            (
                "commands",
                "command",
                "echo hello > made.txt",
                "made.txt",
                false,
            ),
        ] {
            let computer = Computer::new(vec![pretended(kind, manner)]);
            computer.binds(&[kind]);
            if !computer.may(kind, manner) {
                continue;
            }
            let outside = manner == "outside";
            let mut work = conversation("r1", None);
            work["outside"] = outside.into();
            computer.workspace.wait(kind.id(), "t", work);
            computer.runner.asked(kind.id(), "t");
            let ask = computer.workspace.until(|state| {
                let said = &state.claimed.get("t")?.said;
                said.iter().find(|said| said["type"] == "ask").cloned()
            });
            assert_eq!((&ask["kind"], &ask["title"]), (&json!(act), &json!(title)));
            // The workspace hears it only where it is so.
            assert_eq!(ask.get("outside"), outside.then_some(&json!(true)));
            let file = computer.place.path().join("plan").join(made);
            assert!(!file.exists());
            let answer = json!({ "type": "answer", "id": ask["id"], "allow": allow });
            computer.workspace.tell("t", answer);
            let turn = computer.workspace.ended("t");
            assert_eq!(file.exists(), allow);
            // The question and what came of it are one step.
            let step = turn
                .said
                .iter()
                .find(|said| said["type"] == "step")
                .unwrap();
            assert_eq!(step["id"], ask["id"]);
            assert_eq!(step["ended"], if allow { "done" } else { "failed" });
        }
    }
}

/// A permission may be taken back while the person looks at the question. The workspace says no then, and that stands
/// whatever comes after it.
#[test]
fn what_is_no_longer_allowed_is_not_done() {
    for kind in Kind::ALL.into_iter().filter(|kind| kind.holds()) {
        for (manner, made) in [
            ("asks", "new.txt"),
            ("commands", "made.txt"),
            ("outside", "made.txt"),
        ] {
            let computer = Computer::new(vec![pretended(kind, manner)]);
            computer.binds(&[kind]);
            if !computer.may(kind, manner) {
                continue;
            }
            let mut work = conversation("r1", None);
            work["outside"] = (manner == "outside").into();
            computer.workspace.wait(kind.id(), "t", work);
            computer.runner.asked(kind.id(), "t");
            let ask = computer.workspace.until(|state| {
                let said = &state.claimed.get("t")?.said;
                said.iter().find(|said| said["type"] == "ask").cloned()
            });
            for allow in [false, true] {
                let answer = json!({ "type": "answer", "id": ask["id"], "allow": allow });
                computer.workspace.tell("t", answer);
            }
            let turn = computer.workspace.ended("t");
            assert_eq!(turn.said.last().unwrap()["state"], "done");
            assert!(!computer.place.path().join("plan").join(made).exists());
            let ended = turn.said.iter().find(|said| said["type"] == "step");
            assert_eq!(ended.unwrap()["ended"], "failed");
        }
    }
}

/// Nobody says yes to a part and believes that it is all.
#[test]
fn a_question_says_how_much_of_it_is_missing() {
    for kind in Kind::ALL.into_iter().filter(|kind| kind.holds()) {
        let computer = Computer::new(vec![pretended(kind, "asks-much")]);
        computer.binds(&[kind]);
        computer.is_known(kind);
        computer
            .workspace
            .wait(kind.id(), "t", conversation("r1", None));
        computer.runner.asked(kind.id(), "t");
        let ask = computer.workspace.until(|state| {
            let said = &state.claimed.get("t")?.said;
            said.iter().find(|said| said["type"] == "ask").cloned()
        });
        let detail = ask["detail"].as_str().unwrap();
        assert!(detail.encode_utf16().count() <= 4_000);
        let (says, shown) = detail.split_once("\n\n").unwrap();
        let missing = says.strip_prefix(&format!("{}: Cut(", kind.name()));
        let missing = missing.and_then(|says| says.strip_suffix(')')).unwrap();
        // Codex names the file above its change.
        let mut whole = vec!["+hello"; 2_000].join("\n");
        if kind == Kind::Codex {
            whole = shown.split('+').next().unwrap().to_owned() + &whole;
        }
        let shown = shown.strip_suffix('\u{2026}').unwrap();
        assert!(whole.starts_with(shown));
        let missing: usize = missing.parse().unwrap();
        assert_eq!(missing + shown.chars().count(), whole.chars().count());
        let answer = json!({ "type": "answer", "id": ask["id"], "allow": false });
        computer.workspace.tell("t", answer);
        computer.workspace.ended("t");
    }
}

#[test]
fn what_others_wrote_reaches_the_program_beside_the_prompt() {
    let computer = Computer::new(vec![pretended(Kind::Codex, "tells")]);
    computer.binds(&[Kind::Codex]);
    computer.is_known(Kind::Codex);
    let mut work = conversation("r1", None);
    work["material"] = json!({ "said": "Rose has the plan" }).to_string().into();
    computer.workspace.wait(Kind::Codex.id(), "t", work);
    computer.runner.asked(Kind::Codex.id(), "t");
    let turn = computer.workspace.ended("t");
    let said = turn.said.iter().find(|said| said["type"] == "said");
    let about: Value = serde_json::from_str(said.unwrap()["text"].as_str().unwrap()).unwrap();
    let prompt = about["prompt"].as_str().unwrap();
    assert!(prompt.contains("<material>") && prompt.contains("Rose has the plan"));
    assert!(!about["held"].to_string().contains("Rose has"));
}

#[test]
fn a_turn_that_was_stopped_ends_the_program() {
    for kind in Kind::ALL.into_iter().filter(|kind| kind.holds()) {
        let computer = Computer::new(vec![pretended(kind, "deaf")]);
        computer.binds(&[kind]);
        computer.is_known(kind);
        for task in ["t1", "t2"] {
            computer
                .workspace
                .wait(kind.id(), task, conversation(task, None));
        }
        computer.runner.ask();
        computer.workspace.until(|state| {
            let said = &state.claimed.get("t1")?.said;
            (!said.is_empty()).then_some(())
        });
        // One at a time.
        assert!(
            !computer
                .workspace
                .state
                .lock()
                .unwrap()
                .claimed
                .contains_key("t2")
        );
        computer.workspace.stop("t1");
        computer
            .workspace
            .until(|state| state.claimed.get("t2").map(|_| ()));
        assert!(!kinds(&computer.workspace.turn("t1")).contains(&"done"));
        computer.workspace.stop("t2");
    }
}

#[test]
fn what_the_person_adds_reaches_the_program() {
    let kind = Kind::Antigravity;
    let computer = Computer::new(vec![pretended(kind, "waits")]);
    computer.binds(&[kind]);
    computer.is_known(kind);
    computer
        .workspace
        .wait(kind.id(), "t", conversation("r1", None));
    computer.runner.asked(kind.id(), "t");
    computer.workspace.until(|state| {
        let turn = state.claimed.get("t")?;
        words(turn).contains("I begin").then_some(())
    });
    let added = json!({ "type": "steer", "text": "and shorter" });
    computer.workspace.tell("t", added);
    computer.workspace.until(|state| {
        let heard = words(&state.claimed["t"]);
        heard.contains("Heard: ").then_some(())
    });
    computer.workspace.stop("t");
}

#[test]
fn nothing_is_lost_or_said_twice_where_the_network_goes_away() {
    let kind = Kind::Codex;
    let computer = Computer::new(vec![pretended(kind, "asks")]);
    computer.binds(&[kind]);
    computer.is_known(kind);
    computer
        .workspace
        .wait(kind.id(), "t", conversation("r1", None));
    computer.runner.asked(kind.id(), "t");
    let ask = computer.workspace.until(|state| {
        let said = &state.claimed.get("t")?.said;
        said.iter().find(|said| said["type"] == "ask").cloned()
    });
    let answer = json!({ "type": "answer", "id": ask["id"], "allow": true });
    computer.workspace.tell("t", answer);
    computer.workspace.state.lock().unwrap().lost = 3;
    let turn = computer.workspace.ended("t");
    let mut numbers = turn.numbers.clone();
    numbers.dedup();
    assert_eq!(numbers, turn.numbers);
    assert_eq!(
        kinds(&turn).iter().filter(|kind| **kind == "step").count(),
        1
    );
}

#[test]
fn a_program_that_cannot_answer_says_why_and_is_looked_at_again() {
    let quick = Pace {
        ill: Duration::from_millis(200),
        ..Pace::default()
    };
    let computer = Computer::at(
        quick,
        vec![
            pretended(Kind::Claude, "signed-out"),
            pretended(Kind::Codex, "leaks"),
        ],
    );
    computer.binds(&Kind::ALL);
    for (kind, problem) in [
        (Kind::Claude, "signed_out"),
        (Kind::Codex, "failed"),
        (Kind::Antigravity, "missing"),
    ] {
        computer.workspace.until(|state| {
            let said = |seen: &&Value| seen["id"] == kind.id() && seen["problem"] == problem;
            state.seen.iter().find(said).map(|_| ())
        });
    }
    assert_eq!(
        computer.kept(Kind::Codex).checked.unwrap().trouble,
        Some(Trouble::Failed)
    );
    // A turn that comes all the same has its answer at once.
    computer
        .workspace
        .wait("antigravity", "t", conversation("r1", None));
    computer.runner.asked("antigravity", "t");
    let turn = computer.workspace.ended("t");
    assert_eq!(turn.said.last().unwrap()["state"], "failed");
    assert_eq!(
        turn.said.last().unwrap()["error"],
        "Antigravity: Problem(Missing)"
    );
    let looks = computer.looks.load(Ordering::SeqCst);
    let until = Instant::now() + Duration::from_secs(10);
    while computer.looks.load(Ordering::SeqCst) == looks {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn how_a_program_runs_is_the_workspaces_to_say_at_any_time() {
    let pace = Pace {
        seen: Duration::from_millis(50),
        ..Pace::default()
    };
    // The sandbox of this Codex leaks, and nothing is known of what holds the other one.
    let programs = vec![
        pretended(Kind::Codex, "leaks"),
        pretended(Kind::Gemini, "well"),
    ];
    let computer = Computer::at(pace, programs);
    computer.workspace.state.lock().unwrap().terminal = true;
    computer.binds(&[Kind::Codex, Kind::Gemini]);
    let runs = |kind: Kind, terminal: bool, trouble: Option<Trouble>| {
        computer.is_known(kind);
        computer.workspace.until(|_| {
            let checked = computer.kept(kind).checked.unwrap();
            (checked.terminal == terminal && checked.trouble == trouble).then_some(())
        });
    };
    for kind in [Kind::Codex, Kind::Gemini] {
        runs(kind, true, None);
        let mut work = conversation("r1", None);
        work["terminal"] = json!(true);
        computer.workspace.wait(kind.id(), kind.id(), work);
        computer.runner.asked(kind.id(), kind.id());
        let turn = computer.workspace.ended(kind.id());
        assert_eq!(turn.said.last().unwrap()["state"], "done");
        assert!(words(&turn).starts_with("I read a.txt."));
    }
    // Each was looked at once, since the workspace said it before the first look.
    let looks = computer.looks.load(Ordering::SeqCst);
    assert!(looks <= 2, "{looks}");
    // To hold them to less is tried once somebody wants it.
    computer.workspace.state.lock().unwrap().terminal = false;
    for kind in [Kind::Codex, Kind::Gemini] {
        runs(kind, false, Some(Trouble::Failed));
    }
    let looks = computer.looks.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(computer.looks.load(Ordering::SeqCst), looks);
    computer.workspace.state.lock().unwrap().terminal = true;
    for kind in [Kind::Codex, Kind::Gemini] {
        runs(kind, true, None);
    }
    // While nobody may use them nothing is said of how they run, and nothing is found wrong with them.
    let looks = computer.looks.load(Ordering::SeqCst);
    computer.workspace.state.lock().unwrap().closed = true;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(computer.looks.load(Ordering::SeqCst), looks);
    runs(Kind::Gemini, true, None);
}

#[test]
fn whether_a_program_can_be_held_is_known_before_it_is() {
    // The permission was taken back a moment ago, and this computer has not heard of it yet.
    for (manner, state) in [("leaks", "failed"), ("well", "done")] {
        let computer = Computer::new(vec![pretended(Kind::Codex, manner)]);
        computer.workspace.state.lock().unwrap().terminal = true;
        computer.binds(&[Kind::Codex]);
        computer.is_known(Kind::Codex);
        assert!(computer.kept(Kind::Codex).checked.unwrap().terminal);
        let work = conversation("r1", None);
        computer.workspace.wait("codex", "t1", work);
        computer.runner.asked("codex", "t1");
        let turn = computer.workspace.ended("t1");
        let last = turn.said.last().unwrap();
        assert_eq!(last["state"], state, "{last}");
        if state == "failed" {
            assert_eq!(last["error"], "Codex: Problem(Loose)");
        }
        // It was looked at in between, and is again once the workspace says the other thing.
        assert!(computer.news.lock().unwrap().iter().any(|news| {
            matches!(news, News::Kept(kept) if kept.checked.as_ref().is_some_and(|checked| !checked.terminal))
        }));
    }
}

#[test]
fn a_second_question_about_one_step_is_one_of_its_own() {
    for kind in [Kind::Codex, Kind::Claude, Kind::OpenCode] {
        let computer = Computer::new(vec![pretended(kind, "own-again")]);
        computer.workspace.state.lock().unwrap().terminal = true;
        computer.binds(&[kind]);
        computer.is_known(kind);
        let mut work = conversation("r1", None);
        work["terminal"] = json!(true);
        computer.workspace.wait(kind.id(), "t1", work);
        computer.runner.asked(kind.id(), "t1");
        let question = |title: &str| {
            computer.workspace.until(|state| {
                let said = &state.claimed.get("t1")?.said;
                let asked = said
                    .iter()
                    .find(|said| said["type"] == "ask" && said["title"] == title);
                Some(asked?["id"].as_str().unwrap().to_owned())
            })
        };
        let first = question("git status");
        let answer = |id: &str, allow: bool| json!({ "type": "answer", "id": id, "allow": allow });
        computer.workspace.tell("t1", answer(&first, true));
        let second = question("git push");
        assert_ne!(first, second);
        // A yes to the first is none to the second.
        computer.workspace.tell("t1", answer(&first, true));
        computer.workspace.tell("t1", answer(&second, false));
        let turn = computer.workspace.ended("t1");
        assert_eq!(turn.said.last().unwrap()["state"], "done");
        let said = json!(turn.said).to_string();
        assert!(said.contains("[true, false]"), "{said}");
    }
}

#[test]
fn an_administrators_word_on_a_version_is_heard_without_a_new_client() {
    let path = Path::new(env!("CARGO_BIN_EXE_ows-pretended-agent"));
    let new = program(Kind::Claude, path, "2.2.5", &["claude", "well"]);
    let pace = Pace {
        seen: Duration::from_millis(50),
        ..Pace::default()
    };
    let computer = Computer::at(pace, vec![new]);
    computer.binds(&[Kind::Claude]);
    computer.is_known(Kind::Claude);
    // The workspace is told that nobody tried this version here, once and with the version.
    let told = computer.workspace.until(|state| {
        let with = |seen: &&Value| seen.get("version").is_some();
        state.seen.iter().find(with).cloned()
    });
    assert_eq!(
        (&told["version"], &told["untested"]),
        (&json!("2.2.5"), &json!(true))
    );
    assert!(!computer.kept(Kind::Claude).checked.unwrap().change);

    let says = |allow| {
        let word = Ruling {
            agent: "claude".into(),
            version: "2.2".into(),
            allow,
        };
        computer.workspace.state.lock().unwrap().versions = vec![word];
        computer.workspace.until(|_| {
            let now = computer.kept(Kind::Claude).checked.unwrap().change;
            (now == allow).then_some(())
        });
    };
    says(true);
    let looks = computer.looks.load(Ordering::SeqCst);
    // The same word again is nothing new.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(computer.looks.load(Ordering::SeqCst), looks);
    says(false);
    let state = computer.workspace.state.lock().unwrap();
    let versions = state
        .seen
        .iter()
        .filter(|seen| seen.get("version").is_some());
    assert_eq!(versions.count(), 1);
}

#[test]
fn an_allowance_that_is_used_up_is_no_trouble_of_the_program() {
    let kind = Kind::Antigravity;
    let limited = Computer::new(vec![pretended(kind, "limit")]);
    limited.binds(&[kind]);
    limited.is_known(kind);
    limited
        .workspace
        .wait(kind.id(), "t", conversation("r1", None));
    limited.runner.asked(kind.id(), "t");
    let turn = limited.workspace.ended("t");
    let why = Why::Reason(Reason::Limit);
    assert_eq!(
        turn.said.last().unwrap()["error"],
        format!("Antigravity: {why:?}")
    );
    // It is there, and may answer the next one.
    assert_eq!(limited.kept(kind).checked.unwrap().trouble, None);
    assert!(limited.kept(kind).threads.is_empty());
}

#[test]
fn a_connection_that_was_removed_is_forgotten() {
    let computer = Computer::new(vec![pretended(Kind::Codex, "well")]);
    computer.workspace.state.lock().unwrap().refused = Some(Unheard::Gone);
    computer.binds(&[Kind::Codex]);
    let until = Instant::now() + Duration::from_secs(10);
    while !computer
        .news
        .lock()
        .unwrap()
        .contains(&News::Gone("codex".into()))
    {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_client_that_closes_ends_its_turn_and_says_that_it_goes() {
    let kind = Kind::Claude;
    let computer = Computer::new(vec![pretended(kind, "waits")]);
    computer.binds(&[kind]);
    computer.is_known(kind);
    computer
        .workspace
        .wait(kind.id(), "t", conversation("r1", None));
    computer.runner.asked(kind.id(), "t");
    computer.workspace.until(|state| {
        let turn = state.claimed.get("t")?;
        (!turn.said.is_empty()).then_some(())
    });
    let began = Instant::now();
    computer.runner.leave(Duration::from_secs(4));
    assert!(began.elapsed() < Duration::from_secs(4));
    let state = computer.workspace.state.lock().unwrap();
    let last = state.claimed["t"].said.last().unwrap();
    assert_eq!(
        (&last["type"], &last["error"]),
        (&json!("done"), &json!("Claude Code: Leaves"))
    );
    assert_eq!(state.seen.last().unwrap()["leaving"], true);
}

#[test]
fn the_key_is_in_nothing_that_is_kept_or_written() {
    let bound = Bound {
        kept: Kept::default(),
        key: Key::new("quince".into()),
    };
    assert!(!format!("{bound:?}").contains("quince"));
    assert!(
        !serde_json::to_string(&bound.kept)
            .unwrap()
            .contains("quince")
    );
}
