//! The answers to a form, for those who may read them: all together, by question, and each person's for itself with
//! grading. The page's is `modules/forms/client/ResponsesTab.tsx`.

mod answer;
mod charts;
mod each;
mod grading;
mod head;
pub(crate) mod look;
mod summary;
mod value;

use crate::{
    model::{self, AiSummary, Definition, Linked, Released, Response, Sort, Summary},
    one::Held,
    said,
    soft::{Strip, lines},
};
use answer::Names;
use gpui::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, ListAlignment, ListState, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Window, div, list, px,
};
use gpui_component::scroll::ScrollableElement;
use grading::Grading;
use ows_api::{
    Capability,
    organization::{DepartmentList, DepartmentListInput, MemberList, MemberListInput},
};
use ows_ui::{
    CallError, Calls, Loaded, Named, Words,
    parts::{confirm, failed, measured, quiet, waiting_rows},
};
use serde_json::json;
use std::{collections::HashMap, collections::HashSet, mem};

/// The server gives no more answers in one call, and knows no more people by their ids.
const AT_ONCE: usize = 500;
const PEOPLE: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    #[default]
    Summary,
    Question,
    Individual,
}
impl View {
    const ALL: [(Self, &str, &str); 3] = [
        (Self::Summary, "summary", "forms.responses.tabSummary"),
        (Self::Question, "question", "forms.responses.tabQuestion"),
        (
            Self::Individual,
            "individual",
            "forms.responses.tabIndividual",
        ),
    ];
}

/// The cards of the page, one under the other. Only those near the window are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Head,
    Themes,
    Waiting,
    Failed,
    Empty,
    /// The answers to a question together.
    Stats(usize),
    /// Which question, and then what each person answered to it.
    Chooser,
    Answer(usize),
    /// Whose answers, and then each question with its own.
    Walk,
    Asked(usize),
    Save,
}

pub struct Responses {
    held: Entity<Held>,
    /// The version of the form that was read for.
    version: f64,
    view: View,
    summary: Loaded<Summary>,
    responses: Loaded<Vec<Response>>,
    /// Counts the readings: of two that run at once only the later one counts.
    turn: usize,
    /// The question that is looked at.
    question: usize,
    /// Whose answers are looked at, by their id: another answer that comes in moves nobody away from them.
    of: Option<String>,
    names: Names,
    asked: HashSet<String>,
    gradings: HashMap<String, Grading>,
    /// The value of a pie the pointer is on: the question, and which of its values.
    over: Option<(usize, usize)>,
    /// Whether a model can sum up here, what it said, and how many answers there were then.
    sums_up: bool,
    summing: bool,
    themes: Option<(AiSummary, usize)>,
    busy: bool,
    /// What was done last, or why it was not.
    said: Option<(Strip, SharedString)>,
    list: ListState,
    blocks: Vec<Block>,
    wide: Pixels,
    _heard: Vec<Subscription>,
}

impl Responses {
    pub fn new(held: Entity<Held>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let heard = vec![
            cx.observe(&held, |this, held, cx| {
                // Another version may have other questions, and be a quiz or none.
                if mem::replace(&mut this.version, held.read(cx).form.version)
                    != held.read(cx).form.version
                {
                    this.read(cx);
                }
                cx.notify();
            }),
            cx.follow(&["forms.response.", "forms.quiz."], Self::read),
            cx.follow(&["models."], Self::ask_for_sums),
        ];
        let mut this = Self {
            version: held.read(cx).form.version,
            held,
            view: View::default(),
            summary: Loaded::Waiting,
            responses: Loaded::Waiting,
            turn: 0,
            question: 0,
            of: None,
            names: Names::default(),
            asked: HashSet::new(),
            gradings: HashMap::new(),
            over: None,
            sums_up: false,
            summing: false,
            themes: None,
            busy: false,
            said: None,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            blocks: vec![],
            wide: px(0.),
            _heard: heard,
        };
        this.read(cx);
        this.ask_for_sums(cx);
        this
    }

