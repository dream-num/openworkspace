//! From section to section, files, and sending it.

use super::{
    CHALLENGE, Control, EMAIL, Fill,
    control::{check, is_half},
    seed,
};
use crate::{
    engine::{self, Issue, Step},
    model::{self, Answers, Challenge, Question, Submitted, Validation},
};
use base64::{Engine, prelude::BASE64_STANDARD};
use gpui::{App, Context, SharedString, Window, point, px};
use ows_client::{Api, transfer::media_type};
use ows_ui::{Answer, CallError, Calls, Loaded, Words, files, parts::confirm, route::encode, work};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
};

/// Where the answers go, and who asks.
enum To {
    /// The link that anyone may use, with its token.
    Public(String),
    /// Answers that are there already.
    Change(String),
    New,
}

fn send(
    api: &Api,
    to: To,
    form: &model::Asked,
    answers: Answers,
    email: Option<String>,
    challenge: Option<Value>,
) -> Answer<Submitted> {
    let mut input = json!({ "answers": answers });
    if let Some(email) = email {
        input["respondentInputEmail"] = email.into();
    }
    match to {
        To::Public(token) => {
            if let Some(challenge) = challenge {
                input["challenge"] = challenge;
            }
            let path = format!("/workspace-api/forms/public/{}/responses", encode(&token));
            api.post(&path, &input)
        }
        To::New => {
            input["formId"] = form.id.clone().into();
            api.call::<model::Submit>(&input)
        }
        To::Change(id) => {
            input["id"] = id.into();
            let response = api.call::<model::Change>(&input)?;
            let after = &form.post_submit;
            Ok(Submitted {
                confirmation_message: after.confirmation_message.clone(),
                show_submit_another: after.show_submit_another && !form.limit_one_response,
                allow_edit_after_submit: form.allow_edit_after_submit && !response.record_locked,
                response,
                ..Submitted::default()
            })
        }
    }
}

/// Why a file cannot be taken, before it is on its way.
fn wrong(rules: &Validation, path: &Path, cx: &App) -> Option<SharedString> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let allowed = engine::endings(rules.allowed_extensions.as_deref());
    if !allowed.is_empty() && !allowed.contains(&engine::ending(&name)) {
        let given = [("name", name.into())];
        return Some(cx.text_with("forms.runner.uploadWrongType", &given));
    }
    let most = rules.max_file_size_mb?;
    let size = fs::metadata(path).map_or(0, |file| file.len());
    (size as f64 > most * 1024. * 1024.).then(|| {
        let given = [("name", name.into()), ("size", engine::said(most).into())];
        cx.text_with("forms.runner.uploadTooLarge", &given)
    })
}
fn upload(api: &Api, form: &str, question: &str, name: &str, path: &Path) -> Answer<Value> {
    let bytes = fs::read(path).map_err(|error| CallError::Unreadable(error.to_string()))?;
    let input = json!({
        "questionId": question,
        "fileName": name,
        "mediaType": media_type(name).unwrap_or("application/octet-stream"),
        "contentBase64": BASE64_STANDARD.encode(bytes),
    });
    api.post(
        &format!("/workspace-api/forms/{}/uploads", encode(form)),
        &input,
    )
}

