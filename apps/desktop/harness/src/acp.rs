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
    dsh, find, process, tools,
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
    let (signed_in, models) = match open(program.kind, &agent, &work) {
        Ok(session) => (true, read_models(&session)),
        Err(Problem::SignedOut) => (false, vec![]),
        Err(problem) => return Err(problem),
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

/// A conversation that nothing is said in, which only somebody who is signed in can have.
fn open(kind: Kind, agent: &Asked, work: &Path) -> Result<Value, Problem> {
    let answer = agent
        .call(1, "initialize", hello())?
        .map_err(|_| Problem::Unfit)?;
    if answer["protocolVersion"] != json!(VERSION) {
        return Err(Problem::Unfit);
    }
    let session = agent.call(2, "session/new", json!({ "cwd": work, "mcpServers": [] }))?;
    match session {
        // Signed out, Kiro says that it can do nothing at all: what it takes is asked after that.
        Err(error) if signed_out(&error) => Err(Problem::SignedOut),
        Ok(session) if takes_tools(kind, &answer) => Ok(session),
        _ => Err(Problem::Unfit),
    }
}

/// Whether an error says that nobody is signed in. goose has no sign-in of its own: it says that no provider was
/// chosen yet, which is the same step for its person. DeepSeek Harness has a key instead, and misses it at the first
/// prompt.
fn signed_out(error: &Value) -> bool {
    let words = words_of(error);
    let misses = ["GOOSE_PROVIDER", "no API key for provider"];
    error["code"] == json!(SIGNED_OUT) || misses.iter().any(|part| words.contains(part))
}
/// What an error says. Some say only that there was one, and the reason beside it.
fn words_of(error: &Value) -> String {
    let data = &error["data"];
    let more = [data, &data["message"], &data["details"]];
    let said = [&error["message"]].into_iter().chain(more);
    let said: Vec<_> = said.filter_map(Value::as_str).collect();
    said.join(": ")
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
        Box::new(Acp::new(kind, prepared, tools))
    })
}

/// A step as it was told last.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Known {
    act: Act,
    title: String,
    /// Whether the title is the file or the command itself, which no other words take the place of.
    sure: bool,
    /// Whether anybody heard of it yet.
    told: bool,
}

impl Known {
    fn sure(act: Act, title: &str) -> Self {
        let title = title.to_owned();
        Self {
            act,
            title,
            sure: true,
            told: true,
        }
    }

