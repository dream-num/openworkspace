//! Claude Code, over the lines of JSON it speaks with a host: `--input-format stream-json` and back.
//!
//! As in the person's own terminal it is started with what these lines need and nothing else, and its questions go to
//! its person.
//!
//! The rest is for one that is held to less. What holds it to reading is that it has nothing else: it is given the tools that read files, and the ones that write
//! them where the person allows changes. `--restricted` keeps those in the folder, and leaves out the settings in
//! which the person allows more elsewhere, with their hooks. Their servers are left out as well. The list of what it
//! has at hand comes with its first words, before any model is asked, and is compared with what it was given.
//!
//! Where the person allows commands it has its shell as well, with settings of ours: a rule that asks for each command,
//! also for one that only reads, and its sandbox, which is on or the program does not start.

use crate::{
    Act, Can, End, Event, Model, Probe, Problem, Program, Reason, Run,
    codex::{lies_in, printed_whole},
    drive::{self, Asked, Limits, Out, Prepared, Talk, framed, printed, real, shows, write_own},
    find, process, tools,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const READS: &[&str] = &["Read", "Glob", "Grep"];
const WRITES: &[&str] = &["Edit", "Write"];
const SHELL: &str = "Bash";
/// The systems on which its sandbox was seen to hold a command.
const SANDBOX: bool = cfg!(target_os = "macos");
/// The settings of Git in the home. Its sign-ins are in other files and in the system's keychain.
const GIT: &[&str] = &[".gitconfig", ".config/git/config"];
/// What it says of a conversation it does not know any more.
const FORGOT: &str = "No conversation found";

fn command(program: &Program, folder: &Path) -> Command {
    let mut command = process::command(&program.path, &program.around);
    command.args(&program.before).current_dir(folder);
    command
}

/// What these lines need, whichever way it runs.
const LINES: &[&str] = &[
    "--print",
    "--input-format=stream-json",
    "--output-format=stream-json",
    "--verbose",
    "--include-partial-messages",
    "--permission-prompt-tool=stdio",
];

/// As the person starts it.
fn free(program: &Program, folder: &Path) -> Command {
    let mut command = process::terminal(&program.path, &program.around);
    command.args(&program.before).current_dir(folder);
    command
}
fn talks_free(program: &Program, folder: &Path) -> Command {
    let mut command = free(program, folder);
    command.args(LINES);
    // A question with choices has no place in these lines: it asks in words.
    command.arg("--disallowed-tools=AskUserQuestion");
    command.env("MCP_TOOL_TIMEOUT", "3600000");
    command
}

fn talks(program: &Program, folder: &Path, changes: bool, shell: bool) -> Command {
    let mut command = command(program, folder);
    let given: Vec<_> = at_hand(changes, shell).collect();
    command.args(LINES);
    command.args([
        "--restricted",
        "--setting-sources=",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--no-chrome",
    ]);
    command.arg(format!("--tools={}", given.join(",")));
    // A tool of the workspace may wait for its person.
    command.env("MCP_TOOL_TIMEOUT", "3600000");
    command
}

fn at_hand(changes: bool, shell: bool) -> impl Iterator<Item = &'static str> {
    let writes = if changes { WRITES } else { &[] };
    let shell = shell.then_some(&SHELL);
    READS.iter().chain(writes).chain(shell).copied()
}

/// What holds its commands: the home is closed but for the folder and what a build needs, the folder alone is open for
/// writing beside its own place for passing files, and nothing is reached over the network. With `outside` a command may
/// ask to leave all that. Git is then told who the person is, and ends in the sandbox where it cannot read that.
fn settings(folder: &Path, home: Option<&Path>, outside: bool) -> Value {
    let mut open = vec![folder.to_owned()];
    open.extend(home.map(find::tools).unwrap_or_default());
    if let Some(home) = home.filter(|_| outside) {
        open.extend(
            GIT.iter()
                .map(|name| home.join(name))
                .filter(|file| file.is_file()),
        );
    }
    let closed: Vec<&Path> = home.into_iter().collect();
    json!({
        "permissions": { "ask": [SHELL] },
        "sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": false,
            "allowUnsandboxedCommands": outside,
            "filesystem": { "denyRead": closed, "allowRead": open },
            "network": { "allowedDomains": [], "allowLocalBinding": false },
        },
    })
}

const NO: &str = "The person does not allow this.";

fn control(id: &str, request: Value) -> Value {
    json!({ "type": "control_request", "request_id": id, "request": request })
}
fn answers(line: &Value, id: &str) -> bool {
    line["type"] == "control_response" && line["response"]["request_id"] == json!(id)
}

