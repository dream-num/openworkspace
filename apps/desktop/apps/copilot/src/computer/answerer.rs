//! In the composer: the model, the effort and the speed of the program that answers as the person's assistant, and over
//! it why that program cannot take this question. Without a default the person can explicitly choose a connected
//! program for this conversation. The page's `Answerer.tsx`.

use super::{
    Computer,
    choice::{Change, choose, chosen, effort_name, speed_name, trouble, wordings},
    obstacle,
    programs::named,
};
use crate::{composer::Composer, panel::link};
use gpui::{
    Anchor, AnyElement, App, Context, Entity, IntoElement, ParentElement, Pixels, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, popover::Popover};
use ows_api::copilot::{DeviceUpdateInput, device_list::Device};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words, Workspace, open,
    parts::{base_button, column, measured, row, symbol, wide},
    pieces::filter,
    radio::Radio,
    tip::Tip,
};

/// The icon, the gap after it and the room on both sides of the button.
const AROUND: f32 = 44.;
/// The other buttons of the row, and what is between them.
const OTHERS: f32 = 32. + 8. + 38. + 38.;

/// Who answers here, as far as the composer has to know it.
#[derive(Default)]
pub struct Answerer {
    computer: Option<Entity<Computer>>,
    pub(crate) picked: Option<String>,
    /// The program that does not answer the next question, because the person asked for the organization's model.
    once: Option<String>,
    /// How wide the row of buttons is.
    room: Pixels,
}

impl Answerer {
    /// An ordinary conversation is answered by the program that the person made their assistant.
    pub fn of(computer: Entity<Computer>) -> Self {
        Self {
            computer: Some(computer),
            ..Self::default()
        }
    }
    pub fn computer(&self) -> Option<&Entity<Computer>> {
        self.computer.as_ref()
    }
    /// The question was taken: the next one goes to the program again.
    pub fn asked(&mut self) {
        self.once = None;
    }
}

