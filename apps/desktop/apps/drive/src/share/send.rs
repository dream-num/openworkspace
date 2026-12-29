//! Sending a file to people, group chats and departments, with the role that they get by it: the page's
//! `SendPanel.tsx`. Chat grants the role with the message, so that nobody has it without the card.

use super::{
    field::{Field, Finds, Happened, is_room, sender},
    found::{CHAT, Pick, path},
    look::{Choice, Shape, caption, choose, filled, foot, impact, refusal, under},
    panel::Leave,
    rules::sent,
};
use crate::file::File;
use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, TextareaState},
};
use ows_api::{
    chat::{ConversationCreate, ConversationCreateInput, MessageSend, MessageSendInput},
    organization::{DepartmentList, DepartmentListInput, department_list::Department},
};
use ows_client::{CallError, new_id};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words, Workspace,
    fields::Offer,
    look::over,
    parts::{area, bare, button, column, row, symbol, tiny_icon_button},
    radio::Radio,
    route::Route,
    share::{Delivery, Policy, Publication},
};

/// The longest message that goes along, as on the page.
const LONGEST: usize = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Channel {
    Person,
    Room,
    Department,
}
impl Channel {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Person, "person", "person_add"),
        (Self::Room, "room", "group"),
        (Self::Department, "department", "corporate_fare"),
    ];
}

/// What they get by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gets {
    /// The address where they answer, and nothing of the answers.
    Reply,
    /// A card of the file, which opens for whoever could open it before.
    Unchanged,
    Role(&'static str),
}
impl Gets {
    fn name(self) -> &'static str {
        match self {
            Self::Reply => "reply",
            Self::Unchanged => "unchanged",
            Self::Role(role) => role,
        }
    }
}

pub struct Send {
    file: Option<File>,
    policy: Option<Policy>,
    publication: Option<Publication>,
    channel: Channel,
    field: Entity<Field>,
    /// The departments that are chosen: each stands for the conversation of its people.
    chosen: Vec<Pick>,
    departments: Option<Vec<Department>>,
    gets: Gets,
    note: Entity<TextareaState>,
    /// The same for each time it is tried: a message that arrived is not sent again.
    batch: String,
    delivered: usize,
    /// Where the last one went, once all are sent.
    sent: Option<(String, String)>,
    failure: Option<SharedString>,
    sender: (String, String),
    pub busy: bool,
    _heard: Vec<Subscription>,
}
impl EventEmitter<Leave> for Send {}