impl Fill {
    /// What is wrong with the answers of the section that is open.
    fn wrong_here(&self, form: &model::Asked, cx: &App) -> Vec<Issue> {
        let ordered = engine::in_order(&form.sections);
        let (at, section) = self.open(&ordered);
        let email = self.email(form, cx).filter(|_| at == 0);
        let shown = section.map(|section| engine::shown(form, section, self.seed));
        let shown = shown.unwrap_or_default();
        let all = email.iter().chain(shown);
        all.flat_map(|question| check(question, self.answers.get(&question.id)))
            .collect()
    }
    pub(super) fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.ready().cloned() else {
            return;
        };
        self.problem = None;
        self.issues = self.wrong_here(&form, cx);
        if let Some(first) = self.issues.first() {
            return self.go_to(first.question.clone(), window, cx);
        }
        if let Step::To(next) = self.next_step(&form) {
            self.stack.push(next);
            self.begin_section(window, cx);
        }
    }
    pub(super) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        self.issues.clear();
        if self.stack.len() > 1 {
            self.stack.pop();
            self.begin_section(window, cx);
        }
    }
    /// Another section is read from its top, and the keyboard begins there.
    fn begin_section(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.stood = None;
        self.focus_of(super::draw::TOP, cx).focus(window, cx);
        cx.notify();
    }
    /// Shows a question and puts the keyboard there.
    pub(super) fn go_to(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let chooses =
            |question: Option<Question>| question.is_some_and(|one| one.options.is_some());
        match self.controls.get(&id) {
            Some(Control::Line(state)) if !chooses(self.question(&id, cx)) => {
                let state = state.clone();
                state.update(cx, |state, cx| state.focus(window, cx));
            }
            Some(Control::Text(state)) => {
                let state = state.clone();
                state.update(cx, |state, cx| state.focus(window, cx));
            }
            // From its card Tab leads to the first thing in it.
            _ => self.focus_of(&id, cx).focus(window, cx),
        }
        self.wanted = Some(id);
        cx.notify();
    }
    /// The same, in whichever section on the way it stands.
    fn go_far(
        &mut self,
        id: String,
        way: &engine::Way,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.form.ready().cloned() else {
            return;
        };
        let ordered = engine::in_order(&form.sections);
        let question = form.questions.iter().find(|one| one.id == id);
        let last = match question {
            Some(question) => way
                .sections
                .iter()
                .position(|one| *one == question.section_id),
            None => (id == EMAIL).then_some(0),
        };
        if let Some(last) = last {
            let places = way.sections[..=last.min(way.sections.len().saturating_sub(1))].iter();
            let places = places.filter_map(|one| ordered.iter().position(|two| two.id == *one));
            let places: Vec<_> = places.collect();
            if !places.is_empty() {
                self.stack = places;
            }
        }
        self.go_to(id, window, cx);
    }

    pub(super) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.form.ready().cloned() else {
            return;
        };
        if self.sending || !form.accepting_responses || !self.going.is_empty() {
            return;
        }
        let way = engine::way(&form.sections, &form.questions, &self.answers);
        // What stands in a section that is passed over is no part of the answers: the server refuses them with it.
        let answers = engine::on_the_way(&way.questions, &self.answers);
        let mut issues = vec![];
        let extra = [self.email(&form, cx), self.riddle(cx)];
        let check = |question: &Question| check(question, self.answers.get(&question.id));
        issues.extend(extra[0].iter().flat_map(check));
        issues.extend(engine::check_all(&form.questions, &way.questions, &answers).1);
        for question in &form.questions {
            if is_half(question, answers.get(&question.id)) {
                issues.retain(|issue| issue.question != question.id);
                issues.push(Issue::half(question));
            }
        }
        issues.extend(extra[1].iter().flat_map(check));
        // The first is the one a reader meets first.
        let ordered = engine::in_order(&form.sections);
        let place = |issue: &Issue| {
            let question = form.questions.iter().find(|one| one.id == issue.question);
            let Some(question) = question else {
                return (usize::from(issue.question == CHALLENGE) * usize::MAX, 0);
            };
            let section = way
                .sections
                .iter()
                .position(|one| *one == question.section_id);
            let of = ordered.iter().find(|one| one.id == question.section_id);
            let shown = of.map(|of| engine::shown(&form, of, self.seed));
            let shown = shown.and_then(|all| all.iter().position(|one| one.id == question.id));
            (section.unwrap_or_default() + 1, shown.unwrap_or_default())
        };
        issues.sort_by_key(place);
        self.problem = None;
        self.issues = issues;
        if let Some(first) = self.issues.first() {
            return self.go_far(first.question.clone(), &way, window, cx);
        }
        let said = |id: &str| {
            let text = self.answers.get(id).and_then(Value::as_str);
            text.map(|text| engine::trimmed(text).to_owned())
        };
        let to = match (&self.token, &self.response) {
            (Some(token), _) => To::Public(token.clone()),
            (None, Some(id)) => To::Change(id.clone()),
            (None, None) => To::New,
        };
        let challenge = self.challenge.as_ref().map(|asked| {
            let answer = said(CHALLENGE).unwrap_or_default();
            json!({ "nonce": asked.nonce, "token": asked.token, "answer": answer })
        });
        let email = extra[0].is_some().then(|| said(EMAIL)).flatten();
        self.sending = true;
        cx.notify();
        let of = (*form).clone();
        cx.work_in(
            window,
            move |api| send(&api, to, &of, answers, email, challenge),
            move |this, answer, window, cx| {
                this.sending = false;
                match answer {
                    Ok(sent) => this.is_sent(sent, window, cx),
                    Err(error) => this.is_refused(&error, &way, window, cx),
                }
            },
        );
    }
    fn is_sent(&mut self, sent: Submitted, window: &mut Window, cx: &mut Context<Self>) {
        self.response = Some(sent.response.id.clone());
        self.begun = self.answers.clone();
        self.sent = Some(sent);
        let kept = cx.default_global::<super::Kept>();
        kept.0.remove(&self.route.path);
        self.begin_section(window, cx);
    }
    fn is_refused(
        &mut self,
        error: &CallError,
        way: &engine::Way,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let CallError::Refused(refused) = error else {
            self.problem = Some(cx.problem(error));
            return;
        };
        let again = &refused.detail["challenge"];
        if let Ok(challenge) = serde_json::from_value::<Challenge>(again.clone()) {
            self.challenge = Some(challenge);
            self.make_riddle(window, cx);
            self.go_to(CHALLENGE.into(), window, cx);
        }
        // What the server says of a question stands beside it. The rest is said over the button.
        let issues = refused.detail["issues"].as_array();
        let known: HashSet<_> = way.questions.iter().map(String::as_str).collect();
        let (mut beside, mut rest) = (vec![], false);
        for issue in issues.into_iter().flatten() {
            let text = issue["message"].as_str().unwrap_or_default();
            match issue["questionId"].as_str() {
                Some(id) if known.contains(id) => beside.push(Issue::written(id, text)),
                _ => rest = true,
            }
        }
        if beside.is_empty() || rest {
            self.problem = Some(cx.problem(error));
        }
        self.issues = beside;
        if let Some(first) = self.issues.first() {
            self.go_far(first.question.clone(), way, window, cx);
        }
    }

    // -------------------------------------------------------------------------------------------- over again

    fn empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.answers.clear();
        self.stack = vec![0];
        self.going.clear();
        self.make_controls(true, window, cx);
        self.begin_section(window, cx);
    }
    /// Empties the form, and asks first where something would be lost.
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.answers.is_empty() {
            return self.empty(window, cx);
        }
        let this = cx.entity();
        confirm(
            cx.text("forms.runner.clearForm"),
            cx.text("ui.discard.lead"),
            cx.text("forms.runner.clearForm"),
            true,
            move |window, cx| this.update(cx, |this, cx| this.empty(window, cx)),
            window,
            cx,
        );
    }
    pub(super) fn begin_another(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.response = None;
        self.sent = None;
        self.begun.clear();
        self.seed = seed();
        self.empty(window, cx);
    }
    pub(super) fn edit_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sent = None;
        self.stack = vec![0];
        self.begin_section(window, cx);
    }
    pub(super) fn try_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = Loaded::Waiting;
        self.read(window, cx);
        cx.notify();
    }

    // -------------------------------------------------------------------------------------------- files

    pub(super) fn files_of(&self, id: &str) -> Vec<Value> {
        let files = self.answers.get(id).and_then(Value::as_array);
        files.cloned().unwrap_or_default()
    }
    pub(super) fn take_away(&mut self, id: &str, upload: &str, cx: &mut Context<Self>) {
        let mut files = self.files_of(id);
        files.retain(|file| file["uploadId"] != upload);
        self.set(id, files.into(), cx);
    }
    pub(super) fn ask_files(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        let Some(question) = self.question(&id, cx) else {
            return;
        };
        let rules = question.validation.unwrap_or_default();
        let most = rules.max_files.unwrap_or(engine::FILES) as usize;
        files::choose(most > 1, window, cx, move |this, paths, _, cx| {
            this.issues.retain(|issue| issue.question != id);
            this.problem = None;
            let too_many = this.files_of(&id).len() + paths.len() > most;
            let wrong = if too_many {
                let given = [("count", (most as i64).into())];
                Some(cx.text_with("forms.runner.uploadTooMany", &given))
            } else {
                paths.iter().find_map(|path| wrong(&rules, path, cx))
            };
            if let Some(wrong) = wrong {
                this.issues
                    .push(Issue::written(id.clone(), wrong.to_string()));
                return cx.notify();
            }
            this.upload(id, paths.into(), cx);
        });
    }
    /// Sends the files one after another. Each is an answer as soon as it is there.
    fn upload(&mut self, id: String, mut paths: VecDeque<PathBuf>, cx: &mut Context<Self>) {
        let named = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default();
            SharedString::from(name.to_string_lossy().into_owned())
        };
        let going: Vec<_> = paths.iter().map(named).collect();
        cx.notify();
        let (Some(path), Some(name)) = (paths.pop_front(), going.first().cloned()) else {
            self.going.remove(&id);
            return;
        };
        self.going.insert(id.clone(), going);
        let Some(form) = self.form.ready().map(|form| form.id.clone()) else {
            return;
        };
        let (api, question, seed) = (Self::api(cx), id.clone(), self.seed);
        let sent = work::apart(move || upload(&api, &form, &question, &name, &path));
        cx.spawn(async move |this, cx| {
            let Ok(answer) = sent.await else { return };
            let _ = this.update(cx, |this, cx| {
                // The form was emptied meanwhile.
                if this.seed != seed || !this.going.contains_key(&id) {
                    return;
                }
                match answer {
                    Ok(file) => {
                        let mut files = this.files_of(&id);
                        files.push(file);
                        this.set(&id, files.into(), cx);
                        this.upload(id, paths, cx);
                    }
                    Err(error) => {
                        this.going.remove(&id);
                        let said = match error {
                            CallError::Unreadable(_) => cx.text("forms.runner.uploadFailed"),
                            error => cx.problem(&error),
                        };
                        this.issues.push(Issue::written(id, said.to_string()));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Asked;
    use ows_client::{Client, testing};

    fn answers() -> Answers {
        serde_json::from_value(json!({ "city": "Paris" })).unwrap()
    }
    fn response(locked: bool) -> String {
        let response = json!({
            "id": "r", "formId": "f", "baseRecordId": "b", "answers": {}, "gradeStatus": "not_graded",
            "recordLocked": locked, "version": 2, "createdAt": 0, "updatedAt": 0,
        });
        testing::answer("200 OK", "", &response.to_string())
    }
    fn api(answer: String) -> (Api, std::sync::mpsc::Receiver<String>) {
        let (address, asked) = testing::workspace(vec![answer]);
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        (api, asked)
    }

    #[test]
    fn a_link_for_anyone_sends_what_it_was_asked() {
        let sent = json!({ "response": { "id": "r" }, "confirmationMessage": "Thank you.", "showSubmitAnother": true });
        let (api, asked) = api(testing::answer("200 OK", "", &sent.to_string()));
        let riddle = json!({ "nonce": "n", "token": "t", "answer": "7" });
        let to = To::Public("a b".into());
        let email = Some("a@example.com".to_owned());
        let sent = send(
            &api,
            to,
            &Asked::default(),
            answers(),
            email,
            Some(riddle.clone()),
        );
        assert_eq!(sent.unwrap().confirmation_message, "Thank you.");
        let asked = asked.recv().unwrap();
        let (head, body) = asked.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /workspace-api/forms/public/a%20b/responses "));
        // It comes in chunks, each under its length.
        let body = &body[body.find('{').unwrap()..=body.rfind('}').unwrap()];
        let body: Value = serde_json::from_str(body).unwrap();
        let expected = json!({
            "answers": { "city": "Paris" }, "respondentInputEmail": "a@example.com", "challenge": riddle,
        });
        assert_eq!(body, expected);
    }

    #[test]
    fn what_follows_a_change_is_the_forms_own_rule() {
        let mut form = Asked {
            allow_edit_after_submit: true,
            ..Asked::default()
        };
        form.post_submit.confirmation_message = "Changed.".into();
        form.post_submit.show_submit_another = true;
        let change = |form: &Asked, locked| {
            let (api, _asked) = api(response(locked));
            send(&api, To::Change("r".into()), form, answers(), None, None).unwrap()
        };
        let sent = change(&form, false);
        assert_eq!(sent.confirmation_message, "Changed.");
        assert!(sent.show_submit_another && sent.allow_edit_after_submit);
        form.limit_one_response = true;
        let sent = change(&form, true);
        assert!(!sent.show_submit_another && !sent.allow_edit_after_submit);
    }
}