impl Composer {
    /// The program that answers as the person's assistant.
    fn assistant<'a>(&self, cx: &'a App) -> Option<(&'a Computer, &'a Device)> {
        let computer = self.answerer.computer().filter(|_| !self.plain)?;
        let computer = computer.read(cx);
        Some((
            computer,
            computer.answering(self.answerer.picked.as_deref())?,
        ))
    }

    fn needs_program(&self, cx: &App) -> bool {
        let Some(computer) = self.answerer.computer().filter(|_| !self.plain) else {
            return false;
        };
        let computer = computer.read(cx);
        if let Some(id) = self.answerer.picked.as_deref() {
            return computer.answering(Some(id)).is_none();
        }
        // Keep the question in the field until we know the organization can take it.
        computer.organization != Some(true)
            && computer.main().is_none()
            && computer
                .list
                .ready()
                .is_some_and(|list| !list.devices.is_empty())
    }

    fn choose_program(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let computer = self.answerer.computer()?.read(cx);
        let devices = &computer.list.ready()?.devices;
        let mut line = row()
            .w_full()
            .flex_wrap()
            .gap(px(8.))
            .px(px(8.))
            .text_size(px(13.));
        for device in devices {
            if computer.obstacle(device).is_some() {
                continue;
            }
            let id = device.id.clone();
            let name = cx.text_with("copilot.device.on", &named(device));
            let words = cx.text_with("copilot.device.onceOff", &[("name", name.into())]);
            let button = link(format!("answer-with-{id}"), Some("computer"), words, cx).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.answerer.picked = Some(id.clone());
                    this.focus(window, cx);
                    cx.notify();
                }),
            );
            line = line.child(button);
        }
        line = line.child(
            link(
                "answerer-settings",
                None,
                cx.text("copilot.own.settings"),
                cx,
            )
            .on_click(|_, window, cx| settings(window, cx)),
        );
        Some(line.into_any_element())
    }
    /// Whether the question is about chosen sources, which only the organization's model is given.
    fn is_scoped(&self) -> bool {
        !self.sources.is_empty() || !self.stays_with().is_empty()
    }
    /// Whether the person asked for the organization's model, for this question.
    pub fn asks_organization(&self, cx: &App) -> bool {
        let device = self.assistant(cx).map(|(_, device)| &device.id);
        device.is_some() && self.answerer.once.as_ref() == device
    }

    /// Whether the organization has no model that answers, where a program does. What only that model is asked, as the
    /// shortcuts of the apps, is not offered then.
    pub fn is_program_alone(&self, cx: &App) -> bool {
        let assistant = self.assistant(cx);
        self.needs_program(cx)
            || assistant.is_some_and(|(computer, _)| computer.organization == Some(false))
    }

    /// Whether a program answers what would be asked now, and not the organization's model.
    pub fn is_program_asked(&self, cx: &App) -> bool {
        self.assistant(cx).is_some() && !self.is_scoped() && !self.asks_organization(cx)
    }

    /// Whether nobody can answer what would be asked now. It stays in the field.
    pub fn is_barred(&self, cx: &App) -> bool {
        if !self.busy && self.needs_program(cx) {
            return true;
        }
        let Some((computer, device)) = self.assistant(cx).filter(|_| !self.busy) else {
            return false;
        };
        match self.is_scoped() || self.asks_organization(cx) {
            true => computer.organization == Some(false),
            false => computer.obstacle(device).is_some(),
        }
    }

    /// Where the program cannot take this question, or another answers it this once.
    pub fn answerer_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.busy && self.needs_program(cx) {
            return self.choose_program(cx);
        }
        let (computer, device) = self.assistant(cx).filter(|_| !self.busy)?;
        let (scoped, once) = (self.is_scoped(), self.asks_organization(cx));
        let why = computer.obstacle(device).filter(|_| !scoped && !once);
        if !scoped && !once && why.is_none() {
            return None;
        }
        let given = named(device);
        let words = match why {
            Some(why) => cx.text_with(why.text(), &given),
            None if scoped => cx.text("copilot.device.scoped"),
            None => cx.text("copilot.device.onceOn"),
        };
        let nobody = computer.organization == Some(false);
        let id = device.id.clone();
        let turn = if once && !scoped {
            let words = cx.text_with("copilot.device.onceOff", &given[..1]);
            Some(("answer-program", words, None))
        } else if why.is_some() && !nobody {
            let words = cx.text("copilot.device.once");
            Some(("answer-organization", words, Some(id)))
        } else {
            None
        };
        let turn = turn.map(|(name, words, once)| {
            link(name, None, words, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.answerer.once.clone_from(&once);
                    this.focus(window, cx);
                    cx.notify();
                }))
                .named(name)
        });
        // It is on this computer that the person can do something about it.
        let settings = why
            .filter(|_| computer.here(&device.id).is_some())
            .map(|_| {
                link(
                    "answerer-settings",
                    None,
                    cx.text("copilot.own.settings"),
                    cx,
                )
                .on_click(|_, window, cx| settings(window, cx))
                .named("answerer-settings")
            });
        let line = row()
            .id("answerer-line")
            .relative()
            .role(Role::Status)
            .w_full()
            .flex_wrap()
            .gap_x(px(8.))
            .gap_y(px(2.))
            .px(px(8.))
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(cx.paint().on_surface_variant)
            .child(div().min_w_0().says(words))
            .children(nobody.then(|| cx.text("copilot.device.noOrganization")))
            .children(settings)
            .children(turn)
            .named("answerer-line");
        Some(line.into_any_element())
    }

    /// Tells how much room the row of buttons has.
    pub fn row_measured(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        measured(
            |this: &mut Self, size, cx| {
                if this.answerer.room != size.width {
                    this.answerer.room = size.width;
                    cx.notify();
                }
            },
            cx,
        )
    }

    /// The button with what the program answers with. Where there is no room for the words it is the icon alone.
    pub fn answerer_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, device) = self.assistant(cx)?;
        if self.is_scoped() || self.asks_organization(cx) {
            return None;
        }
        let paint = cx.paint();
        let words = wordings(device, &**cx);
        let given = [
            ("name", (&device.name).into()),
            ("words", (&words[0]).into()),
        ];
        let label = cx.text_with("copilot.device.answersWith", &given);
        let room = f32::from(self.answerer.room) - OTHERS - AROUND;
        let fits = words
            .into_iter()
            .find(|words| wide(words, 13., MEDIUM, cx) <= room);
        let button = base_button("answerer")
            .ghost()
            .h(px(32.))
            .rounded_full()
            .text_color(paint.on_surface_variant)
            .accessibility_label(label.clone())
            .disabled(self.sending)
            .map(|button| match &fits {
                Some(_) => button.px(px(10.)),
                None => button.w(px(32.)).p_0().tip(label),
            })
            .child(
                row()
                    .gap(px(6.))
                    .child(symbol("computer").size(px(18.)).flex_none())
                    .children(fits.map(|words| {
                        div()
                            .whitespace_nowrap()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .font_weight(MEDIUM)
                            .says(words)
                    })),
            );
        let computer = self.answerer.computer()?.clone();
        let picked = self.answerer.picked.clone();
        let menu = Popover::new("answerer-menu")
            .anchor(Anchor::BottomRight)
            .p_0()
            .rounded(px(12.))
            .trigger(button)
            .content(move |_, _, cx| menu(&computer, picked.as_deref(), cx));
        let button = div().relative().flex_none().child(menu);
        Some(button.named("answerer").into_any_element())
    }
}

