//! Who has the file, one under another, with the role each has.

use super::*;

/// Somebody or something that has the file: how it is called, its picture, and the card of a person or a group.
pub(super) struct Holder {
    name: SharedString,
    email: Option<SharedString>,
    face: AnyElement,
    card: Option<Card>,
}

impl Share {
    /// Who a subject is, with their picture.
    fn who(&self, subject: &Subject, cx: &Context<Self>) -> Holder {
        let round = |icon: &str| {
            row()
                .size(px(32.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .bg(cx.paint().surface_container_high)
                .child(symbol(icon).size(px(18.)))
                .into_any_element()
        };
        let other = |name: SharedString, email, icon| Holder {
            name,
            email,
            face: round(icon),
            card: None,
        };
        let id = subject.id();
        match subject.kind.as_str() {
            "user" | "group" => {
                let known = self.names.get(id);
                let name = known.map_or(id, |one| &one.name);
                let email = known.and_then(|one| one.email.clone());
                let (card, face) = if subject.kind == "group" {
                    (Card::group(id, name), round("group"))
                } else {
                    let picture = known.and_then(|one| one.picture.clone());
                    let card = Card::person(id, name).picture(picture);
                    let face = card.face(32., cx);
                    (card, face)
                };
                Holder {
                    name: name.to_owned().into(),
                    email: email.clone().map(Into::into),
                    face,
                    card: Some(card.email(email)),
                }
            }
            ROLE => {
                let name = self.roles.iter().find(|role| role.id == id);
                let name = name.map_or(id, |role| &role.name).to_owned();
                let about = cx.text("drive.share.organizationRole");
                other(name.into(), Some(about), "admin_panel_settings")
            }
            // People another app keeps together, such as those of a conversation.
            _ => other(cx.text("drive.share.moduleSubject"), None, "group"),
        }
    }

    pub(super) fn draw_people(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        let mut out = column().gap(px(4.));
        out = out.child(section(cx.text("drive.share.peopleWithAccess")));
        if let Some(hidden) = &self.hidden {
            return out
                .child(quiet(hidden.clone(), cx))
                .child(self.draw_foot(cx))
                .into_any_element();
        }
        let access = match &self.access {
            Loaded::Ready(access) => access,
            Loaded::Waiting => return out.child(waiting(cx)).into_any_element(),
            Loaded::Failed(error) => {
                return out.child(problem(cx.problem(error), cx)).into_any_element();
            }
        };
        if self.file.drive_id.is_some() {
            out = out.child(hint(cx.text("drive.share.projectAccessRemains"), cx));
        }
        let me = Workspace::of(cx).me.user.id.clone();
        let may_manage = self.file.capabilities.can_manage_access;
        let you = |own: bool, cx: &Context<Self>| {
            own.then(|| quiet(cx.text("drive.share.you"), cx).flex_none())
        };
        // The owner first: a person, or the shared drive.
        let owner = Subject::new("user", &access.owner);
        let owner = if self.file.drive_id.is_some() {
            let name = if self.file.owner.name.is_empty() {
                cx.text("drive.share.teamDrive")
            } else {
                self.file.owner.name.clone().into()
            };
            let face = row()
                .size(px(32.))
                .justify_center()
                .child(ows_ui::kind::mark("drive", 22., cx));
            Holder {
                name,
                email: None,
                face: face.into_any_element(),
                card: None,
            }
        } else {
            self.who(&owner, cx)
        };
        out = out.child(line(
            "owner",
            owner,
            you(self.file.drive_id.is_none() && access.owner == me, cx),
            None,
            quiet(cx.text("drive.role.owner"), cx).into_any_element(),
            cx,
        ));
        for grant in access.lines() {
            if ["members", AUDIENCE].contains(&grant.subject.kind.as_str()) {
                continue;
            }
            let holder = self.who(&grant.subject, cx);
            let name = holder.name.clone();
            let own = grant.subject.kind == "user" && grant.subject.id() == me;
            let from = grant.inherited.as_ref().map(|id| {
                let folder = self.folder_name(id, cx);
                cx.text_with(
                    "drive.share.fromFolder",
                    &[("name", folder.as_str().into())],
                )
            });
            let end = if from.is_some() || !(may_manage || own) {
                quiet(cx.text(&format!("drive.role.{}", grant.role)), cx).into_any_element()
            } else {
                let mut offers = self.offers(&grant.role, cx);
                offers.push(Offer::new(
                    "remove",
                    cx.text(if self.file.drive_id.is_some() {
                        "drive.share.removeDirectAccess"
                    } else {
                        "drive.share.removeAccess"
                    }),
                ));
                let (view, subject) = (cx.entity(), grant.subject.clone());
                select(
                    format!("role {name}"),
                    &grant.role,
                    offers,
                    self.busy,
                    move |role, window, cx| {
                        let subject = subject.clone();
                        view.update(cx, |this, cx| {
                            if role == "remove" {
                                this.revoke(subject, window, cx);
                            } else {
                                this.grant(subject, role, window, cx);
                            }
                        });
                    },
                )
                .into_any_element()
            };
            let id = format!(
                "{} {} {}",
                grant.subject.kind,
                grant.subject.id(),
                grant.inherited.as_deref().unwrap_or_default()
            );
            out = out.child(line(&id, holder, you(own, cx), from, end, cx));
        }
        out.child(section(cx.text("drive.share.generalAccess")).mt(px(12.)))
            .child(self.draw_general(access, cx))
            .child(self.draw_foot(cx))
            .into_any_element()
    }
}

/// One who has the file: a picture, a name with what is under it, and the role. The picture and the name of a person
/// open their card, and those of a group its name alone.
fn line(
    id: &str,
    holder: Holder,
    you: Option<gpui::Div>,
    from: Option<SharedString>,
    end: AnyElement,
    cx: &Context<Share>,
) -> impl IntoElement {
    let Holder {
        name,
        email,
        face,
        card,
    } = holder;
    let known = format!("has {name}");
    let face = match card.clone().filter(|card| card.kind == who::Kind::Person) {
        Some(card) => {
            let id = SharedString::from(format!("face {id}"));
            who::known(id, card, face).into_any_element()
        }
        None => face,
    };
    let called = match card {
        Some(card) => {
            let id = SharedString::from(format!("name {id}"));
            who::name(id, card, cx).into_any_element()
        }
        None => div()
            .truncate()
            .child(ows_ui::cut::cut(name))
            .into_any_element(),
    };
    row()
        .relative()
        .gap(px(12.))
        .py(px(4.))
        .child(face)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(row().gap(px(6.)).child(called).children(you))
                .children(email.map(|email| hint(email, cx).truncate()))
                .children(from.map(|from| hint(from, cx).truncate())),
        )
        .child(end)
        .named(known)
}
