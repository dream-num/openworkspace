//! What is in the synced folder and where its bytes are: the folders that are kept and what is in each, however deep.
//! Of everything one sees whether it is here, and for each it can be chosen anew.

use super::{
    on::{TILE, folder_icon, folder_tile, there},
    open::{Then, came},
    trouble::why,
    view::{Part, SyncFolder},
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Hsla, IntoElement, MouseButton, Role, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::menu::{DropdownMenu, PopupMenu};
use ows_sync::{
    known::Choice,
    remote::Id,
    report::{Trouble, Weight, Why},
    run::{Place, Shown, Sync},
    stand::{Amount, Inside},
};
use ows_ui::{
    Loaded, Named, Paints, Route, Words,
    cards::lines,
    kind,
    parts::{
        Worded, card, column, failed, glyph, icon_button, menu_choice, menu_item, quiet, row,
        small_button, symbol, waiting_rows,
    },
    pieces::soft_tile,
    tip::Tip,
    when::size,
    work::{apart, aside},
};

/// So many entries of a folder are drawn, and so many more each time the person asks for them.
pub(crate) const STEP: usize = 50;

/// A folder that is looked into, and the one it is in before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub id: Id,
    pub name: String,
}

/// Where the bytes of an entry are. Of a folder it says this of all that is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Away,
    Here,
    Always,
    Going,
}
impl How {
    fn of(one: &Inside, goes: bool) -> Self {
        let is_away = one.amount.away.files + one.amount.coming.files > 0;
        let is_kept = one.choice == Choice::Kept;
        match (is_away, is_kept) {
            _ if goes || one.is_missing => Self::Going,
            // It is to be here, and is not yet.
            (true, true) => Self::Going,
            (true, false) => Self::Away,
            (false, true) => Self::Always,
            (false, false) => Self::Here,
        }
    }
}

/// The sign at the end of a line. Its words are shown under a resting pointer and read aloud.
pub(super) struct Sign {
    /// What the tour finds it by.
    pub name: &'static str,
    pub icon: &'static str,
    pub color: Hsla,
    pub words: SharedString,
}

impl Sign {
    /// None for a document of the workspace: it is a link, and there is nothing of it that could be here or not.
    pub fn of(one: &Inside, path: &str, goes: bool, shown: &Shown, cx: &App) -> Option<Self> {
        let paint = cx.paint();
        let sign = |name, icon, color, words| {
            Some(Self {
                name,
                icon,
                color,
                words,
            })
        };
        let of_it = |id: &Option<Id>| id.as_deref() == Some(one.id.as_str());
        let trouble = shown.status.troubles.iter().find(|one| of_it(&one.id));
        let attention = |words| sign("problem", "error", paint.error, words);
        if shown.status.conflicts.iter().any(|one| of_it(&one.id)) {
            return attention(cx.text("drive.sync.conflicts"));
        }
        if let Some(Trouble { why: what, .. }) = trouble {
            let words = why(what, cx);
            return match what.weight() {
                Weight::Attention => attention(words),
                Weight::Waiting => sign("waits", "schedule", paint.warning, words),
                // Its line says why.
                Weight::Told => {
                    let words = cx.text("drive.sync.stand.never");
                    sign("away", "cloud", paint.on_surface_variant, words)
                }
            };
        }
        if one.document.is_some() {
            return None;
        }
        if one.is_folder && has_trouble(path, &shown.status.troubles) {
            return attention(cx.text("drive.sync.stand.within"));
        }
        let words = |id: &str| cx.text(id);
        match How::of(one, goes) {
            How::Away if one.is_folder => {
                let words = words("drive.sync.stand.away.folder");
                sign("away", "cloud", paint.on_surface_variant, words)
            }
            How::Away => {
                let words = words("drive.sync.stand.away");
                sign("away", "cloud", paint.on_surface_variant, words)
            }
            How::Here => {
                let words = words("drive.sync.stand.here");
                sign("here", "check_circle", paint.success, words)
            }
            How::Always => {
                let words = words("drive.sync.stand.always");
                sign("always", "check_circle-fill", paint.success, words)
            }
            How::Going => {
                let words = words("drive.sync.stand.going");
                sign("going", "refresh", paint.primary, words)
            }
        }
    }
}

impl Sign {
    fn draw(self, one: &Inside) -> AnyElement {
        div()
            .id("sign")
            .relative()
            .flex_none()
            .p(px(4.))
            .child(symbol(self.icon).size(px(20.)).text_color(self.color))
            .tip(self.words)
            .named(format!("{} {}", self.name, one.name))
            .into_any_element()
    }
}

