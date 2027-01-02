//! The workspace on this computer in the settings: whether it is open, a newer one, its sample company, and the way to
//! take it off again. Nobody but the person at this computer manages it, so neither the page nor Admin knows of it.
//! Whoever has none sees nothing here: the first window offers it.

use super::{Here, Maintenance, Ready, Stage, State, said, zone};
use crate::{
    account::here_is_local,
    computer::line,
    shell::{Elsewhere, Ended},
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{Disableable, button::Button};
use ows_api::organization::{
    StarterpackList, StarterpackListInput, StarterpackRemove, StarterpackRemoveInput,
};
use ows_ui::{
    Calls, Named, Sides, Words,
    cards::{Tone, note},
    checkbox::Checkbox,
    offer::leave,
    parts::{Ask, Worded, column, confirm, progress, quiet, row, small_button, toast},
    pieces,
    radio::{Radio, RadioGroup},
    said::{Kind, Said},
    texts::Given,
    when::size,
};

pub struct LocalPart {
    here: Entity<Here>,
    /// The sample companies that are in it. None until the open workspace has said.
    samples: Vec<String>,
    /// The newer program was asked for here: the client opens it anew once it runs.
    updates: bool,
    _subscriptions: [Subscription; 2],
}
impl EventEmitter<Ended> for LocalPart {}

impl LocalPart {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let here = Here::of(cx);
        let _subscriptions = [
            cx.observe(&here, |_, _, cx| cx.notify()),
            cx.subscribe(&here, |this, _, _: &Ready, cx| {
                if std::mem::take(&mut this.updates) {
                    cx.emit(Ended::Moved(None));
                }
            }),
        ];
        let mut this = Self {
            here,
            samples: vec![],
            updates: false,
            _subscriptions,
        };
        if this.is_there(cx) {
            this.here.update(cx, Here::weigh);
        }
        if here_is_local(cx) {
            this.look(cx);
        }
        this
    }

    fn is_there(&self, cx: &App) -> bool {
        let here = self.here.read(cx);
        here.is_here() || here.has_data()
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let input = StarterpackListInput::default();
        cx.call::<StarterpackList>(input, |this, answer, _| {
            let Ok(answer) = answer else { return };
            let packs = answer.packs.into_iter();
            let there = packs.filter(|pack| {
                let applied = pack.applied.as_ref();
                applied.is_some_and(|applied| applied.status == "applied")
            });
            this.samples = there.map(|pack| pack.id.to_string()).collect();
        });
    }

    /// Takes the sample company out. What the person made themselves stays.
    fn clear(&mut self, window: &Window, cx: &mut Context<Self>) {
        for pack_id in std::mem::take(&mut self.samples) {
            let input = StarterpackRemoveInput { pack_id };
            cx.call_in::<StarterpackRemove>(window, input, |this, answer, window, cx| {
                match answer {
                    Ok(_) => toast(cx.text("shell.local.sample.done"), window, cx),
                    Err(error) => ows_ui::parts::toast_problem(&error, window, cx),
                }
                this.look(cx);
            });
        }
        cx.notify();
    }

    fn sample_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity();
        let clear = small_button("clear-sample")
            .worded(cx.text("shell.local.sample.clear"))
            .on_click(move |_, window, cx| {
                let this = this.clone();
                confirm(
                    cx.text("shell.local.sample.title"),
                    cx.text("shell.local.sample.ask"),
                    cx.text("shell.local.sample.clear"),
                    true,
                    move |window, cx| this.update(cx, |this, cx| this.clear(window, cx)),
                    window,
                    cx,
                );
            });
        let lead = Some(cx.text("shell.local.sample.lead"));
        line(
            cx.text("shell.local.sample"),
            lead,
            clear,
            "local sample",
            cx,
        )
        .into_any_element()
    }

    fn update_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let get = small_button("update-local")
            .worded(cx.text("shell.local.update.get"))
            .on_click(cx.listener(|_, _, window, cx| {
                let this = cx.entity();
                leave(window, cx, move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.updates = here_is_local(cx);
                        let runs = this.updates;
                        let language = cx.language().tag();
                        this.here
                            .update(cx, |here, cx| here.renew(runs, language, zone(), cx));
                    });
                });
            }));
        let version = [("version", ows_client::VERSION.into())];
        let title = cx.text_with("shell.local.update", &version);
        let lead = Some(cx.text("shell.local.update.lead"));
        line(title, lead, get, "local update", cx).into_any_element()
    }

    fn goes_to_it(id: &'static str, label: &str, cx: &mut Context<Self>) -> Button {
        small_button(id)
            .worded(cx.text(label))
            .on_click(cx.listener(|_, _, window, cx| {
                let this = cx.entity();
                leave(window, cx, move |_, cx| {
                    this.update(cx, |_, cx| {
                        cx.emit(Ended::Elsewhere(Elsewhere::Local));
                    });
                });
            }))
    }

    /// What it is doing, and what can be done about that.
    fn state_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let here = self.here.read(cx);
        let (state, is_here) = (here.state.clone(), here.is_here());
        let version = here.version().unwrap_or_default().to_owned();
        let held = here.held;
        let takes = |cx: &App| {
            let held = held?;
            let sizes = [
                ("version", Given::from(version.as_str())),
                ("program", size(held.program as i64).into()),
                ("data", size(held.data as i64).into()),
            ];
            Some(cx.text_with("shell.local.takes", &sizes))
        };
        let name = "local state";
        let open = here_is_local(cx);
        match state {
            State::Asking | State::Under { .. } => {
                let (title, words, part) = under(&state, cx);
                let bar = progress("local-progress", part, cx).aria_label(title.clone());
                column()
                    .gap(px(8.))
                    .py(px(12.))
                    .says(title)
                    .child(bar)
                    .child(quiet(words, cx))
                    .into_any_element()
            }
            State::Failed(trouble) => {
                let lead = Some(said(&trouble, cx.language()));
                let again = Self::goes_to_it("again-local", "shell.local.again", cx);
                line(cx.text("shell.local.failed"), lead, again, name, cx).into_any_element()
            }
            State::Still | State::Offered(_) | State::Runs(_) if !is_here => {
                let lead = Some(cx.text("shell.local.gone.lead"));
                let get = Self::goes_to_it("get-local", "shell.local.gone.get", cx);
                line(cx.text("shell.local.gone"), lead, get, name, cx).into_any_element()
            }
            State::Still | State::Offered(_) | State::Runs(_) => {
                let title = if open || matches!(here.state, State::Runs(_)) {
                    "shell.local.isOpen"
                } else if here.sharing {
                    "shell.local.team"
                } else {
                    "shell.local.isClosed"
                };
                let go = (!open).then(|| Self::goes_to_it("open-local", "shell.local.open", cx));
                let lead = takes(cx);
                line(cx.text(title), lead, row().children(go), name, cx).into_any_element()
            }
        }
    }

    fn remove_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let (title, button) = if self.here.read(cx).is_here() {
            ("shell.local.remove.line", "shell.local.remove")
        } else {
            ("shell.local.erase.line", "shell.local.erase.action")
        };
        let remove = small_button("remove-local")
            .worded(cx.text(button))
            .on_click(cx.listener(|_, _, window, cx| ask_to_remove(false, window, cx)));
        let lead = Some(cx.text("shell.local.remove.lead"));
        line(cx.text(title), lead, remove, "local remove", cx).into_any_element()
    }

    fn maintenance_line(&self, backup: bool, cx: &mut Context<Self>) -> AnyElement {
        let (name, title, lead, action) = if backup {
            (
                "local backup",
                "shell.local.backup",
                "shell.local.backup.lead",
                "shell.local.backup.choose",
            )
        } else {
            (
                "local stop",
                "shell.local.stop",
                "shell.local.stop.lead",
                "shell.local.stop.do",
            )
        };
        let button = small_button(name)
            .worded(cx.text(action))
            .on_click(cx.listener(move |_, _, window, cx| {
                if backup {
                    ows_ui::files::folder(window, cx, |this, parent, window, cx| {
                        let place = this.here.read(cx).place.clone();
                        let target = ows_ui::work::aside(move || {
                            place.backup_target(&parent).map(|_| parent)
                        });
                        cx.spawn_in(window, async move |view, cx| {
                            let target = target.await;
                            let _ = view.update_in(cx, |_, window, cx| match target {
                                Ok(Ok(path)) => {
                                    Self::confirm_stop(Maintenance::Backup(path), window, cx)
                                }
                                _ => {
                                    Said::new(Kind::Problem, cx.text("shell.local.backup.invalid"))
                                        .say(window, cx)
                                }
                            });
                        })
                        .detach();
                    });
                } else {
                    Self::confirm_stop(Maintenance::Stop, window, cx);
                }
            }));
        line(cx.text(title), Some(cx.text(lead)), button, name, cx).into_any_element()
    }

    fn confirm_stop(action: Maintenance, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        let here = Here::of(cx);
        let here = here.read(cx);
        let running = here.running_now();
        let backup = match &action {
            Maintenance::Backup(parent) => Some(parent.join(ows_computer::local::BACKUP_FOLDER)),
            _ => None,
        };
        let (title, button) = match (backup.is_some(), running) {
            (true, true) => ("shell.local.backup.ask", "shell.local.backup.do"),
            (true, false) => ("shell.local.backup", "shell.local.backup.save"),
            _ => ("shell.local.stop.ask", "shell.local.stop.do"),
        };
        let shared = running && here.sharing();
        Ask::new(cx.text(title), cx.text(button)).careful().open(
            move |_, cx| {
                column()
                    .gap(px(16.))
                    .when(shared, |body| {
                        body.child(note(
                            "group",
                            cx.text("shell.local.remove.team"),
                            Tone::Look,
                            cx,
                        ))
                    })
                    .when_some(backup.as_ref(), |body, path| {
                        body.child(note("folder", path.display().to_string(), Tone::Plain, cx))
                            .says(cx.text("shell.local.backup.detail"))
                    })
                    .when(running, |body| {
                        body.child(quiet(cx.text("shell.local.stop.detail"), cx))
                    })
                    .into_any_element()
            },
            move |window, cx| {
                let view = this.clone();
                let event = Ended::Maintain(action.clone());
                window.defer(cx, move |window, cx| finish(view, event, window, cx));
                true
            },
            window,
            cx,
        );
    }
}

