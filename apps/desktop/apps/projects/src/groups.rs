//! A group for the people of a project, with a chat and an address of its own if they are wanted. What was made is
//! kept when a later step fails, for it is there and can be mended. The page's side is `project-groups.ts`.

use ows_api::{
    Value,
    projects::{ProgressChange, ProgressChangeInput, project_get::Project},
};
use ows_client::{Api, CallError};
use serde_json::json;

use crate::{
    goal::{ShareGrant, bound},
    sources::{GROUP, Kind, PROJECT},
};

#[derive(Clone, Debug)]
pub struct Options {
    pub name: String,
    pub chat: bool,
    pub mail: bool,
    pub address: String,
    pub every: &'static str,
    pub notify: bool,
    /// What the first message in the group says.
    pub welcome: String,
}

/// What went wrong, in what a person can do about it.
pub enum Failure {
    /// Someone else's group has the name or the address.
    Taken,
    Refused(CallError),
    /// The group is there, and one of the steps after it is not done: the id of the text that says which.
    After(&'static str),
}

pub fn browse(api: &Api) -> Result<Vec<Value>, CallError> {
    let answer = api.call_value("organization.group.browse", &json!({ "filter": "all" }))?;
    Ok(answer.as_array().cloned().unwrap_or_default())
}
fn even(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
/// The part of an address out of a name: letters and digits, with a dash between words.
fn slug(name: &str) -> String {
    let plain = name
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                ' '
            }
        })
        .collect::<String>();
    let words = plain.split_whitespace().collect::<Vec<_>>().join("-");
    let short = words.chars().take(48).collect::<String>();
    let short = short.trim_matches('-');
    if short.is_empty() { "project" } else { short }.to_owned()
}
/// Something no other name has, out of the clock.
pub fn fresh() -> String {
    let now = std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default();
    format!("{:x}", now.as_nanos())
}

/// Whether a group has this name or this address already, among those the person sees.
pub fn is_taken<'a>(
    mut all: impl Iterator<Item = (&'a str, Option<&'a str>)>,
    name: &str,
    address: &str,
) -> bool {
    let (name, address) = (even(name), even(address));
    all.any(|(one, email)| {
        let is_same = !address.is_empty() && email.is_some_and(|email| even(email) == address);
        is_same || (!name.is_empty() && even(one) == name)
    })
}
/// Makes the group out of those who take part in the project.
pub fn create(api: &Api, goal: &Project, options: &Options) -> Result<(), Failure> {
    let members = goal.participants.iter();
    let members = members.map(|person| person.user_id.clone()).collect();
    create_of(api, goal, options, members)
}
/// The same for these people. Those of a group take part through it, and are not named in the project besides.
pub fn create_of(
    api: &Api,
    goal: &Project,
    options: &Options,
    members: Vec<String>,
) -> Result<(), Failure> {
    let name = options.name.trim();
    let address = options.address.trim();
    let all = browse(api).map_err(Failure::Refused)?;
    let all = all.iter().map(|group| {
        let name = group["name"].as_str().unwrap_or_default();
        (name, group["email"].as_str())
    });
    if is_taken(all, name, if options.mail { address } else { "" }) {
        return Err(Failure::Taken);
    }
    let members = members
        .iter()
        .map(|id| json!({ "id": id, "role": "member" }))
        .collect::<Vec<_>>();
    let mut input = json!({
        "name": name,
        "initialMembers": members,
        "subscription": if options.mail { options.every } else { "each" },
        "settings": {
            "joinPolicy": "invited_only", "discoverable": false, "postPolicy": "members",
            "archiveVisibility": "members", "distributionEnabled": options.mail,
        },
    });
    if options.mail && !address.is_empty() {
        input["email"] = address.into();
    } else if options.mail {
        let end = fresh();
        input["slug"] = format!("{}-{}", slug(name), &end[end.len().saturating_sub(8)..]).into();
    }
    let group = api
        .call_value("organization.group.create", &input)
        .map_err(Failure::Refused)?;
    let id = group["id"].as_str().unwrap_or_default().to_owned();
    let link = |resource: (&str, &str), id: &str| {
        let input = bound(&goal.id, &goal.workspace_id, resource, id);
        api.call_value(&format!("{PROJECT}.bind"), &input)
    };
    // Those of the group may work on what is planned, and be given tasks.
    let let_in = || {
        link((GROUP, "chat_space"), &id)?;
        let input = json!({
            "projectId": goal.id, "subject": { "kind": "group", "id": id }, "role": "editor",
        });
        api.call::<ShareGrant>(&input)
    };
    let_in().map_err(|_| Failure::After("projects.team.linkFailed"))?;
    let mut chat = None;
    if options.chat {
        let space = || -> Option<String> {
            let short = name.chars().take(128).collect::<String>();
            let mut plan = json!({
                "groupId": id, "name": short, "mode": "incremental", "add": true, "remove": true,
            });
            let preview = api.call_value("chat.spacegroup.preview", &plan).ok()?;
            // A new group takes nobody out. Whatever would is not what was asked for.
            if preview["removing"]
                .as_array()
                .is_some_and(|people| !people.is_empty())
            {
                return None;
            }
            plan["token"] = preview["token"].clone();
            let room = api.call_value("chat.spacegroup.apply", &plan).ok()?;
            let room = room["conversation"].as_str()?;
            link(Kind::Conversation.resource(), room).ok()?;
            Some(room.to_owned())
        };
        chat = Some(space().ok_or(Failure::After("projects.team.chatFailed"))?);
    }
    // The project's progress is worked on by this group and talked about in its chat.
    let input = ProgressChangeInput {
        project_id: goal.id.clone(),
        version: goal.progress.as_ref().map_or(0, |one| one.version),
        action: "team".into(),
        team_id: Some(id.clone()),
        room_id: chat,
        ..Default::default()
    };
    api.call::<ProgressChange>(&input)
        .map_err(Failure::Refused)?;
    if options.mail && options.notify {
        let input = json!({
            "groupId": id, "subject": name, "distribute": true, "body": options.welcome,
        });
        api.call_value("organization.group.topic.create", &input)
            .map_err(|_| Failure::After("projects.team.notificationFailed"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_made_of_letters() {
        assert_eq!(slug("Globex renewal \u{b7} Demo"), "globex-renewal-demo");
        assert_eq!(slug("\u{7eed}\u{7ea6}"), "project");
        assert_eq!(even("  Globex   Team "), "globex team");
    }

    #[test]
    fn a_name_or_an_address_is_there_once() {
        let all = || [("Globex team", Some("globex@example.com")), ("Other", None)].into_iter();
        assert!(is_taken(all(), "globex  TEAM", ""));
        assert!(is_taken(all(), "New", " Globex@example.com"));
        assert!(!is_taken(all(), "New", "new@example.com"));
        assert!(!is_taken(all(), "", ""));
    }
}
