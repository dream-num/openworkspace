//! Asks the workspace for one kind of thing, and says what it answers in lines. It runs on a thread of its own.

mod lists;

use super::{
    filters::{Filters, Picked},
    known::Kept,
    line::{Face, Line, Reach, Someone, around, plain},
    rank::{self, EACH},
    scope::Scope,
};
use ows_api::{chat, contacts, drive, knowledge, mail, mail::message_search::Message as Mail};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Route, kind,
    passage::{FILE, Passage},
    when::Clock,
};
use std::collections::{HashMap, HashSet};

/// How many are read at once where one kind is looked through.
const PAGE: i64 = 30;

/// Where the next lines are.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Cursor(String),
    /// After so many.
    Place(i64),
    /// After the names, what stands inside: from the beginning, or from a mark on.
    Inside(Option<String>),
    /// After one of a moment, by its id.
    After(i64, String),
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    pub lines: Vec<Line>,
    pub next: Option<Next>,
    /// The text id of what is missing before anything can be found, such as a mailbox.
    pub lacks: Option<&'static str>,
}
impl Found {
    fn of(lines: Vec<Line>, next: Option<Next>) -> Self {
        Self {
            lines,
            next,
            lacks: None,
        }
    }
}

pub struct Asking {
    pub scope: Scope,
    pub words: String,
    pub filters: Filters,
    pub known: Kept,
    pub clock: Clock,
    /// The id of the person who searches.
    pub me: String,
    /// Whether a few are enough, because everything else is looked through as well.
    pub few: bool,
}

impl Asking {
    fn limit(&self) -> i64 {
        if self.few { EACH as i64 + 2 } else { PAGE }
    }
    fn words(&self) -> Option<String> {
        Some(self.words.clone()).filter(|words| !words.is_empty())
    }
    fn moments(&self) -> (Option<i64>, Option<i64>) {
        let today = self.clock.now().date();
        self.filters.span.moments(today, &self.clock.zone)
    }
    fn text(&self, id: &str) -> String {
        self.clock.language.text(id).to_string()
    }
}

pub fn ask(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    match asking.scope {
        Scope::People => people(api, asking),
        Scope::Messages => messages(api, asking, from),
        Scope::Files => files(api, asking, from),
        Scope::Mail => mails(api, asking, from),
        Scope::Contents => contents(api, asking, from),
        Scope::Events => lists::events(api, asking),
        Scope::Tasks => lists::tasks(api, asking),
        Scope::Approvals => lists::approvals(api, asking, from),
        Scope::Projects => lists::projects(api, asking),
        Scope::Sites => lists::sites(api, asking),
        Scope::Forms => lists::forms(api, asking),
        Scope::Flows => lists::flows(api, asking),
        Scope::Meetings => lists::meetings(api, asking),
        // The client knows the conversations, and everything is each kind by itself.
        Scope::Rooms | Scope::All => Ok(Found::default()),
    }
}

/// The person who has an address both as a member and as a contact stands there once, as the member. Whoever is called
/// so comes before whoever only does something with such a name.
fn people(api: &Api, asking: &Asking) -> Answer<Found> {
    let input = contacts::AddressbookSearchInput {
        query: Some(asking.words.clone()),
        kinds: Some(vec!["person".into()]),
        limit: Some(if asking.few { 20 } else { 50 }),
        ..Default::default()
    };
    let found = api.call::<contacts::AddressbookSearch>(&input)?.results;
    let mut lines = once(found);
    rank::arrange(&mut lines, &asking.words);
    Ok(Found::of(lines, None))
}
fn once(mut found: Vec<contacts::addressbook_search::Result>) -> Vec<Line> {
    found.sort_by_key(|one| one.source != "directory");
    let mut seen = HashSet::new();
    let new = found.into_iter().filter(|one| {
        let address = one.email.as_ref().map(|email| email.to_lowercase());
        // Both are remembered, whichever is known already.
        let address = address.is_none_or(|address| seen.insert(address));
        seen.insert(one.id.clone()) && address
    });
    new.map(|one| {
        let member = (one.source == "directory").then(|| one.id.clone());
        let place = one.department_path.as_deref().unwrap_or_default();
        let place = place.rsplit('/').next().unwrap_or_default().to_owned();
        let place = one
            .company
            .clone()
            .filter(|it| !it.is_empty())
            .unwrap_or(place);
        let does = one.title.clone().unwrap_or_default();
        let email = one.email.clone().unwrap_or_default();
        // A contact's own page goes by the contact, and a member's by the member.
        let route = match (&member, &one.contact_id) {
            (None, Some(contact)) => Route::of(["contacts", contact]),
            _ => Route::of(["contacts", "person", &one.id]),
        };
        let someone = Someone {
            id: one.id.clone(),
            name: one.name.clone(),
            picture: one.picture,
        };
        Line::at(
            format!("person {}", one.id),
            Face::Person(someone),
            one.name,
            route,
        )
        .lead([does.clone(), place, email.clone()])
        .also(one.reading)
        .about([does, email])
        .reach(Reach {
            member,
            email: one.email,
        })
    })
    .collect()
}

