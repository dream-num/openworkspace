//! The settings of the agent programs on the person's computers: those on this one, which are looked for only once the
//! person asks for it, and those they connected on others. The page's `DeviceSettings.tsx`, and what only a client on
//! the computer can do: to connect one, and to give it more.

use super::{
    Computer, Obstacle,
    choice::trouble,
    connect::{Connect, pick_folder},
    folder_stands, says,
};
use crate::setting::{card, says as explains};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    Role, SharedString, Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Disableable, Sizable, button::ButtonVariants, input::InputState,
    menu::DropdownMenu, spinner::Spinner,
};
use ows_api::copilot::{
    DeviceUpdateInput,
    device_list::{Allowed, Device},
};
use ows_harness::{
    Kind, Problem, Program,
    runner::{Kept, Why, try_out},
    work::Trouble,
};
use ows_ui::{
    Language, Loaded, MEDIUM, Named, Paints, When, Words,
    cards::copied,
    parts::{
        Ask, Worded, button, column, failed, field, heading, icon_button, input, menu_danger,
        menu_item, row, small_button, switch, symbol, toast, toast_problem, tonal, wide,
    },
    work,
};
use std::{
    collections::HashSet,
    rc::Rc,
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
        let (folder, means) = (kept.folder.clone(), computer.means.clone());
        let stop = self.stop.clone();
        let answer = work::apart(move || {
            let programs = (means.look)(&[kind]);
            let program = programs.first().ok_or(Why::Problem(Problem::Missing))?;
            try_out(program, &means.place, folder.as_deref(), QUESTION, &stop)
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
        let (checking, asking) = (
            computer.is_checking(&device.id),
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
        let folder = device.folder.as_ref().map(|folder| {
            let folder = [("folder", folder.into())];
            cx.text_with("copilot.device.folder", &folder)
        });
        let version = matches!(place, Place::Here(_)).then(|| {
            let version = device.version.as_ref()?;
            let version = [("version", version.into())];
            Some(cx.text_with("copilot.computer.version", &version))
        });
        let mut about = vec![SharedString::from(&device.device_name)];
        about.extend(folder);
        about.extend(version.flatten());
        let dot = |color| div().flex_none().size(px(8.)).rounded_full().bg(color);
        let line = |mark: Option<AnyElement>, words: SharedString| {
            row().gap(px(6.)).children(mark).child(words)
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
                    .child(device.name.clone()),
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
                .items_start()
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
        if said == Some(Obstacle::Refused) {
            return Some(
                wrong_line(cx.text_with("copilot.device.blocked.refused", &given), cx)
                    .into_any_element(),
            );
        }
        // This computer knows it before the workspace does.
        let found = kept.checked.as_ref().and_then(|checked| checked.trouble)?;
        let id = device.id.clone();
        let again = small_button("check-again")
            .worded(cx.text("copilot.computer.checkAgain"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.computer
                    .update(cx, |computer, cx| computer.check(&id, cx));
            }))
            .named("check-again");
        let part = column().w_full().items_start().gap(px(8.));
        let part = match (found, kind) {
            (Trouble::SignedOut, Some(kind)) => part.child(sign_in(kind, cx)).child(again),
            (Trouble::Missing, _) => part
                .child(wrong_line(
                    cx.text_with("copilot.device.blocked.missing", &given),
                    cx,
                ))
                .child(again),
            _ if !folder_stands(kept) => {
                let id = device.id.clone();
                let choose = small_button("choose-folder")
                    .worded(cx.text("copilot.computer.folder.change"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick(id.clone(), window, cx);
                    }))
                    .named("choose-folder");
                let words = cx.text("copilot.computer.folder.gone");
                part.child(wrong_line(words, cx)).child(choose)
            }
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
        let (here, has_folder) = match place {
            Place::Here(kept) => (true, kept.folder.is_some()),
            _ => (false, false),
        };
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
                        )
                        .separator()
                        .item(
                            menu_item(
                                "program-folder",
                                "folder_open",
                                cx.text(match has_folder {
                                    true => "copilot.computer.folder.change",
                                    false => "copilot.computer.folder.choose",
                                }),
                            )
                            .on_click(on(
                                &view,
                                |this, device, window, cx| {
                                    this.pick(device.id.clone(), window, cx);
                                },
                            )),
                        );
                    if has_folder {
                        menu = menu.item(
                            menu_item(
                                "program-no-folder",
                                "",
                                cx.text("copilot.computer.folder.clear"),
                            )
                            .on_click(on(
                                &view,
                                |this, device, _, cx| {
                                    this.computer.update(cx, |computer, cx| {
                                        computer.takes_folder(&device.id, None, cx);
                                    });
                                },
                            )),
                        );
                    }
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
        let given = named(device);
        let there = || cx.text_with("copilot.device.turnOnThere", &given[1..]);
        let kept = match place {
            Place::Here(kept) => Some(kept),
            _ => None,
        };
        let checked = kept.and_then(|kept| kept.checked.as_ref());
        let here = kept.is_some();
        let mut options = vec![];
        let is_barred = !here && device.main && !allowed.is_some_and(|allowed| allowed.remote);
        let hint = is_barred.then(|| cx.text_with("copilot.device.blocked.organization", &given));
        options.push(("main", device.main, hint, false));
        // What is handed over begins elsewhere, so that has to be allowed.
        if device.handover || allowed.is_some_and(|allowed| allowed.remote) {
            let off = !here && !device.handover;
            options.push(("handover", device.handover, off.then(there), off));
        }
        if device.remote || allowed.is_some_and(|allowed| allowed.remote) {
            let off = !here && !device.remote;
            let hint = off.then(|| match device.main {
                true => cx.text_with("copilot.device.blocked.person", &given),
                false => there(),
            });
            options.push(("remote", device.remote, hint, off));
        }
        if device.changes || allowed.is_some_and(|allowed| allowed.changes) {
            let (hint, off) = match kept {
                None => ((!device.changes).then(there), !device.changes),
                Some(kept) => {
                    let can = checked.is_some_and(|checked| checked.change);
                    let commands = checked.is_some_and(|checked| checked.command);
                    let hint = if kept.folder.is_none() {
                        Some(cx.text("copilot.computer.changes.folder"))
                    } else if !can {
                        Some(cx.text_with("copilot.computer.changes.cannot", &given[..1]))
                    } else if !commands {
                        Some(cx.text_with("copilot.computer.changes.files", &given[..1]))
                    } else {
                        None
                    };
                    let off = !device.changes && (kept.folder.is_none() || !can);
                    (hint, off)
                }
            };
            options.push(("changes", device.changes, hint, off));
        }
        if device.outside || allowed.is_some_and(|allowed| allowed.outside) {
            let can = checked.is_some_and(|checked| checked.outside);
            let (hint, off) = match (here, can) {
                (false, _) => ((!device.outside).then(there), !device.outside),
                (true, can) => (
                    Some(outside_hint(can, &given[..1], cx)),
                    !device.outside && !can,
                ),
            };
            options.push(("outside", device.outside, hint, off));
        }
        let options = options.into_iter().map(|(name, on, hint, off)| {
            let id = device.id.clone();
            let set = cx.listener(move |this, on: &bool, _, cx| {
                let mut update = DeviceUpdateInput {
                    id: id.clone(),
                    ..Default::default()
                };
                let what = match name {
                    "main" => &mut update.main,
                    "handover" => &mut update.handover,
                    "remote" => &mut update.remote,
                    "outside" => &mut update.outside,
                    _ => &mut update.changes,
                };
                *what = Some(*on);
                this.change(update, cx);
            });
            option(name, on, hint, off, set, cx)
        });
        column()
            .gap(px(10.))
            .pt(px(12.))
            .border_t_1()
            .border_color(cx.paint().divider_soft)
            .children(options.collect::<Vec<_>>())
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
        let names: Vec<_> = kinds.iter().map(|kind| kind.name()).collect();
        let between = match cx.language() {
            Language::Chinese => "\u{3001}",
            Language::English => ", ",
        };
        let names = [("names", names.join(between).into())];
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
        let lead = explains(cx.text_with("copilot.computer.lookLead", &names), cx)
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
        let found = found.map(|found| {
            let lines = kinds.into_iter().map(|kind| {
                let program = found.iter().find(|program| program.kind == kind);
                let about = match program {
                    Some(program) => {
                        let version = [("version", (&program.version).into())];
                        cx.text_with("copilot.computer.version", &version)
                    }
                    None => cx.text("copilot.computer.notFound"),
                };
                let connect = program.is_some().then(|| {
                    let name = format!("connect {}", kind.id());
                    small_button(SharedString::from(name.clone()))
                        .worded(cx.text("copilot.computer.connect"))
                        .primary()
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.connect(kind, window, cx)),
                        )
                        .named(name)
                });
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
                    .children(connect)
                    .named(format!("found {}", kind.id()))
                    .into_any_element()
            });
            div()
                .border_t_1()
                .border_color(paint.divider_soft)
                .child(ows_ui::cards::lines(lines.collect(), cx))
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

/// The program and its computer, for a sentence.
fn named(device: &Device) -> [(&'static str, ows_ui::texts::Given); 2] {
    [
        ("name", (&device.name).into()),
        ("computer", (&device.device_name).into()),
    ]
}

/// What it means that commands may leave the sandbox, or that this program cannot be held to asking first there.
pub fn outside_hint(
    can: bool,
    name: &[(&'static str, ows_ui::texts::Given)],
    cx: &App,
) -> SharedString {
    let text = if can { "hint" } else { "cannot" };
    cx.text_with(&format!("copilot.computer.outside.{text}"), name)
}

/// One of the things a program may do. Its words lie at `copilot.device.<name>`.
pub fn option(
    name: &'static str,
    on: bool,
    hint: Option<SharedString>,
    off: bool,
    set: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let label = cx.text(&format!("copilot.device.{name}"));
    let hint = hint.map(|hint| {
        div()
            .pl(px(50.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(cx.paint().on_surface_variant)
            .child(hint)
    });
    let set = Rc::new(set);
    let by_words = (!off).then(|| set.clone());
    // As wide as they are, since what stands beside them is no part of it. The switch's own label does not go on in a
    // second line: GPUI keeps the last of a text's measures, which in a box that fits its words is the one without a
    // width.
    // The letters are measured one by one, which is a little less than what a line of Chinese takes.
    let room = wide(&label, 14., FontWeight::NORMAL, cx) * 1.08 + 8.;
    let words = div()
        .id(SharedString::from(format!("{name}-words")))
        .relative()
        .flex_1()
        .min_w_0()
        .max_w(px(room))
        .text_size(px(14.))
        .line_height(px(20.))
        .child(label.clone())
        .when(off, |words| {
            words
                .text_color(cx.theme().muted_foreground)
                .cursor_not_allowed()
        })
        .when_some(by_words, |words, set| {
            words.on_click(move |_, window, cx| set(&!on, window, cx))
        })
        .named(format!("may {name}"));
    let set = switch(name, cx)
        .accessibility_label(label)
        .checked(on)
        .disabled(off)
        .on_click(move |on, window, cx| set(on, window, cx));
    let line = row()
        .items_start()
        .gap(px(8.))
        .child(div().flex_none().child(set))
        .child(words);
    column()
        .gap(px(2.))
        .child(line)
        .children(hint)
        .into_any_element()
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
        .child(div().min_w_0().child(words))
        .named("program-problem")
        .into_any_element()
}

/// How the person signs in to a program: with its own command, where this client sees nothing of it.
pub fn sign_in(kind: Kind, cx: &App) -> gpui::Div {
    let given = [("name", kind.name().into())];
    column()
        .w_full()
        .gap(px(8.))
        .child(wrong_line(
            cx.text_with("copilot.computer.signedOut", &given),
            cx,
        ))
        .child(explains(cx.text_with("copilot.computer.signIn", &given), cx).text_size(px(13.)))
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
                    .child(cx.text(title));
                column().gap(px(8.)).child(title).children(cards)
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
