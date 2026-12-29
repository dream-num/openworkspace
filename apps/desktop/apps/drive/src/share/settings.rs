//! What each role may do with the file: who may copy, take out, comment, invite and see who has it.

use super::{
    look::{Choice, Shape, choose, filled, foot, impact, lined, note, part, summary, under},
    panel::{Leave, Share},
};
use crate::access::{OUTPUTS, Setting};
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Sides, Words, beside,
    fields::Offer,
    parts::{bare, button, column, row, symbol},
    route::Route,
};

impl Share {
    pub(super) fn draw_settings(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        if let Some(hidden) = &self.hidden {
            let hidden = note(hidden.clone(), cx).relative().named("hidden");
            parts.push(hidden.into_any_element());
        }
        if let Some(access) = self.access.ready().filter(|_| self.hidden.is_none()) {
            let lead = if self.file.capabilities.can_manage_access {
                "drive.share.settingsHint"
            } else {
                "drive.share.onlyManagersChangeSettings"
            };
            parts.push(note(cx.text(lead), cx).my_0().into_any_element());
            let comments = self
                .policy
                .is_none_or(|one| one.roles.contains(&"commenter"));
            let mut keys = vec!["copy", "take_out"];
            keys.extend(comments.then_some("comment"));
            parts.extend(self.draw_rows(&keys, cx));
            parts.push(div().h(px(12.)).into_any_element());

            let own = access.own_limits();
            let count = (own > 0).then(|| {
                let count = [("count", (own as i64).into())];
                cx.text_with("drive.share.outputCount", &count)
            });
            let view = cx.entity();
            let toggle = move |_: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.outputs = !this.outputs;
                    cx.notify();
                });
            };
            let title = cx.text("drive.share.outputs");
            let head = summary("outputs", title, count, self.outputs, (0., 12.), cx, toggle);
            let body = self.outputs.then(|| {
                let lead = note(cx.text("drive.share.outputHint"), cx).mb_0();
                let mut rows = vec![lead.into_any_element()];
                rows.extend(self.draw_rows(&OUTPUTS, cx));
                rows.push(div().h(px(12.)).into_any_element());
                rows
            });
            parts.push(part(head, body, cx).into_any_element());

            let view = cx.entity();
            let toggle = move |_: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.collaboration = !this.collaboration;
                    cx.notify();
                });
            };
            let title = cx.text("drive.share.collaboration");
            let open = self.collaboration;
            let head = summary("collaboration", title, None, open, (0., 12.), cx, toggle);
            let keys = ["collaborators.invite", "collaborators.view"];
            let body = open.then(|| self.draw_rows(&keys, cx));
            parts.push(part(head, body, cx).into_any_element());

            if let Some(leads) = self.parts.clone() {
                let protected = bare(button("parts"), cx)
                    .px(px(16.))
                    .icon(symbol("lock").size(px(16.)))
                    .label(cx.text("drive.share.parts"))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |_, _, window, cx| {
                        cx.emit(Leave);
                        let leads = leads.clone();
                        window.defer(cx, move |window, cx| leads(window, cx));
                    }));
                parts.push(row().child(protected.named("parts")).into_any_element());
            }
        }
        if self.help {
            let help = impact(cx.text("drive.share.helpText"), false, cx);
            parts.push(help.into_any_element());
        }
        // The assistant explains it where there is one that this person can ask, and a text where there is none.
        let asks = self.asks;
        let first = match asks {
            Some(true) => Some(
                lined("ask", "auto_awesome", cx.text("drive.share.ask"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.emit(Leave);
                        // The reference alone: neither what the file holds nor who answered it.
                        let route = Route::of(["copilot"])
                            .with("new", "1")
                            .with("file", &this.file.id)
                            .with("prompt", cx.text("drive.share.askPrompt").as_ref());
                        window.defer(cx, move |window, cx| beside::ask(route, window, cx));
                    }))
                    .named("ask")
                    .into_any_element(),
            ),
            Some(false) => Some(
                lined("help", "help", cx.text("drive.share.help"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.help = !this.help;
                        cx.notify();
                    }))
                    .named("help")
                    .into_any_element(),
            ),
            None => None,
        };
        let done = filled("done", cx.text("drive.share.done"), self.busy, cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave)));
        let foot = foot()
            .child(div().children(first))
            .child(done.named("done"));
        parts.push(foot.into_any_element());
        parts
    }

    fn draw_rows(&self, keys: &[&str], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let settings = self.access.ready().map(|access| {
            let settings = keys.iter().filter_map(|key| access.setting(key));
            settings.cloned().collect::<Vec<_>>()
        });
        let settings = settings.unwrap_or_default().into_iter();
        settings.map(|setting| self.draw_row(setting, cx)).collect()
    }
    fn draw_row(&self, setting: Setting, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let label = format!("drive.share.setting.{}", setting.key.replace('.', "_"));
        let label = cx.text(&label);
        let from = match setting.from.as_str() {
            "folder" => {
                let folder = setting.folder.as_deref().unwrap_or_default();
                let folder = self.names.folder(folder, cx);
                let folder = [("name", folder.as_str().into())];
                Some(cx.text_with("drive.share.limitedByFolder", &folder))
            }
            "drive" => Some(cx.text("drive.share.limitedByDrive")),
            "policy" => Some(cx.text("drive.share.limitedByPolicy")),
            _ => None,
        };
        let kept = match &setting.locked {
            Some(locked) => {
                let reason = [("reason", (&locked.reason).into())];
                let locked = cx.text_with("drive.share.locked", &reason);
                Some(under(locked, cx).text_color(paint.warning))
            }
            None => (setting.by_administrator == Some(true))
                .then(|| under(cx.text("drive.share.setByAdministrator"), cx)),
        };
        let level = |value: &str| cx.text(&format!("drive.share.atLeast.{value}"));
        let has_own = setting
            .choices
            .iter()
            .any(|choice| choice.value == setting.value);
        let own = Offer::new(&setting.value, level(&setting.value)).allowed(false);
        let mut offers: Vec<Offer> = (!has_own).then_some(own).into_iter().collect();
        for choice in &setting.choices {
            let mut text = level(&choice.value);
            if let Some(by) = &choice.excluded_by {
                let by = cx.text(&format!("drive.share.excludedBy.{by}"));
                text = SharedString::from(format!("{text} ({by})"));
            }
            offers.push(Offer::new(&choice.value, text).allowed(choice.available));
        }
        let manages = self.file.capabilities.can_manage_access;
        let choice = Choice {
            name: format!("setting {}", setting.key).into(),
            label: label.clone(),
            value: setting.value.clone(),
            offers,
            last: None,
            off: !manages || self.busy || !setting.may_change(),
        };
        let view = cx.entity();
        let select = choose(Shape::SETTING, choice, cx, move |value, window, cx| {
            view.update(cx, |this, cx| {
                this.change(setting.clone(), value, window, cx);
            });
        });
        row()
            .flex_wrap()
            .gap(px(12.))
            .mt(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w(px(190.))
                    .says(label)
                    .children(from.map(|from| under(from, cx)))
                    .children(kept),
            )
            .child(div().w(px(224.)).flex_none().child(select))
            .into_any_element()
    }
}
