//! What one's own secretary prepared: a reply, a poll or a survey that only the person sees, under the message that
//! asked for it, until they send it or discard it. Everyone sees that the secretary was asked.

use crate::{
    access, links, mention,
    place::RoomPlace,
    resource, rich, text,
    timeline::Timeline,
    wire::{Post, Presentation, Room},
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    popover::{Popover, PopoverState},
};
use ows_api::chat;
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Named, Paints, Words, Workspace, open,
    parts::{
        Parts, Waits, Worded, button, column, glyph, quiet, row, small_button, symbol, tiny_button,
    },
    people,
    tip::Tip,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The action under which a secretary asks for a decision.
const PREPARED: &str = "chat.secretary.prepare";

/// Something a secretary wrote for its owner to decide on.
#[derive(Clone)]
pub struct Prepared {
    request: String,
    /// The secretary's name.
    name: String,
    input: Input,
    text: String,
    /// What the links in it lead to.
    cards: Vec<chat::message_get::Card>,
    /// How many in the conversation cannot open one of them.
    without: Option<i64>,
    /// That the workspace could not say what they lead to.
    unseen: bool,
}
#[derive(Clone, Deserialize)]
struct Input {
    owner: String,
    conversation: String,
    message: String,
    /// Where it goes, by name.
    destination: String,
    thread: Option<String>,
    text: Option<String>,
    preview: Option<String>,
    survey: Option<Value>,
    poll: Option<Choices>,
    post: Option<Presentation>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    options: Vec<String>,
    #[serde(default)]
    anonymous: bool,
    #[serde(default)]
    multiple: bool,
    close_in_minutes: Option<i64>,
}

