//! Which to-dos a view shows, as the page has them, and when one is due.

use gpui::{App, SharedString};
use jiff::{
    Timestamp, ZonedDateTime,
    civil::{Date, Time},
};
use ows_api::todos::{item_list::Item, list_list::List};
use ows_ui::{When, Words, Workspace};

/// The views, and their icons.
pub const VIEWS: [(&str, &str); 10] = [
    ("all", "checklist"),
    ("today", "today"),
    ("upcoming", "event_upcoming"),
    ("overdue", "flag"),
    ("starred", "star"),
    ("pending", "schedule"),
    ("assigned", "person_add"),
    ("shared", "group"),
    ("undated", "inbox"),
    ("done", "task_alt"),
];

/// The project whose list this is, by the list's id.
pub fn project_of(list: &str) -> Option<&str> {
    list.strip_prefix("project:").filter(|id| !id.is_empty())
}
pub fn is_project(list: &str) -> bool {
    project_of(list).is_some()
}
/// Whether a list is a space's, by its id.
pub fn is_space(list: &str) -> bool {
    list.strip_prefix("space:").is_some_and(|id| !id.is_empty())
}
/// Whether a to-do stands in a list. The person's own also has what is theirs, or what they follow, in the lists of
/// spaces and projects: it is the same to-do in both.
pub fn is_in(item: &Item, list: &List, me: &str) -> bool {
    let own = list.primary && list.owner.id == me;
    let theirs = item.owner.id == me || item.following == Some(true);
    item.list == list.id || own && theirs && (is_space(&item.list) || is_project(&item.list))
}
/// Whether the person may delete a to-do. In a project so may whoever made it, and whose list it is.
pub fn may_delete(item: &Item, list: Option<&List>, me: &str) -> bool {
    let theirs = item.created_by.id == me || list.is_some_and(|list| list.owner.id == me);
    item.access == "manage" || is_project(&item.list) && item.access != "read" && theirs
}
/// The name of a list. The person's own has one in their language until they give it another.
pub fn list_name(list: &List, cx: &App) -> SharedString {
    let own = list.primary && list.owner.id == Workspace::of(cx).me.user.id;
    match own && list.title == "My tasks" {
        true => cx.text("todos.mine"),
        false => list.title.clone().into(),
    }
}

/// The day a to-do is due on, in the person's time zone.
pub fn day_of(item: &Item) -> Option<String> {
    item.due.as_ref().map(|due| due.date.clone())
}

pub fn is_shown(item: &Item, view: &str, cx: &App) -> bool {
    let me = &Workspace::of(cx).me.user.id;
    let today = || cx.clock().now().date().to_string();
    let open = item.state == "open";
    let to_me = item.assigned_to.as_ref().is_some_and(|to| to.id == *me);
    match view {
        "all" => open || item.state == "done",
        "pending" => item.state == "pending" && (to_me || item.owner.id == *me),
        "overdue" => open && item.overdue,
        "today" => open && day_of(item).is_some_and(|day| day == today()),
        "upcoming" => open && day_of(item).is_some_and(|day| day > today()),
        "undated" => open && item.due.is_none(),
        "assigned" => is_given(item, me),
        "shared" => item.owner.id != *me && item.related.iter().any(|one| one.id == *me),
        "starred" => open && item.starred,
        "done" => item.state == "done",
        _ => false,
    }
}

/// Whether somebody gave it to the person. What is theirs in a project was given to them there.
fn is_given(item: &Item, me: &str) -> bool {
    let by_other = item.assigned_by.as_ref().is_some_and(|by| by.id != me);
    item.assigned_to.as_ref().is_some_and(|to| to.id == me)
        || item.owner.id == me && (is_project(&item.list) || by_other)
}

fn day_word(date: Date, cx: &App) -> String {
    let clock = cx.clock();
    match (date - clock.now().date()).get_days() {
        0 => cx.text("todos.today").into(),
        1 => cx.text("todos.tomorrow").into(),
        -1 => cx.text("todos.yesterday").into(),
        _ => clock.date_of(date),
    }
}
/// `Today`, `Dec 24, 5:00 PM`, for a time as it was written down here.
pub fn day_text(date: Date, time: Option<Time>, cx: &App) -> String {
    let zone = || cx.clock().zone.clone();
    let at = time.and_then(|time| date.to_datetime(time).to_zoned_datetime(zone()).ok());
    match at {
        Some(at) => format!("{} {}", day_word(date, cx), cx.clock().time_of(&at)),
        None => day_word(date, cx),
    }
}
/// A moment as the clock here shows it, wherever the time was chosen.
pub fn here(at: &str, cx: &App) -> Option<ZonedDateTime> {
    let at: Timestamp = at.parse().ok()?;
    Some(cx.clock().at(at.as_millisecond()))
}