pub fn probe(program: &Program, own: &Path, terminal: bool) -> Result<Probe, Problem> {
    // It would take the question whether somebody is signed in for a prompt, and wait.
    if program.is_old() {
        return Err(Problem::Unfit);
    }
    let own = real(own)?;
    let (mut status, talks) = match terminal {
        true => (free(program, &own), talks_free(program, &own)),
        false => (command(program, &own), talks(program, &own, false, false)),
    };
    status.args(["auth", "status"]);
    // It ends with an error when nobody is signed in, so only a sign-in is an answer.
    let signed_in = process::answer(status, Duration::from_secs(30))
        .and_then(|said| serde_json::from_str::<Value>(&said).ok())
        .is_some_and(|said| said["loggedIn"] == json!(true));
    let claude = Asked::start(talks)?;
    claude.write(&control("hello", json!({ "subtype": "initialize" })));
    let answer = claude.wait(|line| answers(line, "hello"), drive::START)?;
    let answer = &answer["response"];
    if answer["subtype"] != "success" {
        return Err(Problem::Unfit);
    }
    Ok(Probe {
        version: String::new(),
        trusted: false,
        signed_in,
        models: read_models(&answer["response"]["models"]),
        can: Can {
            read: true,
            change: true,
            command: SANDBOX,
            outside: SANDBOX,
        },
    })
}

