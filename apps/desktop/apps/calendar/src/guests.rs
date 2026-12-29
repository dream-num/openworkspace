//! The guests of an event: who they are to the server when it is written, and who comes when it is read.

use crate::{
    calm,
    details::Details,
    facts::fact,
    form::{Form, GOOGLE_GUEST},
};
use gpui::{Context, Div, Window, div, prelude::*, px};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::{
    calendar::event_get::Event,
    contacts::{
        AddressbookResolve, AddressbookResolveInput, AddressbookSearch, AddressbookSearchInput,
    },
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words, Workspace,
    parts::{
        Worded, button, chip, column, held, quiet, row, small_button, symbol, tiny_icon_button,
    },
    people::person,
    pick::Someone,
    who::{self, Card},
};

/// How large the face of a guest is.
const GUEST: f32 = 32.;

impl Form {
    /// Guests who are members of the organization, by id and name.
    pub(crate) fn people(&self) -> Vec<(String, String)> {
        let chosen = self.guests.iter();
        chosen
            .filter(|one| matches!(one.kind.as_str(), "person" | "agent"))
            .map(|one| (one.id.clone(), one.name.clone()))
            .collect()
    }
    /// The guests as the server takes them: members, groups and agents by id, and others by their address.
    pub(crate) fn invited(&self) -> (Vec<String>, Vec<String>) {
        let google = self.calendar.starts_with("google-");
        let (mut guests, mut outside) = (vec![], vec![]);
        for one in &self.guests {
            match one.kind.as_str() {
                "group" if one.id.starts_with("group:") => guests.push(one.id.clone()),
                "group" => guests.push(format!("group:{}", one.id)),
                "address" if google => guests.push(format!("{GOOGLE_GUEST}{}", one.id)),
                "address" => outside.push(one.id.clone()),
                _ => guests.push(one.id.clone()),
            }
        }
        (guests, outside)
    }

    /// A label becomes its members. A contact and an address become the member who has it, and stay an address where
    /// nobody has.
    pub(crate) fn settle_guests(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle_names(cx);
        let open: Vec<_> = self
            .guests
            .iter()
            .filter(|one| {
                one.kind == "label"
                    || (one.kind == "address" && one.source.is_empty())
                    || (one.kind == "person" && !matches!(one.source.as_str(), "" | "directory"))
            })
            .cloned()
            .collect();
        for one in open {
            let mut addresses: Vec<_> = one.email.iter().cloned().collect();
            if addresses.is_empty() && one.kind != "label" {
                self.problem = Some(cx.text("calendar.noSuchPerson"));
            }
            addresses.dedup();
            let (members, asked) = (one.members.clone(), one.clone());
            cx.work_in(
                window,
                move |api| {
                    let find = |text: &str| {
                        let input = AddressbookSearchInput {
                            query: Some(text.to_owned()),
                            sources: Some(vec!["directory".into()]),
                            kinds: Some(vec!["person".into()]),
                            limit: Some(8),
                            ..Default::default()
                        };
                        let answer = api.call::<AddressbookSearch>(&input);
                        answer.map(|answer| answer.results).unwrap_or_default()
                    };
                    let mut found: Vec<Someone> = vec![];
                    if !members.is_empty() {
                        let input = AddressbookResolveInput {
                            ids: Some(members.clone()),
                            emails: None,
                        };
                        let known = api.call::<AddressbookResolve>(&input);
                        let known = known.map(|known| known.entries).unwrap_or_default();
                        found.extend(members.iter().map(|id| {
                            let known = known.iter().find(|one| one.id == *id);
                            let name = known.map_or(id, |one| &one.name);
                            Someone {
                                picture: known.and_then(|one| one.picture.clone()),
                                ..Someone::person(id, name)
                            }
                        }));
                    }
                    for address in &addresses {
                        let same = |other: &Option<String>| {
                            other
                                .as_ref()
                                .is_some_and(|other| other.eq_ignore_ascii_case(address))
                        };
                        let known = find(address).into_iter().find(|other| same(&other.email));
                        found.extend(known.map(Someone::from));
                    }
                    found
                },
                move |this, mut found, window, cx| {
                    if found.is_empty()
                        && let Some(address) = asked.email.clone()
                    {
                        found.push(Someone {
                            kind: "address".into(),
                            id: address.to_lowercase(),
                            name: asked.name.clone(),
                            email: Some(address),
                            source: "address".into(),
                            ..Default::default()
                        });
                    }
                    let at = this.guests.iter().position(|one| one.id == asked.id);
                    if let Some(at) = at {
                        this.guests.remove(at);
                        for one in found {
                            if !this.guests.iter().any(|other| other.id == one.id) {
                                this.guests.push(one);
                            }
                        }
                    }
                    this.settle_names(cx);
                    this.follow_times(window, cx);
                },
            );
        }
    }
    /// Whoever comes is offered in the description, and no second time as a guest.
    pub(crate) fn settle_names(&mut self, cx: &mut Context<Self>) {
        let people = self.people();
        self.words.update(cx, |words, _| words.name(people));
        let mut there = vec![Workspace::of(cx).me.user.id.clone()];
        there.extend(self.guests.iter().map(|one| one.id.clone()));
        self.finder.update(cx, |finder, _| finder.leave_out(there));
    }

