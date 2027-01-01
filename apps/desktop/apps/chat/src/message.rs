//! One message as it stands in a timeline: who wrote it and when, what it says and carries, and what people did with it.

use crate::{
    actions::who,
    agent::agent_mark,
    capture::draw::From,
    card,
    frame::inline_action,
    kinds, links,
    place::RoomPlace,
    pointing::Part,
    rich, secretary,
    sending::Unsent,
    stickers,
    style::{Fill, Layout, Menu, Names, TOOLS},
    timeline::Timeline,
    viewer,
    wire::{Attachment, Post},
};
use gpui::{
    AnyElement, App, BoxShadow, Context, Div, FontWeight, Hsla, IntoElement, ParentElement,
    SharedString, Styled, Window, canvas, div, point, prelude::*, px,
};
use ows_api::chat::{self, message_get::Owner as Owned};
use ows_ui::{
    Named, Paints, Sides, When, Words, Workspace, kind, open,
    parts::{Avatar, Pressed, column, quiet, quiet_cut, row, symbol},
    people::{Face, Owner, agent, person},
    sides,
    tip::Tip,
    who::{self, Card},
};

pub fn sender_face(sender: &chat::message_get::Sender, size: f32, cx: &App) -> Avatar {
    if sender.kind == "person" {
        let picture = sender.picture.clone();
        return person(&sender.id, sender.name.clone(), picture, size, cx);
    }
    let (id, name) = (&sender.id, sender.name.clone());
    let face = agent(id, name, face_of(sender), "idle", size);
    // Among what somebody reads it moves only under the pointer. The page has all of them move.
    face.owned(owner_of(sender)).rests()
}
/// Whose agent wrote it. That of a space is the space's own, and an app is nobody's.
fn owner_of(sender: &chat::message_get::Sender) -> Option<Owner> {
    if let Some(owner) = sender.owner.clone() {
        let Owned {
            kind,
            id,
            name,
            picture,
            state,
        } = owner;
        return Some(Owner::of(&kind, id, name, picture, state));
    }
    if sender.organization_agent == Some(true) {
        return Some(Owner::Organization);
    }
    let personal = sender.personal_agent == Some(true);
    let of = sender.of.clone().filter(|_| personal)?;
    Some(Owner::person("", of))
}
fn face_of(sender: &chat::message_get::Sender) -> Option<Face> {
    sender.face.clone().map(|face| Face {
        shape: face.shape,
        color: face.color,
        eyes: face.eyes,
    })
}

fn name_of(sender: &chat::message_get::Sender, cx: &App) -> SharedString {
    if sender.kind == "person" && sender.state.as_deref() == Some("erased") {
        return cx.text("chat.deletedUser");
    }
    sender.name.clone().into()
}

/// The card of whoever wrote a message, with what the message knows of them: an agent need not be in the directory. An
/// app has none.
fn sender_card(sender: &chat::message_get::Sender, cx: &App) -> Option<Card> {
    if sender.kind == "person" {
        let card = Card::person(&sender.id, name_of(sender, cx));
        return Some(Card {
            guest: sender.external == Some(true),
            state: sender.state.clone(),
            ..card
                .picture(sender.picture.clone())
                .email(sender.email.clone())
        });
    }
    let agents = [
        sender.personal_agent,
        sender.organization_agent,
        sender.space_agent,
    ];
    if !agents.contains(&Some(true)) {
        return None;
    }
    let card = Card::agent(&sender.id, &sender.name, face_of(sender));
    let owner = sender.owner.as_ref().filter(|one| one.kind == "person");
    let id = owner.and_then(|one| one.id.clone());
    let name = owner.and_then(|one| one.name.clone());
    let card = match name.or_else(|| sender.of.clone()) {
        Some(name) => card.of(id.unwrap_or_default(), name),
        None => card,
    };
    Some(Card {
        of_state: owner.and_then(|one| one.state.clone()),
        of_picture: owner.and_then(|one| one.picture.clone()),
        organization_agent: sender.organization_agent == Some(true),
        ..card
    })
}
/// The name of whoever wrote a message, which opens their card.
fn sender_name(sender: &chat::message_get::Sender, cx: &App) -> AnyElement {
    let name = name_of(sender, cx);
    let shown = div().min_w_0().truncate().font_weight(ows_ui::MEDIUM);
    match sender_card(sender, cx) {
        Some(card) => shown
            .relative()
            .child(who::name("sender", card, cx))
            .named(format!("sender {name}"))
            .into_any_element(),
        None => shown.says(name).into_any_element(),
    }
}