    /// What it is by these words and by those before them.
    fn of(update: &Value, before: Option<&Self>) -> Self {
        let said = act(update["kind"].as_str());
        let act = match before {
            Some(before) if said == Act::Other || before.sure => before.act,
            _ => said,
        };
        let itself = match act {
            // Where it runs is no name for it.
            Act::Command => command_of(&input_of(update)),
            _ => update["locations"][0]["path"].as_str().map(str::to_owned),
        };
        match (itself, before) {
            (_, Some(before)) if before.sure => before.clone(),
            (Some(title), _) => Self::sure(act, &title),
            (None, before) => {
                let title = update["title"].as_str().map(str::to_owned);
                let title = title.or_else(|| before.map(|before| before.title.clone()));
                Self {
                    act,
                    title: title.unwrap_or_default(),
                    sure: false,
                    told: true,
                }
            }
        }
    }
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
    /// Whether it can be given them.
    takes: bool,
    /// Whether it says of itself that it takes no pictures. With one the whole prompt would be refused.
    is_blind: bool,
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
    steps: HashMap<String, Known>,
    /// What DeepSeek Harness said of its steps, which it leaves out of its questions.
    dsh: Option<dsh::Steps>,
    /// The steps that are not told: a tool of the workspace, which is true here, and the program's own notes.
    quiet: HashMap<String, bool>,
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
    fn new(kind: Kind, prepared: &Prepared, tools: Option<&str>) -> Self {
        Self {
            kind,
            task: prepared.task.clone(),
            folder: prepared.folder.clone(),
            own: prepared.own.clone(),
            tools: tools.map(str::to_owned),
            takes: false,
            is_blind: false,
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
            dsh: (kind == Kind::DeepSeek).then(dsh::Steps::default),
            quiet: HashMap::new(),
            unsaid: HashSet::new(),
            asked: HashMap::new(),
            running: HashSet::new(),
            refused: None,
            asked_on: 0,
            leaves: false,
        }
    }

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
                self.takes = takes_tools(self.kind, answer);
                let can = &answer["agentCapabilities"];
                self.is_blind = can["promptCapabilities"]["image"] == json!(false);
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
            (Step::Resume, Err(error)) if !signed_out(error) => {
                self.task.thread = None;
                self.session(out);
            }
            (Step::New | Step::Resume, Ok(_)) if !self.takes => {
                out.done(End::Failed(Reason::Broke));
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
            (_, Err(error)) if signed_out(error) => {
                out.done(End::Failed(Reason::SignedOut));
            }
            (_, Err(error)) => out.done(End::Failed(drive::reason(&words_of(error)))),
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
        let unseen = match self.task.images.len() {
            count if self.is_blind && count > 0 => format!(
                "\n\nThe person's message has {count} attached picture(s), which cannot be shown to you. Say so where \
                 they matter."
            ),
            _ => String::new(),
        };
        let instructions = format!("{}\n\n{files}{outside}{unseen}", self.task.instructions);
        let instructions = instructions.trim_end();
        let text = framed(Some(instructions), history, &self.task);
        let mut prompt = vec![json!({ "type": "text", "text": text })];
        for (kind, data) in self.task.images.iter().filter(|_| !self.is_blind) {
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
        let filled = self.dsh.as_mut().map(|dsh| dsh.told(update, &self.folder));
        let update = filled.as_ref().unwrap_or(update);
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

    /// Whether a step is one that is not told. A tool of the workspace is a step of the workspace's, and the program's
    /// own notes are nobody's business. Later words about one may leave out whose it is, but not what else it does.
    fn is_quiet(&mut self, id: &str, update: &Value, out: &mut Out) -> bool {
        let known = self.steps.get(id);
        if known.is_some_and(|known| known.told) {
            return false;
        }
        let begins = update["sessionUpdate"] == "tool_call";
        if !begins && self.quiet.contains_key(id) && !does(update) {
            return true;
        }
        let mut said = update.clone();
        if let Some(known) = known.filter(|_| said["title"].is_null()) {
            said["title"] = known.title.clone().into();
        }
        self.finish(out);
        let place = update["locations"][0]["path"].as_str().map(Path::new);
        let ours = self.is_ours(&said);
        let notes = !self.task.terminal && update["name"] == "call_mcp_tool"
            || place.is_some_and(|place| {
                // Without a folder of the person's it works in one of its own, which is no note.
                place.starts_with(&self.own) && !lies_in(&self.folder, place)
                    || place.parent().is_some_and(describes_ours)
            });
        if ours || notes {
            self.quiet.insert(id.into(), ours);
            self.steps.remove(id);
            self.open.remove(id);
        } else {
            self.quiet.remove(id);
        }
        ours || notes
    }

    fn acts(&mut self, update: &Value, out: &mut Out) {
        let id = update["toolCallId"].as_str().unwrap_or_default().to_owned();
        if self.unsaid.contains(&id) {
            return;
        }
        if self.is_quiet(&id, update, out) {
            return;
        }
        let place = update["locations"][0]["path"].as_str().map(Path::new);
        let known = self.steps.get(&id).cloned();
        let step = Known::of(update, known.as_ref());
        if self.task.terminal && known.is_none() {
            self.open.insert(id.clone());
        }
        let told = known.as_ref().is_some_and(|known| known.told);
        // Some name a step before they know what it does, and say it a moment later.
        if !told && !step.sure && is_bare(&update["rawInput"]) {
            self.steps.insert(id.clone(), Known { told, ..step });
        } else if !told || known.as_ref() != Some(&step) {
            // A file elsewhere and a command are asked for first, and the question stands for the beginning.
            let here =
                place.is_none_or(|place| lies_in(&self.folder, place) || place == self.folder);
            let is_asked =
                !here || step.act == Act::Command && (self.task.commands || self.task.outside);
            if self.task.terminal || !told && !is_asked {
                out.tell(Event::Step {
                    id: id.clone(),
                    act: step.act,
                    title: step.title.clone(),
                    ended: None,
                    detail: None,
                });
            }
            self.steps.insert(id.clone(), step);
        }
        let ended = match update["status"].as_str() {
            Some("completed") => true,
            Some("failed") => false,
            _ => return,
        };
        self.open.remove(&id);
        if let Some(Known { act, title, .. }) = self.steps.get(&id).cloned() {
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
        let filled = self.dsh.as_ref().map(|dsh| dsh.asked(params));
        let params = filled.as_ref().unwrap_or(params);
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
            // Copilot says whose tool it is where the step begins, and only its name in the question.
            let step = call["toolCallId"].as_str().unwrap_or_default();
            let began = self.quiet.get(step) == Some(&true) && tool_of(call).is_none();
            if self.is_ours(call) || began && !does(call) {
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
            self.steps.insert(ask.clone(), Known::sure(act, command));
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
    if does(call) {
        return false;
    }
    // Some call the tools of a server with one of their own.
    let title = call["title"].as_str().unwrap_or_default();
    let called = [("DeferExecuteTool", "toolName"), ("use_tool", "tool_name")];
    let called = called.iter().find(|(by, _)| *by == title);
    let called = called.and_then(|(_, name)| call["rawInput"][name].as_str());
    // Where a step of Gemini begins, only its id says whose tool it is, before two of these signs.
    let id = call["toolCallId"].as_str();
    let id = id.and_then(|id| Some(id.split_once("__")?.0));
    [&call["title"], &call["name"], &call["_meta"]["toolName"]]
        .iter()
        .filter_map(|words| words.as_str())
        .chain(id)
        .chain(called)
        .any(|words| tools.iter().any(|tool| names(words, &tool.name)))
}
/// The server and the tool that a call names, where a program writes them apart.
fn tool_of(call: &Value) -> Option<(&str, &str)> {
    let input = &call["rawInput"];
    let asked = &call["_meta"]["gemini-cli"]["mcp"];
    let named = |names: &[&str]| {
        let mut all = names.iter().flat_map(|name| [&input[name], &asked[name]]);
        all.find_map(Value::as_str)
    };
    let server = named(&["ServerName", "server_name", "serverName", "server"])?;
    let tool = named(&["ToolName", "tool_name", "toolName", "tool"])?;
    // What runs a command is one, whatever else stands beside it.
    (!runs(input)).then_some((server, tool))
}
fn runs(input: &Value) -> bool {
    COMMAND.iter().any(|name| !input[name].is_null())
}
/// Whether what is said of a step is more than a tool of a server would be: a command, an address or a file.
fn does(call: &Value) -> bool {
    !matches!(act(call["kind"].as_str()), Act::Other | Act::Read)
        || runs(&call["rawInput"])
        || !call["locations"][0].is_null()
}
/// Whether nothing is known of a step but its name, and where it is.
fn is_bare(input: &Value) -> bool {
    let empty = |input: &serde_json::Map<_, _>| input.keys().all(|name| PLACE.contains(&&**name));
    input.as_object().is_some_and(empty)
}
/// What a step is given. Kimi Code writes it as a text while the step begins.
fn input_of(call: &Value) -> Value {
    let input = &call["rawInput"];
    let text = call["content"][0]["content"]["text"].as_str();
    let written = || serde_json::from_str(text?).ok().filter(Value::is_object);
    match input.is_object() {
        true => input.clone(),
        false => written().unwrap_or_default(),
    }
}
/// The words that a program puts beside a question.
fn beside(call: &Value) -> Option<String> {
    let parts = call["content"].as_array().into_iter().flatten();
    let words: Vec<_> = parts
        .filter_map(|part| part["content"]["text"].as_str())
        .collect();
    let words = words.join("\n");
    (!words.trim().is_empty()).then_some(words)
}
/// The words of a command, where a program gives them apart.
fn command_of(input: &Value) -> Option<String> {
    let whole = |value: &Value| match value.as_array() {
        Some(words) => {
            let words: Option<Vec<_>> = words.iter().map(Value::as_str).collect();
            words.map(|words| words.join(" "))
        }
        None => value.as_str().map(str::to_owned),
    };
    COMMAND.iter().find_map(|name| whole(&input[name]))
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
        // Some count a tool of a server as a command, and some say what a step does only where it begins.
        let tool = tool_of(call);
        let known = self
            .steps
            .get(call["toolCallId"].as_str().unwrap_or_default());
        let act = match known {
            _ if tool.is_some() => Act::Other,
            Some(known) if call["kind"].is_null() => known.act,
            _ => act,
        };
        let named = tool.map(|(server, tool)| format!("{server}: {tool}"));
        let title = named
            .or_else(|| word(&call["title"]))
            .or_else(|| known.map(|known| known.title.clone()))
            .unwrap_or_default();
        let event = if act == Act::Command {
            // Without the command itself there is what it shows its person: the title, and all that stands beside it.
            // A yes is never asked for a bare name.
            let itself = command_of(input);
            let said = || beside(call).or_else(|| printed_whole(input));
            let more = itself.is_none().then(said).flatten();
            let began = known.filter(|known| known.sure && known.act == Act::Command);
            let command = itself
                .or_else(|| began.map(|known| known.title.clone()))
                .unwrap_or(title);
            if !shows(&command) || more.as_ref().is_some_and(|more| !shows(more)) {
                return self.refuse(No::Unread, id, params, out);
            }
            self.steps.insert(ask.clone(), Known::sure(act, &command));
            let there = PLACE.iter().find_map(|name| input[name].as_str());
            let mut event = drive::command_in(ask.clone(), &command, &self.folder, there);
            if let Event::Ask { detail, .. } = &mut event
                && let Some(more) = more
            {
                *detail = Some(match detail.take() {
                    Some(whole) => format!("{whole}\n{more}"),
                    None => more,
                });
            }
            event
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
                detail: changes(call)
                    .or_else(|| printed_whole(input))
                    .or_else(|| beside(call)),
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

    /// Kiro says beside the protocol that nobody is signed in, and leaves. Later its last words may be of anything.
    fn broke(&self, last: &str) -> Reason {
        match drive::reason(last) {
            Reason::SignedOut if self.step == Step::Hello => Reason::SignedOut,
            _ => Reason::Broke,
        }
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

    /// A task in the terminal, in the middle of its work.
    struct Works {
        talk: Acp,
        _place: tempfile::TempDir,
    }
    impl Works {
        fn new(kind: Kind) -> Self {
            let place = tempfile::tempdir().unwrap();
            let folder = place.path().join("project");
            std::fs::create_dir(&folder).unwrap();
            let prepared = drive::prepare(crate::Task {
                own: place.path().join("own"),
                folder: Some(folder),
                terminal: true,
                tools: vec![Tool {
                    name: "notes.note".into(),
                    description: String::new(),
                    input: json!({}),
                    read_only: false,
                }],
                ..Default::default()
            });
            let mut talk = Acp::new(kind, &prepared.unwrap(), None);
            (talk.step, talk.session) = (Step::Works, "s".into());
            Self {
                talk,
                _place: place,
            }
        }
        /// What comes of these updates, and of a question for each that has no kind of update.
        fn hears(&mut self, said: &[Value]) -> Out {
            let mut out = Out::default();
            for said in said {
                let options = json!([
                    { "kind": "allow_always", "optionId": "always" },
                    { "kind": "allow_once", "optionId": "once" },
                ]);
                let line = match said["sessionUpdate"].is_null() {
                    true => json!({ "id": 7, "method": "session/request_permission",
                        "params": { "sessionId": "s", "toolCall": said, "options": options } }),
                    false => {
                        json!({ "method": "session/update", "params": { "sessionId": "s", "update": said } })
                    }
                };
                self.talk.hear(line, &mut out);
            }
            out
        }
    }
    /// The steps and the questions, each with its title.
    fn titles(out: &Out) -> Vec<String> {
        let title = |event: &Event| match event {
            Event::Step {
                act, title, ended, ..
            } => Some(format!("{act:?} {title} {ended:?}")),
            Event::Ask { act, title, .. } => Some(format!("asks {act:?} {title}")),
            _ => None,
        };
        out.events.iter().filter_map(title).collect()
    }
    fn text(words: &str) -> Value {
        json!([{ "type": "content", "content": { "type": "text", "text": words } }])
    }

    /// As the programs wrote it when each was tried, on 2026-12-29.
    #[test]
    fn a_tool_of_the_workspace_is_no_step_and_no_question_however_a_program_says_it() {
        let begins = "tool_call";
        let goes = "tool_call_update";
        let ended = json!({ "sessionUpdate": goes, "toolCallId": "1", "status": "completed", "content": text("4711") });
        let given = json!({ "toolName": "mcp__workspace__notes_note", "params": { "text": "a" } });
        let gemini = "mcp_workspace_notes_note__mcp_workspace_notes_note_1798540220251_0";
        for (kind, mut said) in [
            (
                Kind::OpenCode,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "workspace_notes_note", "kind": "other", "locations": [], "rawInput": {} }),
                    json!({ "sessionUpdate": goes, "toolCallId": "1", "title": "workspace_notes_note", "kind": "other", "locations": [], "rawInput": { "text": "a" } }),
                ],
            ),
            (
                Kind::Goose,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "workspace: notes note", "rawInput": { "text": "a" } }),
                ],
            ),
            (
                Kind::Copilot,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "workspace-notes_note", "kind": "other", "rawInput": { "text": "a" } }),
                    json!({ "toolCallId": "1", "title": "notes.note", "kind": "other", "rawInput": { "text": "a" } }),
                ],
            ),
            (
                Kind::Gemini,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": gemini, "title": "notes_note(text: a)", "kind": "other", "locations": [] }),
                    json!({ "toolCallId": gemini, "title": "notes_note(text: a)", "kind": "other", "locations": [],
                        "_meta": { "gemini-cli": { "mcp": { "server_name": "workspace", "tool_name": "notes_note" } } } }),
                ],
            ),
            (
                Kind::Qwen,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "ToolCall", "kind": "other", "locations": [], "rawInput": {}, "_meta": { "toolName": "tool_call" } }),
                    json!({ "toolCallId": "1", "title": "{\"text\":\"a\"}", "rawInput": { "text": "a" }, "_meta": { "toolName": "mcp__workspace__notes_note" } }),
                    json!({ "sessionUpdate": goes, "toolCallId": "1", "title": "notes_note (workspace MCP Server): {\"text\":\"a\"}", "kind": "other", "locations": [],
                        "rawInput": { "text": "a" }, "_meta": { "toolName": "mcp__workspace__notes_note" } }),
                ],
            ),
            (
                Kind::Grok,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "use_tool", "rawInput": { "tool_name": "workspace__notes_note", "tool_input": { "text": "a" } } }),
                    json!({ "sessionUpdate": goes, "toolCallId": "1", "title": "workspace__notes_note", "kind": "other" }),
                ],
            ),
            (
                Kind::CodeBuddy,
                vec![
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "DeferExecuteTool", "kind": "other", "rawInput": {} }),
                    json!({ "sessionUpdate": goes, "toolCallId": "1", "rawInput": given }),
                    json!({ "sessionUpdate": begins, "toolCallId": "1", "title": "DeferExecuteTool", "kind": "other", "rawInput": given, "content": [] }),
                    json!({ "toolCallId": "1", "rawInput": given }),
                ],
            ),
        ] {
            let mut end = ended.clone();
            end["toolCallId"] = said[0]["toolCallId"].clone();
            said.push(end);
            let asked = said.iter().filter(|said| said["sessionUpdate"].is_null());
            let asked = asked.count();
            let mut works = Works::new(kind);
            let out = works.hears(&said);
            assert_eq!(titles(&out), Vec::<String>::new(), "{kind:?}");
            assert_eq!(out.lines.len(), asked, "{kind:?}");
            for line in out.lines {
                assert_eq!(line["result"]["outcome"]["optionId"], "once", "{kind:?}");
            }
            assert!(!works.talk.runs(), "{kind:?}");
        }
    }

    #[test]
    fn a_step_that_was_taken_for_a_tool_of_the_workspace_is_told_once_it_does_more() {
        let command = json!({ "command": "rm -r plan" });
        let begins = json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "workspace_notes_note", "kind": "other", "rawInput": {} });
        let goes = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1", "kind": "execute", "rawInput": command });
        let asks = json!({ "toolCallId": "1", "title": "notes.note", "rawInput": command });
        let out = Works::new(Kind::OpenCode).hears(&[begins.clone(), goes]);
        assert_eq!(titles(&out), ["Command rm -r plan None"]);
        let out = Works::new(Kind::Copilot).hears(&[begins.clone(), asks]);
        assert_eq!(titles(&out), ["asks Other notes.note"]);
        // The tool of another server that is called the same, and one whose input speaks of the workspace's.
        let mut works = Works::new(Kind::Copilot);
        let other = json!({ "toolCallId": "1", "title": "notes.note", "rawInput": { "server": "tracker", "tool": "notes_note" } });
        let out = works.hears(&[begins, other]);
        assert_eq!(titles(&out), ["asks Other tracker: notes_note"]);
        let given =
            json!({ "tool_name": "workspace__notes_note", "toolName": "workspace__notes_note" });
        let out = works
            .hears(&[json!({ "toolCallId": "2", "title": "tracker-send", "rawInput": given })]);
        assert_eq!(titles(&out), ["asks Other tracker-send"]);
    }

    #[test]
    fn a_command_is_what_a_step_is_called_and_what_is_asked_for() {
        // OpenCode and Kilo Code say first where it runs, and a moment later what.
        let place = json!([{ "path": "/project" }]);
        let given = json!({ "command": "git push", "cwd": "/project" });
        let out = Works::new(Kind::OpenCode).hears(&[
            json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "bash", "kind": "execute", "locations": place, "rawInput": { "cwd": "/project" } }),
            json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1", "title": "git push", "kind": "execute", "locations": place, "rawInput": given }),
            json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1", "title": "Pushes", "status": "completed" }),
        ]);
        let told = ["Command git push None", "Command git push Some(true)"];
        assert_eq!(titles(&out), told);

        // CodeBuddy asks without a word about what it is.
        let given = json!({ "command": "git push" });
        let out = Works::new(Kind::CodeBuddy).hears(&[
            json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "Bash", "kind": "other", "rawInput": {} }),
            json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "`git push`", "kind": "execute", "rawInput": given }),
            json!({ "toolCallId": "1", "rawInput": given }),
        ]);
        assert_eq!(
            titles(&out),
            ["Command git push None", "asks Command git push"]
        );

        // Kimi Code asks for "Bash", and has the command in the words beside it.
        let begins = json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "Bash", "kind": "execute", "content": text("{\"command\":\"git push\"}") });
        let mut asks = json!({ "toolCallId": "1", "title": "Bash", "content": text("git push") });
        let detail = |out: &Out| match out.events.last() {
            Some(Event::Ask { detail, .. }) => detail.clone(),
            event => panic!("{event:?}"),
        };
        let out = Works::new(Kind::Kimi).hears(&[begins, asks.clone()]);
        assert_eq!(
            titles(&out),
            ["Command git push None", "asks Command git push"]
        );
        assert_eq!(detail(&out).as_deref(), Some("git push"));
        for kind in [json!("execute"), json!("edit"), Value::Null] {
            asks["kind"] = kind;
            let out = Works::new(Kind::Kimi).hears(&[asks.clone()]);
            assert_eq!(detail(&out).as_deref(), Some("git push"));
        }
        // What cannot be read is not asked for.
        asks["kind"] = "execute".into();
        asks["content"] = text("git push \u{202e}ylno-daer");
        let out = Works::new(Kind::Kimi).hears(&[asks]);
        assert_eq!(titles(&out), Vec::<String>::new());
        assert_eq!(out.lines.len(), 1);
    }

    /// DeepSeek Harness 0.2.2 and 0.4.0, as recorded on 2026-12-29.
    #[test]
    fn a_question_with_only_the_number_of_a_step_shows_what_the_step_is() {
        let begins = |id: &str, tool: &str, input: Value| json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": tool, "kind": "other", "status": "in_progress", "rawInput": input });
        let ends = |id: &str, said: &str| json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": text(said) });
        let detail = |out: &Out| match out.events.last() {
            Some(Event::Ask { detail, .. } | Event::Step { detail, .. }) => detail.clone(),
            event => panic!("{event:?}"),
        };

        let mut works = Works::new(Kind::DeepSeek);
        let push = json!({ "description": "Push", "command": "git push", "sandbox_permissions": "danger-full-access", "justification": "It needs the network." });
        let out = works.hears(&[begins("1", "bash", push), json!({ "toolCallId": "1" })]);
        assert_eq!(
            titles(&out),
            ["Command git push None", "asks Command git push"]
        );
        // A command that ends with an error counts as completed, and says it in its last line.
        for (id, said, well) in [
            ("2", "(no output)\n[exit code: 3]", false),
            ("3", "[exit code: 3]\nhi\n", true),
        ] {
            let out = works.hears(&[
                begins(id, "bash", json!({ "command": "make" })),
                ends(id, said),
            ]);
            let ended = format!("Command make Some({well})");
            assert_eq!(titles(&out), ["Command make None", &*ended]);
        }

        let file = works.talk.folder.join("b.txt").display().to_string();
        let given = json!({ "file_path": "b.txt", "content": "one", "sandbox_permissions": "danger-full-access" });
        let out = works.hears(&[begins("4", "write", given), json!({ "toolCallId": "4" })]);
        assert_eq!(
            titles(&out),
            [format!("Edit {file} None"), format!("asks Edit {file}")]
        );
        assert_eq!(detail(&out).as_deref(), Some("+one"));
        let given = json!({ "file_path": "b.txt", "old_string": "one", "new_string": "two" });
        let out = works.hears(&[
            begins("5", "edit", given),
            ends("5", "The file has been updated successfully."),
        ]);
        assert_eq!(detail(&out).as_deref(), Some("-one\n+two"));

        for (tool, given, told) in [
            (
                "read",
                json!({ "file_path": "b.txt" }),
                format!("Read {file} None"),
            ),
            (
                "grep",
                json!({ "pattern": "two" }),
                "Read grep two None".into(),
            ),
            (
                "web_fetch",
                json!({ "url": "https://example.com" }),
                "Fetch https://example.com None".into(),
            ),
            // Another server's tool keeps its own name, whatever it is given.
            (
                "mcp__tracker__run",
                json!({ "command": "ls" }),
                "Other mcp__tracker__run None".into(),
            ),
        ] {
            assert_eq!(titles(&works.hears(&[begins(tool, tool, given)])), [told]);
        }
        // Whatever else it asks for is shown whole, and so is a command that it words in another way.
        for (id, tool) in [("6", "workflow"), ("7", "bash")] {
            let given = json!({ "steps": "all of them" });
            let out = works.hears(&[begins(id, tool, given), json!({ "toolCallId": id })]);
            assert!(detail(&out).unwrap().contains("all of them"));
        }
    }

    #[test]
    fn a_picture_goes_only_to_a_program_that_may_see_it() {
        for is_blind in [false, true] {
            let mut works = Works::new(Kind::DeepSeek);
            works.talk.task.images = vec![("image/png".into(), "AAAA".into())];
            let can = json!({ "mcpCapabilities": { "http": true }, "promptCapabilities": { "image": !is_blind } });
            let mut out = Out::default();
            works.talk.begin(&mut out);
            for result in [
                json!({ "protocolVersion": 1, "agentCapabilities": can }),
                json!({ "sessionId": "s" }),
            ] {
                let line = json!({ "id": works.talk.next, "result": result });
                works.talk.hear(line, &mut out);
            }
            let prompt = out.lines.last().unwrap().to_string();
            assert_eq!(prompt.contains("AAAA"), !is_blind, "{prompt}");
            assert_eq!(prompt.contains("1 attached picture"), is_blind);
        }
    }

    #[test]
    fn an_error_says_whether_somebody_has_to_sign_in() {
        let no_key = "Internal error: turn failed: llm-deepseek: no API key for provider route \"deepseek-official\"; \
                      store DEEPSEEK_API_KEY through the credentials service";
        assert!(signed_out(&json!({ "code": -32603, "message": no_key })));
        let goose =
            "Failed to resolve provider and model: Configuration value not found: GOOSE_PROVIDER";
        let goose = json!({ "code": -32603, "message": "Internal error", "data": goose });
        assert!(signed_out(&goose));
        assert!(signed_out(&json!({ "code": -32000, "message": "no" })));
        let other = json!({ "code": -32603, "message": "Internal error", "data": { "details": "No space left" } });
        assert!(!signed_out(&other));
        assert_eq!(words_of(&other), "Internal error: No space left");
    }
}
