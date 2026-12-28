//! The places a link leads to: a day, an event, a search, a form that is filled in, a booking, a calendar's settings.

use crate::{
    Calendar,
    form::{Kind, Meet, Plan, someone},
    layout::View,
    model::{Shown, may_manage},
    search::Asked,
};
use gpui::{Context, Window};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ows_api::{
    calendar::{EventGet, EventGetInput, EventList, EventListInput, event_get::Event},
    chat::{MemberList, MemberListInput, member_list::Member},
    contacts::{AddressbookSearch, AddressbookSearchInput},
};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, Loaded, Page, Route, When, Words, Workspace, open, parts::toast_problem, pick::Someone,
};

/// How long a title a link gives can be.
const TITLE: usize = 200;

/// The day an event is on: that of the occurrence a link names, or its first.
fn day_of(event: &Event, occurrence: Option<&str>, zone: &TimeZone) -> Option<Date> {
    let day = |text: &str| {
        if let Ok(at) = text.parse::<Timestamp>() {
            return Some(zone.to_datetime(at).date());
        }
        text.get(..10)?.parse().ok()
    };
    occurrence.and_then(day).or_else(|| day(&event.time.start))
}

/// The person or group a link names by its id or its address.
fn find(api: &Api, who: &str) -> Someone {
    let input = AddressbookSearchInput {
        query: Some(who.into()),
        sources: Some(vec!["directory".into()]),
        kinds: Some(vec!["person".into(), "group".into()]),
        limit: Some(8),
        ..Default::default()
    };
    let found = api.call::<AddressbookSearch>(&input);
    let mut found = found
        .map(|found| found.results)
        .unwrap_or_default()
        .into_iter();
    let found = found.find(|one| {
        let email = one.email.as_ref();
        one.id == who || email.is_some_and(|it| it.eq_ignore_ascii_case(who))
    });
    found.map_or_else(|| someone(who, None, None), Someone::from)
}
/// The members of a conversation that can be guests: others who work here.
fn invitable(members: Vec<Member>, me: &str) -> Vec<Someone> {
    let can = |one: &Member| {
        let active = one.state.as_ref().is_none_or(|state| state == "active");
        one.id != me && one.external != Some(true) && active
    };
    let members = members.into_iter().filter(can);
    members
        .map(|one| someone(&one.id, Some(&one.name), one.picture))
        .collect()
}

impl Calendar {
    /// Goes where a link leads that needs the calendars to be known.
    pub(crate) fn follow_link(
        &mut self,
        route: &Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = route.get("manage") {
            let known = self.calendar(id).filter(|one| may_manage(one));
            if known.is_some() {
                self.ask_settings(id, window, cx);
            } else {
                self.trouble = Some(cx.text("calendar.anchor.unavailable"));
            }
        } else if route.get("create").is_some() || route.get("invite").is_some() {
            self.begin_as(route, window, cx);
        } else if route.get("reconnect").is_some() || route.get("googleAuth").is_some() {
            let again = route.get("reconnect").or(route.get("account"));
            self.ask_outside(again.map(str::to_owned), window, cx);
        }
        cx.notify();
    }

    /// Opens an event as a link describes it: with a title, a meeting, someone already invited, or the members of a
    /// conversation at hand.
    fn begin_as(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let text = |name: &str| {
            let text = route.get(name).map(|text| text.trim().to_owned());
            text.filter(|text| !text.is_empty())
        };
        let (who, conversation) = (text("invite"), text("conversation"));
        let title: String = text("title").unwrap_or_default();
        let meets = route.get("create") == Some("meeting");
        let mut plan = Plan {
            title: title.chars().take(TITLE).collect(),
            meet: if meets { Meet::Wanted } else { Meet::Unsaid },
            // With whom it is to be is known: a time for them is what is left to find.
            finding: meets && (who.is_some() || conversation.is_some()),
            ..Default::default()
        };
        if who.is_none() && conversation.is_none() {
            return self.create_with(Kind::Event, plan, window, cx);
        }
        let me = Workspace::of(cx).me.user.id.clone();
        cx.work_in(
            window,
            move |api| {
                let guest = who.map(|who| find(&api, &who));
                let members = conversation.map_or(Ok(vec![]), |conversation| {
                    api.call::<MemberList>(&MemberListInput { conversation })
                });
                (guest, members.map(|all| invitable(all, &me)))
            },
            move |this, (guest, members), window, cx| {
                match members {
                    Ok(members) => plan.members = members,
                    Err(error) => toast_problem(&error, window, cx),
                }
                plan.guests.extend(guest);
                this.create_with(Kind::Event, plan, window, cx);
            },
        );
    }

