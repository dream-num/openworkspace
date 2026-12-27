//! Which app tells what and where, the phones that are told, and the files with rules of their own.

use super::{Settings, block, line};
use crate::words::told_by;
use gpui::{AnyElement, App, Context, Div, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_component::{Disableable, button::ButtonVariants, checkbox::Checkbox, tooltip::Tooltip};
use ows_api::notifications::{
    DeviceRevoke, DeviceRevokeInput, NotificationTest, NotificationTestInput, PreferenceUpdate,
    PreferenceUpdateInput, SubscriptionSet, SubscriptionSetInput, device_list::Device,
    subscription_list::Subscription as FileRule,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, When, Words, open,
    parts::{Worded, column, failed, quiet, row, small_button, toast, toast_problem, waiting_rows},
};

impl Settings {
    /// Changes what is shown at once, and keeps it.
    fn tell(&mut self, input: PreferenceUpdateInput, window: &Window, cx: &mut Context<Self>) {
        for told in self.apps.iter_mut().flat_map(|apps| &mut apps.apps) {
            if told.app == input.app {
                told.push = input.push.unwrap_or(told.push);
                told.in_app = input.in_app.unwrap_or(told.in_app);
            }
        }
        cx.call_in::<PreferenceUpdate>(window, input, |this, answer, window, cx| {
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.read(cx);
        });
        cx.notify();
    }
    fn revoke(&mut self, device: String, window: &Window, cx: &mut Context<Self>) {
        let input = DeviceRevokeInput { device };
        cx.call_in::<DeviceRevoke>(window, input, |this, answer, window, cx| {
            if let Err(error) = answer {
                toast_problem(&error, window, cx);
            }
            this.read(cx);
        });
    }
    fn reset(&mut self, file: &FileRule, window: &Window, cx: &mut Context<Self>) {
        // What holds for a file nobody chose anything for: DEFAULT_RESOURCE_SUBSCRIPTION of the core.
        let input = SubscriptionSetInput {
            comments: Some("yours".into()),
            edits: Some("none".into()),
            resource_id: file.resource.id.clone(),
            resource_type: file.resource.r#type.clone(),
        };
        cx.call_in::<SubscriptionSet>(window, input, |this, answer, window, cx| {
            match answer {
                Ok(_) => toast(cx.text("notices.files.resetDone"), window, cx),
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
        });
    }
    fn test(&mut self, window: &Window, cx: &mut Context<Self>) {
        let phones = self.devices.ready().into_iter().flatten();
        let phones = phones.filter(|phone| phone.revoked_at.is_none()).count();
        let input = NotificationTestInput::default();
        cx.call_in::<NotificationTest>(window, input, move |_, answer, window, cx| match answer {
            Ok(_) if phones > 0 => {
                let given = [("count", phones.into())];
                let said = cx.text_with("notices.test.sentDevices", &given);
                toast(said, window, cx);
            }
            Ok(_) => toast(cx.text("notices.test.sent"), window, cx),
            Err(error) => toast_problem(&error, window, cx),
        });
    }

    /// What each app tells the person: in the list, and on their phones.
    pub(super) fn apps(&self, cx: &mut Context<Self>) -> Div {
        let Some(kept) = &self.apps else {
            let waits = vec![waiting_rows(6).into_any_element()];
            return block("notices.apps.title", "notices.apps.note", waits, cx);
        };
        let allowed = kept.push_allowed;
        let cell = || div().flex_none().w(px(140.));
        let head = |id: &str| div().font_weight(ows_ui::MEDIUM).child(cx.text(id));
        let head = row()
            .py(px(8.))
            .child(head("notices.apps.app").flex_1())
            .child(cell().child(head("notices.apps.inApp")))
            .child(cell().child(head("notices.apps.push")))
            .into_any_element();
        let mut lines = vec![head];
        for told in &kept.apps {
            let app = told.app.clone();
            let name = told_by(cx.language(), &app);
            let labelled = |id: &str| cx.text_with(id, &[("app", name.as_ref().into())]);
            let why = match (allowed, told.in_app) {
                (false, _) => Some("notices.apps.pushOff"),
                (_, false) => Some("notices.apps.pushNeedsList"),
                _ => None,
            };
            let why = why.map(|why| cx.text(why));
            let listed = Checkbox::new(SharedString::from(format!("list {app}")))
                .accessibility_label(labelled("notices.apps.inAppFor"))
                .checked(told.in_app)
                .on_click({
                    let app = app.clone();
                    cx.listener(move |this, on: &bool, window, cx| {
                        let input = PreferenceUpdateInput {
                            app: app.clone(),
                            in_app: Some(*on),
                            push: None,
                        };
                        this.tell(input, window, cx);
                    })
                });
            let pushed = Checkbox::new(SharedString::from(format!("push {app}")))
                .accessibility_label(labelled("notices.apps.pushFor"))
                .checked(told.push && allowed)
                .disabled(why.is_some())
                .on_click({
                    let app = app.clone();
                    cx.listener(move |this, on: &bool, window, cx| {
                        let input = PreferenceUpdateInput {
                            app: app.clone(),
                            push: Some(*on),
                            in_app: None,
                        };
                        this.tell(input, window, cx);
                    })
                });
            let pushed = div()
                .id(SharedString::from(format!("push-cell {app}")))
                .relative()
                .child(pushed)
                .named(format!("push {app}"))
                .when_some(why, |cell, why| {
                    cell.tooltip(move |window, cx| Tooltip::new(why.clone()).build(window, cx))
                });
            let listed = div().relative().child(listed).named(format!("list {app}"));
            let line = row()
                .min_h(px(40.))
                .child(div().flex_1().min_w_0().child(name))
                .child(cell().child(row().child(listed)))
                .child(cell().child(row().child(pushed)));
            lines.push(line.into_any_element());
        }
        let off = (!allowed).then(|| quiet(cx.text("notices.apps.pushOff"), cx));
        let mut content: Vec<_> = off.map(IntoElement::into_any_element).into_iter().collect();
        content.push(between(lines, cx));
        block("notices.apps.title", "notices.apps.note", content, cx)
    }

    pub(super) fn phones(&self, cx: &mut Context<Self>) -> Div {
        let devices: AnyElement = match &self.devices {
            Loaded::Waiting => waiting_rows(1).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(devices) if devices.is_empty() => div()
                .child(cx.text("notices.devices.none"))
                .into_any_element(),
            Loaded::Ready(devices) => {
                let devices = devices.clone();
                let lines = devices.iter().map(|device| self.phone(device, cx));
                between(lines.collect(), cx)
            }
        };
        let test = small_button("test")
            .worded(cx.text("notices.test.send"))
            .on_click(cx.listener(|this, _, window, cx| this.test(window, cx)))
            .named("test");
        block(
            "notices.devices.title",
            "notices.devices.note",
            vec![devices, row().child(test).into_any_element()],
            cx,
        )
    }
    fn phone(&self, device: &Device, cx: &mut Context<Self>) -> AnyElement {
        let mut said = service(&device.service).to_owned();
        if let Some(client) = &device.client {
            said += &format!(" \u{b7} {}", client.name);
        }
        let state = match device.revoked_at {
            Some(_) => {
                let by = device.revoked_by.as_deref().unwrap_or("person");
                cx.text(&format!("notices.devices.revoked.{by}"))
            }
            None => {
                let seen = cx.short(device.seen_at);
                cx.text_with("notices.devices.seen", &[("when", seen.as_ref().into())])
            }
        };
        said += &format!(" \u{b7} {state}");
        let id = device.id.clone();
        let label = cx.text_with(
            "notices.devices.removeNamed",
            &[("name", (&device.name).into())],
        );
        let remove = device.revoked_at.is_none().then(|| {
            small_button(SharedString::from(format!("phone {id}")))
                .accessibility_label(label)
                .worded(cx.text("notices.devices.remove"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.revoke(id.clone(), window, cx);
                }))
                .named("remove-phone")
        });
        line(
            device.name.clone().into(),
            Some(said.into()),
            div().children(remove),
            "phone",
            cx,
        )
    }

    pub(super) fn files(&self, cx: &mut Context<Self>) -> Div {
        let list: AnyElement = match &self.files {
            Loaded::Waiting => waiting_rows(1).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(files) if files.is_empty() => div()
                .child(cx.text("notices.files.none"))
                .into_any_element(),
            Loaded::Ready(files) => {
                let files = files.clone();
                let lines = files.into_iter().map(|file| {
                    let id = file.resource.id.clone();
                    // Neither one that was deleted nor one in a Drive of a team is in the list the names come from.
                    let known = self.names.get(&id).cloned();
                    let reset = format!("reset-file {id}");
                    let name = known.map_or_else(|| cx.text("notices.files.unnamed"), Into::into);
                    let of = |what: &str, level: &str| {
                        cx.text(&format!("notices.fileNotifications.{what}.{level}"))
                    };
                    let (comments, edits) =
                        (of("comments", &file.comments), of("edits", &file.edits));
                    let given = [
                        ("comments", comments.as_ref().into()),
                        ("edits", edits.as_ref().into()),
                    ];
                    let said = cx.text_with("notices.files.summary", &given);
                    let buttons = row()
                        .gap(px(6.))
                        .child(
                            small_button(SharedString::from(format!("open {id}")))
                                .ghost()
                                .worded(cx.text("notices.request.openFile"))
                                .on_click(move |_, window, cx| {
                                    open(Route::of(["file", &id]), window, cx);
                                })
                                .named("open-file"),
                        )
                        .child(
                            small_button(SharedString::from(format!("reset {}", file.resource.id)))
                                .worded(cx.text("notices.files.reset"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.reset(&file, window, cx);
                                }))
                                .named(reset),
                        );
                    line(name, Some(said), buttons, "file", cx)
                });
                between(lines.collect(), cx)
            }
        };
        block("notices.files.title", "notices.files.note", vec![list], cx)
    }
}

/// Lines with a hairline between two of them.
fn between(lines: Vec<AnyElement>, cx: &App) -> AnyElement {
    let ink = cx.paint().divider_soft;
    let lines = lines.into_iter().enumerate();
    column()
        .children(lines.map(|(at, line)| {
            div()
                .when(at > 0, |line| line.border_t_1().border_color(ink))
                .child(line)
        }))
        .into_any_element()
}

/// The names of the services that reach phones. They are the same in every language.
fn service(id: &str) -> &str {
    match id {
        "apns" => "Apple",
        "fcm" => "Google",
        "huawei" => "Huawei",
        "honor" => "Honor",
        "xiaomi" => "Xiaomi",
        "oppo" => "OPPO",
        "vivo" => "vivo",
        other => other,
    }
}
