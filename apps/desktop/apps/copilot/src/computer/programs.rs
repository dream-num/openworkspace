//! The settings of the agent programs on the person's computers: those on this one, which are looked for only once the
//! person asks for it, and those they connected on others. The page's `DeviceSettings.tsx`, and what only a client on
//! the computer can do: to connect one, and to give it more.

use super::{
    ALWAYS, Computer, OUTSIDE, Obstacle,
    choice::{Level, allows_terminal, in_terminal, obstacle, trouble},
    connect::{Connect, pick_folder},
    folder_stands,
    lines::{self, Given, Open, Room, Set, line},
    says,
};
use crate::setting::{card, says as explains};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable, button::ButtonVariants, input::InputState, menu::DropdownMenu, spinner::Spinner,
};
use ows_api::copilot::{
    DeviceUpdateInput,
    device_list::{Allowed, Device},
};
use ows_harness::{
    Can, Kind, Problem, Program,
    runner::{Kept, Why, try_out},
    work::Trouble,
};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Sides, When, Words,
    cards::copied,
    cut::cut,
    parts::{
        Ask, Worded, button, column, failed, field, heading, icon_button, input, menu_danger,
        menu_item, row, small_button, symbol, toast, toast_problem, tonal,
    },
    work,
};
use std::{
    collections::HashSet,
    sync::{Arc, atomic::AtomicBool},
};

/// What a program is asked to see that it answers. It costs next to nothing.
pub const QUESTION: &str = "Reply with one word: ready";

/// The programs of this computer, once the person had them looked for.
enum Search {
    Not,
    Going,
    Done(Vec<Program>),
}

pub struct Programs {
    computer: Entity<Computer>,
    search: Search,
    /// Connections whose program is asked something now.
    asking: HashSet<String>,
    /// Ends what is asked once nobody looks any more.
    stop: Arc<AtomicBool>,
    _changed: Subscription,
}
impl Drop for Programs {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// Where a program is, from here.
#[derive(Clone, Copy)]
enum Place<'a> {
    Here(&'a Kept),
    /// It is on this computer, which does not have its key any more.
    Lost,
    Elsewhere,
}

impl Programs {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let computer = Computer::of(cx);
        let _changed = cx.observe(&computer, |_, _, cx| cx.notify());
        computer.update(cx, |computer, cx| computer.read(cx));
        Self {
            computer,
            search: Search::Not,
            asking: HashSet::new(),
            stop: Arc::default(),
            _changed,
        }
    }

