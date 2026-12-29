//! A field for people, as the page's `RecipientPicker` and `PeoplePicker`: those who are chosen stand in it before what
//! is typed, and the list under it says who is found, by their kind.

mod also;
mod offer;

use crate::{
    look::Paints,
    parts::{Named, bare_input, row, symbol, tiny_icon_button},
    people::{Face, agent, person},
    sides::Sides,
    who::{self, Card, Place},
    workspace::{Calls, Words},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle, SharedString, Styled,
    Subscription, Window, canvas, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Sizable,
    input::{Enter, Escape, InputEvent, InputState},
};
use offer::Offer;
use ows_api::contacts::{
    AddressbookResolve, AddressbookResolveInput, AddressbookSearch, AddressbookSearchInput,
    addressbook_search::Result as Found,
};
use std::{collections::HashMap, mem, time::Duration};

/// So many are offered at once, as on the page.
const MOST: i64 = 20;

/// Someone who was chosen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Someone {
    /// `person`, `group`, `agent` or `label`; `address` for an e-mail address that was typed.
    pub kind: String,
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub picture: Option<String>,
    pub face: Option<Face>,
    pub title: Option<String>,
    /// Where they were found: `directory`, `contact` and the others `People::finds` names. Empty for who was not.
    pub source: String,
    /// The members a label of contacts stands for.
    pub members: Vec<String>,
    /// A guest of the organization. They are found in its directory like its members.
    pub guest: bool,
}
impl Someone {
    pub fn person(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind: "person".into(),
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }
    /// Whether a contact is a member who is there already. Whoever was written to is kept as a contact too, and would
    /// stand in the list twice.
    fn is_again(&self, contact: &Self) -> bool {
        let same = |address: &String| {
            let own = self.email.as_ref();
            own.is_some_and(|own| own.eq_ignore_ascii_case(address))
        };
        self.source == "directory"
            && contact.source != "directory"
            && contact.email.as_ref().is_some_and(same)
    }
    /// The card of whoever it is, where they have one.
    pub fn card(&self) -> Option<Card> {
        match self.kind.as_str() {
            "person" => Some(
                Card::person(&self.id, &self.name)
                    .picture(self.picture.clone())
                    .email(self.email.clone()),
            ),
            "agent" => Some(Card::agent(&self.id, &self.name, self.face.clone())),
            "group" => Some(Card::group(&self.id, &self.name)),
            _ => None,
        }
    }
    /// Their face alone.
    pub fn face(&self, size: f32, cx: &App) -> AnyElement {
        match self.kind.as_str() {
            "person" => person(&self.id, self.name.clone(), self.picture.clone(), size, cx)
                .plain()
                .into_any_element(),
            "agent" => agent(&self.id, self.name.clone(), self.face.clone(), "idle", size)
                .still()
                .into_any_element(),
            kind => row()
                .justify_center()
                .size(px(size))
                .flex_none()
                .rounded_full()
                .bg(cx.paint().surface_container_high)
                .child(
                    symbol(match kind {
                        "group" => "group",
                        "label" => "label",
                        _ => "mail",
                    })
                    .size(px(size * 0.6)),
                )
                .into_any_element(),
        }
    }
}
impl From<Found> for Someone {
    fn from(found: Found) -> Self {
        Self {
            kind: found.kind,
            id: found.id,
            name: found.name,
            email: found.email,
            picture: found.picture,
            face: found.face.map(|face| Face {
                shape: face.shape,
                color: face.color,
                eyes: face.eyes,
            }),
            title: found.title,
            source: found.source,
            members: found.member_user_ids.unwrap_or_default(),
            guest: found.guest.unwrap_or(false),
        }
    }
}

/// Whether something typed is an e-mail address, alone or behind a name.
fn is_address(typed: &str) -> bool {
    let address = bare(typed);
    let mut halves = address.split('@');
    let (name, host) = (
        halves.next().unwrap_or_default(),
        halves.next().unwrap_or_default(),
    );
    halves.next().is_none()
        && !name.is_empty()
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !address.contains([' ', '<', '>', '"'])
}
/// The address of `Ada <ada@example.com>`.
fn bare(typed: &str) -> &str {
    let inner = typed
        .trim()
        .strip_suffix('>')
        .and_then(|typed| typed.rsplit_once('<'));
    inner.map_or(typed.trim(), |(_, address)| address.trim())
}
fn typed_address(address: &str) -> Someone {
    Someone {
        kind: "address".into(),
        id: address.to_owned(),
        name: address.to_owned(),
        email: Some(address.to_owned()),
        ..Default::default()
    }
}

