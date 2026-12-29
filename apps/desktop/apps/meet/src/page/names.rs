//! Who the ids in meetings, transcripts and minutes belong to. They are asked for together, once each.

use gpui::{App, Context, Div, Entity, ParentElement, SharedString, Styled, div, prelude::*, px};
use ows_api::organization::{MemberList, MemberListInput, member_list::Member};
use ows_ui::{
    Calls, Paints, Sides, Words, Workspace,
    parts::{quiet, row},
    people::person,
    who::{self, Card, Known},
};
use std::{collections::HashMap, time::Duration};

/// How many are asked for in one call.
const TOGETHER: usize = 50;

/// A name as it is said to the person. The server calls an agent by its name and by whose it is, in English, and that
/// part is said in the person's language.
pub fn said(name: &str, cx: &App) -> SharedString {
    let agent = name.strip_suffix("'s agent");
    match agent.and_then(|agent| agent.rsplit_once(" \u{b7} ")) {
        Some((own, owner)) => agent_of(own, owner, cx),
        None => name.to_owned().into(),
    }
}

/// An agent by its name and by whose it is.
pub fn agent_of(name: &str, owner: &str, cx: &App) -> SharedString {
    cx.text_with(
        "meet.agent.of",
        &[("name", name.into()), ("owner", owner.into())],
    )
}

#[derive(Default)]
pub struct Names {
    /// Someone who was asked for and is not there is `None`: they left, or a guest may not see them.
    known: HashMap<String, Option<Member>>,
    wanted: Vec<String>,
}

impl Names {
    /// Asks for whoever is not known yet. Those asked for within a moment go in one call.
    pub fn want(&mut self, ids: impl IntoIterator<Item = String>, cx: &mut Context<Self>) {
        let first = self.wanted.is_empty();
        for id in ids {
            if !id.is_empty() && !self.known.contains_key(&id) && !self.wanted.contains(&id) {
                self.wanted.push(id);
            }
        }
        if !first || self.wanted.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(20))
                .await;
            let _ = this.update(cx, |this, cx| this.ask(cx));
        })
        .detach();
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let wanted = std::mem::take(&mut self.wanted);
        for ids in wanted.chunks(TOGETHER).map(<[String]>::to_vec) {
            let input = MemberListInput {
                ids: Some(ids.clone()),
                ..Default::default()
            };
            cx.call::<MemberList>(input, move |this, answer, cx| {
                let mut found = answer.unwrap_or_default();
                for id in ids {
                    let at = found.iter().position(|member| member.user_id == id);
                    this.known.insert(id, at.map(|at| found.swap_remove(at)));
                }
                cx.notify();
            });
        }
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.known.get(id)?.as_ref()
    }

    /// Their name; "Someone" for who is not there, and nothing while it is being asked.
    pub fn name(&self, id: &str, cx: &App) -> SharedString {
        let me = &Workspace::of(cx).me.user;
        match self.known.get(id) {
            _ if me.id == id => me.name.clone().into(),
            Some(Some(member)) => member.name.clone().into(),
            Some(None) => cx.text("meet.someone"),
            None => "".into(),
        }
    }
}

/// The faces of a few people, one laid over the next, and how many more there are.
pub fn faces(names: &Entity<Names>, ids: &[String], most: usize, cx: &App) -> Div {
    let names = names.read(cx);
    let shown = ids.iter().take(most).enumerate().map(|(at, id)| {
        let picture = names.member(id).and_then(|member| member.picture.clone());
        div()
            .flex_none()
            .p(px(2.))
            .when(at > 0, |face| face.ms(px(-8.)))
            .rounded_full()
            .bg(cx.paint().surface)
            .child(person(id, names.name(id, cx), picture, 24., cx))
    });
    let more = ids.len().saturating_sub(most);
    row()
        .flex_none()
        .children(shown.collect::<Vec<_>>())
        .children((more > 0).then(|| quiet(format!("+{more}"), cx).ps(px(4.))))
}

/// Who has this id, as their card knows them.
fn card(names: &Entity<Names>, id: &str, cx: &App) -> Card {
    let names = names.read(cx);
    let member = names.member(id);
    Card::person(id, names.name(id, cx))
        .picture(member.and_then(|member| member.picture.clone()))
        .email(member.and_then(|member| member.email.clone()))
}
/// A person in a line of text: their picture and their name, which open their card. `place` tells it from another one
/// of theirs beside it.
pub fn chip(names: &Entity<Names>, place: &str, id: &str, cx: &App) -> Known {
    let key = SharedString::from(format!("{place} {id}"));
    who::chip(key, card(names, id, cx), 24., cx)
}
/// A person in a list of people, with a picture of this size. Both open their card.
pub fn line(names: &Entity<Names>, id: &str, size: f32, cx: &App) -> Div {
    let card = card(names, id, cx);
    let face = card.face(size, cx);
    row()
        .gap(px(8.))
        .min_w_0()
        .child(who::known("face", card.clone(), face))
        .child(who::name("name", card, cx))
}
