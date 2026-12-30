//! What the widget tells of a conversation, reckoned from what the workspace says of it, as the page's
//! `modules/chat/client/MessagesWidget.tsx` does.

use crate::{
    text,
    wire::{Person, Post, Room, again},
};
use gpui::{App, SharedString};
use ows_api::chat::{conversation_list as list, message_get::Card};
use ows_ui::{When, Words, Workspace};

/// What the one quick answer is.
pub const LIKE: &str = "👍";

/// A conversation, with the last thing said there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    pub room: Room,
    pub name: SharedString,
    pub text: SharedString,
    pub at: i64,
    /// Someone's words here have not been read.
    pub waiting: bool,
    pub mine: bool,
    /// The last message.
    pub last: String,
    /// Whom it is with, where that is one person.
    pub person: Option<Person>,
    /// Who said the last thing in a group.
    pub by: Option<Person>,
    pub answerable: bool,
    /// Its content stays in Chat.
    pub sealed: bool,
    pub takes_back: bool,
}
impl Talk {
    /// Whether it shows itself and not the one it is with.
    pub fn is_group(&self) -> bool {
        !self.room.is_direct()
    }
    /// The last words, with who said them where that was the person.
    pub fn words(&self, cx: &App) -> SharedString {
        if self.mine {
            return cx.text_with("chat.desk.mine", &[("text", (&*self.text).into())]);
        }
        self.text.clone()
    }
}

/// The workspace's own notices end with the address of what they are about, which the bubble leads to already.
fn without_lead(text: &str) -> &str {
    /// Behind a capital letter and at least one more.
    fn name(rest: &str) -> Option<&str> {
        let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
        let (name, after) = rest.split_at(end.unwrap_or(rest.len()));
        (name.len() > 1 && name.starts_with(|letter: char| letter.is_ascii_uppercase()))
            .then_some(after)
    }
    let leads = |rest: &str| {
        let Some(rest) = name(rest) else { return false };
        let ends = |rest: &str| match rest.strip_prefix(':') {
            Some(address) => address.split_whitespace().count() <= 1,
            None => rest.trim().is_empty(),
        };
        ends(rest) || rest.strip_prefix(' ').and_then(name).is_some_and(ends)
    };
    let word = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    for (at, sign) in text.match_indices("Open in ") {
        if !text[..at].ends_with(word) && leads(&text[at + sign.len()..]) {
            return text[..at].trim_end();
        }
    }
    text
}
pub fn plain(words: &str, most: usize) -> String {
    text::snippet(without_lead(words), most)
}
/// Where a message of an app leads: the address of the workspace it ends with.
fn leads(words: &str) -> Option<String> {
    let last = words.split_whitespace().next_back()?;
    let path = match last.split_once("://") {
        Some(("http" | "https", rest)) => &rest[rest.find('/')?..],
        _ => last,
    };
    let place = path.strip_prefix('/')?;
    (place.starts_with("#/") && place.len() > 2).then(|| place.to_owned())
}

