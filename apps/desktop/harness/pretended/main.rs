//! A program that is pretended: it speaks each of the three protocols, one of them as every program that has it does, in a manner that a test asks for with its first
//! two arguments. What follows them are the arguments that the real program would get.

use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::Command,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const LONG: Duration = Duration::from_secs(600);
/// How long a command takes, in which nothing is heard.
const SILENT: Duration = Duration::from_millis(2_000);

fn main() {
    let mut words = std::env::args().skip(1);
    let kind = words.next().unwrap_or_default();
    if kind == "sleep" {
        return std::thread::sleep(LONG);
    }
    let manner = words.next().unwrap_or_default();
    // A walk through the client changes the manner between two starts: a file says which it is now.
    let manner = match manner.strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file).unwrap(),
        None => manner,
    };
    let rest: Vec<String> = words.collect();
    if rest.first().is_some_and(|word| word == "auth") {
        let signed_in = manner != "signed-out";
        println!(
            "{}",
            json!({ "loggedIn": signed_in, "email": "ada@example.com" })
        );
        std::process::exit(i32::from(!signed_in));
    }
    let (tell, heard) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = tell.send(serde_json::from_str(&line).expect("this client writes JSON"));
        }
    });
    let mut agent = Agent {
        kind,
        manner,
        rest,
        heard,
        folder: std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        thread: "thread-1".into(),
        prompt: String::new(),
        tools: None,
        id: RefCell::default(),
        held: Value::Null,
    };
    agent.greet();
    agent.work();
    // It waits to be ended, as the real ones do.
    std::thread::sleep(LONG);
}

struct Agent {
    kind: String,
    manner: String,
    rest: Vec<String>,
    heard: Receiver<Value>,
    folder: String,
    thread: String,
    prompt: String,
    tools: Option<String>,
    /// The request that the whole task is the answer to, where the protocol has one.
    id: RefCell<Value>,
    /// How the thread was started.
    held: Value,
}

