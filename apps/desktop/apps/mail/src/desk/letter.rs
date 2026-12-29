//! What the widget tells of a mail and where an answer to it goes, as the page's `modules/mail/client/InboxWidget.tsx`
//! reckons it.

use crate::View;
use crate::{
    act::{Act, acts},
    known::{Draft, Listed, Mailbox, Message},
    side::able,
};
use gpui::{App, SharedString};
use ows_api::mail::{
    FolderList, FolderListInput, MailboxList, MailboxListInput, MessageSearch, MessageSearchInput,
};
use ows_client::{Api, api::Answer};
use ows_ui::{Route, When, Words};
use std::rc::Rc;

/// More mailboxes than this would cost the desk more questions than their mails are worth.
const MAILBOXES: usize = 2;
/// How many mails of each are read.
const MAILS: i64 = 12;

/// A mail as the widget shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub id: String,
    /// What its sender's server named it.
    pub sent: Option<String>,
    /// Two mailboxes may name a mail alike.
    pub key: String,
    /// Left out in the samples, where nothing can be done with it.
    pub mailbox: Option<Rc<Mailbox>>,
    pub from: String,
    pub picture: Option<String>,
    pub subject: SharedString,
    pub preview: String,
    pub at: i64,
    pub unread: bool,
    /// It was written to this mailbox, and not only to a list.
    pub mine: bool,
}
impl Letter {
    /// Its place in Mail.
    pub fn route(&self) -> Option<Route> {
        let mailbox = self.mailbox.as_ref()?;
        Some(Route::of(["mail", &mailbox.address, "inbox", &self.id]))
    }
    /// Whether this can be done with it. The samples show what usually can be.
    pub fn may(&self, act: Act) -> bool {
        match self.mailbox.as_deref() {
            None => act != Act::Read || self.unread,
            mailbox => acts(mailbox, &View::Inbox, self.unread).contains(&act),
        }
    }
    pub fn answerable(&self) -> bool {
        let mailbox = self.mailbox.as_ref();
        mailbox.is_none_or(|mailbox| mailbox.rights.send_as == Some(true))
    }
}

