//! The one card that appears by itself, whichever app is open: what is urgent at once, and the rest when the person
//! is free. The server decides both. Left alone, a card goes back into the list, unless it is urgent. The page's is
//! `modules/notifications/client/AttentionCard.tsx`.
//!
//! It shows only where the system's own notifications do not (`ows_ui::announce`): those reach the person whichever
//! program is in front.

use crate::{
    act::{self, LATER},
    detail::{Closed, Detail, warning},
    followups::{FollowUps, in_place},
    notice,
    pacing::Resume,
    suggestion,
    words::{comparison, facts, safe, sentence, source, text, title},
};
use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, Context, Div, Entity, FocusHandle, FontWeight,
    Global, IntoElement, Render, Role, SharedString, Subscription, Task, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants};
use ows_api::{
    Capability,
    notifications::{
        AttentionAct, AttentionActInput, AttentionCollapse, AttentionCollapseInput,
        AttentionDismiss, AttentionDismissInput, AttentionGet, AttentionGetInput,
        AttentionMutekind, AttentionMutekindInput, AttentionNextcard, AttentionNextcardInput,
        AttentionNextcardOutput, AttentionPresent, AttentionPresentInput, AttentionSnooze,
        AttentionSnoozeInput, NotificationRead, NotificationReadInput,
        attention_list::{Action, Item},
    },
};
use ows_ui::{
    Calls, Language, Named, Paints, Sides, When, Words, Workspace,
    announce::{Comes, Teller, is_in_place},
    clear, open_link,
    parts::{
        Worded, column, glyph, icon_button, lifted, quiet as small, row, small_button, symbol,
        toast, toast_problem, tonal,
    },
    quiet::{self, Quiet},
};
use std::{collections::HashSet, time::Duration};

/// How often it is asked again: a meeting ends and a "later" is over without a word.
const AGAIN: Duration = Duration::from_secs(30);

/// Where the card of a suggestion stands, and how wide it is. The page has it 8 pixels under its bar as well.
const UNDER_BAR: f32 = 52.;
const MARGIN: f32 = 16.;
const PRIVATE: f32 = 420.;

struct Card {
    next: AttentionNextcardOutput,
    resume: Resume,
    /// What the server was told is shown.
    presented: HashSet<String>,
    /// Whether the times of "later" are open.
    later: bool,
    hovered: bool,
    busy: bool,
    detail: Option<(Entity<Detail>, Subscription)>,
    /// What the agent follows up, where the card is of that.
    followed: FollowUps,
    focus: FocusHandle,
    /// Whether the system tells the person, and what it is told.
    teller: Entity<Teller>,
    /// Runs while the card is left alone.
    alone: Option<Task<()>>,
    _heard: Vec<Subscription>,
}

/// The card of each window, for whoever wants to show the details over what is open there.
#[derive(Default)]
struct Cards(Vec<(AnyWindowHandle, WeakEntity<Card>)>);
impl Global for Cards {}

/// The view of `ows_ui::workspace::over`.
pub fn view(window: &mut Window, cx: &mut App) -> AnyView {
    let card = cx.new(|cx| Card::new(window, cx));
    let here = window.window_handle();
    let cards = &mut cx.default_global::<Cards>().0;
    cards.retain(|(of, card)| *of != here && card.upgrade().is_some());
    cards.push((here, card.downgrade()));
    card.into()
}
/// Whether the person is asked the same where they are, as in a call or under their message: a card over it would only
/// say it twice. What is urgent comes up all the same.
fn is_asked(item: &Item) -> bool {
    let request = item
        .link
        .as_deref()
        .and_then(|link| link.strip_prefix("/#/requests/"));
    item.level != "P0" && request.is_some_and(is_in_place)
}

/// Shows everything about an item over whatever is open, as a card of it does.
pub fn open(item: &Item, window: &mut Window, cx: &mut App) {
    show(item.id.clone(), suggestion::is_private(item), window, cx);
}
/// The same where no more than its id is known. What it is, it says when it was read.
pub fn open_by_id(id: String, window: &mut Window, cx: &mut App) {
    show(id, false, window, cx);
}
fn show(id: String, private: bool, window: &mut Window, cx: &mut App) {
    let here = window.window_handle();
    let cards = cx.try_global::<Cards>();
    let card = cards.and_then(|cards| cards.0.iter().find(|(of, _)| *of == here));
    if let Some(card) = card.and_then(|(_, card)| card.upgrade()) {
        card.update(cx, |card, cx| card.show(id, private, window, cx));
    }
}