/// The icon of a folder that is kept, or of what a file is.
fn tile(one: &Inside, cx: &App) -> Div {
    if one.is_folder {
        return folder_tile(folder_icon(&one.id), cx);
    }
    let document = one.document.as_deref().unwrap_or_default();
    let (mark, color) = kind::look(kind::of(document, &one.name), cx);
    soft_tile(mark, color, TILE, cx)
}

/// Whether something in the folder at `path` does not go on without the person.
fn has_trouble(path: &str, troubles: &[Trouble]) -> bool {
    let within = |inner: &str| {
        inner
            .strip_prefix(path)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    let attention = |why: &Why| why.weight() == Weight::Attention;
    troubles
        .iter()
        .any(|trouble| attention(&trouble.why) && within(&trouble.path))
}

/// Whether a file never comes here, as a protected one, and why.
fn never<'a>(one: &Inside, shown: &'a Shown) -> Option<&'a Why> {
    let of_it = |trouble: &&Trouble| trouble.id.as_ref() == Some(&one.id);
    let trouble = shown.status.troubles.iter().find(of_it)?;
    (one.is_missing && trouble.why.weight() == Weight::Told).then_some(&trouble.why)
}

/// How much something is, and how much of it is here where that is not all of it.
fn much(one: &Inside, cx: &App) -> Option<SharedString> {
    let Amount { here, away, coming } = one.amount;
    let said = |bytes: u64| size(bytes as i64);
    let all = here.bytes + away.bytes + coming.bytes;
    match (here.files, away.files + coming.files) {
        (0, 0) => None,
        (0, _) | (_, 0) => Some(said(all).into()),
        _ if one.choice == Choice::Kept => {
            let given = [
                ("done", said(here.bytes).into()),
                ("size", said(all).into()),
            ];
            Some(cx.text_with("drive.sync.moving.of", &given))
        }
        _ => {
            let given = [
                ("here", said(here.bytes).into()),
                ("away", said(all - here.bytes).into()),
            ];
            Some(cx.text_with("drive.sync.amount.both", &given))
        }
    }
}

fn of_place(place: &Place) -> Inside {
    Inside {
        id: place.id.clone(),
        name: place.name.clone(),
        is_folder: place.is_folder,
        document: None,
        choice: place.choice,
        is_own: true,
        amount: place.amount,
        is_missing: false,
    }
}

impl SyncFolder {
    /// What is shown under how things stand, when the person looks at the files.
    pub(crate) fn files(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let list = if self.way.is_empty() {
            let places: Vec<Inside> = shown.places.iter().map(of_place).collect();
            column()
                .child(self.rows(&places, shown, cx))
                .children(self.own(shown, cx))
        } else {
            column()
                .gap(px(4.))
                .child(self.draw_way(cx))
                .child(match &self.inside {
                    Loaded::Waiting => waiting_rows(4),
                    Loaded::Failed(error) => div().child(failed(
                        error,
                        cx.listener(|this, _, _, cx| this.look(cx)),
                        cx,
                    )),
                    Loaded::Ready(inside) if inside.is_empty() => div()
                        .py(px(16.))
                        .child(quiet(cx.text("drive.sync.inside.nothing"), cx))
                        .relative()
                        .named("nothing"),
                    Loaded::Ready(inside) => self.rows(inside, shown, cx),
                })
        };
        card(cx)
            .w_full()
            .px(px(16.))
            .py(px(if self.way.is_empty() { 4. } else { 8. }))
            .child(list)
    }

    /// The way to the folder that is looked into, and back.
    fn draw_way(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let last = self.way.len() - 1;
        let steps = self.way.iter().enumerate().map(|(at, step)| {
            let name = div()
                .min_w_0()
                .truncate()
                .child(ows_ui::cut::cut(step.name.clone()));
            if at == last {
                return name.font_weight(ows_ui::MEDIUM).into_any_element();
            }
            let id = SharedString::from(format!("step {}", step.id));
            row()
                .min_w_0()
                .gap(px(4.))
                .child(
                    name.id(id)
                        .role(Role::Button)
                        .aria_label(step.name.clone())
                        .relative()
                        .px(px(4.))
                        .rounded(px(4.))
                        .tab_index(0)
                        .cursor_pointer()
                        .text_color(paint.on_surface_variant)
                        .hover(|step| step.bg(paint.state_hover))
                        .focus_visible(|step| step.bg(paint.state_hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.back_to(at + 1, cx)))
                        .named(format!("step {}", step.name)),
                )
                .child(
                    symbol("chevron_right")
                        .size(px(16.))
                        .flex_none()
                        .text_color(paint.on_surface_variant),
                )
                .into_any_element()
        });
        let steps: Vec<_> = steps.collect();
        let up = cx.listener(|this, _, _, cx| this.back_to(this.way.len() - 1, cx));
        row()
            .h(px(36.))
            .gap(px(6.))
            .child(
                icon_button("up", "arrow_back", cx.text("drive.sync.up"))
                    .on_click(up)
                    .named("up"),
            )
            .children(steps)
    }