impl Send {
    pub fn new(
        file: Option<File>,
        delivery: Delivery,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder(cx.text("drive.share.send.note"))
        });
        let heard = cx.subscribe_in(&note, window, |this, note, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                let text = note.read(cx).value();
                if text.chars().count() > LONGEST {
                    let text: String = text.chars().take(LONGEST).collect();
                    note.update(cx, |note, cx| note.set_value(text, window, cx));
                }
                this.anew(cx);
            }
        });
        let (field, picks) = Self::field_for(Channel::Person, window, cx);
        let mut this = Self {
            file,
            policy: delivery.policy,
            publication: delivery.publication,
            channel: Channel::Person,
            field,
            chosen: vec![],
            departments: None,
            gets: Gets::Unchanged,
            note,
            batch: new_id(),
            delivered: 0,
            sent: None,
            failure: None,
            sender: sender(cx),
            busy: false,
            _heard: vec![heard, picks],
        };
        this.gets = this.usual();
        this
    }
    fn field_for(
        channel: Channel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<Field>, Subscription) {
        let finds = match channel {
            Channel::Room => Finds::Rooms,
            _ => Finds::People,
        };
        let hint = cx.text("drive.share.send.choose");
        let field = cx.new(|cx| Field::new(finds, hint, window, cx));
        let heard = cx.subscribe(&field, |this, _, event, cx| {
            if matches!(event, Happened::Chosen) {
                this.others(cx);
            }
        });
        (field, heard)
    }

    /// What they get unless the person says otherwise: never more access than they have.
    fn usual(&self) -> Gets {
        match self.publication {
            Some(_) => Gets::Reply,
            None => Gets::Unchanged,
        }
    }
    fn targets(&self, cx: &gpui::App) -> Vec<Pick> {
        match self.channel {
            Channel::Department => self.chosen.clone(),
            _ => self.field.read(cx).chosen().to_vec(),
        }
    }
    /// Another message is another one for the workspace.
    fn anew(&mut self, cx: &mut Context<Self>) {
        self.batch = new_id();
        self.failure = None;
        cx.notify();
    }
    /// It goes to others now: what they get begins at the usual again.
    fn others(&mut self, cx: &mut Context<Self>) {
        self.gets = self.usual();
        self.delivered = 0;
        self.anew(cx);
    }
    fn go_through(&mut self, channel: Channel, window: &mut Window, cx: &mut Context<Self>) {
        if self.channel == channel {
            return;
        }
        self.channel = channel;
        self.chosen.clear();
        let (field, heard) = Self::field_for(channel, window, cx);
        self.field = field;
        self._heard.truncate(1);
        self._heard.push(heard);
        self.others(cx);
        if channel == Channel::Department {
            cx.call::<DepartmentList>(DepartmentListInput::default(), |this, answer, cx| {
                match answer {
                    Ok(answer) => {
                        let departments = answer.departments.into_iter();
                        let rooms = departments.filter(|one| one.chat_space_id.is_some());
                        this.departments = Some(rooms.collect());
                    }
                    Err(error) => this.failure = Some(cx.problem(&error)),
                }
            });
        }
    }

    fn roles(&self) -> Vec<&'static str> {
        sent(self.file.as_ref(), self.policy.as_ref())
    }
    fn is_unpublished(&self) -> bool {
        self.publication
            .as_ref()
            .is_some_and(|publication| publication.reply.is_none())
    }
    /// The address that goes along with the words, of a thing that has one for whoever answers.
    fn link(&self) -> Option<String> {
        let publication = self.publication.as_ref()?;
        match self.gets {
            Gets::Reply => publication.reply.clone(),
            _ => Some(publication.manage.clone()),
        }
    }
    fn is_blocked(&self, cx: &gpui::App) -> bool {
        let has_what_goes = match self.gets {
            Gets::Reply => self.link().is_some(),
            Gets::Unchanged => self.file.is_some(),
            Gets::Role(role) => self.file.is_some() && self.roles().contains(&role),
        };
        self.busy || !has_what_goes || self.targets(cx).is_empty() || self.sender != sender(cx)
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_blocked(cx) {
            return;
        }
        let origin = Workspace::of(cx).api.address().to_string();
        let note = self.note.read(cx).value().trim().to_owned();
        let link = self.link().map(|link| format!("{origin}/{link}"));
        let words = [Some(note).filter(|note| !note.is_empty()), link];
        let text = words.into_iter().flatten().collect::<Vec<_>>().join("\n");
        let file = match self.gets {
            Gets::Reply => None,
            _ => self.file.as_ref().map(|file| file.id.clone()),
        };
        let role = match self.gets {
            Gets::Role(role) => Some(role.to_owned()),
            _ => None,
        };
        let (targets, batch, before) = (self.targets(cx), self.batch.clone(), self.delivered);
        let (user, workspace) = self.sender.clone();
        (self.busy, self.failure) = (true, None);
        self.field.update(cx, |field, _| field.off = true);
        cx.notify();
        cx.work_in(
            window,
            move |api| {
                let mut done = 0;
                let mut last = String::new();
                for one in &targets {
                    let answer = (|| {
                        let conversation = if is_room(one) {
                            one.id.clone()
                        } else {
                            let input = ConversationCreateInput {
                                kind: "direct".into(),
                                people: vec![one.id.clone()],
                                ..Default::default()
                            };
                            api.call::<ConversationCreate>(&input)?.id
                        };
                        api.call::<MessageSend>(&MessageSendInput {
                            conversation: conversation.clone(),
                            text: Some(text.clone()),
                            id: Some(format!("{batch}-{}", before + done)),
                            expected_workspace: Some(workspace.clone()),
                            expected_user: Some(user.clone()),
                            files: file.clone().map(|file| vec![file]),
                            share: role.clone().filter(|_| file.is_some()),
                            ..Default::default()
                        })?;
                        Ok::<_, CallError>(conversation)
                    })();
                    match answer {
                        Ok(conversation) => (done, last) = (done + 1, conversation),
                        Err(error) => return (done, last, Some(error)),
                    }
                }
                (done, last, None)
            },
            |this, (done, last, error), window, cx| {
                this.busy = false;
                this.delivered += done;
                this.field.update(cx, |field, _| field.off = false);
                let mut left = this.targets(cx);
                match error {
                    None => {
                        let name = left.first().map(|one| one.name.clone());
                        this.sent = Some((last, name.unwrap_or_default()));
                    }
                    Some(error) => {
                        left.drain(..done);
                        match this.channel {
                            Channel::Department => this.chosen = left,
                            _ => this
                                .field
                                .update(cx, |field, cx| field.set(left, window, cx)),
                        }
                        this.failure = Some(cx.problem(&error));
                    }
                }
            },
        );
    }

    fn label(&self, gets: Gets, cx: &gpui::App) -> SharedString {
        match (gets, &self.policy) {
            (Gets::Reply, _) => cx.text("drive.share.send.reply"),
            (Gets::Unchanged, _) => cx.text("drive.share.send.noChange"),
            (Gets::Role(role), Some(policy)) => (policy.label)(role, cx),
            (Gets::Role(role), None) => cx.text(&format!("drive.role.{role}")),
        }
    }
    fn meaning(&self, gets: Gets, cx: &gpui::App) -> SharedString {
        let role = match gets {
            Gets::Reply if self.is_unpublished() => {
                return cx.text("drive.share.send.unpublished");
            }
            Gets::Reply => return cx.text("drive.share.send.restricted"),
            Gets::Unchanged => return cx.text("drive.share.send.sameHint"),
            Gets::Role(role) => role,
        };
        let own = self.policy.and_then(|policy| (policy.hint)(role, cx));
        own.unwrap_or_else(|| {
            cx.text(match role {
                "viewer" => "drive.share.send.viewHint",
                "commenter" => "drive.share.send.commentHint",
                _ => "drive.share.send.editHint",
            })
        })
    }

    fn draw_channels(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let ring = paint.focus_ring;
        let buttons = Channel::ALL.map(|(channel, id, icon)| {
            let on = self.channel == channel;
            row()
                .id(id)
                .relative()
                .role(Role::Button)
                .aria_selected(on)
                .aria_label(cx.text(&format!("drive.share.send.{id}")))
                .tab_index(0)
                .flex_auto()
                .justify_center()
                .gap(px(6.))
                .min_h(px(40.))
                .py(px(8.))
                .px(px(4.))
                .rounded(px(8.))
                .border_2()
                .border_color(gpui::transparent_black())
                .focus_visible(move |button| button.border_color(ring))
                .text_color(paint.on_surface_variant)
                .when(on, |button| {
                    button
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                        .font_weight(MEDIUM)
                })
                .when(!on && !self.busy, |button| {
                    button.hover(|button| button.bg(paint.state_hover))
                })
                .when(!self.busy, |button| {
                    button.cursor_pointer().on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.go_through(channel, window, cx)
                        }),
                    )
                })
                .child(symbol(icon).size(px(19.)))
                .says(cx.text(&format!("drive.share.send.{id}")))
                .named(format!("send to {id}"))
        });
        row().gap(px(4.)).mb(px(16.)).children(buttons)
    }

    fn draw_departments(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let paint = cx.paint();
        let mut parts = vec![];
        if !self.chosen.is_empty() {
            let chips = self.chosen.iter().enumerate().map(|(at, one)| {
                let label = [("name", (&one.name).into())];
                let without = cx.text_with("drive.share.send.remove", &label);
                let without = tiny_icon_button(("without", at), "close", without)
                    .size(px(20.))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.chosen.remove(at);
                        this.others(cx);
                    }));
                row()
                    .relative()
                    .h(px(28.))
                    .px(px(6.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface_container)
                    .text_size(px(13.))
                    .says(one.name.clone())
                    .child(without)
                    .named(format!("chosen {}", one.name))
            });
            let chips = row().flex_wrap().gap(px(6.)).mb(px(8.)).children(chips);
            parts.push(chips.into_any_element());
        }
        let is_chosen = |one: &&Department| {
            let room = one.chat_space_id.as_deref();
            !self.chosen.iter().any(|pick| Some(&*pick.id) == room)
        };
        let known = self.departments.as_deref();
        let left: Vec<_> = known.iter().copied().flatten().filter(is_chosen).collect();
        if !self.chosen.is_empty() && known.is_some() && left.is_empty() {
            return parts;
        }
        let prompt = cx.text(match (known, self.chosen.is_empty()) {
            (None, _) => "drive.share.send.loading",
            (Some([]), _) => "drive.share.send.noRooms",
            (_, true) => "drive.share.send.chooseDepartment",
            (_, false) => "drive.share.send.moreDepartments",
        });
        let mut offers = vec![Offer::new("", prompt)];
        offers.extend(left.into_iter().map(|one| {
            let name = path(one).trim_start_matches('/').to_owned();
            let name = if name.is_empty() {
                one.name.clone()
            } else {
                name
            };
            Offer::new(one.chat_space_id.clone().unwrap_or_default(), name)
        }));
        let choice = Choice {
            name: "department".into(),
            label: cx.text("drive.share.send.department"),
            value: String::new(),
            offers,
            last: None,
            off: self.busy || known.is_none_or(<[_]>::is_empty),
        };
        let view = cx.entity();
        let select = choose(Shape::SETTING, choice, cx, move |room, _, cx| {
            view.update(cx, |this, cx| {
                let departments = this.departments.iter().flatten();
                let mut departments = departments
                    .filter(|one| !room.is_empty() && one.chat_space_id.as_ref() == Some(&room));
                if let Some(name) = departments.next().map(|one| one.name.clone()) {
                    this.chosen.push(Pick {
                        kind: CHAT.into(),
                        id: room,
                        name,
                        ..Pick::default()
                    });
                    this.others(cx);
                }
            });
        });
        parts.push(select.into_any_element());
        parts
    }

    fn draw_choice(&self, gets: Gets, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let on = self.gets == gets;
        let off = self.busy || (gets == Gets::Reply && self.is_unpublished());
        let ink = if off {
            paint.on_surface_disabled
        } else {
            paint.on_surface
        };
        let label = self.label(gets, cx);
        let choose = cx.listener(move |this: &mut Self, _: &bool, _, cx| {
            if this.gets != gets {
                this.gets = gets;
                this.anew(cx);
            }
        });
        let press = cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
            if this.gets != gets {
                this.gets = gets;
                this.anew(cx);
            }
        });
        let chosen = over(paint.primary, 0.06, paint.surface);
        row()
            .id(gets.name())
            .relative()
            .gap(px(12.))
            .py(px(9.))
            .px(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .line_height(px(20.))
            .text_color(ink)
            .when(!off, |card| {
                let ground = if on { chosen } else { paint.state_hover };
                card.cursor_pointer()
                    .hover(move |card| card.bg(ground))
                    .on_click(press)
            })
            .when(on, |card| card.bg(chosen).border_color(paint.primary))
            .child(
                Radio::new(SharedString::from(format!("radio {}", gets.name())))
                    .accessibility_label(label.clone())
                    .ring(16.)
                    .checked(on)
                    .disabled(off)
                    .on_click(choose),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(MEDIUM).says(label))
                    .child(
                        under(self.meaning(gets, cx), cx)
                            .mt(px(2.))
                            .text_size(px(13.))
                            .line_height(px(18.)),
                    ),
            )
            .named(format!("gets {}", gets.name()))
    }

    fn draw_sent(&self, room: &str, name: &str, cx: &mut Context<Self>) -> gpui::Div {
        let one = self.delivered == 1;
        let said = if one {
            cx.text_with("drive.share.send.success", &[("name", name.into())])
        } else {
            let count = [("count", (self.delivered as i64).into())];
            cx.text_with("drive.share.send.sentCount", &count)
        };
        let room = room.to_owned();
        let leads = one.then(|| {
            filled("open", cx.text("drive.share.send.open"), false, cx)
                .on_click(cx.listener(move |_, _, window, cx| {
                    cx.emit(Leave);
                    let route = Route::of(["chat", "c", &room]);
                    window.defer(cx, move |window, cx| {
                        ows_ui::workspace::open(route, window, cx);
                    });
                }))
                .named("open-conversation")
        });
        column()
            .child(div().relative().my(px(14.)).says(said).named("sent"))
            .child(
                foot()
                    .child(
                        bare(button("done"), cx)
                            .px(px(16.))
                            .label(cx.text("drive.share.done"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave)))
                            .named("done"),
                    )
                    .children(leads),
            )
    }
}