/// The conversations with something to tell, those that wait first. `me` is the person.
pub fn talks(rooms: &[Room], me: &str, cx: &App) -> Vec<Talk> {
    let mut talks: Vec<_> = rooms.iter().filter_map(|room| talk(room, me, cx)).collect();
    talks.sort_by_key(|talk| std::cmp::Reverse((talk.waiting, talk.at)));
    talks
}
fn talk(room: &Room, me: &str, cx: &App) -> Option<Talk> {
    let last = room.last.as_ref()?;
    let now = cx.clock().now().timestamp().as_millisecond();
    if room.kind() == "self" || last.expires_at.is_some_and(|until| until <= now) {
        return None;
    }
    let sender = last.sender.clone().unwrap_or_default();
    let person = sender.kind == "person";
    let sealed = room.kind() == "ephemeral" || room.encrypted == Some(true);
    let mine = person && sender.id == me;
    let unwanted = person && room.blocks(&sender.id);
    let said = || plain(last.snippet.as_deref().unwrap_or_default(), 140);
    let text = match &last.card {
        _ if unwanted => cx.text("chat.dm.hiddenPost"),
        _ if room.kind() == "ephemeral" => cx.text("chat.ephemeral.preview"),
        Some(card) if card.state == "ok" => {
            let name = card.name.as_deref().unwrap_or_default();
            cx.text_with("chat.desk.file", &[("name", name.into())])
        }
        Some(_) => cx.text("chat.preview.sharedFile"),
        None => match said() {
            words if !words.is_empty() => words.into(),
            _ if last.voice == Some(true) => cx.text("chat.voice.message"),
            _ => cx.text("chat.attachment"),
        },
    };
    let new = room.unread > 0 || room.mentions > 0 || room.marked_unread == Some(true);
    let by = person && !mine && !unwanted;
    Some(Talk {
        name: room.name(cx),
        text,
        at: last.sent_at.unwrap_or_default(),
        waiting: !room.muted() && !mine && new,
        mine,
        last: last.id.clone().unwrap_or_default(),
        person: (room.is_direct().then(|| room.other(me)).flatten()).cloned(),
        by: by.then(|| again(&sender)),
        answerable: !sealed
            && room.allows("post")
            && room.peer_departed != Some(true)
            && room.blocked_by_me != Some(true),
        sealed,
        takes_back: (room.message_windows.as_ref()).is_none_or(|windows| windows.delete_enabled),
        room: room.clone(),
    })
}

/// A message of a conversation that is carried on here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub id: String,
    pub text: SharedString,
    pub mine: bool,
    pub by: Option<Person>,
    /// Where it leads, which an app wrote.
    pub leads: Option<String>,
    pub files: Vec<Card>,
    pub emojis: String,
}
pub fn line(post: &Post, room: &Room, me: &str, cx: &App) -> Option<Line> {
    if !post.is_whole() {
        return None;
    }
    let person = post.sender.kind == "person";
    // As in Chat, where one press shows it: that something was said, but neither what nor by whom.
    if person && room.blocks(&post.sender.id) {
        return Some(Line {
            id: post.id.clone(),
            text: cx.text("chat.dm.hiddenPost"),
            ..Default::default()
        });
    }
    let files = post.files.iter().filter_map(|file| file.card.clone());
    let files: Vec<Card> = files
        .chain(post.links.iter().flatten().cloned())
        .filter(|card| card.state == "ok")
        .collect();
    // The address of a file that is drawn below says nothing more.
    let urls = files.iter().filter_map(|card| card.url.as_deref());
    let said = urls
        .filter(|url| !url.is_empty())
        .fold(post.text.clone(), |text, url| text.replace(url, ""));
    let mut text: SharedString = plain(&said, 400).into();
    if text.is_empty() && files.is_empty() {
        text = cx.text(if post.voice.is_some() {
            "chat.voice.message"
        } else if post.meeting.is_some() {
            "chat.meeting"
        } else {
            "chat.attachment"
        });
    }
    let emojis = post.reactions.iter().filter_map(|one| one.emoji.as_deref());
    Some(Line {
        id: post.id.clone(),
        text,
        mine: person && post.sender.id == me,
        by: person.then(|| again(&post.sender)),
        leads: (post.sender.kind == "app")
            .then(|| leads(&post.text))
            .flatten(),
        files,
        emojis: emojis
            .filter(|emoji| !emoji.starts_with(':'))
            .take(3)
            .collect(),
    })
}

/// How many of the newest lines there is room for, each whole. `heights` begins with the newest, which is always there.
pub fn whole(heights: &[f32], room: f32) -> usize {
    let mut used = 0.;
    let fit = heights.iter().take_while(|height| {
        used += **height;
        used <= room + 0.5
    });
    fit.count().max(1)
}

