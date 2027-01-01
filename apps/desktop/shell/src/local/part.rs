//! The workspace on this computer in the settings: whether it is open, a newer one, its sample company, and the way to
//! take it off again. Nobody but the person at this computer manages it, so neither the page nor Admin knows of it.
//! Whoever has none sees nothing here: the first window offers it.

use super::{Here, Ready, Stage, State, said, zone};
use crate::{
    account::here_is_local,
    computer::line,
    shell::{Elsewhere, Ended},
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::button::Button;
use ows_api::organization::{
    StarterpackList, StarterpackListInput, StarterpackRemove, StarterpackRemoveInput,
};
use ows_ui::{
    Calls, Named, Sides, Words,
    checkbox::Checkbox,
    offer::leave,
    parts::{Ask, Worded, column, confirm, progress, quiet, row, small_button, toast},
    pieces,
    texts::Given,
    when::size,
};

pub struct LocalPart {
    here: Entity<Here>,
    /// The sample companies that are in it. None until the open workspace has said.
    samples: Vec<String>,
    /// The newer program was asked for here: the client opens it anew once it runs.
    updates: bool,
    /// Whether what the person made goes with the program, while they are asked.
    with_data: bool,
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
            with_data: false,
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
        let remove = small_button("remove-local")
            .worded(cx.text("shell.local.remove"))
            .on_click(cx.listener(|this, _, window, cx| this.ask_to_remove(window, cx)));
        let lead = Some(cx.text("shell.local.remove.lead"));
        line(
            cx.text("shell.local.remove.line"),
            lead,
            remove,
            "local remove",
            cx,
        )
        .into_any_element()
    }
    fn ask_to_remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_here = self.here.read(cx).is_here();
        // Where only the content is left, there is nothing to choose.
        self.with_data = !is_here;
        let (drawn, done) = (cx.entity(), cx.entity());
        let mut ask = Ask::new(
            cx.text("shell.local.remove.title"),
            cx.text("shell.local.remove.do"),
        )
        .width(440.);
        ask.danger = true;
        ask.open(
            move |_, cx| {
                let with = drawn.read(cx).with_data;
                let lead = if with {
                    "shell.local.remove.all"
                } else {
                    "shell.local.remove.keeps"
                };
                let ticks = drawn.clone();
                let tick = is_here.then(|| {
                    let tick = Checkbox::new("with-data")
                        .label(cx.text("shell.local.remove.data"))
                        .checked(with)
                        .on_change(move |on, _, cx| {
                            ticks.update(cx, |this, cx| {
                                this.with_data = *on;
                                cx.notify();
                            });
                        });
                    div().relative().child(tick).named("with-data")
                });
                column()
                    .gap(px(16.))
                    .says(cx.text(lead))
                    .children(tick)
                    .into_any_element()
            },
            move |window, cx| {
                let this = done.clone();
                leave(window, cx, move |_, cx| {
                    this.update(cx, |this, cx| {
                        let data = this.with_data;
                        cx.emit(Ended::LocalRemoved { data });
                    });
                });
                true
            },
            window,
            cx,
        );
    }
}

/// What it does, how far that is in words, and in hundredths.
pub fn under(state: &State, cx: &App) -> (SharedString, SharedString, u64) {
    let State::Under { stage, part } = state else {
        let asks = cx.text("shell.local.asking");
        return (asks, SharedString::default(), 0);
    };
    let title = match stage {
        Stage::Removing => "shell.local.removing",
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
        if still && !sharing {
            lines.push(self.remove_line(cx));
        }
        let title = Some(cx.text("shell.local.title"));
        column()
            .relative()
            .child(pieces::group(title, lines, cx))
            .named("local")
    }
}
