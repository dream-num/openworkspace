//! What everyone with the link may do.

use super::{
    look::{Choice, Shape, choose, under},
    panel::Share,
};
use crate::access::{AUDIENCE, Access};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px,
};
use ows_ui::{
    MEDIUM, Named, Paints, Words,
    cut::cut,
    fields::Offer,
    parts::{column, row, symbol},
};

const RESTRICTED: &str = "restricted";

impl Share {
    pub(super) fn draw_general(&self, access: &Access, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let general = access.general();
        let value = general
            .as_ref()
            .map_or(RESTRICTED.to_owned(), |grant| grant.subject.value());
        let mut offers = vec![
            Offer::new(RESTRICTED, cx.text("drive.share.restricted")),
            Offer::new("members", self.organization(cx)),
        ];
        for one in &self.names.audiences {
            let value = format!("{AUDIENCE}:{}", one.id);
            offers.push(Offer::new(value, self.names.audience(&one.id, cx)));
        }
        // One that is gone from the list still says what it is.
        if let Some(grant) = general.as_ref()
            && !offers.iter().any(|offer| offer.value == value)
        {
            let name = self.names.audience(grant.subject.id(), cx);
            offers.push(Offer::new(value.clone(), name));
        }
        let shown = offers.iter().find(|offer| offer.value == value);
        let shown = shown.map(|offer| offer.text.clone()).unwrap_or_default();
        let from = general.as_ref().and_then(|grant| grant.inherited.clone());
        let is_open = general.is_some();
        let manages = self.file.capabilities.can_manage_access;
        let changes = from.is_none() && if is_open { manages } else { self.can_share() };
        let what = if changes {
            let choice = Choice {
                name: "general".into(),
                label: cx.text("drive.share.generalAccess"),
                value,
                offers,
                last: None,
                off: self.busy,
            };
            let view = cx.entity();
            choose(Shape::GENERAL, choice, cx, move |value, window, cx| {
                view.update(cx, |this, cx| this.open_to(value, window, cx));
            })
            .into_any_element()
        } else {
            div()
                .relative()
                .min_w_0()
                .font_weight(MEDIUM)
                .child(cut(shown))
                .named("general-fixed")
                .into_any_element()
        };
        let mut lead = match &general {
            Some(grant) => cx.text(&format!("drive.share.anyoneInOrganization.{}", grant.role)),
            None => cx.text("drive.share.onlyPeopleWithAccess"),
        }
        .to_string();
        if let Some(from) = &from {
            let folder = self.names.folder(from, cx);
            let from = [("name", folder.as_str().into())];
            lead = format!(
                "{lead} \u{b7} {}",
                cx.text_with("drive.share.fromFolder", &from)
            );
        }
        let role = general.map(|grant| {
            if from.is_some() || !manages {
                return self.fixed(&grant.role, cx);
            }
            let choice = Choice {
                name: "general-role".into(),
                label: cx.text("drive.share.roleOfOrganization"),
                value: grant.role.clone(),
                offers: self.offers(&grant.role, false, cx),
                last: None,
                off: self.busy,
            };
            let (view, subject) = (cx.entity(), grant.subject);
            choose(Shape::ROLE, choice, cx, move |role, window, cx| {
                let subject = subject.clone();
                view.update(cx, |this, cx| this.grant(subject, role, window, cx));
            })
            .into_any_element()
        });
        let sign = row()
            .size(px(36.))
            .flex_none()
            .justify_center()
            .rounded(px(6.))
            .map(|sign| match is_open {
                true => sign
                    .bg(paint.success_container)
                    .text_color(paint.on_success_container),
                false => sign
                    .bg(paint.surface_container_highest)
                    .text_color(paint.on_surface),
            })
            .child(symbol(if is_open { "corporate_fare" } else { "lock" }).size(px(20.)));
        row()
            .min_h(px(48.))
            .py(px(4.))
            .gap(px(12.))
            .child(sign)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(what)
                    .child(under(lead, cx)),
            )
            .children(role)
            .into_any_element()
    }
}
