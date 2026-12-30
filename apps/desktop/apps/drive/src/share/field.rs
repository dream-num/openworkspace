//! The field in which one says who: those who are chosen stand in it before what is typed, and the list hangs under it.
//! One is for who may have the file, as `ShareDialog.tsx` draws it, the other for who is written to, the page's
//! `RecipientPicker`. They differ in what they find and in how they look, and work alike.

use super::found::{Book, CHAT, Line, Organization, Pick, offers, plain, recipient};
use crate::access::DEPARTMENT;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Window, canvas, deferred, div,
    prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable, Sizable,
    input::{Enter, Escape, InputEvent, InputState},
};
use ows_api::{
    chat::{RecipientSearch, RecipientSearchInput},
    contacts::{
        AddressbookResolve, AddressbookResolveInput, AddressbookSearch, AddressbookSearchInput,
    },
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Sides, Words, Workspace,
    checkbox::Checkbox,
    cut::cut,
    parts::{bare_input, column, lifted, row, symbol, tiny_icon_button, waiting},
    tip::Tip,
    who::{self, Place},
};
use std::{collections::HashSet, time::Duration};

/// So many are asked for, as on the page, and at most so many addresses are looked up at once.
const ASKED: usize = 20;
const LOOKED_UP: usize = 100;
/// The list stands over the dialog that it belongs to.
const OVER_DIALOGS: usize = usize::MAX / 4;

/// What a field finds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finds {
    /// Who may have the file.
    Holders,
    People,
    Rooms,
}

pub enum Happened {
    /// Who is chosen is not who was.
    Chosen,
    /// Somebody who is no member was chosen, and is not taken.
    Outsider(Pick),
    Typed,
}

