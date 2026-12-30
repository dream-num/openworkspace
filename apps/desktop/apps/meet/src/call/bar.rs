//! The controls of a call. Where there is no room for all of them, the lesser ones are in a menu.

use super::{
    CallView, Room, bring_back, devices, effects,
    look::{CHOICE, CONTROL, Tone, dark, filled, icon_of, round},
    open_apart,
    panels::Panel,
    present::{self, Presented},
    share,
    stage::Layout,
    view::Card,
};
use gpui::{Anchor, App, Context, Div, Entity, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Disableable, Sizable, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
};
use ows_calls::{
    engine::DeviceKind,
    local::{Control, Held},
};
use ows_ui::{
    Named, Sides, Words,
    parts::{Ask, button, column, glyph, menu_choice, menu_item, menu_line, quiet, row, symbol},
    tip::Tip,
    voice::cues::{Channel, Cues},
    when::length,
};

/// The emojis a call knows (`platform/core/src/call.ts`, `REACTION_EMOJIS`).
const EMOJIS: [&str; 9] = [
    "\u{1f496}",
    "\u{1f44d}",
    "\u{1f389}",
    "\u{1f44f}",
    "\u{1f602}",
    "\u{1f62e}",
    "\u{1f622}",
    "\u{1f914}",
    "\u{1f44e}",
];
/// From this width on every control is on the bar itself.
const WIDE: f32 = 880.;
const MIDDLE: f32 = 560.;

/// How many panels have a button at each end of a bar this wide. The others are in the menu.
fn room_for(width: f32) -> usize {
    if width < MIDDLE {
        return 0;
    }
    // What the controls in the middle take, with the bar's own edges.
    let taken = if width < WIDE { 484. } else { 640. };
    ((width - taken) / 2. / 48.).max(0.) as usize
}

/// Whether what happens in a call is heard, as the button that turns it: its name, its icon and its text.
pub(super) fn sounds(cx: &mut App) -> (&'static str, &'static str, &'static str) {
    match Cues::of(cx).read(cx).is_on(Channel::Meet) {
        true => ("sounds", "notifications", "meet.sound.mute"),
        false => ("sounds", "notifications_off", "meet.sound.unmute"),
    }
}
pub(super) fn turn_sounds(cx: &mut App) {
    Cues::of(cx).update(cx, |cues, cx| {
        let on = cues.is_on(Channel::Meet);
        cues.turn(Channel::Meet, !on, cx);
    });
}

/// A line of a menu, with the reason under it where it cannot be chosen.
fn shown_item(
    name: &'static str,
    icon: &'static str,
    text: SharedString,
    why: Option<SharedString>,
) -> PopupMenuItem {
    let Some(why) = why else {
        return menu_item(name, icon, text);
    };
    let read = SharedString::from(format!("{text}: {why}"));
    PopupMenuItem::element(move |_, cx| {
        menu_line()
            .py(px(4.))
            .child(
                column()
                    .max_w(px(280.))
                    .says(text.clone())
                    .child(quiet(why.clone(), cx)),
            )
            .named(format!("{name} off"))
    })
    .accessibility_label(read)
    .icon(symbol(icon).size(px(18.)))
    .disabled(true)
}

impl CallView {
    /// Turns a device on or off, or says why it cannot be.
    pub(super) fn toggle(&mut self, control: Control, cx: &mut Context<Self>) {
        let room = self.room.read(cx);
        let on = room.own.held(control) == Held::On;
        match room.why_not(control).filter(|_| !on) {
            Some(why) => self.refuse(why, cx),
            None => room.toggle(control),
        }
    }

    /// Says over the stage why something cannot be turned on. A message at the foot of the window would cover the
    /// button one leaves with.
    fn refuse(&self, why: &str, cx: &mut Context<Self>) {
        let why = cx.text(why);
        self.room.update(cx, |room, cx| room.say(why, cx));
    }

