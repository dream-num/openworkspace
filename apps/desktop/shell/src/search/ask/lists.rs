//! The kinds the workspace lists: events, tasks, requests, projects, sites, forms, flows and meetings.

use super::{Asking, Found, Next};
use crate::search::{
    line::{Face, Line, plain},
    rank,
};
use jiff::{Timestamp, civil::Date};
use ows_api::{
    Capability, Value, approvals as requests, automation, calendar, forms as sheets, meet,
    projects as goals, sites as webs, todos,
};
use ows_client::{Api, api::Answer};
use ows_ui::Route;
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// How far around today events are looked for where no days are chosen, as in the calendar's own search.
const YEARS: i16 = 5;
/// As many events as a list of one kind shows.
const EVENTS: usize = 60;

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
/// A moment as the workspace writes it: in milliseconds, or as an instant.
fn moment(value: &Value) -> Option<i64> {
    let written = || value.as_str()?.parse::<Timestamp>().ok();
    value
        .as_f64()
        .map(|at| at as i64)
        .or_else(|| Some(written()?.as_millisecond()))
}
fn each(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

pub fn events(api: &Api, asking: &Asking) -> Answer<Found> {
    let clock = &asking.clock;
    let now = clock.now();
    let today = now.date();
    let (first, after) = asking.filters.span.days(today);
    let edge = |by: i16| Date::new(today.year() + by, 1, 1).unwrap_or(today);
    // Without words it is what comes next.
    let first = first.unwrap_or(if asking.words.is_empty() {
        today
    } else {
        edge(-YEARS)
    });
    let after = after.unwrap_or(edge(YEARS + 1));
    let instant = |day: Date| {
        let start = day.to_zoned_datetime(clock.zone.clone()).ok();
        start.map(|start| start.timestamp().to_string())
    };
    let input = calendar::EventListInput {
        search: asking.words().map(|words| calendar::event_list::Search {
            words: Some(words),
            ..Default::default()
        }),
        from: instant(first),
        to: instant(after),
        time_zone: Some(clock.zone.iana_name().unwrap_or("UTC").to_owned()),
        ..Default::default()
    };
    let answer = api.call::<calendar::EventList>(&input)?;
    let now = now.timestamp().as_millisecond();
    let begins = |start: &str| {
        let day = |text: &str| text.get(..10)?.parse::<Date>().ok();
        let of_day = || day(start)?.to_zoned_datetime(clock.zone.clone()).ok();
        let instant = start.parse::<Timestamp>().ok();
        instant.or_else(|| Some(of_day()?.timestamp()))
    };
    let all = answer.occurrences.unwrap_or_default().into_iter();
    let mut all: Vec<_> = all
        .filter_map(|one| Some((begins(&one.start)?.as_millisecond(), one)))
        .collect();
    // What comes next is first, and what is over begins with the last.
    all.sort_by_key(|(at, _)| (*at < now, (at - now).abs()));
    // One that repeats stands there once, with the time that is nearest.
    let mut seen = HashSet::new();
    all.retain(|(_, one)| seen.insert(one.event.clone()));
    all.truncate(EVENTS);
    let lines = all.into_iter().map(|(at, one)| {
        let day = clock.at(at).date().to_string();
        let route = Route::of(["calendar", "day", &day])
            .with("event", &one.event)
            .with("calendar", &one.calendar)
            .with("start", &one.start);
        let when = if one.time.kind == "allDay" {
            clock.date(at)
        } else {
            clock.long(at)
        };
        let title = match plain(&one.title) {
            title if title.is_empty() => asking.text("shell.find.event.untitled"),
            title => title,
        };
        let line = Line::at(
            format!("event {}", one.event),
            Face::Icon("calendar_month", "calendar"),
            title,
            route,
        );
        line.lead([when, one.location.unwrap_or_default()])
    });
    Ok(Found::of(lines.collect(), None))
}

pub fn tasks(api: &Api, asking: &Asking) -> Answer<Found> {
    let view = match asking.filters.kind.as_str() {
        "" => "all",
        state => state,
    };
    let input = todos::ItemListInput {
        view: Some(view.into()),
        time_zone: asking.clock.zone.iana_name().map(Into::into),
        ..Default::default()
    };
    let items = api.call::<todos::ItemList>(&input)?.items;
    // A task without the name of its list is a task all the same.
    let lists = api.call::<todos::ListList>(&Default::default());
    let lists: HashMap<_, _> = lists
        .unwrap_or_default()
        .into_iter()
        .map(|list| (list.id, list.title))
        .collect();
    let mut items: Vec<_> = items
        .into_iter()
        .filter(|item| item.state != "dismissed")
        .collect();
    // What is to be done comes first, and of it what is due.
    items.sort_by_key(|item| {
        let due = item.due.as_ref().map(|due| due.date.clone());
        (item.state == "done", due.is_none(), due)
    });
    let lines = items.into_iter().map(|item| {
        let sign = match item.state.as_str() {
            "done" => "check_circle",
            _ => "radio_button_unchecked",
        };
        let line = Line::at(
            format!("task {}", item.id),
            Face::Icon(sign, "tasks"),
            item.title,
            Route::of(["tasks", "item", &item.id]),
        );
        let given = item.assigned_to.and_then(|person| person.name);
        let list = lists.get(&item.list).cloned().unwrap_or_default();
        let notes = plain(&item.notes.unwrap_or_default());
        let line = line
            .lead([list, given.unwrap_or_default()])
            .about([notes.clone()])
            .snippet(notes);
        match item.due.and_then(|due| due.date.parse::<Date>().ok()) {
            Some(due) => line.when(asking.clock.date_of(due)),
            None => line,
        }
    });
    Ok(Found::of(lines.collect(), None))
}

pub fn approvals(api: &Api, asking: &Asking, from: Option<Next>) -> Answer<Found> {
    let after = match from {
        Some(Next::After(at, id)) => json!({ "createdAt": at, "id": id }),
        _ => Value::Null,
    };
    let mut picker = json!({ "query": asking.words });
    if !after.is_null() {
        picker["after"] = after;
    }
    let input = json!({ "view": "all", "picker": picker, "limit": asking.limit() });
    let answer = api.call_value(requests::HubList::ID, &input)?;
    let lines = each(&answer["items"]).filter_map(|one| {
        let status = match one["status"].as_str()? {
            "pending" => "shell.find.approval.pending",
            "approved" => "shell.find.approval.approved",
            "declined" => "shell.find.approval.declined",
            "returned" => "shell.find.approval.returned",
            "withdrawn" => "shell.find.approval.withdrawn",
            "expired" => "shell.find.approval.expired",
            _ => "",
        };
        let status = (!status.is_empty()).then(|| asking.text(status));
        let id = one["id"].as_str()?;
        let route = Route::parse(&text(&one["link"]), "");
        let line = Line::at(
            format!("approval {id}"),
            Face::App("approvals"),
            text(&one["title"]),
            route.unwrap_or_else(|| Route::of(["approvals", id])),
        );
        let asker = text(&one["requester"]["name"]);
        let form = text(&one["templateName"]);
        // The workspace looks into the forms as well, and does not say what it found there.
        let inside = rank::fit(&format!("{} {asker} {form}", line.title), &asking.words);
        let inside = (inside == rank::Fit::Elsewhere && !asking.words.is_empty())
            .then(|| asking.text("shell.find.approval.inside"));
        let line = line.lead([
            status.unwrap_or_default(),
            asker,
            form,
            inside.unwrap_or_default(),
        ]);
        Some(timed(line, &one["createdAt"], asking))
    });
    let last = each(&answer["items"]).last();
    let next = last.filter(|_| answer["hasMore"] == true).and_then(|last| {
        let id = last["id"].as_str()?.to_owned();
        Some(Next::After(moment(&last["createdAt"])?, id))
    });
    Ok(Found::of(lines.collect(), next))
}

pub fn projects(api: &Api, asking: &Asking) -> Answer<Found> {
    let input = json!({ "query": asking.words, "limit": asking.limit().max(20) });
    let answer = api.call_value(goals::ProjectList::ID, &input)?;
    let lines = each(&answer["goals"]).filter_map(|one| {
        let id = one["id"].as_str()?;
        let owner = each(&one["participants"]).find(|person| person["userId"] == one["ownerId"]);
        let owner = owner.map(|person| text(&person["name"]));
        let line = Line::at(
            format!("project {id}"),
            Face::App("projects"),
            text(&one["title"]),
            Route::of(["projects", "p", id]),
        );
        let line = line
            .lead([owner.unwrap_or_default()])
            .snippet(plain(&text(&one["summary"])));
        Some(timed(line, &one["updatedAt"], asking))
    });
    let mut lines: Vec<_> = lines.collect();
    rank::arrange(&mut lines, &asking.words);
    Ok(Found::of(lines, None))
}

pub fn sites(api: &Api, asking: &Asking) -> Answer<Found> {
    let answer = api.call_value(webs::ProjectList::ID, &json!({}))?;
    let lines = each(&answer).filter_map(|one| {
        let id = one["id"].as_str()?;
        let line = Line::at(
            format!("site {id}"),
            Face::App("sites"),
            text(&one["name"]),
            Route::of(["sites", id]),
        );
        let line = line.lead([text(&one["address"])]);
        Some(timed(line, &one["updatedAt"], asking))
    });
    Ok(Found::of(lines.collect(), None))
}

pub fn forms(api: &Api, asking: &Asking) -> Answer<Found> {
    let answer = api.call_value(sheets::FormList::ID, &json!({}))?;
    let lines = each(&answer["forms"]).filter_map(|one| {
        let id = one["id"].as_str()?;
        let line = Line::at(
            format!("form {id}"),
            Face::App("forms"),
            text(&one["title"]),
            Route::of(["forms", id]),
        );
        let line = line.lead([plain(&text(&one["description"]))]);
        Some(timed(line, &one["updatedAt"], asking))
    });
    Ok(Found::of(lines.collect(), None))
}

pub fn flows(api: &Api, asking: &Asking) -> Answer<Found> {
    let answer = api.call_value(automation::FlowList::ID, &json!({ "format": "document" }))?;
    let lines = each(&answer).filter_map(|one| {
        let id = one["id"].as_str()?;
        let line = Line::at(
            format!("flow {id}"),
            Face::App("flows"),
            text(&one["name"]),
            Route::of(["flows", "f", id]),
        );
        let state = match one["enabled"] == true {
            true => "shell.find.flow.on",
            false => "shell.find.flow.off",
        };
        let line = line.lead([asking.text(state), text(&one["owner"]["name"])]);
        Some(timed(line, &one["createdAt"], asking))
    });
    Ok(Found::of(lines.collect(), None))
}

pub fn meetings(api: &Api, asking: &Asking) -> Answer<Found> {
    let answer = api.call_value(meet::MeetingList::ID, &json!({}))?;
    let lines = each(&answer["meetings"]).filter_map(|one| {
        let code = one["code"].as_str()?;
        let title = match plain(&text(&one["title"])) {
            title if title.is_empty() => code.to_owned(),
            title => title,
        };
        let when = moment(&one["start"]).map(|at| asking.clock.long(at));
        let line = Line::at(
            format!("meeting {code}"),
            Face::App("meet"),
            title,
            Route::of(["meet", code]),
        );
        Some(line.lead([when.unwrap_or_default(), text(&one["host"]["name"])]))
    });
    Ok(Found::of(lines.collect(), None))
}

fn timed(line: Line, at: &Value, asking: &Asking) -> Line {
    match moment(at) {
        Some(at) if at > 0 => line.when(asking.clock.short(at)),
        _ => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_in_two_ways() {
        assert_eq!(
            moment(&json!(1_798_138_161_170_i64)),
            Some(1_798_138_161_170)
        );
        assert_eq!(moment(&json!("1970-01-01T00:00:01.500Z")), Some(1500));
        assert_eq!(moment(&json!(null)), None);
    }
}
