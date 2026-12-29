//! The projects the person can open, by whose they are and whether they go on. The workspace searches them and answers
//! a hundred at a time, as for the page's `ProjectList`.

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, IntoElement, KeyDownEvent, ListAlignment,
    ListState, Render, Role, SharedString, Stateful, Subscription, Task, Window, div, list,
    prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::projects::{
    self as api, ProjectListOutput,
    project_list::{Card, NextCursor, SuggestionCursor},
};
use ows_client::{Api, CallError, api::Answer};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    beside::ask,
    parts::{
        Pressed, Worded, bare, column, empty, failed, glyph, heading, main_head, measured, quiet,
        row, small_button, waiting_rows,
    },
    pieces::{finder, star},
};

use crate::{
    bits::{assistant, project_sign},
    sources::ms,
};

/// So many are read at once.
const PAGE: usize = 100;
/// Whoever types is waited for this long before the workspace is asked.
const TYPING: Duration = Duration::from_millis(180);
/// Below this the day of a project stands under its name.
const NARROW: f32 = 720.;

pub enum Said {
    Open(String),
    New,
}

pub struct List {
    /// Whose projects are shown.
    pub scope: &'static str,
    /// Those that were put away, and not those that go on.
    archived: bool,
    cards: Loaded<Vec<Card>>,
    /// Where the next of them begin.
    next: Option<NextCursor>,
    /// The next ones are on their way, or why they did not come.
    more: bool,
    stuck: Option<CallError>,
    /// Whether the organization lets the person begin a project.
    pub begins: bool,
    /// Whether the workspace said if they may.
    asked: bool,
    pub find: Entity<InputState>,
    /// What was asked for last.
    query: String,
    /// The project the arrows are on.
    at: Option<usize>,
    lines: ListState,
    narrow: bool,
    pause: Option<Task<()>>,
    turn: usize,
    _heard: [Subscription; 2],
}
impl EventEmitter<Said> for List {}