fn messages(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    let (after, before) = asking.moments();
    let filters = &asking.filters;
    let id = |picked: &Option<Picked>| picked.as_ref().map(|picked| picked.id.clone());
    let input = chat::MessageSearchInput {
        query: asking.words(),
        r#type: some(&filters.kind),
        conversation: id(&filters.room),
        sender: id(&filters.person),
        after,
        before,
        cursor: cursor(from),
        limit: Some(asking.limit()),
        ..Default::default()
    };
    let answer = api.call::<chat::MessageSearch>(&input)?;
    // The client may have been asked before it knew the conversations.
    let mut rooms: HashMap<_, _> = HashMap::new();
    if asking.known.rooms.is_empty() && !answer.results.is_empty() {
        let read = super::known::rooms(api, &asking.me, asking.clock.language)?;
        rooms.extend(read.into_iter().map(|room| (room.id, room.name)));
    }
    let lines = answer.results.into_iter().map(|message| {
        let room = asking.known.room(&message.conversation);
        let room = room.map(|room| room.name.clone());
        let room = room.or_else(|| rooms.get(&message.conversation).cloned());
        let route = match &message.thread {
            Some(thread) => Route::of(["chat", "c", &message.conversation, "t", thread]),
            None => Route::of(["chat", "c", &message.conversation]),
        };
        let route = Route {
            path: [route.path, vec!["m".into(), message.id.clone()]].concat(),
            ..route
        };
        let brought = message.files.iter().filter_map(|file| file.name.clone());
        let brought: Vec<_> = brought.collect();
        // A message may be nothing but what it brings.
        let title = match plain(&message.text) {
            text if text.is_empty() => brought.join(", "),
            _ => around(&message.text, &asking.words),
        };
        let someone = Someone {
            id: message.sender.id,
            name: message.sender.name.clone(),
            picture: message.sender.picture,
        };
        // In a conversation of two its name is the other's: it is said once.
        let place = room.filter(|room| *room != message.sender.name);
        Line::at(
            format!("message {}", message.id),
            Face::Person(someone),
            title,
            route,
        )
        .lead([message.sender.name, place.unwrap_or_default()])
        .when(asking.clock.short(message.sent_at))
    });
    Ok(Found::of(lines.collect(), answer.cursor.map(Next::Cursor)))
}