/// A department is two groups, with those below it and without, which the server names in English.
pub fn group_name(id: &str, name: &str, cx: &App) -> String {
    let (end, text) = match id.strip_prefix("dept-group:") {
        Some(id) if id.ends_with(":subtree") => (" and below", "ui.people.below"),
        Some(id) if id.ends_with(":direct") => (" (direct only)", "ui.people.direct"),
        _ => return name.to_owned(),
    };
    let name = name.strip_suffix(end).unwrap_or(name);
    cx.text_with(text, &[("department", name.into())])
        .to_string()
}

/// Said when who is chosen changes.
pub struct Chosen;

/// A field for people: type, and choose from who is found with the arrows and Enter, or a click.
pub struct People {
    input: Entity<InputState>,
    chosen: Vec<Someone>,
    /// All who were found, and those of them who are offered.
    results: Vec<Offer>,
    found: Vec<Offer>,
    /// The departments that are offered without those below them.
    direct: Vec<String>,
    /// More were found than are offered.
    more: bool,
    failed: bool,
    at: usize,
    open: bool,
    /// Where the field stands, for the room under it, and where its list does, for the card of somebody in it.
    place: Place,
    list: Place,
    scroll: ScrollHandle,
    turn: usize,
    /// The turn whose answer is shown. Until the next one is there, the list says who was found for something else.
    answered: usize,
    /// Whether Enter was pressed before the answer was there.
    enters: bool,
    kinds: Vec<String>,
    sources: Vec<String>,
    /// The addresses behind the labels that were found.
    behind: HashMap<String, Vec<String>>,
    /// How many may be chosen.
    most: usize,
    addresses: bool,
    /// Whether it waits for something to be typed before it offers anyone.
    patient: bool,
    inline: bool,
    /// Whether guests are left out.
    members_only: bool,
    without: Vec<String>,
    /// Who is offered without being asked for, with what the list says of them.
    also: Vec<(Someone, SharedString)>,
    /// Whether it is as high as the field of a dialog for sharing.
    tall: bool,
    _heard: Subscription,
}
impl EventEmitter<Chosen> for People {}
impl Focusable for People {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl People {
    /// Finds members of the organization. What else it finds, and how many it takes, the methods after this say.
    pub fn new(
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.into()));
        let heard = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                // A list that is pasted, or a comma after an address, is taken at once.
                if this.addresses && this.input.read(cx).value().contains([',', ';']) {
                    this.take_typed(window, cx);
                }
                this.look(window, cx);
                cx.notify();
            }
            InputEvent::Focus => this.look(window, cx),
            InputEvent::Blur => {
                // A click on someone found takes the focus first.
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        this.open = false;
                        cx.notify();
                    });
                })
                .detach();
            }
            InputEvent::PressEnter { .. } => this.enter(window, cx),
        });
        Self {
            input,
            chosen: vec![],
            results: vec![],
            found: vec![],
            direct: vec![],
            more: false,
            failed: false,
            at: 0,
            open: false,
            place: Place::default(),
            list: Place::default(),
            scroll: ScrollHandle::new(),
            turn: 0,
            answered: 0,
            enters: false,
            kinds: vec!["person".into()],
            sources: vec!["directory".into()],
            behind: HashMap::new(),
            most: usize::MAX,
            addresses: false,
            patient: false,
            inline: false,
            members_only: false,
            without: vec![],
            also: vec![],
            tall: false,
            _heard: heard,
        }
    }
    /// What it finds: `person`, `group`, `agent`, `label`, out of `directory`, `group`, `agent`, `contact`, `other`,
    /// `external`, `label`.
    pub fn finds(mut self, kinds: &[&str], sources: &[&str]) -> Self {
        self.kinds = kinds.iter().map(|kind| kind.to_string()).collect();
        self.sources = sources.iter().map(|source| source.to_string()).collect();
        self
    }
    pub fn one(mut self) -> Self {
        self.most = 1;
        self
    }
    /// Stands in a line of its own without a frame, those who are chosen before what is typed, as at the head of a mail.
    /// It suggests nobody until something is typed.
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }
    /// Finds those who have an e-mail address, a label as all the addresses in it, and takes an address nobody is found
    /// for.
    pub fn addresses(mut self) -> Self {
        self.addresses = true;
        self
    }
    /// Offers nobody before something is typed: for a field that has the focus when its dialog opens.
    pub fn patient(mut self) -> Self {
        self.patient = true;
        self
    }
    /// Leaves guests out, for what only members of the organization may be part of.
    pub fn members_only(mut self) -> Self {
        self.members_only = true;
        self
    }
    pub fn without(mut self, ids: impl IntoIterator<Item = String>) -> Self {
        self.without = ids.into_iter().collect();
        self
    }
    /// The same for a field that is there already, when those to leave out are known later.
    pub fn leave_out(&mut self, ids: impl IntoIterator<Item = String>) {
        self.without = ids.into_iter().collect();
    }
    pub fn having(mut self, chosen: Vec<Someone>) -> Self {
        self.chosen = chosen;
        self
    }
    pub fn chosen(&self) -> &[Someone] {
        &self.chosen
    }
    /// Says something else while it is empty, where what may be typed in it changes.
    pub fn say(&self, placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
        });
    }
    /// What is typed and stands for nobody yet.
    pub fn typed(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }
    pub fn ids(&self) -> Vec<String> {
        self.chosen.iter().map(|one| one.id.clone()).collect()
    }
    pub fn set(&mut self, chosen: Vec<Someone>, cx: &mut Context<Self>) {
        self.chosen = chosen;
        cx.notify();
    }
    /// Chooses by id what something else keeps by id. The names follow, from the address book.
    pub fn set_ids(&mut self, kind: &str, ids: Vec<String>, cx: &mut Context<Self>) {
        let unnamed = ids.iter().map(|id| Someone {
            kind: kind.into(),
            id: id.clone(),
            name: "\u{2026}".into(),
            ..Default::default()
        });
        self.set(unnamed.collect(), cx);
        if ids.is_empty() {
            return;
        }
        let input = AddressbookResolveInput {
            ids: Some(ids),
            ..Default::default()
        };
        cx.read::<AddressbookResolve>("chosen", input, |this, answer, cx| {
            for found in answer.map(|answer| answer.entries).unwrap_or_default() {
                let known = this.chosen.iter_mut().find(|one| one.id == found.id);
                if let Some(one) = known {
                    one.name = found.name;
                    one.email = found.email;
                    one.picture = found.picture;
                    one.title = found.title;
                }
            }
            cx.notify();
        });
    }
    /// The addresses of who is chosen, where it takes addresses.
    pub fn emails(&self) -> Vec<String> {
        let all = self.chosen.iter();
        all.map(|one| one.email.clone().unwrap_or_else(|| one.id.clone()))
            .collect()
    }
    /// Takes the addresses that are typed and not yet chosen. What is none stays in the field, and is the answer.
    pub fn take_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let typed = self.input.read(cx).value().to_string();
        let parts = typed
            .split([',', ';', '\n'])
            .map(str::trim)
            .filter(|part| !part.is_empty());
        let (good, bad): (Vec<_>, Vec<_>) = parts.partition(|part| is_address(part));
        if good.is_empty() {
            return (!bad.is_empty()).then(|| bad.join(", "));
        }
        for address in good {
            let bare = bare(address);
            if !self
                .emails()
                .iter()
                .any(|one| one.eq_ignore_ascii_case(bare))
            {
                self.chosen.push(typed_address(bare));
            }
        }
        let left = bad.join(", ");
        self.input
            .update(cx, |input, cx| input.set_value(left.clone(), window, cx));
        cx.emit(Chosen);
        cx.notify();
        (!left.is_empty()).then_some(left)
    }
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen.clear();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.turn += 1;
        self.enters = false;
        let turn = self.turn;
        let query = self.input.read(cx).value().trim().to_owned();
        // Another one would take the place of who is chosen, so nobody is offered unasked: the list would lie over what
        // is under the field whenever the focus comes back to it.
        let full = self.chosen.len() >= self.most;
        if (self.patient || self.inline || full) && query.is_empty() {
            self.found.clear();
            self.open = false;
            return cx.notify();
        }
        let input = AddressbookSearchInput {
            query: Some(query),
            sources: Some(self.sources.clone()),
            kinds: Some(self.kinds.clone()),
            limit: Some(MOST),
            ..Default::default()
        };
        self.open = true;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.turn != turn {
                    return;
                }
                cx.call_in::<AddressbookSearch>(window, input, move |this, answer, window, cx| {
                    if this.turn == turn {
                        this.answered = turn;
                        this.failed = answer.is_err();
                        let answer = answer.unwrap_or_default();
                        this.more = answer.more;
                        this.take(answer.results, cx);
                        if mem::take(&mut this.enters) {
                            this.enter(window, cx);
                        }
                        cx.notify();
                    }
                });
            });
        })
        .detach();
    }
    fn take(&mut self, results: Vec<Found>, cx: &App) {
        let deliverable = |one: &Found| {
            let label = one
                .member_emails
                .as_ref()
                .is_some_and(|all| !all.is_empty());
            !self.addresses || one.email.is_some() || label
        };
        let mut results = results;
        results.retain(deliverable);
        let behind = results.iter();
        let behind = behind.filter_map(|one| Some((one.id.clone(), one.member_emails.clone()?)));
        self.behind = behind.collect();
        let known = |one: &Someone| {
            (self.members_only && one.guest)
                || self.without.contains(&one.id)
                || self.chosen.iter().any(|chosen| chosen.id == one.id)
        };
        let mut found: Vec<Offer> = vec![];
        for one in results {
            let one = Offer::of(one, cx);
            if !known(&one.one) && !found.iter().any(|other| other.one.is_again(&one.one)) {
                found.push(one);
            }
        }
        found.extend(self.also_found(cx));
        self.results = found;
        self.offer();
        self.at = 0;
        self.scroll.scroll_to_top_of_item(0);
    }
    /// What is offered of what was found: a department once, and all by their kind.
    fn offer(&mut self) {
        self.found = offer::sorted(offer::departments(&self.results, &self.direct));
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Whoever types a name and presses Enter at once means the one who is found for it, and not the first of those
        // who still stand there. Who was gone to with the arrows is meant as they stand.
        let late = self.open && self.answered != self.turn && self.at == 0;
        if let Some(offer) = self.found.get(self.at)
            && self.open
            && !late
        {
            return self.choose(offer.one.clone(), window, cx);
        }
        let typed = self.input.read(cx).value().trim().to_owned();
        if self.addresses && is_address(&typed) {
            self.choose(typed_address(bare(&typed)), window, cx);
        } else {
            self.enters = late;
        }
    }

    /// Enter and Escape are the list's while there is something to choose or to finish, and only then those of the form
    /// around the field, which would be sent without who was meant, or go with all that was filled in.
    fn on_enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let offers = self.open && !self.found.is_empty();
        if !offers && self.input.read(cx).value().trim().is_empty() {
            cx.propagate();
        }
    }
    fn on_escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_shown() {
            self.open = false;
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    fn choose(&mut self, one: Someone, window: &mut Window, cx: &mut Context<Self>) {
        while self.chosen.len() >= self.most {
            self.chosen.remove(0);
        }
        match self
            .behind
            .get(&one.id)
            .filter(|_| self.addresses && one.kind == "label")
        {
            Some(all) => {
                let known = self.emails();
                let new = all.iter().filter(|address| !known.contains(address));
                self.chosen
                    .extend(new.map(|address| typed_address(address)));
            }
            None => self.chosen.push(one),
        }
        self.found.clear();
        self.open = false;
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.turn += 1;
        cx.emit(Chosen);
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if !self.found.is_empty() {
            self.at = (self.at as isize + by).rem_euclid(self.found.len() as isize) as usize;
            self.scroll
                .scroll_to_item(offer::line_of(&self.found, self.at));
            cx.notify();
        }
    }
    /// Nobody was asked for yet what is typed now.
    fn waits(&self) -> bool {
        self.answered != self.turn
    }
    /// Whether the list is there. A field that takes addresses says nothing of an address that nobody has.
    fn is_shown(&self) -> bool {
        self.open && (!self.found.is_empty() || !self.addresses)
    }
}