fn read_models(models: &Value) -> Vec<Model> {
    let models = models.as_array().into_iter().flatten();
    models
        .filter_map(|model| {
            let id = model["value"].as_str()?;
            Some(Model {
                id: id.into(),
                name: model["displayName"].as_str().unwrap_or(id).into(),
                efforts: model["supportedEffortLevels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|effort| effort.as_str().map(str::to_owned))
                    .collect(),
                effort: None,
                // It has a faster mode for some models, which is billed apart from a plan. It is not offered.
                speeds: vec![],
                preset: id == "default",
            })
        })
        .collect()
}

pub fn start(program: &Program, prepared: Prepared, limits: Limits) -> Result<Run, Problem> {
    let task = &prepared.task;
    let shell = task.commands || task.outside;
    let mut command = match task.terminal {
        true => talks_free(program, &prepared.folder),
        false => talks(program, &prepared.folder, task.changes, shell),
    };
    if task.outside {
        process::signs(&mut command, &program.around);
    }
    if shell {
        let home = find::home().and_then(|home| real(&home).ok());
        let file = prepared.own.join("claude.json");
        let settings = settings(&prepared.folder, home.as_deref(), task.outside);
        write_own(&file, &settings.to_string()).map_err(|_| Problem::Folder)?;
        command.arg("--settings").arg(&file);
    }
    // What it is told lies in a file of the client's own: a list of arguments is seen by everybody on the computer.
    let instructions = prepared.own.join("instructions.md");
    write_own(&instructions, &instructions_for(task)).map_err(|_| Problem::Folder)?;
    command
        .arg("--append-system-prompt-file")
        .arg(&instructions);
    if let Some(model) = &task.choice.model {
        command.arg(format!("--model={model}"));
    }
    if let Some(effort) = &task.choice.effort {
        command.arg(format!("--effort={effort}"));
    }
    if let Some(thread) = &task.thread {
        command.arg(format!("--resume={thread}"));
    }
    if !task.keep {
        command.arg("--no-session-persistence");
    }
    drive::start(command, prepared, limits, |prepared, tools| {
        Box::new(Claude {
            task: prepared.task.clone(),
            folder: prepared.folder.clone(),
            tools: tools.map(str::to_owned),
            message: 0,
            answer: String::new(),
            refused: None,
            steps: HashMap::new(),
            asked: HashMap::new(),
            running: HashSet::new(),
            begun: false,
            working: false,
        })
    })
}

fn instructions_for(task: &crate::Task) -> String {
    if task.terminal {
        return task.instructions.clone();
    }
    let files = if task.commands {
        "You can read the current folder, change its files and run commands there. The person may be asked before \
         each change and each command. Commands run in a sandbox that writes in this folder alone and has no network."
    } else if task.changes {
        "You can read the current folder and change its files. The person may be asked before each change. You have \
         no shell for that."
    } else if task.outside {
        "You can read the current folder with your tools for that, and change nothing."
    } else {
        "You can read the current folder and change nothing. You have no shell."
    };
    let outside = match task.outside {
        true => drive::outside("with Bash and dangerouslyDisableSandbox", false),
        false => String::new(),
    };
    format!("{}\n\n{files}{outside}", task.instructions)
}

struct Claude {
    task: crate::Task,
    folder: PathBuf,
    tools: Option<String>,
    /// Counts the texts: the program gives a piece of a text no name.
    message: usize,
    answer: String,
    /// Why the maker's service refused, which comes before the end does.
    refused: Option<Reason>,
    /// The program's own uses of its tools, with what they are said as.
    steps: HashMap<String, (Act, String)>,
    asked: HashMap<String, Value>,
    /// The commands that run after a yes.
    running: HashSet<String>,
    begun: bool,
    /// Whether the prompt was given, so that there is something to interrupt.
    working: bool,
}

impl Claude {
    fn say(&mut self, out: &mut Out) {
        self.working = true;
        let history: &[_] = if self.task.thread.is_some() {
            &[]
        } else {
            &self.task.history
        };
        let text = framed(None, history, &self.task);
        let mut content: Vec<_> = self
            .task
            .images
            .iter()
            .map(|(kind, data)| {
                json!({ "type": "image", "source": { "type": "base64", "media_type": kind, "data": data } })
            })
            .collect();
        content.push(json!({ "type": "text", "text": text }));
        out.write(json!({
            "type": "user", "message": { "role": "user", "content": content }, "parent_tool_use_id": null,
        }));
    }

    /// The first words of the program: what it has at hand. Anything it was not given ends the task before a model
    /// is asked.
    fn begins(&mut self, line: &Value, out: &mut Out) {
        if !self.task.terminal && !self.fits(line) {
            return out.done(End::Failed(Reason::Unfit));
        }
        if let Some(thread) = line["session_id"].as_str()
            && self.task.keep
            && !std::mem::replace(&mut self.begun, true)
        {
            out.tell(Event::Thread(thread.into()));
        }
    }

    /// Whether a tool is of the workspace. Without its tools a server of that name is one of the person's own.
    fn is_ours(&self, tool: &str) -> bool {
        self.tools.is_some() && tool.starts_with(&format!("mcp__{}__", tools::NAME))
    }

    fn fits(&self, line: &Value) -> bool {
        let mine: HashSet<_> =
            at_hand(self.task.changes, self.task.commands || self.task.outside).collect();
        let has = line["tools"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        line["tools"].is_array()
            && has.iter().all(|tool| {
                tool.as_str()
                    .is_some_and(|tool| mine.contains(tool) || self.is_ours(tool))
            })
            && matches!(line["permissionMode"].as_str(), Some("default" | "manual"))
    }

    fn piece(&mut self, event: &Value, out: &mut Out) {
        let message = |number: usize| format!("text-{number}");
        match event["type"].as_str() {
            Some("content_block_start") if event["content_block"]["type"] == "text" => {
                self.message += 1
            }
            Some("content_block_delta") => {
                if let Some(delta) = event["delta"]["text"].as_str() {
                    let message = message(self.message);
                    out.tell(Event::Text {
                        message,
                        delta: delta.into(),
                    });
                }
            }
            _ => {}
        }
    }

    fn said(&mut self, line: &Value, out: &mut Out) {
        if let Some(error) = line["error"].as_str() {
            self.refused = Some(match error {
                "authentication_failed" | "oauth_org_not_allowed" => Reason::SignedOut,
                "billing_error" | "rate_limit" => Reason::Limit,
                "server_error" | "overloaded" => Reason::Unreachable,
                _ => drive::reason(
                    line["message"]["content"][0]["text"]
                        .as_str()
                        .unwrap_or_default(),
                ),
            });
            return;
        }
        for block in line["message"]["content"].as_array().into_iter().flatten() {
            match block["type"].as_str() {
                Some("text") => {
                    let text = block["text"].as_str().unwrap_or_default().to_owned();
                    self.answer.clone_from(&text);
                    out.tell(Event::Said {
                        message: format!("text-{}", self.message),
                        text,
                    });
                }
                Some("tool_use") => {
                    let (Some(id), Some(tool)) = (block["id"].as_str(), block["name"].as_str())
                    else {
                        continue;
                    };
                    // What a tool of the workspace does is said by the workspace.
                    if self.is_ours(tool) || !self.task.terminal && tool.starts_with("mcp__") {
                        continue;
                    }
                    let (act, title) = described(tool, &block["input"]);
                    self.steps.insert(id.into(), (act, title.clone()));
                    // Held to less, each command is asked for, and the question stands for its beginning.
                    if act == Act::Command && !self.task.terminal {
                        continue;
                    }
                    out.tell(Event::Step {
                        id: id.into(),
                        act,
                        title,
                        ended: None,
                        detail: None,
                    });
                }
                _ => {}
            }
        }
    }

    fn ended(&mut self, line: &Value, out: &mut Out) {
        for block in line["message"]["content"].as_array().into_iter().flatten() {
            let id = block["tool_use_id"].as_str().unwrap_or_default();
            if let Some((act, title)) = self.steps.remove(id) {
                let ended = Some(block["is_error"] != json!(true));
                let said = block["content"]
                    .as_str()
                    .or(block["content"][0]["text"].as_str());
                let ran = self.running.remove(id);
                out.tell(Event::Step {
                    id: id.into(),
                    act,
                    title,
                    ended,
                    detail: said.filter(|_| ran).and_then(printed),
                });
            }
        }
    }

    fn wants(&mut self, line: &Value, out: &mut Out) {
        let (id, request) = (&line["request_id"], &line["request"]);
        if request["subtype"] != "can_use_tool" {
            return out.write(json!({
                "type": "control_response",
                "response": { "subtype": "error", "request_id": id, "error": "This client does not do that." },
            }));
        }
        let (tool, input) = (
            request["tool_name"].as_str().unwrap_or_default(),
            &request["input"],
        );
        // The workspace asks for its own tools where its rules say so.
        if self.is_ours(tool) {
            return out.write(decided(id, Ok(input)));
        }
        // The use of the tool that waits for this, whose end comes later.
        let ask = request["tool_use_id"]
            .as_str()
            .or(id.as_str())
            .unwrap_or_default()
            .to_owned();
        let ask = drive::unlike(&self.asked, ask);
        let path = input["file_path"].as_str().unwrap_or_default();
        let command = input["command"].as_str().unwrap_or_default();
        if self.task.terminal {
            let (act, title) = described(tool, input);
            if act == Act::Command && !shows(command) {
                return out.write(decided(id, Err(drive::UNREAD)));
            }
            self.asked.insert(ask.clone(), line.clone());
            if act == Act::Command {
                return out.tell(drive::command(ask, command, true));
            }
            let detail = match act {
                Act::Edit => Some(changed(input))
                    .filter(|text| !text.is_empty())
                    .or_else(|| printed_whole(input)),
                // A search says where it looks beside what it looks for.
                Act::Read if tool == "Read" => None,
                Act::Read | Act::Other => printed_whole(input),
                _ => None,
            };
            return out.tell(Event::Ask {
                id: ask,
                act,
                title,
                detail,
                outside: false,
            });
        }
        // Any other value than a clear no is a wish to leave the sandbox.
        let outside = !matches!(
            input["dangerouslyDisableSandbox"],
            Value::Null | Value::Bool(false)
        );
        let no = if tool == SHELL {
            match (outside, self.task.commands, self.task.outside) {
                (true, _, false) => {
                    Some("Commands do not leave the sandbox here. The person was not asked.")
                }
                (false, false, _) => Some(
                    "Only a command outside the sandbox can be asked for here, for what needs the network or a \
                     sign-in of this computer. The person was not asked.",
                ),
                _ if !shows(command) => Some(drive::UNREAD),
                _ => None,
            }
        } else {
            let may = self.task.changes
                && WRITES.contains(&tool)
                && lies_in(&self.folder, Path::new(path));
            (!may).then_some("This is not allowed here. The person was not asked.")
        };
        if let Some(no) = no {
            return out.write(decided(id, Err(no)));
        }
        self.asked.insert(ask.clone(), line.clone());
        if tool == SHELL {
            return out.tell(drive::command(ask, command, outside));
        }
        let (act, title) = described(tool, input);
        out.tell(Event::Ask {
            id: ask,
            act,
            title,
            detail: Some(changed(input)),
            outside: false,
        });
    }
}

/// The answer to a question of the program: what it wanted to do, or why not.
fn decided(id: &Value, allowed: Result<&Value, &str>) -> Value {
    let decision = match allowed {
        Ok(input) => json!({ "behavior": "allow", "updatedInput": input }),
        Err(why) => json!({ "behavior": "deny", "message": why }),
    };
    json!({
        "type": "control_response",
        "response": { "subtype": "success", "request_id": id, "response": decision },
    })
}

fn described(tool: &str, input: &Value) -> (Act, String) {
    let word = |name: &str| input[name].as_str().unwrap_or_default().to_owned();
    match tool {
        "Read" => (Act::Read, word("file_path")),
        "Glob" | "Grep" => (Act::Read, word("pattern")),
        "Edit" | "Write" => (Act::Edit, word("file_path")),
        "NotebookEdit" => (Act::Edit, word("notebook_path")),
        SHELL | "PowerShell" => (Act::Command, word("command")),
        "WebFetch" => (Act::Fetch, word("url")),
        "WebSearch" => (Act::Fetch, word("query")),
        // The person's own servers and helpers.
        other => match other
            .strip_prefix("mcp__")
            .and_then(|name| name.split_once("__"))
        {
            Some((server, tool)) => (Act::Other, format!("{server}: {tool}")),
            None => match word("description") {
                about if about.is_empty() => (Act::Other, other.into()),
                about => (Act::Other, format!("{other}: {about}")),
            },
        },
    }
}

/// A change as lines with their signs.
fn changed(input: &Value) -> String {
    let lines = |name: &str, sign: char| {
        let text = input[name].as_str().unwrap_or_default();
        text.lines()
            .map(|line| format!("{sign}{line}"))
            .collect::<Vec<_>>()
    };
    let mut all = lines("old_string", '-');
    all.extend(lines("new_string", '+'));
    all.extend(lines("content", '+'));
    all.join("\n")
}

impl Talk for Claude {
    fn begin(&mut self, out: &mut Out) {
        out.write(control("hello", json!({ "subtype": "initialize" })));
    }

    fn hear(&mut self, line: Value, out: &mut Out) {
        match line["type"].as_str() {
            Some("control_response") if answers(&line, "hello") => {
                if line["response"]["subtype"] != "success" {
                    return out.done(End::Failed(Reason::Broke));
                }
                match &self.tools {
                    // Told over the lines, and not in an argument that others on this computer can read.
                    Some(address) => out.write(control(
                        "tools",
                        json!({
                            "subtype": "mcp_set_servers",
                            "servers": { tools::NAME: { "type": "http", "url": address } },
                        }),
                    )),
                    None => self.say(out),
                }
            }
            Some("control_response") if answers(&line, "tools") => {
                let failed = line["response"]["response"]["errors"].as_object();
                if line["response"]["subtype"] != "success"
                    || failed.is_some_and(|all| !all.is_empty())
                {
                    return out.done(End::Failed(Reason::Broke));
                }
                self.say(out);
            }
            Some("control_request") => self.wants(&line, out),
            Some("system") if line["subtype"] == "init" => self.begins(&line, out),
            // What a helper of its own says is not the answer.
            Some("stream_event" | "assistant" | "user")
                if !line["parent_tool_use_id"].is_null() => {}
            Some("stream_event") => self.piece(&line["event"], out),
            Some("assistant") => self.said(&line, out),
            Some("user") => self.ended(&line, out),
            // What was added while it worked has its own end.
            Some("result")
                if line["queued_turn_count"]
                    .as_u64()
                    .is_some_and(|left| left > 0) => {}
            Some("result") => {
                let answer = line["result"]
                    .as_str()
                    .filter(|said| !said.trim().is_empty());
                let last = std::mem::take(&mut self.answer);
                let answer = answer.map_or(last, str::to_owned);
                let forgot = line["errors"].to_string().contains(FORGOT);
                out.done(match self.refused.take() {
                    Some(reason) => End::Failed(reason),
                    None if forgot => End::Failed(Reason::Forgot),
                    None if line["is_error"] == json!(true) => End::Failed(drive::reason(&answer)),
                    None => End::Done(answer),
                });
            }
            _ => {}
        }
    }

    fn answer(&mut self, id: &str, allow: bool, out: &mut Out) {
        if let Some(line) = self.asked.remove(id) {
            let input = &line["request"]["input"];
            // What a helper of its own runs ends without a word of it here.
            let is_known = self
                .steps
                .get(id)
                .is_some_and(|(act, _)| *act == Act::Command);
            if allow && is_known {
                self.running.insert(id.into());
            }
            out.write(decided(
                &line["request_id"],
                if allow { Ok(input) } else { Err(NO) },
            ));
        }
    }

    fn steer(&mut self, text: &str, out: &mut Out) {
        if !self.working {
            self.task.prompt += &format!("\n\n{text}");
            return;
        }
        out.write(json!({
            "type": "user", "message": { "role": "user", "content": text }, "parent_tool_use_id": null,
        }));
    }

    fn cancel(&mut self, out: &mut Out) {
        for (_, line) in self.asked.drain() {
            out.write(decided(&line["request_id"], Err(NO)));
        }
        if self.working {
            out.write(control("stop", json!({ "subtype": "interrupt" })));
        } else {
            out.done(End::Cancelled);
        }
    }

    fn runs(&self) -> bool {
        !self.running.is_empty() || self.task.terminal && !self.steps.is_empty()
    }

    fn broke(&self, last: &str) -> Reason {
        if last.contains(FORGOT) {
            Reason::Forgot
        } else {
            drive::reason(last)
        }
    }
}
