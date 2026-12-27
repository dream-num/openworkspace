//! Connects a program of this computer: it is looked at, the person says where it works and what it may do, it is asked
//! a harmless question, and only then does the workspace hear of it.

use super::{
    Computer, Wanted,
    programs::{QUESTION, option, outside_hint, sign_in, wrong_line},
    says,
};
use crate::setting::says as explains;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Window, div, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_harness::{
    Kind, Probe, Problem, Program, Reason, folder_fits, probe,
    runner::{Why, try_out},
};
use ows_ui::{
    MEDIUM, Named, Off, Paints, Words,
    cards::{Tone, note},
    fields::{panel, problem},
    loading::Bar,
    parts::{
        Waits, Worded, bare, button, column, field, icon_button, input, quiet_cut, row,
        small_button, symbol, toast,
    },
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
    Ready(Box<(Program, Probe)>),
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
    /// What the computer is called at the workspace.
    name: Entity<InputState>,
    folder: Option<PathBuf>,
    main: bool,
    handover: bool,
    remote: bool,
    changes: bool,
    outside: bool,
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
                name,
                folder: None,
                main: true,
                handover: false,
                remote: false,
                changes: false,
                outside: false,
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
        panel(title, 520., connect, window, cx);
    }

    /// Looks at the program: whether it is there and signed in, and what it can be held to. No model is asked.
    fn look(&mut self, cx: &mut Context<Self>) {
        self.found = Found::Looking;
        self.wrong = None;
        let (kind, means) = (self.kind, self.computer.read(cx).means.clone());
        let found = work::apart(move || {
            let Some(program) = (means.look)(&[kind]).into_iter().next() else {
                return Found::Wrong(Problem::Missing);
            };
            match probe(&program, &means.place.join("probe").join(kind.id())) {
                Ok(found) if !found.signed_in => Found::SignedOut,
                Ok(found) if !found.can.read => Found::Wrong(Problem::Loose),
                Ok(found) => Found::Ready(Box::new((program, found))),
                Err(Problem::SignedOut) => Found::SignedOut,
                Err(problem) => Found::Wrong(problem),
            }
        });
        cx.spawn(async move |this, cx| {
            let found = found.await.unwrap_or(Found::Wrong(Problem::Unfit));
            let _ = this.update(cx, |this, cx| {
                this.found = found;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn called(&self, cx: &App) -> String {
        let name = self.name.read(cx).value();
        name.trim().chars().take(80).collect()
    }

    /// Asks the program the question, and connects it where it answers.
    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Found::Ready(ready) = &self.found else {
            return;
        };
        let (program, _) = &**ready;
        if self.doing != Doing::Nothing || self.called(cx).is_empty() {
            return;
        }
        self.doing = Doing::Asks;
        self.wrong = None;
        let (program, folder) = (program.clone(), self.folder.clone());
        let (place, stop) = (
            self.computer.read(cx).means.place.clone(),
            self.stop.clone(),
        );
        let answer =
            work::apart(move || try_out(&program, &place, folder.as_deref(), QUESTION, &stop));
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
        let wanted = Wanted {
            kind: self.kind,
            version: program.version.clone(),
            models: found.models.clone(),
            can: found.can,
            name: self.called(cx),
            folder: self.folder.clone(),
            // Without a folder there is nothing it may change.
            changes: self.changes && self.folder.is_some() && found.can.change,
            outside: self.outside && found.can.outside,
            remote: self.remote,
            handover: self.handover,
            main: self.main,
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

    /// The folder it works in: a project of the person's, or an empty one of its own.
    fn place(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let busy = self.doing != Doing::Nothing;
        let choose = small_button("pick-folder")
            .worded(cx.text(match self.folder {
                Some(_) => "copilot.computer.folder.change",
                None => "copilot.computer.folder.choose",
            }))
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.pick(window, cx)))
            .named("pick-folder");
        let words = match &self.folder {
            Some(folder) => {
                let name = folder
                    .file_name()
                    .map_or_else(|| folder.to_string_lossy(), |name| name.to_string_lossy());
                // The path is for the person's eyes: the workspace hears the name.
                column()
                    .child(div().font_weight(MEDIUM).child(name.into_owned()))
                    .child(quiet_cut(folder.to_string_lossy().into_owned(), cx).text_size(px(12.)))
            }
            None => column()
                .child(explains(cx.text("copilot.computer.folder.none"), cx).text_size(px(13.))),
        };
        let clear = self.folder.is_some().then(|| {
            icon_button(
                "clear-folder",
                "close",
                cx.text("copilot.computer.folder.clear"),
            )
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.folder = None;
                this.changes = false;
                cx.notify();
            }))
            .named("clear-folder")
        });
        let line = row()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .min_h(px(52.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(
                symbol("folder")
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .child(words.flex_1().min_w_0())
            .children(clear)
            .child(choose);
        let hint = self
            .folder
            .is_some()
            .then(|| ows_ui::fields::hint(cx.text("copilot.computer.folder.reads"), cx));
        field(cx.text("copilot.computer.folder"), line, cx)
            .children(hint)
            .into_any_element()
    }

    /// What it may be used for. Everything that gives it more is off until the person turns it on.
    fn options(&self, found: &Probe, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.doing != Doing::Nothing;
        let given = [("name", self.kind.name().into())];
        let allowed = self.computer.read(cx).allowed();
        let (may_change, may_leave, may_remote) = allowed
            .map_or((false, false, false), |allowed| {
                (allowed.changes, allowed.outside, allowed.remote)
            });
        let mut options = vec![("main", self.main, None, busy)];
        if may_remote {
            // What is handed over begins elsewhere too.
            options.push(("handover", self.handover, None, busy));
            options.push(("remote", self.remote, None, busy));
        }
        if may_change {
            let hint = if self.folder.is_none() {
                Some(cx.text("copilot.computer.changes.folder"))
            } else if !found.can.change {
                Some(cx.text_with("copilot.computer.changes.cannot", &given))
            } else if !found.can.command {
                Some(cx.text_with("copilot.computer.changes.files", &given))
            } else {
                None
            };
            let off = busy || self.folder.is_none() || !found.can.change;
            options.push(("changes", self.changes, hint, off));
        }
        if may_leave {
            let can = found.can.outside;
            let hint = outside_hint(can, &given, cx);
            options.push(("outside", self.outside, Some(hint), busy || !can));
        }
        let options = options.into_iter().map(|(name, on, hint, off)| {
            let set = cx.listener(move |this, on: &bool, _, cx| {
                let what = match name {
                    "main" => &mut this.main,
                    "handover" => &mut this.handover,
                    "remote" => &mut this.remote,
                    "outside" => &mut this.outside,
                    _ => &mut this.changes,
                };
                *what = *on;
                cx.notify();
            });
            option(name, on, hint, off, set, cx)
        });
        column()
            .gap(px(10.))
            .children(options.collect::<Vec<_>>())
            .into_any_element()
    }

    fn form(&self, program: &Program, found: &Probe, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
            .child(cx.text_with("copilot.computer.signedIn", &version));
        let untried = (!found.tried).then(|| {
            note("info", cx.text("copilot.computer.untried"), Tone::Plain, cx).into_any_element()
        });
        let pays = explains(cx.text_with("copilot.computer.pays", &given), cx).text_size(px(13.));
        let mut parts = vec![
            column()
                .gap(px(4.))
                .child(stands)
                .child(pays)
                .into_any_element(),
        ];
        parts.extend(untried);
        parts.push(field(label, name, cx).into_any_element());
        parts.push(self.place(cx));
        parts.push(self.options(found, cx));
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
            Found::Ready(ready) => self.form(&ready.0, &ready.1, cx),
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
            let waits = self.called(cx).is_empty();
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
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(div().relative().child(cancel))
                    .child(div().relative().child(go)),
            )
    }
}