impl Card {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            next: AttentionNextcardOutput::default(),
            resume: Resume::None,
            presented: HashSet::new(),
            later: false,
            hovered: false,
            busy: false,
            detail: None,
            followed: FollowUps::new("card"),
            focus: cx.focus_handle(),
            teller: Teller::of(cx),
            alone: None,
            _heard: vec![],
        };
        if !Workspace::of(cx).has("notifications") {
            return this;
        }
        let kinds = &[
            "notifications.",
            "chat.preference.changed",
            "calendar.event.",
        ];
        let quiet = Quiet::of(cx);
        this._heard = vec![
            cx.follow(kinds, Self::read),
            cx.observe_in(&quiet, window, |this, quiet, _, cx| this.pause(&quiet, cx)),
            cx.observe(&this.teller, |this, _, cx| {
                this.hand_over(cx);
                cx.notify();
            }),
            cx.observe_keystrokes(|this, event, window, cx| {
                let plain =
                    event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
                // A key that something else answered is not meant for the card.
                if plain && event.action.is_none() && !window.has_active_dialog(cx) {
                    this.escape(window, cx);
                }
            }),
        ];
        this.read(cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(AGAIN).await;
                let asked = this.update(cx, |this: &mut Self, cx| this.read(cx));
                if asked.is_err() {
                    return;
                }
            }
        })
        .detach();
        this
    }

    /// Do not disturb began or ended.
    fn pause(&mut self, quiet: &Entity<Quiet>, cx: &mut Context<Self>) {
        if quiet.read(cx).until(cx.clock()).is_some() {
            self.resume = Resume::Quiet;
            self.next.item = None;
            self.later = false;
        }
        self.read(cx);
        cx.notify();
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let input = AttentionNextcardInput {
            resume: self.resume.window(),
        };
        cx.read::<AttentionNextcard>("", input, |this, answer, cx| {
            // Without an answer the card stays as it is.
            let Ok(next) = answer else { return };
            this.resume = std::mem::take(&mut this.resume).after(&next);
            let quiet = Quiet::of(cx);
            quiet.update(cx, |quiet, cx| {
                quiet.heard(next.paused_until, next.focus_until, cx);
            });
            this.teller.update(cx, |teller, _| teller.busy = next.busy);
            let paused = next.paused_until.or(next.focus_until).is_some();
            match &this.next.item {
                Some(item) if next.item.is_none() && next.busy && !paused => {
                    this.look_again(item.id.clone(), next, cx);
                }
                _ => this.take(next, cx),
            }
        });
    }
    /// While the person is busy the server names no card. The one that is there may be done with, or a meeting may have
    /// begun under it: then it stays.
    fn look_again(&mut self, id: String, next: AttentionNextcardOutput, cx: &mut Context<Self>) {
        cx.call::<AttentionGet>(AttentionGetInput { id }, move |this, answer, cx| {
            let item = match answer {
                Ok(answer) => Some(answer.item).filter(is_open),
                Err(_) => this.next.item.clone(),
            };
            this.take(AttentionNextcardOutput { item, ..next }, cx);
        });
    }
    fn take(&mut self, next: AttentionNextcardOutput, cx: &mut Context<Self>) {
        let id = |of: &AttentionNextcardOutput| of.item.as_ref().map(|item| item.id.clone());
        if id(&self.next) != id(&next) {
            (self.later, self.alone) = (false, None);
        }
        if let Some(item) = &next.item
            && matches!(item.state.as_str(), "new" | "snoozed")
            && self.presented.insert(item.id.clone())
        {
            let id = item.id.clone();
            let input = AttentionPresentInput { id: id.clone() };
            cx.call::<AttentionPresent>(input, move |this, answer, _| {
                if answer.is_err() {
                    this.presented.remove(&id);
                }
            });
        }
        self.next = next;
        self.hand_over(cx);
        cx.notify();
    }

    /// Where the system tells the person, it is told of what comes now, and no card shows. The item gives way to the
    /// next one after the time a card has. What stands in the notification center was not passed over for that.
    fn hand_over(&mut self, cx: &mut Context<Self>) {
        if !self.teller.read(cx).by_system {
            return;
        }
        let Some(item) = &self.next.item else {
            return;
        };
        let (id, waits) = (item.id.clone(), item.level != "P0");
        self.teller.update(cx, |_, cx| cx.emit(Comes(id)));
        if waits && self.alone.is_none() {
            self.leave_alone(cx);
        }
    }
    fn leave_alone(&mut self, cx: &mut Context<Self>) {
        let seconds = self.next.card_collapse_seconds.max(5) as u64;
        self.alone = Some(cx.spawn(async move |this, cx| {
            let time = Duration::from_secs(seconds);
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| this.collapse(cx));
        }));
    }

    /// Lets the card go back into the list after a while, if nobody touches it. What is urgent stays.
    fn pace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.teller.read(cx).by_system {
            return;
        }
        // Once it is gone, neither the pointer nor the keys are at it. Nobody says so of what is not there any more.
        if self.next.item.is_none() {
            self.hovered = false;
            if self.focus.is_focused(window) {
                window.defer(cx, |window, cx| window.blur(cx));
            }
        }
        let item = self.next.item.as_ref();
        let stays = item.is_none_or(|item| item.level == "P0")
            || self.later
            || self.hovered
            || self.busy
            || self.detail.is_some()
            || self.focus.contains_focused(window, cx)
            || window.has_active_dialog(cx);
        if stays {
            self.alone = None;
        } else if self.alone.is_none() {
            self.leave_alone(cx);
        }
    }
    fn collapse(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.next.item.take() else {
            return;
        };
        let input = AttentionCollapseInput {
            id: item.id,
            unshown: self.teller.read(cx).by_system.then_some(true),
        };
        cx.call::<AttentionCollapse>(input, |this, _, cx| this.read(cx));
        cx.notify();
    }
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.detail.take().is_some() || std::mem::take(&mut self.later) {
            return cx.notify();
        }
        // Escape is for what the person is at. Pressed anywhere else, the card has no part in it.
        let at_it = self.hovered || self.focus.contains_focused(window, cx);
        let urgent = |item: &Item| item.level == "P0";
        if at_it && self.next.item.as_ref().is_some_and(|item| !urgent(item)) {
            if self.focus.contains_focused(window, cx) {
                window.blur(cx);
            }
            self.collapse(cx);
        }
    }

    /// Does something with the item. The next card comes with the answer.
    fn send<C: Capability>(
        &mut self,
        input: C::Input,
        done: impl FnOnce(&C::Output, &mut Window, &mut App) + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.call_in::<C>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    this.next.item = None;
                    done(&answer, window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
            cx.notify();
        });
        cx.notify();
    }
    fn act(&mut self, item: Item, action: Action, window: &Window, cx: &mut Context<Self>) {
        let input = AttentionActInput {
            id: item.id.clone(),
            action_id: action.id.clone(),
            via: "card".into(),
            ..Default::default()
        };
        self.send::<AttentionAct>(
            input,
            move |answer, window, cx| {
                let after = Item {
                    can_undo: answer.item.can_undo,
                    ..item
                };
                act::done(&after, &action, window, cx);
            },
            window,
            cx,
        );
    }
    fn dismiss(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        let input = AttentionDismissInput { id: id.clone() };
        self.send::<AttentionDismiss>(
            input,
            |_, window, cx| act::dismissed(id, window, cx),
            window,
            cx,
        );
    }
    fn snooze(&mut self, id: String, after: i64, window: &Window, cx: &mut Context<Self>) {
        self.presented.remove(&id);
        let input = AttentionSnoozeInput {
            id,
            until: cx.clock().now().timestamp().as_millisecond() + after,
        };
        let said = cx.text("notices.attention.snoozed");
        self.send::<AttentionSnooze>(input, |_, window, cx| toast(said, window, cx), window, cx);
    }
    fn mute(&mut self, item: &Item, window: &Window, cx: &mut Context<Self>) {
        let input = AttentionMutekindInput {
            kind: item.kind.clone(),
            item_id: Some(item.id.clone()),
        };
        let said = cx.text("notices.attention.mutedKind");
        self.send::<AttentionMutekind>(input, |_, window, cx| toast(said, window, cx), window, cx);
    }
    fn show(&mut self, id: String, private: bool, window: &mut Window, cx: &mut Context<Self>) {
        let detail = cx.new(|cx| Detail::new(id, private, window, cx));
        let closed = cx.subscribe(&detail, |this, _, _: &Closed, cx| {
            this.detail = None;
            this.read(cx);
            cx.notify();
        });
        self.detail = Some((detail, closed));
        cx.notify();
    }

    fn head(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let language = cx.language();
        let paint = cx.paint();
        let from = item.provenance.as_ref();
        let content = from.filter(|from| from.outside_org || from.trigger_kind == "content");
        let content = content.map(|from| {
            let id = if from.outside_org {
                "notices.attention.externalContent"
            } else {
                "notices.attention.contentTriggered"
            };
            let said = match &from.source_label {
                Some(label) => format!("{} \u{b7} {label}", cx.text(id)).into(),
                None => cx.text(id),
            };
            notice::note(said, cx).when(from.outside_org, |note| {
                note.bg(paint.warning_container)
                    .text_color(paint.on_warning_container)
            })
        });
        let face = match &item.personal_agent {
            Some(agent) => notice::agent_face(agent, 32., cx).into_any_element(),
            None => row()
                .flex_none()
                .justify_center()
                .size(px(32.))
                .rounded(px(8.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .child(symbol("notifications").size(px(18.)))
                .into_any_element(),
        };
        let id = item.id.clone();
        // What stands here in place is not done with by closing it: it goes back into the list.
        let stays = in_place(item);
        let close = match stays {
            true => "notices.review.hide",
            false => "notices.attention.dismiss",
        };
        row()
            .gap(px(12.))
            .child(face)
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(px(8.))
                    .gap_y(px(4.))
                    .children(
                        item.personal_agent.as_ref().map(|agent| {
                            div().font_weight(ows_ui::MEDIUM).says(agent.name.clone())
                        }),
                    )
                    .child(small(source(language, item), cx).text_size(px(13.)))
                    .children(notice::level(item, cx))
                    .children(notice::behalf(item, cx))
                    .children(content),
            )
            .child(
                icon_button("card-close", "close", cx.text(close))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, window, cx| match stays {
                        true => this.collapse(cx),
                        false => this.dismiss(id.clone(), window, cx),
                    }))
                    .named("card-close"),
            )
    }

    /// The title, what it is about, and what was counted, each once.
    fn words(&self, item: &Item, cx: &App) -> Div {
        let language = cx.language();
        let paint = cx.paint();
        let title = title(language, item);
        let mut lines: Vec<SharedString> = vec![];
        // A to-do's title says already when it is due and how much it presses.
        let reason = item.level_reason.as_ref();
        let reason = reason.filter(|_| item.kind != "todos.task.due" || item.level == "P0");
        let counted = comparison(item).and(item.facts.as_ref());
        let counted = counted.map(|of| facts(language, of));
        if let Some(counted) = counted.filter(|counted| !counted.is_empty()) {
            let mut line = counted[..counted.len().min(2)]
                .iter()
                .map(SharedString::as_ref)
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
            if counted.len() > 2 {
                let given = [("count", (counted.len() - 2).into())];
                line += &format!(" {}", cx.text_with("notices.attention.moreFacts", &given));
            }
            lines.push(line.into());
        } else {
            if let Some(body) = item
                .body
                .as_ref()
                .filter(|body| !body.is_empty())
                .or(reason)
            {
                lines.push(text(language, item, body));
            }
        }
        let known = |line: &SharedString| line.is_empty() || *line == title;
        lines.retain(|line| !known(line));
        // What was counted has a ground of its own.
        let counted = SharedString::from(counted_line(language, item, cx));
        let counted = Some(counted).filter(|line| !known(line) && !lines.contains(line));
        let counted = counted.map(|line| {
            div()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .text_size(px(12.))
                .line_height(px(16.))
                .says(line)
        });
        column()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(3)
                    .text_ellipsis()
                    .says(title),
            )
            .children(lines.into_iter().map(|line| {
                div()
                    .line_clamp(4)
                    .text_ellipsis()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(paint.on_surface_variant)
                    .says(line)
            }))
            .children(counted)
    }

    fn buttons(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let language = cx.language();
        let compare = comparison(item);
        let primary = main_action(item).cloned();
        let unread = item.requires_detail_review && item.opened_at.is_none();
        let direct = primary.filter(|_| !unread && compare.is_none());
        let (id, private) = (item.id.clone(), suggestion::is_private(item));
        let muted = item.clone();
        let plain = |name: &'static str, label: SharedString, main: bool, cx: &App| {
            let button = small_button(name).worded(label).disabled(self.busy);
            // Only what decides has the full color.
            match main {
                true if name == "card-act" => button.primary(),
                true => tonal(button, cx),
                false => button.ghost().text_color(cx.paint().primary),
            }
        };
        // What an agent only tells leads to the conversation with it.
        let talk = safe(item.link.as_deref()).filter(|link| {
            item.personal_agent.is_some() && link.ends_with("#/chat/agent") && tells(item)
        });
        let read = match talk.map(str::to_owned) {
            Some(link) => {
                let done = item
                    .personal_agent
                    .as_ref()
                    .is_some_and(|it| it.state == "done");
                let label = if done {
                    "notices.attention.viewResult"
                } else {
                    "notices.attention.openConversation"
                };
                plain("card-details", cx.text(label), true, cx).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let input = NotificationReadInput {
                            ids: Some(vec![id.clone()]),
                            read: Some(true),
                            all: None,
                        };
                        let link = link.clone();
                        this.send::<NotificationRead>(
                            input,
                            move |_, window, cx| open_link(&link, window, cx),
                            window,
                            cx,
                        );
                    },
                ))
            }
            None => {
                let main = direct.is_none() && compare.is_none();
                plain(
                    "card-details",
                    cx.text("notices.attention.viewDetails"),
                    main,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.show(id.clone(), private, window, cx);
                }))
            }
        };
        let changes = compare.map(|link| {
            let label = sentence(language, "Compare changes");
            plain("card-compare", label, true, cx)
                .on_click(move |_, window, cx| open_link(&link, window, cx))
                .named("card-compare")
        });
        let direct = direct.map(|action| {
            let label = sentence(language, &action.label);
            let item = item.clone();
            plain("card-act", label, true, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(item.clone(), action.clone(), window, cx);
                }))
                .named("card-act")
        });
        row()
            .pt(px(4.))
            .gap(px(8.))
            .flex_wrap()
            .child(
                icon_button(
                    "card-mute",
                    "notifications_off",
                    cx.text("notices.attention.stopSuggesting"),
                )
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.mute(&muted, window, cx);
                }))
                .named("card-mute"),
            )
            .child(div().flex_1())
            .child(self.later(cx))
            .child(read.named("card-details"))
            .children(changes)
            .children(direct)
    }

    fn later(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        small_button("card-later")
            .ghost()
            .text_color(cx.paint().primary)
            .icon(glyph("schedule"))
            .worded(cx.text("notices.attention.later"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.later = !this.later;
                cx.notify();
            }))
            .named("card-later")
    }

    fn times(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let times = LATER.map(|(name, label, after)| {
            let id = item.id.clone();
            small_button(name)
                .flex_1()
                .worded(cx.text(label))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.snooze(id.clone(), after, window, cx);
                }))
                .named(format!("card {name}"))
        });
        let paint = cx.paint();
        column()
            .pt(px(12.))
            .gap(px(8.))
            .border_t_1()
            .border_color(paint.divider_soft)
            .child(row().gap(px(8.)).children(times))
            .child(
                small_button("card-quiet")
                    .ghost()
                    .w_full()
                    .bg(paint.surface_container)
                    .text_color(paint.primary)
                    .icon(glyph("bedtime"))
                    .worded(cx.text("ui.quiet"))
                    .on_click(|_, window, cx| quiet::ask(window, cx))
                    .named("card-quiet"),
            )
    }

    fn draw(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let urgent = item.level == "P0";
        let unread = item.requires_detail_review && item.opened_at.is_none();
        let warnings: Vec<_> = [
            (unread, "notices.attention.reviewRequired"),
            (
                item.decision && !item.can_undo,
                "notices.attention.cannotUndo",
            ),
        ]
        .into_iter()
        .filter(|(holds, _)| *holds && main_action(item).is_some())
        .map(|(_, id)| cx.text(id).to_string())
        .collect();
        self.followed.keep([item], window, cx);
        // The agent's app says what it follows up, and has the way on beside "Later".
        let said = match self.followed.part(item) {
            Some(part) => {
                let way_on = part.aside(window, cx);
                let view = part.view();
                let buttons = row().pt(px(4.)).gap(px(8.)).flex_wrap().justify_to_end();
                let buttons = buttons.child(self.later(cx)).children(way_on);
                vec![view.into_any_element(), buttons.into_any_element()]
            }
            None => {
                let warnings = (!warnings.is_empty()).then(|| warning(warnings.join(" "), cx));
                let words = self.words(item, cx).into_any_element();
                let words = std::iter::once(words);
                let words = words.chain(warnings.map(IntoElement::into_any_element));
                let buttons = self.buttons(item, cx).into_any_element();
                words.chain([buttons]).collect()
            }
        };
        column()
            .id("attention-card")
            .role(if urgent { Role::Alert } else { Role::Region })
            .aria_label(title(cx.language(), item))
            .track_focus(&self.focus)
            .occlude()
            .relative()
            .w_full()
            .max_h_full()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(12.))
            .pb(px(16.))
            .rounded(px(12.))
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .map(|card| {
                if urgent {
                    card.border_2()
                } else {
                    card.border_1()
                }
            })
            .border_color(if urgent {
                paint.error
            } else {
                paint.outline_variant
            })
            .shadow(lifted())
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.hovered = *over;
                cx.notify();
            }))
            .child(self.head(item, cx))
            .children(said)
            .children(self.later.then(|| self.times(item, cx)))
            .named(format!("card {}", item.level))
            .into_any_element()
    }
}