/// What stands beside a sender who is not simply a member: an app, an agent and whose it is, someone who left.
fn marks(sender: &chat::message_get::Sender, cx: &App) -> Vec<AnyElement> {
    let plain = |id| crate::marks::note(cx.text(id), cx).into_any_element();
    if sender.kind == "person" {
        let left = sender.state.as_deref() == Some("departed");
        return left
            .then(|| plain("chat.formerMember"))
            .into_iter()
            .collect();
    }
    if sender.space_agent == Some(true) {
        return vec![plain("chat.spaceAgent.dedicated")];
    }
    if sender.personal_agent == Some(true) {
        let whose = sender.of.as_ref().map(|person| {
            let given = [("person", person.into())];
            let mut whose = quiet_cut(cx.text_with("chat.spaceAgent.of", &given), cx);
            // It gives way before the name does.
            whose.style().flex_shrink = Some(99.);
            whose.into_any_element()
        });
        return [agent_mark(cx)].into_iter().chain(whose).collect();
    }
    match (sender.organization_agent, &sender.platform) {
        (Some(true), _) => vec![plain("chat.organizationAgent")],
        // Someone who writes from another chat has a chip of their own there.
        (_, Some(_)) => Vec::new(),
        _ => vec![plain("chat.appLabel")],
    }
}

/// The frame of a message: the picture's place at the start, the content beside it. One's own at the end of the line
/// have no picture. Those that follow one another stand close, save where nothing but the text is drawn.
pub fn frame(layout: &Layout, headed: bool, mine: bool, face: impl IntoElement) -> Div {
    let apart = headed || layout.style.fill(mine) == Fill::None;
    let face = div()
        .flex_none()
        .w(px(layout.gutter))
        .flex()
        .justify_center()
        .child(face);
    row()
        .w_full()
        .items_start()
        .relative()
        .gap(px(layout.gap))
        .px(px(layout.edge))
        .when(apart, |row| row.pt(px(6.)))
        .pb(px(6.))
        .when(!layout.at_end(mine), |row| row.child(face))
}
/// The picture beside the first of someone's messages, level with the name or, where names are brief, with the bubble.
/// `card` opens for a press on it.
pub fn face(layout: &Layout, avatar: Avatar, card: Option<Card>) -> Div {
    let flat = layout.style.flat();
    let avatar = if flat { avatar.square() } else { avatar };
    let avatar = match card {
        Some(card) => who::known("face", card, avatar).into_any_element(),
        None => avatar.into_any_element(),
    };
    div()
        .when(!flat, |face| face.pt(px(2.)))
        .when(layout.style.names == Names::Compact, |face| {
            face.mt(px(HEAD))
        })
        .child(avatar)
}
/// How high the line of the name is, with and without a name.
const HEAD: f32 = 20.;

/// What a message says, on the ground that whoever reads it chose. The corner at the writer's side is small.
pub fn bubble(ground: Option<Hsla>, at_end: bool) -> Div {
    let body = column().min_w_0().max_w_full();
    let Some(ground) = ground else {
        return body;
    };
    let body = body.px(px(12.)).py(px(8.)).bg(ground).rounded(px(20.));
    if at_end {
        body.rounded_be(px(4.))
    } else {
        body.rounded_bs(px(4.))
    }
}