    fn form<'a>(&self, cx: &'a App) -> &'a Definition {
        &self.held.read(cx).form
    }
    fn accent(&self, cx: &App) -> Hsla {
        said::accent(&self.form(cx).theme)
    }
    fn small(&self) -> bool {
        self.wide > px(0.) && self.wide < px(look::SMALL)
    }
    fn answers(&self) -> &[Response] {
        self.responses.ready().map_or(&[], Vec::as_slice)
    }
    /// Which of the answers is looked at.
    fn at(&self) -> usize {
        let of = self.of.as_deref();
        let at = self
            .answers()
            .iter()
            .position(|one| Some(one.id.as_str()) == of);
        at.unwrap_or(0)
    }
    fn current(&self) -> Option<&Response> {
        self.answers().get(self.at())
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let (id, turn) = (self.form(cx).id.clone(), self.turn);
        let input = json!({ "formId": id });
        cx.read::<model::Summarize>(&id, input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            if let Ok(summary) = &answer {
                let count = summary.total_responses as usize;
                if this.themes.as_ref().is_some_and(|(_, of)| *of != count) {
                    this.themes = None;
                }
                this.held.update(cx, |held, cx| {
                    if held.count.replace(count) != Some(count) {
                        cx.notify();
                    }
                });
            }
            this.summary.take(answer);
            this.changed(cx);
        });
        let input = json!({ "formId": id, "limit": AT_ONCE });
        cx.read::<model::List>(&id, input, move |this, answer, cx| {
            if this.turn == turn {
                this.take(vec![], answer, turn, cx);
            }
        });
    }
    /// Takes some of the answers, and asks for the rest behind them.
    fn take(
        &mut self,
        mut before: Vec<Response>,
        answer: ows_ui::Answer<model::Responses>,
        turn: usize,
        cx: &mut Context<Self>,
    ) {
        let answer = answer.map(|some| {
            let ends = some.responses.is_empty();
            before.extend(some.responses);
            (before, some.total as usize, ends)
        });
        match answer {
            Ok((all, total, ends)) if all.len() < total && !ends => {
                let input = json!({
                    "formId": self.form(cx).id, "limit": AT_ONCE, "offset": all.len(),
                });
                cx.call::<model::List>(input, move |this, answer, cx| {
                    if this.turn == turn {
                        this.take(all, answer, turn, cx);
                    }
                });
            }
            answer => {
                // Who was looked at may be gone: whoever has their place is looked at then.
                let at = self.at();
                self.responses.take(answer.map(|(all, _, _)| all));
                if self
                    .current()
                    .is_none_or(|one| Some(&one.id) != self.of.as_ref())
                {
                    let last = self.answers().len().saturating_sub(1);
                    self.of = self.answers().get(at.min(last)).map(|one| one.id.clone());
                }
                self.ask_for_names(cx);
                self.changed(cx);
            }
        }
    }
    /// Asks who the people and what the departments are that answers name.
    fn ask_for_names(&mut self, cx: &mut Context<Self>) {
        let form = self.form(cx);
        let people = value::chosen(form, &Sort::Person, self.answers());
        let departments = value::chosen(form, &Sort::Department, self.answers());
        let people: Vec<_> = people
            .into_iter()
            .filter(|id| self.asked.insert(id.clone()))
            .collect();
        for some in people.chunks(PEOPLE) {
            let input = MemberListInput {
                ids: Some(some.to_vec()),
                ..Default::default()
            };
            cx.call::<MemberList>(input, |this, answer, cx| {
                if let Ok(members) = answer {
                    let members = members.into_iter();
                    let named = members.map(|one| (one.user_id, one.name.into()));
                    this.names.people.extend(named);
                    this.changed(cx);
                }
            });
        }
        if departments
            .into_iter()
            .filter(|id| self.asked.insert(id.clone()))
            .count()
            > 0
        {
            let input = DepartmentListInput {
                include_archived: Some(true),
                ..Default::default()
            };
            cx.call::<DepartmentList>(input, |this, answer, cx| {
                if let Ok(answer) = answer {
                    let all = answer.departments.into_iter();
                    let named = all.map(|one| (one.id, one.name.into()));
                    this.names.departments.extend(named);
                    this.changed(cx);
                }
            });
        }
    }
    fn ask_for_sums(&mut self, cx: &mut Context<Self>) {
        cx.usable(model::SummarizeInWords::ID, |this, usable, cx| {
            this.sums_up = usable;
            cx.notify();
        });
    }

    /// The cards may be higher or lower than they were.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.list.remeasure();
        cx.notify();
    }

    fn look(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.changed(cx);
    }
    fn ask(&mut self, question: usize, cx: &mut Context<Self>) {
        self.question = question;
        self.changed(cx);
    }
    fn walk(&mut self, to: usize, cx: &mut Context<Self>) {
        self.of = self.answers().get(to).map(|one| one.id.clone());
        self.changed(cx);
    }

    /// Whether answers are taken now. The switch says at once what the server said last.
    fn accept(&mut self, accepting: bool, cx: &mut Context<Self>) {
        let form = self.form(cx);
        let input = json!({
            "id": form.id,
            "expectedVersion": form.version,
            "publishing": { "acceptingResponses": accepting },
        });
        (self.busy, self.said) = (true, None);
        cx.call::<model::Update>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(form) => {
                    let id = match form.publishing.accepting_responses {
                        true => "forms.responses.acceptingOn",
                        false => "forms.responses.acceptingOff",
                    };
                    this.take_form(form, cx);
                    this.say(cx.text(id), cx);
                }
                Err(error) => this.refuse(&error, cx),
            }
            cx.notify();
        });
    }
    /// Says in the head what was done, or why it was not, until something else is asked for.
    fn say(&mut self, words: SharedString, cx: &mut Context<Self>) {
        self.said = Some((Strip::Good, words));
        self.changed(cx);
    }
    fn refuse(&mut self, error: &CallError, cx: &mut Context<Self>) {
        self.said = Some((Strip::Bad, cx.problem(error)));
        self.changed(cx);
    }
    /// Keeps the form as the server has it now, for all of its pages.
    fn take_form(&mut self, form: Definition, cx: &mut Context<Self>) {
        self.held.update(cx, |held, cx| {
            held.form = form;
            cx.notify();
        });
    }
    fn link_sheet(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "id": self.form(cx).id });
        (self.busy, self.said) = (true, None);
        cx.call::<model::LinkSheet>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(Linked {
                    form, synced_count, ..
                }) => {
                    this.take_form(form, cx);
                    let count = value::plain(synced_count);
                    let said =
                        cx.text_with("forms.responses.sheetLinked", &[("count", count.into())]);
                    this.say(said, cx);
                }
                Err(error) => this.refuse(&error, cx),
            }
            cx.notify();
        });
    }
    fn sum_up(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "formId": self.form(cx).id });
        (self.summing, self.busy, self.themes) = (true, true, None);
        self.said = None;
        cx.call::<model::SummarizeInWords>(input, |this, answer, cx| {
            (this.summing, this.busy) = (false, false);
            match answer {
                Ok(said) => {
                    let of = this.summary.ready().map_or(0., |all| all.total_responses);
                    this.themes = Some((said, of as usize));
                }
                Err(error) => this.refuse(&error, cx),
            }
            this.changed(cx);
        });
    }
    fn release_all(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "formId": self.form(cx).id });
        (self.busy, self.said) = (true, None);
        cx.call::<model::Release>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(Released { released_count, .. }) => {
                    let count = value::plain(released_count);
                    let said = cx.text_with("forms.quiz.releasedCount", &[("count", count.into())]);
                    this.say(said, cx);
                    this.read(cx);
                }
                Err(error) => this.refuse(&error, cx),
            }
            cx.notify();
        });
    }
    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(response) = self.current() else {
            return;
        };
        let (this, id) = (cx.entity(), response.id.clone());
        let who = self.who(response, cx);
        confirm(
            cx.text_with("forms.responses.deleteTitle", &[("name", who.into())]),
            cx.text("forms.responses.deleteLead"),
            cx.text("forms.action.delete"),
            true,
            move |_, cx| {
                let input = json!({ "id": id });
                this.update(cx, |this, cx| {
                    (this.busy, this.said) = (true, None);
                    cx.call::<model::Remove>(input, |this, answer, cx| {
                        this.busy = false;
                        match answer {
                            Ok(_) => {
                                this.say(cx.text("forms.responses.deleted"), cx);
                                this.read(cx);
                            }
                            Err(error) => this.refuse(&error, cx),
                        }
                        cx.notify();
                    });
                });
            },
            window,
            cx,
        );
    }

    /// Who answered, or that nobody is told.
    fn who(&self, response: &Response, cx: &App) -> SharedString {
        value::respondent(response).map_or_else(
            || cx.text("forms.responses.anonymousRespondent"),
            SharedString::from,
        )
    }

    /// What stands on the page now.
    fn laid(&self, cx: &App) -> Vec<Block> {
        let mut blocks = vec![Block::Head];
        if self.themes.is_some() && !self.summing {
            blocks.push(Block::Themes);
        }
        let form = self.form(cx);
        let failed = match self.view {
            View::Summary => matches!(self.summary, Loaded::Failed(_)),
            _ => matches!(self.responses, Loaded::Failed(_)),
        };
        if failed {
            blocks.push(Block::Failed);
            return blocks;
        }
        let questions = form.questions.len();
        match self.view {
            View::Summary => match &self.summary {
                Loaded::Ready(all) if all.total_responses == 0. => blocks.push(Block::Empty),
                Loaded::Ready(all) => blocks.extend((0..all.questions.len()).map(Block::Stats)),
                _ => blocks.push(Block::Waiting),
            },
            _ if self.responses.ready().is_none() => blocks.push(Block::Waiting),
            _ if self.answers().is_empty() || questions == 0 => blocks.push(Block::Empty),
            View::Question => {
                blocks.push(Block::Chooser);
                blocks.extend((0..self.answers().len()).map(Block::Answer));
            }
            View::Individual => {
                blocks.push(Block::Walk);
                blocks.extend((0..questions).map(Block::Asked));
                if self.grades(cx) {
                    blocks.push(Block::Save);
                }
            }
        }
        blocks
    }
    /// Lays the page out anew where other cards stand on it, and leaves those that stay where they are.
    fn lay(&mut self, cx: &App) {
        let now = self.laid(cx);
        if now == self.blocks {
            return;
        }
        let same = |one: &mut dyn Iterator<Item = (&Block, &Block)>| {
            one.take_while(|(before, now)| before == now).count()
        };
        let begins = same(&mut self.blocks.iter().zip(&now));
        let most = self.blocks.len().min(now.len()) - begins;
        let ends = same(&mut self.blocks.iter().rev().zip(now.iter().rev())).min(most);
        self.list
            .splice(begins..self.blocks.len() - ends, now.len() - ends - begins);
        self.blocks = now;
    }

    fn draw(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.blocks.get(at).copied() else {
            return div().into_any_element();
        };
        let retry = cx.listener(|this, _, _, cx| {
            (this.summary, this.responses) = (Loaded::Waiting, Loaded::Waiting);
            this.read(cx);
            this.changed(cx);
        });
        let card = |height: f32, content: gpui::Div| {
            look::card(self.small(), cx).h(px(height)).child(content)
        };
        let drawn = match block {
            Block::Head => self.draw_head(cx),
            Block::Themes => self.draw_themes(cx),
            Block::Waiting => look::card(self.small(), cx)
                .child(waiting_rows(5))
                .into_any_element(),
            Block::Failed => {
                let error = match self.view {
                    View::Summary => self.summary.failure(),
                    _ => self.responses.failure(),
                };
                match error {
                    Some(error) => card(300., failed(error, retry, cx)).into_any_element(),
                    None => div().into_any_element(),
                }
            }
            Block::Empty => {
                let words = quiet(cx.text("forms.responses.empty"), cx);
                look::card(self.small(), cx)
                    .child(words.text_size(px(14.)))
                    .named("no-answers")
                    .into_any_element()
            }
            Block::Stats(question) => self.draw_stats(question, cx),
            Block::Chooser => self.draw_chooser(cx),
            Block::Answer(response) => self.draw_answer(response, cx),
            Block::Walk => self.draw_walk(cx),
            Block::Asked(question) => self.draw_asked(question, window, cx),
            Block::Save => self.draw_save(cx),
        };
        look::laid(drawn, at == 0, at + 1 == self.blocks.len())
    }
}

/// Why something could not be read.
trait Failure {
    fn failure(&self) -> Option<&ows_ui::CallError>;
}
impl<T> Failure for Loaded<T> {
    fn failure(&self) -> Option<&ows_ui::CallError> {
        match self {
            Self::Failed(error) => Some(error),
            _ => None,
        }
    }
}

impl Render for Responses {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.lay(cx);
        self.prepare_grading(window, cx);
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        let theme = &self.form(cx).theme;
        let page = div()
            .relative()
            .size_full()
            .bg(said::ground(theme, cx))
            .line_height(lines(cx))
            .text_color(ows_ui::Paints::paint(&**cx).on_surface);
        said::dressed(page, theme)
            .child(measured(wide, cx))
            .child(
                div()
                    .size_full()
                    .child(list(self.list.clone(), cx.processor(Self::draw)).size_full())
                    .vertical_scrollbar(&self.list),
            )
            .named("answers")
    }
}