impl Prepared {
    pub fn room(&self) -> &str {
        &self.input.conversation
    }
    pub fn place(&self) -> RoomPlace {
        let place = RoomPlace::of(self.room());
        let place = place.thread(self.input.thread.as_deref());
        place.message(&self.input.message)
    }
    fn of(request: &Value, me: &str) -> Option<Self> {
        if request["action"] != PREPARED || request["mayDecide"] != true {
            return None;
        }
        let input = Input::deserialize(&request["input"]).ok();
        let input = input.filter(|input| input.owner == me)?;
        let text = if input.survey.is_some() {
            input.preview.clone()
        } else {
            input.text.clone()
        };
        Some(Self {
            request: request["id"].as_str()?.to_owned(),
            name: request["app"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            text: text.filter(|text| !text.trim().is_empty())?,
            input,
            cards: vec![],
            without: None,
            unseen: false,
        })
    }
}

/// Reads what waits for the person, with what its links lead to.
pub fn prepared(api: &Api, me: &str) -> Answer<Vec<Prepared>> {
    let input = json!({ "role": "decider", "inPlace": true, "states": ["waiting"], "limit": 200 });
    let requests = api.call_value("workspace.request.list", &input)?;
    let requests = requests.as_array().into_iter().flatten();
    let mut all: Vec<_> = requests.filter_map(|one| Prepared::of(one, me)).collect();
    let address = api.address().to_string();
    for one in &mut all {
        let places = text::addresses(&one.text).into_iter();
        let urls = places.map(|place| one.text[place].to_owned());
        let urls: Vec<_> = urls.filter(|url| url.starts_with(&address)).collect();
        if one.input.survey.is_some() || one.input.poll.is_some() || urls.is_empty() {
            continue;
        }
        let input = json!({ "urls": urls, "conversation": one.room() });
        match api.call_value("chat.link.resolve", &input) {
            Ok(found) => {
                one.cards = serde_json::from_value(found["cards"].clone()).unwrap_or_default();
                one.without = found["affectedMembers"].as_i64();
            }
            // The whole text is still there to be read, and it says that its files are not.
            Err(_) => one.unseen = true,
        }
    }
    Ok(all)
}

/// How many drafts wait in a conversation, in words, and where the first is.
pub fn waiting_in(room: &str, drafts: &[Prepared], cx: &App) -> Option<(SharedString, RoomPlace)> {
    let here = drafts.iter().filter(|draft| draft.room() == room);
    let here: Vec<_> = here.collect();
    let count = i64::try_from(here.len()).unwrap_or(i64::MAX);
    let words = cx.text_with("chat.secretary.pending", &[("count", count.into())]);
    here.first().map(|first| (words, first.place()))
}

/// The secretary a message speaks to, and its name as it was written.
fn asked(post: &Post) -> Option<(&chat::message_get::Mention, String)> {
    if !post.is_whole() || post.edited.is_some() {
        return None;
    }
    let mut mentions = post.mentions.iter();
    let mention = mentions.find(|mention| mention.secretary == Some(true))?;
    let start = usize::try_from(mention.start).ok()?;
    let end = start + usize::try_from(mention.length).ok()?;
    let from = text::byte_at(&post.text, start)?;
    let to = text::byte_at(&post.text, end)?;
    let name = post.text.get(from..to)?.trim_start_matches('@');
    Some((mention, name.to_owned()))
}

/// Whether the person asked their own secretary with it.
pub fn asks_own(room: &Room, post: &Post, cx: &App) -> bool {
    let own = room.secretary.as_ref().zip(asked(post));
    let own = own.is_some_and(|(own, (mention, _))| own.id == mention.r#ref.id);
    own && post.is_mine(&Workspace::of(cx).me.user.id)
}

/// That a secretary was asked, as everyone sees it among the reactions: its face, and that it has the request. Each
/// says whose secretary it is.
pub fn received(post: &Post, cx: &App) -> Vec<AnyElement> {
    let Some((mention, name)) = asked(post) else {
        return vec![];
    };
    let given = [
        ("name", (&name).into()),
        ("owner", (&post.sender.name).into()),
    ];
    let whose = cx.text_with("chat.secretary.profile", &given[1..]);
    let id = mention.r#ref.id.clone();
    let look = mention.secretary_face.as_ref().map(mention::face);
    let face = {
        let (id, name) = (id, name.clone());
        move |size| people::agent(&id, name.clone(), look.clone(), "idle", size)
    };
    let chip = |place: &'static str, sign: AnyElement, words: SharedString| {
        let paint = cx.paint();
        let button = tiny_button(SharedString::from(format!("{place} button {}", post.id)))
            .rounded(px(12.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .accessibility_label(words.clone())
            .tip(words)
            .child(sign);
        let (name, whose, face) = (name.clone(), whose.clone(), face.clone());
        let profile =
            move |_: &mut PopoverState, _: &mut Window, cx: &mut Context<PopoverState>| {
                let said = column()
                    .min_w_0()
                    .child(div().font_weight(ows_ui::MEDIUM).child(name.clone()))
                    .child(quiet(whose.clone(), cx));
                row()
                    .relative()
                    .gap(px(12.))
                    .max_w(px(260.))
                    .px(px(16.))
                    .py(px(12.))
                    .child(face(36.))
                    .child(said)
                    .named("secretary-profile")
            };
        let popover = Popover::new(SharedString::from(format!("{place} {}", post.id)))
            .anchor(gpui::Anchor::TopCenter)
            .arrow(true)
            .p_0()
            .rounded(px(12.))
            .trigger(button)
            .content(profile);
        let chip = div().relative().child(popover).named(place);
        chip.into_any_element()
    };
    let identity = cx.text_with("chat.secretary.identity", &given);
    let received = cx.text_with("chat.secretary.received", &given);
    vec![
        chip("secretary-face", face(18.).into_any_element(), identity),
        chip(
            "secretary-received",
            "\u{1f44c}".into_any_element(),
            received,
        ),
    ]
}

impl Timeline {
    fn draft_under(&self, post: &Post, cx: &App) -> Option<Prepared> {
        let mine = asks_own(&self.room, post, cx);
        let drafts = self.book.read(cx).prepared.iter();
        let mut here = drafts.filter(|draft| draft.input.message == post.id);
        here.next().filter(|_| mine).cloned()
    }

    /// Lays the messages out again that a draft came to, or went from.
    pub fn drafts_changed(&mut self, cx: &mut Context<Self>) {
        let asking = self.root.iter().chain(self.posts());
        let asking = asking.filter(|post| asked(post).is_some());
        let asking: Vec<_> = asking.map(|post| post.id.clone()).collect();
        for id in asking {
            self.measure(&id, cx);
        }
    }

    /// What the secretary prepared for a message, to be sent or discarded.
    pub fn review(
        &self,
        post: &Post,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let draft = self.draft_under(post, cx)?;
        let paint = cx.paint();
        let input = &draft.input;
        let given = [("destination", (&input.destination).into())];
        let destination = cx.text_with(
            if input.thread.is_some() {
                "chat.secretary.threadDestination"
            } else {
                "chat.secretary.destination"
            },
            &given,
        );
        let presentation = input.post.as_ref();
        let presentation = presentation.filter(|shown| shown.matches(&draft.text, &draft.cards));
        // The whole text stays there as long as one of its links leads to nothing that could be shown.
        let presentation =
            presentation.filter(|_| draft.cards.iter().all(|card| card.state == "ok"));
        // Where the links are all there is, their cards say it.
        let links: Vec<_> = draft
            .cards
            .iter()
            .filter_map(|card| card.url.as_deref())
            .collect();
        let only_links = !links.is_empty() && draft.text.split_whitespace().eq(links);
        let words = if let Some(shown) = presentation {
            let opens = |card: &chat::message_get::Card, window: &mut Window, cx: &mut App| {
                links::follow(card, window, cx);
            };
            let room = self.room_for_cards();
            Some(shown.draw(&draft.request, &draft.cards, room, opens, window, cx))
        } else if only_links {
            None
        } else if input.poll.is_some() || input.survey.is_some() {
            Some(div().child(draft.text.clone()).into_any_element())
        } else {
            // As it will stand in the conversation. It names nobody before it is sent.
            let blocks = text::blocks(&draft.text, &[], false);
            let words = rich::blocks(&draft.request, &blocks, &[], window, cx);
            Some(words.into_any_element())
        };
        let mut lines: Parts = words.into_iter().collect();
        // One that is set as a whole has its links in it.
        let cards = draft.cards.iter().filter(|_| presentation.is_none());
        let cards: Vec<_> = cards
            .map(|card| resource::compact(card, &draft.request, window, cx))
            .collect();
        if !cards.is_empty() {
            let cards = column().gap(px(6.)).my(px(-2.)).children(cards);
            lines.push(cards.into_any_element());
        }
        lines.extend(
            draft
                .unseen
                .then(|| div().child(cx.text("chat.card.error")).into_any_element()),
        );
        lines.extend(self.closed_files(&draft, cx));
        lines.extend(input.poll.iter().map(|poll| choices(poll, cx)));
        let framed = presentation.is_none();
        // A post has a frame of its own, and says above it where it goes.
        let (above, below) = match framed {
            true => (None, Some(quiet(destination, cx).into_any_element())),
            false => (Some(quiet(destination, cx)), None),
        };
        lines.extend(below);
        lines.extend(self.refusal(&post.id, cx));
        let busy = self.busy.contains(&post.id);
        let decide = |decision: &'static str| {
            let (request, post) = (draft.request.clone(), post.id.clone());
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                this.decide_draft(&request, &post, decision, window, cx);
            })
        };
        let send = if input.survey.is_some() {
            "chat.secretary.startSurvey"
        } else if input.poll.is_some() {
            "chat.secretary.startPoll"
        } else {
            "chat.secretary.send"
        };
        let discard = button(SharedString::from(format!("discard {}", draft.request)))
            .ghost()
            .text_color(paint.primary)
            .label(cx.text("chat.secretary.discard"))
            .disabled(busy)
            .on_click(decide("decline"));
        let send = button(SharedString::from(format!("send {}", draft.request)))
            .primary()
            .label(cx.text(send))
            .waits(busy, cx)
            .on_click(decide("approve"));
        let name = div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(draft.name.clone());
        let head = row()
            .flex_wrap()
            .gap(px(8.))
            .child(name)
            .child(quiet(cx.text("chat.secretary.onlyYou"), cx))
            .children(above.map(|above| above.ml_auto()));
        Some(
            column()
                .relative()
                .w(px(if framed { 420. } else { 520. }))
                .max_w_full()
                .gap(px(8.))
                .mt(px(8.))
                // What is set as a card has a frame of its own.
                .when(framed, |review| {
                    review
                        .px(px(16.))
                        .py(px(12.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(paint.outline_variant)
                        .bg(paint.surface)
                })
                .child(head)
                .children(lines)
                .child(
                    row()
                        .justify_end()
                        .gap(px(8.))
                        .child(discard.named("draft-discard"))
                        .child(send.named("draft-send")),
                )
                .child(ows_ui::clear::foot())
                .named("draft-review")
                .into_any_element(),
        )
    }
    /// That some here cannot open a file of the draft, and the way to change it.
    fn closed_files(&self, draft: &Prepared, cx: &mut Context<Self>) -> Option<AnyElement> {
        let closed = |card: &&chat::message_get::Card| {
            let shares = card.reader.as_ref().is_some_and(|reader| reader.can_share);
            let misses = card.cannot_open.is_some_and(|count| count > 0);
            card.state == "ok" && resource::is_file(card) && shares && misses
        };
        let shut = draft.cards.iter().filter(closed);
        let shut: BTreeSet<_> = shut.map(|card| card.r#ref.id.clone()).collect();
        let files = i64::try_from(shut.len()).unwrap_or(i64::MAX);
        let words = match draft.without.filter(|members| *members > 0) {
            Some(members) => cx.text_with(
                "chat.secretary.access",
                &[("members", members.into()), ("files", files.into())],
            ),
            None => cx.text_with("chat.secretary.accessUnknown", &[("files", files.into())]),
        };
        if shut.is_empty() {
            return None;
        }
        let manage = self.room.allows("shareFiles").then(|| {
            let shut: Vec<_> = shut.into_iter().collect();
            let id = format!("manage {}", draft.request);
            crate::frame::quiet_action(id, cx.text("chat.cardAccess.manage"), cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let shared = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                        this.book.update(cx, |book, cx| book.read_prepared(cx));
                    };
                    access::manage(shut.clone(), &this.room, shared, window, cx);
                }))
                .named("manage-access")
        });
        let line = row()
            .relative()
            .flex_wrap()
            .gap(px(6.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(cx.paint().on_surface_variant)
            .child(symbol("lock").size(px(16.)).flex_none())
            .child(div().flex_1().min_w_0().child(words))
            .children(manage)
            .named("draft-access");
        Some(line.into_any_element())
    }
    fn decide_draft(
        &mut self,
        request: &str,
        post: &str,
        decision: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = json!({ "id": request, "decision": decision });
        let post = post.to_owned();
        self.begins(&post, cx);
        cx.work_in(
            window,
            move |api| api.call_value("workspace.request.decide", &input),
            move |this, answer: Answer<Value>, window, cx| {
                if answer.is_ok() && decision == "approve" {
                    this.latest(window, cx);
                }
                this.acted(&post, answer.map(|_| ()), window, cx);
                this.book.update(cx, |book, cx| book.read_prepared(cx));
            },
        );
        cx.notify();
    }

    /// The way to a draft that waits in this conversation and is not in sight.
    pub fn draft_waits(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let drafts = &self.book.read(cx).prepared;
        let away = drafts.iter().filter(|draft| {
            let row = self.row_of(&draft.input.message);
            let bounds = row.and_then(|row| self.list.bounds_for_item(row));
            let seen = self.list.viewport_bounds();
            !bounds.is_some_and(|bounds| bounds.intersects(&seen))
        });
        let away: Vec<_> = away.cloned().collect();
        let (words, place) = waiting_in(&self.room.id, &away, cx)?;
        let button = small_button("draft-waits")
            .worded(words)
            .icon(glyph("checklist"))
            .on_click(cx.listener(move |this, _, window, cx| {
                match place
                    .message
                    .as_deref()
                    .filter(|_| place.thread == this.thread)
                {
                    Some(message) => this.jump(message, window, cx),
                    None => open(place.route(), window, cx),
                }
            }))
            .named("draft-waits");
        Some(button.into_any_element())
    }
}

fn choices(poll: &Choices, cx: &App) -> AnyElement {
    let kind = [
        if poll.anonymous {
            "chat.secretary.anonymous"
        } else {
            "chat.secretary.named"
        },
        if poll.multiple {
            "chat.secretary.multiple"
        } else {
            "chat.secretary.single"
        },
    ];
    let closes = poll
        .close_in_minutes
        .map(|minutes| cx.text_with("chat.secretary.closes", &[("minutes", minutes.into())]));
    let kind = kind.map(|id| cx.text(id)).into_iter().chain(closes);
    let options = poll.options.iter().map(|option| {
        let point = div().w(px(18.)).flex_none().pl(px(4.)).child("\u{2022}");
        let option = div().flex_1().min_w_0().child(option.clone());
        row().items_start().child(point).child(option)
    });
    column()
        .gap(px(8.))
        .child(column().children(options))
        .child(
            row()
                .flex_wrap()
                .gap(px(8.))
                .children(kind.map(|words| quiet(words, cx))),
        )
        .into_any_element()
}

/// The mark in the list of conversations that a draft waits there.
pub fn marker(room: &Room, drafts: &[Prepared], cx: &App) -> Option<AnyElement> {
    let (words, place) = waiting_in(&room.id, drafts, cx)?;
    let mark = div()
        .id(SharedString::from(format!("draft {}", room.id)))
        .relative()
        .flex_none()
        .child(symbol("checklist").size(px(16.)))
        .tip(words)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            open(place.route(), window, cx);
        });
    Some(
        mark.named(format!("draft-in {}", room.name(cx)))
            .into_any_element(),
    )
}
