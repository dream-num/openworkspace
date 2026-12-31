//! What a link in a message leads to: a file or folder of the workspace, another resource of it, or a page outside.
//! Whoever may share a file here says on its card who else in the conversation can open it.

use crate::{
    card::route_of,
    frame, kinds,
    menus::{MenuAt, trigger},
    resource::{self, is_file},
    timeline::Timeline,
    wire::{Post, Room},
};
use gpui::{
    AnyElement, App, Context, IntoElement, ObjectFit, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    menu::{PopupMenu, PopupMenuItem},
};
use ows_api::chat;
use ows_ui::{
    Calls, Named, Paints, Words, open, open_link,
    parts::{
        Parts, Pressed, Worded, column, menu_choice, menu_item, quiet, row, small_button, symbol,
        tiny_button, toast_problem,
    },
    picture::picture,
    share::{Shared, manage},
};
use serde_json::json;

/// Where the workspace keeps the pictures of pages outside. Nothing is ever read from the page itself.
const PREVIEWS: &str = "/workspace-api/chat/link-previews/";
const ROLES: [&str; 3] = ["viewer", "commenter", "editor"];

/// What the chip on a file's card says: who of this conversation may open the file.
fn told(card: &chat::message_get::Card, room: &Room, cx: &App) -> SharedString {
    let grant = card.grant.as_ref();
    if let Some(role) = grant
        .filter(|grant| grant.to == "conversation")
        .and_then(|grant| grant.role.as_ref())
    {
        let place = if room.is_space() {
            "space"
        } else if room.is_direct() {
            "direct"
        } else {
            "group"
        };
        let name = room.name(cx).to_string();
        let id = format!("chat.cardAccess.{place}.{role}");
        return cx.text_with(&id, &[("name", (&name).into())]);
    }
    if let Some(count) = card.cannot_open.filter(|count| *count > 0) {
        return cx.text_with("chat.cardAccess.cannotOpen", &[("count", count.into())]);
    }
    let shared = grant
        .filter(|grant| grant.to == "members")
        .and_then(|grant| grant.count);
    match shared.filter(|count| *count > 0) {
        Some(count) => cx.text_with("chat.cardAccess.sharedWith", &[("count", count.into())]),
        None => cx.text("chat.cardAccess.manage"),
    }
}