pub struct Field {
    finds: Finds,
    input: Entity<InputState>,
    placeholder: SharedString,
    chosen: Vec<Pick>,
    /// The keys of those who have the file already.
    pub without: HashSet<String>,
    pub organization: Organization,
    book: Book,
    lines: Vec<Line>,
    direct: Vec<String>,
    more: bool,
    failed: bool,
    waits: bool,
    open: bool,
    at: usize,
    turn: usize,
    /// The field gets the focus back without opening its list.
    quiet: bool,
    pub off: bool,
    place: Place,
    /// The line that the field stands in with what is beside it. The list is as wide as that.
    pub(super) across: Place,
    list: Place,
    scroll: ScrollHandle,
    _heard: Subscription,
}
impl EventEmitter<Happened> for Field {}
impl Focusable for Field {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Field {
    pub fn new(
        finds: Finds,
        placeholder: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = placeholder.clone();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                if !this.typed(cx).is_empty() {
                    cx.emit(Happened::Typed);
                }
                this.look(window, cx);
            }
            // Recipients are offered before anything is typed, holders are not.
            InputEvent::Focus => {
                if this.finds != Finds::Holders && !std::mem::take(&mut this.quiet) {
                    this.look(window, cx);
                }
            }
            InputEvent::Blur => {
                this.quiet = false;
                // A press on a line takes the focus first.
                cx.spawn(async move |this, cx| {
                    let timer = cx.background_executor().timer(Duration::from_millis(150));
                    timer.await;
                    let _ = this.update(cx, |this: &mut Self, cx| {
                        if this.finds != Finds::Holders {
                            this.close(cx);
                        }
                    });
                })
                .detach();
            }
            InputEvent::PressEnter { .. } => this.enter(window, cx),
        });
        Self {
            finds,
            input,
            placeholder,
            chosen: vec![],
            without: HashSet::new(),
            organization: Organization::default(),
            book: Book::default(),
            lines: vec![],
            direct: vec![],
            more: false,
            failed: false,
            waits: false,
            open: false,
            at: 0,
            turn: 0,
            quiet: false,
            off: false,
            place: Place::default(),
            across: Place::default(),
            list: Place::default(),
            scroll: ScrollHandle::new(),
            _heard: heard,
        }
    }

    pub fn chosen(&self) -> &[Pick] {
        &self.chosen
    }
    pub fn set(&mut self, chosen: Vec<Pick>, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = chosen;
        self.hint(window, cx);
        cx.notify();
    }
    /// Takes one of them out, of whom nothing is to be done anymore.
    pub fn drop(&mut self, key: &str, cx: &mut Context<Self>) {
        self.chosen.retain(|one| one.key() != key);
        cx.notify();
    }
    /// Names those of whom only the id was known.
    pub fn name(&mut self, known: impl Fn(&Pick) -> Option<Pick>, cx: &mut Context<Self>) {
        for one in &mut self.chosen {
            if one.name == one.id
                && let Some(known) = known(one)
            {
                *one = known;
                cx.notify();
            }
        }
    }
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.set(vec![], window, cx);
    }
    fn typed(&self, cx: &App) -> String {
        self.input.read(cx).value().trim().to_owned()
    }
    /// A field for recipients says what it is for until there is one.
    fn hint(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finds == Finds::Holders {
            return;
        }
        let hint = match self.chosen.is_empty() {
            true => self.placeholder.clone(),
            false => SharedString::default(),
        };
        self.input
            .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        (self.open, self.waits) = (false, false);
        cx.notify();
    }
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if self.finds == Finds::Holders && typed.is_empty() {
            return self.close(cx);
        }
        self.turn += 1;
        (self.open, self.waits) = (true, true);
        let (turn, finds) = (self.turn, self.finds);
        let limit = (ASKED + self.chosen.len()) as i64;
        let me = cx.text("drive.share.send.me").to_string();
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let timer = cx.background_executor().timer(Duration::from_millis(120));
            timer.await;
            let _ = this.update_in(cx, |this, _, cx| {
                if this.turn != turn {
                    return;
                }
                match finds {
                    Finds::Holders => cx.work(
                        move |api| find(&api, typed),
                        move |this, answer, cx| {
                            if this.turn == turn {
                                this.failed = answer.is_err();
                                this.book = answer.unwrap_or_default();
                                this.offer(cx);
                                this.first(cx);
                            }
                        },
                    ),
                    finds => {
                        let kind = if finds == Finds::People {
                            "member"
                        } else {
                            "conversation"
                        };
                        let input = RecipientSearchInput {
                            query: Some(typed),
                            me_name: Some(me),
                            kinds: Some(vec![kind.into()]),
                            limit: Some(limit),
                            ..Default::default()
                        };
                        cx.call::<RecipientSearch>(input, move |this, answer, cx| {
                            if this.turn == turn {
                                this.failed = answer.is_err();
                                let answer = answer.unwrap_or_default();
                                this.more = answer.more;
                                let all = answer.results.into_iter();
                                let chosen: HashSet<_> =
                                    this.chosen.iter().map(Pick::key).collect();
                                let lines = all.filter_map(|one| recipient(one, cx));
                                let lines = lines.filter(|line| !chosen.contains(&line.pick.key()));
                                this.lines = lines.take(ASKED).collect();
                                this.first(cx);
                            }
                        });
                    }
                }
            });
        })
        .detach();
    }
    /// Works out who is offered of those who were found.
    fn offer(&mut self, cx: &App) {
        let mut without = self.without.clone();
        without.extend(self.chosen.iter().map(Pick::key));
        self.lines = offers(
            &self.typed(cx),
            &self.book,
            &self.organization,
            &without,
            &self.direct,
            cx,
        );
    }
    fn first(&mut self, cx: &mut Context<Self>) {
        self.waits = false;
        let first = self.lines.iter().position(|line| line.refused.is_none());
        self.at = first.unwrap_or(0);
        self.scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_shown()
            && !self.waits
            && let Some(line) = self.lines.get(self.at).cloned()
        {
            self.choose(line, window, cx);
        }
    }
    fn choose(&mut self, line: Line, window: &mut Window, cx: &mut Context<Self>) {
        if line.refused.is_some() {
            return;
        }
        self.close(cx);
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        if line.outsider {
            return cx.emit(Happened::Outsider(line.pick));
        }
        if line.members.is_empty() {
            self.chosen.push(line.pick);
        } else {
            let members = line.members.iter();
            // Their names follow, from whoever reads who has the file.
            let members = members.map(|id| Pick::person(id, id, None));
            self.chosen.extend(members);
        }
        self.hint(window, cx);
        cx.emit(Happened::Chosen);
    }
    fn take_out(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen.remove(at);
        self.close(cx);
        self.quiet = !self.input.focus_handle(cx).is_focused(window);
        self.input.update(cx, |input, cx| input.focus(window, cx));
        self.hint(window, cx);
        cx.emit(Happened::Chosen);
    }
    fn step(&mut self, by: isize, window: &Window, cx: &mut Context<Self>) {
        if !self.open {
            return self.look(window, cx);
        }
        let count = self.lines.len() as isize;
        for _ in 0..count {
            self.at = (self.at as isize + by).rem_euclid(count) as usize;
            if self.lines[self.at].refused.is_none() {
                break;
            }
        }
        let heads = usize::from(self.finds != Finds::Holders);
        self.scroll.scroll_to_item(self.at + heads);
        cx.notify();
    }

    fn is_shown(&self) -> bool {
        self.open && !self.off
    }
    /// Enter and Escape are the list's while it is open, and only then those of the dialog around it.
    fn on_enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        if !self.is_shown() {
            cx.propagate();
        }
    }
    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_shown() {
            return cx.propagate();
        }
        self.close(cx);
        if self.finds == Finds::Holders {
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn draw_chip(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let pick = &self.chosen[at];
        let holders = self.finds == Finds::Holders;
        let label = [("name", (&pick.name).into())];
        let label = cx.text_with("ui.people.remove", &label);
        let without = tiny_icon_button(("without", at), "close", label)
            .size(px(if holders { 20. } else { 16. }))
            .when(!holders, |button| {
                let sign = symbol("close").size(px(16.));
                button.icon(sign.text_color(paint.on_primary_container))
            })
            .disabled(self.off)
            .on_click(cx.listener(move |this, _, window, cx| this.take_out(at, window, cx)));
        let face = pick.face(24., cx);
        let face = match pick.card() {
            Some(card) => who::known(("chosen", at), card, face).into_any_element(),
            None => face,
        };
        let chip = row()
            .relative()
            .min_w_0()
            .max_w_full()
            .gap(px(6.))
            .rounded(px(6.))
            .text_size(px(13.))
            .line_height(px(18.));
        let chip = if holders {
            chip.h(px(28.))
                .px(px(6.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_container)
        } else {
            chip.h(px(26.))
                .ps(px(3.))
                .pe(px(6.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
        };
        chip.child(face)
            .child(div().min_w_0().child(cut(pick.name.clone())))
            .child(without)
            .named(format!("chosen {}", pick.name))
            .into_any_element()
    }

    fn draw_line(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let line = &self.lines[at];
        let holders = self.finds == Finds::Holders;
        let (here, refused) = (at == self.at, line.refused.is_some());
        // The one the arrows are at is as strong as on the page: a full line among recipients.
        let full = here && !holders && !refused;
        let (ink, soft) = match (full, refused) {
            (true, _) => (paint.on_primary, paint.on_primary),
            (_, true) => (paint.on_surface_disabled, paint.on_surface_disabled),
            _ => (paint.on_surface, paint.on_surface_variant),
        };
        let face = if line.source == "label" {
            super::look::sign("label", 32., cx).into_any_element()
        } else {
            line.pick.face(32., cx)
        };
        let card = line.pick.card().filter(|_| line.source != "label");
        let face = div()
            .relative()
            .flex_none()
            .child(face)
            .children(card.map(|card| who::rests_beside(card, self.list.clone())));
        let choice = line.direct.clone().map(|(id, direct)| {
            let check = Checkbox::new(("below", at))
                .label(cx.text("ui.people.includeBelow"))
                .checked(!direct)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match this.direct.iter().position(|one| *one == id) {
                        Some(at) => drop(this.direct.remove(at)),
                        None => this.direct.push(id.clone()),
                    }
                    this.offer(cx);
                    cx.notify();
                }));
            // A press on it chooses nobody, and leaves the keyboard in the field.
            div()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .child(check)
        });
        let under = line.under.clone().map(|under| {
            div()
                .min_w_0()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(soft)
                .child(cut(under))
        });
        let name = row()
            .gap(px(6.))
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .line_height(px(20.))
                    .font_weight(MEDIUM)
                    .text_color(ink)
                    .child(cut(line.pick.name.clone())),
            )
            .children(badge(&line.source, cx));
        let hint = line.refused.clone();
        row()
            .id(("found", at))
            .role(Role::ListBoxOption)
            .aria_label(line.pick.name.clone())
            .aria_selected(here)
            .relative()
            .flex_none()
            .gap(px(10.))
            .ps(px(14.))
            .pe(px(if holders { 14. } else { 12. }))
            .map(|row| match holders {
                true => row.min_h(px(44.)).py(px(6.)),
                false => row.h(px(40.)),
            })
            .when(!refused, |row| row.cursor_pointer())
            .when(!refused && !full, |row| {
                row.hover(|row| row.bg(paint.state_hover))
            })
            .when(full, |row| row.bg(paint.primary))
            .when(here && holders, |row| row.bg(paint.state_hover))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.at != at {
                    this.at = at;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    window.prevent_default();
                    if let Some(line) = this.lines.get(at).cloned() {
                        this.choose(line, window, cx);
                    }
                }),
            )
            .when_some(hint, |row, hint| row.tip(hint))
            .child(face)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .children(choice)
                    .children(under),
            )
            .named(format!("found {}", line.pick.name))
            .into_any_element()
    }

    fn draw_list(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let holders = self.finds == Finds::Holders;
        let mut rows = vec![];
        if !holders && !self.lines.is_empty() {
            let head = div()
                .pt(px(6.))
                .pb(px(4.))
                .px(px(14.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::BOLD)
                .text_color(paint.on_surface_variant)
                .says(cx.text("drive.share.send.inside"));
            rows.push(head.into_any_element());
        }
        rows.extend((0..self.lines.len()).map(|at| self.draw_line(at, cx)));
        // While the next answer is on its way, who was found for the last one still stands there.
        let end = match (self.lines.is_empty(), self.waits, self.failed) {
            (true, true, _) => {
                let runs = div().h(px(3.)).child(waiting(cx));
                rows.push(div().p(px(14.)).child(runs).into_any_element());
                None
            }
            (true, _, true) if holders => Some("ui.people.failed"),
            (true, _, true) => Some("drive.share.send.failed"),
            (true, ..) if holders => Some("ui.people.none"),
            (true, ..) => Some("drive.share.send.none"),
            (false, false, _) if !holders && self.more => Some("ui.people.typeMore"),
            (false, false, _) if !holders => Some("ui.people.noMore"),
            _ => None,
        };
        let end = end.map(|end| {
            div()
                .px(px(14.))
                .py(px(8.))
                .text_size(px(13.))
                .text_color(paint.on_surface_muted)
                .says(cx.text(end))
        });
        let field = self.place.get();
        let window_high = window.viewport_size().height;
        let under = window_high - field.bottom() - px(12.);
        let over = field.top() - px(12.);
        let (most, below) = match holders {
            true => (px(280.).min(window_high * 0.34), true),
            false => {
                let below = under >= px(200.) || under >= over;
                (px(360.).min(if below { under } else { over }), below)
            }
        };
        let list = column()
            .id("found")
            .role(Role::ListBox)
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .max_h(most)
            .py(px(6.))
            .children(rows)
            .children(end);
        let list = div()
            .absolute()
            .at_start()
            .w(self.across.get().size.width.max(field.size.width))
            .map(|list| match (below, holders) {
                (true, true) => list.top_full(),
                (true, false) => list.top_full().mt(px(4.)),
                (false, _) => list.bottom_full().mb(px(4.)),
            })
            .occlude()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.raised())
            .shadow(lifted())
            .text_size(px(14.))
            .line_height(px(20.))
            .overflow_hidden()
            .child(list)
            .child(stands(self.list.clone(), cx));
        deferred(list)
            .with_priority(OVER_DIALOGS)
            .into_any_element()
    }
}

