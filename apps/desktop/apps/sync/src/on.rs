//! The folder while it is synced: how things stand, what is asked, what moves, what is kept and what happened.

use crate::{
    begin::short,
    settings::speed,
    trouble::{asked, resolved, stands, what, why},
    view::SyncFolder,
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Hsla, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, menu::DropdownMenu, progress::Progress};
use ows_sync::{
    known::What,
    remote::MINE,
    report::{Answer, Conflict, Keep, Moving, Question, State, Trouble, Weight},
    run::Shown,
};
use ows_ui::{
    Named, Paints, Route, When, Words,
    cards::{Tone, block, lines, state},
    open,
    parts::{
        Worded, card, column, glyph, heading, icon_button, menu_item, quiet, row, small_button,
        symbol, tiny_button, toast, toast_note,
    },
    pieces::{app_color, soft_tile},
    when::size,
    work::aside,
};
use std::path::Path;

/// How many entries of a list are shown until the person wants all.
const FEW: usize = 6;
/// The tile at the head of a line.
const TILE: f32 = 32.;

/// A folder's tile, in the client's color for Drive.
pub(crate) fn folder_tile(icon: &str, cx: &App) -> Div {
    soft_tile(icon, app_color("drive"), TILE, cx)
}

impl SyncFolder {
    pub(crate) fn on(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let question = match &shown.status.state {
            State::Asking(question) => Some(self.question(question, cx)),
            _ => None,
        };
        column()
            .gap(px(16.))
            .children(question)
            .child(self.head(shown, cx))
            .children(self.conflicts(shown, cx))
            .children(self.troubles(Weight::Attention, shown, cx))
            .children(self.troubles(Weight::Waiting, shown, cx))
            .child(self.kept(shown, cx))
            .children(self.happened(shown, cx))
            .children(self.troubles(Weight::Told, shown, cx))
            .child(self.settings(shown, cx))
    }

    fn head(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (icon, title, lead) = stands(&shown.status, cx);
        let color = match &shown.status.state {
            State::Even if icon == "cloud_done" => paint.success,
            State::Looking | State::Working => paint.primary,
            State::Paused => paint.on_surface_variant,
            State::Stuck(_) | State::Broken => paint.error,
            _ => paint.warning,
        };
        let files = cx.text_with("sync.state.files", &[("count", shown.status.files.into())]);
        let where_it_is = format!("{files} \u{b7} {}", short(&shown.folder));
        let goes = matches!(shown.status.state, State::Looking | State::Working);
        let lead = lead.or_else(|| goes.then(|| progress(shown, cx)).flatten());
        card(cx)
            .child(
                row()
                    .p(px(16.))
                    .gap(px(12.))
                    .child(soft_tile(icon, color, 40., cx))
                    .child(
                        column()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(heading(title))
                            .children(lead.map(|lead| div().child(lead)))
                            .child(quiet(where_it_is, cx).truncate())
                            .named(format!("state {}", name(&shown.status.state))),
                    )
                    .child(self.acts(shown, cx)),
            )
            .when(!shown.status.moving.is_empty(), |card| {
                let moving = self.moving(&shown.status.moving, cx);
                card.child(
                    div()
                        .p(px(16.))
                        .border_t_1()
                        .border_color(paint.divider_soft)
                        .child(moving),
                )
            })
    }

