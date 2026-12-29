//! The to-dos in the middle: a line for each, with what is known of it at the right, and over them the line that adds.
//! Beside an open to-do there is less room, and what is known stands under the title, as it does in the cards of the
//! board. In a list a line is carried to another place, or moved there with Alt and the arrows.

use crate::{
    Place, Todos,
    filter::{day_of, due_text, plan_text},
    order::{self, Sort},
};
use gpui::{
    AnyElement, App, Context, Div, Focusable, FontWeight, IntoElement, KeyDownEvent, Render, Role,
    SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{Escape, Input},
    scroll::ScrollableElement,
};
use ows_api::todos::{
    ItemConfirm, ItemConfirmInput, ItemDismiss, ItemDismissInput, item_list::Item,
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    parts::{
        Pressed, SIDE, Worded, column, empty, failed, glyph, icon_button, lifted, quiet, row,
        small_button, symbol, waiting_rows,
    },
    people::person,
    who::{self, Card},
};
use std::{collections::BTreeMap, rc::Rc};

/// How wide the rail of the apps is.
const RAIL: f32 = 70.;
/// How wide the list is at least where what is known stands in columns.
const COLUMNS: f32 = 860.;
/// How wide the column of due dates is, where none has a time that is longer.
const DUE: f32 = 124.;
/// Where the titles begin: after the circle, in the list as in the line that adds. Before the circle there is room for
/// the grip.
const TITLE: f32 = 56.;
const GRIP: f32 = 13.;
/// How many lines a title has in a card before it is cut.
const LINES: usize = 3;

/// What is known of a to-do in the columns that all rows share, where one of them has something to say there.
#[derive(Clone, Copy, Default)]
pub(super) struct Columns {
    who: bool,
    list: bool,
}
/// Where what is known of a to-do stands.
#[derive(Clone, Copy)]
pub(super) enum Shape {
    /// At the right, in columns.
    Columns(Columns),
    /// Under the title, with the day at the right.
    Lines,
    /// All of it under the title, which has as many lines as it needs.
    Card,
}

/// The to-dos a list has places for, in their order: what is carried goes between two of them.
type Places = Rc<Vec<(String, f64)>>;

/// Where a row stands.
#[derive(Clone)]
pub(super) struct Stands {
    shape: Shape,
    /// The list that shows it, where one does.
    within: Option<String>,
    /// None where its place cannot be changed.
    places: Option<Places>,
    step: bool,
}
impl Stands {
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            within: None,
            places: None,
            step: false,
        }
    }
    fn within(&self) -> Option<&str> {
        self.within.as_deref()
    }
}

/// A to-do that is carried to another place in its list.
#[derive(Clone)]
struct Carried {
    id: String,
    title: SharedString,
    list: String,
}
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        // Not `cut`: what is carried is drawn outside of the window's own drawing.
        row()
            .max_w(px(280.))
            .h(px(36.))
            .px(px(12.))
            .rounded(px(6.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .shadow(lifted())
            .text_size(px(14.))
            .text_color(paint.on_surface)
            .child(div().min_w_0().truncate().says(self.title.clone()))
    }
}

/// How a fact stands: the due date on a ground of its own, what is late in its color, and the others as words alone.
#[derive(Clone, Copy, PartialEq)]
enum Weight {
    Words,
    Date,
    Late,
}

/// Something that is known of a to-do.
fn fact(icon: &str, text: impl Into<SharedString>, weight: Weight, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .relative()
        .min_w_0()
        .h(px(20.))
        .gap(px(4.))
        .text_color(paint.on_surface_variant)
        .text_size(px(12.))
        .line_height(px(18.))
        .when(weight != Weight::Words, |fact| {
            // The same on a row that is chosen or pointed at as on one that is not.
            fact.px(px(6.))
                .rounded(px(4.))
                .bg(paint.on_surface.opacity(0.06))
        })
        .when(weight == Weight::Late, |fact| {
            fact.bg(paint.error_container)
                .text_color(paint.on_error_container)
        })
        .child(symbol(icon).size(px(14.)).flex_none())
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(ows_ui::cut::cut(text.into())),
        )
}

