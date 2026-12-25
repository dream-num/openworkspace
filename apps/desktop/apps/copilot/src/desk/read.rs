//! What the secretary's widget reads, and how what waits for the person is said.

use super::reckon::{Kind, Work, compared, is_own};
use crate::{change, drawn::capability_title};
use gpui::{App, SharedString};
use jiff::civil::{Date, DateTime};
use ows_api::{
    copilot::{
        AgentStatus, AgentStatusInput, AgentStatusOutput, PendingchangeGet, PendingchangeGetInput,
        PendingchangeList, PendingchangeListInput, SessionRead, SessionReadInput,
        pendingchange_get::Item as Change, pendingchange_list::DirectEdit,
    },
    workspace::{RequestList, RequestListInput, request_list::Request},
};
use ows_client::api::Api;
use ows_ui::{Answer, CallError, Route, When, Words};
use serde_json::{Value, json};

/// What the secretary is on and what it brought.
#[derive(Clone, Default)]
pub struct Found {
    pub status: Option<AgentStatusOutput>,
    pub items: Vec<Change>,
    pub wishes: Vec<Request>,
    pub edits: Vec<DirectEdit>,
}
impl Found {
    /// The person stopped it here, and can let it go on here.
    pub fn is_stopped(&self) -> bool {
        self.status.as_ref().is_some_and(|status| {
            status.state == "stopped" && status.stop_source.as_deref() == Some("work")
        })
    }
    /// There is none, or it cannot work, and nothing about that is changed here.
    pub fn is_closed(&self) -> bool {
        self.status.as_ref().is_none_or(|status| {
            matches!(status.state.as_str(), "notConfigured" | "suspended" | "off")
                || (status.state == "stopped" && !self.is_stopped())
        })
    }
    pub fn waiting(&self) -> impl Iterator<Item = &Change> {
        self.items.iter().filter(|item| item.status == "pending")
    }
}