pub fn draw(
    timeline: &Timeline,
    post: &Post,
    headed: bool,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> AnyElement {
    let paint = cx.paint();
    if let Some(notice) = post.notice.as_ref().filter(|notice| notice.kind == "call") {
        return kinds::call(post, notice, &timeline.layout(), cx);
    }
    if timeline.room.blocks(&post.sender.id) && !timeline.revealed.contains(&post.id) {
        return hidden(timeline, post, cx);
    }
    if let Some(notice) = &post.notice {
        let words = crate::notice::said(notice, timeline, cx);
        return quiet(words, cx)
            .relative()
            .w_full()
            .px(px(24.))
            .py(px(6.))
            .text_center()
            .named(format!("told {}", notice.kind))
            .into_any_element();
    }
    let id = post.id.clone();
    let layout = timeline.layout();
    let mine = post.is_mine(&Workspace::of(cx).me.user.id);
    let end = layout.at_end(mine);
    let brief = layout.style.names == Names::Compact;
    let time = cx.clock().time(post.sent_at);

    // One that follows another of the same person says its time only when it is looked at.
    let gutter = if headed {
        let shown = sender_face(&post.sender, layout.face, cx);
        face(&layout, shown, sender_card(&post.sender, cx)).into_any_element()
    } else if !brief && timeline.looks_at(&id) {
        // `10:32 AM` is wider than a face. On a second line it would push the next message away.
        let time = quiet(time.clone(), cx)
            .absolute()
            .starts_at(px(-8.))
            .ends_at(px(-8.))
            .text_size(px(11.))
            .line_height(px(20.))
            .whitespace_nowrap()
            .text_center();
        let level = if layout.style.fill(mine) == Fill::None {
            0.
        } else {
            8.
        };
        let place = div().relative().w_full().mt(px(level)).h(px(20.));
        place.child(time).into_any_element()
    } else {
        div().into_any_element()
    };
    let mut fades = timeline.fades(post, cx);
    let head = headed.then(|| {
        let told = if brief {
            timeline.time_over(&id, cx)
        } else {
            Some(time.into())
        };
        let mut told = told.map(|time| quiet(time, cx).flex_none().relative().named("time"));
        let app = post.sender.kind != "person";
        let named = !brief || app || matches!(timeline.room.kind(), "group" | "space");
        row()
            .h(px(HEAD))
            .max_w_full()
            .gap(px(8.))
            .when(end && brief, |head| head.children(told.take()))
            .when(named, |head| {
                head.child(sender_name(&post.sender, cx))
                    .children(marks(&post.sender, cx))
                    .when(post.sender.external == Some(true), |head| {
                        head.child(crate::marks::outside(cx.text("chat.external"), cx))
                    })
            })
            .children(told)
            .children(fades.take())
            .when(post.starred == Some(true) && post.is_whole(), |head| {
                let star = symbol("star-fill").size(px(14.));
                let star = div().relative().child(star.text_color(paint.primary));
                head.child(star.named("starred"))
            })
    });

    let said = said(timeline, post, &layout, window, cx);
    let hung = column()
        .min_w_0()
        .max_w_full()
        .when(end, Sides::items_to_end)
        .when(!end, Sides::items_to_start)
        .children(files(timeline, post, window, cx))
        .children(timeline.cards(post, window, cx));
    // Behind the words, or behind what was attached where nothing was said.
    let carries = !post.files.is_empty() || post.links.as_ref().is_some_and(|it| !it.is_empty());
    let menu = match layout.menu {
        Menu::Beside if said.is_none() && !carries => Menu::Above,
        menu => menu,
    };
    let mut receipt = timeline.receipt(post, cx);
    let tools = timeline.toolbar(post, menu, window, cx);
    let (tools, mut behind) = match menu {
        Menu::Beside => (None, tools),
        _ => (tools, None),
    };
    let mut line = |body: AnyElement| {
        let place = behind.take();
        let place = place.map(|tools| div().relative().flex_none().size_0().child(tools));
        let (before, after) = match receipt.take() {
            receipt if end => (receipt, None),
            receipt => (None, receipt),
        };
        row()
            .min_w_0()
            .max_w_full()
            .items_end()
            .gap(px(2.))
            .children(before)
            .child(body)
            .children(after)
            .children(place)
    };
    let (said, hung) = match said {
        Some(said) => (Some(line(said)), hung),
        None if carries => (
            None,
            column().max_w_full().child(line(hung.into_any_element())),
        ),
        None => (None, hung),
    };

    let lit = timeline.target.as_deref() == Some(&post.id);
    let pointed = layout.menu == Menu::Row && timeline.is_at_hand(&id);
    let ground = (lit || pointed).then(|| {
        let flat = layout.style.flat();
        let ground = if lit {
            paint.surface_container
        } else {
            paint.state_hover
        };
        div()
            .absolute()
            .starts_at(px(8.))
            .ends_at(px(8.))
            .top(px(if headed || flat { 0. } else { -3. }))
            .bottom(px(if flat { 0. } else { 3. }))
            .rounded(px(12.))
            .bg(ground)
            .when(lit, |ground| {
                ground.border_s(px(2.)).border_color(paint.primary)
            })
    });
    // Tab reaches a message, and Enter opens there what the right button does. A click leaves the field its focus.
    let focus = SharedString::from(format!("focus {id}"));
    let focus = window.use_keyed_state(focus, cx, |_, cx| cx.focus_handle().tab_stop(true));
    let focus = focus.read(cx).clone();
    let focused = focus.is_focused(window);
    if focused != (timeline.focused.as_deref() == Some(&id)) {
        let (view, id) = (cx.weak_entity(), id.clone());
        cx.defer(move |cx| {
            view.update(cx, |this, cx| this.focus_on(&id, focused, cx))
                .ok();
        });
    }
    let at = timeline.focused_at.clone();
    let place = focused.then(|| {
        let told = at.clone();
        let from = px(layout.words());
        canvas(
            move |place, _, _| {
                let below = if end != sides::from_the_right() {
                    point(place.size.width - px(240.), px(28.))
                } else {
                    point(from, px(28.))
                };
                told.set(place.origin + below);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    });
    let ring = BoxShadow::new(px(0.), px(0.), paint.focus_ring);
    let ring = ring.spread_radius(px(2.)).inset();
    let point_at = |id: &str| {
        let id = id.to_owned();
        cx.listener(move |this: &mut Timeline, over: &bool, _, cx| {
            this.point(&id, Part::Message, *over, cx);
        })
    };
    let (over_row, over_words) = match layout.menu {
        Menu::Row => (Some(point_at(&id)), None),
        _ => (None, Some(point_at(&id))),
    };
    let review = timeline.review(post, window, cx);
    let has_review = review.is_some();
    let body = column()
        .id(SharedString::from(format!("body {id}")))
        .relative()
        .min_w_0()
        .max_w_full()
        .when(end, Sides::items_to_end)
        .when(!end, Sides::items_to_start)
        .when_some(over_words, |body, over| body.on_hover(over))
        .children(head)
        .children(fades)
        .children(said)
        .children(timeline.translation_line(post, cx))
        .children(timeline.run(post, window, cx))
        .when(post.edited.is_some() && post.is_whole(), |body| {
            body.child(quiet(cx.text("chat.edited"), cx))
        })
        .child(hung)
        .children(reactions(timeline, post, window, cx))
        .children(receipt)
        .children(timeline.work_under(post, cx))
        .children(review)
        .children(replies(timeline, post, cx))
        .named(format!("message {}", post.line(cx)));
    div()
        .relative()
        .w_full()
        .children(ground)
        .child(
            frame(&layout, headed, mine, gutter)
                .id(SharedString::from(format!("row {id}")))
                .rounded(px(12.))
                .track_focus(&focus)
                .focus_visible(|row| row.shadow(vec![ring]))
                // A private reply or form must be able to take focus from the public composer.
                .when(!has_review, |row| {
                    row.capture_any_mouse_down(|_, window, _| window.prevent_default())
                })
                .on_key_down(cx.listener({
                    let id = id.clone();
                    move |this, event: &gpui::KeyDownEvent, window, cx| {
                        let key = &event.keystroke;
                        let asks = matches!(key.key.as_str(), "enter" | "space" | "menu")
                            || key.key == "f10" && key.modifiers.shift;
                        if asks && focus.is_focused(window) {
                            cx.stop_propagation();
                            this.open_menu(&id, at.get().into(), window, cx);
                        }
                    }
                }))
                .children(place)
                .when_some(over_row, |row, over| row.on_hover(over))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener({
                        let id = id.clone();
                        move |this, event: &gpui::MouseDownEvent, window, cx| {
                            this.open_menu(&id, event.position.into(), window, cx);
                        }
                    }),
                )
                .child(
                    div()
                        .along()
                        .flex_1()
                        .min_w_0()
                        .when(end, Sides::justify_to_end)
                        // The room behind a bubble that its menu takes.
                        .when(menu == Menu::Beside, |beside| beside.pe(px(TOOLS + 8.)))
                        .child(body),
                )
                .children(tools),
        )
        .into_any_element()
}

/// What a message says: its words and what it answers, in its bubble. An app that is nobody's agent has none, and
/// neither has a voice, a picture that stands alone, or what is left of a message that was taken back.
fn said(
    timeline: &Timeline,
    post: &Post,
    layout: &Layout,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> Option<AnyElement> {
    if !post.is_whole() {
        return Some(gone(timeline, post, cx).into_any_element());
    }
    if let Some(shown) = post.presented() {
        let cards = post.links.as_deref().unwrap_or_default();
        let room = timeline.room_for_cards();
        return Some(shown.draw(&post.id, cards, room, links::follow, window, cx));
    }
    let origin = kinds::origin(post, cx);
    let mine = post.is_mine(&Workspace::of(cx).me.user.id);
    let voice = timeline.voice(post, cx);
    let agents = [
        post.sender.personal_agent,
        post.sender.organization_agent,
        post.sender.space_agent,
    ];
    let speaks = post.sender.kind == "person" || agents.contains(&Some(true));
    let ground = layout.style.fill(mine).ground(cx);
    let ground = ground.filter(|_| speaks && voice.is_none());
    let quote = quote(timeline, post, ground.is_some(), cx);
    let words = !post.text.is_empty()
        && voice.is_none()
        && timeline.task_of(post).is_none()
        && !timeline.card_says(post);
    let words = words.then(|| {
        let blocks = crate::text::without_addresses(timeline.shown_blocks(post), &carded(post));
        let large = (stickers::is_one(&post.text) || is_one_emoji(&post.text))
            && quote.is_none()
            && origin.is_none();
        let words = rich::blocks(&post.id, &blocks, timeline.room.people(), window, cx);
        let available = timeline.room_for_cards() - if ground.is_some() { px(24.) } else { px(0.) };
        let words = rich::with_preview(&post.id, &blocks, words, available, window, cx);
        let words = words.when(large, |words| words.text_size(px(36.)).line_height(px(48.)));
        (words, large, blocks.is_empty())
    });
    // An address that stands as a card below leaves nothing to be said.
    let words = words.filter(|(.., empty)| !empty);
    if origin.is_none() && quote.is_none() && voice.is_none() && words.is_none() {
        return None;
    }
    let large = words.as_ref().is_some_and(|(_, large, _)| *large);
    let ground = ground.filter(|_| !large);
    let body = bubble(ground, layout.at_end(mine))
        .children(quote)
        .children(origin)
        .children(voice)
        .children(words.map(|(words, ..)| words));
    let body = body.relative().named(format!("said {}", post.line(cx)));
    Some(body.into_any_element())
}

/// What the cards below a message stand for, by the ids their addresses end with.
fn carded(post: &Post) -> Vec<&str> {
    let links = post.links.as_deref().unwrap_or_default().iter();
    let links = links.filter(|card| card.state == "ok");
    let links = links.map(|card| card.r#ref.id.as_str());
    let approval = post.approval_card.as_ref();
    let approval = approval.and_then(|card| card.link.rsplit('/').next());
    let all = links.chain(approval);
    all.filter(|id| !id.is_empty()).collect()
}

fn shared_files(post: &Post) -> impl Iterator<Item = &Attachment> {
    // An app shows a file only where it was shared with the conversation.
    post.files.iter().filter(|file| {
        post.sender.kind != "app" || post.agent_answer.is_some() || file.shared.is_some()
    })
}

fn pictures(timeline: &Timeline, message: &str, file: &str, window: &mut Window, cx: &mut App) {
    let posts = timeline.root.iter().chain(timeline.posts()).filter(|post| {
        post.is_whole()
            && (!timeline.room.blocks(&post.sender.id) || timeline.revealed.contains(&post.id))
    });
    let pictures = posts.flat_map(|post| {
        shared_files(post)
            .filter(|item| card::is_picture(item))
            .map(move |item| {
                let selected = post.id == message && item.id == file;
                (
                    selected,
                    From::Workspace(item.id.clone()),
                    item.name.clone().unwrap_or_default().into(),
                )
            })
    });
    viewer::pictures(pictures, window, cx);
}

fn files(
    timeline: &Timeline,
    post: &Post,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> Option<Div> {
    let clip = post.clip.as_ref().map(|clip| clip.seconds);
    let shown: Vec<_> = shared_files(post).collect();
    (post.is_whole() && !shown.is_empty()).then(|| {
        let among = crate::resource::are_among(post);
        let room = timeline.room_for_cards();
        let files = shown.into_iter().map(|file| {
            let access = file
                .card
                .as_ref()
                .and_then(|card| timeline.access(card, post, cx));
            let player = timeline.players.get(&file.id);
            let more = card::Beside {
                clip,
                access,
                among,
                room: room.into(),
                player: player.map(|(player, _)| player.clone()),
            };
            let (message, id) = (post.id.clone(), file.id.clone());
            let open =
                cx.listener(move |this, _, window, cx| pictures(this, &message, &id, window, cx));
            card::draw(file, more, open, window, cx)
        });
        let files: Vec<_> = files.collect();
        // Four files stand two by two, as on the page.
        match among {
            true => {
                let columns = (files.len() == 4).then_some(2);
                crate::resource::side_by_side(files, room, columns)
            }
            false => {
                let files = row().flex_wrap().items_start().gap(px(8.)).children(files);
                files.max_w(room)
            }
        }
        .pt(px(4.))
    })
}

/// A message of someone one has blocked: it stays hidden until it is asked for.
fn hidden(timeline: &Timeline, post: &Post, cx: &mut Context<Timeline>) -> AnyElement {
    let id = post.id.clone();
    let show = inline_action(format!("show {id}"), cx.text("chat.dm.showPost"), cx)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.revealed.insert(id.clone());
            this.measure(&id, cx);
        }))
        .named("show-blocked");
    frame(&timeline.layout(), true, false, div())
        .child(
            row()
                .gap(px(6.))
                .child(quiet(cx.text("chat.dm.hiddenPost"), cx))
                .child(show),
        )
        .into_any_element()
}

/// What is left of a message that was taken back. The one who recalled it just now may write it again.
fn gone(timeline: &Timeline, post: &Post, cx: &mut Context<Timeline>) -> Div {
    let paint = cx.paint();
    let removed = post.removed.as_ref();
    let is = |what: Option<&String>, one: &str| what.is_some_and(|what| what == one);
    let recalled = removed.is_some_and(|removed| is(removed.kind.as_ref(), "recall"));
    // Whoever looks after the space or the workspace may take back what others said, where that is what taking back is.
    let by_another = removed.is_some_and(|removed| {
        let by = removed.by.as_ref();
        is(removed.mode.as_ref(), "recall") && (is(by, "manager") || is(by, "administrator"))
    });
    let name = [("name", (&post.sender.name).into())];
    let words = if by_another && !recalled {
        cx.text_with("chat.managerRemoved", &name)
    } else if !recalled {
        post.line(cx)
    } else if post.is_mine(&Workspace::of(cx).me.user.id) {
        cx.text("chat.youRecalled")
    } else {
        cx.text_with("chat.recalledBy", &name)
    };
    let again = timeline.recalled.get(&post.id).cloned().map(|draft| {
        inline_action(format!("again {}", post.id), cx.text("chat.reedit"), cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.write(draft.clone(), window, cx);
            }))
            .named("write-again")
    });
    row()
        .gap(px(4.))
        .italic()
        .text_color(paint.on_surface_variant)
        .says(words)
        .children(again)
}