    /// Looks for the programs that the organization allows and that are not connected here yet.
    fn look(&mut self, cx: &mut Context<Self>) {
        if matches!(self.search, Search::Going) {
            return;
        }
        self.search = Search::Going;
        let kinds = self.offered(cx);
        let look = self.computer.read(cx).means.look.clone();
        let found = work::apart(move || look(&kinds));
        cx.spawn(async move |this, cx| {
            let found = found.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.search = Search::Done(found);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    /// The programs that can be connected on this computer.
    fn offered(&self, cx: &App) -> Vec<Kind> {
        let computer = self.computer.read(cx);
        let Some(allowed) = computer.allowed() else {
            return vec![];
        };
        let devices = computer.list.ready().map(|list| &list.devices[..]);
        let is_here = |kind: &Kind| {
            let mut devices = devices.unwrap_or_default().iter();
            devices.any(|one| one.device == computer.installation && one.agent == kind.id())
        };
        Kind::ALL
            .into_iter()
            .filter(|kind| allowed.agents.iter().any(|id| id == kind.id()) && !is_here(kind))
            .collect()
    }

    fn connect(&self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        Connect::open(self.computer.clone(), kind, window, cx);
    }
    fn change(&self, update: DeviceUpdateInput, cx: &mut Context<Self>) {
        self.computer
            .update(cx, |computer, cx| computer.change(update, cx));
    }

    /// Asks the program of a connection something harmless, to see that it answers.
    fn test(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let computer = self.computer.read(cx);
        let Some(kept) = computer.here(&id) else {
            return;
        };
        let Some(kind) = Kind::of(&kept.agent) else {
            return;
        };
        if !self.asking.insert(id.clone()) {
            return;
        }
        let list = computer.list.ready();
        let device = list.and_then(|list| list.devices.iter().find(|one| one.id == id));
        let terminal = device.is_some_and(|device| in_terminal(device, computer.allowed()));
        let (folder, means) = (kept.folder.clone(), computer.means.clone());
        let stop = self.stop.clone();
        let answer = work::apart(move || {
            let programs = (means.look)(&[kind]);
            let program = programs.first().ok_or(Why::Problem(Problem::Missing))?;
            let folder = folder.as_deref();
            try_out(program, &means.place, folder, terminal, QUESTION, &stop)
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                this.asking.remove(&id);
                let given = [("name", kind.name().into())];
                match answer {
                    Ok(_) => toast(
                        cx.text_with("copilot.computer.answered", &given),
                        window,
                        cx,
                    ),
                    Err(why) => {
                        let why = says(kind, &why, cx.language());
                        ows_ui::parts::toast_note(why, window, cx);
                    }
                }
                // What it showed about the program is seen with the next look at it.
                this.computer
                    .update(cx, |computer, cx| computer.check(&id, cx));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn rename(&self, device: &Device, window: &mut Window, cx: &mut Context<Self>) {
        let (id, now) = (device.id.clone(), device.device_name.clone());
        let name = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(now, window, cx);
            state
        });
        let (shown, written, computer) = (name.clone(), name.clone(), self.computer.clone());
        let is_named = move |cx: &App| !name.read(cx).value().trim().is_empty();
        let title = cx.text("copilot.device.rename");
        let ask = Ask::new(title.clone(), cx.text("ui.save"));
        ask.width(440.).ready(is_named).open(
            move |_, cx| {
                let label = cx.text("copilot.device.computer");
                let name = input(&shown, cx).aria_label(label.clone());
                let name = div().relative().child(name).named("computer-name");
                field(label, name, cx).into_any_element()
            },
            move |_, cx| {
                let name: String = written.read(cx).value().trim().chars().take(80).collect();
                if name.is_empty() {
                    return false;
                }
                let update = DeviceUpdateInput {
                    id: id.clone(),
                    device_name: Some(name),
                    ..Default::default()
                };
                computer.update(cx, |computer, cx| computer.change(update, cx));
                true
            },
            window,
            cx,
        );
    }

    fn remove(&self, device: &Device, window: &mut Window, cx: &mut Context<Self>) {
        let given = named(device);
        let (id, computer) = (device.id.clone(), self.computer.clone());
        ows_ui::parts::confirm(
            cx.text_with("copilot.device.removeTitle", &given),
            cx.text_with("copilot.device.removeText", &given[..1]),
            cx.text("ui.remove"),
            true,
            move |window, cx| {
                let shown = window.window_handle();
                let said = cx.text("copilot.computer.removed");
                let then = move |answer: ows_ui::Answer<()>, cx: &mut App| {
                    let _ = shown.update(cx, |_, window, cx| match answer {
                        Ok(()) => toast(said, window, cx),
                        Err(error) => toast_problem(&error, window, cx),
                    });
                };
                computer.update(cx, |computer, cx| computer.remove(id.clone(), cx, then));
            },
            window,
            cx,
        );
    }

    /// One program: where it is, how it stands, what it may do, and what can be done with it.
    fn program(
        &self,
        device: &Device,
        place: Place,
        allowed: Option<&Allowed>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let given = named(device);
        let computer = self.computer.read(cx);
        let refused = trouble(device, allowed) == Some(Obstacle::Refused);
        let turns = matches!(place, Place::Here(kept) if turns(kept, device, allowed));
        let (checking, asking) = (
            turns || computer.is_checking(&device.id),
            self.asking.contains(&device.id),
        );
        let wrong = computer.wrong.clone().filter(|(id, _)| *id == device.id);
        let sign = row()
            .flex_none()
            .justify_center()
            .size(px(36.))
            .rounded(px(12.))
            .bg(paint.surface_container_highest)
            .text_color(paint.on_surface_variant)
            .child(symbol("computer").size(px(20.)));
        let version = matches!(place, Place::Here(_)).then(|| {
            let version = device.version.as_ref()?;
            let version = [("version", version.into())];
            Some(cx.text_with("copilot.computer.version", &version))
        });
        let mut about = vec![SharedString::from(&device.device_name)];
        about.extend(version.flatten());
        let dot = |color| div().flex_none().size(px(8.)).rounded_full().bg(color);
        let line = |mark: Option<AnyElement>, words: SharedString| {
            row().gap(px(6.)).children(mark).says(words)
        };
        let works = |id: &str| {
            let words = cx.text_with(id, &given[..1]);
            line(Some(Spinner::new().xsmall().into_any_element()), words)
        };
        let stands = if asking {
            works("copilot.computer.testing")
        } else if checking {
            works("copilot.computer.checking")
        } else if device.online {
            let dot = dot(paint.success).into_any_element();
            line(Some(dot), cx.text("copilot.device.online"))
        } else {
            let seen = device.seen_at.map(|at| {
                let time = [("time", cx.short(at as i64).into())];
                cx.text_with("copilot.device.seen", &time)
            });
            line(
                None,
                seen.unwrap_or_else(|| cx.text("copilot.device.offline")),
            )
        };
        let words = column()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(paint.on_surface_variant)
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface)
                    .says(device.name.clone()),
            )
            .child(div().child(SharedString::from(about.join(" \u{b7} "))))
            .child(stands);
        let head = row()
            .items_start()
            .gap(px(12.))
            .child(sign)
            .child(words)
            .child(self.menu(device, place, refused, cx));
        let trouble = self.ails(device, place, allowed, cx);
        let is_new = trouble.is_none() && !in_terminal(device, allowed);
        let is_new = is_new && device.untested == Some(true);
        let new = is_new.then(|| {
            let words = cx.text_with("copilot.device.untested", &given);
            quiet_line("info", words, cx)
        });
        let is_lost = matches!(place, Place::Lost);
        let options = (!refused && !is_lost).then(|| self.options(device, place, allowed, cx));
        let named_as = cx.text_with("copilot.device.on", &given);
        card(cx)
            .id(SharedString::from(format!("program {}", device.id)))
            .relative()
            .role(Role::Group)
            .aria_label(named_as)
            .rounded(px(12.))
            .p(px(16.))
            .gap(px(12.))
            .child(head)
            .children(trouble)
            .children(new)
            .children(options)
            .children(wrong.map(|(_, words)| wrong_line(words, cx)))
            .named(format!("program {}", device.agent))
            .into_any_element()
    }

    /// Why it cannot be used now, and what the person can do about it.
    fn ails(
        &self,
        device: &Device,
        place: Place,
        allowed: Option<&Allowed>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let given = named(device);
        let kind = Kind::of(&device.agent);
        if let (Place::Lost, Some(kind)) = (place, kind) {
            let connect = small_button("connect-again")
                .worded(cx.text("copilot.computer.connectAgain"))
                .on_click(cx.listener(move |this, _, window, cx| this.connect(kind, window, cx)))
                .named("connect-again");
            let part = column()
                .items_to_start()
                .gap(px(8.))
                .child(wrong_line(
                    cx.text_with("copilot.computer.lost", &given[..1]),
                    cx,
                ))
                .children(allowed.is_some().then_some(connect));
            return Some(part.into_any_element());
        }
        let said = trouble(device, allowed);
        let Place::Here(kept) = place else {
            let said = said?;
            return Some(wrong_line(cx.text_with(said.text(), &given), cx).into_any_element());
        };
        if let Some(said @ Obstacle::Refused) = said {
            return Some(wrong_line(cx.text_with(said.text(), &given), cx).into_any_element());
        }
        let id = device.id.clone();
        let again = small_button("check-again")
            .worded(cx.text("copilot.computer.checkAgain"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.computer
                    .update(cx, |computer, cx| computer.check(&id, cx));
            }))
            .named("check-again");
        let part = column().w_full().items_to_start().gap(px(8.));
        if let Some(said @ (Obstacle::Stopped | Obstacle::Untested)) = said {
            // The person may have another version of it by now.
            let words = wrong_line(cx.text_with(said.text(), &given), cx);
            return Some(part.child(words).child(again).into_any_element());
        }
        if turns(kept, device, allowed) {
            // What was found of it as it ran before says nothing any more.
            return None;
        }
        // This computer knows it before the workspace does.
        let checked = kept.checked.as_ref()?;
        let found = checked.trouble?;
        let given_less = !checked.terminal && allows_terminal(allowed);
        let part = match (found, kind) {
            (Trouble::SignedOut, Some(kind)) => part.child(sign_in(kind, cx)).child(again),
            (Trouble::Missing, _) => part
                .child(wrong_line(
                    cx.text_with("copilot.device.blocked.missing", &given),
                    cx,
                ))
                .child(again),
            // The button for another one is in its line.
            _ if !folder_stands(kept) => {
                part.child(wrong_line(cx.text("copilot.computer.folder.gone"), cx))
            }
            // The levels under this say where it works.
            _ if given_less => part
                .child(wrong_line(
                    cx.text_with("copilot.computer.level.fails", &given[..1]),
                    cx,
                ))
                .child(again),
            _ => part
                .child(wrong_line(
                    cx.text_with("copilot.computer.fails", &given[..1]),
                    cx,
                ))
                .child(again),
        };
        Some(part.into_any_element())
    }

    /// Asks for another folder, and gives it to the program.
    fn pick(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.computer.read(cx).means.picked.clone();
        pick_folder(
            picked,
            window,
            cx,
            move |this: &mut Self, folder, window, cx| {
                if !ows_harness::folder_fits(&folder) {
                    let words = cx.text("copilot.computer.folder.wide");
                    return ows_ui::parts::toast_note(words, window, cx);
                }
                this.computer.update(cx, |computer, cx| {
                    computer.takes_folder(&id, Some(folder), cx);
                });
            },
        );
    }

    fn menu(
        &self,
        device: &Device,
        place: Place,
        refused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = cx.text_with("copilot.device.more", &named(device));
        let view = cx.entity();
        let here = matches!(place, Place::Here(_));
        let busy = self.asking.contains(&device.id);
        let (device, name) = (device.clone(), format!("program-more {}", device.agent));
        let more =
            icon_button("program-more", "more_vert", label).dropdown_menu(move |menu, _, cx| {
                let on = |view: &Entity<Self>,
                      then: fn(&mut Self, &Device, &mut Window, &mut Context<Self>)| {
                let (view, device) = (view.clone(), device.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    view.update(cx, |this, cx| then(this, &device, window, cx));
                }
            };
                let mut menu = menu;
                if here && !refused {
                    menu = menu
                        .item(
                            menu_item("program-test", "send", cx.text("copilot.computer.test"))
                                .disabled(busy)
                                .on_click(on(&view, |this, device, window, cx| {
                                    this.test(device.id.clone(), window, cx);
                                })),
                        )
                        .item(
                            menu_item(
                                "program-check",
                                "refresh",
                                cx.text("copilot.computer.checkAgain"),
                            )
                            .on_click(on(
                                &view,
                                |this, device, _, cx| {
                                    this.computer
                                        .update(cx, |computer, cx| computer.check(&device.id, cx));
                                },
                            )),
                        );
                }
                if !refused {
                    menu = menu.item(
                        menu_item("program-rename", "edit", cx.text("copilot.device.rename"))
                            .on_click(on(&view, |this, device, window, cx| {
                                this.rename(device, window, cx);
                            })),
                    );
                }
                menu.item(
                    menu_danger("program-remove", "delete", cx.text("ui.remove"), cx).on_click(on(
                        &view,
                        |this, device, window, cx| {
                            this.remove(device, window, cx);
                        },
                    )),
                )
            });
        div().relative().flex_none().child(more).named(name)
    }

    /// What it may do. To give it more takes the key, which only its own computer has.
    fn options(
        &self,
        device: &Device,
        place: Place,
        allowed: Option<&Allowed>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = device.id.clone();
        let view = cx.entity();
        let kept = match place {
            Place::Here(kept) => Some(kept),
            _ => None,
        };
        // The program can answer on its own computer, and the person would find out here only when they ask.
        let barred = (device.main && kept.is_none() && trouble(device, allowed).is_none())
            .then(|| {
                let there = Device {
                    online: true,
                    ..device.clone()
                };
                obstacle(&there, allowed, false)
            })
            .flatten();
        let barred = barred.map(|why| cx.text_with(why.text(), &named(device)));
        let main = {
            let (view, id) = (view.clone(), id.clone());
            let set = move |on: bool, _: &mut Window, cx: &mut App| {
                let update = DeviceUpdateInput {
                    id: id.clone(),
                    main: Some(on),
                    ..Default::default()
                };
                view.update(cx, |this, cx| this.change(update, cx));
            };
            lines::main(device.main, false, barred, set, cx)
        };
        let terminal = in_terminal(device, allowed);
        let folder = match kept {
            Some(kept) => {
                let (pick, clear) = ((view.clone(), id.clone()), (view.clone(), id.clone()));
                lines::folder(
                    kept.folder.as_deref(),
                    terminal,
                    false,
                    move |window, cx| {
                        let (view, id) = pick.clone();
                        view.update(cx, |this, cx| this.pick(id, window, cx));
                    },
                    move |_, cx| {
                        let computer = clear.0.read(cx).computer.clone();
                        computer.update(cx, |computer, cx| {
                            computer.takes_folder(&clear.1, None, cx);
                        });
                    },
                    cx,
                )
            }
            None => {
                let words = match &device.folder {
                    Some(folder) => {
                        let folder = div().font_weight(MEDIUM).child(cut(folder.clone()));
                        folder.into_any_element()
                    }
                    None => cx.text(lines::no_folder(terminal)).into_any_element(),
                };
                line(cx.text("copilot.device.folder"), words, None, cx)
            }
        };
        let answers = {
            let (view, id) = (view.clone(), id.clone());
            let set = move |choice, _: &mut Window, cx: &mut App| {
                let update = DeviceUpdateInput {
                    id: id.clone(),
                    choice: Some(choice),
                    ..Default::default()
                };
                view.update(cx, |this, cx| this.change(update, cx));
            };
            lines::answers(device, false, set, cx)
        };
        let now = Given::of(device);
        let most = allowed.map_or(Level::Read, |allowed| {
            Level::of(allowed.changes, allowed.outside)
        });
        let checked = kept.and_then(|kept| kept.checked.as_ref());
        // As it runs in the terminal nothing was tried of what holds it.
        let checked = checked.filter(|checked| !checked.terminal);
        let can = checked.map(|checked| Can {
            read: true,
            change: checked.change,
            command: checked.command,
            outside: checked.outside,
        });
        let (open, why) = match kept {
            Some(kept) => {
                let known = Known {
                    name: &device.name,
                    can,
                    has_folder: kept.folder.is_some(),
                    untested: device.untested == Some(true),
                };
                known.within(allowed, now.level, cx)
            }
            None => (
                Open::at(now.level),
                means(now.level, allowed).map(|id| cx.text(id)),
            ),
        };
        let room = Room {
            most,
            terminal: allows_terminal(allowed),
            holds: Kind::of(&device.agent).is_some_and(Kind::holds),
            open,
            remote: allowed.is_some_and(|allowed| allowed.remote),
            always: allowed.is_some_and(|allowed| allowed.asks == ALWAYS),
            here: kept.is_some(),
            busy: false,
        };
        let set = move |to: Set, _: &mut Window, cx: &mut App| {
            let mut update = DeviceUpdateInput {
                id: id.clone(),
                ..Default::default()
            };
            match to {
                Set::Level(level) => {
                    let (changes, outside) = level.rights();
                    (update.changes, update.outside) = (Some(changes), Some(outside));
                }
                Set::Always(always) => {
                    update.asks = Some(if always { ALWAYS } else { OUTSIDE }.into());
                }
                Set::Handover(on) => update.handover = Some(on),
                Set::Remote(on) => update.remote = Some(on),
            }
            view.update(cx, |this, cx| this.change(update, cx));
        };
        let closed = room.is_closed(now).then(|| {
            let words = cx.text_with("copilot.device.turnOnThere", &named(device)[1..2]);
            explains(words, cx).text_size(px(12.)).line_height(px(16.))
        });
        column()
            .gap(px(12.))
            .pt(px(12.))
            .border_t_1()
            .border_color(cx.paint().divider_soft)
            .child(main)
            .child(folder)
            .child(answers)
            .children(lines::rights(now, room, why, set, cx))
            .children(closed)
            .into_any_element()
    }

    /// What can be connected on this computer: nothing is looked for before the person asks for it.
    fn search(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kinds = self.offered(cx);
        if kinds.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let going = matches!(self.search, Search::Going);
        let label = match &self.search {
            Search::Not => "copilot.computer.look",
            Search::Going => "copilot.computer.looking",
            Search::Done(_) => "copilot.computer.lookAgain",
        };
        let look = button("look-for-agents")
            .label(cx.text(label))
            .loading(going)
            .on_click(cx.listener(|this, _, _, cx| this.look(cx)));
        let look = match &self.search {
            Search::Done(_) => look,
            _ => tonal(look, cx),
        };
        let look = div()
            .relative()
            .flex_none()
            .child(look)
            .named("look-for-agents");
        let lead = explains(cx.text("copilot.computer.lookLead"), cx)
            .text_size(px(13.))
            .flex_1()
            .min_w(px(240.));
        let head = row()
            .flex_wrap()
            .gap(px(12.))
            .justify_between()
            .child(lead)
            .child(look);
        let found = match &self.search {
            Search::Done(found) => Some(found),
            _ => None,
        };
        // Only what is on this computer. Where that is nothing, the person hears which ones it could be.
        let found = found.map(|found| {
            let is_there = |kind: &Kind| found.iter().any(|program| program.kind == *kind);
            if !kinds.iter().any(is_there) {
                let names: Vec<_> = kinds.iter().map(|kind| kind.name()).collect();
                let names = [("names", names.join(cx.language().comma()).into())];
                let words = cx.text_with("copilot.computer.nothingFound", &names);
                let words = explains(words, cx).text_size(px(13.));
                return words.relative().named("found nothing").into_any_element();
            }
            let programs = kinds
                .iter()
                .filter_map(|kind| found.iter().find(|program| program.kind == *kind));
            let lines = programs.map(|program| {
                let kind = program.kind;
                let version = [("version", (&program.version).into())];
                let about = cx.text_with("copilot.computer.version", &version);
                let name = format!("connect {}", kind.id());
                let connect = small_button(SharedString::from(name.clone()))
                    .worded(cx.text("copilot.computer.connect"))
                    .primary()
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.connect(kind, window, cx)),
                    )
                    .named(name);
                row()
                    .relative()
                    .min_h(px(48.))
                    .py(px(8.))
                    .gap(px(12.))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(MEDIUM).child(kind.name()))
                            .child(explains(about, cx).text_size(px(13.)).line_height(px(18.))),
                    )
                    .child(connect)
                    .named(format!("found {}", kind.id()))
                    .into_any_element()
            });
            div()
                .border_t_1()
                .border_color(paint.divider_soft)
                .child(ows_ui::cards::lines(lines.collect(), cx))
                .into_any_element()
        });
        let part = card(cx)
            .relative()
            .rounded(px(12.))
            .p(px(16.))
            .gap(px(12.))
            .child(head)
            .children(found)
            .named("agents-search");
        Some(part.into_any_element())
    }
}