/// The made-up conversations of the dialogs, as the page has them.
pub fn samples(cx: &App) -> Vec<Room> {
    let now = cx.clock().now().timestamp().as_millisecond();
    let people = [
        ("maya", 118, 6),
        ("team", 113, 24),
        ("lin", 125, 70),
        ("design", 123, 1500),
        ("li", 107, 2900),
    ];
    let one = |id: String, name: &str, face: u32| Person {
        id,
        name: name.to_owned(),
        picture: Some(format!("/avatars/fluent/{face}.webp")),
        ..Default::default()
    };
    let rooms = people.iter().enumerate().map(|(at, (who, face, minutes))| {
        let name = cx.text(&format!("chat.desk.sample.{who}")).to_string();
        let person = one(format!("sample-{who}"), &name, *face);
        let faces: &[u32] = match *who {
            "team" => &[113, 123, 125, 101],
            "design" => &[123, 125, 101],
            _ => &[],
        };
        let group = !faces.is_empty();
        let faces = faces
            .iter()
            .map(|face| one(format!("sample-{face}"), &name, *face));
        let sender = list::Sender {
            kind: "person".into(),
            id: person.id.clone(),
            name: name.clone(),
            picture: person.picture.clone(),
            ..Default::default()
        };
        Room(list::Conversation {
            id: (*who).to_owned(),
            kind: Some(if group { "group" } else { "direct" }.into()),
            name: group.then(|| name.clone()),
            people: Some(if group { faces.collect() } else { vec![person] }),
            unread: i64::from(at < 2),
            last: Some(list::Last {
                id: Some((*who).to_owned()),
                sender: Some(sender),
                sent_at: Some(now - minutes * 60_000),
                snippet: Some(cx.text(&format!("chat.desk.sample.{who}Text")).to_string()),
                ..Default::default()
            }),
            ..Default::default()
        })
    });
    rooms.collect()
}
/// What was said in the first of them.
pub fn sample_lines(cx: &App) -> Vec<Line> {
    let said = ["them1", "them2", "me1", "them3", "mayaText"];
    let line = |id: &str| Line {
        id: id.into(),
        text: cx.text(&format!("chat.desk.sample.{id}")),
        mine: id == "me1",
        emojis: if id == "them1" { LIKE } else { "" }.into(),
        ..Default::default()
    };
    said.map(line).into()
}

/// Who is signed in.
pub fn me(cx: &App) -> String {
    Workspace::of(cx).me.user.id.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_ends_before_what_it_leads_to() {
        for (told, left) in [
            (
                "Trip Travel - 6800 Open in Approvals: /#/approvals/5d70",
                "Trip Travel - 6800",
            ),
            ("Your task is due. Open in To Do", "Your task is due."),
            ("Your task is due. Open in Tasks", "Your task is due."),
            ("See it.\nOpen in Drive:  ", "See it."),
            ("Open in Drive: /#/drive now", "Open in Drive: /#/drive now"),
            ("Open in the morning", "Open in the morning"),
            ("Reopen in Drive", "Reopen in Drive"),
            ("Good morning", "Good morning"),
        ] {
            assert_eq!(without_lead(told), left, "{told}");
        }
    }
    #[test]
    fn an_app_leads_to_the_address_it_ends_with() {
        assert_eq!(leads("Open: /#/tasks/1").as_deref(), Some("#/tasks/1"));
        assert_eq!(
            leads("Open: https://work.example/#/tasks/1 ").as_deref(),
            Some("#/tasks/1")
        );
        for none in [
            "",
            "Hello",
            "/#/",
            "/#/tasks/1 and more",
            "https://work.example/tasks",
        ] {
            assert_eq!(leads(none), None, "{none}");
        }
    }
    #[test]
    fn only_whole_messages_are_shown_and_the_newest_always() {
        assert_eq!(whole(&[41., 41., 61.], 143.), 3);
        assert_eq!(whole(&[41., 41., 61.], 142.), 2);
        assert_eq!(whole(&[101., 41.], 60.), 1);
        assert_eq!(whole(&[101.], 0.), 1);
    }
}
