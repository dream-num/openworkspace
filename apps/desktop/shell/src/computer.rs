//! What the person decides about this computer: whether the client starts with it and goes on without a window, the
//! command line, and updates. `setup` offers the same once, when the client is new here.

use crate::{
    shell::Ended,
    updates::{State, Updates},
};
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, EventEmitter, Global, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
};
use ows_client::{Store, gate};
use ows_computer::{command_line, start_up};
use ows_ui::{
    Named, Paints, Route, Sides, Words, Workspace,
    offer::leave,
    parts::{
        Ask, Worded, column, glyph, quiet, row, small_button, switch, tiny_icon_button, toast,
    },
    pieces,
    said::{Kind, Said},
    texts::Given,
    when::size,
    work,
    workspace::open_in_browser,
};
use std::io;

const KEEP: &str = "keepRunning";

/// Something goes on without a window, such as the sync folder, and has a sign among the system's own.
#[derive(Clone, Copy, Default)]
pub struct GoesOn(pub bool);
impl Global for GoesOn {}
impl GoesOn {
    fn now(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|on| on.0)
    }
}

/// Whether closing the window leaves the client running, where the person has not said. That is how every application of
/// macOS behaves, and elsewhere those whose work does not end with their window.
pub fn keeps_running(store: &Store, cx: &App) -> bool {
    let kept = store.choice(KEEP);
    kept.unwrap_or_else(|| cfg!(target_os = "macos") || GoesOn::now(cx))
}

/// One decision: what it is, what it means, and its control, which the tour finds by `name`.
pub(crate) fn line(
    label: SharedString,
    lead: Option<SharedString>,
    control: impl IntoElement,
    name: impl Into<String>,
    cx: &gpui::App,
) -> Div {
    pieces::choice(label, lead, div().relative().child(control).named(name), cx)
}

fn keep_text(cx: &gpui::App) -> SharedString {
    cx.text(if cfg!(target_os = "macos") {
        "shell.computer.keep.lead.mac"
    } else if GoesOn::now(cx) {
        "shell.computer.keep.lead.sign"
    } else {
        "shell.computer.keep.lead.other"
    })
}

impl EventEmitter<Ended> for Computer {}

/// This computer's part of the settings.
pub struct Computer {
    starts: bool,
    /// None until it was looked up.
    command: Option<command_line::State>,
    updates: Entity<Updates>,
    /// What the answers take that are kept for a time without a network, in bytes. None until it was looked up.
    held: Option<(u64, u64)>,
    _subscription: Subscription,
}

