//! One card: who somebody is, as the workspace says it, and the round buttons that reach them.

use super::{
    Card, Kind, Member,
    acts::{Act, Has, Lately, Telephone, acts, find, fresh, may_write},
    card::{around, label},
    detail::{Detail, Read, sees_departments},
    known, leave, name,
};
use crate::{
    Named, Paints, Words, Workspace,
    cut::cut,
    parts::{Worded, base_button, column, row, sized, small_button, symbol},
    route::Route,
    telephone,
    workspace::{Calls, open, open_in_browser},
};
use crate::{sides::Sides, tip::Tip};
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, Div, ElementId, FocusHandle, Role,
    SharedString, Stateful, Task, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};
use ows_api::{
    chat::{ConversationCreate, ConversationCreateInput, DirectFind, DirectFindInput},
    contacts::{OtherPromote, OtherPromoteInput},
};
use std::time::{Duration, Instant};

/// So long the button says that the address was copied.
const COPIED: Duration = Duration::from_secs(2);
/// The time where somebody is goes on.
const TICK: Duration = Duration::from_secs(30);

pub struct Shown {
    pub focus: FocusHandle,
    pub(super) card: Card,
    /// The workspace said who it is. Before that nothing is offered: a name is enough to show, and never to act on.
    read: bool,
    pub(super) way: Vec<Detail>,
    pub(super) detail: Read,
    writes: bool,
    history: Option<String>,
    phone: Telephone,
    copied: Option<Task<()>>,
    /// They are being kept among the contacts, or are there now.
    keeps: Option<bool>,
    _ticks: Task<()>,
}

/// Where somebody was found, such as the directory or a contact, on the ground that this source has.
pub fn source(source: &str, cx: &App) -> Option<Div> {
    let paint = cx.paint();
    let (ground, ink) = match source {
        "directory" => (paint.primary_container, paint.on_primary_container),
        "contact" | "label" => (paint.secondary_container, paint.on_secondary_container),
        "external" => (paint.surface_tonal, paint.primary),
        _ => (paint.surface_container, paint.on_surface_variant),
    };
    let words = cx.language().text_if(&format!("ui.who.source.{source}"))?;
    let badge = div()
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(9.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(12.))
        .line_height(px(18.))
        .font_weight(crate::MEDIUM);
    Some(badge.says(words))
}