impl Focusable for Send {
    fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.field.focus_handle(cx)
    }
}
impl Render for Send {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((room, name)) = self.sent.clone() {
            return self.draw_sent(&room, &name, cx);
        }
        let targets = self.targets(cx);
        let unpublished = self.is_unpublished();
        let mut options: Vec<Gets> = vec![];
        options.extend((!unpublished).then(|| self.usual()));
        options.extend(self.roles().into_iter().map(Gets::Role));
        let above = cx.text(match self.channel {
            Channel::Person => "drive.share.send.recipient",
            Channel::Room => "drive.share.send.room",
            Channel::Department => "drive.share.send.department",
        });
        let who: Vec<AnyElement> = match self.channel {
            Channel::Department => self.draw_departments(cx),
            _ => {
                let field = div().relative().child(self.field.clone());
                vec![field.named("recipients").into_any_element()]
            }
        };
        let outside = targets.iter().any(|one| one.external).then(|| {
            div()
                .mt(px(12.))
                .child(refusal(cx.text("drive.share.send.external"), cx))
        });
        let warns = unpublished.then(|| impact(cx.text("drive.share.send.unpublished"), false, cx));
        let choices = (!options.is_empty()).then(|| {
            let choices: Vec<_> = options
                .iter()
                .map(|gets| self.draw_choice(*gets, cx).into_any_element())
                .collect();
            column()
                .mt(px(16.))
                .mb(px(12.))
                .child(caption(cx.text("drive.share.send.permission")))
                .child(column().gap(px(6.)).children(choices))
        });
        let grants = matches!(self.gets, Gets::Role(_));
        let meant = grants.then(|| {
            let mut words = match &targets[..] {
                [] => cx.text("drive.share.send.choose").to_string(),
                [first, ..] => {
                    let name = match targets.len() {
                        1 => first.name.clone(),
                        many => cx
                            .text_with("drive.share.send.many", &[("count", (many as i64).into())])
                            .to_string(),
                    };
                    let role = self.label(self.gets, cx);
                    let given = [("name", name.into()), ("role", role.as_str().into())];
                    cx.text_with("drive.share.send.grantSummary", &given)
                        .to_string()
                }
            };
            if self.channel != Channel::Person {
                words = format!("{words} {}", cx.text("drive.share.send.follow"));
            }
            // The margins of the choices and of this are one on the page.
            impact(words, self.publication.is_some(), cx).mt_0()
        });
        let some = (self.delivered > 0).then(|| {
            let count = [("count", (self.delivered as i64).into())];
            let some = cx.text_with("drive.share.send.partial", &count);
            div().relative().my(px(14.)).child(some).named("partial")
        });
        let failure = self
            .failure
            .clone()
            .map(|failure| div().mt(px(12.)).child(refusal(failure, cx)));
        let action = cx.text(match self.gets {
            Gets::Role(_) => "drive.share.send.grant",
            Gets::Reply if !unpublished => "drive.share.send.sendReply",
            _ => "drive.share.send.submit",
        });
        let note = area(&self.note, cx)
            .min_h(px(64.))
            .rounded(px(8.))
            .disabled(self.busy);
        column()
            .child(self.draw_channels(cx))
            .child(caption(above))
            .children(who)
            .children(outside)
            .children(warns)
            .children(choices)
            .children(meant)
            .child(div().relative().child(note).named("note"))
            .children(some)
            .children(failure)
            .child(
                foot()
                    .child(
                        bare(button("cancel"), cx)
                            .px(px(16.))
                            .label(cx.text("ui.cancel"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave)))
                            .named("cancel"),
                    )
                    .child(
                        filled("send", action, self.is_blocked(cx), cx)
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                            .named("send"),
                    ),
            )
    }
}