impl List {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.subscribe(&find, |this: &mut Self, find, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let typed = find.read(cx).value();
                    let typed = typed.trim().chars().take(240).collect::<String>();
                    if std::mem::replace(&mut this.query, typed.clone()) != typed {
                        this.anew(cx);
                    }
                }
            }),
            cx.follow(
                &["projects.", "authorization.access.changed"],
                |this, cx| this.read(cx),
            ),
        ];
        let mut list = Self {
            scope: "all",
            archived: false,
            cards: Loaded::Waiting,
            next: None,
            more: false,
            stuck: None,
            begins: false,
            asked: false,
            find,
            query: String::new(),
            at: None,
            lines: ListState::new(0, ListAlignment::Top, px(400.)),
            narrow: false,
            pause: None,
            turn: 0,
            _heard: heard,
        };
        list.read(cx);
        list.ask_rights(cx);
        list
    }
    fn ask_rights(&mut self, cx: &mut Context<Self>) {
        let input = api::IdentityMeInput {
            binding_targets: Some(vec![]),
        };
        cx.read::<api::IdentityMe>(
            "whether a project may be begun",
            input,
            |this, answer, cx| {
                if let Ok(me) = answer {
                    (this.begins, this.asked) = (me.can_initiate_goal, true);
                    cx.notify();
                }
            },
        );
    }

    pub fn show(&mut self, scope: &'static str, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.anew(cx);
        }
    }
    fn put_away(&mut self, archived: bool, cx: &mut Context<Self>) {
        if self.archived != archived {
            self.archived = archived;
            self.anew(cx);
        }
    }
    /// Other projects are asked for: those that were shown go at once.
    fn anew(&mut self, cx: &mut Context<Self>) {
        (self.cards, self.next, self.at) = (Loaded::Waiting, None, None);
        // An answer that is still on its way is about something else.
        self.turn += 1;
        cx.notify();
        if self.query.is_empty() {
            self.pause = None;
            return self.read(cx);
        }
        self.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING).await;
            let _ = this.update(cx, |this, cx| this.read(cx));
        }));
    }
    fn input(&self) -> api::ProjectListInput {
        api::ProjectListInput {
            state: Some(if self.archived { "archived" } else { "active" }.into()),
            scope: Some(self.scope.into()),
            query: Some(self.query.clone()),
            cards: Some(true),
            limit: Some(PAGE as i64),
            ..Default::default()
        }
    }
    /// Reads as many as are shown, so that a change elsewhere leaves the person where they are in the list.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        // Asked once, unless the workspace could not be reached then.
        if self.turn > 0 && !self.asked {
            self.ask_rights(cx);
        }
        self.turn += 1;
        (self.more, self.stuck) = (false, None);
        let (turn, input) = (self.turn, self.input());
        let shown = self.cards.ready().map_or(0, Vec::len);
        if shown > PAGE {
            return cx.work(
                move |api| pages(&api, input, shown),
                move |this, answer, cx| this.take(turn, answer, cx),
            );
        }
        if !self.query.is_empty() {
            return cx.call::<api::ProjectList>(input, move |this, answer, cx| {
                this.take(turn, answer, cx);
            });
        }
        let state = if self.archived { "archived" } else { "active" };
        let name = format!("list of projects {} {state}", self.scope);
        cx.read::<api::ProjectList>(&name, input, move |this, answer, cx| {
            this.take(turn, answer, cx);
        });
    }
    fn take(&mut self, turn: usize, answer: Answer<ProjectListOutput>, cx: &mut Context<Self>) {
        if self.turn != turn {
            return;
        }
        let next = answer
            .as_ref()
            .ok()
            .map(|answer| answer.next_cursor.clone());
        self.cards
            .take(answer.map(|answer| answer.cards.unwrap_or_default()));
        if let Some(next) = next {
            self.next = next;
        }
        self.lay();
        cx.notify();
    }
    /// The list measures what is there now, with the line after the last one.
    fn lay(&self) {
        let lines = self.cards.ready().map_or(0, Vec::len) + usize::from(self.next.is_some());
        match self.lines.item_count() {
            // An empty list that stood at its beginning would keep its place at the end of what came.
            0 => self.lines.reset(lines),
            before => self.lines.splice(0..before, lines),
        }
    }
    pub fn read_on(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.next.clone().filter(|_| !self.more) else {
            return;
        };
        (self.more, self.stuck) = (true, None);
        cx.notify();
        let turn = self.turn;
        let input = after(self.input(), next);
        cx.call::<api::ProjectList>(input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            this.more = false;
            match answer {
                Ok(answer) => {
                    if let Some(cards) = this.cards.ready_mut() {
                        join(cards, answer.cards.unwrap_or_default());
                    }
                    this.next = answer.next_cursor;
                    this.lay();
                }
                Err(error) => this.stuck = Some(error),
            }
            cx.notify();
        });
    }

    pub fn found(&self) -> Option<&[Card]> {
        self.cards.ready().map(Vec::as_slice)
    }
    /// Whether there are more than those that were read.
    pub fn goes_on(&self) -> bool {
        self.next.is_some()
    }

    /// The arrows go through what was found, also from the field it was looked for in, and Enter opens it.
    fn press(&mut self, key: &str, cx: &mut Context<Self>) {
        let cards = self.found().unwrap_or_default();
        let last = cards.len().checked_sub(1);
        match (key, last) {
            ("down", Some(last)) => self.at = Some(self.at.map_or(0, |at| (at + 1).min(last))),
            ("up", Some(last)) => {
                self.at = Some(self.at.map_or(last, |at| at.min(last).saturating_sub(1)));
            }
            ("enter", _) => {
                if let Some(card) = self.at.and_then(|at| cards.get(at)) {
                    cx.emit(Said::Open(card.id.clone()));
                }
            }
            _ => return,
        }
        if let Some(at) = self.at {
            self.lines.scroll_to_reveal_item(at);
        }
        cx.notify();
    }

    fn draw_line(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(card) = self.cards.ready().and_then(|cards| cards.get(at)) else {
            return div()
                .px(px(16.))
                .py(px(6.))
                .child(self.draw_more(cx))
                .into_any_element();
        };
        let (paint, narrow) = (cx.paint(), self.narrow);
        let id = card.id.clone();
        let about = card.summary.as_deref().unwrap_or_default();
        let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
        let day = quiet(changed(card, cx), cx)
            .text_size(px(13.))
            .line_height(px(20.))
            .flex_none();
        let title = div()
            .truncate()
            .text_size(px(16.))
            .line_height(px(20.))
            .font_weight(MEDIUM)
            .child(ows_ui::cut::cut(card.title.clone()));
        let about = (!about.is_empty()).then(|| {
            div()
                .truncate()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant)
                .child(ows_ui::cut::cut(about))
        });
        row()
            .id(SharedString::from(card.id.clone()))
            .role(Role::Button)
            .aria_label(card.title.clone())
            .relative()
            .w_full()
            .px(px(16.))
            .py(px(18.))
            .gap(px(if narrow { 10. } else { 16. }))
            .border_t_1()
            .border_color(paint.outline_variant)
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.surface_tonal))
            .when(self.at == Some(at), |line| line.bg(paint.surface_tonal))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Open(id.clone()))))
            // Beside the name alone, where the day stands under it.
            .when(narrow, gpui::Styled::items_start)
            .child(project_sign(24., cx).flex_none())
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(title)
                    .children(about)
                    .when(narrow, |words| words.child(day.pt(px(6.)))),
            )
            .when(!narrow, |line| {
                line.child(
                    quiet(changed(card, cx), cx)
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .flex_none(),
                )
            })
            .named(format!("project {}", card.title))
            .into_any_element()
    }
    /// What leads to the next ones, with why they did not come.
    pub fn draw_more(&self, cx: &mut Context<Self>) -> AnyElement {
        let stuck = self.stuck.as_ref().map(|error| {
            quiet(cx.problem(error), cx)
                .text_size(px(13.))
                .text_color(cx.paint().error)
        });
        row()
            .flex_wrap()
            .gap(px(6.))
            .children(stuck)
            .child(
                bare(small_button("more-projects"), cx)
                    .worded(cx.text("projects.work.more"))
                    .when(self.more, |button| button.opacity(0.55))
                    .on_click(cx.listener(|this, _, _, cx| this.read_on(cx)))
                    .named("more-projects"),
            )
            .into_any_element()
    }
}

