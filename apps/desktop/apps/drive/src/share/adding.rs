//! Those who are being added: what they may do, whether they are told, and what it means.

use super::{
    field::has_department,
    look::{Choice, Shape, choose, filled, impact, note},
    panel::{Share, View},
};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use gpui_component::Disableable;
use ows_ui::{
    Named, Sides, Words, Workspace,
    checkbox::Checkbox,
    parts::{bare, button, row},
};

impl Share {
    /// The role of those who are added, beside the field.
    pub(super) fn draw_new_role(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let choice = Choice {
            name: "new-role".into(),
            label: cx.text("drive.share.roleForNew"),
            value: self.role.clone(),
            offers: self.offers(&self.role, false, cx),
            last: None,
            off: self.busy,
        };
        choose(Shape::NEW, choice, cx, move |role, _, cx| {
            view.update(cx, |this, cx| {
                this.role = role;
                cx.notify();
            });
        })
    }

    pub(super) fn draw_adding(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let chosen = self.field.read(cx).chosen();
        let (nobody, department) = (chosen.is_empty(), has_department(chosen));
        let tells = chosen.iter().any(|pick| pick.is_person());
        let mut parts = vec![];
        if tells && Workspace::of(cx).has("notifications") {
            let words = cx.text("drive.share.notifyPeople");
            let tick = Checkbox::new("notify")
                .accessibility_label(words.clone())
                // As far from the box as in the page's dialog, which is farther than elsewhere.
                .child(div().ps(px(6.)).says(words))
                .checked(self.notify)
                .on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.notify = *on;
                    cx.notify();
                }));
            let line = row().min_h(px(40.)).child(tick).named("notify");
            parts.push(line.into_any_element());
        }
        if department {
            let meant = cx.text("drive.share.departmentAccess");
            parts.push(impact(meant, false, cx).into_any_element());
        }
        parts.push(note(cx.text("drive.share.send.directGrant"), cx).into_any_element());
        parts.push(
            row()
                .mt(px(16.))
                .justify_to_end()
                .gap(px(8.))
                .child(
                    div()
                        .relative()
                        .child(
                            bare(button("cancel"), cx)
                                .px(px(16.))
                                .label(cx.text("ui.cancel"))
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.turn(View::People, window, cx);
                                })),
                        )
                        .named("cancel"),
                )
                .child(
                    filled("send", cx.text("drive.share"), self.busy || nobody, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
                        .named("send"),
                )
                .into_any_element(),
        );
        parts
    }
}