    /// What can be done with the whole folder.
    fn acts(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let paused = shown.status.state == State::Paused;
        let stuck = matches!(shown.status.state, State::Stuck(_) | State::Broken);
        let folder = shown.folder.clone();
        row()
            .flex_none()
            .gap(px(8.))
            .child(
                small_button("open-folder")
                    .icon(glyph("folder_open"))
                    .worded(cx.text("sync.openFolder"))
                    .named("open-folder")
                    .on_click(move |_, _, cx| cx.open_with_system(&folder)),
            )
            .child(if stuck {
                small_button("again")
                    .primary()
                    .icon(glyph("refresh"))
                    .worded(cx.text("sync.tryAgain"))
                    .named("again")
                    .on_click(cx.listener(|this, _, _, cx| this.try_again(cx)))
                    .into_any_element()
            } else if paused {
                small_button("resume")
                    .icon(glyph("play_arrow"))
                    .worded(cx.text("sync.resume"))
                    .named("resume")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some((sync, _)) = this.sync(cx) {
                            sync.pause(false);
                        }
                    }))
                    .into_any_element()
            } else {
                self.pause(cx).into_any_element()
            })
            .child(self.menu(cx))
    }

    fn menu(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        div()
            .relative()
            .child(
                icon_button("menu", "more_vert", cx.text("sync.menu")).dropdown_menu_with_anchor(
                    Anchor::TopRight,
                    move |menu, _, cx| {
                        let (again, moved, stop) = (this.clone(), this.clone(), this.clone());
                        menu.item(
                            menu_item("look-again", "refresh", cx.text("sync.lookAgain"))
                                .on_click(move |_, _, cx| again.read(cx).try_again(cx)),
                        )
                        .item(
                            menu_item("moved", "drive_file_move", cx.text("sync.moved")).on_click(
                                move |_, window, cx| {
                                    moved.update(cx, |this, cx| this.moved(window, cx))
                                },
                            ),
                        )
                        .separator()
                        .item(
                            menu_item("stop", "close", cx.text("sync.stop")).on_click(
                                move |_, window, cx| {
                                    stop.update(cx, |this, cx| this.stop(window, cx))
                                },
                            ),
                        )
                    },
                ),
            )
            .named("menu")
    }

    fn question(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let asked = asked(question, cx);
        let gone = *question == Question::FolderGone;
        let answers = asked.answers.into_iter().enumerate();
        let answers = answers.map(|(at, (answer, label))| {
            let id = if answer == Answer::Go { "go" } else { "back" };
            let button = small_button(id).worded(label);
            // The one that removes nothing stands out.
            let button = if at == 0 && !gone {
                button.primary()
            } else {
                button
            };
            button
                .named(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.folder.read(cx).answer(answer);
                }))
        });
        let answers: Vec<_> = answers.collect();
        let more = asked.more + asked.some.len().saturating_sub(FEW);
        let some = asked.some.iter().take(FEW).map(|path| {
            row()
                .gap(px(8.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant)
                .child(symbol("draft").size(px(16.)).flex_none())
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(path.clone())),
                )
        });
        let some: Vec<_> = some.collect();
        card(cx)
            .relative()
            .flex_row()
            .items_start()
            .gap(px(12.))
            .p(px(16.))
            .border_color(paint.warning)
            .child(soft_tile("help", paint.warning, 40., cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(heading(asked.title))
                    .child(asked.lead)
                    .when(!some.is_empty(), |asked| {
                        asked.child(column().gap(px(4.)).children(some))
                    })
                    .when(more > 0, |asked| {
                        let more = cx.text_with("sync.question.more", &[("count", more.into())]);
                        asked.child(quiet(more, cx))
                    })
                    .child(
                        row()
                            .flex_wrap()
                            .pt(px(4.))
                            .gap(px(8.))
                            .when(gone, |row| {
                                row.child(
                                    small_button("where")
                                        .primary()
                                        .worded(cx.text("sync.answer.moved"))
                                        .named("where")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.moved(window, cx)
                                        })),
                                )
                            })
                            .children(answers)
                            .when(gone, |row| {
                                row.child(
                                    small_button("again")
                                        .worded(cx.text("sync.tryAgain"))
                                        .named("again")
                                        .on_click(cx.listener(|this, _, _, cx| this.try_again(cx))),
                                )
                            }),
                    ),
            )
            .named("question")
    }

    fn moving(&self, moving: &[Moving], cx: &App) -> Div {
        column()
            .gap(px(12.))
            .children(moving.iter().enumerate().map(|(at, one)| {
                let said = if one.up {
                    "sync.moving.up"
                } else {
                    "sync.moving.down"
                };
                let label = cx.text_with(said, &[("name", one.name.as_str().into())]);
                let of = [
                    ("done", size(one.done as i64).into()),
                    ("size", size(one.size as i64).into()),
                ];
                let icon = symbol(if one.up { "upload" } else { "download" }).size(px(18.));
                column()
                    .relative()
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(icon.text_color(cx.paint().on_surface_variant))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(ows_ui::cut::cut(label.clone())),
                            )
                            .child(quiet(cx.text_with("sync.moving.of", &of), cx).flex_none()),
                    )
                    .child(
                        Progress::new(("moving", at))
                            .h(px(4.))
                            .color(cx.paint().primary)
                            .value(100. * one.done as f32 / one.size.max(1) as f32)
                            .accessibility_label(label),
                    )
                    .named(format!("moving {}", one.name))
            }))
    }

    /// A list that shows a few entries until the person wants all.
    fn few(
        &self,
        list: &'static str,
        title: SharedString,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if rows.is_empty() {
            return None;
        }
        let count = rows.len();
        let more = count.saturating_sub(FEW);
        let all = more == 0 || self.whole.contains(&list);
        let rows: Vec<_> = rows
            .into_iter()
            .take(if all { count } else { FEW })
            .collect();
        let tone = if matches!(list, "attention" | "conflicts") {
            Tone::Look
        } else {
            Tone::Plain
        };
        let count = state(count.to_string(), tone, cx).into_any_element();
        let card = block(title, None, vec![count], cx).child(lines(rows, cx));
        Some(card.when(!all, |card| {
            let more = cx.text_with("sync.more", &[("count", more.into())]);
            card.child(
                row().child(
                    small_button(SharedString::from(format!("all {list}")))
                        .worded(more)
                        .dropdown_caret(true)
                        .named(format!("all {list}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.whole.push(list);
                            cx.notify();
                        })),
                ),
            )
        }))
    }

    fn troubles(&self, weight: Weight, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let (list, title, icon, color) = match weight {
            Weight::Attention => ("attention", "sync.troubles", "error", paint.error),
            Weight::Waiting => (
                "waiting",
                "sync.troubles.waiting",
                "schedule",
                paint.warning,
            ),
            Weight::Told => (
                "told",
                "sync.troubles.told",
                "info",
                paint.on_surface_variant,
            ),
        };
        let troubles = shown.status.troubles.iter();
        let troubles = troubles.filter(|trouble| trouble.why.weight() == weight);
        let rows = troubles.enumerate().map(|(at, trouble)| {
            let show = self.show(trouble, shown, &format!("{list} {at}"), cx);
            line(
                (icon, color),
                &trouble.path,
                why(&trouble.why, cx),
                show,
                cx,
            )
        });
        let rows: Vec<_> = rows.collect();
        self.few(list, cx.text(title), rows, cx)
    }

    /// Leads to a file that did not go: here where it is here, and in Drive otherwise.
    fn show(&self, trouble: &Trouble, shown: &Shown, id: &str, cx: &App) -> Option<AnyElement> {
        let here = trouble
            .why
            .is_here()
            .then(|| shown.folder.join(&trouble.path));
        let there = trouble.id.clone();
        let button = tiny_button(SharedString::from(id.to_owned())).label(cx.text("sync.show"));
        let button = match (here, there) {
            (Some(path), _) => button.on_click(move |_, _, cx| cx.reveal_path(&path)),
            (None, Some(id)) => button
                .on_click(move |_, window, cx| open(Route::of(["file", id.as_str()]), window, cx)),
            (None, None) => return None,
        };
        Some(
            button
                .named(format!("show {}", trouble.path))
                .into_any_element(),
        )
    }

    /// Files that both sides changed. Both versions are here, and the person says which one has the name.
    fn conflicts(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let rows = shown.status.conflicts.iter().rev().enumerate();
        let rows = rows.map(|(at, conflict)| self.conflict(at, conflict, shown, cx));
        let rows: Vec<_> = rows.collect();
        let card = self.few("conflicts", cx.text("sync.conflicts"), rows, cx)?;
        Some(card.relative().named("conflicts"))
    }
    fn conflict(
        &self,
        at: usize,
        conflict: &Conflict,
        shown: &Shown,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let copy = shown.folder.join(&conflict.copy);
        let show = tiny_button(("conflict", at))
            .label(cx.text("sync.show"))
            .on_click(move |_, _, cx| cx.reveal_path(&copy))
            .into_any_element();
        let name = conflict.copy.rsplit('/').next().unwrap_or(&conflict.copy);
        let given = [
            ("time", cx.clock().short(conflict.at_ms).into()),
            ("name", name.into()),
        ];
        let said = cx.text_with("sync.conflict.lead", &given);
        let look = ("call_split", cx.paint().warning);
        let answers = [
            (Keep::Mine, "mine", "sync.conflict.mine"),
            (Keep::Theirs, "theirs", "sync.conflict.theirs"),
            (Keep::Both, "both", "sync.conflict.both"),
        ];
        let answers = answers.map(|(keep, name, text)| {
            let copy = conflict.copy.clone();
            small_button(SharedString::from(format!("{name} {at}")))
                .worded(cx.text(text))
                .named(format!("{name} {}", conflict.of))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.resolve(&copy, keep, window, cx);
                }))
        });
        column()
            .child(line(look, &conflict.of, said, Some(show), cx))
            .child(
                row()
                    .flex_wrap()
                    .pl(px(TILE + 12.))
                    .pb(px(10.))
                    .gap(px(8.))
                    .children(answers),
            )
            .into_any_element()
    }
    fn resolve(&self, copy: &str, keep: Keep, window: &mut Window, cx: &mut Context<Self>) {
        let Some((sync, _)) = self.sync(cx) else {
            return;
        };
        let answer = sync.resolve(copy, keep);
        let answer = aside(move || answer.recv());
        cx.spawn_in(window, async move |_, cx| {
            // Without an answer the folder is closed.
            let Ok(Ok(problem)) = answer.await else {
                return;
            };
            let _ = cx.update(|window, cx| match problem {
                None => toast(resolved(keep, cx), window, cx),
                Some(problem) => toast_note(why(&problem, cx), window, cx),
            });
        })
        .detach();
    }

    /// What was out of the ordinary and which files came and went, in one list by time.
    fn happened(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let mut rows = self.unusual(shown, cx);
        rows.extend(shown.passed.iter().enumerate().map(|(at, one)| {
            let (icon, text) = if one.up {
                ("arrow_upward", "sync.passed.up")
            } else {
                ("arrow_downward", "sync.passed.down")
            };
            let lead = [
                cx.clock().short(one.at_ms),
                cx.text(text).to_string(),
                size(one.size as i64),
            ];
            let here = shown.folder.join(&one.path);
            let show = tiny_button(("passed", at))
                .label(cx.text("sync.show"))
                .on_click(move |_, _, cx| reveal(&here, cx))
                .into_any_element();
            let look = (icon, cx.paint().on_surface_variant);
            let lead = lead.join(" \u{b7} ").into();
            (one.at_ms, line(look, &one.path, lead, Some(show), cx))
        }));
        rows.sort_by_key(|(at_ms, _)| std::cmp::Reverse(*at_ms));
        let rows = rows.into_iter().map(|(_, row)| row).collect();
        self.few("happened", cx.text("sync.happened"), rows, cx)
    }
    fn unusual(&self, shown: &Shown, cx: &App) -> Vec<(i64, AnyElement)> {
        let rows = shown.happened.iter().enumerate().map(|(at, one)| {
            let lead = format!(
                "{} \u{b7} {}",
                cx.clock().short(one.at_ms),
                what(one.what, cx)
            );
            let here = shown.folder.join(&one.name);
            let show = one.what.leaves_a_file().then(|| {
                tiny_button(("happened", at))
                    .label(cx.text("sync.show"))
                    .on_click(move |_, _, cx| cx.reveal_path(&here))
                    .into_any_element()
            });
            let look = (sign(one.what), cx.paint().on_surface_variant);
            (one.at_ms, line(look, &one.name, lead.into(), show, cx))
        });
        rows.collect()
    }

    fn kept(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let folders = shown.places.iter().map(|place| {
            let icon = if place.id == MINE {
                "hard_drive-fill"
            } else {
                "folder-fill"
            };
            row()
                .relative()
                .gap(px(12.))
                .py(px(8.))
                .child(folder_tile(icon, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(ows_ui::MEDIUM)
                        .child(ows_ui::cut::cut(place.name.clone())),
                )
                .named(format!("kept {}", place.name))
                .into_any_element()
        });
        let without = shown.without.iter().enumerate().map(|(at, place)| {
            let id = place.id.clone();
            let take = tiny_button(("take", at))
                .label(cx.text("sync.without.take"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((sync, _)) = this.sync(cx) {
                        sync.take_in(&id);
                    }
                }))
                .named(format!("take {}", place.name));
            row()
                .relative()
                .gap(px(12.))
                .py(px(8.))
                .child(soft_tile("cloud", cx.paint().on_surface_variant, TILE, cx))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(ows_ui::cut::cut(place.name.clone())))
                        .child(quiet(cx.text("sync.without"), cx)),
                )
                .child(take)
                .named(format!("without {}", place.name))
                .into_any_element()
        });
        let folders = folders.chain(without).collect();
        let choose = small_button("choose")
            .icon(glyph("checklist"))
            .worded(cx.text("sync.choose"))
            .named("choose")
            .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx)))
            .into_any_element();
        block(cx.text("sync.kept"), None, vec![choose], cx).child(lines(folders, cx))
    }
}

