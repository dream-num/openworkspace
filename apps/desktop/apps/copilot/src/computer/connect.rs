//! Connects a program of this computer: it is looked at, the person says where it works and what it may do, it is asked
//! a harmless question, and only then does the workspace hear of it.

use super::{
    ALWAYS, Computer, OUTSIDE, Wanted,
    choice::{Level, allows_terminal},
    lines::{self, Given, Room, Set, line},
    programs::{Known, QUESTION, quiet_line, sign_in, wrong_line},
    says,
};
use crate::setting::says as explains;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Window, div, px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::copilot::{device_list::Device, device_update::Choice};
use ows_harness::{
    Can, Kind, Probe, Problem, Program, Reason, folder_fits, probe,
    runner::{Why, try_out},
};
use ows_ui::{
    Named, Off, Paints, Sides, Words,
    fields::{panel, problem},
    loading::Bar,
    parts::{Waits, bare, button, column, input, row, symbol, toast},
    work,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Asks the system for a folder, and hands on the one that was chosen.
pub fn pick_folder<V: 'static>(
    picked: Option<PathBuf>,
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, PathBuf, &mut Window, &mut Context<V>) + 'static,
) {
    let asked = picked.is_none().then(|| {
        cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        let answer = match asked {
            Some(asked) => asked.await.ok().and_then(Result::ok).flatten(),
            None => picked.map(|picked| vec![picked]),
        };
        if let Some(folder) = answer.and_then(|mut folders| folders.pop()) {
            let _ = this.update_in(cx, |this, window, cx| {
                then(this, folder, window, cx);
                cx.notify();
            });
        }
    })
    .detach();
}

/// How the program was found.
enum Found {
    Looking,
    SignedOut,
    Wrong(Problem),
    /// Its version is stopped by an administrator, or is new and does not start as the ones that were tried.
    Barred(&'static str, String),
    Ready(Box<(Program, Probe)>),
}

/// Whether it can be held to less than the person's own terminal. That is looked at once the person asks for less.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Unasked,
    Looking,
    To(Can),
    Not,
}

/// What is done with it now.
#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Nothing,
    Asks,
    Binds,
}

