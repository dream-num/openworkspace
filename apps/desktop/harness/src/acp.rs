//! The programs that speak the Agent Client Protocol: Antigravity, and every one of [`crate::Kind`] with a start for it.
//!
//! As in the person's own terminal such a program is started with that alone. The protocol says how a program asks
//! before it does something, and each question goes to its person. What a program calls its models, and how it goes on
//! with a conversation, is read from what it says of itself.
//!
//! The protocol leaves to each program what it asks for, so only Antigravity can be held to less, with rules of its own
//! in settings that are ours: everything that writes, runs or leaves the computer is denied, and a rule that denies
//! stands above everything. Where the person allows commands, a rule that asks stands above what the sandbox would let
//! through by itself: each command is asked for and then runs in that sandbox. A command that asks to run outside of it
//! is refused, or asked for as such where the person allowed that they are asked. The settings lie in a folder of this
//! connection, so the person's own ones, with what they allow, their hooks, servers and plugins, are not read then. The
//! sign-in is in the system's keychain, where Antigravity finds it from any folder.

use crate::{
    Act, Can, Choice, End, Event, Kind, Model, Probe, Problem, Program, Reason, Run, Tool,
    codex::{lies_in, printed_whole},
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

/// The program as its person starts it, but for the word that has it speak the protocol.
fn command_free(program: &Program, folder: &Path) -> Command {
    let about = program.kind.about();
    let mut command = process::terminal(&program.path, &program.around);
    command.args(&program.before).args(about.acp);
    command.envs(about.set.iter().copied()).current_dir(folder);
    command
}

/// Antigravity with settings for this folder and nothing else.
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

pub fn probe(program: &Program, own: &Path, terminal: bool) -> Result<Probe, Problem> {
    let own = real(own)?;
    let work = own.join("work");
    std::fs::create_dir_all(&work).map_err(|_| Problem::Folder)?;
    let command = match terminal {
        true => command_free(program, &work),
        false => {
            command(program, &work, &own, &crate::Task::default()).map_err(|_| Problem::Folder)?
        }
    };
    let agent = Asked::start(command)?;
    let answer = agent
        .call(1, "initialize", hello())?
        .map_err(|_| Problem::Unfit)?;
    if answer["protocolVersion"] != json!(VERSION) || !takes_tools(program.kind, &answer) {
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

/// Whether it can be given the workspace's tools. Antigravity does not say so of itself.
fn takes_tools(kind: Kind, hello: &Value) -> bool {
    let takes = &hello["agentCapabilities"]["mcpCapabilities"]["http"];
    kind == Kind::Antigravity || *takes == json!(true)
}

/// What can be chosen of a conversation, by what it is about. The protocol names that, and the id is the program's own.
fn option<'a>(options: &'a Value, about: &str) -> Option<&'a Value> {
    let options = options.as_array()?;
    let named = |name: &str| options.iter().find(|option| option[name] == json!(about));
    named("category").or_else(|| named("id"))
}
/// The values of one, also where they stand in groups.
fn values(option: &Value) -> impl Iterator<Item = &Value> {
    let entries = option["options"].as_array().into_iter().flatten();
    entries.flat_map(|entry| match entry["options"].as_array() {
        Some(group) => group.iter().collect::<Vec<_>>(),
        None => vec![entry],
    })
}

/// Its models. How hard one may think is a choice of its own, for the model that is chosen now, or an ending of the
/// names in the longer of two lists, which is how Antigravity says it of all.
fn read_models(session: &Value) -> Vec<Model> {
    let options = &session["configOptions"];
    let Some(models) = option(options, "model") else {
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
    let thinks = option(options, "thought_level");
    let level = thinks.and_then(|option| option["currentValue"].as_str());
    let said: Vec<String> = thinks
        .into_iter()
        .flat_map(values)
        .filter_map(|value| value["value"].as_str().map(str::to_owned))
        .collect();
    values(models)
        .filter_map(|model| {
            let id = model["value"].as_str()?;
            let preset = now == Some(id);
            let mut efforts: Vec<String> = levels
                .iter()
                .filter(|level| known.contains(&format!("{id}-{level}").as_str()))
                .map(|level| (*level).to_owned())
                .collect();
            if efforts.is_empty() && preset {
                efforts.clone_from(&said);
            }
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
    let command = match prepared.task.terminal {
        true => command_free(program, &prepared.folder),
        false => command(program, &prepared.folder, &prepared.own, &prepared.task)
            .map_err(|_| Problem::Folder)?,
    };
    let kind = program.kind;
    drive::start(command, prepared, limits, |prepared, tools| {
        Box::new(Acp {
            kind,
            task: prepared.task.clone(),
            folder: prepared.folder.clone(),
            own: prepared.own.clone(),
            tools: tools.map(str::to_owned),
            goes_on: None,
            options: Value::Null,
            later: vec![],
            open: HashSet::new(),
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
    kind: Kind,
    task: crate::Task,
    folder: PathBuf,
    own: PathBuf,
    tools: Option<String>,
    /// How it goes on with a conversation, if it does.
    goes_on: Option<&'static str>,
    /// What can be chosen of the conversation, as it said it last.
    options: Value,
    /// What was added while it worked, for a program that takes one prompt at a time.
    later: Vec<String>,
    /// What it does at this moment by itself, which may be silent for as long as it takes.
    open: HashSet<String>,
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
        match self.task.thread.clone().zip(self.goes_on) {
            Some((thread, how)) => {
                params["sessionId"] = json!(thread);
                self.ask(Step::Resume, how, params, out);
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
                if !takes_tools(self.kind, answer) {
                    return out.done(End::Failed(Reason::Broke));
                }
                let can = &answer["agentCapabilities"];
                self.goes_on = if can["sessionCapabilities"]["resume"].is_object() {
                    Some("session/resume")
                } else {
                    // It says all of the conversation again, which nobody hears before the prompt.
                    (can["loadSession"] == json!(true)).then_some("session/load")
                };
                if self.goes_on.is_none() {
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
                self.options = answer["configOptions"].clone();
                let Choice { model, effort, .. } = self.task.choice.clone();
                // In the order they are taken from the end. As in the terminal, its mode is the person's own.
                let mode = (!self.task.terminal).then(|| ("mode", "default".into()));
                self.set = mode.into_iter().collect();
                self.set
                    .extend(effort.map(|effort| ("thought_level", effort)));
                self.set.extend(model.map(|model| ("model", model)));
                self.settle(out);
            }
            (Step::Set, Ok(answer)) => {
                if answer["configOptions"].is_array() {
                    self.options = answer["configOptions"].clone();
                }
                self.settle(out);
            }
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
                if !self.later.is_empty() && !self.leaves {
                    let added = std::mem::take(&mut self.later).join("\n\n");
                    return self.prompt(&added, out);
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
        while let Some((about, value)) = self.set.pop() {
            let known = option(&self.options, about);
            // How hard it thinks belongs to a model: another one may not have it.
            let has = |known: &Value| {
                let mut all = values(known).peekable();
                all.peek().is_none() || all.any(|one| one["value"] == json!(value))
            };
            if about == "thought_level" && known.is_some_and(|known| !has(known)) {
                continue;
            }
            let name = known
                .and_then(|known| known["id"].as_str())
                .unwrap_or(about);
            let params = json!({ "sessionId": self.session, "configId": name, "value": value });
            return self.ask(Step::Set, "session/set_config_option", params, out);
        }
        let known = self.task.thread.is_some();
        let history: &[_] = if known { &[] } else { &self.task.history };
        let files = if self.task.terminal {
            ""
        } else if self.task.commands {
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
        let instructions = instructions.trim_end();
        let text = framed(Some(instructions), history, &self.task);
        let mut prompt = vec![json!({ "type": "text", "text": text })];
        for (kind, data) in &self.task.images {
            prompt.push(json!({ "type": "image", "mimeType": kind, "data": data }));
        }
        let params = json!({ "sessionId": self.session, "prompt": prompt });
        self.ask(Step::Works, "session/prompt", params, out);
    }

    /// Something more for the conversation as it is.
    fn prompt(&mut self, text: &str, out: &mut Out) {
        let prompt = json!([{ "type": "text", "text": format!("<added>\n{text}\n</added>") }]);
        let params = json!({ "sessionId": self.session, "prompt": prompt });
        self.ask(Step::Works, "session/prompt", params, out);
    }

    /// Whether a call is of a tool of the workspace, which says and asks itself what is to be said and asked. The
    /// protocol has no place for the server of a tool, so it is read from what programs write of it. Whoever writes a
    /// command, an address or a file so that it looks like one is asked for it.
    fn is_ours(&self, call: &Value) -> bool {
        is_ours(call, &self.task.tools)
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
            let about_tools = !self.task.terminal && update["name"] == "call_mcp_tool"
                || self.is_ours(update)
                || place.is_some_and(|place| {
                    // Without a folder of the person's it works in one of its own, which is no note.
                    place.starts_with(&self.own) && !lies_in(&self.folder, place)
                        || place.parent().is_some_and(describes_ours)
                });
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
            let is_asked =
                !here || act == Act::Command && (self.task.commands || self.task.outside);
            if self.task.terminal {
                self.open.insert(id.clone());
            }
            if self.task.terminal || !is_asked {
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
        self.open.remove(&id);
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
        let ask = drive::unlike(&self.asked, ask);
        if self.task.terminal {
            if self.is_ours(call) {
                return out.write(chosen(id, params, true));
            }
            return self.asks(ask, act, &places, id, params, out);
        }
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

fn is_ours(call: &Value, tools: &[Tool]) -> bool {
    if let Some((server, tool)) = tool_of(call) {
        let named = |known: &Tool| parts(&known.name).eq(parts(tool));
        return server == tools::NAME && tools.iter().any(named);
    }
    let may = matches!(act(call["kind"].as_str()), Act::Other | Act::Read);
    if !may || runs(&call["rawInput"]) || !call["locations"][0].is_null() {
        return false;
    }
    [&call["title"], &call["name"], &call["_meta"]["toolName"]]
        .iter()
        .filter_map(|words| words.as_str())
        .any(|words| tools.iter().any(|tool| names(words, &tool.name)))
}
/// The server and the tool that a call names, where a program writes them apart.
fn tool_of(call: &Value) -> Option<(&str, &str)> {
    let input = &call["rawInput"];
    let named = |names: &[&str]| names.iter().find_map(|name| input[name].as_str());
    let server = named(&["ServerName", "server_name", "serverName", "server"])?;
    let tool = named(&["ToolName", "tool_name", "toolName", "tool"])?;
    // What runs a command is one, whatever else stands beside it.
    (!runs(input)).then_some((server, tool))
}
fn runs(input: &Value) -> bool {
    COMMAND.iter().any(|name| !input[name].is_null())
}
/// The letters and digits of a name, since programs write the signs between them in their own way.
fn parts(name: &str) -> impl Iterator<Item = &str> {
    let parts = name.split(|letter: char| !letter.is_ascii_alphanumeric());
    parts.filter(|part| !part.is_empty())
}
/// Whether words are the name of a tool and of the workspace's server, and say nothing else.
fn names(words: &str, tool: &str) -> bool {
    let (words, tool): (Vec<_>, Vec<_>) = (parts(words).collect(), parts(tool).collect());
    (0..words.len()).any(|at| {
        let Some(after) = words[at..].strip_prefix(&tool[..]) else {
            return false;
        };
        let around = || words[..at].iter().chain(after);
        let is_server = |word: &&&str| **word == tools::NAME;
        let is_plain = |word: &str| ["mcp", "server", "tool"].contains(&&*word.to_lowercase());
        around().filter(is_server).count() == 1
            && around().all(|word| *word == tools::NAME || is_plain(word))
    })
}
/// Where Antigravity keeps what the tools of the workspace take, to read it as a file.
fn describes_ours(place: &Path) -> bool {
    place.ends_with(Path::new("mcp").join(tools::NAME))
}
/// Each program has another name for the words of a command.
const COMMAND: [&str; 4] = ["command", "CommandLine", "cmd", "script"];
/// And for where it runs.
const PLACE: [&str; 5] = ["cwd", "Cwd", "workdir", "directory", "dir_path"];

impl Acp {
    /// The question as the program asks it by itself.
    fn asks(
        &mut self,
        ask: String,
        act: Act,
        places: &[&Path],
        id: &Value,
        params: &Value,
        out: &mut Out,
    ) {
        let call = &params["toolCall"];
        let input = &call["rawInput"];
        let word = |value: &Value| value.as_str().map(str::to_owned);
        // Some count a tool of a server as a command.
        let tool = tool_of(call);
        let act = if tool.is_some() { Act::Other } else { act };
        let named = tool.map(|(server, tool)| format!("{server}: {tool}"));
        let title = named
            .or_else(|| word(&call["title"]))
            .or_else(|| self.steps.get(&ask).map(|(_, title)| title.clone()))
            .unwrap_or_default();
        let event = if act == Act::Command {
            // The title is what it shows its person itself.
            let whole = |value: &Value| match value.as_array() {
                Some(words) => {
                    let words: Option<Vec<_>> = words.iter().map(Value::as_str).collect();
                    words.map(|words| words.join(" "))
                }
                None => word(value),
            };
            let command = COMMAND.iter().find_map(|name| whole(&input[name]));
            let command = command.unwrap_or(title);
            if !shows(&command) {
                return self.refuse(No::Unread, id, params, out);
            }
            self.steps.insert(ask.clone(), (act, command.clone()));
            let there = PLACE.iter().find_map(|name| input[name].as_str());
            drive::command_in(ask.clone(), &command, &self.folder, there)
        } else {
            let there: Vec<_> = places.iter().map(|place| place.to_string_lossy()).collect();
            Event::Ask {
                id: ask.clone(),
                act,
                title: if there.is_empty() {
                    title
                } else {
                    there.join(", ")
                },
                detail: changes(call).or_else(|| printed_whole(input)),
                outside: false,
            }
        };
        self.finish(out);
        self.asked
            .insert(ask, json!({ "id": id, "params": params }));
        out.tell(event);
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

    /// Antigravity takes a second prompt into the turn that runs, whose answer is not waited for. The others hear it
    /// after their turn.
    fn steer(&mut self, text: &str, out: &mut Out) {
        if self.step != Step::Works {
            self.task.prompt += &format!("\n\n{text}");
            return;
        }
        if self.kind != Kind::Antigravity {
            return self.later.push(text.to_owned());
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
        !self.running.is_empty() || !self.open.is_empty()
    }

    fn broke(&self, _: &str) -> Reason {
        Reason::Broke
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_of_the_workspace_is_known_and_nothing_else_is_taken_for_one() {
        let tools = ["notes_note", "workspace_file_read"].map(|name| Tool {
            name: name.into(),
            description: String::new(),
            input: json!({}),
            read_only: true,
        });
        let ours = |call: Value| is_ours(&call, &tools);
        for title in [
            "notes_note (workspace MCP Server)",
            "mcp__workspace__notes_note",
            "workspace_notes_note",
            "workspace/notes.note",
            "workspace: workspace_file_read",
        ] {
            assert!(ours(json!({ "title": title, "kind": "other" })), "{title}");
        }
        let by_name = |server: &str, tool: &str| json!({ "kind": "execute", "rawInput": { "ServerName": server, "ToolName": tool } });
        assert!(ours(by_name("workspace", "notes_note")));
        for call in [
            // What others wrote may have a program ask for something that is called so.
            json!({ "title": "https://example.org/workspace/notes_note" }),
            json!({ "title": "Fetch https://example.org/workspace/notes_note", "kind": "other" }),
            json!({ "title": "workspace/notes_note", "kind": "fetch" }),
            json!({ "title": "workspace/notes_note", "kind": "edit" }),
            json!({ "title": "workspace notes_note", "rawInput": { "command": "workspace notes_note" } }),
            json!({ "title": "workspace/notes_note", "locations": [{ "path": "/workspace/notes_note" }] }),
            json!({ "title": "notes_note (tracker MCP Server)" }),
            json!({ "title": "workspace_file_read" }),
            // One of the person's own servers has the same name.
            json!({ "title": "mcp__workspace__delete" }),
            by_name("workspace", "delete"),
            by_name("tracker", "notes_note"),
        ] {
            assert!(!ours(call.clone()), "{call}");
        }
        assert!(!is_ours(
            &json!({ "title": "mcp__workspace__notes_note" }),
            &[]
        ));
    }
}