    fn rows(&self, entries: &[Inside], shown: &Shown, cx: &mut Context<Self>) -> Div {
        let more = entries.len().saturating_sub(self.most);
        let rows = entries.iter().take(self.most);
        let rows = rows.map(|one| self.entry(one, shown, cx)).collect();
        column().child(lines(rows, cx)).when(more > 0, |list| {
            let words = cx.text_with("drive.sync.more", &[("count", more.into())]);
            list.child(
                row().py(px(8.)).child(
                    small_button("more entries")
                        .worded(words)
                        .dropdown_caret(true)
                        .named("more entries")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.most += 4 * STEP;
                            cx.notify();
                        })),
                ),
            )
        })
    }

    fn entry(&self, one: &Inside, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let steps = self.way.iter().map(|step| step.name.as_str());
        let path = steps
            .chain([one.name.as_str()])
            .collect::<Vec<_>>()
            .join("/");
        let moves = shown
            .status
            .moving
            .iter()
            .any(|moving| moving.id.as_ref() == Some(&one.id));
        let goes = !one.is_folder && (moves || self.fetching.contains(&one.id));
        let sign = Sign::of(one, &path, goes, shown, cx);
        let never = never(one, shown);
        let under = match never {
            Some(reason) => Some(why(reason, cx)),
            None if one.document.is_some() => Some(cx.text("drive.sync.inside.document")),
            None => much(one, cx),
        };
        // What has no bytes here has its page in the client, and nothing to choose.
        let is_there = one.document.is_some() || never.is_some();
        let pressed = one.clone();
        row()
            .id(SharedString::from(format!("entry {}", one.id)))
            .role(Role::Button)
            .aria_label(match &sign {
                Some(sign) => SharedString::from(format!("{}, {}", one.name, sign.words)),
                None => one.name.clone().into(),
            })
            .relative()
            .tab_index(0)
            .mx(px(-8.))
            .px(px(8.))
            .py(px(8.))
            .gap(px(12.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|row| row.bg(paint.state_hover))
            .focus_visible(|row| row.bg(paint.state_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                if pressed.is_folder {
                    this.enter(&pressed, cx);
                } else if is_there {
                    ows_ui::open(Route::of(["file", pressed.id.as_str()]), window, cx);
                } else {
                    this.fetch(&pressed.id, Then::Open, window, cx);
                }
            }))
            .child(tile(one, cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(ows_ui::MEDIUM)
                            .child(ows_ui::cut::cut(one.name.clone())),
                    )
                    .children(under.map(|under| quiet(under, cx))),
            )
            .children(sign.map(|sign| sign.draw(one)))
            .child(if is_there {
                // The menu's place, so that the signs of all lines stand under each other.
                div().flex_none().size(px(28.)).into_any_element()
            } else {
                self.menu_of(one, path, shown, cx)
            })
            .named(format!("kept {}", one.name))
            .into_any_element()
    }

    /// What can be done with an entry: with its bytes, and with the file itself.
    fn menu_of(
        &self,
        one: &Inside,
        path: String,
        shown: &Shown,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = cx.text_with("drive.sync.menu.of", &[("name", one.name.as_str().into())]);
        let (this, of) = (cx.entity(), one.clone());
        let place = shown.folder.join(path);
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let fetch = |then: Then| {
                let (this, id) = (this.clone(), of.id.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |this, cx| this.fetch(&id, then, window, cx));
                }
            };
            let is_here = of.amount.away.files + of.amount.coming.files == 0 && !of.is_missing;
            let menu = if of.is_folder {
                let place = place.clone();
                menu.item(
                    menu_item(
                        "open entry",
                        "folder_open",
                        cx.text("drive.sync.openFolder"),
                    )
                    .on_click(move |_, _, cx| cx.open_with_system(there(&place))),
                )
            } else {
                let open = menu_item("open entry", "visibility", cx.text("drive.sync.open"));
                let menu = menu.item(open.on_click(fetch(Then::Open)));
                if is_here {
                    let show = menu_item("show entry", "folder_open", cx.text("drive.sync.reveal"));
                    menu.item(show.on_click(fetch(Then::Show)))
                } else {
                    let now = menu_item("fetch", "download", cx.text("drive.sync.fetch"));
                    menu.item(now.on_click(fetch(Then::Nothing)))
                }
            };
            let menu = menu.separator().item(this.read(cx).always(&of, &this, cx));
            menu.when(of.amount.here.bytes > 0, |menu| {
                let (this, id) = (this.clone(), of.id.clone());
                menu.item(
                    menu_item("free up", "cloud", cx.text("drive.sync.freeUp")).on_click(
                        move |_, _, cx| {
                            this.update(cx, |this, cx| {
                                this.with(cx, |sync| sync.free_up(&id));
                            })
                        },
                    ),
                )
            })
        };
        div()
            .relative()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                icon_button("menu of", "more_vert", label)
                    .dropdown_menu_with_anchor(Anchor::TopRight, menu),
            )
            .named(format!("menu {}", one.name))
            .into_any_element()
    }

    /// Whether all of it is always here, as what is on or off in a menu.
    fn always(
        &self,
        of: &Inside,
        this: &gpui::Entity<Self>,
        cx: &App,
    ) -> gpui_component::menu::PopupMenuItem {
        let is_kept = of.choice == Choice::Kept;
        let other = if is_kept {
            Choice::Fetched
        } else {
            Choice::Kept
        };
        let (this, id) = (this.clone(), of.id.clone());
        menu_choice("always here", cx.text("drive.sync.always"), is_kept).on_click(
            move |_, _, cx| {
                this.update(cx, |this, cx| this.with(cx, |sync| sync.choose(&id, other)));
            },
        )
    }

    /// The files and folders for which something else was chosen than for what is around them.
    fn own(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        const LIST: &str = "own";
        if shown.chosen.is_empty() {
            return None;
        }
        let is_open = self.whole.contains(&LIST);
        let count = shown.chosen.len();
        let head = small_button("own")
            .worded(cx.text_with("drive.sync.own", &[("count", count.into())]))
            .icon(glyph("tune"))
            .dropdown_caret(true)
            .on_click(cx.listener(|this, _, _, cx| {
                match this.whole.iter().position(|list| *list == LIST) {
                    Some(at) => drop(this.whole.remove(at)),
                    None => this.whole.push(LIST),
                }
                cx.notify();
            }))
            .named("own");
        let rows = shown.chosen.iter().map(|place| {
            let one = of_place(place);
            let within = place.path.rsplit_once('/').map(|(within, _)| within);
            row()
                .id(SharedString::from(format!("own {}", place.id)))
                .relative()
                .py(px(8.))
                .gap(px(12.))
                .child(tile(&one, cx))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .font_weight(ows_ui::MEDIUM)
                                .child(ows_ui::cut::cut(place.name.clone())),
                        )
                        .children(within.map(|within| quiet(within.to_owned(), cx).truncate())),
                )
                .children(Sign::of(&one, &place.path, false, shown, cx).map(|sign| sign.draw(&one)))
                .child(self.menu_of(&one, place.path.clone(), shown, cx))
                .named(format!("own {}", place.name))
                .into_any_element()
        });
        let rows: Vec<_> = if is_open { rows.collect() } else { vec![] };
        Some(
            column()
                .py(px(8.))
                .gap(px(4.))
                .border_t_1()
                .border_color(cx.paint().divider_soft)
                .child(row().child(head))
                .when(is_open, |own| own.child(lines(rows, cx))),
        )
    }

    /// Something the engine does at once, after which the list is another.
    pub(crate) fn with(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&Sync)) {
        if let Some((sync, _)) = self.sync(cx) {
            act(sync);
        }
        self.look(cx);
    }

    fn enter(&mut self, folder: &Inside, cx: &mut Context<Self>) {
        self.way.push(Step {
            id: folder.id.clone(),
            name: folder.name.clone(),
        });
        self.anew(cx);
    }
    fn back_to(&mut self, steps: usize, cx: &mut Context<Self>) {
        self.way.truncate(steps);
        self.anew(cx);
    }
    fn anew(&mut self, cx: &mut Context<Self>) {
        (self.inside, self.most) = (Loaded::Waiting, STEP);
        self.look(cx);
        cx.notify();
    }

    /// Asks what is in the folder that is looked into. What is there already stays until the answer comes.
    pub(crate) fn look(&mut self, cx: &mut Context<Self>) {
        let Some(Step { id, .. }) = self.way.last().cloned() else {
            return;
        };
        if self.looks {
            self.looks_again = true;
            return;
        }
        let Some((sync, _)) = self.sync(cx) else {
            return;
        };
        let answer = sync.inside(&id);
        self.looks = true;
        let answer = aside(move || answer.recv());
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.looks = false;
                let is_shown = this.way.last().is_some_and(|step| step.id == id);
                // Without an answer the folder is being closed, and all of this goes.
                if let (true, Ok(Ok(inside))) = (is_shown, answer) {
                    this.inside = Loaded::Ready(inside);
                }
                if std::mem::take(&mut this.looks_again) || !is_shown {
                    this.look(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Gets a file and goes on with it. One that is here goes on at once.
    fn fetch(&mut self, id: &Id, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        let Some((sync, _)) = self.sync(cx) else {
            return;
        };
        if self.fetching.contains(id) {
            return;
        }
        let answer = sync.fetch(id);
        let answer = apart(move || answer.recv());
        self.fetching.insert(id.clone());
        let id = id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            // The file opens even where this page was left meanwhile.
            if let Ok(Ok(fetched)) = answer {
                let _ = cx.update(|window, cx| came(fetched, then, &id, window, cx));
            }
            let _ = this.update(cx, |this, cx| {
                this.fetching.remove(&id);
                this.look(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The line over what is shown: the files, what happened, and what is set.
    pub(crate) fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let parts = [
            (Part::Files, "part files", "drive.sync.part.files"),
            (Part::Activity, "part activity", "drive.sync.part.activity"),
        ];
        let tabs = parts.map(|(part, name, text)| {
            ows_ui::pieces::tab(name, cx.text(text), self.part == part, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.part = part;
                    cx.notify();
                }))
                .named(name)
        });
        let choose = small_button("choose")
            .icon(glyph("checklist"))
            .worded(cx.text("drive.sync.choose"))
            .named("choose")
            .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx)));
        row()
            .border_b_1()
            .border_color(cx.paint().outline_variant)
            .child(
                ows_ui::pieces::tabs(cx)
                    .border_b_0()
                    .px(px(2.))
                    .flex_1()
                    .children(tabs),
            )
            .when(self.part == Part::Files && self.way.is_empty(), |line| {
                line.child(choose)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_sync::first::Much;

    fn one(choice: Choice, here: usize, away: usize) -> Inside {
        let much = |files: usize| Much {
            files,
            bytes: files as u64 * 10,
        };
        Inside {
            id: "one".into(),
            name: "One".into(),
            is_folder: true,
            document: None,
            choice,
            is_own: false,
            amount: Amount {
                here: much(here),
                away: much(away),
                coming: Much::default(),
            },
            is_missing: false,
        }
    }

    #[test]
    fn a_sign_says_where_the_bytes_are() {
        let how = |choice, here, away| How::of(&one(choice, here, away), false);
        assert_eq!(how(Choice::Kept, 3, 0), How::Always);
        assert_eq!(how(Choice::Kept, 1, 2), How::Going);
        assert_eq!(how(Choice::Fetched, 3, 0), How::Here);
        assert_eq!(how(Choice::Fetched, 1, 2), How::Away);
        // An empty folder is here.
        assert_eq!(how(Choice::Fetched, 0, 0), How::Here);
        assert_eq!(How::of(&one(Choice::Fetched, 0, 1), true), How::Going);
        // What is not here yet is no less on its way for not standing in the folder.
        let mut half = one(Choice::Kept, 3, 0);
        half.amount.coming = Much {
            files: 1,
            bytes: 10,
        };
        assert_eq!(How::of(&half, false), How::Going);
        let missing = Inside {
            is_missing: true,
            ..one(Choice::Kept, 0, 0)
        };
        assert_eq!(How::of(&missing, false), How::Going);
    }

    #[test]
    fn a_folder_says_that_something_in_it_waits_for_the_person() {
        let troubles = [
            ("My files/Team/Film.mov", Why::TooLarge(None)),
            ("My files/Teams.txt", Why::Locked),
        ];
        let troubles = troubles.map(|(path, why)| Trouble {
            path: path.into(),
            id: None,
            here: Some(path.into()),
            why,
        });
        assert!(has_trouble("My files", &troubles));
        assert!(has_trouble("My files/Team", &troubles));
        assert!(!has_trouble("My files/Tea", &troubles));
        // What waits goes on by itself.
        assert!(!has_trouble("My files", &troubles[1..]));
    }
}
