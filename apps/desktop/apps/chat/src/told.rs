//! A message as the system's own notification: who wrote it, where, and its words, which the server's notice leaves
//! out. The person may answer it there. The page's is `notify` in `modules/chat/client/Chat.tsx`.

use crate::{
    place::{Place, RoomPlace},
    wire::{GetPost, GetRoom, Post, Room, SendPost},
};
use gpui::{App, SharedString, Task};
use ows_api::chat::{
    ConversationGetInput, MessageGetInput, MessageSendInput, ReadMark, ReadMarkInput,
};
use ows_ui::{
    CallError, Route, Words, Workspace,
    announce::{Tells, Told},
    work::aside,
};

pub const TELLS: Tells = Tells {
    app: "chat",
    reads,
    replies,
    marks,
};

/// The message a notice leads to.
fn message(route: &Route) -> Option<(RoomPlace, String)> {
    match Place::read(route) {
        Place::Room(place) => place.message.clone().map(|message| (place, message)),
        _ => None,
    }
}

fn reads(route: &Route, cx: &mut App) -> Task<Option<Told>> {
    let Some((place, message)) = message(route) else {
        return Task::ready(None);
    };
    let api = Workspace::of(cx).api.clone();
    let answer = aside(move || {
        let room = api.call::<GetRoom>(&ConversationGetInput {
            conversation: place.room.clone(),
            omit_preview: Some(true),
            ..Default::default()
        });
        // What vanishes is not even asked for.
        let room = room.ok()?;
        let message = MessageGetInput {
            conversation: place.room,
            message,
            for_assistant: None,
        };
        let post = (room.kind() != "ephemeral").then(|| api.call::<GetPost>(&message).ok());
        Some((room, post.flatten()))
    });
    cx.spawn(async move |cx| {
        let (room, post) = answer.await.ok()??;
        Some(cx.update(|cx| words(&room, post.as_ref(), cx)))
    })
}
fn words(room: &Room, post: Option<&Post>, cx: &App) -> Told {
    let Some(post) = post else {
        return Told {
            title: room.name(cx),
            body: cx.text("chat.ephemeral.notificationBody"),
            answers: false,
        };
    };
    let sender = &post.sender.name;
    let title: SharedString = if room.is_direct() {
        sender.clone().into()
    } else {
        format!("{sender} \u{b7} {}", room.name(cx)).into()
    };
    Told {
        title,
        body: post.line(cx),
        answers: true,
    }
}

/// An answer goes where the message is: into its thread, where it is in one.
fn replies(route: &Route, text: String, cx: &mut App) -> Task<Result<(), CallError>> {
    let Some((place, message)) = message(route) else {
        return Task::ready(Ok(()));
    };
    let api = Workspace::of(cx).api.clone();
    let answer = aside(move || {
        let asked = MessageGetInput {
            conversation: place.room.clone(),
            message,
            for_assistant: None,
        };
        let thread = api.call::<GetPost>(&asked)?.thread.clone();
        let sent = MessageSendInput {
            conversation: place.room,
            text: Some(text),
            thread,
            ..Default::default()
        };
        api.call::<SendPost>(&sent).map(drop)
    });
    cx.spawn(async move |_| answer.await.unwrap_or(Ok(())))
}

/// The conversation is read up to the message, or the thread it is in. One that vanishes was not shown, so it is not
/// read.
fn marks(route: &Route, cx: &mut App) -> Task<Result<(), CallError>> {
    let Some((place, message)) = message(route) else {
        return Task::ready(Ok(()));
    };
    let api = Workspace::of(cx).api.clone();
    let answer = aside(move || {
        let room = api.call::<GetRoom>(&ConversationGetInput {
            conversation: place.room.clone(),
            omit_preview: Some(true),
            ..Default::default()
        })?;
        if room.kind() == "ephemeral" {
            return Ok(());
        }
        let asked = MessageGetInput {
            conversation: place.room.clone(),
            message: message.clone(),
            for_assistant: None,
        };
        let read = ReadMarkInput {
            conversation: place.room,
            thread: api.call::<GetPost>(&asked)?.thread.clone(),
            message: Some(message),
            all: None,
        };
        api.call::<ReadMark>(&read).map(drop)
    });
    cx.spawn(async move |_| answer.await.unwrap_or(Ok(())))
}
