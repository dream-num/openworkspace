//! What opens beside a card: the department of a person, their groups, and the chats both are in.

use super::{
    Card, UNDER,
    draw::{Shown, item, line, link},
    known,
};
use crate::{
    Named, Paints, Words, Workspace,
    parts::{column, row, sized, waiting},
    people::{Somebody, cover, person},
    route::Route,
    sides::Sides,
    workspace::{Calls, Loaded, open},
};
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};
use ows_api::{
    chat::{ConversationCommon, ConversationCommonInput, conversation_common as common},
    organization::{
        DepartmentGet, DepartmentGetInput, DepartmentList, DepartmentListInput, DepartmentMembers,
        DepartmentMembersInput,
        department_get::{Department, Head},
        department_members::Member,
    },
};

/// So many members of a department show at once.
const MANY: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    Department { id: String, name: String },
    Groups,
    Chats,
}

/// What was read for what is open.
#[derive(Default)]
pub(super) struct Read {
    department: Loaded<(Department, Vec<Department>)>,
    members: Loaded<Vec<Member>>,
    /// The members show, and as many of them.
    unfolded: Option<usize>,
    chats: Loaded<Vec<common::Item>>,
    next: Option<common::After>,
}

impl Shown {
    pub(super) fn go(&mut self, detail: Detail, cx: &mut Context<Self>) {
        // A department opens over the one it is in. Anything else opened from the card itself.
        let deeper = matches!(detail, Detail::Department { .. })
            && matches!(self.way.last(), Some(Detail::Department { .. }))
            && self.way.last() != Some(&detail);
        let again = self.way.last() == Some(&detail);
        if !deeper {
            self.way.clear();
        }
        if !again {
            self.way.push(detail);
        }
        self.read_detail(cx);
        cx.notify();
    }
    /// Goes back from what is open beside the card. False where nothing is.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.way.pop().is_some();
        if was {
            self.read_detail(cx);
            cx.notify();
        }
        was
    }

    fn read_detail(&mut self, cx: &mut Context<Self>) {
        self.detail = Read::default();
        match self.way.last() {
            Some(Detail::Department { id, .. }) => self.read_department(id.clone(), cx),
            Some(Detail::Chats) => self.read_chats(cx),
            _ => {}
        }
    }
    fn is_at(&self, department: &str) -> bool {
        matches!(self.way.last(), Some(Detail::Department { id, .. }) if id == department)
    }
    fn read_department(&mut self, id: String, cx: &mut Context<Self>) {
        self.detail.department = Loaded::Waiting;
        let asked = id.clone();
        cx.work(
            move |api| {
                let parent = DepartmentListInput {
                    parent_id: Some(Some(id.clone())),
                    ..DepartmentListInput::default()
                };
                let department = api.call::<DepartmentGet>(&DepartmentGetInput { id })?;
                let children = api.call::<DepartmentList>(&parent)?;
                Ok((department, children.departments))
            },
            move |this, answer, _| {
                if this.is_at(&asked) {
                    this.detail.department.take(answer);
                }
            },
        );
    }
    fn read_members(&mut self, id: String, cx: &mut Context<Self>) {
        self.detail.members = Loaded::Waiting;
        let input = DepartmentMembersInput {
            id: id.clone(),
            include_descendants: Some(false),
        };
        cx.call::<DepartmentMembers>(input, move |this, answer, _| {
            if this.is_at(&id) {
                this.detail.members.take(answer.map(|found| found.members));
            }
        });
    }
    fn read_chats(&mut self, cx: &mut Context<Self>) {
        let input = ConversationCommonInput {
            user: self.card.id.clone(),
            after: self.detail.next.take(),
        };
        cx.call::<ConversationCommon>(input, |this, answer, _| match answer {
            Ok(page) => {
                let mut chats = this.detail.chats.ready().cloned().unwrap_or_default();
                chats.extend(page.items);
                this.detail.chats = Loaded::Ready(chats);
                this.detail.next = page.next.map(|next| common::After {
                    last_activity_at: next.last_activity_at,
                    id: next.id,
                });
            }
            Err(error) => this.detail.chats = Loaded::Failed(error),
        });
    }

    /// What is open beside the card, by its title.
    pub(super) fn draw_detail(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let detail = self.way.last()?.clone();
        let (title, content) = match &detail {
            Detail::Department { id, name } => {
                (name.clone().into(), self.draw_department(id, window, cx))
            }
            Detail::Groups => (cx.text("ui.who.groups"), self.draw_groups(cx)),
            Detail::Chats => (cx.text("ui.who.common"), self.draw_chats(cx)),
        };
        let back = self.round("back", "arrow_back", 18., "ui.back", cx);
        let back = back.on_click(cx.listener(|this, _, _, cx| {
            this.back(cx);
        }));
        let head = row().gap(px(8.)).mb(px(6.)).child(back).child(
            div()
                .min_w_0()
                .text_size(px(16.))
                .line_height(px(28.))
                .font_weight(crate::MEDIUM)
                .says(title),
        );
        Some(
            column()
                .p(px(16.))
                .gap(px(UNDER))
                .child(head)
                .children(content)
                .into_any_element(),
        )
    }

    fn draw_department(
        &mut self,
        id: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut parts = vec![];
        if let Some(name) = &self.card.organization {
            parts.push(line(name.clone(), cx).into_any_element());
        }
        let (department, children) = match &self.detail.department {
            Loaded::Ready(read) => read.clone(),
            Loaded::Waiting => {
                parts.push(reads(cx));
                return parts;
            }
            Loaded::Failed(_) => {
                let id = id.to_owned();
                parts.extend(failed(
                    "ui.who.department.failed",
                    move |this, cx| this.read_department(id.clone(), cx),
                    cx,
                ));
                return parts;
            }
        };
        let heads: Vec<Head> = department.heads.unwrap_or_default();
        if !heads.is_empty() {
            parts.push(label("ui.who.heads", cx));
        }
        for head in heads {
            let name = head.name.unwrap_or_default();
            parts.push(member("head", &head.member_id, name, head.picture, cx));
        }
        if !children.is_empty() {
            parts.push(label("ui.who.children", cx));
        }
        for child in children {
            let next = Detail::Department {
                id: child.id.clone(),
                name: child.name.clone(),
            };
            let opens = cx.listener(move |this, _, _, cx| this.go(next.clone(), cx));
            parts.push(
                item(("child", hash(&child.id)), child.name.clone(), cx)
                    .on_click(opens)
                    .child(div().flex_1().min_w_0().says(child.name.clone()))
                    .child(sized("chevron_right", 18.))
                    .relative()
                    .named(format!("subdepartment {}", child.name))
                    .into_any_element(),
            );
        }
        let unfolded = self.detail.unfolded;
        let folds = {
            let id = id.to_owned();
            cx.listener(move |this, _, _, cx| {
                let folded = this.detail.unfolded.is_none();
                this.detail.unfolded = folded.then_some(MANY);
                if folded && this.detail.members.ready().is_none() {
                    this.read_members(id.clone(), cx);
                }
                cx.notify();
            })
        };
        let quiet = cx.paint().on_surface_variant;
        let count = department.direct_member_count;
        let turned = if unfolded.is_some() {
            "keyboard_arrow_down"
        } else {
            "chevron_right"
        };
        let words = cx.text("ui.who.members.direct");
        let said = match count {
            Some(count) => format!("{words}, {count}").into(),
            None => words.clone(),
        };
        parts.push(
            item("members", said, cx)
                .aria_expanded(unfolded.is_some())
                .on_click(folds)
                .child(div().flex_1().says(words))
                .children(count.map(|count| div().text_color(quiet).says(count.to_string())))
                .child(sized(turned, 18.))
                .relative()
                .named("members")
                .into_any_element(),
        );
        let Some(shown) = unfolded else {
            return parts;
        };
        match &self.detail.members {
            Loaded::Waiting => parts.push(reads(cx)),
            Loaded::Failed(_) => {
                let id = id.to_owned();
                parts.extend(failed(
                    "ui.who.department.failed",
                    move |this, cx| this.read_members(id.clone(), cx),
                    cx,
                ));
            }
            Loaded::Ready(members) if members.is_empty() => {
                let none = cx.text("ui.who.members.none");
                parts.push(line(none, cx).into_any_element());
            }
            Loaded::Ready(members) => {
                let (members, more) = (members.clone(), members.len() > shown);
                for one in members.into_iter().take(shown) {
                    parts.push(member("member", &one.member_id, one.name, one.picture, cx));
                }
                if more {
                    let opens = cx.listener(|this, _, _, cx| {
                        this.detail.unfolded = this.detail.unfolded.map(|shown| shown + MANY);
                        cx.notify();
                    });
                    let words = cx.text("ui.who.more");
                    parts.push(
                        link("more", words, false, cx)
                            .on_click(opens)
                            .into_any_element(),
                    );
                }
            }
        }
        parts
    }

    fn draw_groups(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let groups = self.card.own_groups();
        let groups = groups.map(|group| {
            let card = Card::group(&group.id, &group.name);
            let face = card.face(32., cx);
            let shown = row()
                .w_full()
                .gap(px(8.))
                .child(face)
                .child(div().flex_1().min_w_0().says(group.name.clone()));
            row_of("group", &group.id, card, shown, cx)
        });
        groups.collect()
    }

    fn draw_chats(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        for chat in self.detail.chats.ready().into_iter().flatten() {
            let name = if chat.name.is_empty() {
                cx.text("ui.who.common.unnamed")
            } else {
                chat.name.clone().into()
            };
            let people = chat.avatar_people.iter().flatten().map(|one| Somebody {
                id: one.id.clone(),
                name: one.name.clone(),
                picture: one.picture.clone(),
                gone: false,
            });
            let people: Vec<_> = people.collect();
            let route = Route::of(["chat", "c", &chat.id]);
            let face = cover(&chat.name, chat.avatar_url.as_deref(), &people, 32., cx);
            parts.push(
                item(("chat", hash(&chat.id)), name.clone(), cx)
                    .on_click(move |_, window, cx| {
                        super::leave(window, cx);
                        open(route.clone(), window, cx);
                    })
                    .child(face)
                    .child(div().flex_1().min_w_0().says(name))
                    .relative()
                    .named(format!("common {}", chat.name))
                    .into_any_element(),
            );
        }
        match &self.detail.chats {
            Loaded::Waiting => parts.push(reads(cx)),
            Loaded::Failed(_) => parts.extend(failed(
                "ui.who.common.failed",
                |this, cx| {
                    this.detail.chats = Loaded::Waiting;
                    this.read_chats(cx);
                },
                cx,
            )),
            Loaded::Ready(chats) if chats.is_empty() => {
                let none = cx.text("ui.who.common.empty");
                parts.push(line(none, cx).into_any_element());
            }
            Loaded::Ready(_) if self.detail.next.is_some() => {
                let words = cx.text("ui.who.common.more");
                let more = link("more", words, false, cx);
                let more = more.on_click(cx.listener(|this, _, _, cx| this.read_chats(cx)));
                parts.push(more.into_any_element());
            }
            Loaded::Ready(_) => {}
        }
        parts
    }
}