    /// Goes to the day of an event and opens it there.
    fn seek(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let text = |name: &str| {
            let text = route.get(name).map(|text| text.trim().to_owned());
            text.filter(|text| !text.is_empty())
        };
        let path = (route.part(1), route.part(2));
        let id = match path {
            (Some("event" | "events"), Some(id)) => Some(id.to_owned()),
            _ => text("event"),
        };
        let Some(id) = id else {
            self.trouble = Some(cx.text("calendar.anchor.unavailable"));
            return cx.notify();
        };
        let calendar = text("calendar");
        let occurrence = text("occurrence").or_else(|| text("start"));
        let view = route.part(1).and_then(View::of).unwrap_or(self.view);
        let (zone, name) = (Self::zone(cx), Self::zone_name(cx));
        cx.work_in(
            window,
            move |api| -> Result<Option<(Date, Shown)>, CallError> {
                let event = api.call::<EventGet>(&EventGetInput { event: id })?;
                if calendar.is_some_and(|calendar| calendar != event.calendar) {
                    return Ok(None);
                }
                let Some(day) = day_of(&event, occurrence.as_deref(), &zone) else {
                    return Ok(None);
                };
                let edge = |by: i32| {
                    let day = crate::layout::add_days(day, by);
                    crate::model::iso(crate::model::instant(day.at(0, 0, 0, 0), &zone))
                };
                let found = api.call::<EventList>(&EventListInput {
                    from: Some(edge(0)),
                    to: Some(edge(1)),
                    time_zone: Some(name),
                    ..Default::default()
                })?;
                let mut on = found.occurrences.unwrap_or_default().into_iter();
                let mut found = on.by_ref().filter(|one| one.event == event.id);
                let shown = found.find(|one| {
                    occurrence.as_ref().is_none_or(|start| {
                        let same = |text: &str| {
                            text == start
                                || text.parse::<Timestamp>().ok().is_some_and(|at| {
                                    start.parse::<Timestamp>().is_ok_and(|start| start == at)
                                })
                        };
                        same(&one.start) || same(&one.recurrence_id)
                    })
                });
                Ok(shown.and_then(Shown::of).map(|shown| (day, shown)))
            },
            move |this, answer, window, cx| match answer {
                Ok(Some((day, shown))) => {
                    this.turn(view, day, window, cx);
                    this.marked = Some(shown.it.id.clone());
                    let place = this.place_of(day, window);
                    this.show_event(shown, place, window, cx);
                }
                _ => this.trouble = Some(cx.text("calendar.anchor.unavailable")),
            },
        );
    }
}

impl Page for Calendar {
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.look(Some(shown), window, cx);
    }
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        match (route.part(1), route.part(2)) {
            // To-dos are an app of their own here.
            (Some("tasks"), _) => {
                let mut tasks = route.clone();
                tasks.path.remove(0);
                return window.defer(cx, move |window, cx| open(tasks, window, cx));
            }
            (Some("booking"), Some(id)) => return self.show_booking(id, window, cx),
            (Some("event" | "events"), Some(_)) => return self.seek(route, window, cx),
            _ => {}
        }
        let only = route.get("projectCalendar").map(str::to_owned);
        if self.only != only {
            self.only = only;
            self.arrange(cx);
            cx.notify();
        }
        if let Some(view) = route.part(1).and_then(View::of) {
            let date = route.part(2).and_then(|date| date.parse().ok());
            let date = date.unwrap_or_else(|| cx.clock().now().date());
            self.turn(view, date, window, cx);
        }
        if route.get("search").is_some() {
            self.search(Asked::of(route).unwrap_or_default(), window, cx);
        } else if route.get("event").is_some() || route.get("passage").is_some() {
            self.seek(route, window, cx);
        } else if !route.query.is_empty() {
            self.link = Some(route.clone());
            self.go_on(window, cx);
        }
    }
}
impl Calendar {
    /// Follows a link as soon as the calendars are there.
    pub(crate) fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.calendars, Loaded::Waiting) {
            return;
        }
        if let Some(route) = self.link.take() {
            cx.defer_in(window, move |this, window, cx| {
                this.follow_link(&route, window, cx);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{civil::date, tz::Offset};
    use ows_api::calendar::event_list::Time;
    use serde_json::json;

    fn event(start: &str) -> Event {
        Event {
            time: Time {
                start: start.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn the_others_who_work_here_can_be_guests() {
        let members: Vec<Member> = serde_json::from_value(json!([
            {"id": "ada", "name": "Ada", "role": "owner"},
            {"id": "grace", "name": "Grace", "role": "member", "state": "active"},
            {"id": "alan", "name": "Alan", "role": "member"},
            {"id": "guest", "name": "Guest", "role": "member", "external": true},
            {"id": "gone", "name": "Gone", "role": "member", "state": "suspended"},
        ]))
        .unwrap();
        let can = invitable(members, "ada");
        let can: Vec<_> = can.iter().map(|one| (&*one.id, &*one.name)).collect();
        assert_eq!(can, [("grace", "Grace"), ("alan", "Alan")]);
    }

    #[test]
    fn a_link_leads_to_the_day_of_its_occurrence() {
        let zone = TimeZone::fixed(Offset::constant(9));
        let evening = event("2026-12-24T20:00:00Z");
        assert_eq!(day_of(&evening, None, &zone), Some(date(2026, 12, 25)));
        assert_eq!(
            day_of(&evening, Some("2026-12-31T20:00:00Z"), &zone),
            Some(date(2027, 1, 1))
        );
        assert_eq!(
            day_of(&event("2026-12-24"), None, &zone),
            Some(date(2026, 12, 24))
        );
        assert_eq!(
            day_of(&event("2026-12-24T10:00:00"), None, &zone),
            Some(date(2026, 12, 24))
        );
    }
}