/// The message this one answers.
fn quote(timeline: &Timeline, post: &Post, in_bubble: bool, cx: &App) -> Option<Div> {
    let quote = post.quote.as_ref().filter(|_| post.is_whole())?;
    let sender = quote.sender.as_ref();
    if sender.is_some_and(|sender| timeline.room.blocks(&sender.id)) {
        let words = quiet(cx.text("chat.dm.hiddenPost"), cx);
        return Some(div().child(words.relative().named("quote hidden")));
    }
    let text = quote
        .text
        .as_deref()
        .map(|text| crate::text::snippet(text, 240));
    let text = text.filter(|text| !text.is_empty());
    let words = match text {
        _ if quote.state == "unavailable" => cx.text("chat.quote.unavailable"),
        Some(text) => text.into(),
        None => cx.text(match quote.kind.as_deref() {
            Some("voice") => "chat.voice.message",
            Some("meeting") => "chat.meeting",
            _ => "chat.files",
        }),
    };
    let name = format!("quote {words}");
    let me = &Workspace::of(cx).me.user.id;
    let sender = quote.sender.as_ref().map(|sender| {
        if sender.id == *me {
            cx.text("chat.you")
        } else {
            sender.name.clone().into()
        }
    });
    let paint = cx.paint();
    let place = quote.message.as_ref().map(|message| {
        let place = RoomPlace::of(&post.conversation).thread(quote.thread.as_deref());
        place.message(message).route()
    });
    let body = column()
        .id(SharedString::from(format!("quote {}", post.id)))
        .relative()
        .ps(px(30.))
        .pe(px(10.))
        .py(px(10.))
        .line_height(px(20.))
        .map(|quote| match in_bubble {
            true => quote
                .m(px(2.))
                .rounded_t(px(18.))
                .rounded_b(px(8.))
                .bg(paint.surface),
            false => quote.mb(px(4.)).rounded(px(8.)).bg(paint.surface_tonal),
        })
        .child(
            div()
                .absolute()
                .starts_at(px(10.))
                .top(px(8.))
                .text_size(px(22.))
                .line_height(px(28.))
                .text_color(paint.primary)
                .child("\u{201c}"),
        )
        .children(sender.map(|name| div().font_weight(FontWeight::BOLD).says(name)))
        .child(div().line_clamp(3).text_ellipsis().says(words))
        .when_some(place, |quote, place| {
            quote
                .cursor_pointer()
                .hover(|quote| quote.bg(paint.surface_hover))
                .on_click(move |_, window, cx| open(place.clone(), window, cx))
        });
    Some(div().child(body.named(name)))
}

