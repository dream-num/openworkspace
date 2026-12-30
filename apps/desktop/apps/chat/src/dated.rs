//! What the card of an event or a meeting says instead of whose it is: when it is, and the way there.

use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, px};
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use ows_api::chat::message_get::Card;
use ows_ui::{
    Named, Paints, When, Words, Workspace, open_link,
    parts::{Worded, column, quiet, row, small_button, symbol, toast_problem},
    work,
};
use serde_json::{Value, json};

/// Whether a card is of something that has a time and no file behind it.
pub fn is_dated(card: &Card) -> bool {
    matches!(
        card.r#ref.r#type.as_str(),
        "calendar.event" | "meet.meeting"
    )
}

/// `Jan 15, 2027, 10:00 AM`, or the day alone, which is the same day wherever one is.
fn time(card: &Card, cx: &App) -> Option<SharedString> {
    let details = card.details.as_ref()?;
    if details["allDay"] == true {
        let day = details["start"].as_str()?.get(..10)?;
        return Some(cx.clock().date_of(day.parse().ok()?).into());
    }
    let here = &cx.clock().zone;
    Some(cx.long(begins(details, here)?))
}

/// When it begins. An event says it as its calendar reads there, with the zone of the calendar, or without one where it
/// is the same hour everywhere. `firstAt` is no time to be told: the workspace searches by it, and it lies days before.
fn begins(details: &Value, here: &TimeZone) -> Option<i64> {
    let start = &details["start"];
    if let Some(start) = start.as_i64() {
        return Some(start);
    }
    let start = start.as_str()?;
    if let Ok(start) = start.parse::<Timestamp>() {
        return Some(start.as_millisecond());
    }
    let zone = details["timeZone"].as_str();
    let zone = zone.and_then(|zone| TimeZone::get(zone).ok());
    let start: DateTime = start.parse().ok()?;
    let start = start
        .to_zoned_datetime(zone.unwrap_or_else(|| here.clone()))
        .ok()?;
    Some(start.timestamp().as_millisecond())
}

pub fn body(card: &Card, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let id = &card.r#ref.id;
    let when = time(card, cx).map(|time| {
        let icon = symbol("schedule").size(px(16.)).flex_none();
        row()
            .gap(px(8.))
            .child(icon.mx(px(2.)).text_color(paint.on_surface_variant))
            .child(quiet(time, cx))
    });
    let url = card.url.clone();
    let there = url.map(|url| {
        let is_event = card.r#ref.r#type == "calendar.event";
        let (label, icon) = match is_event {
            true => ("chat.card.viewEvent", "calendar_month"),
            false => ("chat.join", "videocam"),
        };
        small_button(SharedString::from(format!("there {id}")))
            .worded(cx.text(label))
            .icon(symbol(icon).size(px(16.)))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                open_link(&url, window, cx);
            })
            .named("card-there")
    });
    let meeting = card.details.as_ref();
    let meeting = meeting.and_then(|details| details["meetingId"].as_str());
    let meeting = meeting.filter(|_| Workspace::of(cx).has("meet"));
    let meeting = meeting.map(|meeting| {
        let meeting = meeting.to_owned();
        small_button(SharedString::from(format!("meeting {id}")))
            .worded(cx.text("chat.card.openMeeting"))
            .icon(symbol("videocam").size(px(16.)))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                enter(&meeting, window, cx);
            })
            .named("card-meeting")
    });
    column()
        .gap(px(10.))
        .px(px(12.))
        .pb(px(12.))
        .children(when)
        .child(
            row()
                .flex_wrap()
                .gap(px(8.))
                .children(there)
                .children(meeting),
        )
        .into_any_element()
}

/// Opens the meeting of an event. The event knows it by its id, and Meet says by which code people come in.
fn enter(meeting: &str, window: &mut Window, cx: &mut App) {
    let api = Workspace::of(cx).api.clone();
    let input = json!({ "meeting": meeting });
    let answer = work::aside(move || api.call_value("meet.meeting.get", &input));
    window
        .spawn(cx, async move |cx| {
            let Ok(answer) = answer.await else { return };
            let _ = cx.update(|window, cx| match answer.map(|found| link_of(&found)) {
                Ok(Some(link)) => open_link(&link, window, cx),
                Ok(None) => {}
                Err(error) => toast_problem(&error, window, cx),
            });
        })
        .detach();
}
fn link_of(found: &Value) -> Option<String> {
    let code = found["meeting"]["code"].as_str()?;
    Some(format!("#/meet/{code}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_begins_when_its_calendar_says() {
        let here = TimeZone::get("Asia/Tokyo").unwrap();
        let begins = |details: Value| {
            let at = begins(&details, &here)?;
            Some(Timestamp::from_millisecond(at).unwrap().to_string())
        };
        let start = "2027-01-15T10:00:00";
        let there = json!({ "start": start, "timeZone": "Asia/Shanghai", "firstAt": 1_799_834_400_000_i64 });
        assert_eq!(begins(there).as_deref(), Some("2027-01-15T02:00:00Z"));
        let anywhere = json!({ "start": start, "firstAt": 1_799_834_400_000_i64 });
        assert_eq!(begins(anywhere).as_deref(), Some("2027-01-15T01:00:00Z"));
        let meeting = json!({ "start": "2027-01-15T10:00:00Z", "timeZone": "Asia/Shanghai" });
        assert_eq!(begins(meeting).as_deref(), Some("2027-01-15T10:00:00Z"));
        assert_eq!(begins(json!({ "code": "abc-defg-hij" })), None);
    }
}