/// The program, its computer and its version, for a sentence.
pub fn named(device: &Device) -> [(&'static str, ows_ui::texts::Given); 3] {
    let version = device.version.as_deref().unwrap_or_default();
    [
        ("name", (&device.name).into()),
        ("computer", (&device.device_name).into()),
        ("version", version.into()),
    ]
}

/// Whether a program was looked at as it ran before, and not as it runs now.
fn turns(kept: &Kept, device: &Device, allowed: Option<&Allowed>) -> bool {
    let checked = kept.checked.as_ref();
    checked.is_some_and(|checked| checked.terminal != in_terminal(device, allowed))
}

/// What a level means, where that takes a sentence.
fn means(level: Level, allowed: Option<&Allowed>) -> Option<&'static str> {
    (level == Level::Outside).then(|| match allows_terminal(allowed) {
        true => "copilot.device.level.terminalHint",
        false => "copilot.device.level.outsideHint",
    })
}

/// What is known of a program on this computer, for what may be turned on here.
pub struct Known<'a> {
    pub name: &'a str,
    /// What it can be held to, where it was looked at for that.
    pub can: Option<Can>,
    pub has_folder: bool,
    /// Nobody tried this version, which is said over the lines.
    pub untested: bool,
}
impl Known<'_> {
    /// Which levels may be turned on here, and why there is no higher one or what the one it has means.
    pub fn within(
        &self,
        allowed: Option<&Allowed>,
        now: Level,
        cx: &App,
    ) -> (Open, Option<SharedString>) {
        let most = allowed.map_or(Level::Read, |allowed| {
            Level::of(allowed.changes, allowed.outside)
        });
        let terminal = allows_terminal(allowed);
        // What was not tried yet is, as soon as it is chosen.
        let changes = self.has_folder && self.can.is_none_or(|can| can.change);
        let outside = self.can.is_some_and(|can| can.outside);
        let open = Open {
            changes: most >= Level::Changes && changes,
            outside: most == Level::Outside && (terminal || changes && outside),
        };
        let says = |id: &str| {
            let given = [("name", self.name.to_owned().into())];
            Some(cx.text_with(&format!("copilot.computer.{id}"), &given))
        };
        let meant = || means(now, allowed).map(|id| cx.text(id));
        let why = match self.can {
            _ if most == Level::Read => None,
            _ if terminal && now == Level::Outside => meant(),
            _ if !self.has_folder => says("changes.folder"),
            Some(can) if !can.change => (!self.untested).then(|| says("changes.cannot")).flatten(),
            Some(can) if !can.command => says("changes.files"),
            Some(can) if most == Level::Outside && !terminal && !can.outside => {
                says("outside.cannot")
            }
            _ => meant(),
        };
        (open, why)
    }
}

