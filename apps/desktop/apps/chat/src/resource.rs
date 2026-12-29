//! The card of a file or of another thing of the workspace, as a message carries it: what it is called, how it looks,
//! whose it is and what happened in it since the person saw it last. It has the measures of the page's
//! (`platform/client-core/src/resource-card.css`).

use crate::{dated, wire::Post};
use gpui::{
    AnyElement, App, AvailableSpace, ClickEvent, Div, Hsla, Img, IntoElement, ObjectFit,
    ParentElement, Pixels, SharedString, Styled, Window, div, prelude::*, px,
};
use ows_api::chat::message_get::Card;
use ows_ui::{
    Named, Paints, Route, Sides, Words, Workspace, beside,
    look::over,
    parts::{Parts, column, large, quiet, row, sized, symbol, tiny_icon_button, toast},
    people,
    picture::picture,
    pieces::{app_color, app_symbol, mark},
    route,
};

/// How wide a card is that stands alone, and how high the picture in it.
const WIDE: f32 = 440.;
const HIGH: f32 = 280.;
/// Several cards share a line as wide as this, none of them narrower than that.
pub const LINE: f32 = 896.;
const NARROW: f32 = 210.;
const GAP: f32 = 8.;
const LOW: f32 = 160.;

/// What a person can do on a card, and what they read on it beside what every card says.
#[derive(Default)]
pub struct Beside {
    /// It is one of several, which stand side by side.
    pub among: bool,
    /// Who of the conversation may open it, at the end of the line about its owner.
    pub access: Option<AnyElement>,
    /// Under the head of a recording: what plays it.
    pub player: Option<AnyElement>,
    /// Under everything else, such as that a model made something in it.
    pub notes: Parts,
    /// In the head, seen while the pointer is on the card.
    pub tools: Parts,
    /// At the end of the head: how large a file is.
    pub size: Option<SharedString>,
}

/// Whether a card stands for something in Drive: a file, a folder, or a place inside of a document.
pub fn is_file(card: &Card) -> bool {
    let kind = &card.r#ref.r#type;
    kind.starts_with("drive.") || kind == "office.link"
}
/// Whether a card stands beside others of its kind. A site and a form are shown as files are, with their pictures.
pub fn is_tile(card: &Card) -> bool {
    is_file(card) || card.state == "ok" && has_own_cover(card)
}
/// Sites and forms draw their own pictures, whatever Drive has of them.
fn has_own_cover(card: &Card) -> bool {
    matches!(card.kind.as_deref(), Some("site" | "form"))
}

/// The icon of a thing and its color, by what it is and, where it was uploaded, by what its name ends in.
fn look(card: &Card, name: &str, cx: &App) -> (&'static str, Hsla) {
    let module = card.r#ref.r#type.split('.').next().unwrap_or_default();
    let kind = card.kind.as_deref().unwrap_or_default();
    let of = |app: &str| (app_symbol(app), app_color(app));
    match kind {
        "doc" | "smartdoc" | "sheet" | "slide" | "base" | "board" | "pdf" | "form" | "site"
        | "folder" => ows_ui::kind::look(kind, cx),
        "meeting" | "call" => of("meet"),
        "message" | "conversation" | "thread" => of("chat"),
        "task" | "todo" => of("tasks"),
        "event" => of("calendar"),
        _ if is_file(card) => ows_ui::kind::look(ows_ui::kind::of("", name), cx),
        _ => of(module),
    }
}

/// The frame every card has, and the room it takes among others.
pub fn frame(id: SharedString, among: bool, cx: &App) -> gpui::Stateful<Div> {
    let paint = cx.paint();
    column()
        .id(id)
        .group(CARD)
        .relative()
        .map(|card| match among {
            true => card.w_full(),
            false => card.w(px(WIDE)).max_w_full(),
        })
        .bg(paint.surface)
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
}
/// What the parts of a card that appear under the pointer listen to.
const CARD: &str = "resource";
/// How many cards that need so much share a line of this width. They stay as wide as the others where a line is not full.
pub fn columns(cards: usize, room: Pixels, need: f32) -> usize {
    let fit = (f32::from(room) + GAP) / (need + GAP);
    (fit as usize).clamp(1, cards.max(1))
}
/// Cards in columns of one width, in the room there is.
pub fn side_by_side(cards: Parts, room: Pixels, columns: Option<usize>) -> Div {
    let columns = columns
        .unwrap_or(usize::MAX)
        .min(self::columns(cards.len(), room, NARROW));
    let gaps = GAP * (columns - 1) as f32;
    let wide = (f32::from(room) - gaps) / columns as f32;
    let wide = px(if columns == 1 {
        wide.min(WIDE)
    } else {
        wide.floor()
    });
    let cards = cards
        .into_iter()
        .map(|card| div().flex_none().w(wide).child(card));
    row()
        // One alone is as wide as itself, so that it stands at the end of the line under one's own words.
        .w(if columns == 1 { wide } else { room })
        .max_w_full()
        .flex_wrap()
        .items_start()
        .gap(px(GAP))
        .children(cards)
}