/// Files by their names, and then by what they say inside.
fn files(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    let filters = &asking.filters;
    if let Some(Next::Inside(mark)) = from {
        return inside(api, asking, mark);
    }
    let day = |day: Option<jiff::civil::Date>| day.map(|day| day.to_string());
    let (after, before) = filters.span.days(asking.clock.now().date());
    let words = asking.words();
    let zone = asking.clock.zone.iana_name().unwrap_or("UTC").to_owned();
    let input = drive::FileSearchInput {
        // Without words the workspace is asked for what changed last.
        sort: words.is_none().then(|| "modifiedAt".into()),
        order: words.is_none().then(|| "desc".into()),
        query: words.clone(),
        r#type: some(&filters.kind),
        owner: filters.person.as_ref().map(|person| person.id.clone()),
        modified_after: day(after),
        modified_before: day(before),
        time_zone: Some(zone),
        limit: Some(asking.limit()),
        cursor: cursor(from),
        ..Default::default()
    };
    let answer = api.call::<drive::FileSearch>(&input)?;
    let lines = answer.files.into_iter().map(|file| {
        let when = asking.clock.short(file.modified_at as i64);
        if let Some(doc) = asking.known.files.get(&file.id) {
            return doc.line(&asking.known).when(when);
        }
        let place = match file.kind.as_str() {
            "folder" | "project" => "folder",
            _ => "file",
        };
        let mark = kind::of(&file.kind, &file.name).to_owned();
        // Of one that was made a moment ago nothing more is known here than what it is.
        let like = if place == "folder" {
            place
        } else {
            kind::like(&mark)
        };
        let mut types = Scope::Files.kinds().iter();
        let named = types.find(|(kind, _)| *kind == like);
        let what = asking.text(named.map_or(Scope::Files.name(), |(_, name)| name));
        Line::at(
            format!("file {}", file.id),
            Face::File(mark),
            file.name.clone(),
            Route::of([place, &file.id]),
        )
        .lead([what])
        .when(when)
    });
    let mut found = Found::of(lines.collect(), answer.next_cursor.map(Next::Cursor));
    rank::arrange(&mut found.lines, &asking.words);
    let ends = found.next.is_none();
    if !filters.only && words.is_some() && ends {
        if asking.few && found.lines.len() >= EACH {
            return Ok(found);
        }
        // Where nothing is looked for inside of files, their names are found all the same.
        if let Ok(more) = inside(api, asking, None) {
            merge(&mut found.lines, more.lines);
            found.next = more.next;
        }
    }
    Ok(found)
}
/// The files that say the words, with where they do. The workspace narrows this search by days alone: what the client
/// knows of each file does the rest.
fn inside(api: &Api, asking: &Asking, mark: Option<String>) -> Answer<Found> {
    let (passages, next) = passages(api, asking, Some(FILE), mark)?;
    let mut lines = vec![];
    for passage in passages {
        let filters = &asking.filters;
        let Some(doc) = asking.known.files.get(&passage.resource.id) else {
            // Before the files are known nothing can be said of them, and with a filter that must be said.
            if asking.known.files.is_empty() && filters.kind.is_empty() && filters.person.is_none()
            {
                merge(&mut lines, content(passage, asking).into_iter().collect());
            }
            continue;
        };
        let is_of = |person: &Picked| doc.owner.id == person.id;
        if (!filters.kind.is_empty() && doc.type_of() != filters.kind)
            || filters.person.as_ref().is_some_and(|person| !is_of(person))
        {
            continue;
        }
        let mut line = doc
            .line(&asking.known)
            .when(asking.clock.short(doc.modified_at as i64));
        // Its name is no news of what is inside.
        if passage.text.trim() != doc.name {
            line = line.snippet(around(&passage.text, &asking.words));
            if let Some(route) = passage.route() {
                line.act = super::line::Act::Go(route);
            }
        }
        merge(&mut lines, vec![line]);
    }
    Ok(Found::of(lines, next.map(|mark| Next::Inside(Some(mark)))))
}

