//! A form as it is filled in, by somebody of the workspace or with the link that anyone may use:
//! `modules/forms/client/FormRunner.tsx`, `PublicForm.tsx` and `RespondPage` in `FormsApp.tsx` of the page. The
//! answers are the truth, and the controls write into them.

mod control;
mod draw;
mod kinds;
mod send;

use crate::{
    engine::{self, Issue, Step},
    model::{
        self, Answers, Asked, Challenge, Definition, Identity, Question, Quiz, Response, Section,
        Sort, Submitted,
    },
};
use control::Control;
use futures_channel::oneshot;
use gpui::{
    App, Context, FocusHandle, Global, Pixels, ScrollHandle, SharedString, Subscription, Task,
    Window,
};
use ows_api::Capability;
use ows_client::Api;
use ows_ui::{
    Answer, CallError, Calls, Loaded, Route, Words, Workspace, apart, parts::confirm, route::encode,
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// The two fields that are no questions of the form: the address of who answers, and what tells a person from a
/// program. The server's ids have no space in front.
const EMAIL: &str = " email";
const CHALLENGE: &str = " challenge";

/// What was typed and not sent, by the place it was typed in. A place that is out of sight goes after a while, and one
/// that gets a window of its own is made anew there: both have it again.
#[derive(Default)]
struct Kept(HashMap<Vec<String>, Draft>);
impl Global for Kept {}
struct Draft {
    answers: Answers,
    begun: Answers,
    /// The answers it changes, and none where it is about others.
    response: Option<String>,
    stack: Vec<usize>,
}

/// What is read of a form.
struct Came {
    form: Asked,
    /// Its id, for those who may build it or read its answers.
    builds: Option<String>,
    /// The person's own answers, where they may still change them.
    own: Option<Response>,
}

pub struct Fill {
    route: Route,
    /// Of the link that anyone may use.
    token: Option<String>,
    form: Loaded<Rc<Asked>>,
    builds: Option<String>,
    /// It is read anew when it is seen next, because its owner changed it.
    stale: bool,
    departments: Vec<(String, SharedString)>,

    answers: Answers,
    /// What was answered already when the form was opened, or when it was sent.
    begun: Answers,
    /// The answers are kept beside the place, and nothing was typed since.
    kept: bool,
    controls: HashMap<String, Control>,
    /// The questions whose own words are chosen, and no choice of the form.
    others: HashSet<String>,
    /// The names of the files that are on their way, by their questions.
    going: HashMap<String, Vec<SharedString>>,
    /// Makes an order of what is shuffled, for this person and this time.
    seed: u32,

    /// The sections that were gone through, the open one last.
    stack: Vec<usize>,
    issues: Vec<Issue>,
    /// What is wrong and belongs to no question.
    problem: Option<SharedString>,
    /// The question to go to once it is drawn.
    wanted: Option<String>,

    challenge: Option<Challenge>,
    /// The id of the person's answers, once there are some.
    response: Option<String>,
    sending: bool,
    sent: Option<Submitted>,

    wide: Pixels,
    scroll: ScrollHandle,
    focuses: RefCell<HashMap<String, FocusHandle>>,
    /// The card the keyboard was in when it was drawn last.
    stood: Option<usize>,
    heard: Vec<Subscription>,
    _follows: Option<Subscription>,
}

/// A form as those have it who fill it in, from what its owner has: the page's own way of showing it to them.
fn as_asked(form: Definition) -> Asked {
    let quiz = form.quiz_config;
    let publishing = form.publishing;
    let points = quiz.enabled && quiz.show_point_values;
    let questions = form.questions.into_iter().map(|mut question| {
        question.quiz = question.quiz.filter(|_| points).map(|quiz| Quiz {
            points: quiz.points,
            show_point_values: Some(true),
            ..Quiz::default()
        });
        question
    });
    Asked {
        id: form.id,
        title: form.title,
        description: form.description,
        status: form.status,
        accepting_responses: publishing.accepting_responses,
        theme: form.theme,
        sections: form.sections,
        questions: questions.collect(),
        quiz_enabled: quiz.enabled,
        show_point_values: points,
        collect_identity: publishing.collect_identity,
        anonymous_internal: publishing.anonymous_internal,
        limit_one_response: publishing.limit_one_response,
        allow_edit_after_submit: publishing.allow_edit_after_submit,
        shuffle_questions: publishing.shuffle_questions == Some(true),
        closing_at: publishing.closing_at.flatten(),
        max_responses: publishing.max_responses.flatten(),
        prefillable_question_ids: publishing.prefillable_question_ids,
        post_submit: form.post_submit,
        ..Asked::default()
    }
}

fn read(api: &Api, token: Option<&str>, id: &str) -> Answer<Came> {
    if let Some(token) = token {
        let path = format!("/workspace-api/forms/public/{}", encode(token));
        let form = api.get(&path)?;
        return Ok(Came {
            form,
            builds: None,
            own: None,
        });
    }
    let read = api.call::<model::Get>(&json!({ "id": id }))?;
    let builds = (read.can_edit || read.can_read_responses).then(|| id.to_owned());
    let form = match (read.respondent_form, read.form) {
        (Some(form), _) => form,
        (None, Some(form)) => as_asked(form),
        (None, None) => return Err(CallError::Unreadable(model::Get::ID.into())),
    };
    let own = form.allow_edit_after_submit.then(|| {
        let mine = api.call::<model::Mine>(&json!({ "formId": id })).ok()?;
        let own = mine.responses.into_iter().next();
        own.filter(|own| !own.record_locked)
    });
    Ok(Came {
        form,
        builds,
        own: own.flatten(),
    })
}

impl Fill {
    /// `forms/<id>/respond` with what is filled in already in its query, or `public-forms/<token>`.
    pub fn at(route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let public = route.part(0) == Some("public-forms");
        let token = route.part(1).filter(|_| public).map(str::to_owned);
        let follows = (!public).then(|| {
            cx.follow(&["forms.form."], |this, cx| {
                this.stale = this.sent.is_none();
                cx.notify();
            })
        });
        let mut this = Self {
            route,
            token,
            form: Loaded::Waiting,
            builds: None,
            stale: false,
            departments: vec![],
            answers: Answers::new(),
            begun: Answers::new(),
            kept: false,
            controls: HashMap::new(),
            others: HashSet::new(),
            going: HashMap::new(),
            seed: seed(),
            stack: vec![0],
            issues: vec![],
            problem: None,
            wanted: None,
            challenge: None,
            response: None,
            sending: false,
            sent: None,
            wide: Pixels::ZERO,
            scroll: ScrollHandle::new(),
            focuses: RefCell::default(),
            stood: None,
            heard: vec![],
            _follows: follows,
        };
        this.read(window, cx);
        this
    }

    fn read(&mut self, window: &Window, cx: &mut Context<Self>) {
        let token = self.token.clone();
        let id = self.route.part(1).unwrap_or_default().to_owned();
        cx.work_in(
            window,
            move |api| read(&api, token.as_deref(), &id),
            |this, answer, window, cx| match answer {
                Ok(came) => this.take(came, window, cx),
                Err(error) => this.form.take(Err(error)),
            },
        );
    }
    fn take(&mut self, came: Came, window: &mut Window, cx: &mut Context<Self>) {
        self.builds = came.builds;
        if let Some(known) = self.form.ready().cloned() {
            // It was read again. Whoever began to answer goes on with the questions they see.
            let form = came.form;
            let same = known.sections == form.sections && known.questions == form.questions;
            if self.sent.is_some() || *known == form || (self.is_dirty() && !same) {
                return;
            }
            let places = form.sections.len().max(1);
            self.stack.retain(|at| *at < places);
            self.form = Loaded::Ready(Rc::new(form));
            return self.make_controls(!same, window, cx);
        }
        let form = came.form;
        self.begun = match &came.own {
            Some(own) => {
                let mut answers = own.answers.clone();
                if let Some(email) = &own.respondent_input_email {
                    answers.insert(EMAIL.into(), email.clone().into());
                }
                answers
            }
            None => engine::filled_in(
                &form.questions,
                form.prefillable_question_ids.as_deref(),
                &self.route.query,
            ),
        };
        self.response = came.own.map(|own| own.id);
        self.challenge = form.challenge.clone();
        self.answers = self.begun.clone();
        let kept = cx.default_global::<Kept>().0.remove(&self.route.path);
        if let Some(kept) = kept {
            self.answers = kept.answers;
            self.begun = kept.begun;
            self.response = kept.response;
            let places = form.sections.len().max(1);
            self.stack = kept.stack;
            self.stack.retain(|at| *at < places);
        }
        let asks = form
            .questions
            .iter()
            .any(|one| one.sort == Sort::Department);
        self.form = Loaded::Ready(Rc::new(form));
        self.make_controls(true, window, cx);
        if asks && self.token.is_none() && self.departments.is_empty() {
            self.read_departments(cx);
        }
    }
    fn read_departments(&mut self, cx: &mut Context<Self>) {
        let read = |api: Api| api.call_value("organization.department.list", &json!({}));
        cx.work(read, |this, answer, _| {
            let answer = answer.unwrap_or_default();
            let all = answer["departments"].as_array().or(answer.as_array());
            let named = all.into_iter().flatten().filter_map(|one| {
                let name = one["name"].as_str()?.to_owned();
                Some((one["id"].as_str()?.to_owned(), name.into()))
            });
            this.departments = named.collect();
        });
    }

    /// The form's name, once it is there.
    pub fn called(&self, _: &App) -> Option<SharedString> {
        let form = self.form.ready()?;
        (!form.title.is_empty()).then(|| form.title.clone().into())
    }
    /// The form's id for somebody who may build it or read its answers.
    pub fn builds(&self, _: &App) -> Option<String> {
        self.builds.clone()
    }
    /// Something was typed that nobody has yet.
    fn is_dirty(&self) -> bool {
        self.sent.is_none() && self.answers != self.begun
    }
    /// The place is to be closed. In a window of its own whoever has typed something is asked first; in the client's
    /// it is kept for when they come back.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        if !self.is_dirty() {
            return None;
        }
        if !apart::is_apart(window, cx) {
            if !self.kept {
                self.kept = true;
                let draft = Draft {
                    answers: self.answers.clone(),
                    begun: self.begun.clone(),
                    response: self.response.clone(),
                    stack: self.stack.clone(),
                };
                let place = self.route.path.clone();
                cx.default_global::<Kept>().0.insert(place, draft);
            }
            return None;
        }
        let (tell, answer) = oneshot::channel();
        let tell = Cell::new(Some(tell));
        confirm(
            cx.text("ui.discard.title"),
            cx.text("ui.discard.lead"),
            cx.text("ui.discard"),
            true,
            move |_, _| {
                if let Some(tell) = tell.take() {
                    tell.send(()).ok();
                }
            },
            window,
            cx,
        );
        Some(cx.spawn(async move |_, _| answer.await.is_ok()))
    }

    // -------------------------------------------------------------------------------------------- the way

    /// The section that is open: its place among the others, and itself.
    fn open<'a>(&self, ordered: &[&'a Section]) -> (usize, Option<&'a Section>) {
        let at = self.stack.last().copied().unwrap_or_default();
        (at, ordered.get(at).copied())
    }
    /// What comes after the open section with what is answered now.
    fn next_step(&self, form: &Asked) -> Step {
        let ordered = engine::in_order(&form.sections);
        let (at, section) = self.open(&ordered);
        let Some(section) = section else {
            return Step::Submit;
        };
        let questions = engine::questions_of(&section.id, &form.questions);
        engine::after(&ordered, at, &questions, &self.answers)
    }
    /// The field for the address of who answers, as a question like the others.
    fn email(&self, form: &Asked, cx: &App) -> Option<Question> {
        let asked = form.collect_identity == Identity::RespondentInput && !form.anonymous_internal;
        asked.then(|| Question {
            id: EMAIL.into(),
            sort: Sort::Email,
            title: cx.text("forms.runner.yourEmail").to_string(),
            required: true,
            ..Question::default()
        })
    }
    /// The field that tells a person from a program, where the server wants one filled in.
    fn riddle(&self, cx: &App) -> Option<Question> {
        self.challenge.as_ref().map(|_| Question {
            id: CHALLENGE.into(),
            sort: Sort::ShortAnswer,
            title: cx.text("forms.runner.challengeAnswerLabel").to_string(),
            required: true,
            ..Question::default()
        })
    }

    // -------------------------------------------------------------------------------------------- the answers

    /// Writes an answer. One that says nothing is none.
    fn set(&mut self, id: &str, value: Value, cx: &mut Context<Self>) {
        // A space is something that was typed, though it answers nothing.
        let typed = value.as_str().is_some_and(|text| !text.is_empty());
        let changed = if !typed && engine::is_empty(Some(&value)) {
            self.answers.remove(id).is_some()
        } else {
            self.answers.insert(id.to_owned(), value.clone()) != Some(value)
        };
        if !changed {
            return;
        }
        self.kept = false;
        self.problem = None;
        self.check_again(id, cx);
        cx.notify();
    }
    /// What was wrong with an answer is said anew while it is changed.
    fn check_again(&mut self, id: &str, cx: &App) {
        if !self.issues.iter().any(|issue| issue.question == id) {
            return;
        }
        self.issues.retain(|issue| issue.question != id);
        if let Some(question) = self.question(id, cx) {
            let issues = control::check(&question, self.answers.get(id));
            self.issues.extend(issues);
        }
    }
    fn question(&self, id: &str, cx: &App) -> Option<Question> {
        let form = self.form.ready()?;
        match id {
            EMAIL => self.email(form, cx),
            CHALLENGE => self.riddle(cx),
            id => form.questions.iter().find(|one| one.id == id).cloned(),
        }
    }
    /// The focus of a card or of one of its choices, which stays the same from one drawing to the next.
    fn focus_of(&self, name: impl Into<String>, cx: &App) -> FocusHandle {
        let mut all = self.focuses.borrow_mut();
        all.entry(name.into())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    fn api(cx: &App) -> Api {
        Workspace::of(cx).api.clone()
    }
}

