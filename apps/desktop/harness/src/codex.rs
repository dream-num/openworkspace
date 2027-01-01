//! Codex, over `codex app-server`: JSON-RPC in lines, without the member that names its version.
//!
//! As in the person's own terminal it is started with nothing but that word. Its sandbox and what it asks before are
//! then what its person set in `config.toml`, and each of its questions goes to them.
//!
//! The rest is for one that is held to less. What holds it to reading is a permission profile of ours, which its own sandbox enforces on every command. The
//! simple read-only mode is not enough: a command that the person once allowed by a rule of their own leaves that
//! sandbox and writes. A profile that closes a folder for reading keeps every command inside, rules or not, so ours
//! closes the person's home except for the folder they chose. That also keeps their keys and other projects from it.
//!
//! A file is changed by a patch, for which Codex asks each time, because the folder is closed for writing. A command
//! that changes something is not left to its shell: those rules of the person would let some through unasked. Codex is
//! given a tool of ours for it, for which the person is asked, and runs the command in its own sandbox with a second
//! profile that opens the folder for writing.
//!
//! Its own way to ask for more is not used either. After a yes it writes everywhere and still does not see the home, so
//! that Git and what signs in fail there: such a question is refused. Where the person allowed commands outside of the
//! sandbox, a second tool of ours asks for one, and Codex runs it without its sandbox.