fn reactions(
    timeline: &Timeline,
    post: &Post,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> Option<Div> {
    let paint = cx.paint();
    let asked = secretary::received(timeline, post, cx);
    if !post.is_whole() || post.reactions.is_empty() && asked.is_empty() {
        return None;
    }
    let chips = post.reactions.iter().map(|given| {
        let mine = given.mine == Some(true);
        let emoji = given.emoji.clone().unwrap_or_default();
        let id = post.id.clone();
        let names = who(
            &timeline.room,
            given.people.as_deref().unwrap_or_default(),
            cx,
        );
        row()
            .id(SharedString::from(format!("{} {emoji}", post.id)))
            .relative()
            .gap(px(4.))
            .h(px(24.))
            .px(px(8.))
            .border_1()
            .rounded(px(12.))
            .text_size(px(12.))
            .font_weight(ows_ui::MEDIUM)
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(format!("{emoji} {names}"))
            .map(|chip| match mine {
                true => chip
                    .border_color(paint.primary)
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container),
                false => chip
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .hover(|chip| chip.bg(paint.surface_hover)),
            })
            .map(|chip| stickers::on_button(chip, &emoji, 14., false, window, cx))
            .says(given.count.unwrap_or(0).to_string())
            .tip(names)
            .on_click(cx.listener({
                let emoji = emoji.clone();
                move |this, _, window, cx| this.react(&id, &emoji, window, cx)
            }))
            .named(format!("reaction {emoji}"))
    });
    let chips: Vec<_> = chips.collect();
    let line = row().flex_wrap().gap(px(4.)).pt(px(4.));
    Some(line.children(asked).children(chips))
}

