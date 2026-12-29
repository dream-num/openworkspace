//! Which apps the assistant reads and works in, and which model answers the person: one of the organization's, or one of
//! their own, whose key they enter here.

use crate::{
    computer::Programs,
    own_model::{bound, reach},
    setting::{WIDE, card, says},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Role, SharedString,
    Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::{
    copilot::{AppsStatus, AppsStatusInput, AppsStatusOutput},
    models::{
        KeyGet, KeyGetInput, KeyGetOutput, KeyList, KeyListInput, PersonalGet, PersonalGetInput,
        PersonalGetOutput, PersonalSet, PersonalSetInput, personal_set::Model,
    },
};
use ows_client::{Api, CallError};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words, Workspace,
    board::{Board, Body, Reading, Sheet, press, press_first, reading},
    cards::{Tone, block, block_with, note, state},
    open,
    parts::{Off, Waits, column, field, input, row, symbol, toast},
    pick::choice_field,
    workspace::open_in_browser,
};
use serde_json::json;

/// How wide the fields stand, where the page has them so.
const FIELDS: f32 = 440.;

pub struct Connected;

impl Sheet for Connected {
    type Read = AppsStatusOutput;
    const FOLLOWS: &'static [&'static str] = &["automation.connector.", "models."];

    fn read(&self, _: &Route, _: &App) -> Reading<AppsStatusOutput> {
        reading(|api| api.call::<AppsStatus>(&AppsStatusInput::default()))
    }
    fn title(&self, _: Option<&AppsStatusOutput>, cx: &App) -> SharedString {
        cx.text("copilot.bp29.apps.title")
    }
    fn width(&self) -> f32 {
        WIDE
    }

    fn draw(
        _: &Board<Self>,
        read: &AppsStatusOutput,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let connected = read.apps.iter().filter(|app| app.connected);
        let names: Vec<_> = connected
            .map(|app| state(app.name.clone(), Tone::Plain, cx))
            .collect();
        let title = [("count", names.len().into())];
        let title = cx.text_with("copilot.bp29.apps.connected", &title);
        let private = &read.private_ai;
        let restricted = !private.private_data_kinds.is_empty();
        let bound = (restricted || private.org_isolation_enforced).then(|| {
            let (bound, hint) = match restricted {
                true => ("privateBoundary", "privateHint"),
                false => ("orgIsolated", "orgHint"),
            };
            let said = |name: &str| cx.text(&format!("copilot.bp29.apps.{name}"));
            let head = div().font_weight(MEDIUM).child(said(bound));
            let sign = symbol("admin_panel_settings").size(px(18.)).flex_none();
            let words = column().flex_1().min_w_0().gap(px(2.));
            row()
                .items_start()
                .gap(px(8.))
                .child(sign.text_color(cx.paint().primary))
                .child(words.child(head).child(says(said(hint), cx)))
        });
        let connectors = [
            ("crm", read.connectors.crm.into()),
            ("code", read.connectors.code.into()),
        ];
        let connectors = cx.text_with("copilot.bp29.apps.connectors", &connectors);
        let apps = block_with("link", title, None, vec![], cx)
            .child(row().flex_wrap().gap(px(6.)).children(names))
            .child(says(connectors, cx))
            .children(bound);
        let me = &Workspace::of(cx).me;
        let role = me.workspace.as_ref().map(|one| one.role.as_str());
        let admin = matches!(role, Some("owner" | "admin")).then(|| organization(cx));
        let parts = std::iter::once(apps.into_any_element()).chain(admin);
        Body::Parts(parts.collect())
    }
}

/// Leads to the page where what the organization connected is set.
fn organization(cx: &App) -> AnyElement {
    let paint = cx.paint();
    let title = cx.text("copilot.settings.connected.organizationTitle");
    let words = column()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(div().font_weight(MEDIUM).says(title.clone()))
        .child(says(cx.text("copilot.settings.connected.organizationDesc"), cx).text_size(px(13.)));
    let sign = row()
        .flex_none()
        .justify_center()
        .size(px(38.))
        .rounded(px(12.))
        .bg(paint.primary_container)
        .text_color(paint.primary)
        .child(symbol("admin_panel_settings").size(px(20.)));
    let to = symbol("chevron_right").size(px(18.)).flex_none();
    card(cx)
        .id("manage-connectors")
        .role(Role::Link)
        .aria_label(title)
        .tab_index(0)
        .relative()
        .cursor_pointer()
        .hover(|card| card.bg(paint.card_hover).border_color(paint.outline))
        .focus_visible(|card| card.border_color(paint.focus_ring))
        .child(
            row()
                .px(px(16.))
                .py(px(14.))
                .gap(px(14.))
                .child(sign)
                .child(words)
                .child(to.text_color(paint.on_surface_variant)),
        )
        .on_click(|_, _, cx| {
            open_in_browser(&Route::of(["admin", "p", "automation.connectors"]), cx);
        })
        .named("manage-connectors")
        .into_any_element()
}