/// Guests and people without a secretary are refused: for them there is nothing to show, not a failure.
fn or_nothing<T>(answer: Answer<T>) -> Answer<Option<T>> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(CallError::Refused(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// How much is asked for: `whole` is for the largest size, which tells the day. `told` is what the smallest needs only
/// while the secretary is on something.
#[derive(Clone, Copy)]
pub struct Much {
    pub whole: bool,
    pub told: bool,
}
/// The work is missing where only that could not be read: what was known of it stays.
pub fn read(api: &Api, person: &str, much: Much) -> Answer<(Found, Option<Work>)> {
    let whole = much.whole;
    let statuses: &[&str] = if whole {
        &["pending", "confirmed"]
    } else {
        &["pending"]
    };
    let input = PendingchangeListInput {
        statuses: Some(statuses.iter().map(|&status| status.to_owned()).collect()),
        limit: Some(40),
        include_direct_edits: whole.then_some(true),
        ..PendingchangeListInput::default()
    };
    let (status, list) = std::thread::scope(|scope| {
        let list = scope.spawn(|| or_nothing(api.call::<PendingchangeList>(&input)));
        let status = or_nothing(api.call::<AgentStatus>(&AgentStatusInput::default()));
        (status, list.join().unwrap_or(Ok(None)))
    });
    let (status, list) = (status?, list?);
    let (mut items, edits) = list.map_or_else(Default::default, |list| {
        (list.items, list.direct_edits.unwrap_or_default())
    });
    let agent = status.as_ref().map(|status| status.agent.id.clone());
    items.retain(|item| agent.as_ref().is_some_and(|agent| is_own(item, agent)));
    // What a proposal is about is in the request itself. Most of the time there is none to ask for.
    let asks = |item: &Change| item.worktree_id.is_none() && item.status == "pending";
    let wishes = if items.iter().any(asks) {
        api.call::<RequestList>(&RequestListInput {
            role: Some("decider".to_owned()),
            limit: Some(50),
            ..RequestListInput::default()
        })?
    } else {
        vec![]
    };
    let busy = (status.as_ref()).is_some_and(|status| !status.current.is_empty());
    let work = match agent.filter(|_| much.told || busy) {
        Some(agent) => work(api, person, &agent, whole).ok(),
        None => Some(Work::default()),
    };
    let found = Found {
        status,
        items,
        wishes,
        edits,
    };
    Ok((found, work))
}
fn work(api: &Api, person: &str, agent: &str, whole: bool) -> Answer<Work> {
    let input = SessionReadInput {
        id: format!("agent-work:{person}"),
        ..SessionReadInput::default()
    };
    std::thread::scope(|scope| {
        let record = whole.then(|| {
            let input = json!({ "agent": agent, "limit": 20 });
            scope.spawn(move || or_nothing(api.call_value("identity.activity.list", &input)))
        });
        let turns = or_nothing(api.call::<SessionRead>(&input))?;
        let record = record.and_then(|record| record.join().ok()).transpose()?;
        let tasks = record.flatten().map(|mut record| record["tasks"].take());
        let tasks = tasks.map(serde_json::from_value).transpose();
        Ok(Work {
            turns: turns.map(|session| session.turns).unwrap_or_default(),
            tasks: tasks
                .map_err(|error| CallError::Unreadable(error.to_string()))?
                .unwrap_or_default(),
        })
    })
}
/// A draft with the file as it is and as it would be.
pub fn draft(api: &Api, id: String) -> Answer<super::reckon::Excerpt> {
    let include_preview = Some(true);
    let input = PendingchangeGetInput {
        id,
        include_preview,
    };
    let preview = api.call::<PendingchangeGet>(&input)?.preview;
    let before = preview
        .as_ref()
        .and_then(|all| all.before_snapshot.as_ref());
    let after = preview.as_ref().and_then(|all| all.after_snapshot.as_ref());
    Ok(super::reckon::Excerpt::of(before, after))
}

/// Something the secretary cannot finish without its person: a draft it wrote, or a step it asks leave for.
#[derive(Clone)]
pub struct Waiting {
    pub id: String,
    pub kind: Kind,
    pub title: SharedString,
    pub route: Route,
    pub facts: Vec<SharedString>,
    /// What the draft would change, by name.
    pub name: Option<SharedString>,
    pub at: f64,
    /// Its text or its rows can be shown beside the buttons.
    pub legible: bool,
    pub can_undo: bool,
    /// It has to be read in full before it can be accepted.
    pub review: bool,
}

/// The name of an action. What comes behind a colon tells kinds of one action apart.
pub fn action(id: &str, title: &str, cx: &App) -> SharedString {
    let (base, variant) = id.split_at(id.find(':').unwrap_or(id.len()));
    capability_title(base, variant, title, cx)
}
pub fn about(action: &str, name: &str, cx: &App) -> SharedString {
    let given = [("action", action.into()), ("name", name.into())];
    cx.text_with("copilot.desk.about", &given)
}

/// A finished draft first, then what it asks; the newest of each on top.
pub fn waiting_of(found: &Found, cx: &App) -> Vec<Waiting> {
    let mut all: Vec<_> = (found.waiting())
        .map(|item| {
            if item.worktree_id.is_some() {
                drafted(item, cx)
            } else {
                wished(item, &found.wishes, cx)
            }
        })
        .collect();
    all.sort_by(|one, two| one.kind.cmp(&two.kind).then(two.at.total_cmp(&one.at)));
    all
}
fn drafted(item: &Change, cx: &App) -> Waiting {
    let facts = &item.computed_facts;
    let kind = facts.document_kind.as_deref();
    let kind = kind.filter(|_| facts.kind == "document");
    let name = item.target_label.clone().map(SharedString::from);
    let said = change::summary(item, cx);
    let title = if name.as_ref() == Some(&said) {
        cx.text_with("copilot.desk.revised", &[("name", said.into())])
    } else {
        said
    };
    Waiting {
        kind: Kind::Draft,
        title,
        route: compared(item),
        facts: change::facts(facts, cx),
        name,
        legible: matches!(kind, Some("doc" | "smartdoc" | "sheet")),
        ..plain(item)
    }
}
fn wished(item: &Change, wishes: &[Request], cx: &App) -> Waiting {
    let request = wishes.iter();
    let mut request = request.filter(|request| Some(&request.id) == item.request_id.as_ref());
    let request = request.next();
    let capability = request.and_then(|request| request.capability.as_ref());
    let capability = capability.or(item.computed_facts.capability.as_ref());
    let action = match capability {
        Some(capability) => action(capability, &item.summary, cx),
        None => item.summary.clone().into(),
    };
    let input = request.and_then(|request| request.input.as_ref());
    let names = ["title", "name", "subject"].map(|field| input.and_then(|all| all[field].as_str()));
    let name = names
        .into_iter()
        .flatten()
        .find(|name| !name.trim().is_empty());
    let time = input.and_then(|all| {
        let times = [&all["time"]["start"], &all["start"], &all["due"]];
        times.into_iter().find(|time| !time.is_null())
    });
    Waiting {
        title: name.map_or_else(|| action.clone(), |name| about(&action, name, cx)),
        facts: time.and_then(|time| day(time, cx)).into_iter().collect(),
        route: Route::of(["requests", item.request_id.as_ref().unwrap_or(&item.id)]),
        ..plain(item)
    }
}
fn plain(item: &Change) -> Waiting {
    Waiting {
        id: item.id.clone(),
        kind: Kind::Wish,
        title: SharedString::default(),
        route: Route::default(),
        facts: vec![],
        name: None,
        at: item.updated_at,
        legible: false,
        can_undo: item.can_undo,
        review: item.requires_detail_review && item.detail_opened_at.is_none(),
    }
}
/// A day, or a day with its time, as a clock on the wall shows it: neither has a zone.
fn day(time: &Value, cx: &App) -> Option<SharedString> {
    let time = time.as_str()?;
    let clock = cx.clock();
    if time.len() == 10 {
        return Some(clock.date_of(time.parse::<Date>().ok()?).into());
    }
    let zone = clock.now().time_zone().clone();
    let time = time.parse::<DateTime>().ok().filter(|_| time.len() <= 19)?;
    let time = time.to_zoned_datetime(zone).ok()?.timestamp();
    Some(clock.long(time.as_millisecond()).into())
}