pub struct Connect {
    computer: Entity<Computer>,
    kind: Kind,
    found: Found,
    held: Held,
    /// What the computer is called at the workspace.
    name: Entity<InputState>,
    folder: Option<PathBuf>,
    /// The connection as it will be, as far as the person chooses it here.
    draft: Device,
    doing: Doing,
    wrong: Option<SharedString>,
    /// Ends the program when the dialog goes.
    stop: Arc<AtomicBool>,
}
impl Drop for Connect {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Connect {
    pub fn open(computer: Entity<Computer>, kind: Kind, window: &mut Window, cx: &mut App) {
        let called = computer.read(cx).list.ready().and_then(|list| {
            // What the person called this computer before.
            let installation = &computer.read(cx).installation;
            let mut devices = list.devices.iter();
            devices.find(|one| one.device == *installation)
        });
        let called = called.map_or_else(
            || computer.read(cx).means.name.clone(),
            |device| device.device_name.clone(),
        );
        // As in the person's own terminal, where the organization allows that. Otherwise it only reads at first.
        let terminal = allows_terminal(computer.read(cx).allowed());
        let connect = cx.new(|cx| {
            let name = cx.new(|cx| {
                let mut state = InputState::new(window, cx);
                state.set_value(called, window, cx);
                state
            });
            cx.subscribe(&name, |_: &mut Self, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            let mut this = Self {
                computer,
                kind,
                found: Found::Looking,
                held: Held::Unasked,
                name,
                folder: None,
                draft: Device {
                    name: kind.name().into(),
                    main: true,
                    changes: terminal,
                    outside: terminal,
                    asks: OUTSIDE.into(),
                    ..Default::default()
                },
                doing: Doing::Nothing,
                wrong: None,
                stop: Arc::default(),
            };
            this.look(cx);
            this
        });
        let title = move |cx: &App| {
            cx.text_with(
                "copilot.computer.connectTitle",
                &[("name", kind.name().into())],
            )
        };
        panel(title, 600., connect, window, cx);
    }

    /// Whether it will run as in the person's own terminal.
    fn in_terminal(&self, cx: &App) -> bool {
        self.draft.outside && allows_terminal(self.computer.read(cx).allowed())
    }

    /// Looks at the program: whether it is there and signed in and, where it does not run as in the terminal, what it
    /// can be held to. No model is asked.
    fn look(&mut self, cx: &mut Context<Self>) {
        self.found = Found::Looking;
        self.wrong = None;
        let terminal = self.in_terminal(cx);
        let computer = self.computer.read(cx);
        let (kind, means, rulings) = (self.kind, computer.means.clone(), computer.rulings());
        let found = work::apart(move || {
            let Some(program) = (means.look)(&[kind]).into_iter().next() else {
                return Found::Wrong(Problem::Missing);
            };
            let program = program.under(&rulings);
            if program.stopped() {
                return Found::Barred("copilot.device.blocked.stopped", program.version);
            }
            // An old one is to be updated, and no administrator is asked for it.
            let is_new = !program.trusted() && !program.is_old();
            let own = means.place.join("probe").join(kind.id());
            match probe(&program, &own, terminal) {
                Ok(found) if !found.signed_in => Found::SignedOut,
                Ok(found) if terminal => Found::Ready(Box::new((program, found))),
                Ok(found) if !found.can.read && is_new => {
                    Found::Barred("copilot.device.blocked.untested", program.version)
                }
                Ok(found) if !found.can.read => Found::Wrong(Problem::Loose),
                Ok(found) => Found::Ready(Box::new((program, found))),
                Err(Problem::SignedOut) => Found::SignedOut,
                Err(Problem::Unfit) if is_new => {
                    Found::Barred("copilot.device.blocked.untested", program.version)
                }
                Err(problem) => Found::Wrong(problem),
            }
        });
        cx.spawn(async move |this, cx| {
            let found = found.await.unwrap_or(Found::Wrong(Problem::Unfit));
            let _ = this.update(cx, |this, cx| {
                if let Found::Ready(ready) = &found {
                    let models = ows_harness::work::told(&ready.1.models);
                    this.draft.models = serde_json::from_value(models).unwrap_or_default();
                    this.held = match terminal {
                        true => Held::Unasked,
                        false => Held::To(ready.1.can),
                    };
                }
                this.found = found;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Looks whether it can be held to what the person chose, and goes back to the terminal where it cannot.
    fn tries_to_hold(&mut self, cx: &mut Context<Self>) {
        let Found::Ready(ready) = &self.found else {
            return;
        };
        self.held = Held::Looking;
        let program = ready.0.clone();
        let own = self.computer.read(cx).means.place.join("probe");
        let own = own.join(self.kind.id());
        let found = work::apart(move || probe(&program, &own, false));
        cx.spawn(async move |this, cx| {
            let can = found.await.ok().and_then(Result::ok).map(|found| found.can);
            let _ = this.update(cx, |this, cx| {
                this.held = can.filter(|can| can.read).map_or(Held::Not, Held::To);
                let draft = &mut this.draft;
                match this.held {
                    Held::To(can) => draft.changes &= can.change || draft.outside,
                    _ => (draft.changes, draft.outside) = (true, true),
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// What it may do, as the person chose it.
    fn takes_level(&mut self, level: Level, cx: &mut Context<Self>) {
        (self.draft.changes, self.draft.outside) = level.rights();
        let is_known = matches!(self.held, Held::Looking | Held::To(_));
        if !self.in_terminal(cx) && !is_known {
            self.tries_to_hold(cx);
        }
    }

    fn called(&self, cx: &App) -> String {
        let name = self.name.read(cx).value();
        name.trim().chars().take(80).collect()
    }
    /// Whether something is missing before it can be connected.
    fn waits(&self, cx: &App) -> bool {
        self.called(cx).is_empty() || self.held == Held::Looking
    }

    /// Asks the program the question, and connects it where it answers.
    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Found::Ready(ready) = &self.found else {
            return;
        };
        let (program, _) = &**ready;
        if self.doing != Doing::Nothing || self.waits(cx) {
            return;
        }
        let terminal = self.in_terminal(cx);
        self.doing = Doing::Asks;
        self.wrong = None;
        let (program, folder) = (program.clone(), self.folder.clone());
        let (place, stop) = (
            self.computer.read(cx).means.place.clone(),
            self.stop.clone(),
        );
        let answer = work::apart(move || {
            let folder = folder.as_deref();
            try_out(&program, &place, folder, terminal, QUESTION, &stop)
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                match answer {
                    Ok(_) => this.bind(window, cx),
                    Err(Why::Problem(Problem::SignedOut) | Why::Reason(Reason::SignedOut)) => {
                        this.doing = Doing::Nothing;
                        this.found = Found::SignedOut;
                    }
                    Err(why) => {
                        this.doing = Doing::Nothing;
                        this.wrong = Some(says(this.kind, &why, cx.language()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn bind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Found::Ready(ready) = &self.found else {
            return;
        };
        let (program, found) = &**ready;
        self.doing = Doing::Binds;
        let (draft, terminal) = (&self.draft, self.in_terminal(cx));
        let can = match self.held {
            Held::To(can) => can,
            _ => Can::default(),
        };
        // Held to a folder it has none to change anything in. As in the terminal it does not need one.
        let holds = |can: bool| terminal || self.folder.is_some() && can;
        let choice = Choice {
            model: draft.choice.model.clone(),
            effort: draft.choice.effort.clone(),
            speed: draft.choice.speed.clone(),
        };
        let wanted = Wanted {
            kind: self.kind,
            version: program.version.clone(),
            untested: !program.tried(),
            models: found.models.clone(),
            choice,
            terminal,
            can,
            name: self.called(cx),
            folder: self.folder.clone(),
            changes: draft.changes && holds(can.change),
            outside: draft.outside && holds(can.outside),
            always: draft.asks == ALWAYS,
            remote: draft.remote,
            handover: draft.handover,
            main: draft.main,
        };
        let given = [("name", self.kind.name().into())];
        let said = cx.text_with("copilot.computer.connected", &given);
        let (view, shown) = (cx.weak_entity(), window.window_handle());
        let then = move |answer: ows_ui::Answer<()>, cx: &mut App| {
            let _ = shown.update(cx, |_, window, cx| match answer {
                Ok(()) => {
                    // The person may have closed it, and opened something else.
                    if view.upgrade().is_some() {
                        window.close_dialog(cx);
                    }
                    toast(said, window, cx);
                }
                Err(error) => {
                    let _ = view.update(cx, |this, cx| {
                        this.doing = Doing::Nothing;
                        this.wrong = Some(cx.problem(&error));
                        cx.notify();
                    });
                }
            });
        };
        self.computer
            .update(cx, |computer, cx| computer.bind(wanted, cx, then));
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.computer.read(cx).means.picked.clone();
        pick_folder(picked, window, cx, |this: &mut Self, folder, _, cx| {
            this.wrong = None;
            if folder_fits(&folder) {
                this.folder = Some(folder);
            } else {
                this.wrong = Some(cx.text("copilot.computer.folder.wide"));
            }
        });
    }

    /// Its folder, what it answers with and what it may be used for. That others start it is off until the person turns
    /// it on, and so is what it may do where it does not run as in their terminal.
    fn options(&self, program: &Program, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let busy = self.doing != Doing::Nothing;
        let terminal = self.in_terminal(cx);
        let view = cx.entity();
        let main = {
            let view = view.clone();
            let set = move |on: bool, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.draft.main = on;
                    cx.notify();
                });
            };
            lines::main(self.draft.main, busy, None, set, cx)
        };
        let folder = {
            let (pick, clear) = (view.clone(), view.clone());
            lines::folder(
                self.folder.as_deref(),
                terminal,
                busy,
                move |window, cx| pick.update(cx, |this, cx| this.pick(window, cx)),
                move |_, cx| {
                    clear.update(cx, |this, cx| {
                        this.folder = None;
                        if !this.in_terminal(cx) {
                            (this.draft.changes, this.draft.outside) = (false, false);
                        }
                        cx.notify();
                    });
                },
                cx,
            )
        };
        let answers = {
            let view = view.clone();
            let set = move |choice: Choice, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    let now = &mut this.draft.choice;
                    (now.model, now.effort, now.speed) =
                        (choice.model, choice.effort, choice.speed);
                    cx.notify();
                });
            };
            lines::answers(&self.draft, busy, set, cx)
        };
        let allowed = self.computer.read(cx).allowed();
        let most = allowed.map_or(Level::Read, |allowed| {
            Level::of(allowed.changes, allowed.outside)
        });
        let (remote, always) = allowed.map_or((false, false), |allowed| {
            (allowed.remote, allowed.asks == ALWAYS)
        });
        let now = Given::of(&self.draft);
        let known = Known {
            name: self.kind.name(),
            can: match self.held {
                Held::To(can) => Some(can),
                _ => None,
            },
            has_folder: self.folder.is_some(),
            untested: !program.trusted(),
        };
        let (open, why) = known.within(allowed, now.level, cx);
        let given = [("name", self.kind.name().into())];
        let why = match self.held {
            Held::Looking => Some(cx.text_with("copilot.computer.level.checking", &given)),
            Held::Not => Some(cx.text_with("copilot.computer.level.cannot", &given)),
            _ => why,
        };
        let room = Room {
            most,
            terminal: allows_terminal(allowed),
            holds: self.kind.holds(),
            open,
            remote,
            always,
            here: true,
            busy,
        };
        let set = move |to: Set, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                if let Set::Level(level) = to {
                    this.takes_level(level, cx);
                }
                let draft = &mut this.draft;
                match to {
                    Set::Level(_) => {}
                    Set::Always(always) => {
                        draft.asks = if always { ALWAYS } else { OUTSIDE }.into();
                    }
                    Set::Handover(on) => draft.handover = on,
                    Set::Remote(on) => draft.remote = on,
                }
                cx.notify();
            });
        };
        let mut parts = vec![main, folder.into_any_element(), answers.into_any_element()];
        parts.extend(lines::rights(now, room, why, set, cx));
        parts
    }

    fn form(&self, program: &Program, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paint = cx.paint();
        let busy = self.doing != Doing::Nothing;
        let given = [("name", self.kind.name().into())];
        let version = [("version", (&program.version).into())];
        let label = cx.text("copilot.device.computer");
        let name = input(&self.name, cx)
            .aria_label(label.clone())
            .off(busy, cx);
        let name = div().relative().child(name).named("computer-name");
        let stands = row()
            .gap(px(6.))
            .text_size(px(13.))
            .child(
                symbol("check_circle")
                    .size(px(18.))
                    .flex_none()
                    .text_color(paint.success),
            )
            // Whether a key is a good one shows with the question that follows.
            .says(cx.text_with(
                if self.kind.has_key() {
                    "copilot.computer.version"
                } else {
                    "copilot.computer.signedIn"
                },
                &version,
            ));
        let is_new = !program.trusted() && !self.in_terminal(cx);
        let new = is_new.then(|| {
            let given = [
                ("name", self.kind.name().into()),
                ("version", (&program.version).into()),
            ];
            quiet_line("info", cx.text_with("copilot.device.untested", &given), cx)
        });
        let pays = explains(cx.text_with("copilot.computer.pays", &given), cx).text_size(px(13.));
        let mut parts = vec![
            column()
                .gap(px(4.))
                .child(stands)
                .child(pays)
                .into_any_element(),
        ];
        parts.extend(new);
        let mut lines = vec![line(label, name, None, cx).into_any_element()];
        lines.extend(self.options(program, cx));
        parts.push(column().gap(px(12.)).children(lines).into_any_element());
        parts
    }
}

impl Render for Connect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let given = [("name", self.kind.name().into())];
        let ready = matches!(self.found, Found::Ready(..));
        let looking = matches!(self.found, Found::Looking);
        let parts = match &self.found {
            Found::Looking => {
                let words = cx.text_with("copilot.computer.checking", &given);
                vec![
                    div()
                        .relative()
                        .h(px(3.))
                        .child(Bar::default())
                        .into_any_element(),
                    explains(words, cx).into_any_element(),
                ]
            }
            Found::SignedOut => vec![sign_in(self.kind, cx).into_any_element()],
            Found::Wrong(problem) => {
                let why = says(self.kind, &Why::Problem(problem.clone()), cx.language());
                vec![wrong_line(why, cx).into_any_element()]
            }
            Found::Barred(why, version) => {
                let computer = self.name.read(cx).value();
                let given = [
                    ("name", self.kind.name().into()),
                    ("computer", computer.into()),
                    ("version", version.into()),
                ];
                vec![wrong_line(cx.text_with(why, &given), cx)]
            }
            Found::Ready(ready) => self.form(&ready.0, cx),
        };
        let asks = ready.then(|| {
            let words = match self.doing {
                Doing::Nothing => cx.text("copilot.computer.testLead"),
                Doing::Asks => cx.text_with("copilot.computer.testing", &given),
                Doing::Binds => cx.text("copilot.computer.connecting"),
            };
            explains(words, cx)
                .text_size(px(13.))
                .font_weight(FontWeight::NORMAL)
        });
        let cancel = bare(button("cancel"), cx)
            .label(cx.text("ui.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("cancel");
        let go = if ready {
            let waits = self.waits(cx);
            button("connect-now")
                .primary()
                .label(cx.text("copilot.computer.testAndConnect"))
                .loading(self.doing != Doing::Nothing)
                .waits(waits, cx)
                .on_click(cx.listener(|this, _, window, cx| this.go(window, cx)))
                .named("connect-now")
        } else {
            button("check-again")
                .primary()
                .label(cx.text("copilot.computer.checkAgain"))
                .waits(looking, cx)
                .on_click(cx.listener(|this, _, _, cx| this.look(cx)))
                .named("check-again")
        };
        column()
            .gap(px(16.))
            .children(parts)
            .children(asks)
            .children(self.wrong.clone().map(|wrong| problem(wrong, cx)))
            .child(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(div().relative().child(cancel))
                    .child(div().relative().child(go)),
            )
    }
}