/// Whether a link is the way into a meeting by its code. Any other address of one says when it is.
fn is_meeting(card: &chat::message_get::Card, link: &str) -> bool {
    card.kind.as_deref() == Some("meeting") && kinds::is_within(link)
}
/// Opens what a card stands for: a file in the app that shows it, anything else where its address leads.
pub fn follow(card: &chat::message_get::Card, window: &mut Window, cx: &mut App) {
    if is_file(card) && card.target.is_none() {
        let kind = card.kind.as_deref().unwrap_or_default();
        open(route_of(&card.r#ref.id, kind), window, cx);
    } else if let Some(url) = &card.url {
        open_link(url, window, cx);
    }
}

impl Timeline {
    /// The cards of the links in a message.
    pub fn links(&self, post: &Post, window: &mut Window, cx: &mut Context<Self>) -> Parts {
        if let Some(task) = self.task_of(post) {
            return vec![frame::fitted(self.task_card(post, task, cx))];
        }
        // A message that is set as a whole has its links in it.
        let links = post.links.iter().flatten();
        let links = links.filter(|_| post.presented().is_none());
        let (files, links): (Vec<_>, Vec<_>) = links.partition(|card| resource::is_tile(card));
        let files: Parts = files
            .into_iter()
            .map(|card| self.link(post, card, window, cx))
            .collect();
        let mut cards: Parts = vec![];
        if !files.is_empty() {
            let files = resource::side_by_side(files, self.room_for_cards(), None);
            cards.push(files.into_any_element());
        }
        cards.extend(
            links
                .into_iter()
                .map(|card| self.link(post, card, window, cx)),
        );
        cards
    }
    /// What an address outside of the workspace leads to, under everything else a message carries.
    pub fn outside(
        &self,
        post: &Post,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let secret = self.room.encrypted == Some(true) || self.room.kind() == "ephemeral";
        let may = !secret && post.sender.kind != "app" && post.meeting.is_none();
        if let Some(link) = kinds::pasted(&post.text).filter(|_| may) {
            return Some(crate::invitation::draw(&post.id, link, cx));
        }
        let page = post.link_preview.as_ref();
        page.map(|page| preview(page, window, cx))
    }

    pub fn link(
        &self,
        post: &Post,
        card: &chat::message_get::Card,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(format!("link {} {}", post.id, card.r#ref.id));
        if card.state != "ok" {
            let ask = self.ask_for_access(card, cx);
            return resource::shut(card, id, ask, cx);
        }
        if let Some(link) = card.url.clone().filter(|link| is_meeting(card, link)) {
            return crate::invitation::draw(&post.id, link, cx);
        }
        let name = card.name.clone().unwrap_or_default();
        let more = resource::Beside {
            among: resource::is_tile(card) && resource::are_among(post),
            access: self.access(card, post, cx),
            ..Default::default()
        };
        let opened = card.clone();
        let opens = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            follow(&opened, window, cx);
        };
        resource::draw(card, id, format!("link {name}"), more, opens, window, cx)
    }

    /// The one who owns what the person cannot open may be asked for it.
    fn ask_for_access(
        &self,
        card: &chat::message_get::Card,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if card.state != "restricted" || card.can_request_access != Some(true) {
            return None;
        }
        let id = card.r#ref.id.clone();
        let asked = self.busy.contains(&id);
        let label = cx.text(if asked {
            "chat.card.accessRequested"
        } else {
            "chat.card.requestAccess"
        });
        let ask = small_button(SharedString::from(format!("ask {id}")))
            .worded(label)
            .disabled(asked)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.busy.insert(id.clone());
                let input = json!({ "id": id, "role": "viewer" });
                let id = id.clone();
                cx.work_in(
                    window,
                    move |api| api.call_value("drive.access.request", &input),
                    move |this, answer, window, cx| {
                        if let Err(error) = answer {
                            this.busy.remove(&id);
                            toast_problem(&error, window, cx);
                        }
                        cx.notify();
                    },
                );
                cx.notify();
            }))
            .named("request-access");
        Some(ask.into_any_element())
    }

    /// Who of the conversation may open a file, for those who may change it.
    pub fn access(
        &self,
        card: &chat::message_get::Card,
        post: &Post,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let reader = card.reader.as_ref()?;
        if !is_file(card) || card.state != "ok" || self.room.kind() == "self" {
            return None;
        }
        let misses = card.cannot_open.is_some_and(|count| count > 0);
        let label = if reader.can_manage {
            told(card, &self.room, cx)
        } else if reader.can_share && misses {
            cx.text("chat.giveAccess")
        } else {
            return None;
        };
        let (card, message) = (card.clone(), post.id.clone());
        let paint = cx.paint();
        let (measure, at) = trigger();
        let button = tiny_button(SharedString::from(format!("access {}", card.r#ref.id)))
            .h(px(26.))
            .px(px(10.))
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .label(label)
            .child(symbol("keyboard_arrow_down").size(px(14.)))
            .child(measure)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.access_menu(&card, &message, at(), window, cx);
            }))
            .named("card-access");
        Some(button.into_any_element())
    }
    fn access_menu(
        &mut self,
        card: &chat::message_get::Card,
        message: &str,
        at: MenuAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        let grant = card
            .grant
            .as_ref()
            .filter(|grant| grant.to == "conversation");
        let role_now = grant.and_then(|grant| grant.role.clone());
        let why = self.room.may("shareFiles", cx).err();
        let (file, message) = (card.r#ref.id.clone(), message.to_owned());
        let set = |role: Option<&'static str>| {
            let (view, file, message) = (view.clone(), file.clone(), message.clone());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.set_access(&file, &message, role, window, cx)
                });
            }
        };
        let roles = ROLES.map(|role| {
            let label = cx.text(&format!("chat.cardAccess.can.{role}"));
            menu_choice(
                format!("access {role}"),
                label,
                role_now.as_deref() == Some(role),
            )
            .disabled(why.is_some())
            .on_click(set(Some(role)))
        });
        let remove = role_now.is_some().then(|| {
            let label = cx.text(match self.room.kind() {
                "space" => "chat.cardAccess.removeSpace",
                "direct" => "chat.cardAccess.removeDirect",
                _ => "chat.cardAccess.removeGroup",
            });
            menu_item("access remove", "", label).on_click(set(None))
        });
        // What was changed in the dialog is on the card once it closes.
        let (this, told) = (view.clone(), message.clone());
        let kind = card.kind.clone().unwrap_or_default();
        let shared = Shared::new(&card.r#ref.id, kind, card.name.clone().unwrap_or_default());
        let shared = shared.closed(move |window, cx| {
            this.update(cx, |this, cx| this.acted(&told, Ok(()), window, cx));
        });
        let settings = menu_item(
            "access settings",
            "",
            cx.text("chat.cardAccess.openSettings"),
        );
        let settings = settings.on_click(move |_, window, cx| manage(shared.clone(), window, cx));
        let items: Vec<PopupMenuItem> = roles.into_iter().chain(remove).collect();
        let menu = PopupMenu::build(window, cx, move |menu, window, _| {
            let menu = at.fit(menu, window);
            let menu = items.into_iter().fold(menu, PopupMenu::item);
            menu.separator().item(settings)
        });
        self.hold_menu(&message, at, menu, window, cx);
    }
    fn set_access(
        &mut self,
        file: &str,
        message: &str,
        role: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = chat::FileGrantInput {
            conversation: self.room.id.clone(),
            file: Some(file.to_owned()),
            scope: Some("conversation".into()),
            role: role.map(str::to_owned),
            remove: role.is_none().then_some(true),
            ..Default::default()
        };
        let message = message.to_owned();
        cx.call_in::<chat::FileGrant>(window, input, move |this, answer, window, cx| {
            this.acted(&message, answer.map(|_| ()), window, cx);
            // A draft that names the file tells who cannot open it.
            this.book.update(cx, |book, cx| book.read_prepared(cx));
        });
    }
}