/// What stands inside of anything, with what it is in.
fn contents(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    let kind = some(&asking.filters.kind);
    let (passages, next) = passages(api, asking, kind.as_deref(), cursor(from))?;
    let found = passages.into_iter();
    let found = found.filter_map(|passage| content(passage, asking));
    let mut lines = vec![];
    merge(&mut lines, found.collect());
    Ok(Found::of(lines, next.map(Next::Cursor)))
}
fn content(passage: Passage, asking: &Asking) -> Option<Line> {
    let route = passage.route()?;
    let doc = asking.known.files.get(&passage.resource.id);
    let text = passage.text.trim();
    let first = plain(text.lines().next().unwrap_or_default());
    let (title, rest) = match doc {
        Some(doc) => (doc.name.clone(), text),
        None => (first, text.split_once('\n').map_or("", |(_, rest)| rest)),
    };
    let face = match doc {
        Some(doc) => Face::File(kind::of(&doc.kind, &doc.name).to_owned()),
        None => Face::App(app_of(passage.module())),
    };
    let source = asking.text(source_of(&passage));
    let place = doc.map(|doc| asking.known.holds(doc)).unwrap_or_default();
    let snippet = match rest == title {
        true => String::new(),
        false => around(rest, &asking.words),
    };
    // What a thing says in several places is one line, which opens the first of them.
    let key = format!("inside {} {}", passage.resource.kind, passage.resource.id);
    let line = Line::at(key, face, title, route);
    let line = line.lead([source, place]).snippet(snippet);
    Some(match passage.updated_at {
        0 => line,
        at => line.when(asking.clock.short(at)),
    })
}
fn passages(
    api: &Api,
    asking: &Asking,
    kind: Option<&str>,
    cursor: Option<String>,
) -> Answer<(Vec<Passage>, Option<String>)> {
    let (from, to) = asking.moments();
    let person = asking.filters.person.as_ref();
    // Of files the person is the owner, which this search does not know.
    let person = person.filter(|_| asking.scope == Scope::Contents);
    let input = knowledge::SearchInput {
        query: asking.words.clone(),
        r#type: kind.map(Into::into),
        ranking: Some("keyword".into()),
        person: person.map(|person| person.id.clone()),
        from,
        to,
        limit: Some(asking.limit()),
        cursor,
        ..Default::default()
    };
    let input = serde_json::to_value(input).unwrap_or_default();
    let answer = api.call_value(<knowledge::Search as ows_api::Capability>::ID, &input)?;
    let passages = serde_json::from_value(answer["passages"].clone()).unwrap_or_default();
    let next = answer["nextCursor"].as_str().map(str::to_owned);
    Ok((passages, next))
}
/// The app a passage is of, for its mark.
pub fn app_of(module: &str) -> &'static str {
    match module {
        "automation" => "flows",
        "calendar" => "calendar",
        "chat" => "chat",
        "contacts" => "contacts",
        "mail" => "mail",
        "minutes" | "transcription" => "meet",
        "projects" => "projects",
        "sites" => "sites",
        "todos" => "tasks",
        _ => "drive",
    }
}
fn source_of(passage: &Passage) -> &'static str {
    source(&passage.resource.kind)
}
/// What a source of contents is called: the names the page's search has for them.
pub fn source(kind: &str) -> &'static str {
    match kind.split('.').next().unwrap_or_default() {
        _ if kind == "projects.policy" => "ui.source.policies",
        "automation" => "ui.source.automation",
        "calendar" => "ui.source.calendar",
        "chat" => "ui.source.chat",
        "contacts" => "ui.source.contacts",
        "mail" => "ui.source.mail",
        "minutes" => "ui.source.minutes",
        "projects" => "ui.source.projects",
        "sites" => "ui.source.sites",
        "todos" => "ui.source.todos",
        "transcription" => "ui.source.transcription",
        _ => "ui.source.drive",
    }
}

fn mails(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    let all = api
        .call::<mail::MailboxList>(&Default::default())?
        .mailboxes;
    let mut readable = all.into_iter().filter(|it| it.rights.read != Some(false));
    let Some(first) = readable.next() else {
        return Ok(Found {
            lacks: Some("shell.find.mail.none"),
            ..Default::default()
        });
    };
    let (after, before) = asking.moments();
    let person = asking.filters.person.as_ref();
    let person = person.map(|one| one.email.clone().unwrap_or_else(|| one.name.clone()));
    let place = match from {
        Some(Next::Place(place)) => place,
        _ => 0,
    };
    let (mut found, mut more, mut problem) = (vec![], false, None);
    for mailbox in std::iter::once(first).chain(readable) {
        let input = mail::MessageSearchInput {
            mailbox: mailbox.address.clone(),
            text: asking.words(),
            from: person.clone(),
            after,
            before,
            has_attachment: asking.filters.only.then_some(true),
            limit: Some(PAGE),
            position: Some(place),
            ..Default::default()
        };
        match api.call::<mail::MessageSearch>(&input) {
            Ok(answer) => {
                more |= answer.total > place + PAGE;
                found.extend(
                    answer
                        .messages
                        .into_iter()
                        .map(|one| (mailbox.address.clone(), one)),
                );
            }
            Err(error) => problem = Some(error),
        }
    }
    // One mailbox that does not answer leaves the others, and is told of where there is nothing else to tell.
    if let Some(problem) = problem.filter(|_| found.is_empty()) {
        return Err(problem);
    }
    // A mail and its answers are one line, as the newest of them, which opens them all.
    found.sort_by_key(|(_, message)| -message.received_at);
    let mut seen = HashSet::new();
    found.retain(|(mailbox, message)| seen.insert(mail_key(mailbox, message)));
    let lines = found.into_iter().map(|(mailbox, message)| {
        let from = written_by(&message.from);
        let subject = match plain(&message.subject) {
            subject if subject.is_empty() => asking.text("shell.find.mail.noSubject"),
            subject => subject,
        };
        let key = mail_key(&mailbox, &message);
        let route = Route::of(["mail", "m", &message.id]).with("mailbox", mailbox);
        Line::at(key, Face::Name(from.clone()), subject, route)
            .lead([from])
            .snippet(around(&message.preview, &asking.words))
            .when(asking.clock.short(message.received_at))
    });
    let next = more.then(|| Next::Place(place + PAGE));
    Ok(Found::of(lines.collect(), next))
}
fn mail_key(mailbox: &str, message: &Mail) -> String {
    let thread = message.thread_id.as_ref().unwrap_or(&message.id);
    format!("mail {mailbox} {thread}")
}
/// Who wrote a mail: the name before the address, or the address where there is none.
fn written_by(from: &str) -> String {
    let (name, address) = from.rsplit_once('<').unwrap_or(("", from));
    let name = name.trim().trim_matches('"');
    if name.is_empty() {
        address.trim_end_matches('>').trim().to_owned()
    } else {
        name.to_owned()
    }
}

