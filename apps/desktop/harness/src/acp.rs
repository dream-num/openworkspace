//! Antigravity, over the Agent Client Protocol of `agy acp`. Another program that speaks it would differ in what is
//! said here of its settings, and in nothing else. None is offered yet: the protocol leaves to each program what it
//! asks for, so each has to show that it can be held to reading.
//!
//! What holds Antigravity to reading are rules of its own, in settings that are ours: everything that writes, runs or
//! leaves the computer is denied, and a rule that denies stands above everything. Where the person allows commands, a
//! rule that asks stands above what the sandbox would let through by itself: each command is asked for and then runs in
//! that sandbox. A command that asks to run outside of it is refused, or asked for as such where the person allowed
//! that they are asked. The settings lie in a folder of this connection,
//! so the person's own ones, with what they allow, their hooks, servers and plugins, are never read. The sign-in is in
//! the system's keychain, where Antigravity finds it from any folder.

use crate::{
    Act, Can, Choice, End, Event, Model, Probe, Problem, Program, Reason, Run,
    codex::lies_in,
    drive::{
        self, Asked, Limits, Out, Prepared, Talk, answered, framed, note, printed, real, refused,
        request, shows, write_own,
    },
    find, process, tools,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
};

/// What it answers when nobody is signed in, and when it does not know a conversation.
const SIGNED_OUT: i64 = -32000;
const VERSION: u64 = 1;
/// The systems on which its sandbox was seen to hold a command. It says that where it has none, a command that is
/// allowed runs without one.
const SANDBOX: bool = cfg!(target_os = "macos");

/// The program with settings for this folder and nothing else.
fn command(
    program: &Program,
    folder: &Path,
    own: &Path,
    task: &crate::Task,
) -> std::io::Result<Command> {
    let home = own.join("antigravity");
    write_own(
        &home.join("antigravity-cli").join("settings.json"),
        &settings(folder, &home, task).to_string(),
    )?;
    let mut command = process::command(&program.path, &program.around);
    let mut place = std::ffi::OsString::from("--gemini-dir=");
    place.push(&home);
    command
        .args(&program.before)
        .args(["acp", "--disable-telemetry"])
        .arg(place);
    command.current_dir(folder);
    if task.outside {
        process::signs(&mut command, &program.around);
    }
    Ok(command)
}

fn settings(folder: &Path, home: &Path, task: &crate::Task) -> Value {
    let (changes, commands) = (task.changes, task.commands);
    let shell = commands || task.outside;
    // It writes paths with this slash on every system, and without the letter of a drive.
    let written = |path: &Path| {
        let path = path.to_string_lossy().replace('\\', "/");
        match path.split_once(':') {
            Some((drive, rest)) if drive.len() == 1 => rest.to_owned(),
            _ => path,
        }
    };
    let mut deny = vec!["read_url(*)", "execute_url(*)", "download_url(*)"];
    let mut ask = vec![];
    if changes { &mut ask } else { &mut deny }.push("write_file(*)");
    if shell { &mut ask } else { &mut deny }.push("command(*)");
    let mut closed: Vec<String> = deny.into_iter().map(str::to_owned).collect();
    let mut allow = vec![
        format!("read_file({})", written(folder)),
        // Where it writes down how the tools of a server are called, for itself.
        format!("read_file({})", written(&home.join("antigravity-cli/mcp"))),
        format!("mcp({}/*)", tools::NAME),
    ];
    if commands {
        // What is allowed here opens the sandbox. A change by the program itself is asked for all the same, since a
        // rule that asks stands above one that allows.
        allow.push(format!("write_file({})", written(folder)));
    }
    if let Some(home) = find::home().filter(|_| shell) {
        for tool in find::tools(&home) {
            allow.push(format!("read_file({})", written(&tool)));
        }
        // Its sandbox leaves the caches in the home open for writing, unless a rule closes them.
        for caches in [".cache", "Library/Caches"] {
            closed.push(format!("write_file({})", written(&home.join(caches))));
        }
    }
    json!({
        "enableTerminalSandbox": shell,
        "permissions": { "deny": closed, "ask": ask, "allow": allow },
    })
}