/// What is written about a to-do, on one line. What a chat message said stands under its title already, and its address
/// says nothing here.
fn preview(item: &Item) -> Option<String> {
    let notes = item.notes.as_deref()?;
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let from = item.source.as_ref().map(|source| source.r#type.as_str());
    if from != Some("chat.conversation") {
        return Some(words(notes)).filter(|notes| !notes.is_empty());
    }
    let first = words(notes.split("\n\n").next().unwrap_or_default());
    let is_address = first.contains("#/chat/") && !first.contains(' ');
    let cut = item.title.chars().count() == 120 && first.starts_with(&item.title);
    let same = first == item.title || cut;
    (!first.is_empty() && !is_address && !same).then_some(first)
}

impl Todos {
    fn due(&self, item: &Item, cx: &App) -> Option<Div> {
        let late = item.overdue && item.state != "done";
        let again = item.repeat.is_some();
        let again = again.then(|| symbol("repeat").size(px(14.)));
        let weight = if late { Weight::Late } else { Weight::Date };
        due_text(item, cx).map(|text| fact("flag", text, weight, cx).children(again))
    }

    /// When it is planned, and how many of its steps are done.
    fn progress(&self, item: &Item, cx: &App) -> Vec<AnyElement> {
        let mut facts: Vec<AnyElement> = vec![];
        if item.accepted_in_meeting == Some(true) {
            let text = cx.text("todos.acceptedInMeeting");
            let accepted = fact("check", text, Weight::Words, cx);
            let accepted = accepted.flex_none();
            facts.push(
                accepted
                    .named(format!("accepted {}", item.title))
                    .into_any_element(),
            );
        }
        if let Some(text) = plan_text(item, cx) {
            let late = item.planned.as_ref().is_some_and(|plan| plan.after_due);
            let weight = if late && item.state != "done" {
                Weight::Late
            } else {
                Weight::Words
            };
            let said = cx.text_with("todos.plannedAt", &[("when", text.clone().into())]);
            facts.push(
                fact("schedule", text, weight, cx)
                    .id("plan")
                    .aria_label(said)
                    .flex_none()
                    .named(format!("plan {}", item.title))
                    .into_any_element(),
            );
        }
        if item.steps.total > 0 {
            let given = [
                ("done", item.steps.done.into()),
                ("total", item.steps.total.into()),
            ];
            let text = cx.text_with("todos.stepsDone", &given);
            let steps = fact("check_box", text, Weight::Words, cx);
            facts.push(steps.flex_none().into_any_element());
        }
        facts
    }

    /// Whose it is, or who has it now, where that is not the person alone.
    fn who(&self, item: &Item, cx: &App) -> Option<Div> {
        let mine = item.owner.id == Workspace::of(cx).me.user.id;
        let who = match (&item.assigned_by, &item.assigned_to) {
            (Some(by), _) if mine && by.id != item.owner.id => {
                let name = by.name.as_ref();
                name.map(|name| (Some("todos.assignedBy"), &by.id, name))
            }
            (_, Some(to)) if to.id != item.owner.id => {
                let name = to.name.as_ref();
                name.map(|name| (Some("todos.waitsFor"), &to.id, name))
            }
            _ if !mine => {
                let name = item.owner.name.as_ref();
                name.map(|name| (None, &item.owner.id, name))
            }
            _ => None,
        };
        who.map(|(text, id, name)| {
            let at = SharedString::from(format!("whose {}", item.id));
            let card = Card::person(id, name);
            let shown = row().relative().min_w_0();
            let shown = match text {
                // Whose it is needs no words that are seen.
                None => {
                    let says = cx.text_with("todos.of", &[("name", name.into())]);
                    shown.child(who::chip(at, card, 20., cx).label(says))
                }
                Some(text) => {
                    let text = cx.text_with(text, &[("name", name.into())]);
                    let face = person(id, name.clone(), None, 20., cx).plain();
                    let words = div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(cx.paint().on_surface_variant)
                        .child(ows_ui::cut::cut(text.clone()));
                    let face = div().flex_none().child(face);
                    let whose = row().min_w_0().gap(px(6.)).child(face).child(words);
                    shown.child(who::known(at, card, whose).label(text))
                }
            };
            shown.named(format!("who {name}"))
        })
    }

    /// The list it is in, where another shows it, or a view does.
    fn listed(&self, item: &Item, within: Option<&str>, cx: &App) -> Option<Div> {
        let listed = self.list(&item.list);
        let listed = listed.filter(|list| !list.primary && within != Some(&list.id));
        listed.map(|list| fact("checklist", list.title.clone(), Weight::Words, cx))
    }

    fn draw_tick(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let (icon, label, ink) = if item.state == "done" {
            ("check_circle", "todos.undone", paint.primary)
        } else {
            (
                "radio_button_unchecked",
                "todos.done",
                paint.on_surface_variant,
            )
        };
        let id = item.id.clone();
        icon_button("tick", icon, cx.text(label))
            .icon(glyph(icon).text_color(ink))
            .disabled(item.access == "read")
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.finish(&id, None, window, cx);
            }))
            .named(format!("tick {}", item.title))
    }
    fn draw_star(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let (icon, label, name, ink) = if item.starred {
            ("star-fill", "todos.unstar", "starred", paint.warning)
        } else {
            ("star", "todos.star", "star", paint.on_surface_variant)
        };
        let item = item.clone();
        icon_button("star", icon, cx.text(label))
            .icon(glyph(icon).text_color(ink))
            .disabled(item.access == "read")
            .named(format!("{name} {}", item.title))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.star(&item, window, cx);
            }))
    }
    /// What somebody else gave the person to do waits until it is taken.
    fn draw_answer(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let (yes, no) = (item.id.clone(), item.id.clone());
        row()
            .flex_none()
            .gap(px(8.))
            .child(
                small_button("dismiss")
                    .worded(cx.text("todos.dismiss"))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        cx.stop_propagation();
                        let input = ItemDismissInput { item: no.clone() };
                        cx.call_in::<ItemDismiss>(window, input, |this, answer, window, cx| {
                            this.took(answer.map(|_| ()), Some("todos.dismissed"), window, cx);
                        });
                    }))
                    .named(format!("dismiss {}", item.title)),
            )
            .child(
                small_button("confirm-item")
                    .primary()
                    .worded(cx.text("todos.confirm"))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        cx.stop_propagation();
                        let input = ItemConfirmInput {
                            item: yes.clone(),
                            ..Default::default()
                        };
                        cx.call_in::<ItemConfirm>(window, input, |this, answer, window, cx| {
                            this.took(answer.map(|_| ()), Some("todos.confirmed"), window, cx);
                        });
                    }))
                    .named(format!("confirm {}", item.title)),
            )
    }

    pub(super) fn draw_row(
        &self,
        item: &Item,
        stands: &Stands,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let (done, pending) = (item.state == "done", item.state == "pending");
        let step = stands.step;
        let is_card = matches!(stands.shape, Shape::Card);
        let chosen = self.open.as_ref().is_some_and(|(id, _)| *id == item.id);
        let due = self.due(item, cx);
        let progress = self.progress(item, cx);
        let (who, listed) = (
            self.who(item, cx),
            self.listed(item, stands.within(), cx).filter(|_| !step),
        );
        let steps: Vec<_> = if step {
            vec![]
        } else {
            let under = Stands {
                places: None,
                step: true,
                ..stands.clone()
            };
            self.steps(&item.id)
                .iter()
                .filter(|step| step.state != "done")
                .map(|step| self.draw_row(step, &under, cx))
                .collect()
        };
        let notes = preview(item).filter(|_| !step);
        let notes = notes.map(|notes| quiet(notes, cx).flex_1().min_w_0().truncate());
        // What the notes of the meeting say now is not what the person was given.
        let changed = pending && item.source_changed == Some(true);
        let changed =
            changed.then(|| quiet(cx.text("todos.minutesChanged"), cx).whitespace_normal());
        let title = div()
            .w_full()
            .when(done, |title| {
                title.line_through().text_color(paint.on_surface_variant)
            })
            .map(|title| match is_card {
                true => title
                    .pt(px(4.))
                    .line_height(px(20.))
                    .line_clamp(LINES)
                    .text_ellipsis()
                    .says(item.title.clone()),
                false => title.truncate().child(ows_ui::cut::cut(item.title.clone())),
            });
        let words = column().flex_1().min_w_0().gap(px(2.)).child(title);
        let (words, beside) = match stands.shape {
            Shape::Columns(columns) => {
                // Whose they are and where they are is each read from top to bottom, and the dates end where the stars
                // are.
                let room = self.room;
                let column = |shown: bool, share: f32, fact: Option<Div>| {
                    let wide = (room * share).clamp(108., 190.);
                    shown.then(|| row().flex_none().w(px(wide)).children(fact))
                };
                let beside = row()
                    .flex_none()
                    .gap(px(16.))
                    .children(progress)
                    .children(column(columns.who, 0.16, who))
                    .children(column(columns.list, 0.13, listed))
                    .child(
                        row()
                            .flex_none()
                            .min_w(px(DUE))
                            .justify_to_end()
                            .children(due),
                    );
                let notes = notes.map(|notes| row().w_full().child(notes));
                (words.children(notes).children(changed), Some(beside))
            }
            Shape::Lines => {
                let known = progress.into_iter();
                let known = known.chain(who.map(IntoElement::into_any_element));
                let known = known.chain(listed.map(IntoElement::into_any_element));
                let known: Vec<_> = known.collect();
                let known = (!known.is_empty() || notes.is_some()).then(|| {
                    row()
                        .w_full()
                        .overflow_hidden()
                        .gap(px(12.))
                        .children(known)
                        .children(notes)
                });
                let beside = row().flex_none().children(due);
                (words.children(known).children(changed), Some(beside))
            }
            Shape::Card => {
                let whole = |fact: Div| fact.max_w_full().into_any_element();
                let known = listed.map(whole).into_iter();
                let known = known.chain(who.map(whole)).chain(due.map(whole));
                let known: Vec<_> = known.chain(progress).collect();
                let known = (!known.is_empty()).then(|| {
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap_x(px(8.))
                        .gap_y(px(2.))
                        .children(known)
                });
                let notes = notes.map(|notes| row().w_full().child(notes));
                let answer = pending.then(|| self.draw_answer(item, cx).pt(px(6.)));
                let words = words.children(notes).children(known);
                (words.children(changed).children(answer), None)
            }
        };
        let group = SharedString::from(format!("row {}", item.id));
        let menu = (!pending).then(|| self.draw_row_menu(item, stands.within(), group.clone(), cx));
        let acts = row()
            .flex_none()
            .gap(px(2.))
            // A step has no star, and its date stands under the others all the same.
            .children(menu.map(|menu| div().w(px(28.)).children(menu)))
            .children((!pending && !step).then(|| self.draw_star(item, cx)))
            .children((!pending && step && !is_card).then(|| div().w(px(28.))));
        let places = stands.places.clone();
        let id = item.id.clone();
        let body = row()
            .id(SharedString::from(format!("item {}", item.id)))
            .group(group.clone())
            .role(Role::Button)
            .aria_label(SharedString::from(item.title.clone()))
            .relative()
            .min_h(px(42.))
            // The ground of a row that is pointed at does not touch that of one that is open.
            .my(px(1.))
            .mx(px(8.))
            .ps(px(if step { GRIP + 32. } else { GRIP }))
            .pe(px(4.))
            .py(px(6.))
            .gap(px(8.))
            .rounded(px(6.))
            .pressed(paint.focus_ring)
            .map(|row| match chosen {
                true => row.bg(paint.primary_container.opacity(0.7)),
                false => row.hover(|row| row.bg(paint.state_hover)),
            })
            .when(is_card, Styled::items_start)
            .when_some(places, |line, places| {
                self.carried(line, item, places, group, cx)
            })
            .children((!pending).then(|| self.draw_tick(item, cx)))
            .child(words.when(pending, |words| words.ps(px(3.))))
            .children(beside)
            .children((pending && !is_card).then(|| self.draw_answer(item, cx)))
            .child(acts)
            .on_click(cx.listener(move |this, _, window, cx| this.look_at(&id, window, cx)))
            .named(format!("item {}", item.title));
        let from = if step { TITLE + 32. } else { TITLE };
        let new = self.step.as_ref().filter(|new| new.parent == item.id);
        column()
            .flex_none()
            .child(body)
            .child(
                div()
                    .ms(px(if pending { 24. } else { from }))
                    .me(px(16.))
                    .h(px(1.))
                    .bg(paint.divider_soft),
            )
            .children(steps)
            .children(new.map(|new| {
                let field = Input::new(&new.title).appearance(false);
                row()
                    .relative()
                    .h(px(38.))
                    .ps(px(TITLE + 2.))
                    .pe(px(12.))
                    .gap(px(2.))
                    .child(symbol("add").size(px(18.)).text_color(paint.primary))
                    .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                        cx.stop_propagation();
                        this.drop_step(cx);
                    }))
                    .child(field.text_size(px(14.)))
                    .named("new-step")
            }))
            .into_any_element()
    }

    /// Lets a row be carried to another place in its list, and says so with a grip where it is pointed at.
    fn carried(
        &self,
        line: gpui::Stateful<Div>,
        item: &Item,
        places: Places,
        group: SharedString,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let paint = cx.paint();
        let held = Carried {
            id: item.id.clone(),
            title: item.title.clone().into(),
            list: item.list.clone(),
        };
        let at = places.iter().position(|(id, _)| *id == item.id);
        let at = at.unwrap_or_default();
        let (id, onto) = (item.id.clone(), places.clone());
        let (list, line_ink) = (item.list.clone(), paint.primary);
        let grip = symbol("drag_indicator")
            .size(px(16.))
            .text_color(paint.on_surface_variant);
        let grip = div()
            .absolute()
            .starts_at(px(0.))
            .top_0()
            .h(px(40.))
            .along()
            .items_center()
            .opacity(0.)
            .group_hover(group, |grip| grip.opacity(1.))
            .child(grip);
        line.on_drag(held, |held, _, _, cx| cx.new(|_| held.clone()))
            // The line is there all the time, so that nothing moves while something is carried over it.
            .border_t_2()
            .border_color(gpui::transparent_black())
            .drag_over::<Carried>(move |line, held, _, _| match held.list == list {
                true => line.border_color(line_ink),
                false => line,
            })
            .on_drop(cx.listener(move |this, held: &Carried, window, cx| {
                this.put(held, &onto, at, window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                let down = match key.key.as_str() {
                    "up" => false,
                    "down" => true,
                    _ => return,
                };
                if !key.modifiers.alt {
                    return;
                }
                cx.stop_propagation();
                window.prevent_default();
                if let Some(position) = order::step(&places, &id, down) {
                    this.place(&id, position, window, cx);
                }
            }))
            .child(grip)
    }
    /// Puts what was carried here before the to-do at `onto`, or at the end.
    fn put(
        &mut self,
        held: &Carried,
        places: &[(String, f64)],
        onto: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(position) = order::put(places, &held.id, onto) {
            self.place(&held.id, position, window, cx);
        }
    }
    /// The foot of a list, where what is carried goes to the end.
    fn draw_end(&self, places: Places, list: String, cx: &Context<Self>) -> AnyElement {
        let ink = cx.paint().primary;
        div()
            .id("end")
            .relative()
            .flex_none()
            .h(px(12.))
            .mx(px(8.))
            .border_t_2()
            .border_color(gpui::transparent_black())
            .drag_over::<Carried>(move |line, held, _, _| match held.list == list {
                true => line.border_color(ink),
                false => line,
            })
            .on_drop(cx.listener(move |this, held: &Carried, window, cx| {
                this.put(held, &places, places.len(), window, cx);
            }))
            .named("end")
            .into_any_element()
    }

    /// The room for the list beside the rail, the lists and an open to-do.
    pub(super) fn measure(&self, window: &Window) -> f32 {
        let window = f32::from(ows_ui::frame::inner(window).size.width) - RAIL - SIDE;
        let both = self.detail_at.room().map_or(window, f32::from);
        let beside = self.open.as_ref().and_then(|_| self.detail_at.wide());
        both - beside.map_or(0., f32::from)
    }

    pub(super) fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Loaded::Failed(error) = &self.items {
            return failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx)
                .into_any_element();
        }
        if self.items.ready().is_none() {
            return waiting_rows(6).into_any_element();
        }
        if self.place == Place::View("all") {
            return self.draw_board(cx);
        }
        let (open, done) = self.in_place(&self.place, cx);
        if open.is_empty() && done.is_empty() {
            let lead = Some(cx.text("todos.emptyLead"));
            let adds = self.may_add().then(|| {
                small_button("empty-add")
                    .icon(symbol("add").min_size(px(16.)))
                    .worded(cx.text("todos.add"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.composer.focus_handle(cx).focus(window, cx);
                    }))
                    .named("empty-add")
            });
            return empty("checklist", cx.text("todos.empty"), lead, cx)
                .children(adds)
                .named("empty")
                .into_any_element();
        }
        let shape = if self.room >= COLUMNS {
            let within = match &self.place {
                Place::List(id) => Some(id.as_str()),
                Place::View(_) => None,
            };
            let all = open.iter().chain(&done).copied();
            let steps: Vec<_> = all.clone().flat_map(|item| self.steps(&item.id)).collect();
            let known = |known: Columns, item: &Item| Columns {
                who: known.who || self.who(item, cx).is_some(),
                list: known.list || self.listed(item, within, cx).is_some(),
            };
            Shape::Columns(all.chain(&steps).fold(Columns::default(), known))
        } else {
            Shape::Lines
        };
        let rows = self.draw_rows(&self.place.clone(), shape, (open, done), cx);
        column()
            .size_full()
            .overflow_y_scrollbar()
            .pt(px(4.))
            .pb(px(24.))
            .children(rows)
            .into_any_element()
    }

    /// What a place shows: what is to be done, by the day where it goes by days, and what is done, once it is opened.
    pub(super) fn draw_rows(
        &self,
        place: &Place,
        shape: Shape,
        (open, done): (Vec<&Item>, Vec<&Item>),
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let list = match place {
            Place::List(id) => self.list(id),
            Place::View(_) => None,
        };
        let sort = self.sort_of(place);
        // Only the person's own order has places, and what is in another list has none here.
        let own = list.filter(|list| list.access != "read" && sort == Sort::Own);
        let places = own.map(|list| {
            let own = open.iter().filter(|item| item.list == list.id);
            Rc::new(own.map(|item| (item.id.clone(), item.position)).collect())
        });
        let stands = Stands {
            within: list.map(|list| list.id.clone()),
            ..Stands::new(shape)
        };
        let in_list = |item: &Item| Stands {
            places: places
                .clone()
                .filter(|_| own.is_some_and(|list| item.list == list.id)),
            ..stands.clone()
        };
        // The views across lists say which day a to-do is for; a list keeps the person's own order.
        let by_day = matches!(place, Place::View("assigned" | "shared" | "starred"));
        let by_day = by_day && sort == Sort::Date;
        let mut groups: BTreeMap<u8, Vec<&Item>> = BTreeMap::new();
        let today = cx.clock().now().date().to_string();
        for item in &open {
            let group = match day_of(item) {
                _ if !by_day => 0,
                None => 4,
                Some(day) => match day.cmp(&today) {
                    std::cmp::Ordering::Less => 1,
                    std::cmp::Ordering::Equal => 2,
                    std::cmp::Ordering::Greater => 3,
                },
            };
            groups.entry(group).or_default().push(item);
        }
        let mut parts: Vec<AnyElement> = vec![];
        for (group, items) in groups {
            let title = ["", "overdue", "today", "upcoming", "undated"][group as usize];
            if !title.is_empty() {
                parts.push(self.draw_group(title, items.len(), cx).into_any_element());
            }
            for item in items {
                parts.push(self.draw_row(item, &in_list(item), cx));
            }
        }
        if let (Some(places), Some(list)) = (places, list) {
            parts.push(self.draw_end(places, list.id.clone(), cx));
        }
        if done.is_empty() {
            return parts;
        }
        let only_done = *place == Place::View("done");
        let shown = only_done || self.done_shown.contains(&place.key());
        if !only_done {
            parts.push(self.draw_done(place, done.len(), shown, cx));
        }
        if shown {
            for item in done {
                parts.push(self.draw_row(item, &stands, cx));
            }
        }
        parts
    }

    /// The line over what is done, which shows it or puts it away.
    fn draw_done(&self, place: &Place, many: usize, shown: bool, cx: &Context<Self>) -> AnyElement {
        let label = cx.text_with("todos.completedCount", &[("count", many.into())]);
        let arrow = match shown {
            true => "keyboard_arrow_down",
            false => "chevron_right",
        };
        let key = place.key();
        // The tour finds the one of a card by its list.
        let name = match (&self.place, place) {
            (Place::View(_), Place::List(id)) => {
                let list = self.list(id).map(|list| list.title.clone());
                format!("done {}", list.unwrap_or_default())
            }
            _ => "done".to_owned(),
        };
        row()
            .id("done")
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_expanded(shown)
            .relative()
            .flex_none()
            .h(px(32.))
            .mt(px(8.))
            .mx(px(8.))
            .ps(px(16.))
            .gap(px(8.))
            .rounded(px(6.))
            .pressed(cx.paint().focus_ring)
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .text_color(cx.paint().on_surface_variant)
            .hover(|line| line.bg(cx.paint().state_hover))
            .child(symbol(arrow).size(px(20.)))
            .says(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.done_shown.remove(&key) {
                    this.done_shown.insert(key.clone());
                }
                cx.notify();
            }))
            .named(name)
            .into_any_element()
    }

    /// Which day the next ones are for, and how many they are.
    fn draw_group(&self, title: &str, many: usize, cx: &App) -> Div {
        let paint = cx.paint();
        let ink = if title == "overdue" {
            paint.error
        } else {
            paint.on_surface
        };
        row()
            .flex_none()
            .px(px(16.))
            .pt(px(16.))
            .pb(px(4.))
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink)
                    .says(cx.text(&format!("todos.view.{title}"))),
            )
            .child(quiet(many.to_string(), cx))
    }
}

#[cfg(test)]
mod tests {
    use super::preview;
    use crate::filter::tests::item;
    use serde_json::json;

    /// As `notesPreview` of the page.
    #[test]
    fn a_message_is_not_said_twice() {
        let said = |notes: &str, chat: bool| {
            let mut one = json!({"notes": notes, "title": "Book the venue"});
            if chat {
                one["source"] = json!({"type": "chat.conversation", "id": "c", "available": true});
            }
            preview(&item(one))
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            said("Forty people,\nnear", false),
            some("Forty people, near")
        );
        assert_eq!(said("  ", false), None);
        let link = "https://work.example/#/chat/c/one/m/two";
        assert_eq!(said(&format!("Book the venue\n\n{link}"), true), None);
        assert_eq!(said(link, true), None);
        assert_eq!(said(link, false), some(link));
        let more = format!("Can you do it by Friday?\n\n{link}");
        assert_eq!(said(&more, true), some("Can you do it by Friday?"));
    }
}