/// `Today`, `Dec 24, 5:00 PM`.
pub fn due_text(item: &Item, cx: &App) -> Option<String> {
    let due = item.due.as_ref()?;
    if let Some(at) = due.at.as_deref().and_then(|at| here(at, cx)) {
        return Some(format!(
            "{} {}",
            day_word(at.date(), cx),
            cx.clock().time_of(&at)
        ));
    }
    Some(day_word(due.date.parse().ok()?, cx))
}
/// `Today 9:00 \u{2013} 9:30 AM`: when it is to be done.
pub fn plan_text(item: &Item, cx: &App) -> Option<String> {
    let planned = item.planned.as_ref()?;
    let (start, end) = (here(&planned.start_at, cx)?, here(&planned.end_at, cx)?);
    if start.date() == end.date() {
        let times = cx.clock().times(start.time(), end.time());
        return Some(format!("{} {times}", day_word(start.date(), cx)));
    }
    let [start, end] = [start, end].map(|at| day_text(at.date(), Some(at.time()), cx));
    Some(format!("{start} \u{2013} {end}"))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// A to-do of the person `me` in the list `mine`, with `what` of it changed.
    pub fn item(what: Value) -> Item {
        let mut whole = json!({
            "id": "one", "list": "mine", "owner": {"id": "me"}, "title": "Prepare the launch notes", "state": "open",
            "due": {"date": "2026-12-25"}, "overdue": false, "busy": false, "starred": false, "position": 1,
            "steps": {"total": 0, "done": 0}, "related": [], "membersCanEdit": false,
            "createdBy": {"kind": "person", "id": "me"}, "version": 1, "access": "manage",
            "createdAt": "2026-12-24T00:00:00.000Z", "updatedAt": "2026-12-24T00:00:00.000Z",
        });
        for (name, value) in what.as_object().expect("an object") {
            whole[name] = value.clone();
        }
        serde_json::from_value(whole).expect("a to-do")
    }
    fn list(id: &str, owner: &str, primary: bool) -> List {
        let whole = json!({
            "id": id, "title": id, "owner": {"id": owner}, "primary": primary, "access": "manage", "version": 1,
        });
        serde_json::from_value(whole).expect("a list")
    }

    /// As `inList` of the page.
    #[test]
    fn my_tasks_have_what_is_mine_in_spaces_and_projects() {
        let mine = list("mine", "me", true);
        let project = list("project:launch", "her", false);
        let in_mine = |what: Value| is_in(&item(what), &mine, "me");
        assert!(in_mine(json!({})));
        assert!(in_mine(json!({"list": "project:launch"})));
        assert!(in_mine(json!({"list": "space:team"})));
        let hers = json!({"list": "space:team", "owner": {"id": "her"}});
        assert!(!in_mine(hers.clone()));
        let mut followed = hers;
        followed["following"] = json!(true);
        assert!(in_mine(followed));
        // Another list of the person's own is no part of it.
        assert!(!in_mine(json!({"list": "home"})));
        assert!(!in_mine(json!({"list": "space:"})));
        // It stands in the project all the same, and in nobody else's own list.
        let there = item(json!({"list": "project:launch"}));
        assert!(is_in(&there, &project, "me"));
        assert!(!is_in(&there, &list("hers", "her", true), "me"));
        assert!(!is_in(&there, &list("home", "me", false), "me"));
    }

    /// As `canDelete` of the page.
    #[test]
    fn who_made_it_in_a_project_may_delete_it() {
        let may = |what: Value, of: &str| {
            let project = list("project:launch", of, false);
            may_delete(&item(what), Some(&project), "me")
        };
        assert!(may(json!({}), "her"));
        let mut there = json!({"list": "project:launch", "access": "edit"});
        assert!(may(there.clone(), "her"));
        there["createdBy"] = json!({"kind": "person", "id": "her"});
        assert!(!may(there.clone(), "her"));
        assert!(may(there.clone(), "me"));
        there["access"] = json!("read");
        assert!(!may(there, "me"));
        assert!(!may(json!({"access": "edit"}), "me"));
    }

    #[test]
    fn what_is_mine_in_a_project_was_given_to_me() {
        let given = |what: Value| is_given(&item(what), "me");
        assert!(!given(json!({})));
        assert!(given(json!({"list": "project:launch"})));
        assert!(!given(json!({"list": "space:team"})));
        assert!(given(json!({"assignedBy": {"id": "her"}})));
        assert!(!given(json!({"assignedBy": {"id": "me"}})));
        assert!(given(
            json!({"assignedTo": {"id": "me"}, "owner": {"id": "her"}})
        ));
    }
}