/// Where somebody was found, in small letters behind their name.
fn badge(source: &str, cx: &App) -> Option<impl IntoElement + use<>> {
    let paint = cx.paint();
    let words = match source {
        "" => return None,
        "group" => cx.text("drive.share.source.group"),
        "role" => cx.text("drive.share.source.role"),
        "department" => cx.text("drive.share.departmentAccess"),
        source => cx.language().text_if(&format!("ui.who.source.{source}"))?,
    };
    let (ground, ink): (Hsla, Hsla) = match source {
        "directory" => (paint.primary_container, paint.on_primary_container),
        "contact" | "label" => (paint.secondary_container, paint.on_secondary_container),
        "external" => (paint.surface_tonal, paint.primary),
        _ => (paint.surface_container, paint.on_surface_variant),
    };
    let badge = row()
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(4.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(11.))
        .line_height(px(18.))
        .font_weight(MEDIUM);
    Some(badge.says(words))
}

/// Finds who may have the file, and which of the contacts are members.
fn find(api: &Api, typed: String) -> Answer<Book> {
    let sources = [
        "directory",
        "group",
        "label",
        "contact",
        "other",
        "external",
    ];
    let answer = api.call::<AddressbookSearch>(&AddressbookSearchInput {
        query: Some(typed),
        sources: Some(sources.map(str::to_owned).into()),
        limit: Some(ASKED as i64),
        ..Default::default()
    })?;
    let mut found = answer.results;
    // Inviting a colleague can keep them among the contacts too: they are found once.
    let known: HashSet<String> = found
        .iter()
        .filter(|one| one.source == "directory")
        .filter_map(|one| one.email.as_deref().map(plain))
        .collect();
    let again = |email: &Option<String>| {
        let email = email.as_deref().map(plain);
        email.is_some_and(|email| known.contains(&email))
    };
    found.retain(|one| one.source != "other" || !again(&one.email));
    let contacts = found
        .iter()
        .filter(|one| one.kind == "person" && one.source != "directory");
    let emails = contacts.flat_map(|one| one.email.iter().chain(one.emails.iter().flatten()));
    let mut emails: Vec<String> = emails.cloned().collect();
    emails.sort_unstable();
    emails.dedup();
    let mut book = Book {
        found,
        ..Book::default()
    };
    for part in emails.chunks(LOOKED_UP) {
        let answer = api.call::<AddressbookResolve>(&AddressbookResolveInput {
            emails: Some(part.to_vec()),
            ..Default::default()
        })?;
        for one in answer.entries {
            let here = one.member_state.as_deref().unwrap_or("active") == "active";
            let is_member = one.source == "directory" && one.kind == "person" && here;
            if let Some(email) = one.email.as_deref().map(plain).filter(|_| is_member) {
                book.members.insert(email, one);
            }
        }
    }
    Ok(book)
}