pub fn after(input: api::ProjectListInput, next: NextCursor) -> api::ProjectListInput {
    api::ProjectListInput {
        suggestion_cursor: Some(SuggestionCursor {
            updated_at: next.updated_at,
            id: next.id,
        }),
        ..input
    }
}
/// Adds what came next. One that changed in between is named again, and stands where it was with what it says now.
fn join(cards: &mut Vec<Card>, more: Vec<Card>) {
    for card in more {
        match cards.iter_mut().find(|known| known.id == card.id) {
            Some(known) => *known = card,
            None => cards.push(card),
        }
    }
}
/// Page after page, until as many are there as before.
pub fn pages(api: &Api, input: api::ProjectListInput, wanted: usize) -> Answer<ProjectListOutput> {
    let mut all = api.call::<api::ProjectList>(&input)?;
    let mut cards = all.cards.take().unwrap_or_default();
    while cards.len() < wanted
        && let Some(next) = all.next_cursor.take()
    {
        all = api.call::<api::ProjectList>(&after(input.clone(), next))?;
        join(&mut cards, all.cards.take().unwrap_or_default());
    }
    all.cards = Some(cards);
    Ok(all)
}

impl List {
    /// What the projects that are shown are called.
    pub fn title(&self, cx: &App) -> SharedString {
        cx.text(&format!("projects.filter.{}", self.scope))
    }
    /// Those that go on, and those that are over.
    pub fn draw_states(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let states = [
            (false, "active", "projects.active"),
            (true, "archived", "projects.archived"),
        ];
        let states = states.map(|(archived, id, label)| {
            let label = cx.text(label);
            state_button(id, label, self.archived == archived, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.put_away(archived, cx)))
                .named(format!("state {id}"))
                .into_any_element()
        });
        states.into()
    }
    /// What stands in the place of the projects: that they are read, that they could not be, or that there are none.
    pub fn instead(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.cards {
            Loaded::Waiting => return Some(waiting_rows(8).into_any_element()),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.anew(cx));
                return Some(failed(error, again, cx).into_any_element());
            }
            Loaded::Ready(cards) if !cards.is_empty() => return None,
            Loaded::Ready(_) => {}
        }
        let words = if !self.query.is_empty() {
            "projects.noMatches"
        } else if self.archived {
            "projects.noArchive"
        } else {
            "projects.empty"
        };
        let empty = empty("folder_special", cx.text(words), None, cx);
        Some(empty.named("no-projects").into_any_element())
    }
}