/// The action a card offers: the one that is marked, or the first.
fn main_action(item: &Item) -> Option<&Action> {
    let marked = item
        .actions
        .iter()
        .find(|action| action.primary == Some(true));
    marked.or(item.actions.first())
}
/// Whether nobody dealt with it yet, here or elsewhere.
fn is_open(item: &Item) -> bool {
    let state = item.state.as_str();
    let put_away = state == "new" && item.collapsed_at.is_some();
    matches!(state, "new" | "presented") && !put_away && item.read_at.is_none()
}
/// Whether an item only says something.
fn tells(item: &Item) -> bool {
    !item.decision && !item.requires_detail_review && item.actions.is_empty()
}
/// What was counted, in one line.
fn counted_line(language: Language, item: &Item, cx: &App) -> String {
    let Some(of) = &item.facts else {
        return String::new();
    };
    let mut said = facts(language, of);
    if of.kind != "document" || said.is_empty() {
        for (id, count) in [
            ("notices.attention.factsCellsDeleted", of.cells_removed),
            (
                "notices.attention.factsParagraphsDeleted",
                of.paragraphs_removed,
            ),
        ] {
            if let Some(count) = count.filter(|count| *count > 0) {
                said.push(cx.text_with(id, &[("count", count.into())]));
            }
        }
        if of.reaches_external == Some(true) {
            said.push(cx.text("notices.attention.factsExternal"));
        }
    }
    let said: Vec<_> = said.iter().map(SharedString::as_ref).collect();
    said.join(" \u{b7} ")
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.pace(window, cx);
        let item = self.next.item.clone();
        let detail = self.detail.as_ref().map(|(detail, _)| detail.clone());
        let by_system = self.teller.read(cx).by_system;
        let card = item.filter(|item| detail.is_none() && !by_system && !is_asked(item));
        let card = card.map(|item| self.draw(&item, window, cx));
        // Its places are counted from the edges of the window.
        div()
            .absolute()
            .inset_0()
            .children(clear::over(card, window, cx))
            .children(detail.map(|detail| {
                let private = detail.read(cx).is_private();
                let over = div()
                    .id("over-details")
                    .occlude()
                    .absolute()
                    .border_color(cx.paint().outline_variant)
                    .shadow(lifted());
                let over = if private {
                    // A suggestion is as high as it needs to be, under the bar where the bell is.
                    let room = window.viewport_size();
                    let top = px(UNDER_BAR).min(room.height * 0.12);
                    over.flex()
                        .flex_col()
                        .top(top)
                        .ends_at(px(MARGIN))
                        .w(px(PRIVATE).min(room.width - px(2. * MARGIN)))
                        .max_h(room.height - top - px(MARGIN))
                        .border_1()
                        .rounded(px(20.))
                } else {
                    over.top(px(44.))
                        .bottom_0()
                        .at_end()
                        .w(px(460.))
                        .border_s_1()
                };
                over.child(detail)
            }))
    }
}