    /// One press invites the members of the conversation or the project the event was asked for in, all who are not yet guests.
    pub(crate) fn draw_members(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.members.is_empty() {
            return None;
        }
        let left = self.members.iter();
        let left = left.filter(|one| !self.guests.iter().any(|guest| guest.id == one.id));
        let left: Vec<_> = left.cloned().collect();
        if left.is_empty() {
            let text = match self.project {
                Some(_) => "calendar.project.included",
                None => "calendar.booking.membersIncluded",
            };
            let text = quiet(cx.text(text), cx).relative().named("members-in");
            return Some(text.px(px(calm::IN)).py(px(4.)));
        }
        let count = left.len() as i64;
        let label = match self.project {
            Some(_) => "calendar.project.invite",
            None => "calendar.booking.addMembers",
        };
        let label = cx.text_with(label, &[("count", count.into())]);
        let add = calm::act("add-members", label, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.guests.extend(left.iter().cloned());
                this.settle_guests(window, cx);
                this.follow_times(window, cx);
            }))
            .named("add-members");
        Some(row().child(add))
    }

    /// Who is invited so far.
    pub(crate) fn draw_invited(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.guests.is_empty() {
            return None;
        }
        let rows: Vec<_> = self
            .guests
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let label = cx.text_with("ui.people.remove", &[("name", (&one.name).into())]);
                let without = tiny_icon_button(("without", at), "close", label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.guests.remove(at);
                        this.settle_names(cx);
                        this.follow_times(window, cx);
                    }))
                    .named(format!("without {}", one.name));
                let who = match one.card() {
                    Some(card) => who::chip(("invited", at), card, 28., cx).into_any_element(),
                    None => row()
                        .gap(px(8.))
                        .child(one.face(28., cx))
                        .child(div().min_w_0().child(ows_ui::cut::cut(one.name.clone())))
                        .into_any_element(),
                };
                row()
                    .relative()
                    .h(px(40.))
                    .gap(px(8.))
                    .child(div().along().flex_1().min_w_0().child(who))
                    .child(without)
                    .named(format!("chosen {}", one.name))
            })
            .collect();
        let list = div().id("invited").max_h(px(240.)).overflow_y_scroll();
        Some(div().child(list.child(column().children(rows))))
    }
}

impl Details {
    pub(crate) fn draw_guests(&self, event: &Event, cx: &mut Context<Self>) -> Option<Div> {
        let guests = self.guests();
        let outside = event.external_attendees.clone().unwrap_or_default();
        let count = guests.len() + outside.len();
        if count == 0 {
            return None;
        }
        let paint = cx.paint();
        let rows: Vec<_> = guests
            .iter()
            .map(|one| {
                let name = one.name.clone().unwrap_or_else(|| one.id.clone());
                let given = self.response_of(&one.id);
                let response = given.map(|one| one.response.as_str());
                let mark = match response {
                    Some("accepted") => Some(("check", paint.success)),
                    Some("declined") => Some(("close", paint.error)),
                    _ => None,
                };
                let said = match response {
                    None => cx.text("calendar.rsvpPending"),
                    Some("agent") => given
                        .and_then(|one| one.label.clone())
                        .map_or_else(|| cx.text("calendar.agent.attendingLabel"), Into::into),
                    Some(response) => cx.text(&format!("calendar.response.{response}")),
                };
                let said = if response == Some("agent") {
                    let badge = cx.text("calendar.agent.badge");
                    row()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .child(chip(
                            badge,
                            paint.primary_container,
                            paint.on_primary_container,
                        ))
                        .says(said)
                } else {
                    quiet(said, cx).flex_none()
                };
                let note = given.and_then(|one| one.decline_message.clone());
                let card = Card::person(&one.id, &name).picture(one.picture.clone());
                let face = person(&one.id, name.clone(), one.picture.clone(), GUEST, cx).plain();
                let face = div()
                    .relative()
                    .flex_none()
                    .child(who::known("face", card.clone(), face))
                    .children(mark.map(|(icon, ink)| {
                        row()
                            .absolute()
                            .ends_at(px(-2.))
                            .bottom(px(-2.))
                            .size(px(16.))
                            .border_2()
                            .border_color(paint.surface)
                            .justify_center()
                            .rounded_full()
                            .bg(ink)
                            .text_color(paint.surface)
                            .child(symbol(icon).size(px(12.)))
                    }));
                let called = row()
                    .relative()
                    .min_w_0()
                    .child(who::name("name", card, cx))
                    .named(format!("who {name}"));
                row()
                    .id(gpui::SharedString::from(one.id.clone()))
                    .relative()
                    .flex_wrap()
                    .gap_x(px(6.))
                    .py(px(2.))
                    .child(row().min_w_0().gap(px(8.)).child(face).child(called))
                    .child(said)
                    // What they wrote stands under their name.
                    .children(note.map(|note| quiet(note, cx).w_full().ps(px(GUEST + 6.))))
                    .named(format!("guest {name}"))
            })
            .collect();
        let addresses = outside.into_iter().map(|address| {
            div()
                .relative()
                .py(px(2.))
                .says(address.clone())
                .named(format!("outside {address}"))
        });
        let count = cx.text_with("calendar.guestCount", &[("count", count.into())]);
        let body = column()
            .child(div().pb(px(4.)).says(count))
            .children(addresses)
            .children(rows);
        Some(fact("group", body, cx))
    }