/// Keeps where a part stands, and draws the view again when that is another place.
pub fn stands<V: 'static>(place: Place, cx: &Context<V>) -> impl IntoElement + use<V> {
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

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let holders = self.finds == Finds::Holders;
        let chips: Vec<_> = (0..self.chosen.len())
            .map(|at| self.draw_chip(at, cx))
            .collect();
        let has_chips = !chips.is_empty();
        let focused = self.input.focus_handle(cx).contains_focused(window, cx);
        let typed = bare_input(&self.input, cx)
            .appearance(false)
            .bordered(false)
            .disabled(self.off);
        let typed = Styled::h(typed.small(), px(if holders { 32. } else { 28. }));
        let nothing = self.chosen.is_empty() && self.typed(cx).is_empty();
        let says = (self.off && holders && nothing).then(|| self.placeholder.clone());
        let line = row()
            .flex_wrap()
            .rounded(px(6.))
            .border_1()
            .border_color(if focused {
                paint.focus_ring
            } else {
                paint.line()
            })
            .when(focused, |line| {
                let halo = paint.focus_ring.opacity(0.26);
                line.shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), halo).spread_radius(px(3.)),
                ])
            })
            .bg(paint.surface)
            .cursor_text()
            .map(|line| match holders {
                true => line.min_h(px(44.)).gap(px(4.)).px(px(10.)).py(px(4.)),
                false => line.min_h(px(40.)).gap(px(6.)).px(px(8.)).py(px(5.)),
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.input.update(cx, |input, cx| input.focus(window, cx));
                    if this.finds != Finds::Holders && !this.open && !this.off {
                        this.look(window, cx);
                    }
                }),
            )
            .children(chips)
            .child(
                div()
                    .flex_1()
                    .min_w(px(if holders || !has_chips { 140. } else { 50. }))
                    .map(|typing| match says {
                        // Why nobody can be added is read as well as any other words.
                        Some(says) => typing
                            .px(px(4.))
                            .text_size(px(14.))
                            .text_color(paint.on_surface_variant)
                            .child(cut(says)),
                        None => typing.child(typed.py_0().px(px(4.)).text_size(px(14.))),
                    }),
            );
        let hint = holders.then(|| cx.text("drive.share.directoryHint"));
        let list = self.is_shown().then(|| self.draw_list(window, cx));
        div()
            .id("who")
            .relative()
            .w_full()
            .on_action(cx.listener(Self::on_enter))
            .on_action(cx.listener(Self::on_escape))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "down" => this.step(1, window, cx),
                    "up" => this.step(-1, window, cx),
                    "backspace"
                        if this.input.read(cx).value().is_empty() && !this.chosen.is_empty() =>
                    {
                        this.take_out(this.chosen.len() - 1, window, cx);
                    }
                    _ => {}
                }
            }))
            .child(
                div()
                    .id("who-line")
                    .relative()
                    .child(line)
                    // The list is under the pointer once something is typed, and the strip would lie over it.
                    .when_some(hint.filter(|_| !self.open), |line, hint| line.tip(hint))
                    .child(stands(self.place.clone(), cx)),
            )
            .children(list)
    }
}

/// Whether one of them is a department, which has a rule of its own to tell.
pub fn has_department(chosen: &[Pick]) -> bool {
    chosen.iter().any(|pick| pick.kind == DEPARTMENT)
}
/// Whether this is a conversation.
pub fn is_room(pick: &Pick) -> bool {
    pick.kind == CHAT
}
/// The account and the organization a message is sent for, which the workspace checks.
pub fn sender(cx: &App) -> (String, String) {
    let me = &Workspace::of(cx).me;
    let workspace = me.workspace.as_ref();
    let workspace = workspace.map(|workspace| workspace.id.clone());
    (me.user.id.clone(), workspace.unwrap_or_default())
}