/// How the thread that began with this message goes on. It opens beside the conversation.
fn replies(timeline: &Timeline, post: &Post, cx: &App) -> Option<Div> {
    let state = post.message.replies.as_ref()?;
    let count = state.replies.unwrap_or(0);
    if count == 0 || timeline.thread.is_some() {
        return None;
    }
    let paint = cx.paint();
    let place = RoomPlace::of(&post.conversation)
        .thread(Some(&post.id))
        .route();
    let faces = state.repliers.as_deref().unwrap_or_default().iter().take(4);
    let faces = faces.map(|one| person(&one.id, one.name.clone(), one.picture.clone(), 20., cx));
    let unread = usize::try_from(state.unread.unwrap_or(0)).unwrap_or(0);
    let last = state.last_at.map(|at| quiet(cx.short(at), cx));
    let faces = faces.enumerate().map(|(at, face)| {
        div()
            .p(px(1.))
            .rounded(px(5.))
            .bg(paint.surface)
            .when(at > 0, |face| face.ms(px(-6.)))
            .child(face.square())
    });
    let words = cx.text_with("chat.replies", &[("count", count.into())]);
    let line = row()
        .id(SharedString::from(format!("replies {}", post.id)))
        .relative()
        .h(px(28.))
        .ms(px(-5.))
        .ps(px(4.))
        .pe(px(10.))
        .gap(px(6.))
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .aria_label(words.clone())
        .pressed(cx.paint().focus_ring)
        .hover(|line| line.bg(paint.surface).border_color(paint.outline_variant))
        .child(row().children(faces.collect::<Vec<_>>()))
        .child(
            div()
                .text_color(paint.primary)
                .font_weight(ows_ui::MEDIUM)
                .says(words),
        )
        .children(ows_ui::parts::count(unread, cx).map(|new| new.relative().named("replies-new")))
        .children(last)
        .on_click(move |_, window, cx| open(place.clone(), window, cx))
        .named(format!("replies {count}"));
    Some(row().pt(px(4.)).child(line))
}