/// An entry of a list: the file it is about, by its path in the folder, what is to be said, and a button.
fn line(
    (icon, color): (&str, Hsla),
    path: &str,
    said: SharedString,
    more: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let (within, title) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
    row()
        .relative()
        .gap(px(12.))
        .py(px(8.))
        .child(soft_tile(icon, color, TILE, cx))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(ows_ui::MEDIUM)
                                .child(ows_ui::cut::cut(title.to_owned())),
                        )
                        // Where it is gives way before what it is called.
                        .child(
                            quiet(within.to_owned(), cx)
                                .flex_shrink(8.)
                                .min_w_0()
                                .truncate(),
                        ),
                )
                .child(quiet(said, cx)),
        )
        .children(more)
        .named(format!("line {path}"))
        .into_any_element()
}

/// Shows a file in its folder. Where it is gone by now, it is the nearest folder that is still there.
fn reveal(path: &Path, cx: &App) {
    if let Some(there) = path.ancestors().find(|path| path.exists()) {
        cx.reveal_path(there);
    }
}

/// What is left to go, how fast it goes and when it is done, as far as that can be said.
fn progress(shown: &Shown, cx: &App) -> Option<SharedString> {
    let left = shown.status.left;
    let much = |bytes: u64, text: &str| {
        let given = [("size", size(bytes as i64).into())];
        (bytes > 0).then(|| cx.text_with(text, &given).to_string())
    };
    let time = shown.seconds_left.map(|seconds| {
        let minutes = seconds.div_ceil(60);
        let given = [
            ("hours", ((minutes / 60) as i64).into()),
            ("minutes", ((minutes % 60) as i64).into()),
        ];
        let text = match minutes {
            0 | 1 => "sync.left.moment",
            2..60 => "sync.left.minutes",
            _ => "sync.left.hours",
        };
        cx.text_with(text, &given).to_string()
    });
    let said = [
        much(left.up, "sync.left.up"),
        much(left.down, "sync.left.down"),
        (shown.speed > 0).then(|| speed(shown.speed, cx).to_string()),
        time,
    ];
    let said: Vec<String> = said.into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" \u{b7} ").into())
}

/// The sign of something that happened to a file.
fn sign(what: What) -> &'static str {
    match what {
        What::Conflict => "call_split",
        What::CopyOfReadOnly => "content_copy",
        What::Replaced => "history",
        What::TrashedHere | What::TrashedThere => "delete",
        What::RemovedProtected => "lock",
        What::Recovered | What::PutBack => "undo",
        What::PlaceGone => "folder",
    }
}

fn name(state: &State) -> &'static str {
    match state {
        State::Looking => "looking",
        State::Working => "working",
        State::Even => "even",
        State::Paused => "paused",
        State::Offline => "offline",
        State::SignedOut => "signed-out",
        State::Asking(_) => "asking",
        State::Stuck(_) => "stuck",
        State::Broken => "broken",
    }
}