fn hello() -> Value {
    json!({
        "protocolVersion": VERSION,
        // It reads and writes by itself, under its rules, and never through this client.
        "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
        "clientInfo": { "name": "open-workspace", "title": "Open Workspace", "version": env!("CARGO_PKG_VERSION") },
    })
}

pub fn probe(program: &Program, own: &Path) -> Result<Probe, Problem> {
    let own = real(own)?;
    let work = own.join("work");
    std::fs::create_dir_all(&work).map_err(|_| Problem::Folder)?;
    let command =
        command(program, &work, &own, &crate::Task::default()).map_err(|_| Problem::Folder)?;
    let agent = Asked::start(command)?;
    let answer = agent
        .call(1, "initialize", hello())?
        .map_err(|_| Problem::Unfit)?;
    if answer["protocolVersion"] != json!(VERSION) {
        return Err(Problem::Unfit);
    }
    let session = agent.call(2, "session/new", json!({ "cwd": work, "mcpServers": [] }))?;
    let (signed_in, models) = match session {
        Ok(session) => (true, read_models(&session)),
        Err(error) if error["code"] == json!(SIGNED_OUT) => (false, vec![]),
        Err(_) => return Err(Problem::Unfit),
    };
    // Its rules are its own, and an older or newer one may read them otherwise: only versions that somebody looked at.
    let read = program.trusted();
    Ok(Probe {
        version: String::new(),
        trusted: false,
        signed_in,
        models,
        can: Can {
            read,
            change: read,
            command: read && SANDBOX,
            outside: read && SANDBOX,
        },
    })
}

