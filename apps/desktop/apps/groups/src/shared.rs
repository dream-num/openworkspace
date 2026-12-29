//! What the parts of the app share: the names they are written with, and what a person may do in a group.

pub use crate::{
    faces::{picture, portrait},
    group::Detail,
};
pub use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, WeakEntity, Window, div, prelude::*, px,
};
pub use gpui_component::{Disableable, button::ButtonVariants};
pub use ows_api::organization::{
    GroupPreferenceUpdate, GroupPreferenceUpdateInput, GroupPreferenceUpdateOutput as Preference,
    group_get::Group,
    group_topic_get::{Post, Topic},
};
pub use ows_client::{Api, api::Answer};
pub use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    board::{
        Board, Body, Reading, Sheet, also, asking, counted, filling, first, nothing, on, on_one,
        press, press_first, reading, with,
    },
    cards::{Tone, block, block_with, facts, line, lines, note},
    cells::{chip_in, two},
    form::{Choice, Form, Given, Making, choices},
    open,
    parts::{
        Ask, Parts, column, empty, failed, glyph, icon_button, quiet, row, side, side_head,
        side_main, side_row, symbol, toast, toast_problem, waiting, waiting_rows,
    },
    records::Records,
    who::{self, Card},
};
use ows_ui::{cut::cut, people::person};

pub const SUBSCRIPTIONS: [&str; 4] = ["each", "digest", "abridged", "none"];
pub const STATUSES: [&str; 4] = ["open", "in_progress", "resolved", "duplicate"];

/// The place of a group, and of something in it.
pub fn place(id: &str) -> Route {
    Route::of(["groups", id])
}
pub fn inside(id: &str, part: &str) -> Route {
    Route::of(["groups", id, part])
}

pub fn when(ms: f64, cx: &App) -> SharedString {
    cx.long(ms as i64)
}
pub fn day(ms: f64, cx: &App) -> SharedString {
    cx.clock().date(ms as i64).into()
}

/// What the person chose for a group: a star, how its mail reaches them, and the conversations they starred.
pub fn preference(group: &Group) -> Preference {
    let given = group.preference.clone();
    given
        .and_then(|given| serde_json::from_value(given).ok())
        .unwrap_or_default()
}
pub fn subscription(group: &Group) -> String {
    preference(group)
        .subscription
        .unwrap_or_else(|| "each".into())
}
/// Whether the group's mail reaches the person, and so whether there is something to subscribe to.
pub fn is_mailed(group: &Group) -> bool {
    group.is_member && group.email.is_some() && group.settings.distribution_enabled == Some(true)
}

/// Somebody of a group, as the page's `GroupPerson`: the face and the name are one thing that opens their card. Who only
/// writes to its address is nobody the workspace knows, and has none.
pub fn somebody(
    (id, name): (&str, &str),
    size: f32,
    under: Option<String>,
    cx: &App,
) -> AnyElement {
    let under = under.filter(|under| !under.is_empty());
    let picture = picture(id, cx);
    let face = person(id, name.to_owned(), picture.clone(), size, cx).plain();
    let words = px(if size < 28. { 13. } else { 14. });
    let called = || {
        let name = div().min_w_0().truncate().child(cut(name.to_owned()));
        name.text_size(words).font_weight(MEDIUM)
    };
    let line = row().min_w_0().gap(px(if size < 28. { 6. } else { 10. }));
    if id.is_empty() || id.starts_with("external:") {
        let under = under.map(|under| quiet(under, cx).text_size(px(12.)).truncate());
        let words = column().min_w_0().child(called()).children(under);
        return line.child(face).child(words).into_any_element();
    }
    let card = Card::person(id, name).picture(picture);
    let Some(under) = under else {
        let ink = cx.paint().primary;
        let called = called().group_hover("somebody", move |name| name.underline().text_color(ink));
        let line = line.group("somebody").child(face).child(called);
        let known = who::known("somebody", card, line);
        let known = row().relative().min_w_0().child(known);
        return known.named(format!("who {name}")).into_any_element();
    };
    line.child(who::known("face", card.clone(), face))
        .child(
            column()
                .min_w_0()
                .child(
                    row()
                        .min_w_0()
                        .font_weight(MEDIUM)
                        .child(who::name("name", card, cx)),
                )
                .child(quiet(under, cx).text_size(px(12.)).truncate()),
        )
        .into_any_element()
}
/// The picture of a group, which opens its card. The name beside it leads to the group.
pub fn preview(group: &Group, cx: &App) -> who::Known {
    let card = Card::group(&group.id, &group.name).picture(group.picture.clone());
    who::known("portrait", card, portrait(group, 32., cx))
}

