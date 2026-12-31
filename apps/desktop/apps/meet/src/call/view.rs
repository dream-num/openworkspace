//! A call as the person sees it, from its lobby to its end: in the content of the app, or in a window of its own.

use super::{
    Desk, Ending, Room, Stand, Wish,
    joining::Way,
    lobby::Lobby,
    look::dark,
    panels::{self, Panel, Panels, framed},
    present::{self, Presented},
    private::Private,
    stage::Stage,
};
use gpui::{
    App, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, Render, SharedString, Window,
    actions, div, prelude::*, px,
};
use gpui_component::{Sizable, WindowExt, button::ButtonVariants, spinner::Spinner};
use ows_calls::local::{Choice, Control};
use ows_ui::{
    Named, Paints, Route, Sides, Words, open,
    palette::Paint,
    parts::{button, column, glyph, measured, row},
    pieces::{app_color, soft_tile},
};

use ows_ui::shortcuts::Key;
actions!(call, [Microphone, Camera, Hand, Share]);
const CONTEXT: &str = "Call";

/// The keys of a call, which are the page's.
pub(super) fn keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new(Key::Microphone.binding(), Microphone, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Camera.binding(), Camera, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Share.binding(), Share, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Hand.binding(), Hand, Some(CONTEXT)),
    ]);
}

/// What is chosen just over the bar. One of them at a time is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Card {
    Emojis,
    /// The language of the captions.
    Languages,
    Private,
}

pub struct CallView {
    pub(super) room: Entity<Room>,
    /// It is in a window of its own.
    pub(super) apart: bool,
    pub(super) stage: Entity<Stage>,
    /// What stands beside the stage, while the person is in the call.
    pub(super) panels: Option<Panels>,
    /// The person's own agent, which only they hear and see.
    pub(super) private: Option<Entity<Private>>,
    /// The file that is presented to everyone, if there is one.
    pub(super) presented: Option<Entity<Presented>>,
    pub(super) card: Option<Card>,
    lobby: Option<Entity<Lobby>>,
    focus: FocusHandle,
    talking: Option<futures_channel::oneshot::Sender<()>>,
    width: f32,
    was: Stand,
}