impl Render for People {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let chosen: Vec<_> = (0..self.chosen.len())
            .map(|at| self.draw_chosen(at, cx))
            .collect();
        let list = self.is_shown().then(|| self.draw_list(window, cx));
        let typed = bare_input(&self.input, cx)
            .appearance(false)
            .bordered(false);
        // Another one takes the place of who is there: a little room to type is enough.
        let room = if self.chosen.len() >= self.most {
            40.
        } else {
            140.
        };
        let line = row().flex_wrap().gap(px(6.)).children(chosen);
        let line = if self.inline {
            line.child(div().flex_1().min_w(px(room)).child(typed))
        } else {
            let focused = self.input.focus_handle(cx).contains_focused(window, cx);
            let typed = Styled::h(typed.small(), px(28.)).py_0().px(px(6.));
            line.min_h(px(36.))
                .px(px(3.))
                .py(px(3.))
                .rounded(px(4.))
                .border_1()
                .border_color(if focused {
                    paint.focus_ring
                } else {
                    paint.line()
                })
                .bg(paint.surface)
                .map(|line| self.grown(line, focused, cx))
                .cursor_text()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.input.update(cx, |input, cx| input.focus(window, cx));
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(room))
                        .child(typed.text_size(px(14.))),
                )
        };
        div()
            .relative()
            .w_full()
            .on_action(cx.listener(Self::on_enter))
            .on_action(cx.listener(Self::on_escape))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "down" => this.step(1, cx),
                    "up" => this.step(-1, cx),
                    "backspace"
                        if this.input.read(cx).value().is_empty()
                            && this.chosen.pop().is_some() =>
                    {
                        cx.emit(Chosen);
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .child(line)
            .child(stands(self.place.clone(), cx))
            .children(list)
    }
}
impl People {
    /// Somebody who is chosen. Their face opens their card.
    fn draw_chosen(&self, at: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let one = &self.chosen[at];
        let face = one.face(24., cx);
        let face = match one.card() {
            Some(card) => who::known(("chosen", at), card, face).into_any_element(),
            None => face,
        };
        let without = cx.text_with("ui.people.remove", &[("name", (&one.name).into())]);
        let without = tiny_icon_button(("without", at), "close", without)
            .size(px(20.))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.chosen.remove(at);
                this.input.update(cx, |input, cx| input.focus(window, cx));
                this.open = false;
                cx.emit(Chosen);
                cx.notify();
            }));
        row()
            .relative()
            .min_w_0()
            .max_w_full()
            .h(px(28.))
            .ps(px(2.))
            .pe(px(4.))
            .gap(px(6.))
            .rounded_full()
            .bg(cx.paint().surface_container)
            .line_height(px(20.))
            .child(face)
            .child(div().min_w_0().child(crate::cut::cut(one.name.clone())))
            .child(without)
            .named(format!("chosen {}", one.name))
    }
}
/// Keeps where a part stands, and draws the view again when that is another place.
fn stands<V: 'static>(place: Place, cx: &Context<V>) -> impl IntoElement + use<V> {
    let view = cx.entity();
    canvas(
        move |bounds, window, _| {
            if place.replace(bounds) != bounds {
                window.on_next_frame(move |_, cx| view.update(cx, |_, cx| cx.notify()));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_who_is_a_contact_too_is_found_once() {
        let from = |source: &str, address: &str| Someone {
            source: source.into(),
            email: Some(address.into()),
            ..Someone::person(source, "Grace")
        };
        let member = from("directory", "grace@example.com");
        assert!(member.is_again(&from("contact", "Grace@example.com")));
        assert!(!member.is_again(&from("contact", "other@example.com")));
        assert!(!member.is_again(&from("directory", "grace@example.com")));
        assert!(!from("contact", "grace@example.com").is_again(&member));
    }
}
