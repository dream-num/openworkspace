//! What a message carries besides its words and files: calls and meetings, a recording, a reminder, a decision that is
//! waited for, and what is thought of an agent's answer.

use crate::{
    actions::now,
    card::is_sound,
    frame::{self, inline_action},
    marks,
    place::RoomPlace,
    style::Layout,
    timeline::Timeline,
    wire::{Approval, Notice, Post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{
    AnyElement, App, AppContext, Context, Div, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::{Disableable, Selectable, button::ButtonVariants, tooltip::Tooltip};
use ows_api::{chat, todos};
use ows_client::{Api, transfer};
use ows_ui::{
    Calls, Language, Named, Paints, When, Words, Workspace, enter, open, open_link,
    parts::{Parts, Worded, column, large, quiet, row, small_button, symbol, tiny_button},
    people,
    voice::Player,
};
use std::collections::HashMap;

/// The most of attached sound that is played here, an hour of it uncompressed. Longer sound is offered in the browser.
const SOUND: u64 = 120 * 1024 * 1024;

/// The time a meeting or a slot begins, which the workspace gives as `2026-12-24T09:00:00Z`.
fn moment(time: &str) -> Option<i64> {
    let time: jiff::Timestamp = time.parse().ok()?;
    Some(time.as_millisecond())
}
/// `Thu, Dec 24, 9:00 AM – 9:30 AM`
pub fn from_to(start: Option<&str>, end: Option<&str>, cx: &App) -> Option<String> {
    let start = moment(start?)?;
    let clock = cx.clock();
    let day = clock.at(start).date();
    let weekday = clock.weekday(day.weekday(), false);
    // A meeting is soon. Its weekday says of which year it is.
    let this_year = day.with().year(clock.now().year()).build().unwrap_or(day);
    let day = match cx.language() {
        Language::English => format!("{weekday}, {}, ", clock.date_of(this_year)),
        _ => format!("{}{weekday} ", clock.date_of(this_year)),
    };
    let from = format!("{day}{}", clock.time(start));
    Some(match end.and_then(moment) {
        Some(end) => format!("{from} \u{2013} {}", clock.time(end)),
        None => from,
    })
}
/// Where a link to a meeting leads: into Meet of the workspace, whichever address the workspace gave it, or to the
/// address itself.
pub fn within(link: String) -> String {
    match link.split_once("#/") {
        Some((_, route)) => format!("#/{route}"),
        None => link,
    }
}
/// How the button into a meeting is drawn.
enum Join {
    /// Among other buttons.
    Framed,
    /// As the only one on a card, its words alone.
    Bare,
    /// On the card of a call, which is there for it.
    Wide,
}
/// The button that leads into a meeting by its address.
pub fn join(id: String, link: String, cx: &App) -> AnyElement {
    join_at(id, link, &Join::Framed, cx)
}
fn join_at(id: String, link: String, look: &Join, cx: &App) -> AnyElement {
    let link = within(link);
    let go = move |window: &mut Window, cx: &mut App| open_link(&link, window, cx);
    join_by(id, look, go, cx)
}
fn join_by(
    id: String,
    look: &Join,
    go: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let meets = Workspace::of(cx).has("meet");
    small_button(SharedString::from(id))
        .map(|join| match look {
            Join::Framed => join,
            Join::Bare => join.ghost(),
            Join::Wide => join.px(px(24.)),
        })
        .when(meets, |join| {
            let paint = cx.paint();
            join.text_color(match look {
                Join::Bare => paint.on_surface_variant,
                _ => paint.primary,
            })
        })
        .worded(cx.text("chat.join"))
        .disabled(!meets)
        .when(!meets, |join| join.tooltip(cx.text("chat.meetingWaits")))
        .on_click(move |_, window, cx| go(window, cx))
        .named("join-meeting")
        .into_any_element()
}

/// How a call stands for whoever reads of it.
fn state_of(notice: &Notice, own: bool) -> &'static str {
    match (notice.ended_at.is_none(), notice.started_at) {
        (true, Some(_)) => "active",
        (true, None) if own => "calling",
        (true, None) => "incoming",
        (false, Some(_)) => "ended",
        (false, None) => match notice.reason.as_deref() {
            Some("declined") => "declined",
            Some("cancelled" | "left") if own => "cancelled",
            None | Some(_) if own => "noAnswer",
            _ => "missed",
        },
    }
}

/// A call or a huddle that was started here. Whoever sees it while it runs may join.
pub fn call(post: &Post, notice: &Notice, layout: &Layout, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let me = &Workspace::of(cx).me.user.id;
    let own = notice.by.as_ref() == Some(me);
    let runs = notice.ended_at.is_none();
    let huddle = notice.mode.as_deref() == Some("huddle");
    let state = state_of(notice, own);
    let words = if huddle {
        cx.text(if runs {
            "chat.huddle.started"
        } else {
            "chat.huddle.ended"
        })
    } else {
        cx.text(&format!("chat.call.{state}"))
    };
    let small = |words: SharedString| {
        quiet(words, cx)
            .text_size(px(11.))
            .line_height(px(16.))
            .font_weight(ows_ui::MEDIUM)
    };
    let lasted = notice.started_at.zip(notice.ended_at).filter(|_| !huddle);
    let lasted = lasted.map(|(start, end)| {
        let minutes = ((end - start) as f64 / 60_000.).round() as i64;
        cx.text_with("chat.call.lasted", &[("minutes", minutes.into())])
    });
    let missed = matches!(state, "missed" | "noAnswer" | "cancelled") && !huddle;
    let link = notice.call.clone().filter(|_| runs);
    // The address of a huddle can be given to someone else.
    let address = link.as_ref().filter(|_| huddle).map(|call| {
        let at = Workspace::of(cx).api.address().to_string();
        let at = at.trim_end_matches('/');
        format!("{at}/{}", ows_ui::Route::of(["meet", "call", call]))
    });
    let link = link.map(|call| {
        let id = format!("join {}", post.id);
        // Whoever presses it wants to be in the call, and not only to see its lobby.
        join_by(
            id,
            &Join::Wide,
            move |window, cx| enter::join(&call, window, cx),
            cx,
        )
    });
    let sign = if missed {
        paint.error
    } else if huddle && runs {
        paint.primary
    } else {
        paint.on_surface_variant
    };
    let said = column()
        .min_w_0()
        .child(div().font_weight(ows_ui::MEDIUM).child(words))
        .children(address.map(|address| small(address.into()).max_w(px(206.)).truncate()));
    let body = row()
        .relative()
        .gap(px(16.))
        .px(px(16.))
        .py(px(12.))
        .max_w_full()
        .border_2()
        .border_color(paint.primary_container)
        .rounded(px(20.))
        .bg(paint.surface)
        .child(
            large(if huddle { "headphones" } else { "videocam" })
                .size(px(24.))
                .flex_none()
                .text_color(sign),
        )
        .child(said)
        .children(link);
    let caller = if own {
        cx.text("chat.you")
    } else {
        post.sender.name.clone().into()
    };
    let head = row()
        .items_baseline()
        .gap(px(8.))
        .mx(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(ows_ui::MEDIUM)
                .child(caller),
        )
        .child(small(cx.clock().time(post.sent_at).into()))
        .children(lasted.map(small));
    // It stands where the messages stand, though nobody wrote it.
    column()
        .w_full()
        .items_start()
        .gap(px(4.))
        .pl(px(layout.words()))
        .pr(px(layout.edge))
        .py(px(8.))
        .child(head)
        .child(body.named(format!("call {state}")))
        .into_any_element()
}

/// Where a forwarded message came from.
pub fn origin(post: &Post, cx: &App) -> Option<Div> {
    let from = post.forwarded.as_ref()?;
    let time = cx.clock().long(from.sent_at);
    let words = cx.text_with(
        "chat.forward.origin",
        &[
            ("conversation", (&from.conversation_name).into()),
            ("author", (&from.author_name).into()),
            ("time", (&time).into()),
        ],
    );
    let there = from.source.as_ref().and_then(|source| {
        let place = RoomPlace::of(source.conversation.as_ref()?);
        Some(place.message(source.message.as_ref()?).route())
    });
    let there = there.map(|route| {
        inline_action(
            format!("original {}", post.id),
            cx.text("chat.forward.original"),
            cx,
        )
        .on_click(move |_, window, cx| open(route.clone(), window, cx))
        .named("open-original")
    });
    // The words and the link wrap beside the sign, not below it.
    let said = row().flex_1().min_w_0().flex_wrap().gap_x(px(6.));
    let sign = symbol(marks::FORWARD).size(px(16.));
    let line = row()
        .relative()
        .items_start()
        .gap(px(6.))
        .child(sign.flex_none().mt(px(2.)))
        .child(
            said.child(quiet(words, cx).min_w_0().max_w_full())
                .children(there),
        );
    Some(div().child(line.named("forwarded")))
}

/// Whose something is, and a word about it.
fn said_of(id: &str, name: &str, words: String, cx: &App) -> Div {
    let face = (!name.is_empty()).then(|| people::person(id, name.to_owned(), None, 20., cx));
    let parts = [name.to_owned(), words].into_iter();
    let words: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    let words = quiet(words.join(" \u{b7} "), cx);
    row()
        .items_start()
        .gap(px(6.))
        .children(face)
        .child(words.flex_1().min_w_0())
}

/// A meeting: when it is and what it is about, or, where only its address was sent, an invitation to it.
fn meeting_card(id: &str, meeting: &chat::message_get::Meeting, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let time = from_to(meeting.start.as_deref(), meeting.end.as_deref(), cx);
    let link = meeting.link.clone();
    let leads_in = |link: &String| pasted(link).is_some() || is_within(link);
    let bare = time.is_none() && meeting.agenda.is_none();
    if let Some(link) = link.clone().filter(leads_in).filter(|_| bare) {
        return crate::invitation::draw(id, link, cx);
    }
    let title = meeting.title.clone();
    let title = title.unwrap_or_else(|| cx.text("chat.meeting").to_string());
    // One without an address is not to be joined from here.
    let join = match link {
        Some(link) => join_at(format!("join {id}"), link, &Join::Bare, cx),
        None => {
            let waits = cx.text("chat.meetingWaits");
            div()
                .id(SharedString::from(format!("join {id}")))
                .flex_none()
                .px(px(10.))
                .text_color(paint.on_surface_variant.opacity(0.6))
                .tooltip(move |window, cx| Tooltip::new(waits.clone()).build(window, cx))
                .child(cx.text("chat.join"))
                .into_any_element()
        }
    };
    let agenda = meeting.agenda.clone();
    column()
        .relative()
        .w(px(400.))
        .max_w_full()
        .mt(px(6.))
        .p(px(12.))
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .child(
            row()
                .gap(px(12.))
                .child(
                    symbol("videocam")
                        .size(px(20.))
                        .flex_none()
                        .text_color(paint.on_surface_variant),
                )
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(div().truncate().child(ows_ui::cut::cut(title)))
                        .children(time.map(|time| quiet(time, cx))),
                )
                .child(join),
        )
        .children(agenda.map(|agenda| quiet(agenda, cx)))
        .named("meeting-card")
        .into_any_element()
}
/// The address of a meeting at Google that someone wrote in a message.
pub fn pasted(text: &str) -> Option<String> {
    const AT: &str = "https://meet.google.com/";
    let mut links = crate::text::addresses(text).into_iter().map(|at| &text[at]);
    let link = links.find(|link| link.starts_with(AT))?;
    let code = link[AT.len()..].split(['/', '?', '#']).next()?;
    is_code(code).then(|| link.to_owned())
}
/// Whether an address is the way into a meeting of the workspace by its code.
pub fn is_within(link: &str) -> bool {
    let place = link.split_once("#/meet/").map(|(_, place)| place);
    let code = place.and_then(|place| place.split(['?', '/']).next());
    code.is_some_and(is_code)
}
/// Whether something is the code of a meeting: `abc-defg-hij`, here as at Google.
pub fn is_code(code: &str) -> bool {
    let parts: Vec<_> = code.split('-').map(str::len).collect();
    let plain = |letter: char| letter == '-' || letter.is_ascii_lowercase();
    code.chars().all(plain) && parts == [3, 4, 3]
}

impl Timeline {
    /// Everything a message carries that is drawn as a card.
    pub fn cards(&self, post: &Post, window: &mut Window, cx: &mut Context<Self>) -> Parts {
        let mut cards: Parts = vec![];
        if !post.is_whole() {
            return cards;
        }
        cards.extend(self.links(post, window, cx));
        cards.extend(
            post.agent_answer
                .as_ref()
                .map(|answer| self.feedback(post, answer, cx)),
        );
        let asked = [
            post.todo_reminder
                .as_ref()
                .map(|reminder| self.reminder(post, reminder, cx)),
            post.approval_card
                .as_ref()
                .map(|request| self.approval(post, request, cx)),
            post.meeting_proposal
                .as_ref()
                .map(|meeting| self.proposal(post, meeting, cx)),
            post.poll.as_ref().map(|poll| self.poll_card(poll, cx)),
            post.survey
                .as_ref()
                .map(|survey| self.survey_card(survey, cx)),
        ];
        let mut asked = asked.into_iter().flatten().peekable();
        // A card says itself why something could not be done with it.
        if asked.peek().is_none() && self.task_of(post).is_none() {
            cards.extend(self.refusal(&post.id, cx));
        }
        cards.extend(asked.map(frame::fitted));
        let meeting = post.meeting.as_ref().filter(|_| !post.is_plain());
        cards.extend(meeting.map(|meeting| meeting_card(&post.id, meeting, cx)));
        cards.extend(self.outside(post, window, cx));
        cards
    }

    /// Gives every recording that is there a player of its own, which goes on while its message is scrolled away: a
    /// voice message by the message, and sound that was attached by the file.
    pub fn lay_players(&mut self, cx: &mut Context<Self>) {
        let mut before = std::mem::take(&mut self.players);
        let mut players = HashMap::new();
        for post in self.root.iter().chain(self.posts()) {
            if !post.is_whole() {
                continue;
            }
            let route = RoomPlace::of(&post.conversation).thread(post.thread.as_deref());
            let route = route.message(&post.id).route();
            let mut add = |id: &str, made: &dyn Fn(&mut Context<Player>) -> Player| {
                let kept = before.remove(id).unwrap_or_else(|| {
                    let (route, message) = (route.clone(), post.id.clone());
                    let player = cx.new(|cx| made(cx).or_in_browser(route));
                    // Why it does not play stands below it.
                    let grows = cx.observe(&player, move |this, _, cx| this.measure(&message, cx));
                    (player, grows)
                });
                players.insert(id.to_owned(), kept);
            };
            if let Some(voice) = &post.voice {
                add(&post.id, &|cx| {
                    let input = chat::VoiceGetInput {
                        conversation: post.conversation.clone(),
                        message: post.id.clone(),
                    };
                    let fetch = move |api: &Api| {
                        let voice = api.call::<chat::VoiceGet>(&input)?;
                        Ok((voice.audio, voice.media_type))
                    };
                    Player::new(Some(voice.seconds), voice.waveform.clone(), fetch, cx)
                });
            }
            for file in post.files.iter().filter(|file| is_sound(file)) {
                add(&file.id, &|cx| {
                    let path = transfer::content_of(&file.id);
                    let fetch = move |api: &Api| {
                        let (kind, sound) = api.bytes(&path, SOUND)?;
                        Ok((STANDARD.encode(sound), kind))
                    };
                    Player::new(None, vec![], fetch, cx)
                });
            }
        }
        self.players = players;
    }

    /// A recording: how loud it was, how long it is, and its words once they are written down.
    pub fn voice(&self, post: &Post, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let voice = post.voice.as_ref().filter(|_| post.is_whole())?;
        let (player, _) = self.players.get(&post.id)?;
        let shows = self.unfolded.contains(&post.id);
        let words = match voice.transcript.as_str() {
            "ready" if !post.text.is_empty() => {
                let id = post.id.clone();
                let label = if shows {
                    "chat.voice.hideTranscript"
                } else {
                    "chat.voice.viewTranscript"
                };
                let button = tiny_button(SharedString::from(format!("transcript {id}")))
                    .ghost()
                    .text_color(paint.primary)
                    .label(cx.text(label))
                    .on_click(cx.listener(move |this, _, _, cx| this.unfold(&id, cx)))
                    .named("transcript");
                Some(button.into_any_element())
            }
            "pending" => Some(quiet(cx.text("chat.voice.transcribing"), cx).into_any_element()),
            "failed" => Some(quiet(cx.text("chat.voice.noTranscript"), cx).into_any_element()),
            _ => None,
        };
        let line = row()
            .relative()
            .min_h(px(44.))
            .pl(px(4.))
            .pr(px(14.))
            .py(px(4.))
            .rounded_full()
            .bg(paint.surface_container)
            .child(player.clone());
        let said = shows.then(|| div().child(post.text.clone()));
        Some(
            column()
                .items_start()
                .gap(px(4.))
                .child(line.named("voice"))
                .children(words)
                .children(said)
                .into_any_element(),
        )
    }
    pub fn unfold(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.unfolded.remove(id) {
            self.unfolded.insert(id.to_owned());
        }
        cx.notify();
    }

    /// Whether an agent's answer was right. Where someone says it was not, it is marked until a manager set it right.
    fn feedback(
        &self,
        post: &Post,
        answer: &chat::message_get::AgentAnswer,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let disputed = answer.disputed == Some(true);
        let mine = answer.mine.as_deref();
        let busy = self.busy.contains(&post.id);
        let say = |verdict: &'static str, label: &str, cx: &mut Context<Self>| {
            let id = post.id.clone();
            frame::quiet_action(format!("{verdict} {id}"), cx.text(label), cx)
                .selected(mine == Some(verdict))
                .disabled(busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let input = chat::AgentFeedbackInput {
                        conversation: this.room.id.clone(),
                        message: id.clone(),
                        verdict: verdict.to_owned(),
                    };
                    let id = id.clone();
                    this.begins(&id, cx);
                    cx.call_in::<chat::AgentFeedback>(
                        window,
                        input,
                        move |this, answer, window, cx| {
                            this.acted(&id, answer.map(|_| ()), window, cx);
                        },
                    );
                    cx.notify();
                }))
                .named(format!("answer {verdict}"))
        };
        let corrects = disputed && self.room.manages();
        let shown = |words| marks::outside(words, cx).h(px(20.)).text_size(px(12.));
        let dispute = disputed.then(|| cx.text("chat.answer.disputed"));
        row()
            .flex_wrap()
            .gap(px(4.))
            .mt(px(4.))
            .children(dispute.map(shown))
            .child(say("helpful", "chat.answer.helpful", cx))
            .child(say("wrong", "chat.answer.wrong", cx))
            .children(corrects.then(|| say("corrected", "chat.answer.corrected", cx)))
            .into_any_element()
    }

    /// What an agent reminds somebody of, who says here that it is done.
    fn reminder(
        &self,
        post: &Post,
        reminder: &chat::message_get::TodoReminder,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let due = reminder.due.as_deref().and_then(|day| {
            let day = day.get(..10)?.parse().ok()?;
            Some(cx.clock().date_of(day))
        });
        let end = if reminder.state == "done" {
            marks::did(cx.text("chat.tasks.done"), cx)
                .relative()
                .named("reminder-done")
                .into_any_element()
        } else if reminder.can_complete {
            let (id, item) = (post.id.clone(), reminder.todo.clone());
            frame::quiet_action(format!("complete {id}"), cx.text("chat.tasks.markDone"), cx)
                .disabled(self.busy.contains(&id))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let (id, item) = (id.clone(), item.clone());
                    let input = todos::ItemCompleteInput {
                        item,
                        ..Default::default()
                    };
                    this.begins(&id, cx);
                    cx.call_in::<todos::ItemComplete>(
                        window,
                        input,
                        move |this, answer, window, cx| {
                            this.acted(&id, answer.map(|_| ()), window, cx);
                        },
                    );
                }))
                .named("complete-reminder")
                .into_any_element()
        } else {
            let why = cx.text("chat.tasks.ownerOnly");
            marks::state(cx.text("chat.tasks.openBadge"), cx)
                .id(SharedString::from(format!("open {}", post.id)))
                .relative()
                .tooltip(move |window, cx| Tooltip::new(why.clone()).build(window, cx))
                .named("reminder-open")
                .into_any_element()
        };
        let owner = reminder.owner.name.clone().unwrap_or_default();
        let about = said_of(&reminder.owner.id, &owner, due.unwrap_or_default(), cx);
        let refused = self.refusal(&post.id, cx);
        frame::line(&reminder.title, about, vec![end], refused, cx)
            .named(format!("reminder {}", reminder.title))
            .into_any_element()
    }

    /// A request that waits for a decision. Whoever may decide does it here.
    fn approval(&self, post: &Post, request: &Approval, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy.contains(&post.id);
        let decide = |yes: bool, cx: &mut Context<Self>| {
            let id = post.id.clone();
            // Several requests of one person wait beneath each other.
            let title = &request.title;
            let (decision, label) = if yes {
                ("approved", "chat.approvalCard.approve")
            } else {
                ("declined", "chat.approvalCard.decline")
            };
            frame::quiet_action(format!("{decision} {id}"), cx.text(label), cx)
                .disabled(busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let input = chat::ApprovalCardDecideInput {
                        conversation: this.room.id.clone(),
                        message: id.clone(),
                        decision: decision.to_owned(),
                        comment: None,
                    };
                    let id = id.clone();
                    this.begins(&id, cx);
                    cx.call_in::<chat::ApprovalCardDecide>(
                        window,
                        input,
                        move |this, answer, window, cx| {
                            this.acted(&id, answer.map(|_| ()), window, cx);
                        },
                    );
                    cx.notify();
                }))
                .named(format!("{decision} {title}"))
        };
        let link = request.link.clone();
        let there = small_button(SharedString::from(format!("request {}", post.id)))
            .ghost()
            .worded(cx.text("chat.approvalCard.open"));
        let there = there
            .on_click(move |_, window, cx| open_link(&link, window, cx))
            .named("open-request");
        let mut end: Parts = if request.can_decide {
            vec![
                decide(true, cx).into_any_element(),
                decide(false, cx).into_any_element(),
            ]
        } else {
            let state = cx.text(&format!("chat.approvalCard.status.{}", request.status));
            vec![marks::state(state, cx).into_any_element()]
        };
        end.push(there.into_any_element());
        let about = said_of("", &request.requester_name, request.summary.clone(), cx);
        let refused = self.refusal(&post.id, cx);
        frame::line(&request.title, about, end, refused, cx)
            .named(format!("approval {}", request.title))
            .into_any_element()
    }

    /// Whether a message will be gone soon, and when.
    pub fn fades(&self, post: &Post, cx: &App) -> Option<AnyElement> {
        let state = post.ephemeral.as_ref();
        let ends = state.map(|state| state.expires_at).or(post.expires_at)?;
        let left = ((ends - now(cx)) as f64 / 1000.).ceil().max(0.) as i64;
        // The time goes on from when it was read.
        let read = post.read_triggered_at.is_some();
        let words = cx.text_with(
            if read {
                "chat.ephemeral.countdownRead"
            } else {
                "chat.ephemeral.countdownUnread"
            },
            &[("remaining", (&remaining(left, cx).to_string()).into())],
        );
        let chip = marks::state(words, cx).text_size(px(11.));
        let sign = symbol("schedule").size(px(14.)).flex_none();
        let line = row()
            .relative()
            .gap(px(4.))
            .rounded(px(4.))
            .pl(px(6.))
            .bg(cx.paint().surface_container)
            .text_color(cx.paint().on_surface_variant)
            .child(sign)
            .child(chip.pl_0());
        Some(line.named("fades").into_any_element())
    }
}