impl CallView {
    pub fn new(
        room: Entity<Room>,
        apart: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&room, window, |view, _, window, cx| view.follow(window, cx))
            .detach();
        let desk = Desk::of(cx);
        desk.update(cx, Desk::look);
        let mut view = Self {
            was: Stand::Lobby,
            stage: cx.new(|cx| Stage::new(room.clone(), cx)),
            room,
            apart,
            panels: None,
            private: None,
            presented: None,
            card: None,
            lobby: None,
            focus: cx.focus_handle(),
            talking: None,
            width: 1200.,
        };
        cx.observe_window_activation(window, |view, window, _| {
            if !window.is_window_active() {
                view.talking = None;
            }
        })
        .detach();
        cx.on_blur(&view.focus, window, |view, _, _| view.talking = None)
            .detach();
        view.follow(window, cx);
        view
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stand = self.room.read(cx).stand;
        if stand != Stand::In {
            self.talking = None;
        }
        match stand {
            Stand::Lobby | Stand::Joining | Stand::Elsewhere if self.lobby.is_none() => {
                let room = self.room.clone();
                if room.read(cx).moves {
                    self.was = stand;
                    return cx.notify();
                }
                // A call the person pressed is entered as it is.
                if stand == Stand::Lobby || room.read(cx).is_meeting() {
                    self.lobby = Some(cx.new(|cx| Lobby::new(room, window, cx)));
                }
            }
            Stand::In | Stand::Waiting | Stand::Over(_) => self.lobby = None,
            _ => {}
        }
        if stand == Stand::In && self.was != Stand::In {
            let panels = Panels::new(&self.room, window, cx);
            // What is counted or told of them stands on the bar and over the stage.
            cx.observe(&panels.chat, |_, _, cx| cx.notify()).detach();
            cx.observe(&panels.recording, |_, _, cx| cx.notify())
                .detach();
            cx.observe(&panels.unanswered, |_, _, cx| cx.notify())
                .detach();
            cx.observe(&panels.hosting, |_, _, cx| cx.notify()).detach();
            cx.observe(&panels.agenda, |_, _, cx| cx.notify()).detach();
            let hosting = panels.hosting.clone();
            let presented = cx.new(|cx| Presented::new(self.room.clone(), hosting, cx));
            cx.observe_in(&presented, window, |view, presented, window, cx| {
                presented.update(cx, |presented, cx| presented.show(window, cx));
                let shown = presented.read(cx).now().is_some().then_some(presented);
                view.stage.update(cx, |stage, cx| stage.set_file(shown, cx));
                cx.notify();
            })
            .detach();
            self.presented = Some(presented);
            self.panels = Some(panels);
            // A meeting has one text panel. Only a Chat call offers a personal microphone.
            if !self.room.read(cx).is_meeting() {
                let private = cx.new(|cx| Private::new(self.room.clone(), cx));
                cx.observe(&private, |_, _, cx| cx.notify()).detach();
                self.private = Some(private);
            }
            window.focus(&self.focus, cx);
        }
        if matches!(stand, Stand::Over(_)) {
            self.shrink(window, cx);
            self.panels = None;
            (self.private, self.card, self.presented) = (None, None, None);
            self.stage.update(cx, |stage, cx| stage.set_file(None, cx));
        }
        if let Some(wish) = self.room.update(cx, |room, _| room.wished.take()) {
            self.heed(wish, window, cx);
        }
        self.was = stand;
        cx.notify();
    }

    /// Asks which file somebody meant who asked an agent for a lecture about it.
    fn heed(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(panels), Some(presented)) = (&self.panels, &self.presented) else {
            return;
        };
        let hosting = panels.hosting.read(cx);
        // An agent that hosts is heard by everyone, and asks only the person who appointed it.
        let theirs = wish.agent.is_none_or(|agent| {
            let own = hosting
                .agent
                .as_ref()
                .and_then(|it| it.participant.as_ref());
            let own = own.is_some_and(|own| own.id == agent);
            own && hosting.is_mine(cx) && hosting.listens() && !hosting.is_held()
        });
        if theirs && self.room.read(cx).hosts() && !window.has_active_dialog(cx) {
            present::ask(presented, Some(wish.title), window, cx);
        }
    }

    /// Whether a slideshow has the whole screen, and nothing of the client is to stand around the call.
    pub fn fills(&self, window: &Window, cx: &App) -> bool {
        let presented = self.presented.as_ref();
        presented.is_some_and(|it| it.read(cx).is_whole(window))
    }
    /// The window is as it was before that.
    pub fn shrink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(presented) = self.presented.as_ref().filter(|_| self.fills(window, cx)) {
            presented.update(cx, |it, cx| it.fill(false, window, cx));
        }
    }

    pub(super) fn opened(&self) -> Option<Panel> {
        self.panels.as_ref()?.open()
    }

    /// Opens a panel, or closes it if it is the one that is open.
    pub(super) fn show(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        let panel = (self.opened() != Some(panel)).then_some(panel);
        let effects = self.opened() == Some(Panel::Effects);
        if let Some(panels) = &mut self.panels {
            panels.show(panel, window, cx);
        }
        // It had the focus. The keys of the call work on from here.
        if effects && panel.is_none() {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Opens a card over the bar, or closes it if it is the one that is open.
    pub(super) fn turn_card(&mut self, card: Card, cx: &mut Context<Self>) {
        self.card = (self.card != Some(card)).then_some(card);
        if self.card == Some(Card::Languages) {
            self.room.update(cx, Room::read_translation);
        }
        cx.notify();
    }
    pub(super) fn close_card(&mut self, cx: &mut Context<Self>) {
        self.card = None;
        cx.notify();
    }

    /// The open panel, in the person's own look: it is for reading and writing, not for pictures.
    fn panel(&self, over: bool, cx: &mut Context<Self>) -> Option<Div> {
        let panels = self.panels.as_ref()?;
        let (panel, body) = (panels.open()?, panels.body()?);
        let (_, icon, title) = panel.named(self.room.read(cx).is_meeting());
        let view = cx.entity();
        let close = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.show(panel, window, cx));
        };
        let escape = close.clone();
        let targets: &[Panel] = match panel {
            Panel::Info => &[Panel::Agenda, Panel::Sources],
            Panel::People | Panel::Assistant => &[Panel::Host],
            _ => &[],
        };
        let offered = panels.offered(cx);
        let links: Vec<_> = targets
            .iter()
            .copied()
            .filter(|target| offered.contains(target))
            .map(|target| {
                let (id, icon, label) = target.named(true);
                let label = if panel == Panel::Assistant {
                    "meet.bar.manageAssistant"
                } else {
                    label
                };
                button(id)
                    .ghost()
                    .icon(glyph(icon).size(px(18.)))
                    .label(cx.text(label))
                    .on_click(cx.listener(move |this, _, window, cx| this.show(target, window, cx)))
                    .named(id)
            })
            .collect();
        Some(
            framed(icon, title, !over, close, cx)
                .rounded(px(20.))
                .when(!links.is_empty(), |frame| {
                    frame.child(row().px(px(12.)).gap(px(4.)).children(links))
                })
                .when(panel == Panel::Effects, |frame| {
                    frame.on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            escape(window, cx);
                        }
                    })
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        // Its places stand right under the head, everything else a little apart from it.
                        .when(panel != Panel::Activities, |place| place.pt(px(12.)))
                        .child(body)
                        .named("panel"),
                ),
        )
    }

    fn live(&self, cx: &mut Context<Self>) -> Div {
        let paint = dark(cx);
        let over = self.width < panels::BESIDE;
        let strips = self.strips(cx);
        let panel = self.panel(over, cx);
        let card = self.card.and_then(|card| match card {
            Card::Emojis => Some(self.emojis(cx)),
            Card::Languages => Some(self.languages(cx)),
            Card::Private => self.private_card(cx),
        });
        let card = card.map(|card| row().flex_none().justify_center().child(card));
        column()
            .size_full()
            .bg(paint.page)
            .text_color(paint.on_surface)
            .child(self.top(self.width, cx))
            .child(
                row()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .p(px(8.))
                    .pb_0()
                    .gap(px(8.))
                    .items_start()
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .gap(px(8.))
                            .children((!strips.is_empty()).then(|| {
                                column()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(6.))
                                    .children(strips)
                            }))
                            .child(div().flex_1().min_h_0().child(self.stage.clone()))
                            .children(card),
                    )
                    .children(panel),
            )
            // A panel that covers the stage leaves the controls where they are.
            .child(
                self.bar(self.width, cx)
                    .relative()
                    .child(ows_ui::clear::foot()),
            )
    }

    /// The lobby's cards and device controls use the app palette, even when rejoining in the call's own window.
    pub(super) fn paint(&self, cx: &App) -> Paint {
        if self.apart && self.lobby.is_none() {
            dark(cx)
        } else {
            cx.paint()
        }
    }

    fn quiet_middle(&self, cx: &App) -> Div {
        column()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .p(px(24.))
            .text_center()
            .text_color(self.paint(cx).on_surface)
    }

    fn waits(&self, cx: &mut Context<Self>) -> Div {
        let paint = self.paint(cx);
        self.quiet_middle(cx)
            .child(Spinner::new().large().color(paint.primary))
            .child(
                column()
                    .items_center()
                    .gap(px(4.))
                    .child(large(cx.text("meet.waiting.title")))
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_color(paint.on_surface_variant)
                            .says(cx.text("meet.waiting.lead")),
                    ),
            )
            .child(
                div().relative().child(
                    button("give-up")
                        .label(cx.text("meet.waiting.cancel"))
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.room.update(cx, |room, cx| room.leave(false, cx));
                        }))
                        .named("give-up"),
                ),
            )
            .named("asked")
    }

    fn enters(&self, cx: &App) -> Div {
        self.quiet_middle(cx)
            .child(Spinner::new().large())
            .says(cx.text("meet.call.joining"))
            .named("joining")
    }

    fn over(&self, ending: Ending, cx: &mut Context<Self>) -> Div {
        let room = self.room.read(cx);
        let problem = room.problem.clone();
        // Whoever was sent away has no way back in to be offered.
        let again = !matches!(ending, Ending::Removed | Ending::NoAccess);
        let again =
            again && (room.is_meeting() || ending == Ending::Left || ending == Ending::Failed);
        self.quiet_middle(cx)
            .child(soft_tile("call_end", app_color("meet"), 56., cx).rounded_full())
            .child(large(cx.text(ending.text())))
            .children(problem)
            .child(
                row()
                    .gap(px(8.))
                    .children(again.then(|| {
                        div().relative().child(
                            button("rejoin")
                                .label(cx.text("meet.ended.rejoin"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.room.update(cx, Room::rejoin);
                                }))
                                .named("rejoin"),
                        )
                    }))
                    .child(
                        div().relative().child(
                            button("home")
                                .primary()
                                .label(cx.text("meet.ended.home"))
                                .on_click(cx.listener(|view, _, window, cx| view.home(window, cx)))
                                .named("home"),
                        ),
                    ),
            )
            .named(format!("over {}", ending.text()))
    }

    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The call's own window has no home to show: the app has.
        super::put_away(cx);
        if !self.apart {
            open(Route::of(["meet"]), window, cx);
        }
    }
}

