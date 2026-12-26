//! The projects the person can open, by whose they are and whether they go on.

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, IntoElement, KeyDownEvent, Render,
    ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window, div, prelude::*,
    px, uniform_list,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::projects::{self as api, project_list::Card};
use ows_ui::{
    Calls, Loaded, Named, Paints, When, Words, Workspace,
    beside::ask,
    parts::{
        Pressed, Worded, button, column, empty, failed, glyph, heading, main_head, quiet,
        small_button, waiting_rows,
    },
    pieces::{finder, list_row, star},
};

use crate::{
    bits::{assistant, project_sign},
    sources::ms,
};

pub enum Said {
    Open(String),
    New,
}

pub struct List {
    pub scope: &'static str,
    pub cards: Loaded<Vec<Card>>,
    /// Whether the organization lets the person begin a project.
    pub begins: bool,
    /// Whether the workspace said if they may.
    asked: bool,
    pub find: Entity<InputState>,
    /// The project the arrows are on.
    at: Option<usize>,
    scroll: UniformListScrollHandle,
    turn: usize,
    _heard: [Subscription; 2],
}
impl EventEmitter<Said> for List {}

impl List {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.search");
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.subscribe(&find, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.at = None;
                    cx.notify();
                }
            }),
            cx.follow(
                &["projects.", "authorization.access.changed"],
                |this, cx| {
                    this.read(cx);
                },
            ),
        ];
        let mut list = Self {
            scope: "all",
            cards: Loaded::Waiting,
            begins: false,
            asked: false,
            find,
            at: None,
            scroll: UniformListScrollHandle::new(),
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
            (self.scope, self.cards, self.at) = (scope, Loaded::Waiting, None);
            self.read(cx);
        }
        cx.notify();
    }
    pub fn read(&mut self, cx: &mut Context<Self>) {
        // Asked once, unless the workspace could not be reached then.
        if self.turn > 0 && !self.asked {
            self.ask_rights(cx);
        }
        self.turn += 1;
        let (turn, scope) = (self.turn, self.scope);
        let archived = scope == "archived";
        let input = api::ProjectListInput {
            state: Some(if archived { "archived" } else { "active" }.into()),
            scope: Some(if archived { "all" } else { scope }.into()),
            cards: Some(true),
            limit: Some(200),
            ..Default::default()
        };
        cx.read::<api::ProjectList>(
            &format!("list of projects {scope}"),
            input,
            move |this, answer, cx| {
                if this.turn == turn {
                    this.cards
                        .take(answer.map(|answer| answer.cards.unwrap_or_default()));
                    cx.notify();
                }
            },
        );
    }

    pub fn found(&self, cx: &gpui::App) -> Option<Vec<Card>> {
        let wanted = self.find.read(cx).value().trim().to_lowercase();
        let fits = |card: &&Card| {
            let summary = card.summary.as_deref().unwrap_or_default();
            card.title.to_lowercase().contains(&wanted) || summary.to_lowercase().contains(&wanted)
        };
        let cards = self.cards.ready()?;
        Some(cards.iter().filter(fits).cloned().collect())
    }

    /// The arrows go through what was found, also from the field it was looked for in, and Enter opens it.
    fn press(&mut self, key: &str, cx: &mut Context<Self>) {
        let cards = self.found(cx).unwrap_or_default();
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
            self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn draw_card(&self, card: &Card, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let id = card.id.clone();
        let about = card
            .summary
            .as_deref()
            .unwrap_or_default()
            .replace('\n', " ");
        let at = ms(&card.updated_at).unwrap_or_default();
        list_row(SharedString::from(card.id.clone()), cx)
            .w_full()
            .h(px(68.))
            .px(px(16.))
            .pressed(paint.focus_ring)
            .when(on, |line| line.bg(paint.state_hover))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Open(id.clone()))))
            .child(project_sign(24., cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(ows_ui::cut::cut(card.title.clone())),
                    )
                    .children((!about.is_empty()).then(|| quiet(about, cx).min_w_0().truncate())),
            )
            .child(
                quiet(
                    cx.text_with("projects.updated", &[("date", cx.short(at).into())]),
                    cx,
                )
                .flex_none(),
            )
            .named(format!("project {}", card.title))
            .into_any_element()
    }
}

impl List {
    /// What the projects that are shown are called.
    pub fn title(&self, cx: &gpui::App) -> SharedString {
        match self.scope {
            "archived" => cx.text("projects.archived"),
            scope => cx.text(&format!("projects.filter.{scope}")),
        }
    }
    /// What stands in the place of the projects: that they are read, that they could not be, or that there are none.
    pub fn instead(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let none = match &self.cards {
            Loaded::Waiting => return Some(waiting_rows(8).into_any_element()),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return Some(failed(error, again, cx).into_any_element());
            }
            Loaded::Ready(cards) => cards.is_empty(),
        };
        if self.found(cx).is_some_and(|cards| !cards.is_empty()) {
            return None;
        }
        let archived = self.scope == "archived";
        let words = match (none, archived) {
            (false, _) => "projects.noMatches",
            (true, true) => "projects.noArchive",
            (true, false) => "projects.empty",
        };
        let begins = (none && self.begins && !archived).then(|| {
            button("first-project")
                .icon(glyph("add"))
                .label(cx.text("projects.create"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::New)))
        });
        let empty = empty("folder_special", cx.text(words), None, cx);
        Some(empty.children(begins).into_any_element())
    }
}

/// The first words that say what a project is about, or when it changed last.
pub fn about(card: &Card, cx: &gpui::App) -> SharedString {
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
        let archived = self.scope == "archived";
        let begin = (self.begins && !archived).then(|| {
            small_button("new-project")
                .primary()
                .icon(glyph("add").size(px(18.)))
                .worded(cx.text("projects.create"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::New)))
                .named("begin-project")
        });
        let helped = begin.is_some() && Workspace::of(cx).has("copilot");
        let helped = helped.then(|| {
            small_button("secretary")
                .child(star(16.))
                .worded(cx.text("projects.secretary.start"))
                .on_click(|_, window, cx| {
                    let words = cx.text("projects.secretary.prompt");
                    ask(assistant(words), window, cx);
                })
                .named("plan-with-secretary")
        });
        let body = self.instead(cx).unwrap_or_else(|| {
            let cards = self.found(cx).unwrap_or_default();
            let view = cx.entity();
            uniform_list("projects", cards.len(), move |range, _, cx| {
                view.update(cx, |this, cx| {
                    let on = this.at;
                    range
                        .map(|at| this.draw_card(&cards[at], on == Some(at), cx))
                        .collect()
                })
            })
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element()
        });
        column()
            .size_full()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.press(event.keystroke.key.as_str(), cx);
            }))
            .child(
                main_head(cx)
                    .child(div().flex_1().child(heading(self.title(cx))))
                    .child(
                        div()
                            .relative()
                            .child(finder(&self.find, cx).cleanable(true))
                            .named("find-project"),
                    )
                    .children(helped)
                    .children(begin),
            )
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