pub struct Models {
    /// Whose key is entered. The one that is kept, or the first there is, where none was chosen.
    provider: Option<String>,
    secret: Entity<InputState>,
    /// The models the key opens, once the service was asked, and which of them answers.
    models: Option<Vec<String>>,
    model: String,
    /// The agent programs on the person's computers, which are another way to the same.
    programs: Entity<Programs>,
}

impl Models {
    pub fn new(window: &mut Window, cx: &mut Context<Board<Self>>) -> Self {
        let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        // The models are those of the key as it was.
        cx.subscribe(&secret, |board, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                board.sheet.models = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            provider: None,
            secret,
            models: None,
            model: String::new(),
            programs: cx.new(Programs::new),
        }
    }
    fn provider(&self, key: &KeyGetOutput) -> String {
        let kept = key.active.as_ref().map(|active| active.preset.clone());
        let first = || key.providers.first().map(|one| one.id.clone());
        let chosen = self.provider.clone().or(kept).or_else(first);
        chosen.unwrap_or_default()
    }
    /// Forgets what was entered.
    fn empty(&mut self, window: &mut Window, cx: &mut App) {
        self.models = None;
        self.secret
            .update(cx, |secret, cx| secret.set_value("", window, cx));
    }
}

pub struct Served {
    /// Nothing where the organization has no model to choose from.
    personal: Option<PersonalGetOutput>,
    key: Option<KeyGetOutput>,
}

impl Sheet for Models {
    type Read = Served;
    const FOLLOWS: &'static [&'static str] = &["models."];

    fn read(&self, _: &Route, _: &App) -> Reading<Served> {
        reading(|api| {
            Ok(Served {
                personal: match api.call::<PersonalGet>(&PersonalGetInput::default()) {
                    Err(CallError::Refused(_)) => None,
                    answer => Some(answer?),
                },
                key: api.call::<KeyGet>(&KeyGetInput::default()).ok(),
            })
        })
    }
    fn title(&self, _: Option<&Served>, cx: &App) -> SharedString {
        cx.text("copilot.keys.title")
    }
    fn width(&self) -> f32 {
        WIDE
    }

    fn draw(
        board: &Board<Self>,
        read: &Served,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let personal = read.personal.as_ref();
        let mut parts: Vec<_> = personal.map(|read| chosen(read, cx)).into_iter().collect();
        let key = read
            .key
            .as_ref()
            .filter(|key| key.mode != "off" || key.saved);
        parts.extend(key.map(|key| own_key(board, key, cx)));
        parts.push(board.sheet.programs.clone().into_any_element());
        Body::Parts(parts)
    }
}

/// The model of the organization that answers the person.
fn chosen(read: &PersonalGetOutput, cx: &mut Context<Board<Models>>) -> AnyElement {
    let first = cx.text("copilot.keys.default");
    let card = block(cx.text("copilot.keys.enterprise"), None, vec![], cx);
    if !read.allowed || read.choices.is_empty() {
        return card.child(says(first, cx)).into_any_element();
    }
    let own = read.model.as_ref();
    let own = own.map(|model| (model.connection.clone(), model.model.clone()));
    let mut choices = vec![(None, first)];
    choices.extend(read.choices.iter().map(|choice| {
        let name = format!("{} \u{00b7} {}", choice.connection_name, choice.name);
        let model = (choice.connection.clone(), choice.model.clone());
        (Some(model), name.into())
    }));
    let (version, view) = (read.version, cx.entity());
    let choice = choice_field("model", &own, choices, move |model, window, cx| {
        let input = PersonalSetInput {
            model: model.map(|(connection, model)| Model { connection, model }),
            expected_version: Some(version),
        };
        view.update(cx, |board, cx| {
            board.act("copilot.own.modelSaved", window, cx, move |api| {
                api.call::<PersonalSet>(&input)
            });
        });
    });
    card.child(div().max_w(px(FIELDS)).child(choice))
        .into_any_element()
}