/// A message that has not arrived yet, or could not.
pub fn draw_unsent(
    timeline: &Timeline,
    unsent: &Unsent,
    window: &mut Window,
    cx: &mut Context<Timeline>,
) -> AnyElement {
    let paint = cx.paint();
    let state = match &unsent.problem {
        None => quiet(cx.text("chat.sending"), cx).into_any_element(),
        Some(problem) => {
            let id = unsent.id.clone();
            row()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(paint.error)
                .says(cx.text("chat.notSent"))
                .says(problem.clone())
                .child(
                    inline_action(
                        format!("drop {}", unsent.id),
                        cx.text("chat.deleteMessage"),
                        cx,
                    )
                    .on_click(cx.listener({
                        let id = unsent.id.clone();
                        move |this, _, _, cx| this.drop_unsent(&id, cx)
                    }))
                    .named(format!("drop-unsent {}", unsent.draft.text)),
                )
                .child(
                    inline_action(format!("retry {id}"), cx.text("chat.retry"), cx)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.retry(id.clone(), window, cx);
                        }))
                        .named(format!("send-again {}", unsent.draft.text)),
                )
                .into_any_element()
        }
    };
    let picks = unsent.draft.picks.iter().filter_map(|pick| {
        let (kind, id) = pick.id.split_once(':')?;
        Some(crate::text::Named {
            place: pick.start..pick.start + pick.length,
            kind: kind.to_owned(),
            id: id.to_owned(),
        })
    });
    let picks: Vec<_> = picks.collect();
    let blocks = crate::text::message_blocks(&unsent.draft.text, &picks, true);
    let files = unsent.draft.files.iter().map(|file| {
        let icon = kind::mark(kind::of("", &file.name), 18., cx);
        row().gap(px(6.)).child(icon).says(file.name.clone())
    });
    let files: Vec<_> = files.collect();
    let layout = timeline.layout();
    let end = layout.at_end(true);
    let people = timeline.room.people();
    let words = rich::blocks(&unsent.id, &blocks, people, window, cx);
    let said = (!blocks.is_empty()).then(|| {
        let bubble = bubble(layout.style.own.ground(cx), end);
        bubble.child(words).opacity(0.6)
    });
    let body = column()
        .min_w_0()
        .max_w_full()
        .when(end, Sides::items_to_end)
        .when(!end, Sides::items_to_start)
        .children(said)
        .children(files)
        .child(state);
    frame(&layout, false, true, div())
        .child(
            div()
                .along()
                .flex_1()
                .min_w_0()
                .when(end, Sides::justify_to_end)
                .child(body),
        )
        .into_any_element()
}