/// How long something still is there, in the largest unit, rounded up.
fn remaining(seconds: i64, cx: &App) -> SharedString {
    let units = [
        (86_400, "chat.ephemeral.unitDays"),
        (3600, "chat.ephemeral.unitHours"),
        (60, "chat.ephemeral.unitMinutes"),
    ];
    let unit = units.into_iter().find(|(length, _)| seconds >= *length);
    let (length, name) = unit.unwrap_or((1, "chat.ephemeral.unitSeconds"));
    let count = (seconds + length - 1) / length;
    cx.text_with(name, &[("count", count.into())])
}

#[cfg(test)]
mod tests {
    use super::{is_within, pasted};

    #[test]
    fn a_meeting_that_was_pasted() {
        let link = "https://meet.google.com/abc-defg-hij";
        for text in [
            link.to_owned(),
            format!("Join at 10: {link}"),
            format!("({link})"),
            format!("\u{5341}\u{70b9}\u{89c1}\u{ff1a}{link}\u{3002}"),
        ] {
            assert_eq!(pasted(&text).as_deref(), Some(link), "{text}");
        }
        assert_eq!(pasted("https://meet.google.com/landing"), None);
        assert_eq!(pasted("see you at 10"), None);
    }

    #[test]
    fn only_a_code_leads_into_a_meeting() {
        let at = "https://workspace.example/#/meet/";
        for place in ["abc-defg-hij", "abc-defg-hij?lobby=1"] {
            assert!(is_within(&format!("{at}{place}")), "{place}");
        }
        // The address of a call, of the list, and of a meeting by its id.
        for place in ["", "call/abc-defg-hij", "0fd4aeab-c4bb-4cc2-8dae"] {
            assert!(!is_within(&format!("{at}{place}")), "{place}");
        }
        assert!(!is_within("#/calendar/event/abc-defg-hij"));
    }
}