fn finish<V: EventEmitter<Ended> + 'static>(
    view: Entity<V>,
    event: Ended,
    window: &mut Window,
    cx: &mut App,
) {
    leave(window, cx, move |_, cx| {
        view.update(cx, |_, cx| cx.emit(event));
    });
}

#[derive(Default)]
struct Choice {
    keep_server: bool,
    erase: bool,
}

/// The same choices apply when preparing to remove the whole client and when removing only its server.
pub(crate) fn ask_to_remove<V: EventEmitter<Ended> + 'static>(
    quit: bool,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let here = Here::of(cx);
    let here = here.read(cx);
    if here.is_under_way() {
        return;
    }
    let installed = here.is_here();
    let shared = here.running_now() && here.sharing();
    let has_data = here.has_data();
    let choice = cx.new(|_| Choice::default());
    let read = choice.clone();
    let done = cx.entity();
    let (title, button) = if quit {
        ("shell.computer.all.title", "shell.computer.all.confirm")
    } else if !installed {
        ("shell.local.erase.title", "shell.local.erase.do")
    } else {
        ("shell.local.remove.title", "shell.local.remove.do")
    };
    let selected = choice.clone();
    Ask::new(cx.text(title), cx.text(button))
        .careful()
        .says(move |cx| {
            if selected.read(cx).erase || (!installed && !quit) {
                cx.text("shell.local.erase.next")
            } else {
                cx.text(button)
            }
        })
        .open(
            move |_, cx| {
                let keep = read.read(cx).keep_server;
                let erase = read.read(cx).erase;
                let pick = read.clone();
                let options = (quit && installed).then(|| {
                    RadioGroup::vertical("remove-server-choice")
                        .selected_index(Some(usize::from(keep)))
                        .child(
                            Radio::new("uninstall-server")
                                .label(cx.text("shell.local.remove.both")),
                        )
                        .child(
                            Radio::new("keep-server").label(cx.text("shell.local.remove.client")),
                        )
                        .on_click(move |at, window, cx| {
                            pick.update(cx, |choice, _| {
                                choice.keep_server = *at == 1;
                                choice.erase = false;
                            });
                            window.refresh();
                        })
                });
                let change = read.clone();
                let tick = (has_data && (installed || quit)).then(|| {
                    let tick = Checkbox::new("with-data")
                        .label(cx.text("shell.local.remove.data"))
                        .disabled(keep)
                        .checked(erase)
                        .on_change(move |on, window, cx| {
                            change.update(cx, |choice, _| choice.erase = *on);
                            window.refresh();
                        });
                    div().relative().child(tick).named("with-data")
                });
                let (icon, detail, tone) = if keep && shared {
                    ("group", "shell.local.remove.serving", Tone::Plain)
                } else if keep {
                    ("info", "shell.local.remove.kept", Tone::Plain)
                } else if erase || (!quit && !installed) {
                    ("warning", "shell.local.remove.all", Tone::Bad)
                } else if installed {
                    ("folder", "shell.local.remove.keeps", Tone::Plain)
                } else {
                    ("folder", "shell.local.remove.retained", Tone::Plain)
                };
                column()
                    .gap(px(16.))
                    .when(quit, |body| body.says(cx.text("shell.computer.all.ask")))
                    .children(options)
                    .when(shared && !keep, |body| {
                        body.child(note(
                            "group",
                            cx.text("shell.local.remove.team"),
                            Tone::Look,
                            cx,
                        ))
                    })
                    .when(installed || has_data, |body| {
                        body.child(note(icon, cx.text(detail), tone, cx))
                    })
                    .children(tick)
                    .when(quit, |body| {
                        let next = if cfg!(target_os = "macos") {
                            "shell.computer.all.mac"
                        } else {
                            "shell.computer.all.linux"
                        };
                        body.child(quiet(cx.text(next), cx))
                    })
                    .into_any_element()
            },
            move |window, cx| {
                let choice = choice.read(cx);
                let erase = !choice.keep_server && (choice.erase || (!installed && !quit));
                let remove = Maintenance::Remove { data: erase };
                let event = if quit {
                    Ended::AllRemoved(
                        (!choice.keep_server && (installed || erase)).then_some(remove),
                    )
                } else {
                    Ended::Maintain(remove)
                };
                let view = done.clone();
                window.defer(cx, move |window, cx| {
                    if erase {
                        let mut final_check = Ask::new(
                            cx.text("shell.local.erase.title"),
                            cx.text("shell.local.erase.do"),
                        )
                        .icon("delete")
                        .careful();
                        final_check.danger = true;
                        final_check.sure(
                            cx.text("shell.local.erase.detail"),
                            move |window, cx| {
                                finish(view.clone(), event.clone(), window, cx);
                            },
                            window,
                            cx,
                        );
                    } else {
                        finish(view, event, window, cx);
                    }
                });
                true
            },
            window,
            cx,
        );
}