/// One of the states a list is looked at in: words in the palette's color, on a ground while they hold.
fn state_button(id: &'static str, label: SharedString, on: bool, cx: &App) -> Stateful<gpui::Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_toggled(on.into())
        .relative()
        .flex_none()
        .h(px(28.))
        .px(px(12.))
        .rounded_full()
        .text_size(px(13.))
        .font_weight(MEDIUM)
        .text_color(paint.primary)
        .pressed(paint.focus_ring)
        .hover(|button| button.bg(paint.surface_tonal))
        .when(on, |button| button.bg(paint.surface_tonal))
        .says(label)
}

/// When it changed last, to the second.
fn changed(card: &Card, cx: &App) -> SharedString {
    let at = ms(&card.updated_at).unwrap_or_default();
    let date = cx.clock().exact(at);
    cx.text_with("projects.updated", &[("date", date.into())])
}

/// The first words that say what a project is about, or when it changed last.
pub fn about(card: &Card, cx: &App) -> SharedString {
    let about = card.summary.as_deref().unwrap_or_default();
    let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
    if !about.is_empty() {
        return about.into();
    }
    let at = ms(&card.updated_at).unwrap_or_default();
    cx.text_with("projects.updated", &[("date", cx.short(at).into())])
}

impl Render for List {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let begin = self.begins.then(|| {
            small_button("new-project")
                .primary()
                .icon(glyph("add").size(px(18.)))
                .worded(cx.text("projects.create"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::New)))
                .named("begin-project")
        });
        let helped = (self.begins && Workspace::of(cx).has("copilot")).then(|| {
            bare(small_button("secretary"), cx)
                .child(star(16.))
                .worded(cx.text("projects.secretary.start"))
                .on_click(|_, window, cx| {
                    let words = cx.text("projects.secretary.prompt");
                    ask(assistant(words), window, cx);
                })
                .named("plan-with-secretary")
        });
        let body = self.instead(cx).unwrap_or_else(|| {
            let lines = list(
                self.lines.clone(),
                cx.processor(|this, at, _, cx| this.draw_line(at, cx)),
            );
            div()
                .size_full()
                .child(lines.size_full())
                .vertical_scrollbar(&self.lines)
                .into_any_element()
        });
        let bar = row()
            .flex_none()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .px(px(16.))
            .py(px(10.))
            .child(row().gap(px(6.)).children(self.draw_states(cx)))
            .child(
                div()
                    .relative()
                    .when(self.narrow, gpui::Styled::w_full)
                    .child(
                        finder(&self.find, cx)
                            .cleanable(true)
                            .when(self.narrow, gpui::Styled::w_full),
                    )
                    .named("find-project"),
            );
        let room = measured(
            |this: &mut Self, room, cx| {
                let narrow = room.width < px(NARROW);
                if std::mem::replace(&mut this.narrow, narrow) != narrow {
                    this.lay();
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .size_full()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.press(event.keystroke.key.as_str(), cx);
            }))
            .child(room)
            .child(
                main_head(cx)
                    .child(div().flex_1().min_w_0().child(heading(self.title(cx))))
                    .children(helped)
                    .children(begin),
            )
            .child(bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .named("projects-list"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_next_stands_once() {
        let card = |id: &str, title: &str| Card {
            id: id.into(),
            title: title.into(),
            ..Card::default()
        };
        let mut cards = vec![card("a", "Quay"), card("b", "Signs")];
        join(&mut cards, vec![card("b", "New signs"), card("c", "Boats")]);
        let said = cards.iter().map(|card| card.title.as_str());
        assert_eq!(said.collect::<Vec<_>>(), ["Quay", "New signs", "Boats"]);
    }
}