#[derive(Clone, Copy)]
enum Clear {
    Answers,
    Previews,
}
impl Computer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let updates = Updates::of(cx);
        let _subscription = cx.observe(&updates, |_, _, cx| cx.notify());
        let mut this = Self {
            starts: start_up::starts(),
            command: None,
            updates,
            held: None,
            _subscription,
        };
        this.look(cx);
        this.look_at_held(None, cx);
        this
    }

    /// Looks up what is kept, after it was thrown away where the person asked for that.
    fn look_at_held(&mut self, clears: Option<Clear>, cx: &mut Context<Self>) {
        let store = Workspace::of(cx).store.clone();
        self.held = None;
        let held = work::aside(move || {
            match clears {
                Some(Clear::Answers) => store.clear(),
                Some(Clear::Previews) => ows_computer::preview::clear(&store),
                None => {}
            }
            (store.held(), ows_computer::preview::held(&store))
        });
        cx.spawn(async move |this, cx| {
            let Ok(held) = held.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.held = Some(held);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn held_part(&self, what: Clear, cx: &mut Context<Self>) -> Div {
        let (title, lead, id, action, label, button, bytes) = match what {
            Clear::Answers => (
                "shell.computer.held",
                "shell.computer.held.lead",
                "held",
                "clear",
                "kept",
                "clear kept",
                self.held.map(|values| values.0),
            ),
            Clear::Previews => (
                "shell.computer.previews",
                "shell.computer.previews.lead",
                "previews",
                "clear-previews",
                "preview size",
                "clear previews",
                self.held.map(|values| values.1),
            ),
        };
        let size = bytes.map(|held| size(held as i64));
        let clear = small_button(action)
            .worded(cx.text("shell.computer.held.clear"))
            .disabled(bytes.is_none_or(|held| held == 0))
            .on_click(cx.listener(move |this, _, _, cx| this.look_at_held(Some(what), cx)))
            .named(button);
        let control = row()
            .gap(px(12.))
            .children(size.map(|size| quiet(size, cx).named(label)))
            .child(clear);
        line(cx.text(title), Some(cx.text(lead)), control, id, cx)
    }

    /// Whether the documents a person opens stay here: not on a computer that others use too.
    fn documents_part(&self, cx: &mut Context<Self>) -> Div {
        let title = cx.text("shell.computer.documents");
        let keeps = switch("documents", cx)
            .checked(gate::keeps_documents(&Workspace::of(cx).store))
            .accessibility_label(title.clone())
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                let here = Workspace::of(cx);
                gate::keep_documents(*on, &here.store, &here.account());
                this.look_at_held(None, cx);
            }));
        let lead = Some(cx.text("shell.computer.documents.lead"));
        line(title, lead, keeps, "switch documents", cx)
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let state = work::aside(command_line::state);
        cx.spawn(async move |this, cx| {
            let Ok(state) = state.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.command = Some(state);
                cx.notify();
            });
        })
        .detach();
    }

    fn starts_with_it(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        match start_up::set(on) {
            Ok(()) => self.starts = on,
            Err(error) => refused(&error, window, cx),
        }
        cx.notify();
    }

    fn command_line(&mut self, on: bool, window: &Window, cx: &mut Context<Self>) {
        let done = work::aside(move || {
            if on {
                command_line::put()
            } else {
                command_line::remove().map(|()| command_line::state())
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(done) = done.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                match done {
                    Ok(state) => this.command = Some(state),
                    Err(error) => refused(&error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn command_part(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use command_line::State;
        let title = cx.text("shell.computer.command");
        let lead = match self.command.as_ref()? {
            State::Absent => return None,
            State::Ready => cx.text("shell.computer.command.lead"),
            State::Placed { .. } => {
                let address = Workspace::of(cx).api.address().to_string();
                let address = address.trim_end_matches('/');
                cx.text_with(
                    "shell.computer.command.placed",
                    &[("address", address.into())],
                )
            }
            State::Other(path) => {
                let path = path.display().to_string();
                cx.text_with(
                    "shell.computer.command.other",
                    &[("path", path.as_str().into())],
                )
            }
        };
        let placed = matches!(self.command, Some(State::Placed { .. }));
        let control = switch("command", cx)
            .checked(placed)
            .disabled(matches!(self.command, Some(State::Other(_))))
            .accessibility_label(title.clone())
            .on_click(
                cx.listener(|this, on: &bool, window, cx| this.command_line(*on, window, cx)),
            );
        let missing = match &self.command {
            Some(State::Placed { line, .. }) => line.clone(),
            _ => None,
        };
        let paint = cx.paint();
        let missing = missing.map(|line| {
            let copied = line.clone();
            column()
                .gap(px(6.))
                .pb(px(12.))
                .child(quiet(cx.text("shell.computer.command.path"), cx))
                .child(
                    row()
                        .justify_between()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(paint.surface_container)
                        .child(div().font_family(MONO).text_size(px(12.)).says(line))
                        .child(
                            tiny_icon_button("copy-line", "content_copy", cx.text("shell.copy"))
                                .on_click(move |_, window, cx| copy(copied.clone(), window, cx)),
                        ),
                )
        });
        Some(
            column()
                .child(line(title, Some(lead), control, "switch command", cx))
                .children(missing)
                .into_any_element(),
        )
    }

    /// Everything of the client off this computer, for somebody who is about to delete the program: neither macOS nor a
    /// package manager of Linux tells it, so that all it kept would stay. The installer for Windows asks by itself.
    fn all_part(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let sharing = crate::local::Here::of(cx).read(cx).sharing();
        let remove = small_button("remove-all")
            .disabled(sharing)
            .worded(cx.text("shell.computer.all.action"))
            .on_click(move |_, window, cx| {
                let this = this.clone();
                let mut ask = Ask::new(
                    cx.text("shell.computer.all.title"),
                    cx.text("shell.computer.all.confirm"),
                );
                ask.danger = true;
                let lead = cx.text("shell.computer.all.ask");
                let then = move |window: &mut Window, cx: &mut App| {
                    if crate::local::Here::of(cx).read(cx).sharing() {
                        return;
                    }
                    let this = this.clone();
                    leave(window, cx, move |_, cx| {
                        this.update(cx, |_, cx| cx.emit(Ended::AllRemoved));
                    });
                };
                ask.width(440.).sure(lead, then, window, cx);
            });
        let lead = Some(cx.text(if sharing {
            "shell.local.team.maintenance"
        } else {
            "shell.computer.all.lead"
        }));
        line(
            cx.text("shell.computer.all"),
            lead,
            remove,
            "remove all",
            cx,
        )
    }

    fn update_part(&self, cx: &mut Context<Self>) -> Div {
        let state = self.updates.read(cx).state.clone();
        let with = |id: &str, version: &str, cx: &Context<Self>| {
            cx.text_with(id, &[("version", version.into())])
        };
        let look = |updates: &Entity<Updates>| {
            let updates = updates.clone();
            small_button("look")
                .worded(cx.text("shell.update.look"))
                .on_click(move |_, _, cx| updates.update(cx, |updates, cx| updates.look(cx)))
                .named("update look")
        };
        let (lead, control) = match &state {
            State::Never => (cx.text("shell.update.never"), None),
            State::Current => (cx.text("shell.update.current"), Some(look(&self.updates))),
            State::Looking => (cx.text("shell.update.looking"), None),
            State::Fetching { version, part } => {
                let part = i64::try_from(*part).unwrap_or(100);
                let names = [("version", version.into()), ("part", Given::Count(part))];
                (cx.text_with("shell.update.fetching", &names), None)
            }
            State::Ready { version, .. } => (
                with("shell.update.ready", version, cx),
                Some(restart_button(&self.updates, cx)),
            ),
            State::ByHand { version } => (
                with("shell.update.byHand", version, cx),
                Some(
                    small_button("page")
                        .icon(glyph("open_in_new"))
                        .worded(cx.text("shell.update.page"))
                        .on_click(|_, _, cx| open_in_browser(&Route::of(["desktop"]), cx)),
                ),
            ),
            State::Failed(why) => (cx.text(why), Some(look(&self.updates))),
        };
        line(
            with("shell.computer.version", ows_client::VERSION, cx),
            Some(lead),
            div().children(control),
            "update",
            cx,
        )
    }
}

/// What the text of a command is set in.
pub(crate) const MONO: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(windows) {
    "Consolas"
} else {
    "monospace"
};

fn copy(text: String, window: &mut Window, cx: &mut gpui::App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    toast(cx.text("shell.copied"), window, cx);
}

/// The system did not let it happen. Its own words say why, in the person's language as far as the system has it.
pub(crate) fn refused(error: &io::Error, window: &mut Window, cx: &mut gpui::App) {
    let text = cx.text_with(
        "shell.computer.refused",
        &[("reason", error.to_string().as_str().into())],
    );
    Said::new(Kind::Problem, text).say(window, cx);
}

pub(crate) fn restart_button(updates: &Entity<Updates>, cx: &gpui::App) -> Button {
    let updates = updates.clone();
    small_button("restart")
        .primary()
        .worded(cx.text("shell.update.restart"))
        .on_click(move |_, window, cx| {
            let updates = updates.clone();
            leave(window, cx, move |window, cx| {
                updates.update(cx, |updates, cx| updates.restart(window, cx));
            });
        })
        .named("update restart")
}

impl Render for Computer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = Workspace::of(cx).store.clone();
        let (start, keep) = (
            cx.text("shell.computer.start"),
            cx.text("shell.computer.keep"),
        );
        let starts = switch("start", cx)
            .checked(self.starts)
            .accessibility_label(start.clone())
            .on_click(cx.listener(|this, on: &bool, window, cx| {
                this.starts_with_it(*on, window, cx);
            }));
        let keeps = switch("keep", cx)
            .checked(keeps_running(&store, cx))
            .accessibility_label(keep.clone())
            .on_click(cx.listener(move |_, on: &bool, _, cx| {
                store.choose(KEEP, on);
                cx.notify();
            }));
        let mut lines = vec![
            line(
                start,
                Some(cx.text("shell.computer.start.lead")),
                starts,
                "switch start",
                cx,
            )
            .into_any_element(),
            line(keep, Some(keep_text(cx)), keeps, "switch keep", cx).into_any_element(),
        ];
        lines.extend(self.command_part(cx));
        if gate::OFFERED {
            lines.push(self.documents_part(cx).into_any_element());
        }
        lines.push(self.held_part(Clear::Answers, cx).into_any_element());
        lines.push(self.held_part(Clear::Previews, cx).into_any_element());
        if !cfg!(windows) {
            lines.push(self.all_part(cx).into_any_element());
        }
        let version = self.update_part(cx).into_any_element();
        column()
            .gap(px(20.))
            .child(pieces::group(None, vec![version], cx))
            .child(pieces::group(None, lines, cx))
    }
}