/// Whether a message is one emoji and nothing else, which is drawn large.
fn is_one_emoji(text: &str) -> bool {
    let text = text.trim();
    let mut letters = text.chars();
    let begins = letters.next().map(u32::from).is_some_and(|letter| {
        matches!(letter, 0x2190..=0x21ff | 0x2300..=0x27bf | 0x2b00..=0x2bff | 0x1f000..=0x1ffff)
    });
    // A flag, a skin tone or a family is several characters that are drawn as one.
    let joined = |letter: char| matches!(u32::from(letter), 0x200d | 0xfe0f | 0x1f3fb..=0x1f3ff);
    let base = text.chars().filter(|letter| !joined(*letter)).count();
    let links = text.chars().filter(|letter| *letter == '\u{200d}').count();
    let flag = base == 2
        && text
            .chars()
            .all(|letter| matches!(u32::from(letter), 0x1f1e6..=0x1f1ff));
    begins && (base == links + 1 || flag)
}

#[cfg(test)]
mod tests {
    use super::is_one_emoji;

    #[test]
    fn one_emoji_alone_is_drawn_large() {
        for one in [
            "\u{1f44d}",
            " \u{2764}\u{fe0f} ",
            "\u{1f44d}\u{1f3fd}",
            "\u{1f1e9}\u{1f1ea}",
        ] {
            assert!(is_one_emoji(one), "{one}");
        }
        assert!(is_one_emoji("\u{1f468}\u{200d}\u{1f4bb}"));
        for more in ["\u{1f44d}\u{1f44d}", "ok \u{1f44d}", "", "\u{3002}", "a"] {
            assert!(!is_one_emoji(more), "{more}");
        }
    }
}