/// The inboxes as they were read.
#[derive(Default)]
pub struct Read {
    pub mails: Vec<(Mailbox, Listed)>,
    pub unread: i64,
}
/// Reads the inboxes of the person. One mailbox that does not answer does not hide the other.
pub fn read(api: &Api) -> Answer<Read> {
    let mailboxes = api
        .call::<MailboxList>(&MailboxListInput::default())?
        .mailboxes;
    let usable = |mailbox: &Mailbox| {
        mailbox.rights.read == Some(true) && mailbox.state.as_deref() != Some("reconnect")
    };
    let mailboxes: Vec<_> = mailboxes
        .into_iter()
        .filter(usable)
        .take(MAILBOXES)
        .collect();
    let (mut read, mut came, mut failed) = (Read::default(), mailboxes.is_empty(), None);
    for mailbox in mailboxes {
        let input = MessageSearchInput {
            mailbox: mailbox.address.clone(),
            folder: Some("inbox".into()),
            limit: Some(MAILS),
            position: Some(0),
            ..Default::default()
        };
        let mails = match api.call::<MessageSearch>(&input) {
            Ok(page) => page.messages,
            Err(error) => {
                failed.get_or_insert(error);
                continue;
            }
        };
        came = true;
        let counted = able(&mailbox, "counts").is_ok().then(|| {
            let input = FolderListInput {
                mailbox: mailbox.address.clone(),
            };
            let folders = api.call::<FolderList>(&input).ok()?.folders;
            let inbox = folders
                .into_iter()
                .find(|folder| folder.folder == "inbox")?;
            Some(inbox.unread)
        });
        let here = || mails.iter().filter(|mail| mail.unread).count() as i64;
        read.unread += counted.flatten().unwrap_or_else(here);
        read.mails
            .extend(mails.into_iter().map(|mail| (mailbox.clone(), mail)));
    }
    match failed {
        Some(error) if !came => Err(error),
        _ => Ok(read),
    }
}
/// The mails of the inboxes, the newest first.
pub fn letters(mails: Vec<(Mailbox, Listed)>, cx: &App) -> Vec<Rc<Letter>> {
    let mut known: Vec<Rc<Mailbox>> = vec![];
    let mut letters: Vec<_> = mails
        .into_iter()
        .map(|(mailbox, mail)| {
            let same = known.iter().find(|known| known.address == mailbox.address);
            let mailbox = same.cloned().unwrap_or_else(|| {
                let mailbox = Rc::new(mailbox);
                known.push(mailbox.clone());
                mailbox
            });
            Rc::new(Letter {
                sent: mail.message_id,
                key: format!("{} {}", mailbox.address, mail.id),
                id: mail.id,
                picture: None,
                subject: crate::list::subject(&mail.subject, cx),
                preview: mail.preview,
                at: mail.received_at,
                unread: mail.unread,
                mine: mail.to.contains(&mailbox.address),
                from: mail.from,
                mailbox: Some(mailbox),
            })
        })
        .collect();
    letters.sort_by_key(|letter| std::cmp::Reverse(letter.at));
    letters
}
/// The made-up mails of the dialogs, as the page has them.
pub fn samples(cx: &App) -> Vec<Rc<Letter>> {
    let now = cx.clock().now().timestamp().as_millisecond();
    let all = [
        ("offer", 12),
        ("expenses", 44),
        ("notes", 1500),
        ("checks", 1620),
        ("leave", 3100),
    ];
    let one = |(at, (id, minutes)): (usize, (&str, i64))| {
        let text = |part: &str| cx.text(&format!("mail.desk.sample.{id}{part}"));
        Rc::new(Letter {
            id: id.into(),
            key: id.into(),
            from: text("From").into(),
            picture: (id == "notes").then(|| "/avatars/fluent/107.webp".into()),
            subject: text(""),
            preview: text("Text").into(),
            at: now - minutes * 60_000,
            unread: at < 2,
            mine: true,
            ..Default::default()
        })
    };
    all.into_iter().enumerate().map(one).collect()
}

/// What was written in this mail, without the conversation quoted under it.
pub fn said(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    let quotes = |line: &&str| line.trim_start().starts_with('>');
    let mut end = lines.len();
    while end > 0 && (quotes(&lines[end - 1]) || lines[end - 1].trim().is_empty()) {
        end -= 1;
    }
    // The line that says whose words follow goes with them.
    let leads = |line: &str| line.trim_end().ends_with([':', '\u{ff1a}']);
    if end > 0 && lines[end..].iter().any(quotes) && leads(lines[end - 1]) {
        end -= 1;
    }
    let own = lines[..end].join("\n").trim().to_owned();
    if own.is_empty() {
        return text.trim().to_owned();
    }
    own
}
/// The paragraphs of a mail: apart at an empty line, and before a line that is long enough to be one.
pub fn paragraphs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut apart = true;
    for line in text.split('\n') {
        if line.is_empty() {
            apart = true;
            continue;
        }
        match out.last_mut() {
            Some(last) if !apart && line.chars().count() < 40 => {
                last.push('\n');
                last.push_str(line);
            }
            _ => out.push(line.to_owned()),
        }
        apart = false;
    }
    out
}

/// An answer that was begun before, by the person or their assistant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prepared {
    pub id: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    /// Its files, by the ids the draft keeps them under.
    pub files: Vec<String>,
}
impl Prepared {
    pub fn of(mail: &Message) -> Self {
        Self {
            id: mail.id.clone(),
            to: mail.to.clone(),
            cc: mail.cc.clone(),
            bcc: mail.bcc.clone().unwrap_or_default(),
            subject: mail.subject.clone(),
            text: mail.text.clone(),
            files: mail
                .attachments
                .iter()
                .map(|file| file.blob_id.clone())
                .collect(),
        }
    }
    /// The draft as it was kept again, with the words that were sent.
    pub fn kept(draft: Draft, text: String) -> Self {
        Self {
            id: draft.id,
            to: draft.to,
            cc: draft.cc,
            bcc: draft.bcc,
            subject: draft.subject,
            text,
            files: draft
                .attachments
                .into_iter()
                .map(|file| file.blob_id)
                .collect(),
        }
    }
    /// Everyone it goes to, where that is not only the sender above it.
    pub fn others(&self, from: &str) -> Option<String> {
        others(self.to.iter().chain(&self.cc).chain(&self.bcc), from)
    }
}

