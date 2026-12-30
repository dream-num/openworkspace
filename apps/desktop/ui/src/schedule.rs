//! The project a person's meeting of now is about, which is meant where they have several and said nothing: over an
//! editor and where something is added to a project (`modules/projects/client/project-context.ts`).

use jiff::Timestamp;
use ows_api::{
    calendar::{EventGet, EventGetInput, EventList, EventListInput, event_list::Occurrence},
    projects::{
        IdentityMe, IdentityMeInput, IdentityMeOutput,
        identity_me::{ActiveGoal, BindingTarget},
    },
};
use ows_client::{Api, api::Answer};
use std::collections::BTreeSet;

/// What a project calls these.
const EVENT: &str = "calendar.event";
const CALENDAR: &str = "calendar.calendar";

/// Who the projects were asked for. Another person's meetings say nothing about them.
#[derive(Clone, PartialEq, Eq)]
pub struct Who {
    workspace: String,
    person: String,
}
impl Who {
    pub fn of(me: &IdentityMeOutput) -> Self {
        Self {
            workspace: me.workspace_id.clone(),
            person: me.user_id.clone(),
        }
    }
}

/// What a project may be linked with, to ask which are.
pub fn target(kind: &str, id: &str) -> BindingTarget {
    BindingTarget {
        r#type: kind.into(),
        id: id.into(),
    }
}
pub fn holds(project: &ActiveGoal, kind: &str, id: &str) -> bool {
    let mut all = project.bound_resources.iter();
    all.any(|one| one.r#type == kind && one.id == id)
}

/// Whether the meeting belongs to the project: the project holds it or its calendar, or the calendar is the project's.
fn is_of(project: &ActiveGoal, item: &Occurrence) -> bool {
    project.state == "active"
        && (item.calendar.strip_prefix("project:") == Some(&project.id)
            || holds(project, EVENT, &item.event)
            || holds(project, CALENDAR, &item.calendar))
}
/// The project all of these meetings lead to, where it is one alone.
fn only<'a>(projects: &'a [ActiveGoal], items: &[Occurrence]) -> Option<&'a ActiveGoal> {
    let mut found = projects
        .iter()
        .filter(|project| items.iter().any(|item| is_of(project, item)));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Whether the person is in the meeting. That they see a team's calendar does not say so by itself.
fn takes_part(api: &Api, item: &Occurrence, me: &str) -> Answer<bool> {
    if item.invited == Some(true)
        || item.response.as_deref() == Some("accepted")
        || item.calendar == format!("primary:{me}")
    {
        return Ok(true);
    }
    let input = EventGetInput {
        event: item.event.clone(),
    };
    let event = api.call::<EventGet>(&input)?;
    let mut others = event.occurrences.iter().flatten();
    Ok(event.created_by == me
        || event.attendees.iter().any(|person| person.id == me)
        || others.any(|one| {
            let mut there = one.attendees.iter();
            one.recurrence_id == item.recurrence_id && there.any(|person| person.id == me)
        }))
}

