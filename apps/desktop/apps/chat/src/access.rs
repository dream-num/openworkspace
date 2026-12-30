//! Before files are shared, whoever could not open them is named, and the person decides what to do about it.

use crate::{frame::refusal, wire::Room};
use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_api::chat;
use ows_ui::{
    CallError, Calls, Named, Sides, Words,
    parts::{Waits, bare, button, column, framed, quiet, row, toast_problem},
    pick::choice_button,
    radio::{Radio, RadioGroup},
};

const ROLES: [&str; 3] = ["viewer", "commenter", "editor"];

/// Goes on at once where nobody is left out, and otherwise once the person decided about those who are.
pub fn settle<V: 'static>(
    found: chat::FileCheckOutput,
    room: &Room,
    goes: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
    view: &mut V,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let access = Access::new(found, room.external == Some(true));
    if !access.found.external && access.shut().next().is_none() {
        return goes(view, window, cx);
    }
    ask(access, room, "chat.shareFilesTitle", goes, window, cx);
}

/// Who cannot open the files of something that is not sent yet. Sharing them holds at once.
pub fn manage<V: 'static>(
    files: Vec<String>,
    room: &Room,
    shared: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let input = chat::FileCheckInput {
        conversation: room.id.clone(),
        files,
    };
    let room = room.clone();
    cx.call_in::<chat::FileCheck>(window, input, move |_, found, window, cx| match found {
        Ok(found) => {
            let mut access = Access::new(found, room.external == Some(true));
            access.sends = false;
            ask(access, &room, "chat.cardAccess.manage", shared, window, cx);
        }
        Err(error) => toast_problem(&error, window, cx),
    });
}