    fn device(&self, control: Control, cx: &mut Context<Self>) -> Div {
        let room = self.room.read(cx);
        let own = &room.own;
        let on = own.held(control) == Held::On;
        let camera = control == Control::Camera;
        let (id, icon, text) = match (camera, on) {
            (true, true) => ("camera", "videocam", "meet.control.cameraOff"),
            (true, false) => ("camera", "videocam_off-fill", "meet.control.cameraOn"),
            (false, true) => ("microphone", "mic", "meet.control.micOff"),
            (false, false) => ("microphone", "mic_off-fill", "meet.control.micOn"),
        };
        let why = room.why_not(control).filter(|_| !on);
        let label = cx.text(why.unwrap_or(text));
        let tone = if on { Tone::Bare } else { Tone::Off };
        let busy = own.busy.contains(&control);
        let choose = if camera {
            "choose-camera"
        } else {
            "choose-sound"
        };
        let title = cx.text(if camera {
            "meet.control.videoSettings"
        } else {
            "meet.control.audioSettings"
        });
        let (menu, view) = (self.room.clone(), cx.entity());
        let list = move |of: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let chosen = menu.read(cx).own.chosen.clone();
            let entry = |kind, now: Option<String>, of: PopupMenu, cx: &mut App| {
                let room = menu.clone();
                let then = move |device, cx: &mut App| match kind {
                    DeviceKind::Microphone => room.read(cx).choose(Control::Microphone, device),
                    DeviceKind::Camera => room.read(cx).choose(Control::Camera, device),
                    DeviceKind::Speaker => room.read(cx).play_on(device),
                };
                devices::list(of, kind, now.as_deref(), then, cx)
            };
            if camera {
                let of = entry(DeviceKind::Camera, chosen.camera, of, cx).separator();
                let view = view.clone();
                let open = move |window: &mut Window, cx: &mut App| {
                    view.update(cx, |view, cx| view.command("effects", window, cx));
                };
                return effects::entries(of, open, cx);
            }
            let of = entry(DeviceKind::Microphone, chosen.microphone, of, cx).separator();
            entry(DeviceKind::Speaker, chosen.speaker, of, cx)
        };
        row()
            .child(
                div().relative().child(
                    round(id, icon, label, tone, CONTROL, cx)
                        .loading(busy)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.toggle(control, cx);
                        }))
                        .named(if on {
                            format!("{id} on")
                        } else {
                            format!("{id} off")
                        }),
                ),
            )
            .child(
                div()
                    .relative()
                    .child(
                        round(choose, "keyboard_arrow_up", title, Tone::Bare, CHOICE, cx)
                            .with_size(icon_of(16.))
                            .dropdown_menu_with_anchor(Anchor::BottomLeft, list),
                    )
                    .named(choose),
            )
    }

    pub(super) fn share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room.read(cx);
        if room.own.screen != Held::Off {
            return room.stop_sharing();
        }
        match room.why_not(Control::Screen) {
            Some(why) => self.refuse(why, cx),
            None => share::ask(&self.room, window, cx),
        }
    }

    /// Whether the person presents a file.
    fn presents(&self, cx: &App) -> bool {
        let presented = self.presented.as_ref().map(|it| it.read(cx));
        presented.is_some_and(|it| it.is_mine(cx))
    }

    /// What can be shown to everyone: a screen or a window of this computer, or a file of the workspace.
    fn sharing(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let view = cx.entity();
        move |menu, _, cx| {
            let now = view.read(cx);
            let room = now.room.read(cx);
            let shares = room.own.screen != Held::Off;
            let why = room.why_not(Control::Screen).filter(|_| !shares);
            let text = cx.text(if shares {
                "meet.control.stopScreen"
            } else {
                "meet.control.shareScreen"
            });
            let shown = view.clone();
            let screen = shown_item(
                "share screen",
                "computer",
                text,
                why.map(|why| cx.text(why)),
            );
            let menu = menu.item(screen.on_click(move |_, window, cx| {
                shown.update(cx, |view, cx| view.share(window, cx));
            }));
            let Some(presented) = now.presented.clone().filter(|_| room.is_meeting()) else {
                return menu;
            };
            let mine = now.presents(cx);
            let other = presented.read(cx).now().filter(|_| !mine && !room.hosts());
            let other = other.map(|it| {
                let given = [("name", (&it.presenter.name).into())];
                cx.text_with("meet.present.alreadyPresenting", &given)
            });
            let why = room.why_not(Control::Screen).map(|why| cx.text(why));
            let text = cx.text(if mine {
                "meet.control.stopFile"
            } else {
                "meet.present.button"
            });
            let why = why.or(other).filter(|_| !mine);
            let item = shown_item("share file", "description", text, why);
            menu.item(item.on_click(move |_, window, cx| {
                if mine {
                    presented.update(cx, Presented::stop);
                } else {
                    present::ask(&presented, None, window, cx);
                }
            }))
        }
    }

    pub(super) fn hang_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room.clone();
        if !room.read(cx).may_end() {
            return room.update(cx, |room, cx| room.leave(false, cx));
        }
        // Whoever may end it says which of the two they mean. Leaving is the lesser of them, so Enter does that.
        let end = room.clone();
        Ask::new(cx.text("meet.hangup.title"), cx.text("meet.hangup.leave"))
            .width(440.)
            .open(
                move |_, cx| {
                    let end = end.clone();
                    column()
                        .items_to_start()
                        .gap(px(16.))
                        .says(cx.text("meet.hangup.lead"))
                        .child(
                            div().relative().child(
                                button("end-for-all")
                                    .label(cx.text("meet.hangup.end"))
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        end.update(cx, |room, cx| room.leave(true, cx));
                                    })
                                    .named("end-for-all"),
                            ),
                        )
                        .into_any_element()
                },
                move |_, cx| {
                    room.update(cx, |room, cx| room.leave(false, cx));
                    true
                },
                window,
                cx,
            );
    }

    /// The emojis, over the bar.
    pub(super) fn emojis(&self, cx: &mut Context<Self>) -> Div {
        let paint = dark(cx);
        row()
            .h(px(48.))
            .px(px(4.))
            .gap(px(4.))
            .rounded_full()
            .bg(paint.surface_container_high)
            .children(EMOJIS.into_iter().map(|emoji| {
                div().relative().child(
                    button(SharedString::from(format!("react {emoji}")))
                        .custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(paint.on_surface)
                                .hover(paint.on_surface.opacity(0.12))
                                .active(paint.on_surface.opacity(0.2)),
                        )
                        .p_0()
                        .size(px(40.))
                        .rounded_full()
                        .label(emoji)
                        .text_size(px(20.))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.room.update(cx, |room, cx| room.react(emoji, cx));
                        }))
                        .named(format!("react {emoji}")),
                )
            }))
            .named("emojis")
    }

    fn layouts(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let stage = self.stage.clone();
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let presenting = stage.read(cx).presenting(stage.read(cx).room.read(cx));
            let selected = stage.read(cx).selected_layout(presenting);
            let layouts = [
                ("layout-auto", "meet.layout.auto", Layout::Auto),
                ("layout-grid", "meet.layout.grid", Layout::Grid),
                ("layout-speaker", "meet.layout.speaker", Layout::Speaker),
                (
                    "layout-filmstrip",
                    "meet.layout.filmstrip",
                    Layout::Filmstrip,
                ),
                (
                    "layout-spotlight",
                    "meet.layout.spotlight",
                    Layout::Spotlight,
                ),
            ];
            layouts.into_iter().fold(menu, |menu, (id, text, layout)| {
                if presenting && matches!(layout, Layout::Auto | Layout::Grid) {
                    return menu;
                }
                let item = menu_choice(id, cx.text(text), selected == Some(layout));
                let stage = stage.clone();
                menu.item(item.on_click(move |_, _, cx| {
                    stage.update(cx, |stage, cx| stage.arrange(layout, presenting, cx));
                }))
            })
        };
        let paint = dark(cx);
        let title = cx.text("meet.layout.title");
        let trigger = if width < 600. {
            round("layout", "grid_view", title, Tone::Plain, (36., 36.), cx)
        } else {
            filled(
                button("layout"),
                paint.surface_container_high,
                paint.on_surface,
                cx,
            )
            .rounded_full()
            .icon(glyph("grid_view").size(px(18.)))
            .label(title)
            .child(symbol("keyboard_arrow_down").size(px(16.)))
        };
        div()
            .relative()
            .child(trigger.dropdown_menu_with_anchor(Anchor::TopRight, menu))
            .named("layout")
    }

    /// The title and details on one side and the view and roster on the other.
    pub(super) fn top(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let room = self.room.read(cx);
        let title = room.title(cx);
        let meeting = room.is_meeting();
        let waiting = room.waiting().count();
        let people = match waiting {
            0 => super::tiles::count(room.people().count(), room.complete),
            _ => format!("+{waiting}"),
        };
        let open = self.panels.as_ref().and_then(|panels| panels.open());
        let visual = self.stage.read(cx).visual(room);
        let paint = dark(cx);
        let (bars, detail) = match (room.notice(), room.delay) {
            (Some(notice), _) => (0, cx.text(notice)),
            (None, None) => (0, cx.text("meet.network.running")),
            (None, Some(delay)) => {
                let ms = delay.as_millis();
                let bars = match ms {
                    0..=249 => 3,
                    250..=599 => 2,
                    _ => 1,
                };
                (bars, SharedString::from(format!("{ms} ms")))
            }
        };
        let label = SharedString::from(format!("{} · {detail}", cx.text("meet.network.title")));
        let signal = row()
            .id("connection")
            .aria_label(label.clone())
            .tip(label)
            .items_end()
            .flex_none()
            .gap(px(2.))
            .children((1..=3).map(|n| {
                let color = if n > bars {
                    paint.on_surface_variant.opacity(0.3)
                } else if bars == 1 {
                    paint.error
                } else {
                    paint.primary
                };
                div()
                    .w(px(4.))
                    .h(px((n * 5) as f32))
                    .rounded(px(2.))
                    .bg(color)
            }));
        let timer = room.elapsed.map(|seconds| {
            let time = if seconds < 600 {
                format!("0{}", length(seconds))
            } else {
                length(seconds)
            };
            div()
                .id("elapsed")
                .flex_none()
                .text_color(paint.on_surface_variant)
                .tip(cx.text("meet.present.elapsed"))
                .child(time)
                .named("elapsed")
        });
        let panel_button = |panel: Panel, cx: &mut Context<Self>| {
            let (id, icon, text) = panel.named(meeting);
            let tone = if open == Some(panel) {
                Tone::On
            } else {
                Tone::Bare
            };
            self.command_button(id, icon, cx.text(text), tone, cx)
                .named(id)
        };
        row()
            .flex_none()
            .h(px(48.))
            .px(px(16.))
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(ows_ui::MEDIUM)
                    .child(ows_ui::cut::cut(title)),
            )
            .when(self.panels.is_some(), |bar| {
                bar.child(div().relative().child(panel_button(Panel::Info, cx)))
            })
            .child(signal.named("connection"))
            .child(div().flex_1())
            .children(timer)
            .when(visual, |bar| bar.child(self.layouts(width, cx)))
            .when(self.panels.is_some(), |bar| {
                bar.child(
                    div().relative().child(
                        panel_button(Panel::People, cx)
                            .w_auto()
                            .px(px(12.))
                            .child(people),
                    ),
                )
            })
    }

    /// The controls that have no place on a narrow bar.
    fn more(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let (view, room) = (cx.entity(), self.room.clone());
        let apart = self.apart;
        let panels: Vec<_> = [true, false]
            .into_iter()
            .flat_map(|helping| {
                let offered = self.offered(helping, cx).into_iter();
                offered.skip(room_for(width))
            })
            .collect();
        let private = self
            .own_agent(cx)
            .map(|_| cx.text("meet.agent.privateTools"));
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let act = |id: &'static str, view: Entity<Self>| {
                move |_: &_, window: &mut Window, cx: &mut App| {
                    view.update(cx, |view, cx| view.command(id, window, cx));
                }
            };
            let menu = match &private {
                Some(title) => {
                    let id = "private-agent";
                    let item = menu_item(format!("more {id}"), "smart_toy", title.clone());
                    menu.item(item.on_click(act(id, view.clone())))
                }
                None => menu,
            };
            let sounds = (!apart).then(|| sounds(cx));
            let now = room.read(cx);
            let mut items = vec![];
            if width < WIDE {
                if now.reactions_on {
                    items.push(("emojis-shown", "mood", "meet.control.react"));
                }
                if now.captions_why.is_none() {
                    items.push(if now.captions_on {
                        ("captions", "translate", "meet.captions.turnOff")
                    } else {
                        ("captions", "translate", "meet.captions.turnOn")
                    });
                }
                if now.translation.is_some() {
                    items.push(("languages", "language", "meet.translation.title"));
                }
            }
            if width < MIDDLE {
                let raised = now.yourself().is_some_and(|own| own.hand.is_some());
                items.push(if raised {
                    ("hand", "back_hand-fill", "meet.control.lowerHand")
                } else {
                    ("hand", "back_hand", "meet.control.raiseHand")
                });
            }
            items.extend(panels.iter().map(|panel| panel.named(now.is_meeting())));
            items.push(if apart {
                ("window", "fullscreen", "meet.window.back")
            } else {
                ("window", "picture_in_picture_alt", "meet.window.open")
            });
            // In a window of its own its head has it.
            items.extend(sounds);
            if now.may("call.end") {
                items.push(("end", "call_end", "meet.hangup.end"));
            }
            items.into_iter().fold(menu, |menu, (id, icon, text)| {
                let item = menu_item(format!("more {id}"), icon, cx.text(text));
                menu.item(item.on_click(act(id, view.clone())))
            })
        };
        div()
            .relative()
            .child(
                round(
                    "more",
                    "more_vert",
                    cx.text("meet.control.more"),
                    Tone::Bare,
                    CONTROL,
                    cx,
                )
                .dropdown_menu_with_anchor(Anchor::BottomRight, menu),
            )
            .named("more")
    }

    fn command(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room.clone();
        match id {
            "emojis-shown" => self.turn_card(Card::Emojis, cx),
            "languages" => self.turn_card(Card::Languages, cx),
            "private-agent" => self.turn_card(Card::Private, cx),
            "captions" => room.update(cx, Room::toggle_captions),
            "hand" => room.update(cx, Room::hand),
            "sounds" => turn_sounds(cx),
            "window" if self.apart => bring_back(cx),
            "window" => open_apart(cx),
            "end" => room.update(cx, |room, cx| room.leave(true, cx)),
            _ => {
                let offered = self.panels.as_ref().map(|panels| panels.offered(cx));
                let mut offered = offered.into_iter().flatten();
                if let Some(panel) = offered.find(|panel| panel.named(true).0 == id) {
                    self.show(panel, window, cx);
                }
            }
        }
        cx.notify();
    }

    fn command_button(
        &self,
        id: &'static str,
        icon: &str,
        text: SharedString,
        tone: Tone,
        cx: &mut Context<Self>,
    ) -> Button {
        round(id, icon, text, tone, CONTROL, cx)
            .on_click(cx.listener(move |view, _, window, cx| view.command(id, window, cx)))
    }

    fn offered(&self, helping: bool, cx: &App) -> Vec<Panel> {
        let panels = self.panels.as_ref().map(|panels| panels.offered(cx));
        let panels = panels.into_iter().flatten();
        panels
            .filter(|panel| {
                !matches!(panel, Panel::Info | Panel::People) && panel.helps() == helping
            })
            .collect()
    }

    /// The buttons for the panels at one end of the bar: those that help with the meeting, or those of its people.
    fn panels(&self, helping: bool, width: f32, cx: &mut Context<Self>) -> Div {
        let Some(panels) = &self.panels else {
            return row();
        };
        let paint = dark(cx);
        let room = self.room.read(cx);
        let meeting = room.is_meeting();
        let unread = panels.chat.read(cx).unread();
        let unread = (unread > 0).then(|| unread.min(99).to_string());
        let unanswered = panels.unanswered.read(cx).count();
        let unanswered = (unanswered > 0).then(|| unanswered.to_string());
        let shown = self.offered(helping, cx).into_iter().take(room_for(width));
        let buttons = shown.map(|panel| {
            let (id, icon, text) = panel.named(meeting);
            let open = panels.open() == Some(panel);
            let tone = if open { Tone::On } else { Tone::Bare };
            // The mark of an agent has one form.
            let icon = if open && panel != Panel::Assistant {
                format!("{icon}-fill")
            } else {
                icon.to_owned()
            };
            let mark = match panel {
                Panel::Chat => unread.clone(),
                Panel::Activities => unanswered.clone(),
                _ => None,
            };
            let mark = mark.map(|mark| {
                row()
                    .absolute()
                    .top_0()
                    .ends_at(px(-2.))
                    .h(px(16.))
                    .min_w(px(16.))
                    .px(px(4.))
                    .justify_center()
                    .rounded_full()
                    .bg(paint.primary)
                    .text_color(paint.on_primary)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(mark)
            });
            div()
                .relative()
                .child(
                    self.command_button(id, &icon, cx.text(text), tone, cx)
                        .named(id),
                )
                .children(mark)
        });
        let buttons: Vec<_> = buttons.collect();
        row().gap(px(4.)).children(buttons)
    }

    pub(super) fn bar(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let room = self.room.read(cx);
        let shares = room.own.screen != Held::Off;
        let raised = room.yourself().is_some_and(|own| own.hand.is_some());
        let captions = room.captions_on;
        let captions_why = room.captions_why.clone();
        let translates = room.translation.is_some();
        let (captions_busy, reactions) = (room.captions_busy, room.reactions_on);
        let presents = self.presents(cx);
        let paint = dark(cx);
        let on = |on| if on { Tone::On } else { Tone::Bare };
        let shares = shares || presents;
        let share = cx.text(if shares {
            "meet.control.presentationOptions"
        } else {
            "meet.control.present"
        });
        let icon = |on, name: &'static str, filled: &'static str| if on { filled } else { name };

        let mut middle = row()
            .flex_none()
            .h(px(48.))
            .p(px(4.))
            .gap(px(4.))
            .rounded_full()
            .bg(paint.surface_container_high)
            .child(self.device(Control::Microphone, cx))
            .child(self.device(Control::Camera, cx))
            .child(
                div()
                    .relative()
                    .child(
                        round(
                            "share",
                            icon(shares, "present_to_all", "present_to_all-fill"),
                            share,
                            on(shares),
                            CONTROL,
                            cx,
                        )
                        .dropdown_menu_with_anchor(Anchor::BottomCenter, self.sharing(cx)),
                    )
                    .named("share"),
            );
        if width >= WIDE {
            let reacts = self.card == Some(Card::Emojis);
            let react = cx.text(if reactions {
                "meet.control.react"
            } else {
                "meet.control.reactOff"
            });
            let caption = captions_why.clone().unwrap_or_else(|| {
                cx.text(if captions {
                    "meet.captions.turnOff"
                } else {
                    "meet.captions.turnOn"
                })
            });
            let translates = translates.then(|| {
                let label = cx.text("meet.translation.title");
                div().relative().child(
                    round(
                        "languages",
                        "keyboard_arrow_up",
                        label,
                        Tone::Bare,
                        CHOICE,
                        cx,
                    )
                    .with_size(icon_of(16.))
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.command("languages", window, cx);
                    }))
                    .named("choose-language"),
                )
            });
            middle = middle
                // What one sends of oneself stands apart from what one does in the meeting.
                .child(
                    div()
                        .flex_none()
                        .mx(px(4.))
                        .w(px(1.))
                        .h(px(20.))
                        .bg(paint.on_surface.opacity(0.2)),
                )
                .child(
                    div().relative().child(
                        self.command_button(
                            "emojis-shown",
                            icon(reacts, "mood", "mood-fill"),
                            react,
                            on(reacts),
                            cx,
                        )
                        .disabled(!reactions)
                        .named("emojis-shown"),
                    ),
                )
                .child(
                    row()
                        .child(
                            div().relative().child(
                                self.command_button(
                                    "captions",
                                    "translate",
                                    caption,
                                    on(captions),
                                    cx,
                                )
                                .loading(captions_busy)
                                .disabled(captions_why.is_some())
                                .named(if captions {
                                    "captions on"
                                } else {
                                    "captions off"
                                }),
                            ),
                        )
                        .children(translates),
                );
        }
        if width >= MIDDLE {
            let text = cx.text(if raised {
                "meet.control.lowerHand"
            } else {
                "meet.control.raiseHand"
            });
            let hand = icon(raised, "back_hand", "back_hand-fill");
            middle = middle.child(
                div().relative().child(
                    self.command_button("hand", hand, text, on(raised), cx)
                        .named(if raised { "hand up" } else { "hand down" }),
                ),
            );
        }
        middle = middle.child(self.more(width, cx)).child(
            div().relative().child(
                round(
                    "leave",
                    "call_end",
                    cx.text("meet.control.leave"),
                    Tone::Leave,
                    (56., 40.),
                    cx,
                )
                .on_click(cx.listener(|view, _, window, cx| view.hang_up(window, cx)))
                .named("leave"),
            ),
        );
        let side = || row().flex_1().min_w_0();
        let bar = row().flex_none().h(px(72.)).px(px(16.)).gap(px(12.));
        if width < MIDDLE {
            return bar.justify_center().px(px(8.)).child(middle);
        }
        bar.child(side().child(self.panels(true, width, cx)))
            .child(middle)
            .child(side().justify_to_end().child(self.panels(false, width, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_of_the_panels_leave_the_controls_their_place() {
        assert_eq!(room_for(400.), 0);
        assert_eq!(room_for(MIDDLE), 0);
        assert_eq!(room_for(WIDE), 2);
        assert!(room_for(1280.) >= 6);
    }
}