impl Shown {
    pub fn new(card: Card, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let ticks = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            focus: cx.focus_handle(),
            card,
            read: false,
            way: vec![],
            detail: Read::default(),
            writes: false,
            history: None,
            phone: Telephone::default(),
            copied: None,
            keeps: None,
            _ticks: ticks,
        };
        this.read_card(cx);
        this
    }
    /// Whether it is the card that `card` asks for, which may know no more than an address.
    pub fn is_of(&self, card: &Card) -> bool {
        let same = |one: Option<&str>| one.is_some() && one == card.key();
        same(self.card.key()) || card.id.is_empty() && same(self.card.email.as_deref())
    }
    pub fn beside(&self) -> Option<&Detail> {
        self.way.last()
    }

    fn read_card(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.card.asks().map(str::to_owned) else {
            return;
        };
        if let Some(kept) = Lately::here(cx).card(&id) {
            return self.take(kept, cx);
        }
        let contacts = Workspace::of(cx).has("contacts");
        let (asked, address) = (id.clone(), self.card.id.is_empty());
        cx.work(
            move |api| find(&api, contacts, asked, address),
            move |this, answer, cx| {
                // What cannot be read is what the place says.
                if let Ok(found) = answer {
                    Lately::here(cx).keep(id, found.clone());
                    this.take(found, cx);
                }
            },
        );
    }
    fn take(&mut self, found: Option<Card>, cx: &mut Context<Self>) {
        let Some(mut found) = found else {
            return;
        };
        // An agent of somebody may be known by its face in the place alone.
        found.face = found.face.or(self.card.face.take());
        (self.card, self.read) = (found, true);
        let has = |module| Workspace::of(cx).has(module);
        let (chat, mail, phone) = (has("chat"), has("mail"), has("rtc") && has("meet"));
        if self.card.former() {
            if chat {
                self.find_history(cx);
            }
            return;
        }
        if mail && self.card.email.is_some() {
            self.ask_whether_writes(cx);
        }
        if phone && self.card.in_directory() {
            self.read_phone(cx);
        }
    }
    fn ask_whether_writes(&mut self, cx: &mut Context<Self>) {
        if let Some(writes) = fresh(Lately::here(cx).writes()) {
            self.writes = writes;
            return;
        }
        cx.work(
            |api| may_write(&api),
            |this, answer, cx| {
                if let Ok(writes) = answer {
                    *Lately::here(cx).writes() = Some((Instant::now(), writes));
                    this.writes = writes;
                }
            },
        );
    }
    fn read_phone(&mut self, cx: &mut Context<Self>) {
        if let Some(phone) = fresh(Lately::here(cx).phone()) {
            self.phone = phone;
            return;
        }
        cx.work(
            |api| Telephone::read(&api),
            |this, answer, cx| {
                if let Ok(phone) = answer {
                    *Lately::here(cx).phone() = Some((Instant::now(), phone.clone()));
                    this.phone = phone;
                }
            },
        );
    }
    fn find_history(&mut self, cx: &mut Context<Self>) {
        let user = self.card.id.clone();
        cx.call::<DirectFind>(DirectFindInput { user }, |this, answer, _| {
            this.history = answer.ok().and_then(|found| found.conversation);
        });
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let email = self.card.email.clone().unwrap_or_default();
        match act {
            Act::Message => {
                let input = ConversationCreateInput {
                    kind: "direct".into(),
                    people: vec![self.card.id.clone()],
                    ..ConversationCreateInput::default()
                };
                cx.call_in::<ConversationCreate>(
                    window,
                    input,
                    |_, answer, window, cx| match answer {
                        Ok(chat) => go(Route::of(["chat", "c", &chat.id]), window, cx),
                        Err(_) => go(Route::of(["chat"]), window, cx),
                    },
                );
            }
            Act::History => {
                if let Some(chat) = &self.history {
                    go(Route::of(["chat", "c", chat]), window, cx);
                }
            }
            Act::Mail => go(Route::of(["mail"]).with("composeTo", email), window, cx),
            Act::Schedule => go(Route::of(["calendar"]).with("invite", email), window, cx),
            Act::Call => {
                if let Some((number, _)) = self.phone.extension(&self.card.id) {
                    let number = number.to_owned();
                    window.defer(cx, move |window, cx| {
                        leave(window, cx);
                        telephone::dial(number, window, cx);
                    });
                }
            }
            Act::Keep => {
                let Some(id) = self.card.contact.clone() else {
                    return;
                };
                self.keeps = Some(false);
                cx.call::<OtherPromote>(OtherPromoteInput { id }, |this, answer, cx| {
                    // The button stays for another try.
                    this.keeps = answer.is_ok().then_some(true);
                    if this.keeps.is_some() {
                        Lately::here(cx).forget();
                    }
                });
            }
            Act::Groups => self.go(Detail::Groups, cx),
            Act::Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(email));
                self.copied = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED).await;
                    let _ = this.update(cx, |this, cx| {
                        // The task ends by itself: it is not dropped from within.
                        if let Some(task) = this.copied.take() {
                            task.detach();
                        }
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }

    /// The card, and what is open beside it. `within` it takes the card's own place: there is no room beside.
    pub(super) fn draw(
        &mut self,
        within: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let detail = self.draw_detail(window, cx);
        if within && let Some(detail) = detail {
            return (detail, None);
        }
        let card = column()
            .p(px(16.))
            .track_focus(&self.focus)
            .child(self.draw_head(cx))
            .children(self.draw_words(cx))
            .children(self.draw_facts(cx))
            .children(self.draw_members(cx))
            .children(self.draw_acts(cx))
            .relative()
            .named(format!("card {}", self.card.name));
        (card.into_any_element(), detail)
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let (card, paint) = (&self.card, cx.paint());
        let state = if card.former() {
            let words = former(card.erased());
            Some(gone(cx.text(words), cx))
        } else {
            let source = card.source.as_deref();
            let source = source.filter(|_| card.kind != Kind::Group);
            source.and_then(|source| self::source(source, cx))
        };
        let agent = (card.kind == Kind::Agent).then(|| mark(cx.text("ui.who.ai"), cx));
        let called = row()
            .flex_wrap()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(crate::MEDIUM)
                    .child(card.called(cx.language())),
            )
            .children(state)
            .children(agent);
        let reading = card.reading.clone().filter(|_| !card.erased());
        let guest = (card.guest && !card.erased()).then(|| {
            // It is as wide as its words.
            row().child(mark(cx.text("ui.who.guest"), cx))
        });
        let email = card.email.clone().filter(|_| !card.erased());
        let email = email.map(|email| {
            div()
                .min_w_0()
                .text_color(paint.on_surface_variant)
                .child(cut(&email))
        });
        let count = (card.kind == Kind::Group).then(|| {
            let count = cx.text_with("ui.who.members", &[("count", card.count.into())]);
            line(count, cx)
        });
        row()
            .gap(px(16.))
            .child(card.drawn_face(64., true, cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(called)
                    .children(card.role().map(|role| line(role.to_owned(), cx)))
                    .children(reading.map(|reading| line(reading, cx)))
                    .children(self.draw_owner(cx))
                    .children(guest)
                    .children(email)
                    .children(count),
            )
    }
    /// Whose agent it is. A person's own opens their card.
    fn draw_owner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let card = &self.card;
        if card.kind != Kind::Agent {
            return None;
        }
        if card.organization_agent {
            return Some(match &card.organization {
                Some(name) => {
                    let given = [("organization", name.clone().into())];
                    line(cx.text_with("ui.who.agent.organizationOf", &given), cx)
                }
                None => line(cx.text("ui.who.agent.organization"), cx),
            });
        }
        let owner = card.of.as_ref()?;
        let erased = card.of_state.as_deref() == Some("erased");
        let left = erased || card.of_state.as_deref() == Some("departed");
        let text = if left {
            "ui.who.agent.formerOf"
        } else {
            "ui.who.agent.of"
        };
        let called = if erased {
            cx.text("ui.who.deleted")
        } else {
            owner.name.clone().into()
        };
        let (before, after) = around(cx.language(), text, "name");
        let whose = Card::person(&owner.id, called.to_string());
        let whose = div()
            .text_color(cx.paint().primary)
            .font_weight(crate::MEDIUM)
            .underline()
            .child(name("owner", whose, cx));
        let words = |words: String| (!words.is_empty()).then_some(words);
        let line = row()
            .flex_wrap()
            .text_color(cx.paint().on_surface_variant)
            .children(words(before))
            .child(whose)
            .children(words(after));
        let state = left.then(|| gone(cx.text(former(erased)), cx).ms(px(6.)));
        Some(line.children(state))
    }

    /// What they say of themselves, or what a group is for.
    fn draw_words(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let card = &self.card;
        let small = |words: SharedString, cx: &Context<Self>| {
            line(words, cx)
                .mt(px(10.))
                .text_size(px(13.))
                .line_height(px(18.))
        };
        let mut words = vec![];
        if let Some(motto) = card.motto() {
            words.push(small(motto.to_owned().into(), cx));
        }
        if card.kind == Kind::Group {
            words.extend(
                card.about(cx.language())
                    .map(|about| line(about, cx).mt(px(12.))),
            );
        }
        if card.kind == Kind::Label {
            let count = cx.text_with("ui.who.contacts", &[("count", card.count.into())]);
            words.push(line(count, cx).mt(px(12.)));
        }
        words
    }

    fn draw_facts(&self, cx: &mut Context<Self>) -> Option<Div> {
        let card = &self.card;
        if card.kind != Kind::Person {
            return None;
        }
        let (language, paint) = (cx.language(), cx.paint());
        let (here, lives) = (!card.erased(), !card.former());
        let named = |id: &str, name: &str| label(language, id, name);
        let mut facts: Vec<AnyElement> = vec![];
        if let Some(at) = card.departed_at.filter(|_| card.departed()) {
            let clock = &Workspace::of(cx).clock;
            let date = clock.dated(clock.at(at).date());
            let when = cx.text_with("ui.who.departedOn", &[("date", date.into())]);
            facts.push(div().says(when).into_any_element());
        }
        let place = match (&card.organization, &card.company) {
            (Some(name), _) => Some((named("ui.who.organization", "organization"), name)),
            (None, Some(name)) => Some((named("ui.who.company", "company"), name)),
            _ => None,
        };
        if let Some((label, name)) = place.filter(|_| here) {
            facts.push(self.fact(label, name.clone(), cx));
        }
        if let Some(phone) = card.phone.clone().filter(|_| lives) {
            facts.push(self.fact(named("ui.who.phone", "phone"), phone, cx));
        }
        if let Some((number, inactive)) = self.phone.extension(&card.id).filter(|_| self.read) {
            let number = SharedString::from(number.to_owned());
            let shown = if inactive {
                cx.text_with("ui.who.extension.inactive", &[("number", number.into())])
            } else {
                number
            };
            let shown = row().child(mark(shown, cx));
            facts.push(self.fact(named("ui.who.extension", "number"), shown, cx));
        }
        if let Some(path) = card.department_path.clone().filter(|_| here) {
            let last = path.rsplit('/').next().unwrap_or(&path).to_owned();
            let leads = self.read && card.in_directory() && lives && sees_departments(cx);
            let shown = match card.department.clone().filter(|_| leads) {
                Some(id) => {
                    let to = Detail::Department { id, name: last };
                    let open = matches!(self.way.first(), Some(Detail::Department { .. }));
                    self.leads("department", to, open, cx)
                }
                None => div().says(path).into_any_element(),
            };
            facts.push(self.fact(named("ui.who.department", "department"), shown, cx));
        }
        if let Some(manager) = card.manager.clone().filter(|_| lives) {
            let shown = div()
                .relative()
                .min_w_0()
                .text_color(paint.primary)
                .child(name("manager", Card::person(manager.id, manager.name), cx))
                .named("manager");
            let shown = row().child(shown);
            facts.push(self.fact(named("ui.who.reportsTo", "manager"), shown, cx));
        }
        if card.reports > 0 && lives {
            let count = cx.text_with("ui.who.reports", &[("count", card.reports.into())]);
            facts.push(self.fact(cx.text("ui.who.team"), count, cx));
        }
        let me = Workspace::of(cx).me.user.id == card.id;
        if self.read && card.in_directory() && !me && Workspace::of(cx).has("chat") {
            let open = self.way.first() == Some(&Detail::Chats);
            let shown = self.leads("common", Detail::Chats, open, cx);
            facts.push(self.fact(cx.text("ui.who.common"), shown, cx));
        }
        let signed = |icon: &str, words: SharedString| {
            row()
                .gap(px(8.))
                .child(symbol(icon).size(px(16.)))
                .says(words)
        };
        if let Some(zone) = card.zone.as_deref().filter(|_| lives) {
            let mut clock = Workspace::of(cx).clock.clone();
            clock.place(zone);
            let time = clock.told(&clock.now());
            let time = cx.text_with("ui.who.localTime", &[("time", time.into())]);
            facts.push(signed("schedule", time).into_any_element());
        }
        if self.read && lives && card.in_directory() {
            let words = signed("calendar_month", cx.text("ui.who.noFreeBusy"));
            facts.push(words.text_size(px(12.)).into_any_element());
        }
        (!facts.is_empty()).then(|| {
            column()
                .mt(px(14.))
                .pt(px(12.))
                .gap(px(8.))
                .border_t_1()
                .border_color(paint.divider_soft)
                .text_color(paint.on_surface_variant)
                .text_size(px(13.))
                .children(facts)
        })
    }
    /// What it is, and what stands behind it.
    fn fact(&self, label: SharedString, shown: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let label = div().flex_none().says(label);
        let label = if cx.language().is_chinese() {
            label.w(px(72.))
        } else {
            label.w(relative(0.3))
        };
        row()
            .items_start()
            .gap(px(8.))
            .child(label)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(cx.paint().on_surface)
                    .child(shown),
            )
            .into_any_element()
    }
    /// A link that opens something beside the card.
    fn leads(
        &self,
        key: &'static str,
        to: Detail,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let words = match &to {
            Detail::Department { name, .. } => name.clone().into(),
            _ => cx.text("ui.who.common.view"),
        };
        let opens = cx.listener(move |this, _: &ClickEvent, _, cx| {
            // A second press leaves it open, as on the page.
            if this.way.first() != Some(&to) {
                this.way.clear();
            }
            this.way.truncate(1);
            this.go(to.clone(), cx);
        });
        let link = link(key, words, true, cx)
            .aria_expanded(open)
            .on_click(opens);
        let link = if open {
            // Its ground reaches a little around the words, which stay where they are.
            link.m(px(-3.))
                .p(px(3.))
                .rounded(px(7.))
                .bg(cx.paint().primary_container)
                .font_weight(crate::MEDIUM)
        } else {
            link
        };
        row().child(link.relative().named(key)).into_any_element()
    }

    /// Who is in a group, as far as the person may see it.
    fn draw_members(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let card = &self.card;
        if card.kind != Kind::Group || !self.read {
            return vec![];
        }
        let words =
            |id: &str, cx: &Context<Self>| line(cx.text(id), cx).mt(px(12.)).into_any_element();
        if card.hides_members {
            return vec![words("ui.who.members.hidden", cx)];
        }
        let mut parts = if card.members.is_empty() {
            vec![words("ui.who.members.none", cx)]
        } else {
            let list = column()
                .id("members")
                .mt(px(12.))
                .max_h(px(240.))
                .overflow_y_scroll()
                .gap(px(4.))
                .children(members(&card.members, 0, cx));
            vec![list.into_any_element()]
        };
        if card.more_members {
            parts.push(words("ui.who.members.more", cx));
        }
        parts
    }

    fn draw_acts(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.read || self.card.kind == Kind::Label {
            return None;
        }
        let has = |module| Workspace::of(cx).has(module);
        let me = Workspace::of(cx).me.user.id == self.card.id;
        let calls = !me && self.phone.extension(&self.card.id).is_some();
        let has = Has {
            chat: has("chat"),
            calendar: has("calendar"),
            writes: self.writes,
            history: self.history.is_some(),
            calls,
        };
        let offered = acts(&self.card, has);
        let group = self.card.kind == Kind::Group;
        if offered.is_empty() && !(group && self.card.administers) {
            return None;
        }
        if group {
            return Some(self.draw_group_acts(&offered, cx));
        }
        let gap = if offered.len() > 5 { 8. } else { 16. };
        let buttons: Vec<_> = offered.iter().map(|act| self.draw_act(*act, cx)).collect();
        Some(
            row()
                .flex_wrap()
                .justify_center()
                .gap(px(gap))
                .mt(px(12.))
                .pt(px(12.))
                .border_t_1()
                .border_color(cx.paint().divider_soft)
                .children(buttons),
        )
    }
    fn draw_act(&self, act: Act, cx: &mut Context<Self>) -> AnyElement {
        let (key, icon, words) = self.act_look(act);
        let button = if act == Act::Call {
            let (number, inactive) = self.phone.extension(&self.card.id).unwrap_or_default();
            let given = [
                ("number", number.to_owned().into()),
                ("from", self.phone.number.clone().into()),
            ];
            let label = if inactive {
                cx.text("ui.who.extension.reason")
            } else {
                cx.text_with(words, &given)
            };
            let off = inactive || !self.phone.ready;
            self.round_named(key, icon, 20., label, cx).disabled(off)
        } else {
            self.round(key, icon, 20., words, cx)
        };
        let button = button.disabled(act == Act::Keep && self.keeps.is_some());
        let button = button.on_click(cx.listener(move |this, _, window, cx| {
            this.act(act, window, cx);
        }));
        div()
            .relative()
            .child(button)
            .named(format!("act {key}"))
            .into_any_element()
    }
    /// Its name, its sign and its words.
    fn act_look(&self, act: Act) -> (&'static str, &'static str, &'static str) {
        match act {
            Act::Message => ("message", "chat", "ui.who.message"),
            Act::History => ("history", "chat", "ui.who.history"),
            Act::Mail => ("mail", "mail", "ui.who.mail"),
            Act::Schedule => ("schedule", "calendar_month", "ui.who.schedule"),
            Act::Call => ("call", "call", "ui.who.extension.call"),
            Act::Keep if self.keeps == Some(true) => ("keep", "check", "ui.who.kept"),
            Act::Keep => ("keep", "person_add", "ui.who.keep"),
            Act::Groups => ("groups", "group", "ui.who.groups"),
            Act::Copy if self.copied.is_some() => ("copy", "check", "ui.who.copied"),
            Act::Copy => ("copy", "content_copy", "ui.who.copy"),
        }
    }
    /// A round button with a sign alone.
    pub(super) fn round(
        &self,
        id: &'static str,
        icon: &str,
        size: f32,
        words: &str,
        cx: &Context<Self>,
    ) -> Button {
        self.round_named(id, icon, size, cx.text(words), cx)
    }
    fn round_named(
        &self,
        id: &'static str,
        icon: &str,
        size: f32,
        label: SharedString,
        cx: &Context<Self>,
    ) -> Button {
        let paint = cx.paint();
        let look = ButtonCustomVariant::new(cx)
            .color(paint.surface_container)
            .foreground(paint.on_surface_variant)
            .hover(paint.primary_container)
            .active(paint.primary_container);
        // A look of one's own is drawn at a fifth of its color until the pointer comes, so the ground is said again.
        base_button(id)
            .custom(look)
            .bg(paint.surface_container)
            .size(px(36.))
            .p_0()
            .rounded(px(18.))
            .icon(symbol(icon).min_size(px(size)))
            .accessibility_label(label.clone())
            .tip(label)
    }

    /// A group's have words: there are few of them, and they are for many people at once.
    fn draw_group_acts(&self, offered: &[Act], cx: &mut Context<Self>) -> Div {
        let mut buttons = vec![];
        for act in offered {
            let (act, (key, icon, words)) = (*act, self.act_look(*act));
            buttons.push(
                small_button(key)
                    .icon(crate::parts::glyph(icon))
                    .worded(cx.text(words))
                    .on_click(cx.listener(move |this, _, window, cx| this.act(act, window, cx)))
                    .named(format!("act {key}")),
            );
        }
        if self.card.administers {
            let route = Route::of(["admin", "p", "organization.groups", &self.card.id]);
            buttons.push(
                small_button("admin")
                    .icon(crate::parts::glyph("admin_panel_settings"))
                    .worded(cx.text("ui.who.admin"))
                    .on_click(move |_, window, cx| {
                        leave(window, cx);
                        open_in_browser(&route, cx);
                    })
                    .named("act admin"),
            );
        }
        row().flex_wrap().gap(px(8.)).mt(px(16.)).children(buttons)
    }
}

