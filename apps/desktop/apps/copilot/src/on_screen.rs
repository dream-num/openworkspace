//! What the person had open before they came to Copilot, which a question can be about: a file, a project, a
//! conversation. It is offered by its name, and goes with a question only once the person takes it. The question then
//! says where the content is; Copilot reads it with the person's own rights.

use gpui::{App, SharedString};
use ows_api::{
    chat::{ConversationGet, ConversationGetInput},
    copilot::{
        ContextResolve, ContextResolveInput,
        run_start::{ContentRef, Context, Resource},
    },
    mail::{MailboxList, MailboxListInput},
};
use ows_client::{Api, api::Answer};
use ows_ui::{Route, Words, beside::Surface};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct OnScreen {
    /// The name it has, or the text id of what it is where it has none.
    pub name: Result<String, &'static str>,
    /// The text that says which part of it is meant, where it is a part.
    pub part: Option<&'static str>,
    /// What kind of file it is, and whether the person may change it. In a conversation it is whether they may answer.
    pub kind: Option<String>,
    pub edits: bool,
    /// Whether it is a file whose content no model may see.
    pub protected: bool,
    pub context: Context,
}
impl OnScreen {
    /// What it is called over the field and beside a question.
    pub fn title(&self, cx: &App) -> SharedString {
        let name = match &self.name {
            Ok(name) => name.into(),
            Err(word) => cx.text(word),
        };
        match self.part {
            Some(part) => cx.text_with(part, &[("name", (&*name).into())]),
            None => name,
        }
    }
    /// Whether both are the same place. Every conversation of Chat has the same surface.
    pub fn is_same(&self, other: &Self) -> bool {
        let of = |one: &Self| {
            let read = one.context.content_refs.as_ref()?.first()?;
            Some((read.capability.clone(), read.input.clone()))
        };
        of(self) == of(other)
    }
    /// The conversation it is, and the thread in it.
    pub fn conversation(&self) -> Option<(&str, Option<&str>)> {
        let read = self.context.content_refs.as_ref()?.first()?;
        let of = |name: &str| read.input[name].as_str();
        (self.context.provider_id == "chat.conversation")
            .then_some((of("conversation")?, of("thread")))
    }
}

#[derive(Deserialize)]
struct Opened {
    name: String,
    kind: String,
    #[serde(rename = "mediaType")]
    media_type: Option<String>,
    #[serde(default)]
    protected: bool,
}