/// What it does, how far that is in words, and in hundredths.
pub fn under(state: &State, cx: &App) -> (SharedString, SharedString, u64) {
    let State::Under { stage, part } = state else {
        let asks = cx.text("shell.local.asking");
        return (asks, SharedString::default(), 0);
    };
    let title = match stage {
        Stage::Maintenance(text) => text,
        Stage::Starting | Stage::Sample => "shell.local.starting",
        Stage::Fetching { .. } | Stage::Placing => "shell.local.updating",
    };
    (cx.text(title), super::far(stage, cx.language()), *part)
}

impl Render for LocalPart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_there(cx) {
            return column();
        }
        let here = self.here.read(cx);
        let (still, is_old) = (!here.is_under_way(), here.is_old());
        let sharing = here.sharing;
        let running = here.running_now();
        let has_data = here.has_data();
        let team = match &here.state {
            State::Runs(address) if !matches!(here.access, super::Access::Personal) => {
                Some(format!("{address}/#/admin/p/console.https"))
            }
            _ => None,
        };
        let mut lines = vec![self.state_line(cx)];
        if let Some(page) = team {
            let open = small_button("team-access")
                .worded(cx.text("shell.local.open"))
                .on_click(move |_, _, cx| cx.open_url(&page));
            let lead = sharing.then(|| cx.text("shell.local.team.maintenance"));
            lines.push(
                line(cx.text("shell.local.team"), lead, open, "team access", cx).into_any_element(),
            );
        }
        if still && is_old && !sharing {
            lines.push(self.update_line(cx));
        }
        if still && here_is_local(cx) && !self.samples.is_empty() {
            lines.push(self.sample_line(cx));
        }
        if still && running {
            lines.push(self.maintenance_line(false, cx));
        }
        if still && has_data {
            lines.push(self.maintenance_line(true, cx));
        }
        if still {
            lines.push(self.remove_line(cx));
        }
        let title = Some(cx.text("shell.local.title"));
        column()
            .relative()
            .child(pieces::group(title, lines, cx))
            .named("local")
    }
}