/// What a person may do in a group. The server decides; this is what is offered.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rights {
    pub owns: bool,
    pub manages: bool,
    pub reads: bool,
    pub posts: bool,
    /// Whether its members come from elsewhere, so that nobody joins, leaves, or is added.
    pub fixed: bool,
}
impl Rights {
    pub fn of(group: &Group, cx: &App) -> Self {
        Self::new(group, Workspace::of(cx).me.administers())
    }
    pub fn new(group: &Group, administers: bool) -> Self {
        let role = group.my_role.as_deref();
        let owns = administers || role == Some("owner");
        let manages = owns || role == Some("manager");
        let within = |policy: Option<&str>| match policy {
            Some("anyone" | "organization") => true,
            Some("managers") => manages,
            Some("members") => group.is_member,
            _ => owns,
        };
        Self {
            owns,
            manages,
            reads: owns || within(group.settings.archive_visibility.as_deref()),
            posts: owns || within(group.settings.post_policy.as_deref()),
            fixed: group.automatic == Some(true) || group.membership_locked,
        }
    }
}

/// The group whose page a part of it stands on, once it is read.
pub fn group_of(board: &WeakEntity<Board<Detail>>, cx: &App) -> Option<Group> {
    let board = board.upgrade()?;
    board.read(cx).read.ready().cloned()
}
/// Something in a part of the page changed: the group is read again, and with it all its parts.
pub fn touch(board: &WeakEntity<Board<Detail>>, cx: &mut App) {
    let board = board.clone();
    cx.defer(move |cx| {
        let _ = board.update(cx, |board, cx| board.touched(cx));
    });
}

/// Changes what the person chose for a group.
pub fn prefer(
    api: &Api,
    id: &str,
    change: impl FnOnce(&mut GroupPreferenceUpdateInput),
) -> Answer<Preference> {
    let mut input = GroupPreferenceUpdateInput {
        id: id.to_owned(),
        ..Default::default()
    };
    change(&mut input);
    api.call::<GroupPreferenceUpdate>(&input)
}

pub fn status_text(status: &str, cx: &App) -> SharedString {
    cx.text(&format!("groups.status.{status}"))
}
pub fn status_icon(status: &str) -> &'static str {
    match status {
        "in_progress" => "schedule",
        "resolved" => "check_circle",
        "duplicate" => "content_copy",
        _ => "move_to_inbox",
    }
}
/// What stands beside a message that is not there for all: waiting, or refused.
pub fn moderation_chip(state: &str, cx: &App) -> Option<AnyElement> {
    let tone = match state {
        "approved" => return None,
        "pending" => Tone::Look,
        _ => Tone::Bad,
    };
    Some(chip_in(
        cx.text(&format!("groups.moderation.{state}")),
        tone,
        cx,
    ))
}

#[cfg(test)]
mod tests {
    use super::{Group, Rights};

    fn group(role: Option<&str>, archive: &str) -> Group {
        let mut group = Group {
            is_member: role.is_some(),
            my_role: role.map(str::to_owned),
            ..Default::default()
        };
        group.settings.archive_visibility = Some(archive.to_owned());
        group.settings.post_policy = Some("managers".to_owned());
        group
    }

    #[test]
    fn a_member_reads_and_a_manager_writes() {
        let member = Rights::new(&group(Some("member"), "members"), false);
        assert!(member.reads && !member.posts && !member.manages);
        let manager = Rights::new(&group(Some("manager"), "owners_only"), false);
        assert!(!manager.reads && manager.posts && !manager.owns);
        let outside = Rights::new(&group(None, "members"), false);
        assert!(!outside.reads && !outside.posts);
        assert!(Rights::new(&group(None, "owners_only"), true).reads);
    }
}