/// A page outside, as the workspace saw it when the message was sent.
fn preview(
    page: &chat::message_get::LinkPreview,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> AnyElement {
    let paint = cx.paint();
    let host = page.url.split("//").nth(1).unwrap_or(&page.url);
    let host = host
        .split('/')
        .next()
        .unwrap_or(host)
        .trim_start_matches("www.")
        .to_owned();
    let site = match &page.site_name {
        Some(name) if *name != host => format!("{host} \u{b7} {name}"),
        _ => host,
    };
    let cover = page
        .image_key
        .as_ref()
        .map(|key| format!("{PREVIEWS}{key}"));
    // As wide as the card, and of a high picture what is in its middle.
    let cover = cover.and_then(|path| {
        let shown = picture(&path, window, cx)?;
        let (wide, high) = resource::size_of(&path, window, cx)?;
        let shape = (wide / high).max(374. / 200.);
        // Placed inside a frame of its own: a picture in the flow keeps the height that goes with its width.
        let shown = shown.absolute().size_full().rounded(px(8.));
        let frame = div().relative().w_full().flex_none().aspect_ratio(shape);
        Some(frame.child(shown.object_fit(ObjectFit::Cover)))
    });
    let icon = page
        .favicon_url
        .as_ref()
        .and_then(|icon| picture(icon, window, cx));
    let icon = match icon {
        Some(icon) => icon
            .size(px(16.))
            .flex_none()
            .rounded(px(4.))
            .into_any_element(),
        None => symbol("language").size(px(16.)).into_any_element(),
    };
    let url = page.url.clone();
    let copy = div()
        .flex_none()
        .opacity(0.)
        .group_hover("page", |copy| copy.opacity(1.))
        .child(resource::copy_link(&url, cx));
    let about = page
        .description
        .clone()
        .map(|about| quiet(about, cx).line_clamp(2).text_ellipsis());
    column()
        .id(SharedString::from(format!("page {}", page.url)))
        .group("page")
        .relative()
        .w(px(400.))
        .max_w_full()
        .gap(px(8.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(12.))
        .bg(paint.surface)
        .border_1()
        .border_color(paint.outline_variant)
        .aria_label(page.title.clone())
        .pressed(cx.paint().focus_ring)
        .hover(|card| card.border_color(paint.outline))
        .on_click(move |_, window, cx| open_link(&url, window, cx))
        .child(
            row()
                .gap(px(8.))
                .child(icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(ows_ui::MEDIUM)
                        .child(ows_ui::cut::cut(page.title.clone())),
                )
                .child(copy),
        )
        .children(cover)
        .children(about)
        .child(quiet(site, cx))
        .named(format!("page {}", page.title))
        .into_any_element()
}