/// Somebody in the department, whose card opens under the pointer and for a press.
fn member(
    kind: &'static str,
    id: &str,
    name: String,
    picture: Option<String>,
    cx: &mut Context<Shown>,
) -> AnyElement {
    let shown = row()
        .w_full()
        .gap(px(8.))
        .child(person(id, name.clone(), picture.clone(), 32., cx))
        .child(div().flex_1().min_w_0().says(name.clone()));
    row_of(kind, id, Card::person(id, name).picture(picture), shown, cx)
}
fn row_of(
    kind: &'static str,
    id: &str,
    card: Card,
    shown: impl IntoElement,
    cx: &Context<Shown>,
) -> AnyElement {
    let hover = cx.paint().state_hover;
    let name = card.name.clone();
    let shown = div()
        .w_full()
        .min_h(px(36.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(8.))
        .hover(move |row| row.bg(hover))
        .child(shown);
    div()
        .relative()
        .child(known((kind, hash(id)), card, shown))
        .named(format!("{kind} {name}"))
        .into_any_element()
}
fn label(id: &str, cx: &Context<Shown>) -> AnyElement {
    div()
        .mt(px(8.))
        .text_size(px(12.))
        .font_weight(crate::MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .says(cx.text(id))
        .into_any_element()
}
fn reads(cx: &Context<Shown>) -> AnyElement {
    div().h(px(12.)).child(waiting(cx)).into_any_element()
}
fn failed(
    id: &str,
    again: impl Fn(&mut Shown, &mut Context<Shown>) + 'static,
    cx: &mut Context<Shown>,
) -> [AnyElement; 2] {
    let words: SharedString = cx.text("ui.retry");
    let again = cx.listener(move |this, _, _, cx| {
        again(this, cx);
        cx.notify();
    });
    [
        line(cx.text(id), cx).into_any_element(),
        link("again", words, false, cx)
            .on_click(again)
            .into_any_element(),
    ]
}
/// An id as a number, for the names of elements.
fn hash(id: &str) -> usize {
    id.bytes().fold(7usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte.into())
    })
}

/// Whether the person may see departments at all: a guest does not.
pub(super) fn sees_departments(cx: &gpui::App) -> bool {
    let me = &Workspace::of(cx).me;
    me.workspace.as_ref().is_some_and(|one| one.role != "guest")
}
