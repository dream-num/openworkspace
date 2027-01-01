//! The agent programs that a person has on this computer, as Codex, Claude Code or Gemini CLI, without a window.
//!
//! Each program runs with its own sign-in and its own bill. This crate finds it, asks what it offers, and has it do one
//! task: text goes in, and what it says, does and asks for comes out as [`Event`]s. Which programs there are is
//! [`Kind`], one list. A program runs in one of two ways, [`Task::terminal`]:
//!
//! - **As in the person's own terminal**, which is the usual one. It is started as the person would start it: with their
//!   settings, their servers and skills, the instructions in their projects, and the surroundings of their shell. It
//!   decides by itself what it asks before, as they set it up. What it asks comes out as [`Event::Ask`] and waits for the
//!   answer. This crate adds the workspace's tools and nothing else.
//! - **Held to less**, for who chose that or whose administrator says so. It reads the folder that the person chose, or
//!   also asks before each change of a file there and each command, which runs in the program's own sandbox. Its person's
//!   settings are left out, since they may allow more. Only where that was allowed as well may it ask for a command
//!   outside of the sandbox. What a program cannot be held to on this computer is not offered: [`Can`]. This works for
//!   those that [`Kind::holds`] names.
//!
//! What holds for both:
//!
//! - A program is one of a fixed list, started with fixed arguments. No line for a shell is ever made of a text.
//! - Whether the person is troubled with a question is the workspace's to say. This crate passes each one on, and does
//!   nothing without the answer.
//! - No absolute path and nothing of its sign-in is in what comes out: `tidy`.

mod acp;
mod claude;
mod codex;
mod drive;
mod dsh;
mod find;
mod kinds;
mod process;
pub mod runner;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod tidy;
mod tools;
pub mod work;

pub use drive::{Limits, Run};
pub use find::{Program, computer, folder_fits, look};
pub use kinds::Kind;

use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

/// Why a program cannot be used now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// It is not on this computer.
    Missing,
    /// It has to be signed in first, with [`Kind::sign_in`].
    SignedOut,
    /// It works on another task of the same connection.
    Busy,
    /// The folder is not there, or is one that is never given to a program.
    Folder,
    /// It answered otherwise than its protocol says.
    Unfit,
    /// It started and said nothing in time, as it may the first time after an installation.
    Slow,
    /// It cannot be held to less than it may in the person's own terminal: its sandbox does not close other folders to
    /// it on this computer, or this client does not know how.
    Loose,
}

/// What a program says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub version: String,
    /// Whether it may do more than read, as far as its version goes: [`Program::trusted`].
    pub trusted: bool,
    pub signed_in: bool,
    pub models: Vec<Model>,
    pub can: Can,
}

/// What a program can be held to, as it is on this computer. Nothing of it matters to one that runs as in the terminal,
/// and nothing of it is looked at for that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    /// To read the folder and change nothing. Without it the program is held to nothing at all.
    pub read: bool,
    /// To ask before each change of a file in the folder, and to change nothing else.
    pub change: bool,
    /// To ask before each command that may change something, and to keep it in the folder and off the network.
    pub command: bool,
    /// To ask before each command that leaves its sandbox, and to let none leave it otherwise.
    pub outside: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// Weakest first.
    pub efforts: Vec<String>,
    pub effort: Option<String>,
    /// Other speeds, as the program's own ids and names.
    pub speeds: Vec<(String, String)>,
    /// The one it takes when nothing is chosen.
    pub preset: bool,
}