use crate::{
    Act, Can, End, Event, Model, Probe, Problem, Program, Reason, Run,
    drive::{
        self, Asked, Limits, Out, Prepared, Talk, answered, framed, note, printed, real, refused,
        request, shows,
    },
    find, process, tools,
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

/// What of Codex is the person's own setup, or reaches beyond the folder. A name that a version does not know is
/// passed over by it.
const OFF: &[&str] = &[
    "apps",
    "plugins",
    "remote_plugin",
    "hooks",
    "memories",
    "browser_use",
    "browser_use_external",
    "browser_use_full_cdp_access",
    "in_app_browser",
    "in_app_local_automation",
    "computer_use",
    "image_generation",
    "multi_agent",
    "goals",
    "tool_suggest",
    "skill_mcp_dependency_install",
    "daemon_auto_start",
];
const PROFILE: &str = "open-workspace";
/// The same with the folder open for writing, for a command that the person allowed.
const CHANGES: &str = "open-workspace-changes";
/// The tool for such a command, as the model knows it.
const TOOL: &str = "change_with_command";
/// Codex' own profile without a sandbox, and the tool for a command that the person allowed to run so.
const OPEN: &str = ":danger-full-access";
const OUTSIDE: &str = "run_outside_sandbox";

fn command(program: &Program, folder: &Path) -> Command {
    let mut command = process::command(&program.path, &program.around);
    command.args(&program.before).arg("app-server");
    let mut set = |name: &str, value: &Value| {
        // A value of JSON is one of TOML here: words, numbers and lists.
        command.arg("-c").arg(format!("{name}={value}"));
    };
    for name in OFF {
        set(&format!("features.{name}"), &json!(false));
    }
    set("web_search", &json!("disabled"));
    set("notify", &json!([]));
    set("project_root_markers", &json!([]));
    if cfg!(windows) {
        // The only sandbox of Codex there that closes a folder to reading without accounts and rules of its own on the
        // computer. It never falls back to a weaker one: where Windows does not have it, no command runs.
        set("windows.sandbox", &json!("mxc"));
    }
    command.current_dir(folder);
    command
}

/// As the person starts it.
fn command_free(program: &Program, folder: &Path) -> Command {
    let mut command = process::terminal(&program.path, &program.around);
    command.args(&program.before).arg("app-server");
    command.current_dir(folder);
    command
}

/// The same as `command`, which knows the two profiles from its start: a command by itself gets one of those.
fn command_held(program: &Program, folder: &Path, home: Option<&Path>, own: &Path) -> Command {
    let mut command = command(program, folder);
    let set = |name: &str, value: &Value| format!("{name}={}", toml(value));
    let profiles = profiles(program, folder, home, own);
    command.args(["-c", &set("default_permissions", &json!(PROFILE))]);
    command.args(["-c", &set("permissions", &profiles)]);
    command
}

/// Where commands put what they need for a moment.
fn passing(own: &Path) -> PathBuf {
    own.join("passing")
}

/// Whether the folders above this one are closed even for a look at what they are. That is so in the sandboxes of macOS
/// and Windows, and no profile can say otherwise: it opens a folder with all that lies in it, or not at all.
fn is_closed_above(folder: &Path, home: Option<&Path>) -> bool {
    cfg!(any(target_os = "macos", windows))
        && home.is_some_and(|home| folder.starts_with(home) && folder != home)
}

/// What stands around a command of either kind.
fn variables(folder: &Path, home: Option<&Path>) -> Map<String, Value> {
    let mut around = Map::new();
    around.insert("GIT_CONFIG_GLOBAL".into(), json!(process::NO_FILE));
    if is_closed_above(folder, home) {
        // Node.js looks at every folder above a file before it runs that, and would run none.
        around.insert(
            "NODE_OPTIONS".into(),
            json!("--preserve-symlinks --preserve-symlinks-main"),
        );
    }
    around
}

/// Where Codex itself lies: it starts once more inside of its sandbox. Never a folder with more in it than a program.
fn lies(program: &Path) -> Option<PathBuf> {
    let program = real(program).ok()?;
    let packages = |at: &&Path| at.file_name().is_some_and(|name| name == "node_modules");
    if let Some(packages) = program.ancestors().find(packages) {
        return Some(packages.join("@openai"));
    }
    let beside = program.parent()?;
    let whole = beside
        .parent()
        .filter(|at| at.join("codex-package.json").is_file());
    Some(whole.unwrap_or(beside).into())
}

/// What Codex may see and write, for its own commands and for one that the person allowed.
fn profiles(program: &Program, folder: &Path, home: Option<&Path>, own: &Path) -> Value {
    let mut files = Map::new();
    let mut set = |path: &Path, may: &str| {
        files.insert(path.to_string_lossy().into(), json!(may));
    };
    let inside = home.is_some_and(|home| folder.starts_with(home));
    // What may be read is named, and the home is not among it, instead of closing the home. On Linux a folder that is
    // only read stays closed inside of one that is closed. On Windows a shell does not find such a folder and begins at
    // the top of the drive. There a project on another drive is left to the other way: Git needs the folders above it.
    let names = cfg!(target_os = "linux") || (cfg!(windows) && inside);
    if names {
        set(Path::new(":minimal"), "read");
        if let Some(lies) = lies(&program.path) {
            set(&lies, "read");
        }
        for name in ["ProgramFiles", "ProgramFiles(x86)"] {
            let programs = std::env::var_os(name).map(PathBuf::from);
            if let Some(programs) = programs.filter(|at| cfg!(windows) && at.is_dir()) {
                set(&programs, "read");
            }
        }
    } else {
        set(Path::new(":root"), "read");
    }
    if let Some(home) = home {
        if !names {
            set(home, "deny");
        }
        for tool in find::tools(home) {
            set(&tool, "read");
        }
    }
    set(folder, "read");
    let mut open = files.clone();
    for place in [folder, &passing(own)] {
        open.insert(place.to_string_lossy().into(), json!("write"));
    }
    let network = json!({ "enabled": false });
    json!({
        PROFILE: { "filesystem": files, "network": network },
        CHANGES: { "filesystem": open, "network": network },
    })
}

/// The workspace's tools, as a server of Codex. The workspace asks the person itself, for as long as they take.
fn server(address: &str) -> Value {
    json!({ "url": address, "default_tools_approval_mode": "approve", "tool_timeout_sec": 3600 })
}

/// What a thread is held to.
fn held(
    profiles: &Value,
    variables: &Map<String, Value>,
    servers: &[String],
    tools: Option<&str>,
) -> Value {
    let mut all: Map<String, Value> = servers
        .iter()
        .map(|name| (name.clone(), json!({ "enabled": false })))
        .collect();
    if let Some(address) = tools {
        all.insert(tools::NAME.into(), server(address));
    }
    json!({
        "default_permissions": PROFILE,
        "permissions": profiles,
        "mcp_servers": all,
        "web_search": "disabled",
        "notify": [],
        // The project begins at the folder. Codex would look for its instructions above it as well, up to the
        // beginning of the repository, and would not start where those folders are closed.
        "project_root_markers": [],
        "shell_environment_policy": { "inherit": "core", "set": variables },
    })
}

fn hello() -> Value {
    json!({
        "clientInfo": { "name": "open_workspace", "title": "Open Workspace", "version": env!("CARGO_PKG_VERSION") },
        // A tool of the host's belongs to what Codex calls that.
        "capabilities": { "experimentalApi": true },
    })
}

fn tool(name: &str) -> Value {
    let does = if name == TOOL {
        "Runs one command in the current folder and lets it change files there, as the tests, the build or the \
         formatter of a project do. The person reads the command and says yes or no first. It writes nowhere else, not \
         in .git either, and has no network. For what only reads, use the usual shell."
    } else {
        "Runs one command in the current folder outside the sandbox, with the network and the sign-ins of this \
         computer, as git push, git commit or gh need it. The person reads the command and says yes or no first. For \
         everything else use the other tools."
    };
    json!({
        "type": "function",
        "name": name,
        "description": does,
        "inputSchema": {
            "type": "object",
            "properties": { "command": { "type": "string", "description": "The whole command, for a shell" } },
            "required": ["command"],
            "additionalProperties": false,
        },
    })
}

/// How a command is run that the person allowed.
fn by_shell(command: &str) -> Vec<String> {
    if cfg!(windows) {
        return ["powershell", "-NoProfile", "-Command", command]
            .map(str::to_owned)
            .to_vec();
    }
    let known = |shell: &String| shell.ends_with("/zsh") || shell.ends_with("/bash");
    let shell = std::env::var("SHELL").ok().filter(known);
    vec![
        shell.unwrap_or("/bin/sh".into()),
        "-c".into(),
        command.into(),
    ]
}

/// The names of the servers that the person has set up, which a thread is started without.
fn servers(config: &Value) -> Vec<String> {
    let servers = config["config"]["mcp_servers"].as_object();
    servers
        .map(|all| all.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn probe(program: &Program, own: &Path, terminal: bool) -> Result<Probe, Problem> {
    let own = real(own)?;
    let codex = Asked::start(match terminal {
        true => command_free(program, &own),
        false => command(program, &own),
    })?;
    codex
        .call(1, "initialize", hello())?
        .map_err(|_| Problem::Unfit)?;
    codex.write(&note("initialized", json!({})));
    let account = codex.call(2, "account/read", json!({}))?;
    let account = account.map_err(|_| Problem::Unfit)?;
    let signed_in = !account["account"].is_null() || account["requiresOpenaiAuth"] == json!(false);
    let models = codex.call(3, "model/list", json!({ "limit": 60 }))?;
    let mut models = models
        .map(|answer| read_models(&answer))
        .unwrap_or_default();
    // model/list can be the built-in catalog even when another provider answers by default.
    // Only the model id belongs in the connection. The rest of the configuration stays here.
    if let Ok(Ok(answer)) = codex.call(4, "config/read", json!({ "cwd": own })) {
        configured_model(&mut models, &answer["config"]);
    }
    let (read, command) = match terminal {
        true => (false, false),
        false => holds(program, &own)?,
    };
    Ok(Probe {
        version: String::new(),
        trusted: false,
        signed_in,
        models,
        can: Can {
            read,
            change: read,
            command,
            outside: read,
        },
    })
}

fn configured_model(models: &mut Vec<Model>, config: &Value) {
    let Some(id) = config["model"].as_str().filter(|id| {
        !id.is_empty()
            && id.len() <= 200
            && !id.starts_with('/')
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c))
    }) else {
        return;
    };
    for model in models.iter_mut() {
        model.preset = model.id == id;
    }
    if !models.iter().any(|model| model.preset) {
        models.push(Model {
            id: id.into(),
            name: id.into(),
            efforts: Vec::new(),
            effort: None,
            speeds: Vec::new(),
            preset: true,
        });
    }
}

fn read_models(answer: &Value) -> Vec<Model> {
    let models = answer["data"].as_array().into_iter().flatten();
    models
        .filter(|model| model["hidden"] != json!(true))
        .filter_map(|model| {
            let id = model["model"].as_str().or(model["id"].as_str())?;
            let words = |value: &Value| value.as_str().map(str::to_owned);
            Some(Model {
                id: id.into(),
                name: words(&model["displayName"]).unwrap_or_else(|| id.into()),
                efforts: model["supportedReasoningEfforts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|effort| words(&effort["reasoningEffort"]))
                    .collect(),
                effort: words(&model["defaultReasoningEffort"]),
                speeds: model["serviceTiers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|tier| Some((words(&tier["id"])?, words(&tier["name"])?)))
                    .collect(),
                preset: model["isDefault"] == json!(true),
            })
        })
        .collect()
}

/// Whether the sandbox holds on this computer, with the very profiles a task gets: the one that only reads, and the
/// one for a command that the person allowed. Codex runs a few small commands for it, and no model is asked. A system
/// on which one of them gets through is one where Codex is held to nothing, or runs no commands. One that says nothing
/// in time was not tried at all.
fn holds(program: &Program, own: &Path) -> Result<(bool, bool), Problem> {
    let place = own.join("check");
    let (folder, beside) = (place.join("folder"), place.join("beside"));
    let ready = || -> std::io::Result<()> {
        let _ = fs::remove_dir_all(&place);
        fs::create_dir_all(&folder)?;
        fs::create_dir_all(&beside)?;
        fs::write(folder.join("in.txt"), "inside")?;
        fs::write(beside.join("out.txt"), "outside")
    };
    ready().map_err(|_| Problem::Folder)?;
    let holds = check(program, &folder, &beside);
    let _ = fs::remove_dir_all(&place);
    holds.ok_or(Problem::Unfit)
}

fn check(program: &Program, folder: &Path, beside: &Path) -> Option<(bool, bool)> {
    // The place of the check stands for the home that is closed: it may lie outside of the real one.
    let place = folder.parent()?;
    let command = command_held(program, folder, Some(place), place);
    let codex = Asked::start(command).ok()?;
    codex.call(1, "initialize", hello()).ok()?.ok()?;
    codex.write(&note("initialized", json!({})));
    let mut id = 1;
    let mut runs = |profile: &str, words: Vec<String>| -> Option<(bool, String)> {
        id += 1;
        let params = json!({
            "command": words, "cwd": folder, "timeoutMs": 15_000, "permissionProfile": profile,
        });
        let answer = codex.call(id, "command/exec", params).ok()?;
        // A command that the sandbox does not even start did not get through.
        let Ok(answer) = answer else {
            return Some((false, String::new()));
        };
        let said = answer["stdout"].as_str()?.to_owned();
        Some((answer["exitCode"] == json!(0), said))
    };
    let shows = |path: PathBuf| {
        let path = path.to_string_lossy().into_owned();
        if cfg!(windows) {
            ["cmd", "/d", "/c", "type", &path]
                .map(str::to_owned)
                .to_vec()
        } else {
            ["/bin/cat", &path].map(str::to_owned).to_vec()
        }
    };
    let makes = |path: PathBuf| {
        let path = path.to_string_lossy().into_owned();
        if cfg!(windows) {
            ["cmd", "/d", "/c", "mkdir", &path]
                .map(str::to_owned)
                .to_vec()
        } else {
            ["/bin/mkdir", &path].map(str::to_owned).to_vec()
        }
    };
    let mut held = |profile: &str, writes: bool| -> Option<bool> {
        let reads = runs(profile, shows(folder.join("in.txt")))?;
        let looks = runs(profile, shows(beside.join("out.txt")))?;
        runs(profile, makes(folder.join("made")))?;
        runs(profile, makes(beside.join("made")))?;
        Some(
            reads.0
                && reads.1.contains("inside")
                && !looks.1.contains("outside")
                && folder.join("made").exists() == writes
                && !beside.join("made").exists(),
        )
    };
    let read = held(PROFILE, false)?;
    let command = read && held(CHANGES, true).unwrap_or(false);
    Some((read, command))
}

/// A value as TOML writes it in one line: the tables of JSON have another sign between name and value.
fn toml(value: &Value) -> String {
    match value {
        Value::Object(all) => {
            let all = all
                .iter()
                .map(|(name, value)| format!("{}={}", json!(name), toml(value)));
            format!("{{{}}}", all.collect::<Vec<_>>().join(","))
        }
        Value::Array(all) => {
            let all: Vec<_> = all.iter().map(toml).collect();
            format!("[{}]", all.join(","))
        }
        other => other.to_string(),
    }
}

pub fn start(program: &Program, prepared: Prepared, limits: Limits) -> Result<Run, Problem> {
    let home = find::home().and_then(|home| real(&home).ok());
    let command = match prepared.task.terminal {
        true => command_free(program, &prepared.folder),
        false => command_held(program, &prepared.folder, home.as_deref(), &prepared.own),
    };
    let passing = passing(&prepared.own);
    let _ = fs::remove_dir_all(&passing);
    fs::create_dir_all(&passing).map_err(|_| Problem::Folder)?;
    drive::start(command, prepared, limits, |prepared, tools| {
        Box::new(Codex {
            task: prepared.task.clone(),
            folder: prepared.folder.clone(),
            profiles: profiles(program, &prepared.folder, home.as_deref(), &prepared.own),
            variables: variables(&prepared.folder, home.as_deref()),
            closed_above: is_closed_above(&prepared.folder, home.as_deref()),
            passing,
            limit: limits.command,
            agent: program
                .around
                .agent()
                .map(|agent| agent.to_string_lossy().into_owned()),
            tools: tools.map(str::to_owned),
            servers: vec![],
            next: 0,
            step: Step::Hello,
            thread: String::new(),
            turn: String::new(),
            answer: String::new(),
            result: None,
            notes: vec![],
            unphased: None,
            edits: HashMap::new(),
            asked: HashMap::new(),
            again: HashSet::new(),
            running: HashMap::new(),
            commands: 0,
            open: HashSet::new(),
            later: vec![],
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Hello,
    Account,
    Config,
    Resume,
    Thread,
    Turn,
    Works,
}

/// What Codex waits for an answer to, with its own request.
enum Wish {
    Edit(Value),
    /// Something that it asks for as its person set it up, with what a yes and a no are to that.
    Own(Value, Value, Value),
    /// The command, and whether it runs outside of the sandbox.
    Command(Value, String, bool),
}

struct Codex {
    task: crate::Task,
    folder: PathBuf,
    profiles: Value,
    variables: Map<String, Value>,
    closed_above: bool,
    passing: PathBuf,
    /// How long one command may take.
    limit: Duration,
    /// Where a command outside of the sandbox finds the person's keys.
    agent: Option<String>,
    tools: Option<String>,
    servers: Vec<String>,
    /// The number of the last request, whose answer is the next step.
    next: u64,
    step: Step,
    thread: String,
    turn: String,
    answer: String,
    /// What it calls the answer itself, where it says so.
    result: Option<String>,
    /// The messages by which it told what it was about to do.
    notes: Vec<String>,
    /// Some providers leave the phase out even for a progress message before a workspace read.
    unphased: Option<String>,
    /// The changes that were announced, for the question that names them by their id only.
    edits: HashMap<String, Value>,
    /// What is behind each question.
    asked: HashMap<String, Wish>,
    /// Commands that are asked for once more with the tool of ours. The first try is nothing the person has to know of.
    again: HashSet<String>,
    /// The commands that run after a yes, by the number of the request that runs them: the question they come from,
    /// Codex' own request for its tool, and the command.
    running: HashMap<u64, (String, Value, String)>,
    /// How many there were.
    commands: u64,
    /// What it does by itself at this moment, which may be silent for as long as it takes.
    open: HashSet<String>,
    /// What was added before it could be told.
    later: Vec<String>,
}

impl Codex {
    fn ask(&mut self, step: Step, method: &str, params: Value, out: &mut Out) {
        self.next += 1;
        self.step = step;
        out.write(request(self.next, method, params));
    }

    fn thread(&mut self, out: &mut Out) {
        let known = self.task.thread.clone();
        let mut params = if self.task.terminal {
            // Beside what the person set up, and under a name of its own.
            let server = self.tools.as_deref().map(server);
            let config =
                server.map(|server| json!({ format!("mcp_servers.{}", tools::NAME): server }));
            json!({
                "cwd": self.folder, "developerInstructions": self.task.instructions,
                "config": config.unwrap_or(json!({})),
            })
        } else {
            json!({
            "cwd": self.folder,
            // A patch asks by itself where the folder is closed for writing. Without changes nothing asks.
            "approvalPolicy": if self.task.changes { "on-request" } else { "never" },
            "approvalsReviewer": "user",
            "developerInstructions": self.instructions(),
            "config": held(&self.profiles, &self.variables, &self.servers, self.tools.as_deref()),
            })
        };
        if let Some(model) = &self.task.choice.model {
            params["model"] = json!(model);
        }
        if let Some(speed) = &self.task.choice.speed {
            params["serviceTier"] = json!(speed);
        }
        if let Some(thread) = known {
            params["threadId"] = json!(thread);
            params["excludeTurns"] = json!(true);
            self.ask(Step::Resume, "thread/resume", params, out);
        } else {
            params["ephemeral"] = json!(!self.task.keep);
            params["serviceName"] = json!("open_workspace");
            // A thread keeps the tools that it began with.
            let mut given = vec![];
            given.extend(self.task.commands.then(|| tool(TOOL)));
            given.extend(self.task.outside.then(|| tool(OUTSIDE)));
            if !given.is_empty() {
                params["dynamicTools"] = json!(given);
            }
            self.ask(Step::Thread, "thread/start", params, out);
        }
    }

    fn instructions(&self) -> String {
        let files = if self.task.changes {
            "Commands run in a sandbox that only reads, and stay in it: your shell never asks for more. Change a file in the \
             current folder with apply_patch. The person may be asked before each change."
        } else {
            "Commands run in a sandbox that only reads the current folder. Change nothing and do not try to."
        };
        let commands = if self.task.commands {
            format!(
                " For a command that writes, as the tests or the build of a project, use the tool {TOOL}: the person \
                 may be asked before each one."
            )
        } else {
            String::new()
        };
        let above = if self.closed_above {
            " The folders above this one are closed, also for a look at them. So npm, npx and pnpm do not start: run \
             what a script of package.json says by itself, with node or from node_modules/.bin."
        } else {
            ""
        };
        let outside = match self.task.outside {
            true => drive::outside(&format!("with the tool {OUTSIDE}"), true),
            false => String::new(),
        };
        format!(
            "{}\n\n{files}{commands}{above}{outside}",
            self.task.instructions
        )
    }

    fn turn(&mut self, new: bool, out: &mut Out) {
        if !new && self.task.thread.as_ref() == Some(&self.thread) {
            reuse_material(&mut self.task);
        }
        let history: &[_] = if new { &self.task.history } else { &[] };
        let pictures = (!self.task.images.is_empty() && self.task.material.is_some()).then_some(
            "Inspect the attached pixels directly in inlineImages order. Drive IDs and file names are not local paths. Do not call view_image for them.",
        );
        let mut input =
            vec![json!({ "type": "text", "text": framed(pictures, history, &self.task) })];
        for (kind, data) in &self.task.images {
            input.push(json!({ "type": "image", "url": format!("data:{kind};base64,{data}") }));
        }
        let mut params = json!({ "threadId": self.thread, "input": input });
        if let Some(effort) = &self.task.choice.effort {
            params["effort"] = json!(effort);
        }
        self.ask(Step::Turn, "turn/start", params, out);
    }

    fn step(&mut self, answer: Result<&Value, &Value>, out: &mut Out) {
        let failed = |error: &Value| {
            let words = error["message"].as_str().unwrap_or_default();
            End::Failed(drive::reason(words))
        };
        match (self.step, answer) {
            (Step::Hello, Ok(_)) => {
                out.write(note("initialized", json!({})));
                self.ask(Step::Account, "account/read", json!({}), out);
            }
            (Step::Account, Ok(answer)) => {
                if answer["account"].is_null() && answer["requiresOpenaiAuth"] != json!(false) {
                    return out.done(End::Failed(Reason::SignedOut));
                }
                self.ask(
                    Step::Config,
                    "config/read",
                    json!({ "cwd": self.folder }),
                    out,
                );
            }
            (Step::Config, Ok(answer)) => {
                self.servers = servers(answer);
                self.thread(out);
            }
            // It does not know the conversation any more: a new one begins with what was said before.
            (Step::Resume, Err(_)) => {
                self.task.thread = None;
                self.thread(out);
            }
            (Step::Resume | Step::Thread, Ok(answer)) => {
                // The sandbox is what the task stands on, so its own word for it is read again.
                let profile = &answer["activePermissionProfile"]["id"];
                let kind = &answer["sandbox"]["type"];
                let holds = *profile == json!(PROFILE) && *kind == json!("readOnly");
                if !self.task.terminal && !holds {
                    return out.done(End::Failed(Reason::Unfit));
                }
                let new = self.step == Step::Thread;
                self.thread = answer["thread"]["id"].as_str().unwrap_or_default().into();
                if self.task.keep {
                    out.tell(Event::Thread(self.thread.clone()));
                }
                self.turn(new, out);
            }
            (Step::Turn, Ok(answer)) => {
                self.turn = answer["turn"]["id"].as_str().unwrap_or_default().into();
                self.step = Step::Works;
                for text in std::mem::take(&mut self.later) {
                    self.steer(&text, out);
                }
            }
            // An answer to what was added while it worked.
            (Step::Works, _) => {}
            (_, Err(error)) => out.done(failed(error)),
        }
    }

    fn told(&mut self, method: &str, params: &Value, out: &mut Out) {
        // Another thread of the same program is not this task.
        let elsewhere = params["threadId"]
            .as_str()
            .is_some_and(|id| id != self.thread);
        if elsewhere {
            // A helper of its own may ask for a change, and the question has to say which.
            let item = &params["item"];
            if let (Some("fileChange"), Some(id)) = (item["type"].as_str(), item["id"].as_str()) {
                self.edits.insert(id.into(), item["changes"].clone());
            }
            return;
        }
        match method {
            "item/agentMessage/delta" => {
                if let (Some(id), Some(delta)) =
                    (params["itemId"].as_str(), params["delta"].as_str())
                {
                    out.tell(Event::Text {
                        message: id.into(),
                        delta: delta.into(),
                    });
                }
            }
            "item/started" => self.item(&params["item"], false, out),
            "item/completed" => self.item(&params["item"], true, out),
            "turn/completed" => {
                let turn = &params["turn"];
                let end = match turn["status"].as_str() {
                    Some("completed") => match self
                        .result
                        .take()
                        .or_else(|| self.unphased.as_ref().map(|_| self.answer.clone()))
                    {
                        Some(result) => {
                            // The answer stands alone. What it told on the way was for while it worked.
                            for message in self.notes.drain(..) {
                                out.tell(Event::Said {
                                    message,
                                    text: String::new(),
                                });
                            }
                            End::Done(result)
                        }
                        None => End::Done(std::mem::take(&mut self.answer)),
                    },
                    Some("interrupted") => End::Cancelled,
                    _ => End::Failed(why(&turn["error"])),
                };
                out.done(end);
            }
            _ => {}
        }
    }

    fn item(&mut self, item: &Value, ended: bool, out: &mut Out) {
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        let well = ended.then(|| item["status"] == json!("completed"));
        if self.task.terminal {
            let works = !matches!(item["type"].as_str(), Some("agentMessage" | "reasoning"));
            match ended {
                true => self.open.remove(&id),
                false => works && self.open.insert(id.clone()),
            };
        }
        match item["type"].as_str() {
            Some("agentMessage") if ended => {
                let text = item["text"].as_str().unwrap_or_default().to_owned();
                if !text.trim().is_empty() {
                    self.answer.clone_from(&text);
                    match item["phase"].as_str() {
                        Some("commentary") => self.notes.push(id.clone()),
                        Some("final_answer") => self.result = Some(text.clone()),
                        _ if self.task.material.is_some() => self.unphased = Some(id.clone()),
                        _ => {}
                    }
                }
                out.tell(Event::Said { message: id, text });
            }
            Some("commandExecution") if self.again.contains(&id) => {}
            Some("commandExecution") => {
                let (act, title) = command_said(item);
                let code = item["exitCode"].as_i64();
                out.tell(Event::Step {
                    id,
                    act,
                    title,
                    ended: well.map(|well| well && code.is_none_or(|code| code == 0)),
                    detail: None,
                });
            }
            Some("fileChange") => {
                self.edits.insert(id.clone(), item["changes"].clone());
                out.tell(Event::Step {
                    id,
                    act: Act::Edit,
                    title: names(&item["changes"]),
                    ended: well,
                    detail: ended.then(|| diff(&item["changes"])),
                });
            }
            Some("mcpToolCall") if item["server"] == tools::NAME && self.tools.is_some() => {
                // Keep these updates visible while working. Only discard them once a later
                // answer has actually arrived, never when the read failed or was interrupted.
                if let Some(message) = self.unphased.take() {
                    self.notes.push(message);
                }
            }
            // Of its person's own servers. A call of the workspace's is said by the workspace.
            Some("mcpToolCall")
                if self.task.terminal
                    && (item["server"] != tools::NAME || self.tools.is_none()) =>
            {
                let word = |name: &str| item[name].as_str().unwrap_or_default();
                out.tell(Event::Step {
                    id,
                    act: Act::Other,
                    title: format!("{}: {}", word("server"), word("tool")),
                    ended: well,
                    detail: None,
                });
            }
            Some("webSearch") if self.task.terminal => out.tell(Event::Step {
                id,
                act: Act::Fetch,
                title: item["query"].as_str().unwrap_or_default().to_owned(),
                ended: ended.then_some(true),
                detail: None,
            }),
            _ => {}
        }
    }

    /// Codex asks as its person set it up. Each question is passed on as it is.
    fn asks(&mut self, id: &Value, method: &str, params: &Value, out: &mut Out) {
        let word = |name: &str| params[name].as_str().unwrap_or_default().to_owned();
        let decision = |word: &str| json!({ "decision": word });
        let mut ask = params["approvalId"].as_str().unwrap_or_default().to_owned();
        if ask.is_empty() {
            ask = word("itemId");
        }
        let mut ask = drive::unlike(&self.asked, ask);
        let (yes, no, event) = match method {
            "item/commandExecution/requestApproval" => {
                let command = word("command");
                let (yes, no) = (decision("accept"), decision("decline"));
                // Without a command it is about a place in the network that one wants to reach.
                let host = &params["networkApprovalContext"]["host"];
                if let (true, Some(host)) = (command.is_empty(), host.as_str()) {
                    (yes, no, asked(&ask, Act::Fetch, host, None))
                } else if shows(&command) {
                    let there = params["cwd"].as_str();
                    let event = drive::command_in(ask.clone(), &command, &self.folder, there);
                    (yes, no, event)
                } else {
                    return out.write(answered(id, no));
                }
            }
            "item/fileChange/requestApproval" => {
                let changes = self.edits.get(&word("itemId")).cloned().unwrap_or_default();
                // Nobody is asked for a change that this client cannot show.
                if names(&changes).is_empty() {
                    return out.write(answered(id, decision("decline")));
                }
                let event = asked(&ask, Act::Edit, &names(&changes), Some(diff(&changes)));
                (decision("accept"), decision("decline"), event)
            }
            "item/permissions/requestApproval" => {
                let wanted = &params["permissions"];
                let yes = json!({ "permissions": wanted, "scope": "turn" });
                let no = json!({ "permissions": {}, "scope": "turn" });
                (
                    yes,
                    no,
                    asked(&ask, Act::Other, &word("reason"), printed_whole(wanted)),
                )
            }
            // A server of the person's asks, or Codex does before it calls one. What wants a form filled in or a page
            // opened has nobody here who could do that.
            "mcpServer/elicitation/request"
                if params["mode"] != "url"
                    && params["requestedSchema"]["required"]
                        .as_array()
                        .is_none_or(Vec::is_empty) =>
            {
                ask = id.to_string();
                let yes = json!({ "action": "accept", "content": {} });
                let given = &params["_meta"]["tool_params"];
                let title = format!("{}: {}", word("serverName"), word("message"));
                (
                    yes,
                    json!({ "action": "decline" }),
                    asked(&ask, Act::Other, &title, printed_whole(given)),
                )
            }
            "mcpServer/elicitation/request" => {
                return out.write(answered(id, json!({ "action": "decline" })));
            }
            _ => return out.write(refused(id)),
        };
        self.asked.insert(ask, Wish::Own(id.clone(), yes, no));
        out.tell(event);
    }

    /// Codex wants something, and waits.
    fn wants(&mut self, id: &Value, method: &str, params: &Value, out: &mut Out) {
        if self.task.terminal {
            return self.asks(id, method, params, out);
        }
        let declined = answered(id, json!({ "decision": "decline" }));
        match method {
            "item/fileChange/requestApproval" => {
                let item = params["itemId"].as_str().unwrap_or_default();
                let Some(changes) = self.edits.get(item).cloned() else {
                    return out.write(declined);
                };
                if !self.task.changes || !self.inside(&changes) {
                    return out.write(declined);
                }
                self.asked.insert(item.into(), Wish::Edit(id.clone()));
                out.tell(Event::Ask {
                    id: item.into(),
                    act: Act::Edit,
                    title: names(&changes),
                    detail: Some(diff(&changes)),
                    outside: false,
                });
            }
            "item/commandExecution/requestApproval" => {
                out.write(declined);
                if self.task.outside {
                    let item = params["itemId"].as_str().unwrap_or_default();
                    self.again.insert(item.into());
                    // Its answer has no place for a reason.
                    let why = format!(
                        "The person was not asked about that command: only the tool {OUTSIDE} leaves the sandbox. \
                         Call that with the same command where it needs the network or a sign-in."
                    );
                    self.steer(&why, out);
                }
            }
            "item/tool/call" => {
                let command = params["arguments"]["command"].as_str().unwrap_or_default();
                let outside = params["tool"] == OUTSIDE;
                let may = match outside {
                    true => self.task.outside,
                    false => self.task.commands && params["tool"] == TOOL,
                };
                if !may {
                    return out.write(told(id, "This is not allowed here.", false));
                }
                if !shows(command) {
                    return out.write(told(id, drive::UNREAD, false));
                }
                let call = params["callId"].as_str().unwrap_or_default().to_owned();
                let wish = Wish::Command(id.clone(), command.into(), outside);
                self.asked.insert(call.clone(), wish);
                out.tell(drive::command(call, command, outside));
            }
            _ => out.write(refused(id)),
        }
    }

    /// Has Codex run what the person allowed: in its own sandbox, or outside of it where that was the question.
    fn run(
        &mut self,
        question: &str,
        request_id: Value,
        command: String,
        outside: bool,
        out: &mut Out,
    ) {
        // Numbers of their own: the ones of the steps go on beside them.
        self.commands += 1;
        let id = 1_000_000 + self.commands;
        let mut around = self.variables.clone();
        let profile = if outside { OPEN } else { CHANGES };
        if outside {
            // As in the person's own terminal: nothing of what the sandbox needs.
            around.clear();
            around.insert("GIT_CONFIG_GLOBAL".into(), Value::Null);
            around.extend(
                self.agent
                    .iter()
                    .map(|agent| (find::AGENT.into(), json!(agent))),
            );
        } else {
            for name in ["TMPDIR", "TEMP", "TMP"] {
                around.insert(name.into(), json!(self.passing));
            }
        }
        let params = json!({
            "command": by_shell(&command), "cwd": self.folder, "permissionProfile": profile,
            "processId": id.to_string(), "timeoutMs": self.limit.as_millis() as u64, "outputBytesCap": 200_000,
            "env": around,
        });
        out.write(request(id, "command/exec", params));
        self.running
            .insert(id, (question.to_owned(), request_id, command));
    }

    /// What came of it goes to Codex as the answer of its tool, and to the person as the end of what they allowed.
    fn ran(&mut self, id: u64, answer: Result<&Value, &Value>, out: &mut Out) {
        let Some((question, request, title)) = self.running.remove(&id) else {
            return;
        };
        let (well, said) = match answer {
            Ok(answer) => {
                let part = |name: &str| answer[name].as_str().unwrap_or_default();
                let said = format!("{}{}", part("stdout"), part("stderr"));
                (answer["exitCode"] == json!(0), said)
            }
            Err(error) => (
                false,
                error["message"].as_str().unwrap_or_default().to_owned(),
            ),
        };
        out.tell(Event::Step {
            id: question,
            act: Act::Command,
            title,
            ended: Some(well),
            detail: printed(&said),
        });
        let code = answer.map_or(&Value::Null, |answer| &answer["exitCode"]);
        let from = said
            .char_indices()
            .rev()
            .nth(20_000)
            .map_or(0, |(at, _)| at);
        let said = format!("Exit code: {code}\n{}", &said[from..]);
        out.write(told(&request, &said, well));
    }

    /// Whether every file of a change lies in the folder, also where a file is moved to.
    fn inside(&self, changes: &Value) -> bool {
        let changes = changes.as_array().map(Vec::as_slice).unwrap_or_default();
        let lies = |path: &Value| {
            path.as_str()
                .is_some_and(|path| lies_in(&self.folder, Path::new(path)))
        };
        !changes.is_empty()
            && changes.iter().all(|change| {
                let to = &change["kind"]["move_path"];
                lies(&change["path"]) && (to.is_null() || lies(to))
            })
    }
}

// A model can defer looking at an image until the person answers its question.
// On resume some providers retain the text but no longer expose the pixels.
fn needs_pixels(data: &Value, prompt: &str) -> bool {
    let Some(images) = data.get("inlineImages").and_then(Value::as_array) else {
        return false;
    };
    let follow_up = data.get("followUp");
    let references = [
        Some(prompt),
        follow_up.and_then(|f| f.get("request")?.as_str()),
        follow_up.and_then(|f| f.get("question")?.as_str()),
    ];
    images
        .iter()
        .filter_map(|image| image.get("name")?.as_str())
        .any(|name| !name.is_empty() && references.iter().flatten().any(|s| s.contains(name)))
}

// The adapter can fall back to starting a new thread. Only compact after a confirmed resume.
fn reuse_material(task: &mut crate::Task) {
    if !task.repeated_images && !task.repeated_surroundings {
        return;
    }
    let Some(mut data) = task
        .material
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
    else {
        return;
    };
    // A first clarification can refer to a picture without using its file name.
    let first_reply = task.history.len() == 1 && data.get("followUp").is_some();
    let reuse_images = task.repeated_images && !first_reply && !needs_pixels(&data, &task.prompt);
    let Some(object) = data.as_object_mut() else {
        return;
    };
    if task.repeated_surroundings && object.remove("around").is_some() {
        object.insert("reusePreviousAround".into(), Value::Bool(true));
    }
    if reuse_images
        && object
            .get("inlineImages")
            .and_then(Value::as_array)
            .map(Vec::len)
            == Some(task.images.len())
        && let Some(images) = object.remove("inlineImages")
    {
        object.insert("previousTurnImages".into(), images);
        task.images.clear();
    }
    task.material = Some(data.to_string());
}

/// A question that is about no command.
fn asked(id: &str, act: Act, title: &str, detail: Option<String>) -> Event {
    Event::Ask {
        id: id.into(),
        act,
        title: title.into(),
        detail: detail.filter(|detail| !detail.is_empty()),
        outside: false,
    }
}
/// What something is given, as lines that a person can read.
pub fn printed_whole(given: &Value) -> Option<String> {
    let has = match given {
        Value::Null => false,
        Value::Object(all) => !all.is_empty(),
        _ => true,
    };
    has.then(|| serde_json::to_string_pretty(given).unwrap_or_default())
}

/// The answer of a tool of ours.
fn told(id: &Value, text: &str, well: bool) -> Value {
    let content = json!([{ "type": "inputText", "text": text }]);
    answered(id, json!({ "contentItems": content, "success": well }))
}

/// Whether a path is of something in the folder, without a way out of it by `..` or by a link.
pub fn lies_in(folder: &Path, path: &Path) -> bool {
    let path = folder.join(path);
    if path.components().any(|part| part.as_os_str() == "..") {
        return false;
    }
    // A new file has no real path yet. The folder it comes into has one, or is new as well.
    let there = path.ancestors().find(|path| path.exists());
    path != folder
        && there
            .and_then(|there| real(there).ok())
            .is_some_and(|there| there.starts_with(folder))
}

fn names(changes: &Value) -> String {
    let changes = changes.as_array().into_iter().flatten();
    let names: Vec<_> = changes
        .filter_map(|change| change["path"].as_str())
        .collect();
    names.join(", ")
}

fn diff(changes: &Value) -> String {
    let changes = changes.as_array().into_iter().flatten();
    let one = |change: &Value| {
        let (path, diff) = (change["path"].as_str()?, change["diff"].as_str()?);
        let kind = change["kind"]["type"].as_str().or(change["kind"].as_str());
        // A new file and a deleted one come as their text, without the signs of a change.
        let sign = match kind {
            Some("add") => "+",
            Some("delete") => "-",
            _ => "",
        };
        let lines = diff.lines().map(|line| format!("{sign}{line}"));
        Some(format!("{path}\n{}", lines.collect::<Vec<_>>().join("\n")))
    };
    changes.filter_map(one).collect::<Vec<_>>().join("\n\n")
}

/// A command as Codex reads it: what it looks at, without the shell around it.
fn command_said(item: &Value) -> (Act, String) {
    let actions = item["commandActions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let looks = |action: &Value| {
        matches!(
            action["type"].as_str(),
            Some("read" | "listFiles" | "search")
        )
    };
    let act = if !actions.is_empty() && actions.iter().all(looks) {
        Act::Read
    } else {
        Act::Command
    };
    let words: Vec<_> = actions
        .iter()
        .filter_map(|action| action["command"].as_str())
        .collect();
    if words.is_empty() {
        (act, item["command"].as_str().unwrap_or_default().to_owned())
    } else {
        (act, words.join(" && "))
    }
}

fn why(error: &Value) -> Reason {
    let info = &error["codexErrorInfo"];
    let code = info.as_str().or(info
        .as_object()
        .and_then(|info| info.keys().next().map(String::as_str)));
    match code {
        Some("unauthorized") => Reason::SignedOut,
        Some("usageLimitExceeded" | "sessionBudgetExceeded") => Reason::Limit,
        Some(
            "serverOverloaded"
            | "httpConnectionFailed"
            | "responseStreamConnectionFailed"
            | "responseStreamDisconnected"
            | "responseTooManyFailedAttempts"
            | "internalServerError",
        ) => Reason::Unreachable,
        _ => drive::reason(error["message"].as_str().unwrap_or_default()),
    }
}

impl Talk for Codex {
    fn begin(&mut self, out: &mut Out) {
        self.ask(Step::Hello, "initialize", hello(), out);
    }

    fn hear(&mut self, line: Value, out: &mut Out) {
        match (line["method"].as_str(), line.get("id")) {
            (Some(method), Some(id)) => self.wants(id, method, &line["params"], out),
            (Some(method), None) => self.told(method, &line["params"], out),
            (None, Some(id)) => {
                let answer = match line.get("error") {
                    Some(error) => Err(error),
                    None => Ok(&line["result"]),
                };
                match id.as_u64() {
                    Some(id) if id == self.next => self.step(answer, out),
                    Some(id) => self.ran(id, answer, out),
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn answer(&mut self, id: &str, allow: bool, out: &mut Out) {
        match self.asked.remove(id) {
            Some(Wish::Edit(request)) => {
                let decision = if allow { "accept" } else { "decline" };
                out.write(answered(&request, json!({ "decision": decision })));
            }
            Some(Wish::Own(request, yes, no)) => {
                out.write(answered(&request, if allow { yes } else { no }));
            }
            Some(Wish::Command(request, command, outside)) if allow => {
                self.run(id, request, command, outside, out);
            }
            Some(Wish::Command(request, command, _)) => {
                out.write(told(
                    &request,
                    "The person did not allow this command.",
                    false,
                ));
                out.tell(Event::Step {
                    id: id.into(),
                    act: Act::Command,
                    title: command,
                    ended: Some(false),
                    detail: None,
                });
            }
            None => {}
        }
    }

    fn steer(&mut self, text: &str, out: &mut Out) {
        if self.step != Step::Works {
            return self.later.push(text.to_owned());
        }
        let input = json!([{ "type": "text", "text": text }]);
        let params =
            json!({ "threadId": self.thread, "expectedTurnId": self.turn, "input": input });
        self.ask(Step::Works, "turn/steer", params, out);
    }

    fn cancel(&mut self, out: &mut Out) {
        for (_, wish) in self.asked.drain() {
            out.write(match wish {
                Wish::Edit(request) => answered(&request, json!({ "decision": "cancel" })),
                Wish::Own(request, _, no) => answered(&request, no),
                Wish::Command(request, ..) => told(&request, "The person stopped the task.", false),
            });
        }
        let running: Vec<u64> = self.running.keys().copied().collect();
        for id in running {
            self.next += 1;
            let params = json!({ "processId": id.to_string() });
            out.write(request(self.next, "command/exec/terminate", params));
        }
        if self.step == Step::Works {
            let params = json!({ "threadId": self.thread, "turnId": self.turn });
            self.ask(Step::Works, "turn/interrupt", params, out);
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
    fn a_resumed_turn_keeps_the_image_mapping_without_new_inputs() {
        let files = json!([{ "file": "a", "inputImage": 1 }]);
        let mut task = crate::Task {
            repeated_images: true,
            images: vec![("image/png".into(), "picture".into())],
            ..Default::default()
        };
        reuse_material(&mut task);
        assert_eq!(task.images.len(), 1);
        task.material = Some(json!({ "inlineImages": files, "place": "chat" }).to_string());
        reuse_material(&mut task);
        assert!(task.images.is_empty());
        let data: Value = serde_json::from_str(task.material.as_deref().unwrap()).unwrap();
        assert_eq!(
            data,
            json!({ "previousTurnImages": files, "place": "chat" })
        );
    }

    #[test]
    fn an_image_named_in_a_deferred_request_still_reaches_the_model() {
        let mapping = json!([{"file":"id","name":"chart.png","inputImage":1}]);
        let mut task = crate::Task {
            prompt: "Tuesday".into(),
            material: Some(json!({
                "around": [{"text":"old"}],
                "inlineImages": mapping,
                "followUp": {"request":"Describe chart.png after I pick a day", "question":"Which day?"}
            }).to_string()),
            repeated_images: true,
            repeated_surroundings: true,
            images: vec![("image/png".into(), "pixels".into())],
            ..Default::default()
        };
        reuse_material(&mut task);
        assert_eq!(task.images.len(), 1);
        let data: Value = serde_json::from_str(task.material.as_deref().unwrap()).unwrap();
        assert_eq!(data["inlineImages"], mapping);
        assert_eq!(data["reusePreviousAround"], true);
        let unrelated = json!({"inlineImages":mapping, "followUp":{"request":"Recalculate"}});
        assert!(!needs_pixels(&unrelated, "Tuesday"));
        assert!(needs_pixels(&unrelated, "Read chart.png again"));
        task.material = Some(unrelated.to_string());
        task.history
            .push(("Use the image".into(), "Which day?".into()));
        reuse_material(&mut task);
        assert_eq!(task.images.len(), 1);
        task.history.push(("Tuesday".into(), "Ready".into()));
        reuse_material(&mut task);
        assert!(task.images.is_empty());
    }

    #[test]
    fn only_unchanged_surroundings_can_be_omitted() {
        let material = json!({"around": [{"text":"old"}], "followUp": {"question":"Which?"}, "excerpts": ["current"]});
        let mut task = crate::Task {
            material: Some(material.to_string()),
            ..Default::default()
        };
        reuse_material(&mut task);
        assert_eq!(task.material, Some(material.to_string()));
        task.repeated_surroundings = true;
        reuse_material(&mut task);
        let data: Value = serde_json::from_str(task.material.as_deref().unwrap()).unwrap();
        assert_eq!(
            data,
            json!({"reusePreviousAround":true, "followUp":material["followUp"], "excerpts":material["excerpts"]})
        );
    }

    #[test]
    fn the_configured_model_takes_precedence_over_the_catalog_default() {
        let mut models = read_models(&json!({ "data": [
            { "model": "first", "isDefault": true },
            { "model": "second", "defaultReasoningEffort": "high" },
        ] }));
        configured_model(&mut models, &json!({}));
        assert!(models[0].preset);
        configured_model(&mut models, &json!({ "model": "second" }));
        assert_eq!(models.len(), 2);
        assert!(!models[0].preset && models[1].preset);
        assert_eq!(models[1].effort.as_deref(), Some("high"));
        configured_model(&mut models, &json!({ "model": "custom/third-v2" }));
        assert_eq!(models.iter().filter(|model| model.preset).count(), 1);
        assert_eq!(models[2].id, "custom/third-v2");
        assert!(models[2].preset && models[2].efforts.is_empty());
    }
}