/// Which of the projects the person's meeting of now is about, and until when that holds. None where they are in no
/// meeting of these projects, and none of them where the meetings are about several.
pub fn scheduled(
    api: &Api,
    who: &Who,
    ids: &[String],
    now: i64,
) -> Answer<Option<(Option<String>, i64)>> {
    let at = |ms: i64| Timestamp::from_millisecond(ms).map(|at| at.to_string());
    let moment = |at: &str| at.parse::<Timestamp>().map(|at| at.as_millisecond()).ok();
    let input = EventListInput {
        from: at(now).ok(),
        to: at(now + 1).ok(),
        ..EventListInput::default()
    };
    let mut items = api
        .call::<EventList>(&input)?
        .occurrences
        .unwrap_or_default();
    items.retain(|item| {
        let response = item.response.as_deref();
        item.hidden != Some(true)
            && item.time.kind != "allDay"
            && !matches!(response, Some("declined" | "agent"))
            && moment(&item.start).is_some_and(|start| start <= now)
            && moment(&item.end).is_some_and(|end| now < end)
    });
    let events: BTreeSet<_> = items.iter().map(|item| (EVENT, &item.event)).collect();
    let calendars: BTreeSet<_> = items
        .iter()
        .map(|item| (CALENDAR, &item.calendar))
        .collect();
    let targets = events.into_iter().chain(calendars);
    let targets: Vec<_> = targets.map(|(kind, id)| target(kind, id)).collect();
    // A part of them could name one project where there are several.
    if targets.is_empty() || targets.len() > 100 {
        return Ok(None);
    }
    let input = IdentityMeInput {
        binding_targets: Some(targets),
    };
    let live = api.call::<IdentityMe>(&input)?;
    if Who::of(&live) != *who {
        return Ok(None);
    }
    let mut active_goals = live.active_goals;
    active_goals.retain(|project| ids.contains(&project.id));
    let mut mine = vec![];
    for item in items {
        if active_goals.iter().any(|project| is_of(project, &item))
            && takes_part(api, &item, &who.person)?
        {
            mine.push(item);
        }
    }
    let ends = mine.iter().filter_map(|item| moment(&item.end));
    let Some(until) = ends.min() else {
        return Ok(None);
    };
    let project = only(&active_goals, &mine).map(|project| project.id.clone());
    Ok(Some((project, until)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_client::{Client, testing};
    use serde_json::{Value, json};
    use std::sync::mpsc::Receiver;

    const NOW: &str = "2026-03-03T09:30:00Z";

    fn meeting(event: &str, calendar: &str, more: Value) -> Value {
        let mut one = json!({
            "event": event, "calendar": calendar, "recurrenceId": "r", "title": "Rollout",
            "start": "2026-03-03T09:00:00Z", "end": "2026-03-03T10:00:00Z", "time": { "kind": "timed" },
        });
        for (key, value) in more.as_object().into_iter().flatten() {
            one[key] = value.clone();
        }
        one
    }
    fn project(id: &str, linked: &[(&str, &str)]) -> Value {
        let linked = linked
            .iter()
            .map(|(kind, id)| json!({ "type": kind, "id": id }));
        json!({ "id": id, "title": id, "state": "active", "boundResources": linked.collect::<Vec<_>>() })
    }
    fn mine(projects: &[Value]) -> Value {
        json!({ "workspaceId": "w", "userId": "ada", "activeGoals": projects })
    }
    /// What the workspace is asked, given these answers in turn, and what comes of it.
    fn asks(answers: &[Value], ids: &[&str]) -> (Option<(Option<String>, i64)>, Receiver<String>) {
        let answers = answers.iter();
        let answers = answers.map(|one| testing::answer("200 OK", "", &one.to_string()));
        let (address, asked) = testing::workspace(answers.collect());
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        let who = Who {
            workspace: "w".into(),
            person: "ada".into(),
        };
        let ids: Vec<_> = ids.iter().map(|id| (*id).to_owned()).collect();
        let now = NOW.parse::<Timestamp>().unwrap().as_millisecond();
        (scheduled(&api, &who, &ids, now).expect("answers"), asked)
    }
    fn end(at: &str) -> i64 {
        at.parse::<Timestamp>().unwrap().as_millisecond()
    }

    #[test]
    fn the_meeting_of_now_names_its_project() {
        let accepted = json!({ "response": "accepted" });
        let held = json!({ "occurrences": [
            meeting("e", "team", accepted.clone()),
            meeting("early", "team", json!({ "end": "2026-03-03T09:30:00Z" })),
            meeting("day", "team", json!({ "time": { "kind": "allDay" } })),
            meeting("no", "team", json!({ "response": "declined" })),
            meeting("away", "team", json!({ "hidden": true })),
        ]});
        let all = mine(&[project("a", &[(EVENT, "e")]), project("b", &[])]);
        let (found, asked) = asks(&[held.clone(), all], &["a", "b"]);
        assert_eq!(found, Some((Some("a".into()), end("2026-03-03T10:00:00Z"))));
        let _ = asked.recv();
        // Only what goes on now is asked about.
        let about = asked.recv().unwrap();
        assert!(
            about.contains(r#""e""#) && about.contains(r#""team""#),
            "{about}"
        );
        assert!(
            !about.contains("early") && !about.contains(r#""no""#),
            "{about}"
        );
        // One that the choice is not among does not count.
        let all = mine(&[project("a", &[(EVENT, "e")])]);
        assert_eq!(asks(&[held, all], &["b"]).0, None);
    }

    #[test]
    fn a_meeting_of_several_projects_names_none() {
        let held =
            json!({ "occurrences": [meeting("e", "project:a", json!({ "invited": true }))] });
        let all = mine(&[project("a", &[]), project("b", &[(EVENT, "e")])]);
        let (found, _) = asks(&[held, all], &["a", "b"]);
        assert_eq!(found, Some((None, end("2026-03-03T10:00:00Z"))));
    }

    #[test]
    fn a_meeting_that_is_only_seen_names_none() {
        let held = json!({ "occurrences": [meeting("e", "project:a", json!({}))] });
        let all = mine(&[project("a", &[])]);
        let event = |guest: &str| {
            json!({
                "id": "e", "createdBy": "grace", "attendees": [],
                "occurrences": [{ "recurrenceId": "r", "attendees": [{ "id": guest }] }],
            })
        };
        let answers = [held.clone(), all.clone(), event("hedy")];
        assert_eq!(asks(&answers, &["a"]).0, None);
        let (found, _) = asks(&[held.clone(), all, event("ada")], &["a"]);
        assert_eq!(found.unwrap().0.as_deref(), Some("a"));
        // Somebody else is signed in by now, or there is no calendar to ask.
        let mut other = mine(&[project("a", &[])]);
        other["userId"] = json!("grace");
        assert_eq!(asks(&[held, other], &["a"]).0, None);
        let none = r#"{"code":"not_found","message":"No calendar"}"#;
        let none = testing::answer("404 Not Found", "", none);
        let (address, _asked) = testing::workspace(vec![none]);
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        let who = Who {
            workspace: "w".into(),
            person: "ada".into(),
        };
        assert!(scheduled(&api, &who, &["a".to_owned()], 0).is_err());
    }
}