/// What of a program's models a task takes. What is left out is the program's own default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Task {
    /// The client's own folder for this connection. The program's settings are written there.
    pub own: PathBuf,
    /// What the person chose, or nothing: then the program works in an empty folder.
    pub folder: Option<PathBuf>,
    pub instructions: String,
    pub prompt: String,
    /// What was written around the prompt, as JSON: something to understand it by, and no request itself.
    pub material: Option<String>,
    /// What was said before, for a conversation of which the program keeps no thread: what was asked and answered.
    pub history: Vec<(String, String)>,
    /// Pictures, as their type and their bytes in base64.
    pub images: Vec<(String, String)>,
    /// Only usable after the program confirms it resumed this exact thread.
    pub repeated_images: bool,
    pub repeated_surroundings: bool,
    pub choice: Choice,
    /// Whether it runs as in the person's own terminal. The three below are for one that is held to less.
    pub terminal: bool,
    /// Whether it may ask to change a file of the folder. Otherwise it only reads.
    pub changes: bool,
    /// Whether it may also ask to run a command that changes something there. It needs [`Can::command`].
    pub commands: bool,
    /// Whether it may ask to run a command outside of its sandbox, with the network and the sign-ins of this computer.
    /// It needs [`Can::outside`], and neither of the other two.
    pub outside: bool,
    /// The program's own thread of this conversation, from an earlier [`Event::Thread`].
    pub thread: Option<String>,
    /// Whether the program keeps the thread.
    pub keep: bool,
    /// The workspace's tools. A call comes out as [`Event::Call`] and is answered with [`Run::result`].
    pub tools: Vec<Tool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub input: Value,
    pub read_only: bool,
}

/// What a program does on the computer, in the words of the workspace's contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Command,
    Edit,
    Read,
    Fetch,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The program's own thread, to go on with it later.
    Thread(String),
    /// A piece of a message, and the whole of it once it is complete.
    Text {
        message: String,
        delta: String,
    },
    Said {
        message: String,
        text: String,
    },
    /// Something it does by itself. It comes a second time with whether that went well. A change comes once, at its
    /// end: what is asked before it has the same id.
    Step {
        id: String,
        act: Act,
        title: String,
        ended: Option<bool>,
        detail: Option<String>,
    },
    /// It wants to do something, and waits for [`Run::answer`].
    Ask {
        id: String,
        act: Act,
        title: String,
        detail: Option<String>,
        /// A command that is to run outside of the program's sandbox.
        outside: bool,
    },
    /// It calls a tool of the workspace, and waits for [`Run::result`].
    Call {
        id: String,
        tool: String,
        input: Value,
    },
    /// The last one. The program and everything it started have ended.
    Done(End),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Done(String),
    Cancelled,
    Failed(Reason),
}

/// Why a task came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    SignedOut,
    /// The person's allowance with the program's maker is used up.
    Limit,
    /// Its maker's service was not reached, or is too busy.
    Unreachable,
    /// It said nothing for too long, or took too long.
    TooLong,
    /// It said more than anything reasonable.
    TooMuch,
    /// It ended by itself, or spoke otherwise than its protocol says.
    Broke,
    /// It ended its turn as if all were well, and without a word of an answer.
    Silent,
    /// It has something at hand that it was not given.
    Unfit,
    /// It has no conversation of the thread it was given. The same task without one begins a new one.
    Forgot,
    /// In the program's own words.
    Said(String),
}

/// What it says about itself, as it is started in the `terminal`, or else whether it can be held to less here. It asks
/// no model and costs nothing.
pub fn probe(program: &Program, own: &std::path::Path, terminal: bool) -> Result<Probe, Problem> {
    if !terminal && !program.kind.holds() {
        return Err(Problem::Loose);
    }
    std::fs::create_dir_all(own).map_err(|_| Problem::Folder)?;
    let mut probe = match program.kind {
        Kind::Codex => codex::probe(program, own, terminal),
        Kind::Claude => claude::probe(program, own, terminal),
        _ => acp::probe(program, own, terminal),
    }?;
    probe.version = program.version.clone();
    probe.trusted = program.trusted();
    probe.can.read &= !terminal;
    probe.can.change &= probe.can.read && probe.trusted;
    probe.can.command &= probe.can.change;
    probe.can.outside &= probe.can.read && probe.trusted;
    Ok(probe)
}

/// Has the program do one task. It runs until [`Event::Done`], or until the [`Run`] is dropped.
pub fn start(program: &Program, task: Task, limits: Limits) -> Result<Run, Problem> {
    if !task.terminal && !program.kind.holds() {
        return Err(Problem::Loose);
    }
    let mut task = drive::prepare(task)?;
    let held = !task.task.terminal;
    task.task.changes &= held;
    task.task.commands &= task.task.changes;
    task.task.outside &= held;
    match program.kind {
        Kind::Codex => codex::start(program, task, limits),
        Kind::Claude => claude::start(program, task, limits),
        _ => acp::start(program, task, limits),
    }
}

/// A new secret for an address or an id.
fn random() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system gives random bytes");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