    pub(crate) fn draw_rooms(&self, event: &Event, cx: &Context<Self>) -> Option<Div> {
        let rooms = event.resources.as_ref().filter(|rooms| !rooms.is_empty())?;
        let paint = cx.paint();
        let rooms: Vec<_> = rooms
            .iter()
            .map(|room| {
                let mut name = room.name.clone();
                for (before, more) in [(" \u{b7} ", &room.building_name), (" ", &room.floor)] {
                    if let Some(more) = more {
                        name = format!("{name}{before}{more}");
                    }
                }
                let (ground, ink) = if room.status == "accepted" {
                    (paint.secondary_container, paint.on_secondary_container)
                } else {
                    (paint.error_container, paint.on_error_container)
                };
                let status = cx.text(&format!("calendar.resource.status.{}", room.status));
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .py(px(2.))
                    .child(div().min_w_0().says(name))
                    .child(chip(status, ground, ink))
            })
            .collect();
        Some(fact("computer", column().gap(px(4.)).children(rooms), cx))
    }

    /// The question whether they take part, for whom is invited.
    pub(crate) fn draw_answer(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.shown.it.invited != Some(true) {
            return None;
        }
        let paint = cx.paint();
        let workspace = Workspace::of(cx);
        let role = workspace.me.workspace.as_ref().map(|one| one.role.as_str());
        let denied = if role == Some("guest") {
            Some("calendar.agent.guestDisabled")
        } else {
            let event = self.event.ready();
            let off = event.is_some_and(|event| event.allow_attending_agents == Some(false));
            off.then_some("calendar.agent.hostDisabled")
        };
        let answers = ["accepted", "declined", "tentative", "agent"].map(|choice| {
            let on = self.answer.as_deref() == Some(choice);
            held(button(choice), on, cx)
                .disabled(self.sending || (choice == "agent" && denied.is_some()))
                .label(cx.text(&format!("calendar.response.{choice}")))
                .on_click(cx.listener(move |this, _, window, cx| this.answer(choice, window, cx)))
                .named(format!("answer {choice}"))
        });
        let agent = self.answer.as_deref() == Some("agent") && denied.is_none();
        let update = agent.then(|| {
            column()
                .gap(px(8.))
                .says(cx.text("calendar.agent.updateLabel"))
                .child(
                    div()
                        .relative()
                        .child(ows_ui::parts::area(&self.update, cx))
                        .named("agent-update"),
                )
                .child(quiet(cx.text("calendar.agent.updateHint"), cx))
                .child(
                    row()
                        .justify_to_end()
                        .gap(px(8.))
                        .children(self.update_kept.then(|| {
                            div()
                                .flex_1()
                                .child(quiet(cx.text("calendar.agent.saved"), cx))
                        }))
                        .child(
                            small_button("save-update")
                                .primary()
                                .loading(self.sending)
                                .worded(cx.text("calendar.agent.saveUpdate"))
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.save_update(window, cx)),
                                )
                                .named("save-update"),
                        ),
                )
        });
        Some(
            column()
                .relative()
                .flex_none()
                .mx(px(8.))
                .gap(px(12.))
                .ps(px(26.))
                .pe(px(24.))
                .pt(px(12.))
                .pb(px(32.))
                .border_t_1()
                .border_color(paint.divider_soft)
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(72.))
                                .font_weight(MEDIUM)
                                .says(cx.text("calendar.going")),
                        )
                        .children(answers),
                )
                .children(denied.map(|id| quiet(cx.text(id), cx)))
                .children(update)
                .named("answer"),
        )
    }
}