/// The title of a state that has the whole view for itself.
fn large(text: SharedString) -> Div {
    div()
        .text_size(px(24.))
        .line_height(px(32.))
        .font_weight(FontWeight::BOLD)
        .says(text)
}

impl Render for CallView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stand = self.room.read(cx).stand;
        let paint = self.paint(cx);
        if let Some(lobby) = &self.lobby {
            let width = self.width;
            lobby.update(cx, |lobby, _| lobby.width = width);
        }
        let content = match (stand, &self.lobby) {
            (Stand::In, _) => self.live(cx).into_any_element(),
            (Stand::Waiting, _) => self.waits(cx).into_any_element(),
            (Stand::Over(ending), _) => self.over(ending, cx).into_any_element(),
            (_, Some(lobby)) => lobby.clone().into_any_element(),
            (Stand::Elsewhere, None) => self.elsewhere(cx).into_any_element(),
            (_, None) => self.enters(cx).into_any_element(),
        };
        div()
            .relative()
            .size_full()
            .bg(paint.page)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &Microphone, _, cx| {
                view.press(Control::Microphone, cx);
            }))
            .on_action(cx.listener(|view, _: &Camera, _, cx| {
                view.press(Control::Camera, cx);
            }))
            .on_action(cx.listener(|view, _: &Share, window, cx| {
                if view.room.read(cx).stand == Stand::In {
                    view.share(window, cx);
                }
            }))
            .on_key_up(cx.listener(|view, event: &gpui::KeyUpEvent, _, _| {
                if event.keystroke.key == Key::Talk.binding() {
                    view.talking = None;
                }
            }))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == Key::Talk.binding()
                    && !event.keystroke.modifiers.modified()
                    && view.focus.is_focused(window)
                    && !event.is_held
                    && view.talking.is_none()
                {
                    view.talking = view.room.read(cx).talk();
                    if view.talking.is_some() {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                }
                if event.keystroke.key == "escape" && view.fills(window, cx) {
                    cx.stop_propagation();
                    view.shrink(window, cx);
                }
            }))
            .on_action(cx.listener(|view, _: &Hand, _, cx| {
                if view.room.read(cx).stand == Stand::In {
                    view.room.update(cx, Room::hand);
                }
            }))
            .child(measured(
                |view: &mut Self, room, cx| {
                    let width = f32::from(room.width);
                    if view.width != width {
                        view.width = width;
                        cx.notify();
                    }
                },
                cx,
            ))
            .child(content)
    }
}

