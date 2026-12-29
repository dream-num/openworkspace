//! Who has the file, one under another, with the role each has.

use super::{
    look::{Choice, Shape, choose, face, letter, note, sign, title, under},
    names::Holder,
    panel::Share,
};
use crate::access::{Access, Grant, ORGANIZATION_ROLE, Subject};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Sides, Words, Workspace,
    cut::cut,
    fields::Offer,
    parts::{column, row, waiting},
    who::{self, Kind},
};

impl Share {
    pub(super) fn draw_people(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        parts.push(title(cx.text("drive.share.peopleWithAccess")).into_any_element());
        let access = self.access.ready();
        if let Some(hidden) = &self.hidden {
            let hidden = note(hidden.clone(), cx).relative().named("hidden");
            parts.push(hidden.into_any_element());
        } else if let Some(access) = access {
            if self.file.drive_id.is_some() {
                let stays = note(cx.text("drive.share.projectAccessRemains"), cx);
                parts.push(stays.into_any_element());
            }
            let mut lines = vec![self.draw_owner(access, cx)];
            for grant in access.people() {
                lines.push(self.draw_holder(grant, cx));
            }
            let list = column()
                .id("people")
                .relative()
                .max_h(px(260.))
                .overflow_y_scroll()
                .children(lines)
                .named("people");
            parts.push(list.into_any_element());
        } else if matches!(self.access, Loaded::Waiting) {
            parts.push(div().h(px(48.)).child(waiting(cx)).into_any_element());
        }
        parts.push(title(cx.text("drive.share.generalAccess")).into_any_element());
        let nothing = Access::default();
        parts.push(self.draw_general(access.unwrap_or(&nothing), cx));
        parts.extend(self.public.clone().map(IntoElement::into_any_element));
        parts.push(self.draw_foot(cx).into_any_element());
        parts
    }

    /// The owner first: a person, or the shared drive.
    fn draw_owner(&self, access: &Access, cx: &mut Context<Self>) -> AnyElement {
        let me = &Workspace::of(cx).me.user.id;
        let end = fixed(cx.text("drive.role.owner"), cx);
        if self.file.drive_id.is_none() {
            let own = access.owner == *me;
            let owner = self.names.holder(&Subject::new("user", &access.owner), cx);
            return line("owner", "user", owner, own, None, end, cx);
        }
        let name = Some(&self.file.owner.name).filter(|name| !name.is_empty());
        let name = name.map_or_else(|| cx.text("drive.share.teamDrive"), |name| name.into());
        let owner = Holder {
            name,
            under: None,
            card: None,
        };
        line("owner", "drive", owner, false, None, end, cx)
    }

    fn draw_holder(&self, grant: Grant, cx: &mut Context<Self>) -> AnyElement {
        let holder = self.names.holder(&grant.subject, cx);
        let me = &Workspace::of(cx).me.user.id;
        let own = grant.subject.kind == "user" && grant.subject.id() == me;
        let from = grant.inherited.as_ref().map(|id| {
            let folder = self.names.folder(id, cx);
            cx.text_with(
                "drive.share.fromFolder",
                &[("name", folder.as_str().into())],
            )
        });
        let manages = self.file.capabilities.can_manage_access;
        let end = if from.is_some() || !(manages || own) {
            self.fixed(&grant.role, cx)
        } else {
            let name = holder.name.clone();
            let gone = if self.file.drive_id.is_some() {
                "drive.share.removeDirectAccess"
            } else {
                "drive.share.removeAccess"
            };
            let choice = Choice {
                name: format!("role {name}").into(),
                label: cx.text_with("drive.share.roleOf", &[("name", name.as_str().into())]),
                value: grant.role.clone(),
                offers: self.offers(&grant.role, true, cx),
                last: Some(Offer::new("remove", cx.text(gone))),
                off: self.busy,
            };
            let (view, subject) = (cx.entity(), grant.subject.clone());
            choose(Shape::ROLE, choice, cx, move |role, window, cx| {
                let subject = subject.clone();
                view.update(cx, |this, cx| match role == "remove" {
                    true => this.revoke(subject, window, cx),
                    false => this.grant(subject, role, window, cx),
                });
            })
            .into_any_element()
        };
        let id = grant.subject.value();
        line(&id, &grant.subject.kind, holder, own, from, end, cx)
    }

    /// A role that cannot be changed here.
    pub(super) fn fixed(&self, role: &str, cx: &Context<Self>) -> AnyElement {
        fixed(self.role_name(role, cx), cx)
    }
}
fn fixed(role: SharedString, cx: &Context<Share>) -> AnyElement {
    div()
        .flex_none()
        .px(px(10.))
        .text_color(cx.paint().on_surface_disabled)
        .says(role)
        .into_any_element()
}

/// One who has the file: a picture, a name with what is under it, and the role. The picture and the name of a person
/// open their card, and those of a group its name alone.
fn line(
    id: &str,
    kind: &str,
    holder: Holder,
    own: bool,
    from: Option<SharedString>,
    end: AnyElement,
    cx: &Context<Share>,
) -> AnyElement {
    let Holder {
        name,
        under: more,
        card,
    } = holder;
    let person = card.clone().filter(|card| card.kind == Kind::Person);
    let face = match person {
        Some(card) => {
            let face = face(&card, 32., cx);
            who::known(SharedString::from(format!("face {id}")), card, face).into_any_element()
        }
        None => match kind {
            "drive" => letter(&name, cx).into_any_element(),
            ORGANIZATION_ROLE => sign("admin_panel_settings", 32., cx).into_any_element(),
            _ => sign("group", 32., cx).into_any_element(),
        },
    };
    let named = format!("has {name}");
    let called = match card {
        Some(card) => {
            let id = SharedString::from(format!("name {id}"));
            who::name(id, card, cx).into_any_element()
        }
        None => div().min_w_0().child(cut(name)).into_any_element(),
    };
    row()
        .relative()
        .flex_none()
        .min_h(px(48.))
        .py(px(4.))
        .gap(px(12.))
        .child(face)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    row()
                        .gap(px(4.))
                        .font_weight(MEDIUM)
                        .child(div().min_w_0().child(called))
                        .children(own.then(|| div().flex_none().says(cx.text("drive.share.you")))),
                )
                .children(more.map(|more| under(more, cx)))
                .children(from.map(|from| under(from, cx))),
        )
        .child(end)
        .named(named)
        .into_any_element()
}