/// Where the programs are set up.
fn settings(window: &mut Window, cx: &mut App) {
    open(Route::of(["agent", "models"]), window, cx);
}

/// What the program offers: its models under each other, and how hard and how fast one of them works beside each other.
fn menu(computer: &Entity<Computer>, picked: Option<&str>, cx: &mut App) -> AnyElement {
    let this = computer.read(cx);
    let Some(device) = this.answering(picked).cloned() else {
        return div().into_any_element();
    };
    let wrong = this.wrong.clone().filter(|(id, _)| *id == device.id);
    let usable = trouble(&device, this.allowed()).is_none();
    let why = obstacle(&device, this.allowed(), this.here(&device.id).is_some());
    let online = Workspace::hub(cx).read(cx).online;
    let paint = cx.paint();
    let now = chosen(&device);
    let given = [
        ("name", (&device.name).into()),
        ("computer", (&device.device_name).into()),
    ];
    let title = |id: &str, cx: &App| {
        div()
            .text_size(px(12.))
            .line_height(px(16.))
            .font_weight(MEDIUM)
            .text_color(paint.on_surface_variant)
            .says(cx.text(id))
    };
    let pick = |change: Change| {
        let update = DeviceUpdateInput {
            id: device.id.clone(),
            choice: Some(choose(&device, change)),
            ..Default::default()
        };
        let computer = computer.clone();
        move |cx: &mut App| {
            let update = update.clone();
            computer.update(cx, |computer, cx| computer.change(update, cx));
        }
    };
    let pill = |name: String, label: SharedString, is_on: bool, change: Change, cx: &App| {
        let pick = pick(change);
        filter(SharedString::from(name.clone()), label.clone(), is_on, cx)
            .role(Role::RadioButton)
            .aria_label(label)
            .on_click(move |_, _, cx| pick(cx))
            .named(name)
    };
    let part = |name: &'static str, id: &str, body: gpui::Div, cx: &App| {
        column()
            .id(name)
            .role(Role::RadioGroup)
            .aria_label(cx.text(id))
            .gap(px(4.))
            .child(title(id, cx))
            .child(body)
    };
    let mut parts: Vec<AnyElement> = vec![];
    let note = |words: SharedString| div().text_size(px(13.)).line_height(px(20.)).says(words);
    if usable && device.models.is_empty() {
        let words = cx.text_with("copilot.device.ownModel", &given[..1]);
        parts.push(
            note(words)
                .text_color(paint.on_surface_variant)
                .into_any_element(),
        );
    } else if usable {
        let models = device.models.iter().map(|model| {
            let pick = pick(Change::Model(&model.id));
            let name = format!("answer-model {}", model.id);
            let radio = Radio::new(SharedString::from(name.clone()))
                .label(model.name.clone())
                .checked(now.model.is_some_and(|now| now.id == model.id))
                .w_full()
                .on_click(move |_, _, cx| pick(cx));
            row()
                .relative()
                .min_h(px(32.))
                .child(radio)
                .named(name)
                .into_any_element()
        });
        let models = column().children(models.collect::<Vec<_>>());
        parts.push(part("answer-models", "copilot.device.model", models, cx).into_any_element());
    }
    let pills = |pills: Vec<gpui::Stateful<gpui::Div>>| {
        row().flex_wrap().gap(px(6.)).pt(px(2.)).children(pills)
    };
    let efforts = now.model.and_then(|model| model.efforts.as_ref());
    if let Some(efforts) = efforts.filter(|efforts| usable && !efforts.is_empty()) {
        let efforts = efforts.iter().map(|id| {
            let is_on = now.effort == Some(id);
            let name = format!("answer-effort {id}");
            pill(name, effort_name(id, cx), is_on, Change::Effort(id), cx)
        });
        let efforts = pills(efforts.collect());
        parts.push(part("answer-efforts", "copilot.device.effort", efforts, cx).into_any_element());
    }
    let speeds = now.model.and_then(|model| model.speeds.as_ref());
    if let Some(speeds) = speeds.filter(|speeds| usable && !speeds.is_empty()) {
        let words = cx.text("copilot.device.speed.standard");
        let ordinary = pill(
            "answer-speed".into(),
            words,
            now.speed.is_none(),
            Change::Speed(None),
            cx,
        );
        let mut all = vec![ordinary];
        all.extend(speeds.iter().map(|speed| {
            let is_on = now.speed.is_some_and(|(id, _)| id == speed.id);
            let name = format!("answer-speed {}", speed.id);
            let words = speed_name(&speed.id, &speed.name, cx);
            pill(name, words, is_on, Change::Speed(Some(&speed.id)), cx)
        }));
        parts
            .push(part("answer-speeds", "copilot.device.speed", pills(all), cx).into_any_element());
    }
    if let Some((_, wrong)) = wrong {
        let wrong = note(wrong).id("answer-wrong").role(Role::Alert);
        parts.push(wrong.text_color(paint.error).into_any_element());
    }
    let place = cx.text_with("copilot.device.on", &given);
    let state = match why {
        _ if !online => Some("copilot.computer.noNetwork"),
        Some(super::Obstacle::Offline) => Some("copilot.device.offline"),
        Some(_) => Some("copilot.device.notHere"),
        None => None,
    };
    let place = match state {
        Some(id) => format!("{place} \u{b7} {}", cx.text(id)).into(),
        None => place,
    };
    let foot = row()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .when(!parts.is_empty(), |foot| {
            foot.pt(px(12.))
                .border_t_1()
                .border_color(paint.outline_variant)
        })
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(paint.on_surface_variant)
        .child(div().flex_1().min_w_0().says(place))
        .child(
            link("answer-settings", None, cx.text("copilot.own.settings"), cx)
                .flex_none()
                .font_weight(gpui::FontWeight::NORMAL)
                .on_click(|_, window, cx| settings(window, cx))
                .named("answer-settings"),
        );
    column()
        .id("answers")
        .relative()
        .w(px(300.))
        .max_h(px(560.))
        .overflow_y_scroll()
        .gap(px(14.))
        .px(px(16.))
        .py(px(14.))
        .children(parts)
        .child(foot)
        .named("answers")
        .into_any_element()
}