/// Adds what is not there yet. A file found by its name and by what it says is one line, with what it says.
pub fn merge(lines: &mut Vec<Line>, more: Vec<Line>) {
    for line in more {
        match lines.iter_mut().find(|known| known.key == line.key) {
            Some(known) if known.snippet.is_empty() => {
                known.snippet = line.snippet;
                known.act = line.act;
            }
            Some(_) => {}
            None => lines.push(line),
        }
    }
}

fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}
fn cursor(next: Option<Next>) -> Option<String> {
    match next {
        Some(Next::Cursor(mark)) => Some(mark),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contacts::addressbook_search::Result as Person;

    #[test]
    fn a_member_who_is_a_contact_too_is_one_line() {
        let one = |source: &str, id: &str, email: Option<&str>| Person {
            source: source.into(),
            id: id.into(),
            name: id.to_uppercase(),
            email: email.map(Into::into),
            ..Default::default()
        };
        let lines = once(vec![
            one("other", "seen", Some("Grace@example.com")),
            one("directory", "grace", Some("grace@example.com")),
            one("contact", "ann", None),
            one("contact", "bob", None),
        ]);
        let keys: Vec<_> = lines.iter().map(|line| line.key.as_str()).collect();
        assert_eq!(keys, ["person grace", "person ann", "person bob"]);
        // Only a member is in Chat and in Meet.
        let member = |at: usize| lines[at].reach.clone().unwrap().member;
        assert_eq!((member(0).as_deref(), member(1)), (Some("grace"), None));
    }

    #[test]
    fn a_file_found_twice_is_one_line_with_what_it_says() {
        let file = |snippet: &str, place: &str| {
            Line::at("file a", Face::Star, "A", Route::of([place])).snippet(snippet.to_owned())
        };
        let mut lines = vec![file("", "name")];
        merge(
            &mut lines,
            vec![file("says it", "place"), file("again", "other")],
        );
        assert_eq!(lines, [file("says it", "place")]);
    }

    #[test]
    fn a_mail_and_its_answers_are_one_line() {
        let mail = |id: &str, thread: Option<&str>| Mail {
            id: id.into(),
            thread_id: thread.map(Into::into),
            ..Default::default()
        };
        let first = mail_key("ada@example.com", &mail("one", Some("rollout")));
        let answer = mail_key("ada@example.com", &mail("two", Some("rollout")));
        assert_eq!(first, answer);
        assert_ne!(
            first,
            mail_key("help@example.com", &mail("two", Some("rollout")))
        );
        assert_ne!(first, mail_key("ada@example.com", &mail("three", None)));
    }

    #[test]
    fn a_mail_says_who_wrote_it() {
        assert_eq!(written_by("\"Ada L\" <ada@example.com>"), "Ada L");
        assert_eq!(written_by("<ada@example.com>"), "ada@example.com");
        assert_eq!(written_by("ada@example.com"), "ada@example.com");
    }
}