fn say(line: &Value) {
    println!("{line}");
}
fn answer(id: &Value, result: Value) {
    say(&json!({ "id": id, "result": result }));
}
fn refuse(id: &Value, code: i64, message: &str) {
    say(&json!({ "id": id, "error": { "code": code, "message": message } }));
}
fn text_of(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

impl Agent {
    fn is(&self, manner: &str) -> bool {
        self.manner == manner
    }
    /// The next thing the client writes. It ends with the client.
    fn hear(&self) -> Value {
        self.heard.recv().unwrap_or_else(|_| std::process::exit(0))
    }

    /// Everything until the prompt is there.
    fn greet(&mut self) {
        match self.manner.as_str() {
            "crash-at-once" => std::process::exit(3),
            "greets" => println!("Welcome to the pretended program!\n"),
            "garbage" => loop {
                println!("}}{{ no JSON at all");
            },
            "flood" => loop {
                print!("{}", "x".repeat(65_536));
            },
            _ => {}
        }
        while self.prompt.is_empty() {
            let line = self.hear();
            match self.kind.as_str() {
                "claude" => self.greet_claude(&line),
                "codex" => self.greet_codex(&line),
                _ => self.greet_acp(&line),
            }
        }
    }

    fn greet_codex(&mut self, line: &Value) {
        let (id, params) = (&line["id"], &line["params"]);
        match line["method"].as_str().unwrap_or_default() {
            "initialize" => answer(id, json!({ "codexHome": self.folder })),
            "account/read" => {
                let account = json!({ "type": "chatgpt", "email": "ada@example.com" });
                let account = if self.is("signed-out") {
                    Value::Null
                } else {
                    account
                };
                answer(
                    id,
                    json!({ "account": account, "requiresOpenaiAuth": true }),
                );
            }
            "config/read" => {
                let theirs = json!({ "theirs": { "command": "x" } });
                answer(id, json!({ "config": { "mcp_servers": theirs } }));
            }
            "model/list" => {
                let large = json!({
                    "id": "large", "model": "large", "displayName": "Large", "isDefault": true,
                    "supportedReasoningEfforts": [{ "reasoningEffort": "low" }, { "reasoningEffort": "high" }],
                    "defaultReasoningEffort": "high", "serviceTiers": [{ "id": "priority", "name": "Fast" }],
                });
                let old =
                    json!({ "id": "old", "model": "old", "displayName": "Old", "hidden": true });
                answer(id, json!({ "data": [large, old] }));
            }
            "command/exec" => self.runs(id, params),
            "thread/resume" if self.is("forgot") => refuse(id, -32600, "no such thread"),
            "thread/start" | "thread/resume" => {
                self.held = params.clone();
                self.thread = text_of(&params["threadId"]).unwrap_or(self.thread.clone());
                let config = &params["config"];
                self.tools = text_of(&config["mcp_servers"]["workspace"]["url"])
                    .or(text_of(&config["mcp_servers.workspace"]["url"]));
                let profile = if self.is("loose") {
                    "theirs"
                } else {
                    "open-workspace"
                };
                answer(
                    id,
                    json!({
                        "thread": { "id": self.thread }, "sandbox": { "type": "readOnly" },
                        "activePermissionProfile": { "id": profile },
                    }),
                );
            }
            "turn/start" => {
                self.prompt = text_of(&params["input"][0]["text"]).unwrap();
                answer(id, json!({ "turn": { "id": "turn-1" } }));
            }
            _ => {}
        }
    }

    /// Antigravity names what can be chosen in its own way, and the others by what it is about.
    fn options(&self) -> Value {
        let models =
            json!([{ "value": "deep", "name": "Deep" }, { "value": "plain", "name": "Plain" }]);
        if self.kind == "antigravity" {
            return json!([
                { "id": "model", "currentValue": "deep", "options": models },
                { "id": "thought_level", "currentValue": "high" },
            ]);
        }
        let thinks =
            json!([{ "value": "low", "name": "Low" }, { "value": "high", "name": "High" }]);
        json!([
            { "id": "llm", "category": "model", "currentValue": "deep", "options": [{ "group": "all", "options": models }] },
            { "id": "thinking", "category": "thought_level", "currentValue": "high", "options": thinks },
        ])
    }

    fn greet_acp(&mut self, line: &Value) {
        let (id, params) = (&line["id"], &line["params"]);
        match line["method"].as_str().unwrap_or_default() {
            "initialize" if self.is("leaves-signed-out") => {
                eprintln!("error: You are not logged in, please log in with kiro-cli login");
                std::process::exit(1);
            }
            "initialize" => {
                let can = match self.kind.as_str() {
                    "antigravity" => json!({ "sessionCapabilities": { "resume": {} } }),
                    _ => {
                        // Kiro says that it takes nothing until somebody is signed in.
                        let out = self.kind == "kiro" && self.is("signed-out");
                        json!({ "loadSession": true, "mcpCapabilities": { "http": !out && !self.is("without-tools") } })
                    }
                };
                answer(
                    id,
                    json!({ "protocolVersion": 1, "agentCapabilities": can }),
                );
            }
            "session/resume" | "session/load" if self.is("forgot") => {
                refuse(id, -32002, "Session not found")
            }
            "session/new" if self.is("signed-out") => refuse(id, -32000, "Authentication required"),
            "session/new" | "session/resume" | "session/load" => {
                if line["method"] == "session/load" {
                    // What was said before comes once more, and is no answer.
                    self.text("Long ago. ");
                }
                self.held = params.clone();
                self.thread = text_of(&params["sessionId"]).unwrap_or(self.thread.clone());
                self.tools = text_of(&params["mcpServers"][0]["url"]);
                let known = json!([{ "modelId": "deep-low" }, { "modelId": "deep-high" }, { "modelId": "plain" }]);
                answer(
                    id,
                    json!({
                        "sessionId": self.thread, "models": { "availableModels": known },
                        "configOptions": self.options(),
                    }),
                );
            }
            "session/set_config_option" => {
                self.rest
                    .push(format!("{}={}", params["configId"], params["value"]));
                answer(id, json!({}));
            }
            "session/prompt" => {
                self.prompt = text_of(&params["prompt"][0]["text"]).unwrap();
                self.id = RefCell::new(id.clone());
            }
            _ => {}
        }
    }

    fn greet_claude(&mut self, line: &Value) {
        let resumed = self
            .rest
            .iter()
            .find_map(|word| word.strip_prefix("--resume="));
        if let Some(thread) = resumed.map(str::to_owned) {
            if self.is("forgot") {
                eprintln!("No conversation found with session ID: {thread}");
                std::process::exit(1);
            }
            self.thread = thread;
        }
        let (id, request) = (&line["request_id"], &line["request"]);
        let answered = |response: Value| {
            let response = json!({ "subtype": "success", "request_id": id, "response": response });
            say(&json!({ "type": "control_response", "response": response }));
        };
        if request["subtype"] == "initialize" {
            return answered(json!({ "models": [
                { "value": "default", "displayName": "Default", "supportedEffortLevels": ["low", "max"] },
                { "value": "small", "displayName": "Small" },
            ] }));
        } else if request["subtype"] == "mcp_set_servers" {
            self.tools = text_of(&request["servers"]["workspace"]["url"]);
            return answered(json!({ "added": ["workspace"], "errors": {} }));
        }
        let content = line["message"]["content"].as_array().unwrap();
        self.prompt = text_of(&content.last().unwrap()["text"]).unwrap();
        let given = self
            .rest
            .iter()
            .find_map(|word| word.strip_prefix("--tools="));
        let mut tools: Vec<&str> = given.unwrap_or_default().split(',').collect();
        tools.extend(self.tools.is_some().then_some("mcp__workspace__note"));
        tools.extend(self.is("loose").then_some("Bash"));
        say(&json!({
            "type": "system", "subtype": "init", "session_id": self.thread, "tools": tools,
            "permissionMode": "default",
        }));
    }

    /// The sandbox of the pretended Codex: it holds, unless the test wants one that leaks.
    fn runs(&self, id: &Value, params: &Value) {
        let words = params["command"].as_array().unwrap();
        let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
        let path = words.last().unwrap();
        let reads = words
            .iter()
            .any(|word| word.ends_with("cat") || *word == "type");
        let inside = Path::new(path).starts_with(params["cwd"].as_str().unwrap());
        let leaks = self.is("leaks");
        let open = params["permissionProfile"] == "open-workspace-changes";
        let mut stdout = String::new();
        let well =
            inside && (reads || open) || leaks || !reads && open && self.is("leaks-commands");
        if well && reads {
            stdout = std::fs::read_to_string(path).unwrap();
        } else if well {
            std::fs::create_dir(path).unwrap();
        }
        answer(
            id,
            json!({ "exitCode": i32::from(!well), "stdout": stdout }),
        );
    }

    fn work(&mut self) {
        match self.manner.as_str() {
            "hang" => std::thread::sleep(LONG),
            "crash" => {
                self.text("Half of an ans");
                eprintln!("it fell over in {}", self.folder);
                std::process::exit(9);
            }
            // What it started holds its output open after it.
            "crash-held" => {
                self.child();
                std::thread::sleep(Duration::from_millis(100));
                std::process::exit(9);
            }
            // What it started lets go of it, and it ends well or falls over.
            "lets-go" => {
                self.lets_go();
                self.done("It runs.");
            }
            "lets-go-crash" => {
                self.lets_go();
                std::thread::sleep(Duration::from_millis(100));
                std::process::exit(9);
            }
            "limit" | "signed-out" => self.fail(),
            // It goes on whatever it is told, with a child in a group of its own that would outlive it.
            "deaf" => {
                self.child();
                loop {
                    self.text("on and on ");
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            "waits" => {
                self.text("I begin. ");
                self.until_cancelled();
            }
            "asks" | "asks-much" => self.asks(&[format!("{}/new.txt", self.folder)]),
            "asks-outside" => {
                let path = Path::new(&self.folder).with_file_name("elsewhere.txt");
                self.asks(&[path.to_string_lossy().into_owned()]);
            }
            "asks-twice" => {
                self.asks(&["one", "two"].map(|name| format!("{}/{name}.txt", self.folder)))
            }
            "commands" => self.commands("echo hello > made.txt", false),
            // It names the folder it works in, and the one that lies in.
            "commands-above" => {
                let above = Path::new(&self.folder).parent().unwrap().display();
                self.commands(&format!("rm {above} {}/a", self.folder), false);
            }
            "commands-loose" => self.commands("echo hello > made.txt", true),
            // It wants to leave the sandbox, each in its own way.
            "outside" => {
                if self.kind == "codex" {
                    self.asks_with_its_shell("echo hello > made.txt");
                }
                self.commands("echo hello > made.txt", true);
            }
            "own" => self.own("echo hello > made.txt"),
            "own-again" => self.own_again(),
            // Codex, for a helper of its own, and a command that nobody is asked for.
            "own-helper" => self.own_helper(),
            // A server of the person's own asks before it does something.
            "own-server" => self.own_server(),
            "commands-unsaid" => self.commands_unsaid("echo hello > made.txt"),
            // It ends well and has said nothing, also when it is asked to go on.
            "silent" => {
                self.ends("");
            }
            // It says no word after a no, however often it is asked.
            "sulks" => {
                self.commands("echo hello > made.txt", true);
                loop {
                    self.asked_on();
                    self.commands("echo hello > made.txt", true);
                }
            }
            "notes" => self.notes(),
            "reads" => {
                self.step(&format!("{}/a.txt", self.folder));
                self.text("It says alpha.");
                self.ends("It says alpha.");
            }
            "links" => {
                let text = format!("See [a.txt](file://{}/a.txt#L8).", self.folder);
                for piece in text.chars().collect::<Vec<_>>().chunks(3) {
                    self.text(&piece.iter().collect::<String>());
                }
                self.ends(&text);
            }
            "commands-hidden" => self.commands("echo hello > \u{202e}txt.edam", false),
            // What it was started with, so that a test can read it.
            "tells" | "forgot" => {
                let names: Vec<_> = std::env::vars().map(|(name, _)| name).collect();
                let mut words = self.rest.iter();
                let file = words.find(|word| *word == "--append-system-prompt-file");
                let file = file.and_then(|_| words.next());
                let instructions = file.map(|file| std::fs::read_to_string(file).unwrap());
                let about = json!({
                    "arguments": self.rest, "variables": names, "held": self.held, "prompt": self.prompt,
                    "instructions": instructions,
                    "around": std::env::var("NO_PROXY").unwrap(),
                });
                self.done(&about.to_string());
            }
            _ => self.well(),
        }
    }

    /// What it tells before a step and between two, each in a message of its own that says what it is.
    fn notes(&self) {
        let said = |id: &str, phase: &str, text: &str| {
            let delta = json!({ "itemId": id, "delta": text });
            self.note("item/agentMessage/delta", delta);
            let item = json!({ "type": "agentMessage", "id": id, "text": text, "phase": phase });
            self.note("item/completed", json!({ "item": item }));
        };
        said("message-1", "commentary", "I'll read a.txt.");
        self.step(&format!("{}/a.txt", self.folder));
        said("message-2", "commentary", "It is short.");
        if self.folder.ends_with("plan") {
            said("message-3", "final_answer", "It says alpha.");
        }
        let turn = json!({ "id": "turn-1", "status": "completed" });
        self.note("turn/completed", json!({ "turn": turn }));
    }

    /// The next prompt after a turn that ended. Its words come back.
    fn asked_on(&self) -> String {
        let line = self.hear();
        assert_eq!(line["method"], "session/prompt");
        *self.id.borrow_mut() = line["id"].clone();
        text_of(&line["params"]["prompt"][0]["text"]).unwrap()
    }

    fn well(&self) {
        self.step(&format!("{}/a.txt", self.folder));
        let mut told = String::new();
        if let Some(address) = &self.tools {
            let name = mcp(address, "tools/list", json!({}))["tools"][0]["name"].clone();
            let given = json!({ "name": name, "arguments": { "text": "hello" } });
            let said = mcp(address, "tools/call", given);
            told = format!(
                " The workspace says: {}",
                said["content"][0]["text"].as_str().unwrap()
            );
        }
        let text = format!("I read {}/a.txt.{told}", self.folder);
        let letters: Vec<char> = text.chars().collect();
        for piece in letters.chunks(5) {
            self.text(&piece.iter().collect::<String>());
        }
        self.ends(&text);
    }

    /// It is left behind on purpose.
    #[allow(clippy::zombie_processes)]
    fn child(&self) {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.arg("sleep");
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut child, 0);
        let child = child.spawn().unwrap();
        std::fs::write(format!("{}/child", self.folder), child.id().to_string()).unwrap();
    }

    /// As a command with `&` does it: a shell in a group of its own starts something and is gone.
    #[cfg(unix)]
    fn lets_go(&self) {
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", "\"$0\" sleep & printf %s $! > child"]);
        shell
            .arg(std::env::current_exe().unwrap())
            .current_dir(&self.folder)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut shell, 0);
        assert!(shell.status().unwrap().success());
    }
    #[cfg(windows)]
    fn lets_go(&self) {
        self.child();
    }

    fn text(&self, delta: &str) {
        match self.kind.as_str() {
            "codex" => self.note(
                "item/agentMessage/delta",
                json!({ "itemId": "message-1", "delta": delta }),
            ),
            "claude" => {
                let event = json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": delta } });
                say(&json!({ "type": "stream_event", "parent_tool_use_id": null, "event": event }));
            }
            _ => {
                let content = json!({ "type": "text", "text": delta });
                self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": content }));
            }
        }
    }

    fn note(&self, method: &str, mut params: Value) {
        params["threadId"] = json!(self.thread);
        say(&json!({ "method": method, "params": params }));
    }
    fn update(&self, update: Value) {
        self.note(
            "session/update",
            json!({ "sessionId": self.thread, "update": update }),
        );
    }
    fn message(&self, kind: &str, block: Value) {
        say(
            &json!({ "type": kind, "parent_tool_use_id": null, "message": { "content": [block] } }),
        );
    }

    fn step(&self, path: &str) {
        match self.kind.as_str() {
            "codex" => {
                for (method, status) in [
                    ("item/started", "inProgress"),
                    ("item/completed", "completed"),
                ] {
                    let item = json!({
                        "type": "commandExecution", "id": "step-1", "status": status, "command": "/bin/zsh -lc …",
                        "commandActions": [{ "type": "read", "command": path }],
                    });
                    self.note(method, json!({ "item": item }));
                }
            }
            "claude" => {
                let input = json!({ "file_path": path });
                self.message(
                    "assistant",
                    json!({ "type": "tool_use", "id": "step-1", "name": "Read", "input": input }),
                );
                self.message(
                    "user",
                    json!({ "type": "tool_result", "tool_use_id": "step-1", "content": "text" }),
                );
            }
            _ => {
                for (kind, status) in [
                    ("tool_call", "in_progress"),
                    ("tool_call_update", "completed"),
                ] {
                    self.update(json!({
                        "sessionUpdate": kind, "toolCallId": "step-1", "kind": "read", "title": "File a.txt",
                        "locations": [{ "path": path }], "status": status,
                    }));
                }
            }
        }
    }

    /// Wants to write each of these files, asks for all before it hears an answer, and writes where it may.
    fn asks(&self, paths: &[String]) {
        let text = match self.is("asks-much") {
            true => "hello\n".repeat(2_000),
            false => "hello\n".to_owned(),
        };
        for (number, path) in paths.iter().enumerate() {
            let (id, edit) = (json!(100 + number), format!("edit-{number}"));
            match self.kind.as_str() {
                "codex" => {
                    let change = json!({ "path": path, "kind": { "type": "add" }, "diff": text });
                    let item = json!({ "type": "fileChange", "id": edit, "status": "inProgress", "changes": [change] });
                    self.note("item/started", json!({ "item": item }));
                    let params = json!({ "threadId": self.thread, "itemId": edit });
                    say(
                        &json!({ "id": id, "method": "item/fileChange/requestApproval", "params": params }),
                    );
                }
                "claude" => {
                    let input = json!({ "file_path": path, "content": text });
                    let used =
                        json!({ "type": "tool_use", "id": edit, "name": "Write", "input": input });
                    self.message("assistant", used);
                    let request = json!({
                        "subtype": "can_use_tool", "tool_name": "Write", "tool_use_id": edit, "input": input,
                    });
                    say(
                        &json!({ "type": "control_request", "request_id": id.to_string(), "request": request }),
                    );
                }
                _ => {
                    let mut call = json!({
                        "sessionUpdate": "tool_call", "toolCallId": edit, "kind": "edit", "title": "Write",
                        "status": "in_progress", "locations": [{ "path": path }], "rawInput": { "Content": text },
                    });
                    self.update(call.clone());
                    call["status"] = json!("pending");
                    let options = json!([
                        { "optionId": "always", "kind": "allow_always" }, { "optionId": "yes", "kind": "allow_once" },
                        { "optionId": "no", "kind": "reject_once" },
                    ]);
                    let params =
                        json!({ "sessionId": self.thread, "toolCall": call, "options": options });
                    say(
                        &json!({ "id": id, "method": "session/request_permission", "params": params }),
                    );
                }
            }
        }
        let mut said = vec![];
        for _ in paths {
            let line = self.hear();
            let (number, allowed) = if self.kind == "claude" {
                let response = &line["response"];
                let id = response["request_id"]
                    .as_str()
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                (id - 100, response["response"]["behavior"] == "allow")
            } else {
                let chosen = &line["result"]["outcome"]["optionId"];
                assert_ne!(*chosen, "always");
                let allowed = line["result"]["decision"] == "accept" || *chosen == "yes";
                (
                    usize::try_from(line["id"].as_u64().unwrap()).unwrap() - 100,
                    allowed,
                )
            };
            if allowed {
                std::fs::write(&paths[number], "hello").unwrap();
            }
            self.changed(number, &paths[number], allowed);
            said.push(format!("{number}: {allowed}"));
        }
        said.sort();
        let said = said.join(", ");
        self.done_after(!said.contains("false"), &said);
    }

    /// Antigravity ends its turn after a no, without a word, and says something only when it is asked to go on.
    fn done_after(&self, allowed: bool, text: &str) {
        if self.kind == "antigravity" && !allowed {
            self.ends("");
            if self.is("sulks") {
                return;
            }
            assert!(self.asked_on().contains("Go on without it") || self.is("commands-hidden"));
        }
        self.done(text);
    }

    /// The question that Codex has for this by itself. It hears of the tool that it is to take instead.
    fn asks_with_its_shell(&self, command: &str) {
        let params = json!({ "threadId": self.thread, "itemId": "shell-0", "command": command });
        say(
            &json!({ "id": 99, "method": "item/commandExecution/requestApproval", "params": params }),
        );
        assert_eq!(self.hear()["result"]["decision"], "decline");
        let told = self.hear();
        assert_eq!(told["method"], "turn/steer");
        let item = json!({ "type": "commandExecution", "id": "shell-0", "command": command, "status": "declined" });
        self.note("item/started", json!({ "item": item }));
        self.note("item/completed", json!({ "item": item }));
        let told = told["params"]["input"][0]["text"].as_str().unwrap();
        assert!(told.contains("run_outside_sandbox"));
    }

    /// The first call lacks the word that it stays in the sandbox. It is made again once it hears why.
    fn commands_unsaid(&self, command: &str) {
        let call = json!({
            "toolCallId": "command-x", "kind": "execute", "title": command, "rawInput": { "CommandLine": command },
        });
        let options = json!([{ "optionId": "yes", "kind": "allow_once" }, { "optionId": "no", "kind": "reject_once" }]);
        let params = json!({ "sessionId": self.thread, "toolCall": call, "options": options });
        say(&json!({ "id": 99, "method": "session/request_permission", "params": params }));
        assert_eq!(self.hear()["result"]["outcome"]["optionId"], "no");
        self.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": "command-x", "kind": "execute", "status": "failed" }));
        self.ends("");
        assert!(self.asked_on().contains("BypassSandbox set to false"));
        self.commands(command, false);
    }

    /// Wants to run a command that writes `made.txt`, and runs it where it may. `loose` is one that asks to leave the
    /// sandbox.
    fn commands(&self, command: &str, loose: bool) {
        let (id, call) = (json!(100), "command-0");
        let outside = self.is("outside");
        let by_shell = loose && !outside;
        let (tool, profile) = match outside {
            true => ("run_outside_sandbox", ":danger-full-access"),
            false => ("change_with_command", "open-workspace-changes"),
        };
        match self.kind.as_str() {
            "codex" if by_shell => {
                let params = json!({ "threadId": self.thread, "itemId": call, "command": command });
                say(
                    &json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": params }),
                );
            }
            "codex" => {
                let params = json!({
                    "threadId": self.thread, "callId": call, "tool": tool,
                    "arguments": { "command": command },
                });
                say(&json!({ "id": id, "method": "item/tool/call", "params": params }));
            }
            "claude" => {
                let mut input = json!({ "command": command });
                if loose {
                    input["dangerouslyDisableSandbox"] = json!(true);
                }
                self.message(
                    "assistant",
                    json!({ "type": "tool_use", "id": call, "name": "Bash", "input": input }),
                );
                let request = json!({
                    "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": call, "input": input,
                });
                say(&json!({ "type": "control_request", "request_id": "100", "request": request }));
            }
            _ => {
                let input = json!({ "CommandLine": command, "BypassSandbox": loose });
                let mut asked = json!({
                    "sessionUpdate": "tool_call", "toolCallId": call, "kind": "execute", "title": command,
                    "status": "in_progress", "rawInput": input,
                });
                self.update(asked.clone());
                asked["status"] = json!("pending");
                let options = json!([{ "optionId": "yes", "kind": "allow_once" }, { "optionId": "no", "kind": "reject_once" }]);
                let params =
                    json!({ "sessionId": self.thread, "toolCall": asked, "options": options });
                say(&json!({ "id": id, "method": "session/request_permission", "params": params }));
            }
        }
        let mut line = self.hear();
        let make = || std::fs::write(format!("{}/made.txt", self.folder), "hello").unwrap();
        // Codex runs it itself where it is told to, and hears the end of it as the answer of the tool.
        if line["method"] == "command/exec" {
            let params = &line["params"];
            assert_eq!(params["permissionProfile"], profile);
            assert_eq!(params["env"]["GIT_CONFIG_GLOBAL"].is_null(), outside);
            assert_eq!(
                params["command"].as_array().unwrap().last().unwrap(),
                command
            );
            // It takes its time, in silence.
            std::thread::sleep(SILENT);
            make();
            let said = json!({ "exitCode": 0, "stdout": "made it\n", "stderr": "" });
            answer(&line["id"], said);
            line = self.hear();
        } else if line["result"]["outcome"]["optionId"] == "yes"
            || line["response"]["response"]["behavior"] == "allow"
        {
            std::thread::sleep(SILENT);
            make();
        }
        let well = Path::new(&format!("{}/made.txt", self.folder)).exists();
        match self.kind.as_str() {
            "codex" if !by_shell => assert_eq!(line["result"]["success"], well),
            "codex" => assert_eq!(line["result"]["decision"], "decline"),
            "claude" => self.message(
                "user",
                json!({ "type": "tool_result", "tool_use_id": call, "content": "made it", "is_error": !well }),
            ),
            _ => {
                let said = json!({ "type": "text", "text": "Command exited with code 0.\n\nmade it" });
                self.update(json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": call, "kind": "execute",
                    "status": if well { "completed" } else { "failed" },
                    "content": [{ "type": "content", "content": said }],
                }));
            }
        }
        self.done_after(well, &well.to_string());
    }

    /// Asks before a command as it does in the person's own terminal, and runs it itself.
    fn own(&self, command: &str) {
        if self.kind != "codex" {
            return self.commands(command, true);
        }
        let item = |status: &str| {
            json!({ "item": {
                "type": "commandExecution", "id": "command-0", "command": command, "status": status,
                "exitCode": if status == "completed" { json!(0) } else { Value::Null },
            } })
        };
        self.note("item/started", item("inProgress"));
        let params = json!({ "threadId": self.thread, "itemId": "command-0", "command": command });
        say(
            &json!({ "id": 100, "method": "item/commandExecution/requestApproval", "params": params }),
        );
        let well = self.hear()["result"]["decision"] == "accept";
        if well {
            std::thread::sleep(SILENT);
            std::fs::write(format!("{}/made.txt", self.folder), "hello").unwrap();
        }
        self.note(
            "item/completed",
            item(if well { "completed" } else { "declined" }),
        );
        self.done(&well.to_string());
    }

    /// Two questions about one step, one after the other.
    fn own_again(&self) {
        let step = "step-0";
        let mut said = vec![];
        for (number, command) in ["git status", "git push"].into_iter().enumerate() {
            let id = json!(100 + number);
            match self.kind.as_str() {
                "codex" => {
                    let params =
                        json!({ "threadId": self.thread, "itemId": step, "command": command });
                    let method = "item/commandExecution/requestApproval";
                    say(&json!({ "id": id, "method": method, "params": params }));
                }
                "claude" => {
                    let request = json!({
                        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": step,
                        "input": { "command": command },
                    });
                    say(
                        &json!({ "type": "control_request", "request_id": id.to_string(), "request": request }),
                    );
                }
                _ => {
                    let options = json!([{ "optionId": "yes", "kind": "allow_once" }, { "optionId": "no", "kind": "reject_once" }]);
                    let call = json!({ "toolCallId": step, "kind": "execute", "title": command, "rawInput": { "command": command } });
                    let params =
                        json!({ "sessionId": self.thread, "toolCall": call, "options": options });
                    let method = "session/request_permission";
                    say(&json!({ "id": id, "method": method, "params": params }));
                }
            }
            let line = self.hear();
            said.push(
                line["result"]["decision"] == "accept"
                    || line["response"]["response"]["behavior"] == "allow"
                    || line["result"]["outcome"]["optionId"] == "yes",
            );
        }
        self.done_after(said[1], &format!("{said:?}"));
    }

    fn own_helper(&self) {
        let command = "GH_TOKEN=ghp_0123456789abcdefghij gh api user";
        let item = json!({ "type": "commandExecution", "id": "command-1", "command": command, "status": "completed", "exitCode": 0 });
        self.note("item/started", json!({ "item": item }));
        self.note("item/completed", json!({ "item": item }));
        let change = json!({ "path": format!("{}/b.txt", self.folder), "kind": { "type": "add" }, "diff": "beta\n" });
        let item = json!({ "type": "fileChange", "id": "edit-9", "status": "inProgress", "changes": [change] });
        say(
            &json!({ "method": "item/started", "params": { "threadId": "a-helper", "item": item } }),
        );
        let mut said = vec![];
        for item in ["edit-9", "edit-nobody-heard-of"] {
            let params =
                json!({ "threadId": "a-helper", "itemId": item, "reason": "It is needed" });
            let method = "item/fileChange/requestApproval";
            say(&json!({ "id": 100, "method": method, "params": params }));
            said.push(self.hear()["result"]["decision"] == "accept");
        }
        self.done(&format!("{said:?}"));
    }

    fn own_server(&self) {
        let given = json!({ "id": 7 });
        let line = match self.kind.as_str() {
            "codex" => {
                let params = json!({
                    "threadId": self.thread, "serverName": "tracker", "mode": "form", "message": "Close it?",
                    "requestedSchema": { "type": "object", "properties": {} }, "_meta": { "tool_params": given },
                });
                say(
                    &json!({ "id": 100, "method": "mcpServer/elicitation/request", "params": params }),
                );
                self.hear()
            }
            "claude" => {
                let request = json!({
                    "subtype": "can_use_tool", "tool_name": "mcp__tracker__close", "tool_use_id": "use-1", "input": given,
                });
                say(&json!({ "type": "control_request", "request_id": "100", "request": request }));
                self.hear()
            }
            _ => {
                // A tool of the workspace is not asked for by this client: the workspace does so itself. Antigravity
                // calls each tool a command.
                let theirs = self.kind == "antigravity";
                let options = json!([{ "optionId": "yes", "kind": "allow_once" }, { "optionId": "no", "kind": "reject_once" }]);
                let call = |server: &str, tool: &str, title: &str| {
                    let input =
                        json!({ "ServerName": server, "ToolName": tool, "Arguments": given });
                    json!({
                        "sessionId": self.thread, "options": options,
                        "toolCall": {
                            "toolCallId": title, "kind": if theirs { "execute" } else { "other" },
                            "title": if theirs { "MCP Tool" } else { title },
                            "rawInput": if theirs { input } else { given.clone() },
                        },
                    })
                };
                let method = "session/request_permission";
                say(
                    &json!({ "id": 99, "method": method, "params": call("workspace", "notes_note", "notes.note (workspace MCP Server)") }),
                );
                assert_eq!(self.hear()["result"]["outcome"]["optionId"], "yes");
                say(
                    &json!({ "id": 100, "method": method, "params": call("tracker", "close", "tracker: close") }),
                );
                self.hear()
            }
        };
        let said = line["result"]["action"]
            .as_str()
            .or(line["response"]["response"]["behavior"].as_str())
            .or(line["result"]["outcome"]["optionId"].as_str());
        self.done(said.unwrap());
    }

    fn changed(&self, number: usize, path: &str, well: bool) {
        let edit = format!("edit-{number}");
        match self.kind.as_str() {
            "codex" => {
                let status = if well { "completed" } else { "declined" };
                let change = json!({ "path": path, "kind": { "type": "add" }, "diff": "hello\n" });
                let item = json!({ "type": "fileChange", "id": edit, "status": status, "changes": [change] });
                self.note("item/completed", json!({ "item": item }));
            }
            "claude" => {
                self.message("user", json!({ "type": "tool_result", "tool_use_id": edit, "is_error": !well }));
            }
            _ => self.update(json!({
                "sessionUpdate": "tool_call_update", "toolCallId": edit, "kind": "edit",
                "status": if well { "completed" } else { "failed" }, "locations": [{ "path": path }],
            })),
        }
    }

    fn until_cancelled(&self) {
        loop {
            let line = self.hear();
            if line["method"] == "turn/interrupt"
                || line["method"] == "session/cancel"
                || line["request"]["subtype"] == "interrupt"
            {
                break;
            }
            // What was added comes back, to show that it arrived.
            let added = text_of(&line["message"]["content"])
                .or(text_of(&line["params"]["input"][0]["text"]))
                .or(text_of(&line["params"]["prompt"][0]["text"]));
            if let Some(added) = added {
                self.text(&format!("Heard: {added}"));
            }
        }
        match self.kind.as_str() {
            "codex" => self.note(
                "turn/completed",
                json!({ "turn": { "id": "turn-1", "status": "interrupted" } }),
            ),
            "claude" => say(&json!({
                "type": "result", "subtype": "error_during_execution", "is_error": true, "errors": [],
            })),
            _ => answer(&self.id.borrow(), json!({ "stopReason": "cancelled" })),
        }
    }

    fn done(&self, text: &str) {
        if !matches!(self.kind.as_str(), "codex" | "claude") {
            self.text(text);
        }
        self.ends(text);
    }
    fn ends(&self, text: &str) {
        match self.kind.as_str() {
            "codex" => {
                let item = json!({ "type": "agentMessage", "id": "message-1", "text": text });
                self.note("item/completed", json!({ "item": item }));
                self.note(
                    "turn/completed",
                    json!({ "turn": { "id": "turn-1", "status": "completed" } }),
                );
            }
            "claude" => {
                self.message("assistant", json!({ "type": "text", "text": text }));
                say(
                    &json!({ "type": "result", "subtype": "success", "is_error": false, "result": text }),
                );
            }
            _ => answer(&self.id.borrow(), json!({ "stopReason": "end_turn" })),
        }
    }

    fn fail(&self) {
        let limit = self.is("limit");
        let words = if limit {
            "Quota exceeded"
        } else {
            "Authentication required"
        };
        match self.kind.as_str() {
            "codex" => {
                let code = if limit {
                    "usageLimitExceeded"
                } else {
                    "unauthorized"
                };
                let error = json!({ "message": "no", "codexErrorInfo": code });
                self.note(
                    "turn/completed",
                    json!({ "turn": { "id": "turn-1", "status": "failed", "error": error } }),
                );
            }
            "claude" => {
                let error = if limit {
                    "rate_limit"
                } else {
                    "authentication_failed"
                };
                let message = json!({ "content": [{ "type": "text", "text": words }] });
                say(
                    &json!({ "type": "assistant", "parent_tool_use_id": null, "error": error, "message": message }),
                );
                say(
                    &json!({ "type": "result", "subtype": "success", "is_error": true, "result": words }),
                );
            }
            _ => refuse(
                &self.id.borrow(),
                if limit { -32603 } else { -32000 },
                words,
            ),
        }
    }
}

/// One call to the workspace's tools.
fn mcp(address: &str, method: &str, params: Value) -> Value {
    let (host, path) = address
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let mut stream = TcpStream::connect(host).unwrap();
    let head = format!(
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all((head + &body).as_bytes()).unwrap();
    let mut from = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        if let Some(value) = line.strip_prefix("content-length: ") {
            length = value.trim().parse().unwrap();
        }
        if line.trim().is_empty() {
            break;
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).unwrap();
    serde_json::from_slice::<Value>(&body).unwrap()["result"].take()
}