fn ask<V: 'static>(
    access: Access,
    room: &Room,
    title: &str,
    goes: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let title = cx.text(if access.found.external {
        "chat.externalWarningTitle"
    } else {
        title
    });
    let access = cx.new(|_| access);
    let (view, room) = (cx.entity(), room.id.clone());
    window.open_dialog(cx, move |dialog, _, cx| {
        let (shares, sends) = (access.read(cx).to.is_some(), access.read(cx).sends);
        let label = match (sends, shares) {
            (true, true) => "chat.shareAndSend",
            (true, false) => "chat.sendAnyway",
            (false, true) => "chat.secretary.shareFiles",
            (false, false) => "chat.secretary.backToDraft",
        };
        let cancel = bare(button("cancel"), cx)
            .label(cx.text("ui.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("cancel");
        let (asked, view, room, goes) = (access.clone(), view.clone(), room.clone(), goes.clone());
        let agree = button("confirm")
            .primary()
            .label(cx.text(label))
            .waits(access.read(cx).busy, cx)
            .on_click(move |_, window, cx| {
                let grant = asked.read(cx).grant(&room);
                let (asked, goes) = (asked.clone(), goes.clone());
                view.update(cx, |this, cx| {
                    let Some(input) = grant else {
                        window.close_dialog(cx);
                        return goes(this, window, cx);
                    };
                    asked.update(cx, |asked, cx| asked.begins(cx));
                    cx.call_in::<chat::FileGrant>(
                        window,
                        input,
                        move |this, answer, window, cx| match answer {
                            Ok(_) => {
                                window.close_dialog(cx);
                                goes(this, window, cx);
                            }
                            Err(error) => asked.update(cx, |asked, cx| asked.fails(&error, cx)),
                        },
                    );
                });
            })
            .named("confirm");
        framed(dialog, title.clone(), 520.)
            .child(access.clone())
            .footer(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .child(cancel)
                    .child(agree),
            )
    });
}

/// Who cannot open the files of a message, and what to do about it.
struct Access {
    found: chat::FileCheckOutput,
    guests: bool,
    /// `conversation`, `members`, or nothing for sending without sharing.
    to: Option<&'static str>,
    role: &'static str,
    /// The files go out with a message once this is settled.
    sends: bool,
    busy: bool,
    refused: Option<SharedString>,
}
impl Access {
    fn new(found: chat::FileCheckOutput, guests: bool) -> Self {
        let mut this = Self {
            found,
            guests,
            to: None,
            role: "viewer",
            sends: true,
            busy: false,
            refused: None,
        };
        this.to = (!this.shareable().is_empty()).then_some("conversation");
        this
    }
    fn begins(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.refused = None;
        cx.notify();
    }
    fn fails(&mut self, error: &CallError, cx: &mut Context<Self>) {
        self.busy = false;
        self.refused = Some(cx.problem(error));
        cx.notify();
    }
    fn shut(
        &self,
    ) -> impl Iterator<
        Item = (
            &chat::file_check::File,
            &[chat::conversation_get::AvatarPeopleItem],
        ),
    > {
        self.found.files.iter().filter_map(|file| {
            let people = file
                .cannot_open
                .as_deref()
                .filter(|people| !people.is_empty())?;
            Some((file, people))
        })
    }
    fn shareable(&self) -> Vec<String> {
        let can = self.shut().filter(|(file, _)| file.can_share == Some(true));
        can.filter_map(|(file, _)| Some(file.file.as_ref()?.id.clone()))
            .collect()
    }
    fn grant(&self, room: &str) -> Option<chat::FileGrantInput> {
        Some(chat::FileGrantInput {
            conversation: room.to_owned(),
            files: Some(self.shareable()),
            to: Some(self.to?.to_owned()),
            role: Some(self.role.to_owned()),
            ..Default::default()
        })
    }
}
impl Render for Access {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shut = self.shut().map(|(file, people)| {
            let names: Vec<_> = people.iter().map(|person| person.name.as_str()).collect();
            let name = file
                .file
                .as_ref()
                .and_then(|file| file.name.clone())
                .unwrap_or_default();
            cx.text_with(
                "chat.cannotOpenFile",
                &[
                    ("count", (people.len() as i64).into()),
                    ("name", (&name).into()),
                    ("people", (&names.join(", ")).into()),
                ],
            )
        });
        let shut: Vec<_> = shut.collect();
        let can = !self.shareable().is_empty();
        let ways = [
            (
                Some("conversation"),
                "access-room",
                "chat.shareWithConversation",
            ),
            (Some("members"), "access-people", "chat.shareWithPeople"),
            (None, "access-none", "chat.dontShare"),
        ];
        let at = ways.iter().position(|way| way.0 == self.to);
        let choices = RadioGroup::vertical("access")
            .selected_index(at)
            .children(
                ways.map(|(_, name, label)| Radio::new(name).label(cx.text(label)).named(name)),
            )
            .on_click(cx.listener(move |this, at: &usize, _, cx| {
                this.to = ways[*at].0;
                cx.notify();
            }));
        let roles = ROLES.map(|role| (role, cx.text(&format!("chat.role.{role}"))));
        let view = cx.entity();
        let role = choice_button(
            "access-role",
            &self.role,
            roles.into(),
            move |role, _, cx| {
                view.update(cx, |this, cx| {
                    this.role = role;
                    cx.notify();
                });
            },
        );
        let role = row()
            .gap(px(8.))
            .says(cx.text("chat.accessRole"))
            .child(role);
        column()
            .relative()
            .gap(px(12.))
            .children(self.found.external.then(|| cx.text("chat.externalWarning")))
            .children(shut.into_iter().map(|words| div().says(words)))
            .when(can, |form| form.child(choices))
            .when(can && self.to.is_some(), |form| form.child(role))
            .when(!can && self.shut().next().is_some(), |form| {
                form.child(quiet(cx.text("chat.cannotShare"), cx))
            })
            .children(self.guests.then(|| quiet(cx.text("chat.guestPolicy"), cx)))
            .children((!self.sends).then(|| quiet(cx.text("chat.secretary.shareNote"), cx)))
            .children(self.refused.clone().map(|why| refusal(why, cx)))
            .named("access")
    }
}