/// Something that is wrong, in a line of its own.
pub fn wrong_line(words: SharedString, cx: &App) -> AnyElement {
    row()
        .id("program-problem")
        .relative()
        .role(Role::Status)
        .items_start()
        .gap(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(cx.paint().error)
        .child(symbol("error").size(px(18.)).flex_none().mt(px(1.)))
        .child(div().min_w_0().says(words))
        .named("program-problem")
        .into_any_element()
}

/// The same for what the person should know and need not mend.
pub fn quiet_line(icon: &str, words: SharedString, cx: &App) -> AnyElement {
    row()
        .id("program-note")
        .relative()
        .role(Role::Note)
        .items_start()
        .gap(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(cx.paint().on_surface_variant)
        .child(symbol(icon).size(px(18.)).flex_none().mt(px(1.)))
        .child(div().min_w_0().says(words))
        .named("program-note")
        .into_any_element()
}

/// How the person signs in to a program, or gives it their key: with its own command, where this client sees nothing of
/// it.
pub fn sign_in(kind: Kind, cx: &App) -> gpui::Div {
    let given = [("name", kind.name().into())];
    let (wrong, how) = if kind.has_key() {
        ("copilot.computer.noKey", "copilot.computer.putKey")
    } else {
        ("copilot.computer.signedOut", "copilot.computer.signIn")
    };
    column()
        .w_full()
        .gap(px(8.))
        .child(wrong_line(cx.text_with(wrong, &given), cx))
        .child(explains(cx.text_with(how, &given), cx).text_size(px(13.)))
        .child(copied("sign-in-command", kind.sign_in(), cx).max_w(px(360.)))
}

impl Render for Programs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let computer = self.computer.clone();
        let list = match &computer.read(cx).list {
            Loaded::Ready(list) => list.clone(),
            Loaded::Waiting => return div().into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.computer.update(cx, |computer, cx| computer.read(cx));
                });
                return failed(error, again, cx).into_any_element();
            }
        };
        // Nothing at all where the organization does not offer it and the person has none connected, as on the page.
        if list.allowed.is_none() && list.devices.is_empty() {
            return div().into_any_element();
        }
        let allowed = list.allowed.as_ref();
        let installation = computer.read(cx).installation.clone();
        let (mut here, mut elsewhere) = (vec![], vec![]);
        for device in &list.devices {
            let kept = computer.read(cx).here(&device.id).cloned();
            let is_here = device.device == installation;
            let place = match &kept {
                Some(kept) => Place::Here(kept),
                None if is_here => Place::Lost,
                None => Place::Elsewhere,
            };
            let drawn = self.program(device, place, allowed, cx);
            match kept.is_some() || is_here {
                true => here.push(drawn),
                false => elsewhere.push(drawn),
            }
        }
        here.extend(self.search(cx));
        let part = |title: &str, cards: Vec<AnyElement>, cx: &App| {
            (!cards.is_empty()).then(|| {
                let title = div()
                    .text_size(px(13.))
                    .font_weight(MEDIUM)
                    .text_color(cx.paint().on_surface_variant)
                    .says(cx.text(title));
                let cards = column().gap(px(12.)).children(cards);
                column().gap(px(8.)).child(title).child(cards)
            })
        };
        let intro = match allowed {
            Some(_) => "copilot.device.intro",
            None => "copilot.device.off",
        };
        let reach = allowed.map(|allowed| {
            let reach = match allowed.reach.as_str() {
                "text" => "text",
                "read" => "read",
                _ => "full",
            };
            explains(cx.text(&format!("copilot.device.reach.{reach}")), cx)
        });
        column()
            .relative()
            .w_full()
            .pt(px(8.))
            .gap(px(16.))
            .child(
                column()
                    .gap(px(4.))
                    .child(heading(cx.text("copilot.device.title")))
                    .child(explains(cx.text(intro), cx))
                    .children(reach),
            )
            .children(part("copilot.computer.here", here, cx))
            .children(part("copilot.computer.elsewhere", elsewhere, cx))
            .named("agents-on-computers")
            .into_any_element()
    }
}