impl CallView {
    /// A key turns the device on or off, in the lobby as in the call.
    fn press(&mut self, control: Control, cx: &mut Context<Self>) {
        match (&self.lobby, self.room.read(cx).stand) {
            (Some(lobby), Stand::Lobby) => {
                lobby.update(cx, |lobby, cx| lobby.toggle(control, cx));
            }
            (_, Stand::In) => self.toggle(control, cx),
            _ => {}
        }
    }

    /// A call without a lobby in which another device of the person speaks.
    fn elsewhere(&self, cx: &mut Context<Self>) -> Div {
        let here = Way {
            handover: true,
            ..Way::default()
        };
        let listens = Way {
            listens: true,
            ..Way::default()
        };
        let button =
            |id: &'static str, text: &str, way: Way, first: bool, cx: &mut Context<Self>| {
                let button = button(id).label(cx.text(text));
                let button = if first { button.primary() } else { button };
                div().relative().child(
                    button
                        .on_click(cx.listener(move |view, _, _, cx| {
                            let way = way.clone();
                            view.room.update(cx, |room, cx| {
                                room.enter(way, vec![], Choice::default(), cx)
                            });
                        }))
                        .named(id),
                )
            };
        self.quiet_middle(cx)
            .child(div().max_w(px(420.)).says(cx.text("meet.lobby.elsewhere")))
            .child(
                row()
                    .gap(px(8.))
                    .child(button("listen", "meet.lobby.listen", listens, false, cx))
                    .child(button("move-here", "meet.lobby.moveHere", here, true, cx)),
            )
            .named("elsewhere")
    }
}
