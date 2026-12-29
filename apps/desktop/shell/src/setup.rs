//! What is offered once on a new computer: the client's own choices, and what the apps have to set up. Nothing changes
//! before the person says so, and all of it can be passed.

use crate::{
    announce::System,
    computer::{line, refused},
};
use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, EventEmitter, Render, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_component::{Sizable, button::ButtonVariants};
use ows_api::identity::{
    OnboardingGet, OnboardingGetInput, OnboardingStepComplete, OnboardingStepCompleteInput,
};
use ows_client::Store;
use ows_computer::{command_line, notify::Allowed, start_up};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words,
    brand::{self, Which},
    parts::{Worded, button, column, icon_button, lifted, row, small_button, switch, symbol},
    pieces,
    setup::{Place, SetupPart, Stands},
    work,
};

const OFFERED: &str = "computerOffered";

/// The person is done with it, and may go on in an app.
pub struct Offered(pub Option<Route>);

pub struct Setup {
    store: Store,
    starts: bool,
    /// Whether the system is to ask about notifications, where it has not yet.
    notifies: bool,
    command: Option<bool>,
    /// What an app has the person set up on the page itself.
    within: Option<(SetupPart, AnyView)>,
    /// Whether they met their agent before, in what everyone is asked at first (`first.rs`).
    met: bool,
}
/// The line of the person's own agent, and the step of those that is the same.
const AGENT: &str = "agent";
impl EventEmitter<Offered> for Setup {}

impl Setup {
    /// None where the person has seen it already.
    pub fn due(store: &Store, cx: &mut App) -> Option<Entity<Self>> {
        if store.choice(OFFERED).unwrap_or(false) {
            return None;
        }
        let store = store.clone();
        Some(cx.new(|cx| {
            let state = work::aside(command_line::state);
            cx.spawn(async move |this: WeakEntity<Self>, cx| {
                if let Ok(command_line::State::Ready) = state.await {
                    let _ = this.update(cx, |this, cx| {
                        this.command = Some(false);
                        cx.notify();
                    });
                }
            })
            .detach();
            if let Some(system) = System::of(cx) {
                cx.observe(&system, |_, _, cx| cx.notify()).detach();
            }
            cx.call::<OnboardingGet>(OnboardingGetInput {}, |this: &mut Self, answer, cx| {
                let done = answer.map(|answer| answer.completed_steps);
                this.met = done.is_ok_and(|done| done.iter().any(|step| step == AGENT));
                cx.notify();
            });
            Self {
                store,
                starts: true,
                notifies: true,
                command: None,
                within: None,
                met: false,
            }
        }))
    }

    fn end(
        &mut self,
        take: bool,
        then: Option<Route>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if take {
            if self.starts
                && let Err(error) = start_up::set(true)
            {
                refused(&error, window, cx);
            }
            if let Some(system) = self.unasked(cx).filter(|_| self.notifies) {
                system.update(cx, |system, cx| system.ask(cx));
            }
            if self.command == Some(true) {
                drop(work::aside(command_line::put));
            }
        }
        self.store.choose(OFFERED, &true);
        cx.emit(Offered(then));
    }

    /// The system's notifications, where the person was not asked about them.
    fn unasked(&self, cx: &App) -> Option<Entity<System>> {
        let unasked = |system: &Entity<System>| system.read(cx).allowed() == Some(Allowed::Unasked);
        System::of(cx).filter(unasked)
    }

    fn set_up(&mut self, part: &SetupPart, window: &mut Window, cx: &mut Context<Self>) {
        // Whoever sets it up here is not asked for it again.
        if part.id == AGENT {
            let step = AGENT.into();
            cx.call::<OnboardingStepComplete>(OnboardingStepCompleteInput { step }, |_, _, _| {});
        }
        match &part.place {
            Place::Here(view) => self.within = Some((part.clone(), view(window, cx))),
            Place::App(route) => self.end(true, Some(route()), window, cx),
        }
        cx.notify();
    }