/// Goes to a place, and the cards go.
fn go(route: Route, window: &mut Window, cx: &mut Context<Shown>) {
    // The card is drawn from the layer: it cannot close it from within.
    window.defer(cx, move |window, cx| {
        leave(window, cx);
        open(route, window, cx);
    });
}

fn members(all: &[Member], depth: usize, cx: &Context<Shown>) -> Vec<AnyElement> {
    let mut lines = vec![];
    for (at, one) in all.iter().enumerate() {
        let card = one.card();
        let shown = row()
            .gap(px(8.))
            .child(card.face(24., cx))
            .child(div().min_w_0().says(one.name.clone()));
        let group = one.kind == Kind::Group;
        let count = group.then(|| {
            let count = cx.text_with("ui.who.members", &[("count", one.count.into())]);
            line(count, cx).text_size(px(12.)).line_height(px(16.))
        });
        let place = ElementId::from((SharedString::from(format!("in {depth}")), at));
        lines.push(
            row()
                .relative()
                .min_h(px(28.))
                .gap(px(8.))
                .child(known(place, card, shown))
                .children(one.guest.then(|| mark(cx.text("ui.who.guest"), cx)))
                .children(count)
                .named(format!("in group {}", one.name))
                .into_any_element(),
        );
        if !one.members.is_empty() {
            let inner = members(&one.members, depth * 100 + at + 1, cx);
            let inner = column().ps(px(32.)).gap(px(4.)).children(inner);
            lines.push(inner.into_any_element());
        }
    }
    lines
}