/// A card of something the person can open. `named` is what a program finds it by.
pub fn draw(
    card: &Card,
    id: SharedString,
    named: String,
    more: Beside,
    opens: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let paint = cx.paint();
    let name = SharedString::from(card.name.clone().unwrap_or_default());
    let (icon, color) = look(card, &name, cx);
    let well = well(card, (icon, color), more.among, window, cx);
    let bare = well.is_none();
    let title = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(ows_ui::MEDIUM)
        .text_color(paint.on_surface)
        .group_hover(CARD, |title| title.underline())
        .child(ows_ui::cut::cut(name));
    let copy = card.url.clone().map(|url| copy_link(&url, cx));
    let tools: Parts = more.tools.into_iter().chain(copy).collect();
    // They lie over the end of the line, so that the name has the room until they appear and does not move then.
    let covers = !tools.is_empty();
    let tools = covers.then(|| {
        row()
            .absolute()
            .top(px(8.))
            .ends_at(px(12.))
            .ps(px(6.))
            .gap(px(2.))
            .bg(paint.surface)
            .opacity(0.)
            .group_hover(CARD, |tools| tools.opacity(1.))
            .children(tools)
    });
    let head = row()
        .relative()
        .gap(px(10.))
        .px(px(12.))
        .py(px(10.))
        .child(ows_ui::pieces::mark(icon, color, 20., cx))
        .child(title)
        // What has a picture shows how much there is by it.
        .children(
            more.size
                .filter(|_| bare)
                .map(|size| quiet(size, cx).flex_none())
                .map(|size| match covers {
                    true => size.group_hover(CARD, |size| size.opacity(0.)),
                    false => size,
                }),
        )
        .children(tools);
    if dated::is_dated(card) {
        return frame(id, more.among, cx)
            .cursor_pointer()
            .hover(|card| card.border_color(paint.outline))
            .on_click(opens)
            .child(head)
            .child(dated::body(card, cx))
            .named(named)
            .into_any_element();
    }
    let mut lines: Parts = owner(card, more.access, cx).into_iter().collect();
    // It speaks of a file, which a message and a task are not.
    lines.extend(activity(card, cx).filter(|_| is_tile(card)));
    lines.extend(more.notes);
    let about = (!lines.is_empty()).then(|| {
        column()
            .gap(px(6.))
            .px(px(12.))
            .pt(px(if bare { 0. } else { 10. }))
            .pb(px(12.))
            .children(lines)
    });
    frame(id, more.among, cx)
        .cursor_pointer()
        .hover(|card| card.border_color(paint.outline))
        .on_click(opens)
        .child(head)
        .children(well)
        .children(more.player)
        .children(about)
        .children(summarize(card, cx))
        .named(named)
        .into_any_element()
}

/// The first page of a document, or its icon on a quiet ground while there is no picture of it.
fn well(
    card: &Card,
    (icon, color): (&str, Hsla),
    among: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let paint = cx.paint();
    cover_of(card)?;
    let whole = card.cover.as_ref().and_then(|cover| cover.whole) == Some(true);
    let whole = whole || among && card.kind.as_deref() == Some("sheet");
    let shown = drawn_cover(card, whole, window, cx)
        .unwrap_or_else(|| unpictured(card, (icon, color), 56., cx));
    let well = div()
        .h(px(if among { LOW } else { HIGH }))
        .mx(px(12.))
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface_container)
        .overflow_hidden()
        .child(shown);
    Some(well.into_any_element())
}