    /// The client's own choices about this computer.
    fn draw_computer(&self, cx: &mut Context<Self>) -> Div {
        let start = cx.text("shell.computer.start");
        let starts = switch("start", cx)
            .checked(self.starts)
            .accessibility_label(start.clone())
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.starts = *on;
                cx.notify();
            }));
        let command = self.command.map(|on| {
            let label = cx.text("shell.computer.command");
            let switch = switch("command", cx)
                .checked(on)
                .accessibility_label(label.clone())
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.command = Some(*on);
                    cx.notify();
                }));
            let lead = cx.text("shell.computer.command.lead");
            line(label, Some(lead), switch, "setup command", cx)
        });
        let lead = cx.text("shell.computer.start.lead");
        let mut lines = vec![line(start, Some(lead), starts, "setup start", cx).into_any_element()];
        let notifies = self.unasked(cx).map(|_| {
            let label = cx.text("shell.notices.system");
            let switch = switch("notices", cx)
                .checked(self.notifies)
                .accessibility_label(label.clone())
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.notifies = *on;
                    cx.notify();
                }));
            let lead = cx.text("shell.notices.system.unasked");
            line(label, Some(lead), switch, "setup notices", cx)
        });
        lines.extend(notifies.map(IntoElement::into_any_element));
        lines.extend(command.map(IntoElement::into_any_element));
        pieces::group(None, lines, cx)
    }

    fn draw_part(&self, part: SetupPart, stands: Stands, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let control: AnyElement = if stands == Stands::Done {
            row()
                .gap(px(6.))
                .text_color(paint.on_surface_variant)
                .child(symbol("check").size(px(18.)))
                .says(cx.text("shell.setup.isDone"))
                .into_any_element()
        } else {
            let part = part.clone();
            small_button(part.id)
                .worded(cx.text("shell.setup.start"))
                .accessibility_label(cx.text_with(
                    "shell.setup.startOf",
                    &[("name", cx.text(part.name).as_str().into())],
                ))
                .on_click(cx.listener(move |this, _, window, cx| this.set_up(&part, window, cx)))
                .into_any_element()
        };
        let (name, lead) = (cx.text(part.name), cx.text(part.lead));
        row()
            .gap(px(12.))
            .child(pieces::soft_tile(
                part.icon,
                pieces::app_color(part.id),
                36.,
                cx,
            ))
            .child(
                line(name, Some(lead), control, format!("setup {}", part.id), cx)
                    .flex_1()
                    .min_w_0(),
            )
    }

    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let half = || div().flex_1().relative();
        let button = |id: &'static str| button(id).large().w_full();
        row()
            .gap(px(12.))
            .pt(px(8.))
            .child(
                half().child(
                    button("skip")
                        .label(cx.text("shell.setup.skip"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.end(false, None, window, cx)),
                        )
                        .named("setup skip"),
                ),
            )
            .child(
                half().child(
                    button("done")
                        .primary()
                        .label(cx.text("shell.setup.done"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.end(true, None, window, cx)),
                        )
                        .named("setup done"),
                ),
            )
    }

    /// What an app sets up here, with the way back to the rest.
    fn draw_within(&self, part: &SetupPart, view: &AnyView, cx: &mut Context<Self>) -> Div {
        let back = cx.listener(|this, _, _, cx| {
            this.within = None;
            cx.notify();
        });
        column()
            .size_full()
            .min_h_0()
            .items_center()
            .child(
                row()
                    .relative()
                    .w(px(760.))
                    .max_w_full()
                    .p(px(16.))
                    .gap(px(8.))
                    .child(
                        icon_button("setup-back", "arrow_back", cx.text("shell.back"))
                            .on_click(back)
                            .named("setup back"),
                    )
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text("shell.setup")),
                    ),
            )
            .child(
                div()
                    .id(part.id)
                    .flex_1()
                    .min_h_0()
                    .w(px(760.))
                    .max_w_full()
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    }
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let page = row()
            .size_full()
            .justify_center()
            .bg(paint.page)
            .text_color(paint.on_surface)
            .text_size(px(14.))
            .line_height(px(20.));
        if let Some((part, view)) = &self.within {
            return page.child(self.draw_within(part, view, cx));
        }
        let mark = brand::mark(Which::Entry, 40., window, cx);
        let parts = SetupPart::all(cx);
        let parts: Vec<_> = parts
            .into_iter()
            .map(|(part, stands)| match self.met && part.id == AGENT {
                true => self.draw_part(part, Stands::Done, cx),
                false => self.draw_part(part, stands, cx),
            })
            .collect();
        page.child(
            column()
                .w(px(560.))
                .p(px(32.))
                .gap(px(16.))
                .rounded(px(12.))
                .border_1()
                .border_color(paint.card_outline)
                .bg(paint.surface)
                .shadow(lifted())
                .children(mark.map(|mark| row().child(mark)))
                .child(pieces::page_title(
                    cx.text("shell.setup"),
                    Some(cx.text("shell.setup.lead")),
                    cx,
                ))
                .child(self.draw_computer(cx))
                .when(!parts.is_empty(), |page| {
                    let parts = parts.into_iter().map(IntoElement::into_any_element);
                    page.child(pieces::group(None, parts.collect(), cx))
                })
                .child(self.draw_foot(cx)),
        )
    }
}