/// Its models. How hard one may think is an ending of the names in the longer of its two lists.
fn read_models(session: &Value) -> Vec<Model> {
    let options = session["configOptions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let option = |id: &str| options.iter().find(|option| option["id"] == json!(id));
    let Some(models) = option("model") else {
        return vec![];
    };
    let levels: Vec<&str> = ["none", "low", "medium", "high", "xhigh", "max"].to_vec();
    let known: Vec<&str> = session["models"]["availableModels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| model["modelId"].as_str())
        .collect();
    let now = models["currentValue"].as_str();
    let level = option("thought_level").and_then(|option| option["currentValue"].as_str());
    models["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| {
            let id = model["value"].as_str()?;
            let efforts: Vec<String> = levels
                .iter()
                .filter(|level| known.contains(&format!("{id}-{level}").as_str()))
                .map(|level| (*level).to_owned())
                .collect();
            let preset = now == Some(id);
            Some(Model {
                id: id.into(),
                name: model["name"].as_str().unwrap_or(id).into(),
                effort: level
                    .filter(|level| preset && efforts.iter().any(|effort| effort == level))
                    .map(str::to_owned),
                efforts,
                speeds: vec![],
                preset,
            })
        })
        .collect()
}

pub fn start(program: &Program, prepared: Prepared, limits: Limits) -> Result<Run, Problem> {
    let command = command(program, &prepared.folder, &prepared.own, &prepared.task);
    let command = command.map_err(|_| Problem::Folder)?;
    drive::start(command, prepared, limits, |prepared, tools| {
        Box::new(Acp {
            task: prepared.task.clone(),
            folder: prepared.folder.clone(),
            own: prepared.own.clone(),
            tools: tools.map(str::to_owned),
            resumes: false,
            next: 0,
            step: Step::Hello,
            session: String::new(),
            set: vec![],
            message: 0,
            text: String::new(),
            answer: String::new(),
            steps: HashMap::new(),
            unsaid: HashSet::new(),
            asked: HashMap::new(),
            running: HashSet::new(),
            refused: None,
            asked_on: 0,
            leaves: false,
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Hello,
    Resume,
    New,
    Set,
    Works,
}

struct Acp {
    task: crate::Task,
    folder: PathBuf,
    own: PathBuf,
    tools: Option<String>,
    /// Whether it goes on with a conversation without saying all of it again.
    resumes: bool,
    next: u64,
    step: Step,
    session: String,
    /// What is still to be set before the prompt.
    set: Vec<(&'static str, String)>,
    /// Counts the texts: one ends where the program does something.
    message: usize,
    text: String,
    answer: String,
    steps: HashMap<String, (Act, String)>,
    /// Calls that are made again in the way they have to be. The first try is nothing the person has to know of.
    unsaid: HashSet<String>,
    asked: HashMap<String, Value>,
    /// The commands that run after a yes.
    running: HashSet<String>,
    /// A no it has not said anything after. The program ends its turn with that, without a word.
    refused: Option<No>,
    /// How often it was asked to go on after one.
    asked_on: usize,
    /// Whether it was told to stop.
    leaves: bool,
}

/// How often it is asked to go on. Each time it may run into another no.
const ASKED_ON: usize = 3;

/// Why it was told no. The protocol has no place for it, so it is said with the next prompt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum No {
    Person,
    /// Nobody was asked: it is not allowed here at all.
    Closed,
    /// A command that does not say of itself whether it stays in the sandbox.
    Unsaid,
    /// One that stays there, where only others can be asked for.
    Inside,
    /// A command that nobody could read before a yes.
    Unread,
}

impl No {
    fn words(self, task: &crate::Task) -> &'static str {
        match self {
            Self::Person => {
                "The person said no to that step. Do not try it again, in this way or another. Go on without it, or \
                 say what is missing."
            }
            Self::Closed => {
                "That step is not allowed here, and the person was not asked. Do not try it again. Go on without it, \
                 or say what is missing."
            }
            Self::Unsaid if !task.outside => {
                "The person was not asked about that command, because its call did not say whether it stays in the \
                 sandbox. Make the same call again with BypassSandbox set to false."
            }
            Self::Unsaid => {
                "The person was not asked about that command, because its call did not say whether it stays in the \
                 sandbox. Make the same call again with BypassSandbox set to true where it needs the network or a \
                 sign-in of this computer, and to false otherwise."
            }
            Self::Inside => {
                "The person was not asked about that command. Only one outside the sandbox can be asked for here, with \
                 BypassSandbox set to true, for what needs the network or a sign-in of this computer. Read files with \
                 your tools for that. Go on without it, or say what is missing."
            }
            Self::Unread => drive::UNREAD,
        }
    }
}

impl Acp {
    fn ask(&mut self, step: Step, method: &str, params: Value, out: &mut Out) {
        self.next += 1;
        self.step = step;
        out.write(request(self.next, method, params));
    }

    fn session(&mut self, out: &mut Out) {
        let servers: Vec<_> = self
            .tools
            .iter()
            .map(|address| json!({ "type": "http", "name": tools::NAME, "url": address, "headers": [] }))
            .collect();
        let mut params = json!({ "cwd": self.folder, "mcpServers": servers });
        match self.task.thread.clone().filter(|_| self.resumes) {
            Some(thread) => {
                params["sessionId"] = json!(thread);
                self.ask(Step::Resume, "session/resume", params, out);
            }
            None => self.ask(Step::New, "session/new", params, out),
        }
    }

    fn step(&mut self, answer: Result<&Value, &Value>, out: &mut Out) {
        match (self.step, answer) {
            (Step::Hello, Ok(answer)) => {
                if answer["protocolVersion"] != json!(VERSION) {
                    return out.done(End::Failed(Reason::Broke));
                }
                let can = &answer["agentCapabilities"]["sessionCapabilities"];
                self.resumes = can["resume"].is_object();
                if !self.resumes {
                    self.task.thread = None;
                }
                self.session(out);
            }
            (Step::Resume, Err(error)) if error["code"] != json!(SIGNED_OUT) => {
                self.task.thread = None;
                self.session(out);
            }
            (Step::New | Step::Resume, Ok(answer)) => {
                self.session = match &self.task.thread {
                    Some(thread) => thread.clone(),
                    None => answer["sessionId"].as_str().unwrap_or_default().into(),
                };
                if self.task.keep {
                    out.tell(Event::Thread(self.session.clone()));
                }
                let Choice { model, effort, .. } = self.task.choice.clone();
                // In the order they are taken from the end.
                self.set = vec![("mode", "default".into())];
                self.set
                    .extend(effort.map(|effort| ("thought_level", effort)));
                self.set.extend(model.map(|model| ("model", model)));
                self.settle(out);
            }
            (Step::Set, Ok(_)) => self.settle(out),
            (Step::Works, Ok(answer)) => {
                self.finish(out);
                if let Some(no) = self.refused.take()
                    && !self.leaves
                {
                    // What it said before the no is no answer.
                    self.answer.clear();
                    if self.asked_on < ASKED_ON {
                        self.asked_on += 1;
                        let prompt = json!([{ "type": "text", "text": no.words(&self.task) }]);
                        let params = json!({ "sessionId": self.session, "prompt": prompt });
                        return self.ask(Step::Works, "session/prompt", params, out);
                    }
                }
                let answered = std::mem::take(&mut self.answer);
                out.done(match answer["stopReason"].as_str() {
                    Some("cancelled") => End::Cancelled,
                    Some("refusal") if answered.is_empty() => End::Failed(Reason::Broke),
                    Some(_) => End::Done(answered),
                    None => End::Failed(Reason::Broke),
                });
            }
            (_, Err(error)) if error["code"] == json!(SIGNED_OUT) => {
                out.done(End::Failed(Reason::SignedOut));
            }
            (_, Err(error)) => {
                let words = error["message"].as_str().unwrap_or_default();
                out.done(End::Failed(drive::reason(words)));
            }
        }
    }

    /// The next thing to set, and the prompt after the last.
    fn settle(&mut self, out: &mut Out) {
        if let Some((name, value)) = self.set.pop() {
            let params = json!({ "sessionId": self.session, "configId": name, "value": value });
            return self.ask(Step::Set, "session/set_config_option", params, out);
        }
        let known = self.task.thread.is_some();
        let history: &[_] = if known { &[] } else { &self.task.history };
        let files = if self.task.commands {
            "You can read the current folder, change its files and run commands there. The person may be asked \
             before each change and each command. Commands run in a sandbox that writes in this folder alone and has no network. \
             The tools for the web are not available."
        } else if self.task.changes {
            "You can read the current folder and change its files. The person may be asked before each change. \
             Commands in the sandbox and the tools for the web are not available."
        } else if self.task.outside {
            "You can read the current folder and change nothing. Commands in the sandbox and the tools for the web are \
             not available."
        } else {
            "You can read the current folder and change nothing. Commands and the web are not available."
        };
        let outside = match (self.task.outside, self.task.commands) {
            (true, _) => drive::outside("with BypassSandbox set to true", true),
            (false, true) => " Never ask to bypass the sandbox.".to_owned(),
            (false, false) => String::new(),
        };
        let instructions = format!("{}\n\n{files}{outside}", self.task.instructions);
        let text = framed(Some(&instructions), history, &self.task);
        let mut prompt = vec![json!({ "type": "text", "text": text })];
        for (kind, data) in &self.task.images {
            prompt.push(json!({ "type": "image", "mimeType": kind, "data": data }));
        }
        let params = json!({ "sessionId": self.session, "prompt": prompt });
        self.ask(Step::Works, "session/prompt", params, out);
    }

    /// A text is whole when something else begins.
    fn finish(&mut self, out: &mut Out) {
        let text = std::mem::take(&mut self.text);
        if text.trim().is_empty() {
            return;
        }
        self.answer.clone_from(&text);
        out.tell(Event::Said {
            message: format!("text-{}", self.message),
            text,
        });
        self.message += 1;
    }

    fn told(&mut self, params: &Value, out: &mut Out) {
        // What a conversation held before comes again with some programs, and before the prompt nothing is an answer.
        if self.step != Step::Works || params["sessionId"] != json!(self.session) {
            return;
        }
        let update = &params["update"];
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                if let Some(delta) = update["content"]["text"].as_str() {
                    self.text += delta;
                    if !self.text.trim().is_empty() {
                        self.refused = None;
                    }
                    let message = format!("text-{}", self.message);
                    out.tell(Event::Text {
                        message,
                        delta: delta.into(),
                    });
                }
            }
            Some("tool_call" | "tool_call_update") => self.acts(update, out),
            _ => {}
        }
    }

    fn acts(&mut self, update: &Value, out: &mut Out) {
        let id = update["toolCallId"].as_str().unwrap_or_default().to_owned();
        if self.unsaid.contains(&id) {
            return;
        }
        let new = !self.steps.contains_key(&id);
        if new {
            self.finish(out);
            // A tool of the workspace is a step of the workspace's, and its own notes are nobody's business.
            let place = update["locations"][0]["path"].as_str().map(Path::new);
            let kind = update["kind"].as_str();
            let about_tools = update["name"] == "call_mcp_tool"
                || place.is_some_and(|place| place.starts_with(&self.own));
            if about_tools {
                return;
            }
            let title = match place {
                Some(place) => place.to_string_lossy().into_owned(),
                None => update["title"].as_str().unwrap_or_default().to_owned(),
            };
            let act = act(kind);
            self.steps.insert(id.clone(), (act, title.clone()));
            // A file elsewhere and a command are asked for first, and the question stands for the beginning.
            let here =
                place.is_none_or(|place| lies_in(&self.folder, place) || place == self.folder);
            if here && !(act == Act::Command && (self.task.commands || self.task.outside)) {
                out.tell(Event::Step {
                    id: id.clone(),
                    act,
                    title,
                    ended: None,
                    detail: None,
                });
            }
        }
        let ended = match update["status"].as_str() {
            Some("completed") => true,
            Some("failed") => false,
            _ => return,
        };
        if let Some((act, title)) = self.steps.get(&id).cloned() {
            let ran = self.running.remove(&id);
            let said = update["content"][0]["content"]["text"].as_str();
            // It counts a command as completed that ended with an error, and says so in its words.
            let ended = ended && !(ran && said.is_some_and(failed));
            let detail = if ran {
                // How it ended is said by the step.
                let said = said.map(|said| {
                    said.split_once("Command output:\n")
                        .map_or(said, |(_, said)| said)
                });
                said.and_then(printed)
            } else {
                changes(update)
            };
            out.tell(Event::Step {
                id,
                act,
                title,
                ended: Some(ended),
                detail,
            });
        }
    }

    fn refuse(&mut self, no: No, id: &Value, params: &Value, out: &mut Out) {
        self.finish(out);
        self.refused = Some(no);
        out.write(chosen(id, params, false));
    }

    fn wants(&mut self, id: &Value, method: &str, params: &Value, out: &mut Out) {
        if method != "session/request_permission" {
            return out.write(refused(id));
        }
        let call = &params["toolCall"];
        let act = act(call["kind"].as_str());
        let places: Vec<&Path> = call["locations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|place| place["path"].as_str().map(Path::new))
            .collect();
        let ask = call["toolCallId"].as_str().unwrap_or_default().to_owned();
        if act == Act::Command && (self.task.commands || self.task.outside) {
            let command = call["rawInput"]["CommandLine"].as_str().unwrap_or_default();
            // Without its own word that the sandbox holds, a command is not even asked for. It leaves that word out at
            // times, and says it once it hears why.
            let no = match &call["rawInput"]["BypassSandbox"] {
                Value::Null => Some(No::Unsaid),
                Value::Bool(false) if !self.task.commands => Some(No::Inside),
                Value::Bool(true) if !self.task.outside => Some(No::Closed),
                Value::Bool(_) if shows(command) => None,
                Value::Bool(_) => Some(No::Unread),
                _ => Some(No::Closed),
            };
            if let Some(no) = no {
                if matches!(no, No::Unsaid) {
                    self.unsaid.insert(ask);
                }
                return self.refuse(no, id, params, out);
            }
            self.finish(out);
            self.steps.insert(ask.clone(), (act, command.into()));
            self.asked
                .insert(ask.clone(), json!({ "id": id, "params": params }));
            let outside = call["rawInput"]["BypassSandbox"] == json!(true);
            return out.tell(drive::command(ask, command, outside));
        }
        let inside = !places.is_empty() && places.iter().all(|place| lies_in(&self.folder, place));
        // A file elsewhere is read when the person says so. Everything else beyond the folder is not asked for at all.
        let may = match act {
            Act::Edit => self.task.changes && inside,
            Act::Read => !places.is_empty(),
            _ => false,
        };
        if !may {
            return self.refuse(No::Closed, id, params, out);
        }
        self.finish(out);
        let title: Vec<_> = places.iter().map(|place| place.to_string_lossy()).collect();
        self.asked
            .insert(ask.clone(), json!({ "id": id, "params": params }));
        out.tell(Event::Ask {
            id: ask,
            act,
            title: title.join(", "),
            detail: changes(call),
            outside: false,
        });
    }
}

/// Whether a command says of itself that it ended with an error.
fn failed(said: &str) -> bool {
    let code = said.strip_prefix("Command exited with code ");
    code.is_some_and(|code| !code.starts_with("0."))
}

/// The answer to a question, for this one time: what a program offers to allow for good is never taken.
fn chosen(id: &Value, params: &Value, allow: bool) -> Value {
    let kind = if allow { "allow_once" } else { "reject_once" };
    let options = params["options"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let outcome = match options.iter().find(|option| option["kind"] == kind) {
        Some(option) => json!({ "outcome": "selected", "optionId": option["optionId"] }),
        None => json!({ "outcome": "cancelled" }),
    };
    answered(id, json!({ "outcome": outcome }))
}

fn act(kind: Option<&str>) -> Act {
    match kind {
        Some("read" | "search") => Act::Read,
        Some("edit" | "delete" | "move") => Act::Edit,
        Some("execute") => Act::Command,
        Some("fetch") => Act::Fetch,
        _ => Act::Other,
    }
}

/// The changes of a call, as lines with their signs.
fn changes(call: &Value) -> Option<String> {
    let signed = |text: &Value, sign: char| {
        let text = text.as_str().unwrap_or_default();
        text.lines()
            .map(|line| format!("{sign}{line}"))
            .collect::<Vec<_>>()
    };
    let mut all = vec![];
    for part in call["content"].as_array().into_iter().flatten() {
        if part["type"] == "diff" {
            all.extend(signed(&part["oldText"], '-'));
            all.extend(signed(&part["newText"], '+'));
        }
    }
    if all.is_empty() {
        all = signed(&call["rawInput"]["Content"], '+');
    }
    (!all.is_empty()).then(|| all.join("\n"))
}

impl Talk for Acp {
    fn begin(&mut self, out: &mut Out) {
        self.ask(Step::Hello, "initialize", hello(), out);
    }

    fn hear(&mut self, line: Value, out: &mut Out) {
        match (line["method"].as_str(), line.get("id")) {
            (Some(method), Some(id)) => self.wants(id, method, &line["params"], out),
            (Some("session/update"), None) => self.told(&line["params"], out),
            (None, Some(id)) if *id == json!(self.next) => {
                let answer = match line.get("error") {
                    Some(error) => Err(error),
                    None => Ok(&line["result"]),
                };
                self.step(answer, out);
            }
            _ => {}
        }
    }

    fn answer(&mut self, id: &str, allow: bool, out: &mut Out) {
        if let Some(asked) = self.asked.remove(id) {
            if !allow {
                self.finish(out);
                self.refused = Some(No::Person);
            }
            if allow && asked["params"]["toolCall"]["kind"] == "execute" {
                self.running.insert(id.into());
            }
            out.write(chosen(&asked["id"], &asked["params"], allow));
        }
    }

    /// Antigravity takes a second prompt into the turn that runs. Its answer is not waited for.
    fn steer(&mut self, text: &str, out: &mut Out) {
        if self.step != Step::Works {
            self.task.prompt += &format!("\n\n{text}");
            return;
        }
        let prompt = json!([{ "type": "text", "text": format!("<added>\n{text}\n</added>") }]);
        let params = json!({ "sessionId": self.session, "prompt": prompt });
        out.write(request(1_000_000 + self.next, "session/prompt", params));
    }

    fn cancel(&mut self, out: &mut Out) {
        self.leaves = true;
        for (_, asked) in self.asked.drain() {
            let outcome = json!({ "outcome": { "outcome": "cancelled" } });
            out.write(answered(&asked["id"], outcome));
        }
        if self.step == Step::Works {
            out.write(note("session/cancel", json!({ "sessionId": self.session })));
        } else {
            out.done(End::Cancelled);
        }
    }

    fn runs(&self) -> bool {
        !self.running.is_empty()
    }

    fn broke(&self, _: &str) -> Reason {
        Reason::Broke
    }
}