/// A number to shuffle by: the moment is as good as a die here.
fn seed() -> u32 {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed();
    now.map_or(1, |now| now.subsec_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_builder_sees_what_a_respondent_sees() {
        let form: Definition = serde_json::from_value(json!({
            "id": "one", "title": "Quiz", "status": "published",
            "questions": [{
                "id": "a", "sectionId": "s", "type": "short_answer", "title": "?",
                "quiz": { "points": 3.0, "correctAnswers": ["Paris"], "correctFeedback": "Yes" },
            }],
            "quizConfig": { "enabled": true, "showPointValues": true },
            "publishing": { "collectIdentity": "respondent_input", "acceptingResponses": true, "shuffleQuestions": true },
        }))
        .unwrap();
        let asked = as_asked(form.clone());
        let quiz = asked.questions[0].quiz.as_ref().unwrap();
        assert_eq!((quiz.points, &quiz.correct_answers), (3., &None));
        assert_eq!(quiz.correct_feedback, None);
        assert!(asked.shuffle_questions && asked.show_point_values && asked.accepting_responses);
        assert_eq!(asked.collect_identity, Identity::RespondentInput);
        let mut form = form;
        form.quiz_config.show_point_values = false;
        assert_eq!(as_asked(form).questions[0].quiz, None);
    }
}