/// A line of what is less than the name.
pub(super) fn line(words: impl Into<SharedString>, cx: &gpui::App) -> Div {
    div()
        .min_w_0()
        .text_color(cx.paint().on_surface_variant)
        .says(words.into())
}
fn mark(words: SharedString, cx: &gpui::App) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .rounded(px(8.))
        .bg(cx.paint().surface_container)
        .text_size(px(12.))
        .line_height(px(20.))
        .says(words)
}
fn gone(words: SharedString, cx: &gpui::App) -> Div {
    let paint = cx.paint();
    mark(words, cx)
        .bg(paint.surface_container_high)
        .text_color(paint.on_surface_variant)
}
fn former(erased: bool) -> &'static str {
    if erased {
        "ui.who.deleted"
    } else {
        "ui.who.former"
    }
}
/// A link in a line. One that `leads` somewhere has the arrow.
pub(super) fn link(
    id: &'static str,
    words: SharedString,
    leads: bool,
    cx: &gpui::App,
) -> Stateful<Div> {
    let paint = cx.paint();
    div()
        .id(id)
        .along()
        .items_center()
        .min_w_0()
        .gap(px(4.))
        .rounded(px(4.))
        .role(Role::Button)
        .aria_label(words.clone())
        .tab_index(0)
        .cursor_pointer()
        .text_color(paint.primary)
        .hover(Styled::underline)
        .focus_visible(|link| link.shadow(super::ring(cx)))
        .child(div().min_w_0().says(words))
        .children(leads.then(|| sized("chevron_right", 16.)))
}
/// A row of what is open beside the card. `words` are what a screen reader says of it.
pub(super) fn item(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    cx: &gpui::App,
) -> Stateful<Div> {
    let paint = cx.paint();
    div()
        .id(id)
        .along()
        .items_center()
        .w_full()
        .min_h(px(36.))
        .px(px(8.))
        .py(px(6.))
        .gap(px(8.))
        .rounded(px(8.))
        .role(Role::Button)
        .aria_label(words)
        .tab_index(0)
        .cursor_pointer()
        .hover(|row| row.bg(paint.state_hover))
        .focus_visible(|row| row.shadow(super::ring(cx)))
}
