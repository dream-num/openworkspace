//! The folder while it is synced: how things stand in one line, what is on its way, and what waits for the person.
//! Everything else is a click away: the files (`kept`) and what happened (`activity`). What is set stands in Drive's
//! settings (`settings`).

use super::{
    begin::short,
    open::PAUSED,
    settings::speed,
    trouble::{asked, resolved, stands, why},
    view::{At, Part, SetsUp, SyncFolder},
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Hsla, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, menu::DropdownMenu, progress::Progress};
use ows_sync::{
    remote::MINE,
    report::{Answer, Conflict, Keep, Left, Moving, Question, State, TakenOut, Trouble, Weight},
    run::Shown,
};
use ows_ui::{
    Named, Paints, Route, Sides, When, Words,
    cards::{block, lines},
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
pub(crate) const TILE: f32 = 32.;

/// A folder's tile, in the client's color for Drive.
pub(crate) fn folder_tile(icon: &str, cx: &App) -> Div {
    soft_tile(icon, app_color("drive"), TILE, cx)
}

/// The person's own files are a disk, as in Drive, and every other place is a folder.
pub(crate) fn folder_icon(id: &str) -> &'static str {
    if id == MINE {
        "hard_drive-fill"
    } else {
        "folder-fill"
    }
}

impl SyncFolder {
    pub(crate) fn on(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        // A question says how things stand, and what else could be done waits for its answer.
        let head = match &shown.status.state {
            State::Asking(question) => self.question(question, cx),
            _ => self.head(shown, cx),
        };
        column()
            .gap(px(16.))
            .child(head)
            .children(self.needs(shown, cx))
            .child(
                column()
                    .gap(px(12.))
                    .child(self.tabs(cx))
                    .child(match self.part {
                        Part::Files => self.files(shown, cx),
                        Part::Activity => self.activity(shown, cx),
                    }),
            )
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
        let goes = matches!(shown.status.state, State::Looking | State::Working);
        let lead = lead.or_else(|| goes.then(|| progress(shown, cx)).flatten());
        let moving = &shown.status.moving;
        let moving = (!moving.is_empty()).then(|| self.moving(moving, cx));
        let waiting = self.trouble_rows(Weight::Waiting, shown, cx);
        let waiting = (!waiting.is_empty()).then(|| self.first_few("waiting", waiting, cx));
        let on_its_way = (moving.is_some() || waiting.is_some())
            .then(|| column().gap(px(12.)).children(moving).children(waiting));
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
                            .children(lead.map(|lead| div().says(lead)))
                            .child(quiet(short(&shown.folder), cx).truncate())
                            .named(format!("state {}", name(&shown.status.state))),
                    )
                    .child(self.acts(shown, cx)),
            )
            .children(on_its_way.map(|on_its_way| {
                on_its_way
                    .p(px(16.))
                    .border_t_1()
                    .border_color(paint.divider_soft)
            }))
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
                    .worded(cx.text("drive.sync.openFolder"))
                    .named("open-folder")
                    .on_click(move |_, _, cx| cx.open_with_system(&folder)),
            )
            .child(if stuck {
                small_button("again")
                    .primary()
                    .icon(glyph("refresh"))
                    .worded(cx.text("drive.sync.tryAgain"))
                    .named("again")
                    .on_click(cx.listener(|this, _, _, cx| this.try_again(cx)))
                    .into_any_element()
            } else if paused {
                small_button("resume")
                    .icon(glyph("play_arrow"))
                    .worded(cx.text("drive.sync.resume"))
                    .named("resume")
                    .on_click(cx.listener(|this, _, window, cx| {
                        ows_ui::said::over(PAUSED, window, cx);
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
        let sets_up = self.at == At::Drive;
        div()
            .relative()
            .child(
                icon_button("menu", "more_vert", cx.text("drive.sync.menu"))
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                        let (again, moved, stop) = (this.clone(), this.clone(), this.clone());
                        let settings = this.clone();
                        menu.item(
                            menu_item("look-again", "refresh", cx.text("drive.sync.lookAgain"))
                                .on_click(move |_, _, cx| again.read(cx).try_again(cx)),
                        )
                        .item(
                            menu_item("moved", "drive_file_move", cx.text("drive.sync.moved"))
                                .on_click(move |_, window, cx| {
                                    moved.update(cx, |this, cx| this.moved(window, cx))
                                }),
                        )
                        .when(sets_up, |menu| {
                            let item = menu_item("settings", "settings", cx.text("drive.settings"));
                            menu.item(item.on_click(move |_, _, cx| {
                                settings.update(cx, |_, cx| cx.emit(SetsUp));
                            }))
                        })
                        .separator()
                        .item(
                            menu_item("stop", "close", cx.text("drive.sync.stop")).on_click(
                                move |_, window, cx| {
                                    stop.update(cx, |this, cx| this.stop(window, cx))
                                },
                            ),
                        )
                    }),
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
                    .says(asked.lead)
                    .when(!some.is_empty(), |asked| {
                        asked.child(column().gap(px(4.)).children(some))
                    })
                    .when(more > 0, |asked| {
                        let more =
                            cx.text_with("drive.sync.question.more", &[("count", more.into())]);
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
                                        .worded(cx.text("drive.sync.answer.moved"))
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
                                        .worded(cx.text("drive.sync.tryAgain"))
                                        .named("again")
                                        .on_click(cx.listener(|this, _, _, cx| this.try_again(cx))),
                                )
                            }),
                    ),
            )
            .child(self.menu(cx).flex_none())
            .named("question")
    }

    fn moving(&self, moving: &[Moving], cx: &App) -> Div {
        column()
            .gap(px(12.))
            .children(moving.iter().enumerate().map(|(at, one)| {
                let said = if one.up {
                    "drive.sync.moving.up"
                } else {
                    "drive.sync.moving.down"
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
                            .child(
                                quiet(cx.text_with("drive.sync.moving.of", &of), cx).flex_none(),
                            ),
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
    pub(crate) fn few(
        &self,
        list: &'static str,
        title: SharedString,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if rows.is_empty() {
            return None;
        }
        let rows = self.first_few(list, rows, cx);
        let card = block(title, None, vec![], cx).gap(px(4.)).child(rows);
        Some(card.relative().named(list))
    }
    pub(crate) fn first_few(
        &self,
        list: &'static str,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let count = rows.len();
        let more = count.saturating_sub(FEW);
        let all = more == 0 || self.whole.contains(&list);
        let rows = rows.into_iter().take(if all { count } else { FEW });
        // Lists stand beside each other here, and a button in a line is told by what is around it.
        let rows = div().id(list).child(lines(rows.collect(), cx));
        column().child(rows).when(!all, |rows| {
            let more = cx.text_with("drive.sync.more", &[("count", more.into())]);
            rows.child(
                row().pt(px(8.)).pb(px(4.)).child(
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
        })
    }

    /// What does not go on without the person: files with two versions first, and then what cannot go as it is.
    fn needs(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let conflicts = shown.status.conflicts.iter().rev().enumerate();
        let conflicts = conflicts.map(|(at, conflict)| self.conflict(at, conflict, shown, cx));
        let mut rows: Vec<_> = conflicts.collect();
        rows.extend(self.taken_out(&shown.status.taken_out, cx));
        rows.extend(self.trouble_rows(Weight::Attention, shown, cx));
        self.few("needs", cx.text("drive.sync.troubles"), rows, cx)
    }

    pub(crate) fn troubles(
        &self,
        weight: Weight,
        shown: &Shown,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let rows = self.trouble_rows(weight, shown, cx);
        self.few("told", cx.text("drive.sync.troubles.told"), rows, cx)
    }
    fn trouble_rows(&self, weight: Weight, shown: &Shown, cx: &App) -> Vec<AnyElement> {
        let paint = cx.paint();
        let (list, look) = match weight {
            Weight::Attention => ("attention", ("error", paint.error)),
            Weight::Waiting => ("waiting", ("schedule", paint.warning)),
            Weight::Told => ("told", ("info", paint.on_surface_variant)),
        };
        let troubles = shown.status.troubles.iter();
        let troubles = troubles.filter(|trouble| trouble.why.weight() == weight);
        let rows = troubles.enumerate().map(|(at, trouble)| {
            let show = self.show(trouble, shown, &format!("{list} {at}"), cx);
            line(look, &trouble.path, why(&trouble.why, cx), show, cx)
        });
        rows.collect()
    }

    /// Leads to a file that did not go: here where it is here, and in Drive otherwise.
    fn show(&self, trouble: &Trouble, shown: &Shown, id: &str, cx: &App) -> Option<AnyElement> {
        let here = trouble.here.as_ref().map(|path| shown.folder.join(path));
        let there = trouble.id.clone();
        let button =
            tiny_button(SharedString::from(id.to_owned())).label(cx.text("drive.sync.show"));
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

    /// Links that were taken out of the folder, or removed without the bin: one line about all of them.
    fn taken_out(&self, all: &[TakenOut], cx: &mut Context<Self>) -> Option<AnyElement> {
        let first = all.first()?;
        let given = [("others", (all.len() - 1).into())];
        let said = cx.text_with("drive.sync.takenOut", &given);
        let look = ("link", cx.paint().warning);
        let answers = [
            (false, "keep there", "drive.sync.takenOut.keep"),
            (true, "bin there", "drive.sync.answer.toTrash"),
        ];
        let answers = answers.map(|(to_bin, name, text)| {
            small_button(name)
                .worded(cx.text(text))
                .named(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((sync, _)) = this.sync(cx) {
                        sync.taken_out(to_bin);
                    }
                }))
        });
        let line = line(look, &first.path, said, None, cx);
        Some(self.with_answers(line, answers))
    }

    /// A file that both sides changed. Both versions are here, and the person says which one has the name.
    fn conflict(
        &self,
        at: usize,
        conflict: &Conflict,
        shown: &Shown,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let copy = shown.folder.join(&conflict.copy);
        let show = tiny_button(("conflict", at))
            .label(cx.text("drive.sync.show"))
            .on_click(move |_, _, cx| cx.reveal_path(&copy))
            .into_any_element();
        let name = conflict.copy.rsplit('/').next().unwrap_or(&conflict.copy);
        let given = [
            ("time", cx.clock().short(conflict.at_ms).into()),
            ("name", name.into()),
        ];
        let said = cx.text_with("drive.sync.conflict.lead", &given);
        let look = ("call_split", cx.paint().warning);
        let answers = [
            (Keep::Mine, "mine", "drive.sync.conflict.mine"),
            (Keep::Theirs, "theirs", "drive.sync.conflict.theirs"),
            (Keep::Both, "both", "drive.sync.conflict.both"),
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
        self.with_answers(line(look, &conflict.of, said, Some(show), cx), answers)
    }
    fn with_answers<const MANY: usize>(
        &self,
        line: AnyElement,
        answers: [impl IntoElement; MANY],
    ) -> AnyElement {
        column()
            .child(line)
            .child(
                row()
                    .flex_wrap()
                    .ps(px(TILE + 12.))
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
}

/// An entry of a list: the file it is about, by its path in the folder, what is to be said, and a button.
pub(crate) fn line(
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

/// A file or a folder, or the nearest folder around it that is still there where it is gone by now.
pub(crate) fn there(path: &Path) -> &Path {
    let there = path.ancestors().find(|path| path.exists());
    there.unwrap_or(path)
}

/// What is left to go, how fast it goes and when it is done, as far as that can be said.
fn progress(shown: &Shown, cx: &App) -> Option<SharedString> {
    // A few files say themselves how much of them is left.
    let more = shown.status.waiting > shown.status.moving.len();
    let left = if more {
        shown.status.left
    } else {
        Left::default()
    };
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
            0 | 1 => "drive.sync.left.moment",
            2..60 => "drive.sync.left.minutes",
            _ => "drive.sync.left.hours",
        };
        cx.text_with(text, &given).to_string()
    });
    let said = [
        much(left.up, "drive.sync.left.up"),
        much(left.down, "drive.sync.left.down"),
        (shown.speed > 0).then(|| speed(shown.speed, cx).to_string()),
        time,
    ];
    let said: Vec<String> = said.into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" \u{b7} ").into())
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
