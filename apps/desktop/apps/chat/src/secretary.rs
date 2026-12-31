//! What one's own secretary prepared: a reply, a poll or a survey that only the person sees, under the message that
//! asked for it, until they send it or discard it. Everyone sees that the secretary was asked.

use crate::{
    access,
    at_work::Doing,
    links, mention,
    place::RoomPlace,
    resource, rich, text,
    timeline::Timeline,
    wire::{Post, Presentation, Room},
};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement,
    Role, SharedString, Styled, Subscription, Task, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::TextareaState,
    popover::{Popover, PopoverState},
};
use ows_api::chat;
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words, Workspace, open,
    parts::{
        Off, Parts, Pressed, Waits, Worded, area, bare, button, column, glyph, quiet, row,
        small_button, symbol, tiny_button,
    },
    people::{self, Owner},
    program,
    texts::Given,
    tip::Tip,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    rc::Rc,
    time::{Duration, Instant},
};

/// The action under which a secretary asks for a decision.
const PREPARED: &str = "chat.secretary.prepare";
const QUESTION: &str = "chat.secretary.question";
const CONTINUE: &str = "chat.secretary.continue\n";

/// Something a secretary wrote for its owner to decide on.
#[derive(Clone)]
pub struct Prepared {
    request: String,
    question: bool,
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
    control: Option<String>,
    #[serde(default, rename = "controlOnly")]
    control_only: bool,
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

/// Keep the owner's unsent words and any form across list redraws, only for the pending review.
pub struct Reply {
    field: Entity<TextareaState>,
    control: Option<AnyView>,
    _changed: Subscription,
}

impl Reply {
    fn new(
        post: String,
        source: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Timeline>,
    ) -> Self {
        let hint = cx.text("chat.secretary.feedback");
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(hint)
                .auto_grow(2, 6)
        });
        let changed = cx.observe(&field, move |this, _, cx| this.measure(&post, cx));
        let control = source.and_then(|source| {
            let draw = program::control()?;
            let field = field.clone();
            let filled = RefCell::new((String::new(), String::new()));
            let insert: program::Insert = Rc::new(move |text, window, cx| {
                field.update(cx, |field, cx| {
                    let typed = field.value();
                    let (prefix, last) = &mut *filled.borrow_mut();
                    if typed.as_ref() != last.as_str() {
                        *prefix = typed.trim_end().to_owned();
                    }
                    let value = if prefix.is_empty() {
                        text.to_owned()
                    } else {
                        format!("{prefix}\n{text}")
                    };
                    last.clone_from(&value);
                    let end = value.len();
                    field.set_value(value, window, cx);
                    field.set_selected_range(end..end, cx);
                    field.focus(window, cx);
                });
            });
            draw(source, insert, window, cx)
        });
        Self {
            field,
            control,
            _changed: changed,
        }
    }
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
        let question = request["action"] == QUESTION;
        if (!question && request["action"] != PREPARED) || request["mayDecide"] != true {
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
            question,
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
        if one.question || one.input.survey.is_some() || one.input.poll.is_some() || urls.is_empty()
        {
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
    let label = if here.iter().any(|draft| draft.question) {
        "chat.secretary.waiting"
    } else {
        "chat.secretary.pending"
    };
    let words = cx.text_with(label, &[("count", count.into())]);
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

/// How a secretary answers a mention, as everyone sees it among the reactions: its face and a sign once it has taken it
/// up, each of which says whose it is, and dots while it is at it. For the person who asked, the dots open what it does.
pub fn received(timeline: &Timeline, post: &Post, cx: &mut Context<Timeline>) -> Vec<AnyElement> {
    let Some((mention, name)) = asked(post) else {
        return vec![];
    };
    let stands = post.message.secretary.as_deref();
    if stands == Some("asked") {
        return vec![];
    }
    let owner = Owner::person(&post.sender.id, &post.sender.name);
    let owner = owner.with(post.sender.picture.clone(), None);
    let given = [
        ("name", (&name).into()),
        ("owner", (&post.sender.name).into()),
    ];
    let whose = cx.text_with("chat.secretary.profile", &given[1..]);
    let id = mention.r#ref.id.clone();
    let look = mention.secretary_face.as_ref().map(mention::face);
    let face = {
        let (id, name) = (id, name.clone());
        move |size| {
            let face = people::agent(&id, name.clone(), look.clone(), "idle", size);
            face.owned(owner.clone())
        }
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
                    .child(div().font_weight(ows_ui::MEDIUM).says(name.clone()))
                    .child(quiet(whose.clone(), cx));
                row()
                    .relative()
                    .gap(px(12.))
                    .max_w(px(260.))
                    .px(px(16.))
                    .py(px(12.))
                    .child(face(36.).still())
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
    let sign = "\u{1f44c}".into_any_element();
    let mut chips = vec![
        chip(
            "secretary-face",
            face(18.).rests().into_any_element(),
            identity,
        ),
        chip("secretary-received", sign, received),
    ];
    let works = cx.text_with("chat.secretary.working", &given);
    chips.extend(match timeline.work_for(post, cx) {
        Some(work) => progress(post, &work, &given, cx),
        None => (stands == Some("working")).then(|| {
            let paint = cx.paint();
            row()
                .id(SharedString::from(format!("secretary-works {}", post.id)))
                .relative()
                .role(Role::Image)
                .aria_label(works.clone())
                .h(px(24.))
                .px(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .rounded(px(12.))
                .bg(paint.surface)
                .child(Dots(format!("dots {}", post.id).into()))
                .tip(works)
                .named("secretary-works")
                .into_any_element()
        }),
    });
    chips
}

/// What the person's own secretary does for the message, as the button of its window.
fn progress(
    post: &Post,
    work: &Doing,
    given: &[(&str, Given)],
    cx: &mut Context<Timeline>,
) -> Option<AnyElement> {
    // What a program did stays under the message as a line of its own.
    if !work.goes && work.elsewhere {
        return None;
    }
    let paint = cx.paint();
    let (name, words) = match (work.goes, work.failed) {
        (true, _) => ("secretary-works", "chat.secretary.working"),
        (_, true) => ("secretary-failed", "chat.secretary.unfinished"),
        _ => ("secretary-did", "chat.secretary.finished"),
    };
    let words = cx.text_with(words, given);
    let sign = match name {
        "secretary-works" => Dots(format!("dots {}", post.id).into()).into_any_element(),
        "secretary-failed" => symbol("error").size(px(16.)).into_any_element(),
        _ => symbol("check").size(px(16.)).into_any_element(),
    };
    let ink = if work.failed {
        paint.error
    } else {
        paint.on_surface_variant
    };
    let id = post.id.clone();
    let button = tiny_button(SharedString::from(format!("{name} {}", post.id)))
        .rounded(px(12.))
        .bg(if work.open {
            paint.surface_container
        } else {
            paint.surface
        })
        .border_1()
        .border_color(paint.outline_variant)
        .text_color(ink)
        .accessibility_label(words.clone())
        .aria_expanded(work.open)
        .tip(words)
        .child(sign)
        .on_click(cx.listener(move |this, _, _, cx| this.fold_work(&id, cx)));
    Some(
        div()
            .relative()
            .child(button)
            .named(name)
            .into_any_element(),
    )
}

/// Three dots that rise one after the other, or stand where less motion is asked for. The work can take long, so that
/// they are drawn anew only as often as the eye needs it.
#[derive(IntoElement)]
struct Dots(SharedString);
struct Beat {
    began: Instant,
    _beats: Task<()>,
}
impl Beat {
    const EACH: Duration = Duration::from_millis(80);
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            began: Instant::now(),
            _beats: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Self::EACH).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }),
        }
    }
}
impl RenderOnce for Dots {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const ROUND: f32 = 1.2;
        let ink = cx.paint().on_surface_variant;
        let way = (!cx.reduce_motion()).then(|| {
            let beat = window.use_keyed_state(self.0, cx, |_, cx| Beat::new(cx));
            beat.read(cx).began.elapsed().as_secs_f32() / ROUND
        });
        row().gap(px(4.)).children((0_u8..3).map(|at| {
            let up = way.map_or(0.5, |way| risen((way + 1. - f32::from(at) * 0.133) % 1.));
            div()
                .relative()
                .top(px(1.5 - 3. * up))
                .size(px(5.))
                .rounded_full()
                .bg(ink.opacity(0.35 + 0.65 * up))
        }))
    }
}
/// How far up a dot is at a moment of its round: it rises for a third of it and falls for as long, and then it rests.
fn risen(way: f32) -> f32 {
    let far = match way {
        ..0.3 => way / 0.3,
        ..0.6 => (0.6 - way) / 0.3,
        _ => 0.,
    };
    far * far * (3. - 2. * far)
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
        let pending = &self.book.read(cx).prepared;
        self.replies
            .get_mut()
            .retain(|id, _| pending.iter().any(|draft| draft.request == *id));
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
        let request = draft.request.clone();
        let message = post.id.clone();
        let mut replies = self.replies.borrow_mut();
        if draft.question {
            replies.entry(request.clone()).or_insert_with(|| {
                Reply::new(message.clone(), input.control.as_deref(), window, cx)
            });
        }
        let reply = replies.get(&request);
        let control = reply.and_then(|reply| reply.control.as_ref());
        let words = if let Some(shown) = presentation {
            let opens = |card: &chat::message_get::Card, window: &mut Window, cx: &mut App| {
                links::follow(card, window, cx);
            };
            let room = self.room_for_cards();
            Some(shown.draw(&draft.request, &draft.cards, room, opens, window, cx))
        } else if only_links || (input.control_only && control.is_some()) {
            None
        } else if input.poll.is_some() || input.survey.is_some() {
            Some(div().says(draft.text.clone()).into_any_element())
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
                .then(|| div().says(cx.text("chat.card.error")).into_any_element()),
        );
        lines.extend(self.closed_files(&draft, cx));
        lines.extend(input.poll.iter().map(|poll| choices(poll, cx)));
        let framed = presentation.is_none();
        // A post has a frame of its own, and says above it where it goes.
        let (above, below) = match framed {
            true => (None, Some(quiet(destination, cx).into_any_element())),
            false => (Some(quiet(destination, cx)), None),
        };
        if !draft.question {
            lines.extend(below);
        }
        lines.extend(self.refusal(&post.id, cx));
        let busy = self.busy.contains(&post.id);
        let send = if input.survey.is_some() {
            "chat.secretary.startSurvey"
        } else if input.poll.is_some() {
            "chat.secretary.startPoll"
        } else {
            "chat.secretary.send"
        };
        let decide = |decision: &'static str| {
            let (request, post) = (draft.request.clone(), post.id.clone());
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                this.decide_draft(&request, &post, decision, None, window, cx);
            })
        };
        let cancel = reply.is_some() && !draft.question;
        let discard = bare(button(SharedString::from(format!("discard {request}"))), cx)
            .label(cx.text(if cancel {
                "chat.cancel"
            } else {
                "chat.secretary.discard"
            }))
            .disabled(busy);
        let discard = if cancel {
            let request = request.clone();
            let message = message.clone();
            discard.on_click(cx.listener(move |this, _, _, cx| {
                this.replies.get_mut().remove(&request);
                this.measure(&message, cx);
            }))
        } else {
            discard.on_click(decide("decline"))
        };
        let mut actions = row()
            .flex_wrap()
            .justify_to_end()
            .gap(px(8.))
            .child(discard.named("draft-discard"));
        if let Some(reply) = reply {
            lines.extend(control.cloned().map(IntoElement::into_any_element));
            let field = reply.field.clone();
            let entry = area(&field, cx)
                .aria_label(cx.text("chat.secretary.feedback"))
                .min_h(px(68.))
                .off(busy, cx);
            lines.push(
                div()
                    .relative()
                    .child(entry)
                    .named("secretary-feedback")
                    .into_any_element(),
            );
            let value = field.read(cx).value();
            let length = value.trim().encode_utf16().count();
            let limit = 1000 - CONTINUE.len();
            if length > limit {
                lines.push(quiet(format!("{length} / {limit}"), cx).into_any_element());
            }
            let resume = button(SharedString::from(format!("continue {request}")))
                .primary()
                .label(cx.text("chat.secretary.continue"))
                .waits(busy || length == 0 || length > limit, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let text = field.read(cx).value().trim().to_owned();
                    this.decide_draft(&request, &message, "decline", Some(text), window, cx);
                }));
            actions = actions.child(resume.named("draft-continue"));
        } else {
            let send = button(SharedString::from(format!("send {request}")))
                .primary()
                .label(cx.text(send))
                .waits(busy, cx)
                .on_click(decide("approve"));
            let change = button(SharedString::from(format!("change {request}")))
                .label(cx.text("chat.secretary.revise"))
                .disabled(busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let reply = Reply::new(message.clone(), None, window, cx);
                    reply.field.update(cx, |field, cx| field.focus(window, cx));
                    this.replies.get_mut().insert(request.clone(), reply);
                    this.measure(&message, cx);
                }));
            actions = actions
                .child(change.named("draft-change"))
                .child(send.named("draft-send"));
        }
        let name = div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .says(draft.name.clone());
        let head = row()
            .flex_wrap()
            .gap(px(8.))
            .child(name)
            .child(
                symbol("lock")
                    .size(px(14.))
                    .text_color(paint.on_surface_variant),
            )
            .child(quiet(
                cx.text(if draft.question {
                    "chat.secretary.privateQuestion"
                } else {
                    "chat.secretary.onlyYou"
                }),
                cx,
            ))
            .children(above.map(|above| above.ms_auto()));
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
                .child(actions)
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
            .child(div().flex_1().min_w_0().says(words))
            .children(manage)
            .named("draft-access");
        Some(line.into_any_element())
    }
    fn decide_draft(
        &mut self,
        request: &str,
        post: &str,
        decision: &'static str,
        reply: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut input = json!({ "id": request, "decision": decision });
        if let Some(reply) = reply {
            input["reason"] = Value::String(format!("{CONTINUE}{reply}"));
        }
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
        let point = div().w(px(18.)).flex_none().ps(px(4.)).child("\u{2022}");
        let option = div().flex_1().min_w_0().says(option.clone());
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
        .pressed(cx.paint().focus_ring)
        .aria_label(words.clone())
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