/// The picture of a card, as wide as its place, or its icon in the middle while there is none. The top of a page says
/// more than its middle: what does not fit is cut off below.
pub fn cover_or_sign(card: &Card, sign: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    drawn_cover(card, false, window, cx).unwrap_or_else(|| {
        let (icon, color) = look(card, card.name.as_deref().unwrap_or_default(), cx);
        unpictured(card, (icon, color), sign, cx)
    })
}
/// A file that has no picture yet: its icon, faint on its paper, which is white by night too. A file that was brought
/// here says of which format it is.
fn unpictured(card: &Card, (icon, color): (&str, Hsla), size: f32, cx: &App) -> AnyElement {
    let ground = column().size_full().items_center().justify_center();
    if icon.starts_with("file-") {
        let name = card.name.as_deref().unwrap_or_default();
        let format = name
            .rsplit_once('.')
            .map(|(_, format)| format.to_uppercase());
        let room = size > 40.;
        return ground
            .gap(px(8.))
            .bg(cx.paint().surface_container_low)
            .child(mark(icon, color, size.min(40.), cx))
            .children(
                format
                    .filter(|_| room)
                    .map(|format| quiet(format, cx).font_weight(ows_ui::MEDIUM)),
            )
            .into_any_element();
    }
    let sign = sized(icon, size).flex_none();
    ground
        .bg(gpui::white())
        .child(sign.text_color(over(color, 0.55, gpui::white())))
        .into_any_element()
}
/// Where the picture of a card is, if there may be one. It can show a draft that nobody published, which is not for
/// whoever may only look at the thing.
pub fn cover_of(card: &Card) -> Option<String> {
    let details = card.details.as_ref();
    let draft = details.is_some_and(|details| details["published"] == false);
    let reader = card.reader.as_ref().map(|reader| reader.role.as_str());
    if draft && reader == Some("viewer") {
        return None;
    }
    let at = |file: &str, saved: i64| {
        let file = route::encode(file);
        format!("/workspace-api/files/{file}/cover?v={saved}")
    };
    if let Some(cover) = &card.cover {
        let saved = cover.saved_at.unwrap_or_default();
        let image = cover.image.clone();
        return Some(image.unwrap_or_else(|| at(&card.r#ref.id, saved)));
    }
    let own = details.filter(|_| has_own_cover(card))?;
    let saved = card.activity.as_ref().map_or(0, |at| at.saved_at);
    Some(at(own["coverFileId"].as_str()?, saved))
}
fn drawn_cover(card: &Card, whole: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let path = cover_of(card)?;
    let shown = picture(&path, window, cx)?;
    Some(match whole {
        true => shown
            .size_full()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        false => {
            let (wide, high) = size_of(&path, window, cx)?;
            let place = div().w_full().flex_none().aspect_ratio(wide / high);
            // The frame around it cuts its corners off straight.
            let shown = shown.size_full().rounded_t(px(7.));
            place.child(shown).into_any_element()
        }
    })
}
/// How large a picture is by itself. Only the drawn one knows: a frame that is given a largest size alone keeps empty
/// bands beside it.
pub fn size_of(path: &str, window: &mut Window, cx: &mut App) -> Option<(f32, f32)> {
    size_of_drawn(picture(path, window, cx)?, window, cx)
}
/// The same for a picture that is there.
pub fn size_of_drawn(drawn: Img, window: &mut Window, cx: &mut App) -> Option<(f32, f32)> {
    let mut drawn = drawn.into_any_element();
    let size = drawn.layout_as_root(AvailableSpace::min_size(), window, cx);
    let (wide, high) = (f32::from(size.width), f32::from(size.height));
    (wide >= 1. && high >= 1.).then_some((wide, high))
}
/// The icon of what a card stands for, in its color.
pub fn icon(card: &Card, size: f32, cx: &App) -> AnyElement {
    let (icon, color) = look(card, card.name.as_deref().unwrap_or_default(), cx);
    mark(icon, color, size, cx)
}

/// Whose it is, what the person may do with it, and who else can open it.
fn owner(card: &Card, access: Option<AnyElement>, cx: &App) -> Option<AnyElement> {
    let owner = card.owner.as_ref();
    let owner = owner.filter(|owner| owner.is_caller || !owner.name.is_empty());
    if owner.is_none() && access.is_none() {
        return None;
    }
    let words = owner.map(|owner| {
        if owner.is_caller {
            return cx.text("chat.card.ownerYou");
        }
        let name = cx.text_with("chat.card.ownerOther", &[("name", (&owner.name).into())]);
        let role = card.reader.as_ref().map(|reader| &reader.role);
        let role = role.and_then(|role| cx.language().text_if(&format!("chat.card.role.{role}")));
        match role {
            Some(role) => format!("{name} \u{b7} {role}").into(),
            None => name,
        }
    });
    let face = owner.map(|owner| {
        let (name, picture) = (owner.name.clone(), owner.avatar.clone());
        people::person(&owner.id, name, picture, 20., cx)
    });
    // Beside a narrow card's owner there is no room for the control: it goes under it.
    let line = row()
        .min_w_0()
        .flex_wrap()
        .gap_x(px(8.))
        .gap_y(px(6.))
        .children(words.map(|words| {
            row()
                .flex_auto()
                .min_w(px(120.))
                .gap(px(8.))
                .children(face)
                .child(quiet(words, cx).flex_1().min_w_0())
        }))
        .children(access);
    Some(line.into_any_element())
}

/// What happened in it since the person opened it.
fn activity(card: &Card, cx: &App) -> Option<AnyElement> {
    let activity = card.activity.as_ref().filter(|at| at.saved_at > 0)?;
    let words = match (activity.opened_at, &activity.last_editor_name) {
        (None, _) => cx.text("chat.card.activity.neverOpened"),
        (Some(opened), _) if activity.saved_at <= opened => cx.text("chat.card.activity.noChanges"),
        (Some(_), Some(name)) => {
            cx.text_with("chat.card.activity.editedBy", &[("name", name.into())])
        }
        (Some(_), None) => cx.text("chat.card.activity.edited"),
    };
    let icon = symbol("history")
        .size(px(16.))
        .flex_none()
        .mx(px(2.))
        .text_color(cx.paint().on_surface_variant);
    let line = row().min_w_0().gap(px(8.)).child(icon);
    let line = line.child(quiet(words, cx).min_w_0().truncate());
    Some(line.into_any_element())
}

/// Brings the file to the assistant, with the question what stands in it. The person sends it there.
fn summarize(card: &Card, cx: &App) -> Option<AnyElement> {
    if card.summarize != Some(true) || !Workspace::of(cx).has("copilot") {
        return None;
    }
    let paint = cx.paint();
    let words = cx.text("chat.card.summarizeFile");
    let place = Route::of(["copilot"])
        .with("new", "1")
        .with("file", card.r#ref.id.clone())
        .with("prompt", words.to_string());
    let button = row()
        .id(SharedString::from(format!("summarize {}", card.r#ref.id)))
        .role(gpui::Role::Button)
        .aria_label(words.clone())
        .tab_index(0)
        .relative()
        .h(px(32.))
        .px(px(14.))
        .gap(px(8.))
        .rounded(px(16.))
        .bg(paint.secondary_container)
        .text_color(paint.on_secondary_container)
        .text_size(px(13.))
        .font_weight(ows_ui::MEDIUM)
        .cursor_pointer()
        .hover(|button| button.opacity(0.85))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            beside::ask(place.clone(), window, cx);
        })
        .child(ows_ui::pieces::star(16.))
        .says(words)
        .named(format!(
            "summarize {}",
            card.name.as_deref().unwrap_or_default()
        ));
    let foot = row().px(px(12.)).pb(px(12.)).child(button);
    Some(foot.into_any_element())
}

/// The card in a line of its own height, where several are only named: in a draft, or in a list.
pub fn compact(card: &Card, of: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let paint = cx.paint();
    let id = SharedString::from(format!("{of} {}", card.r#ref.id));
    if card.state != "ok" {
        return shut_in(card, id, None, false, cx);
    }
    let name = card.name.clone().unwrap_or_default();
    let cover = cover_of(card).map(|_| {
        div()
            .flex_none()
            .w(px(88.))
            .h(px(54.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container)
            .child(cover_or_sign(card, 25., window, cx))
    });
    let title = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_weight(ows_ui::MEDIUM)
        .text_color(paint.on_surface)
        .group_hover(CARD, |title| title.underline())
        .child(ows_ui::cut::cut(name.clone()));
    let away = symbol("open_in_new").size(px(16.)).flex_none();
    let opened = card.clone();
    frame(id, true, cx)
        .flex_row()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(6.))
        .cursor_pointer()
        .hover(|card| card.border_color(paint.outline))
        .on_click(move |_, window, cx| crate::links::follow(&opened, window, cx))
        .children(cover)
        .child(icon(card, 20., cx))
        .child(title)
        .child(away.text_color(paint.on_surface_variant))
        .children(card.url.as_ref().map(|url| copy_link(url, cx)))
        .named(format!("link {name}"))
        .into_any_element()
}

/// Copies where something is.
pub fn copy_link(url: &str, cx: &App) -> AnyElement {
    let link = url.to_owned();
    let label = cx.text("chat.copyLink");
    tiny_icon_button(
        SharedString::from(format!("copy {url}")),
        "content_copy",
        label,
    )
    .on_click(move |_, window, cx| {
        cx.stop_propagation();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(link.clone()));
        toast(cx.text("chat.linkCopied"), window, cx);
    })
    .into_any_element()
}

/// The card of something the person cannot open, or that is gone: what is so, and what they can do about it.
pub fn shut(card: &Card, id: SharedString, ask: Option<AnyElement>, cx: &App) -> AnyElement {
    shut_in(card, id, ask, true, cx)
}
fn shut_in(
    card: &Card,
    id: SharedString,
    ask: Option<AnyElement>,
    pictured: bool,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let (icon, words) = match (card.state.as_str(), &card.name) {
        ("restricted", _) => ("lock", cx.text("chat.card.restricted")),
        ("trashed", Some(name)) => (
            "delete",
            cx.text_with("chat.card.trashed", &[("name", name.into())]),
        ),
        ("trashed", None) => ("delete", cx.text("chat.card.trashedUnnamed")),
        _ => ("draft", cx.text("chat.card.deleted")),
    };
    let line = row()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .text_size(px(13.))
        .text_color(paint.on_surface_variant)
        .child(symbol(icon).size(px(20.)).flex_none())
        .child(div().flex_1().min_w_0().says(words))
        .children(ask);
    // It looks like a file all the same, one that is shut.
    let cover = (pictured && card.state == "restricted" && is_file(card)).then(|| {
        row()
            .h(px(120.))
            .justify_center()
            .rounded_t(px(11.))
            .bg(paint.surface_container)
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(large("lock").size(px(48.)))
            .text_color(paint.on_surface_variant)
    });
    frame(id, false, cx)
        .children(cover)
        .child(line)
        .named("link closed")
        .into_any_element()
}

/// Whether the cards of a message stand side by side: several files do, on one line as long as they fit.
pub fn are_among(post: &Post) -> bool {
    let links = post.links.iter().flatten().filter(|card| is_tile(card));
    let files = post.files.iter();
    let files = files.filter(|file| crate::card::picture_of(file).is_none());
    links.count() + files.count() > 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn card(kind: &str, more: Value) -> Card {
        let mut card = json!({ "ref": { "workspace": "w", "type": format!("{kind}s.{kind}"), "id": "one" }, "state": "ok",
            "kind": kind, "activity": { "savedAt": 7 }, "reader": { "role": "viewer", "canShare": false, "canManage": false } });
        for (name, value) in more.as_object().into_iter().flatten() {
            card[name] = value.clone();
        }
        serde_json::from_value(card).unwrap()
    }

    #[test]
    fn as_many_cards_share_a_line_as_have_room() {
        assert_eq!(
            [1, 2, 3, 4, 9].map(|cards| columns(cards, px(LINE), NARROW)),
            [1, 2, 3, 4, 4]
        );
        assert_eq!(columns(4, px(860.), NARROW), 3);
        assert_eq!(
            columns(4, px(340.), NARROW),
            1,
            "a thread has one beside the other nowhere"
        );
        assert_eq!(columns(0, px(LINE), NARROW), 1);
    }

    #[test]
    fn a_place_inside_of_a_document_is_a_file_too() {
        let mut one = Card::default();
        for (kind, file) in [
            ("drive.file", true),
            ("drive.folder", true),
            ("office.link", true),
            ("calendar.event", false),
        ] {
            one.r#ref.r#type = kind.into();
            assert_eq!(is_file(&one), file, "{kind}");
        }
    }

    #[test]
    fn a_site_and_a_form_have_covers_of_their_own() {
        let own = json!({ "details": { "coverFileId": "two", "published": true } });
        for kind in ["site", "form"] {
            let shown = card(kind, own.clone());
            assert!(is_tile(&shown));
            let path = cover_of(&shown);
            assert_eq!(path.as_deref(), Some("/workspace-api/files/two/cover?v=7"));
        }
        assert_eq!(cover_of(&card("task", own)), None);
        assert!(!is_tile(&card("site", json!({ "state": "restricted" }))));
    }

    #[test]
    fn a_reader_does_not_see_a_draft() {
        let draft = json!({ "coverFileId": "two", "published": false });
        let read = card("site", json!({ "details": draft }));
        assert_eq!(cover_of(&read), None);
        let reader = json!({ "role": "editor", "canShare": true, "canManage": false });
        let written = card("site", json!({ "details": draft, "reader": reader }));
        assert!(cover_of(&written).is_some());
    }
}