/// Where an answer goes: to where the sender asks for replies, and from one's own mail to whom it went.
pub fn answered(mail: &Message, mailbox: &str) -> Vec<String> {
    if mail.from == mailbox {
        return mail.to.clone();
    }
    let asked = mail.reply_to.as_ref().filter(|asked| !asked.is_empty());
    asked.cloned().unwrap_or_else(|| vec![mail.from.clone()])
}
/// Everyone an answer goes to, by name where that is not only the sender above it.
pub fn others<'a>(all: impl IntoIterator<Item = &'a String>, from: &str) -> Option<String> {
    let mut each: Vec<&str> = vec![];
    for one in all {
        if !each.contains(&one.as_str()) {
            each.push(one);
        }
    }
    let same = each.len() == 1 && each[0].to_lowercase() == from.to_lowercase();
    (!same).then(|| each.join(", "))
}
/// The subject of an answer.
pub fn re(subject: &str) -> String {
    let answers = subject
        .get(..3)
        .is_some_and(|start| start.eq_ignore_ascii_case("re:"));
    if answers {
        subject.to_owned()
    } else {
        format!("Re: {subject}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_quoted_is_not_said() {
        let mail = "Yes, that works.\r\n\r\nOn Monday Grace wrote:\r\n> Can we meet?\r\n> \r\n\r\n";
        assert_eq!(said(mail), "Yes, that works.");
        assert_eq!(said("The list:\n\none\ntwo\n"), "The list:\n\none\ntwo");
        assert_eq!(said("> Nothing but a quote"), "> Nothing but a quote");
        // Words under a quote are an answer to it, and stay with it.
        assert_eq!(said("> Can we meet?\nYes."), "> Can we meet?\nYes.");
        assert_eq!(said("These are the points:\n\n"), "These are the points:");
    }
    #[test]
    fn a_long_line_is_a_paragraph() {
        let long = "This line is long enough to stand for itself.";
        assert_eq!(
            paragraphs(&format!("Hello,\n{long}\nAda\n\n\nP.S.")),
            ["Hello,", &format!("{long}\nAda"), "P.S."]
        );
    }
    #[test]
    fn an_answer_goes_where_the_sender_asks() {
        let mail = |from: &str, reply_to: &[&str]| Message {
            from: from.into(),
            to: vec!["ada@example.com".into()],
            reply_to: Some(reply_to.iter().map(|one| (*one).to_owned()).collect()),
            ..Default::default()
        };
        let to = |from: &str, reply_to: &[&str]| answered(&mail(from, reply_to), "me@example.com");
        assert_eq!(to("grace@example.com", &[]), ["grace@example.com"]);
        assert_eq!(
            to("grace@example.com", &["team@example.com"]),
            ["team@example.com"]
        );
        assert_eq!(to("me@example.com", &[]), ["ada@example.com"]);
    }
    #[test]
    fn whoever_else_gets_it_is_named() {
        let to = |all: &[&str]| {
            let all: Vec<String> = all.iter().map(|one| (*one).to_owned()).collect();
            others(&all, "grace@example.com")
        };
        assert_eq!(to(&["Grace@example.com"]), None);
        assert_eq!(
            to(&["team@example.com"]).as_deref(),
            Some("team@example.com")
        );
        assert_eq!(
            to(&["grace@example.com", "team@example.com", "grace@example.com"]).as_deref(),
            Some("grace@example.com, team@example.com")
        );
        assert_eq!(re("Offer"), "Re: Offer");
        assert_eq!(re("RE: Offer"), "RE: Offer");
        assert_eq!(re("\u{56de}\u{590d}"), "Re: \u{56de}\u{590d}");
    }
}