/// The person's own key: what it is good for, a conversation with it, and the fields for another one.
fn own_key(
    board: &Board<Models>,
    key: &KeyGetOutput,
    cx: &mut Context<Board<Models>>,
) -> AnyElement {
    let is_paused = (key.saved && key.active.is_none()).then(|| cx.text("copilot.keys.suspended"));
    let bound = bound(key, cx).or(is_paused);
    let reach = (key.mode != "off").then(|| says(reach(key, cx), cx));
    let kept = key.saved.then(|| {
        let clear = press("clear-key", "copilot.keys.clear", cx)
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                let ask = (
                    cx.text("copilot.keys.clear"),
                    cx.text("copilot.own.clearKey.lead"),
                    cx.text("copilot.keys.clear"),
                );
                board.sure(ask, true, "copilot.own.keyRemoved", window, cx, |api| {
                    api.call_value("models.key.set", &json!({ "credential": null }))
                });
            }));
        let begin = key.active.is_some().then(|| {
            press_first("begin-own-chat", "copilot.keys.start", cx)
                .on_click(|_, window, cx| open(Route::of(["agent", "own-model"]), window, cx))
        });
        row().gap(px(8.)).child(clear).children(begin)
    });
    block(cx.text("copilot.keys.personal"), None, vec![], cx)
        .children(bound.map(|bound| div().child(bound)))
        .children(reach)
        .children(kept)
        .children((key.mode != "off").then(|| enter(board, key, cx)))
        .into_any_element()
}

/// Asks for a key, then which of its models answers. The key is only ever asked for, and sent on, with the provider's
/// name beside it.
fn enter(
    board: &Board<Models>,
    key: &KeyGetOutput,
    cx: &mut Context<Board<Models>>,
) -> impl IntoElement + use<> {
    let sheet = &board.sheet;
    let preset = sheet.provider(key);
    let providers = key.providers.iter();
    let providers = providers.map(|one| (one.id.clone(), one.name.clone().into()));
    let view = cx.entity();
    let provider = choice_field(
        "provider",
        &preset,
        providers.collect(),
        move |id, window, cx| {
            view.update(cx, |board, cx| {
                board.sheet.provider = Some(id);
                board.sheet.empty(window, cx);
                cx.notify();
            });
        },
    );
    let label = cx.text("copilot.keys.personal");
    let secret = input(&sheet.secret, cx)
        .aria_label(label.clone())
        .mask_toggle()
        .off(board.busy, cx);
    let secret = div().relative().child(secret).named("key");
    let models = sheet.models.as_ref();
    let nothing = models
        .is_some_and(Vec::is_empty)
        .then(|| says(cx.text("copilot.keys.nothing"), cx));
    let models = models.filter(|models| !models.is_empty()).map(|models| {
        let names = models.iter().map(|one| (one.clone(), one.clone().into()));
        let view = cx.entity();
        let models = choice_field(
            "own-key-model",
            &sheet.model,
            names.collect(),
            move |model, _, cx| {
                view.update(cx, |board, cx| {
                    board.sheet.model = model;
                    cx.notify();
                });
            },
        );
        field(cx.text("copilot.keys.choose"), models, cx)
    });
    let written = sheet.secret.read(cx).value().trim().to_owned();
    let go = match &models {
        Some(_) => press_first("save-key", "copilot.keys.save", cx)
            .loading(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                keep(board, preset.clone(), window, cx);
            })),
        None => press_first("list-models", "copilot.keys.list", cx)
            .loading(board.busy)
            .waits(written.is_empty() || preset.is_empty(), cx)
            .on_click(cx.listener(move |board, _, window, cx| {
                list(board, preset.clone(), window, cx);
            })),
    };
    column()
        .max_w(px(FIELDS))
        .gap(px(16.))
        .child(field(cx.text("copilot.keys.preset"), provider, cx))
        .child(field(label, secret, cx))
        .children(models)
        .children(nothing)
        .child(note("info", cx.text("copilot.keys.hint"), Tone::Plain, cx))
        .child(row().justify_to_end().child(go))
}

/// Asks the service which models the key opens.
fn list(
    board: &mut Board<Models>,
    preset: String,
    window: &mut Window,
    cx: &mut Context<Board<Models>>,
) {
    let key = board.sheet.secret.read(cx).value().trim().to_owned();
    let input = KeyListInput { preset, key };
    let work = move |api: &Api| api.call::<KeyList>(&input);
    board.act_then(window, cx, work, |board, answer, _, _| {
        board.sheet.model = answer.models.first().cloned().unwrap_or_default();
        board.sheet.models = Some(answer.models);
    });
}
/// Has the key tried and kept, with the model that answers.
fn keep(
    board: &mut Board<Models>,
    preset: String,
    window: &mut Window,
    cx: &mut Context<Board<Models>>,
) {
    let key = board.sheet.secret.read(cx).value().trim().to_owned();
    let credential = json!({ "preset": preset, "key": key, "model": board.sheet.model });
    let input = json!({ "credential": credential });
    let work = move |api: &Api| api.call_value("models.key.set", &input);
    board.act_then(window, cx, work, |board, _, window, cx| {
        board.sheet.empty(window, cx);
        toast(cx.text("copilot.own.keySaved"), window, cx);
    });
}