/// How a place is described: its module, which part of it, and what is read there.
struct Place {
    module: &'static str,
    provider: String,
    surface: String,
    resource: (&'static str, String),
    read: (&'static str, Value),
    word: &'static str,
}

/// The file that is open or looked at at an address.
pub fn file_of(route: &Route) -> Option<&str> {
    match &route.path[..] {
        [first, id] if first == "file" => Some(id),
        [first, second, id] if first == "drive" && second == "preview" => Some(id),
        _ => None,
    }
}

fn file(id: &str, opened: &Opened) -> Place {
    let pdf = opened.media_type.as_deref() == Some("application/pdf");
    let read = match opened.kind.as_str() {
        "doc" | "smartdoc" => "office.doc.read",
        "sheet" => "office.sheet.read",
        "slide" => "office.slide.read",
        "board" => "office.board.read",
        "base" => "office.base.read",
        _ if pdf => "drive.pdf.read",
        _ => "drive.file.read",
    };
    let (module, _) = read.split_once('.').unwrap_or((read, ""));
    let (provider, surface) = match module {
        "office" => (format!("office.{}", opened.kind), opened.kind.clone()),
        _ if pdf => ("drive.pdf".to_owned(), "drive:pdf".to_owned()),
        _ => ("drive.file".to_owned(), "drive:file".to_owned()),
    };
    Place {
        module,
        provider,
        surface: format!("{surface}:{id}"),
        resource: ("drive.file", id.to_owned()),
        read: (read, json!({ "id": id })),
        word: "copilot.context.resource",
    }
}

/// What a question can be about at an address, apart from files. A place that only lists things is none.
fn place(route: &Route) -> Option<Place> {
    let parts: Vec<_> = route.path.iter().map(String::as_str).collect();
    let place = match parts[..] {
        ["projects", "p", id] => Place {
            module: "projects",
            provider: "projects.project".into(),
            surface: route.to_string(),
            resource: ("projects.project", id.to_owned()),
            read: ("projects.project.get", json!({ "projectId": id })),
            word: "copilot.context.project",
        },
        ["mail", mailbox, _, message] => Place {
            module: "mail",
            provider: "mail.thread".into(),
            surface: "mail:conversation".into(),
            resource: ("mail.mailbox", mailbox.to_owned()),
            read: (
                "mail.thread.get",
                json!({ "mailbox": mailbox, "message": message }),
            ),
            word: "copilot.context.mail",
        },
        ["chat", "c", room, "t", thread, ..] => chat(
            "chat:thread",
            room,
            json!({ "conversation": room, "thread": thread, "forAssistant": true }),
        ),
        ["chat", "c", room, ..] => chat(
            "chat:conversation",
            room,
            json!({ "conversation": room, "forAssistant": true }),
        ),
        _ => return None,
    };
    Some(place)
}
/// What is unread of a conversation in Chat's list of all of them.
const UNREAD: &str = "chat:home";
fn chat(surface: &str, room: &str, read: Value) -> Place {
    let provider = match surface {
        UNREAD => "chat.unread",
        _ => "chat.conversation",
    };
    Place {
        module: "chat",
        provider: provider.into(),
        surface: surface.into(),
        resource: ("chat.conversation", room.to_owned()),
        read: ("chat.message.list", read),
        word: "copilot.context.chat",
    }
}
/// The conversation whose unread messages an address of the assistant asks about.
pub fn unread_of(route: &Route) -> Option<&str> {
    route
        .get("unread")
        .filter(|_| route.part(0) == Some("copilot"))
}

/// Whether a question can be about what is at an address, as far as the address says.
pub fn about(route: &Route) -> bool {
    file_of(route).is_some() || unread_of(route).is_some() || place(route).is_some()
}

/// Where a question comes from that is about nothing on the screen: the app that is open, and what it says of its
/// place. The workspace then looks there first, and a question about "my inbox" means the one that is open.
pub fn general(at: &Route, app: &str, said: Option<Surface>, workspace: &str) -> Context {
    let (surface, view_state) = match said {
        Some(said) => (said.id.to_owned(), said.shows),
        // An address of Mail names a mailbox, which is for Mail to tell.
        None if app == "mail" => (app.to_owned(), None),
        None => (at.to_string(), None),
    };
    // Two apps have another name on the server.
    let module = match app {
        "flows" => "automation",
        "tasks" => "todos",
        app => app,
    };
    let captured = jiff::Timestamp::now().as_millisecond();
    Context {
        schema_version: 1.,
        context_id: format!("desktop-{captured}"),
        workspace_id: workspace.to_owned(),
        module_id: module.to_owned(),
        surface_id: surface,
        provider_id: "workspace.general".into(),
        captured_at: captured as f64,
        view_state,
        ..Default::default()
    }
}

/// Whether the person may answer in a mailbox: they may write there, and it keeps drafts.
fn answers(api: &Api, mailbox: &str) -> Answer<bool> {
    let all = api.call::<MailboxList>(&MailboxListInput {})?;
    let one = all.mailboxes.into_iter().find(|one| one.address == mailbox);
    Ok(one.is_some_and(|one| {
        let drafts = |ability: &ows_api::mail::mailbox_list::Ability| {
            ability.ability == "drafts" && ability.available
        };
        one.rights.send_as == Some(true) && one.abilities.iter().flatten().any(drafts)
    }))
}

/// Asks the workspace what is at an address, and whether the person, who is `me`, may read it.
pub fn read(api: &Api, route: &Route, workspace: &str, me: &str) -> Answer<Option<OnScreen>> {
    let (mut named, mut kind, mut protected) = (None, None, false);
    let place = match (file_of(route), unread_of(route)) {
        (Some(id), _) => {
            let opened = api.get::<Opened>(&format!("/workspace-api/files/{id}"))?;
            let place = file(id, &opened);
            // What was only kept, as a PDF, is a file to the workspace. The page calls it by what it is.
            kind = Some(match place.provider.as_str() {
                "drive.pdf" => "pdf".to_owned(),
                _ => opened.kind,
            });
            named = Some(opened.name);
            protected = opened.protected;
            place
        }
        (_, Some(room)) => {
            let read = json!({ "conversation": room, "unreadOnly": true, "forAssistant": true });
            chat(UNREAD, room, read)
        }
        _ => match place(route) {
            Some(place) => place,
            None => return Ok(None),
        },
    };
    let (resource, id) = &place.resource;
    let answers = match *resource {
        "chat.conversation" => {
            let input = ConversationGetInput {
                conversation: id.clone(),
                ..Default::default()
            };
            let room = api.call::<ConversationGet>(&input)?;
            // What is said there is for the people in it alone.
            if room.encrypted == Some(true) || room.kind == "ephemeral" {
                return Ok(None);
            }
            let others = room.people.iter().filter(|one| one.id != me);
            let others: Vec<_> = others.map(|one| one.name.as_str()).collect();
            let names = [room.name, others.join(", ")];
            named = names.into_iter().find(|name| !name.is_empty());
            Some(room.may.get("post").is_some_and(|post| post.allowed))
        }
        "mail.mailbox" => Some(answers(api, id)?),
        _ => None,
    };
    let part = match place.surface.as_str() {
        "chat:thread" => Some("copilot.context.thread"),
        UNREAD => Some("copilot.context.unread"),
        _ => None,
    };
    let now = jiff::Timestamp::now().as_millisecond();
    let resource = Resource {
        workspace: workspace.to_owned(),
        r#type: place.resource.0.into(),
        id: place.resource.1,
        source: None,
    };
    let context = Context {
        schema_version: 1.,
        context_id: format!("desktop-{now}"),
        workspace_id: workspace.to_owned(),
        module_id: place.module.into(),
        surface_id: place.surface,
        resources: vec![resource.clone()],
        captured_at: now as f64,
        content_refs: Some(vec![ContentRef {
            resource,
            capability: place.read.0.into(),
            input: place.read.1,
            description: "what the person has open".into(),
        }]),
        provider_id: place.provider,
        ..Default::default()
    };
    let input = ContextResolveInput {
        context: context.clone(),
    };
    let resolved = api.call::<ContextResolve>(&input)?;
    let Some(main) = resolved.resources.into_iter().next() else {
        return Ok(None);
    };
    Ok(Some(OnScreen {
        name: named.or(main.name).ok_or(place.word),
        part,
        kind,
        edits: answers.unwrap_or(main.may.edit == Some(true)),
        protected,
        context,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_about_nothing_on_the_screen_says_which_app_is_open() {
        let at = |address: &str| Route::parse(address, "").unwrap();
        let groups = general(&at("#/groups"), "groups", None, "w");
        assert_eq!(groups.provider_id, "workspace.general");
        assert_eq!(
            (&*groups.module_id, &*groups.surface_id),
            ("groups", "#/groups")
        );
        assert!(groups.resources.is_empty());
        assert_eq!(
            general(&at("#/tasks"), "tasks", None, "w").module_id,
            "todos"
        );
        // The mailbox is told where Mail tells it, and not by its address.
        let mail = at("#/mail/ada@example.com/inbox");
        assert_eq!(general(&mail, "mail", None, "w").surface_id, "mail");
        let inbox = Surface {
            id: "mail:inbox",
            shows: Some(json!({ "mailbox": "ada@example.com" })),
        };
        let told = general(&mail, "mail", Some(inbox), "w");
        assert_eq!(told.surface_id, "mail:inbox");
        assert_eq!(told.view_state.unwrap()["mailbox"], "ada@example.com");
    }

    #[test]
    fn a_question_can_be_about_a_thing_and_not_about_a_list() {
        let at = |address: &str| about(&Route::parse(address, "").unwrap());
        assert!(at("#/file/a"));
        assert!(at("#/drive/preview/a"));
        assert!(at("#/projects/p/a?section=progress"));
        assert!(at("#/chat/c/room"));
        assert!(at("#/chat/c/room/t/thread"));
        assert_eq!(
            place(&Route::of(["chat", "c", "room"])).unwrap().resource.1,
            "room"
        );
        // A thread is read as a thread, and not as the conversation around it.
        let thread = place(&Route::of(["chat", "c", "room", "t", "root"])).unwrap();
        assert_eq!(thread.surface, "chat:thread");
        assert_eq!(thread.read.1["thread"], "root");
        let of = |address: &str| {
            let route = Route::parse(address, "").unwrap();
            unread_of(&route).map(str::to_owned)
        };
        assert_eq!(of("#/copilot?unread=room"), Some("room".into()));
        assert_eq!(of("#/chat?unread=room"), None);
        assert!(at("#/mail/ada@example.com/inbox/m"));
        for list in [
            "#/drive",
            "#/chat/mentions",
            "#/chat/apps/a",
            "#/projects",
            "#/mail/a/inbox",
        ] {
            assert!(!at(list), "{list}");
        }
    }

    #[test]
    fn a_file_is_read_by_what_it_is() {
        let of = |kind: &str, media: Option<&str>| {
            let opened = Opened {
                name: "A".into(),
                kind: kind.into(),
                media_type: media.map(str::to_owned),
                protected: false,
            };
            let place = file("x", &opened);
            (place.provider, place.surface, place.read.0)
        };
        let sheet = ("office.sheet".into(), "sheet:x".into(), "office.sheet.read");
        assert_eq!(of("sheet", None), sheet);
        let pdf = ("drive.pdf".into(), "drive:pdf:x".into(), "drive.pdf.read");
        assert_eq!(of("file", Some("application/pdf")), pdf);
        assert_eq!(of("file", None).2, "drive.file.read");
    }
}
