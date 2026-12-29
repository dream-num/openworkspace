//! What the assistant suggests from the person's work, as it stands now: a flow for every week, a route for approvals,
//! a way of working to keep, something to remember, words of the organization, or a source to look at again. It stands
//! in the notification that told of it. The page's is `Recommendation` in `modules/models/client/MyLearningPage.tsx`.

use crate::{
    approval::{self, Folds, Names},
    phrase::capability,
    rows::{Kind, Line, badge, caption, lines, more, way as way_to},
    sources::{self, Advice, Ref, Review, Source, Why},
    weekly,
};
use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_component::{Disableable, button::Button, button::ButtonVariants};
use jiff::{Timestamp, tz::TimeZone};
use ows_api::{
    approvals::{TemplateGet, TemplateGetInput},
    copilot::{
        AgentConversationGet, AgentConversationGetInput, AssetsList, AssetsListInput, AssetsReview,
        AssetsReviewInput, MemorySave, MemorySaveInput, assets_review::Target,
    },
    knowledge::{OntologySuggestions, OntologySuggestionsInput},
    models::{
        LearningMine, LearningMineInput, LearningMineOutput, LearningProposalsDecide,
        LearningProposalsDecideInput, LearningProposalsDecideOutput,
    },
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Loaded, MEDIUM, Named, Page, Paints, Route, Sides, When, Words, open_link,
    parts::{
        Parts, Worded, bare, button, column, failed, glyph, row, small_button, symbol, tonal,
        waiting_rows,
    },
    texts::grouped,
};
use serde_json::Value;
use std::{collections::HashSet, rc::Rc};

/// Something the assistant would remember, as it wrote it in the conversation.
#[derive(Clone, Debug, PartialEq)]
struct Preference {
    id: String,
    words: String,
}
/// A word that several documents use and the organization's knowledge does not explain.
#[derive(Clone, Debug, PartialEq)]
struct Topic {
    label: String,
    count: i64,
}
/// What is to be looked at again, and the state of the list it was taken from.
#[derive(Default)]
struct Reviews {
    version: String,
    items: Vec<Review>,
    problem: Option<SharedString>,
}

/// Everything that was read for one suggestion. The workspace answers what is so now: a flow whose steps changed since
/// comes back with other steps, or not at all.
struct Found {
    mine: LearningMineOutput,
    preferences: Vec<Preference>,
    topics: Vec<Topic>,
    reviews: Reviews,
    names: Names,
}

fn preferences(api: &Api) -> Answer<Vec<Preference>> {
    let input = AgentConversationGetInput {
        include_notices: Some(true),
    };
    let told = api.call::<AgentConversationGet>(&input)?;
    let told = told.notices.into_iter().filter_map(|notice| {
        let words = notice.preference.filter(|words| !words.is_empty())?;
        Some(Preference {
            id: notice.id,
            words,
        })
    });
    Ok(told.collect())
}

fn find(api: &Api, about: &About) -> Answer<Found> {
    let category = about.category.as_str();
    let mine = api.call::<LearningMine>(&match category {
        "flow" => LearningMineInput {
            proposal_id: Some(about.id.clone()),
            ..Default::default()
        },
        _ => LearningMineInput {
            include_offers: Some(category == "skill"),
            ..Default::default()
        },
    })?;
    // What was opted out of since is no longer suggested.
    let preferences = match category == "memory" && mine.structure_capture_enabled {
        true => preferences(api).unwrap_or_default(),
        false => vec![],
    };
    let mine_alone = |one: &Preference| one.id == about.id;
    let preferences = preferences.into_iter().filter(mine_alone).collect();
    let topics = (category == "knowledge")
        .then(|| api.call::<OntologySuggestions>(&OntologySuggestionsInput::default()));
    let topics = topics.and_then(Result::ok).into_iter();
    let topics = topics.flat_map(|found| found.suggestions).map(|one| Topic {
        label: one.label,
        count: one.count,
    });
    let topics = topics.collect();
    let route = proposals(&mine, Kind::Approval, &about.id);
    let route = route.iter().find_map(|one| approval::template(draft(one)));
    let names = route.and_then(|which| {
        let input = TemplateGetInput {
            id: which.0.clone(),
        };
        // Whoever only asks for approvals may not see the template, and reads the fields' own names.
        let found = api.call::<TemplateGet>(&input).ok()?;
        Some(approval::names(&found.versions, &which))
    });
    Ok(Found {
        preferences,
        topics,
        reviews: Reviews::default(),
        names: names.unwrap_or_default(),
        mine,
    })
}

fn draft(proposal: &Value) -> &Value {
    &proposal["draftPayload"]
}
fn text<'a>(of: &'a Value, name: &str) -> &'a str {
    of[name].as_str().unwrap_or_default()
}
/// The suggestions of one kind among those that wait. A skill that comes with a flow is no suggestion of its own.
fn proposals<'a>(mine: &'a LearningMineOutput, kind: Kind, id: &str) -> Vec<&'a Value> {
    let waits = &mine.pending_proposals;
    let companions: HashSet<_> = waits
        .iter()
        .filter_map(|one| draft(one)["companionSkillId"].as_str())
        .collect();
    let fits = |one: &&Value| {
        let routed = draft(one)["approvalRoute"].is_object();
        match kind {
            Kind::Skill => one["kind"] == "skill" && !companions.contains(text(one, "id")),
            Kind::Weekly => one["kind"] == "flow" && one["id"] == id && !routed,
            Kind::Approval => one["kind"] == "flow" && one["id"] == id && routed,
            _ => false,
        }
    };
    waits.iter().filter(fits).collect()
}
/// Whether it can be decided as it is: its steps still work, and a route was tried on examples.
fn is_ready(proposal: &Value) -> bool {
    let draft = draft(proposal);
    let routed = draft["approvalRoute"].is_object();
    draft["needsReview"] != true && (!routed || draft["preview"].is_object())
}
fn called(proposal: &Value) -> String {
    let draft = draft(proposal);
    let named = ["templateName", "label"].map(|name| text(draft, name));
    if let Some(name) = named.into_iter().find(|name| !name.is_empty()) {
        return name.to_owned();
    }
    let about = draft["objectTypes"].as_array().into_iter().flatten();
    let about: Vec<_> = about.filter_map(Value::as_str).collect();
    match about.is_empty() {
        true => text(proposal, "title").to_owned(),
        false => about.join(" \u{b7} "),
    }
}

/// What a notification tells of: the kind of suggestion, and which one.
#[derive(Clone, Default, PartialEq)]
struct About {
    category: String,
    id: String,
}

pub struct Suggestion {
    about: About,
    found: Loaded<Rc<Found>>,
    /// The line that is unfolded, and the smaller parts that are.
    open: Option<String>,
    unfolded: HashSet<String>,
    busy: bool,
    problem: Option<SharedString>,
    /// What came of the last decision.
    said: Option<SharedString>,
    made: Option<LearningProposalsDecideOutput>,
    turn: usize,
    _heard: [Subscription; 2],
}

impl Suggestion {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A source is looked at in another window or in the browser: the way back asks again how it stands.
        let back = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.read(cx);
            }
        });
        Self {
            about: About::default(),
            found: Loaded::Waiting,
            open: None,
            unfolded: HashSet::new(),
            busy: false,
            problem: None,
            said: None,
            made: None,
            turn: 0,
            _heard: [cx.follow(&["models.learning."], Self::read), back],
        }
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        if self.about == About::default() {
            return;
        }
        self.turn += 1;
        let (turn, about) = (self.turn, self.about.clone());
        cx.work(
            // It is decided by what is shown here.
            move |api| {
                let api = api.fresh();
                let found = find(&api, &about)?;
                let list = (about.category == "assets").then(|| {
                    api.call::<AssetsList>(&AssetsListInput {
                        review_only: Some(true),
                    })
                });
                Ok((found, list))
            },
            move |this, answer: Answer<_>, cx| {
                if this.turn != turn {
                    return;
                }
                let answer = answer.map(|(mut found, list)| {
                    let governed = found.mine.governed_flows.as_deref().unwrap_or_default();
                    found.reviews = match list {
                        None => Reviews::default(),
                        Some(Ok(list)) => Reviews {
                            items: sources::reviews(&list.items, governed),
                            version: list.version,
                            problem: None,
                        },
                        Some(Err(error)) => Reviews {
                            problem: Some(cx.problem(&error)),
                            ..Default::default()
                        },
                    };
                    Rc::new(found)
                });
                this.found.take(answer);
                cx.notify();
            },
        );
    }

    /// Does something about it, and shows what is left then.
    fn act<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        (self.busy, self.problem, self.said) = (true, None, None);
        cx.work(
            move |api| work(&api.fresh()),
            move |this, answer, cx| {
                this.busy = false;
                match answer {
                    Ok(answer) => then(this, answer, cx),
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                this.read(cx);
                cx.notify();
            },
        );
        cx.notify();
    }
    fn decide(&mut self, id: String, accepted: bool, cx: &mut Context<Self>) {
        let input = LearningProposalsDecideInput {
            id,
            decision: if accepted { "accept" } else { "decline" }.into(),
            ..Default::default()
        };
        let work = move |api: &Api| api.call::<LearningProposalsDecide>(&input);
        let then = move |this: &mut Self, answer, cx: &mut Context<Self>| {
            this.open = None;
            let said = if accepted {
                "agents.learning.proposalAccepted"
            } else {
                "agents.learning.proposalDeclined"
            };
            this.said = Some(cx.text(said));
            this.made = accepted.then_some(answer);
        };
        self.act(work, then, cx);
    }
    /// Remembers it, where the assistant still suggests the same.
    fn remember(&mut self, one: Preference, cx: &mut Context<Self>) {
        let work = move |api: &Api| {
            let still = preferences(api)?.contains(&one);
            if still {
                let text = one.words;
                api.call::<MemorySave>(&MemorySaveInput { id: None, text })?;
            }
            Ok(still)
        };
        let then = |this: &mut Self, still, cx: &mut Context<Self>| {
            if still {
                this.said = Some(cx.text("agents.assets.remembered"));
            } else {
                this.problem = Some(cx.text("agents.assets.outdated"));
            }
        };
        self.act(work, then, cx);
    }
    /// Says of something that is used that it is right as it is, or is to go.
    fn confirm(&mut self, input: AssetsReviewInput, cx: &mut Context<Self>) {
        let work = move |api: &Api| api.call::<AssetsReview>(&input);
        self.act(work, |this, _, _| this.open = None, cx);
    }
    fn nominate(&mut self, id: String, department: Option<String>, cx: &mut Context<Self>) {
        let work = move |api: &Api| nominate(api, id, department);
        let then = |this: &mut Self, sent, cx: &mut Context<Self>| {
            if sent {
                this.said = Some(cx.text("agents.learning.submitted"));
            } else {
                this.problem = Some(cx.text("agents.learning.noDepartment"));
            }
        };
        self.act(work, then, cx);
    }

    fn turn_to(&mut self, line: &str, cx: &mut Context<Self>) {
        let is_open = self.open.as_deref() == Some(line);
        self.open = (!is_open).then(|| line.to_owned());
        cx.notify();
    }
    /// A line that unfolds, with what is under it while it does.
    fn folds(
        &self,
        id: &str,
        line: Line,
        panel: impl FnOnce(&Self, &mut Context<Self>) -> Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.open.as_deref() == Some(id);
        let panel = is_open.then(|| panel(self, cx));
        let (this, key) = (cx.entity(), id.to_owned());
        let turn = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.turn_to(&key, cx));
        };
        line.folds(format!("learned {id}"), panel, true, turn, cx)
    }

    fn topics(&self, topics: &[Topic], cx: &mut Context<Self>) -> Parts {
        let review = way("review-knowledge", "agents.assets.reviewKnowledge", cx);
        let kind = Kind::Knowledge;
        let seen = |count: i64, cx: &App| {
            cx.text_with("agents.assets.evidence", &[("count", count.into())])
        };
        match topics {
            [] => vec![],
            [one] => {
                let under = format!("{} \u{b7} {}", cx.text(kind.label()), seen(one.count, cx));
                let line = Line::new(kind, one.label.clone(), caption(under, cx));
                vec![line.back(vec![review]).draw(true, cx)]
            }
            all => {
                let first: Vec<_> = all.iter().take(2).map(|one| &*one.label).collect();
                let more = if all.len() > 2 { "\u{2026}" } else { "" };
                let under = format!("{}{more}", first.join(" \u{b7} "));
                let count = grouped(all.len() as i64);
                let title = format!("{} \u{b7} {count}", cx.text(kind.label()));
                let line = Line::new(kind, title, caption(under, cx));
                let panel = |_: &Self, cx: &mut Context<Self>| {
                    let words = all
                        .iter()
                        .map(|one| format!("{} \u{b7} {}", one.label, seen(one.count, cx)));
                    // Each begins with a point, as a list does.
                    let words = words.map(|words| {
                        row()
                            .items_start()
                            .gap(px(8.))
                            .child("\u{2022}")
                            .child(div().flex_1().min_w_0().says(words))
                    });
                    let words = column().ps(px(8.)).children(words);
                    column()
                        .items_to_start()
                        .gap(px(8.))
                        .child(review)
                        .child(words)
                };
                vec![self.folds("topics", line, panel, cx)]
            }
        }
    }

    fn preferences(&self, all: &[Preference], cx: &mut Context<Self>) -> Parts {
        let line = |one: &Preference| {
            let what = one.clone();
            let remember = bare(small_button("remember"), cx)
                .worded(cx.text("agents.assets.remember"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, _, cx| this.remember(what.clone(), cx)))
                .named("remember");
            let remember = div().relative().child(remember).into_any_element();
            let under = caption(cx.text(Kind::Memory.label()), cx);
            let line = Line::new(Kind::Memory, one.words.clone(), under);
            line.back(vec![remember]).draw(true, cx)
        };
        all.iter().map(line).collect()
    }

    /// A flow that would run every week, or a way of working to keep as a skill.
    fn proposal(
        &self,
        kind: Kind,
        one: &Value,
        names: &Names,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let from = files(one);
        let title = match kind == Kind::Skill && from.len() > 1 {
            true => {
                let names: Vec<_> = from.iter().map(|file| text(file, "name")).collect();
                names.join(" \u{b7} ")
            }
            false => called(one),
        };
        let count = one["evidenceCount"].as_i64().unwrap_or_default();
        let seen = cx.text_with("agents.assets.evidence", &[("count", count.into())]);
        let runs = (kind == Kind::Weekly)
            .then(|| runs(draft(one), cx))
            .flatten();
        let is_planned = runs.is_some();
        let under = runs.unwrap_or_else(|| {
            let under = format!("{} \u{b7} {seen}", cx.text(kind.label()));
            caption(under, cx).into_any_element()
        });
        let ready = is_ready(one);
        let look = (!ready).then(|| badge(cx.text("agents.assets.review"), Some(false), cx));
        let line = Line::new(kind, title, under).back(look.into_iter().collect());
        let id = text(one, "id").to_owned();
        let panel = |this: &Self, cx: &mut Context<Self>| {
            let body = match kind {
                Kind::Approval => {
                    approval::draw(draft(one), names, &This(cx.entity(), &this.unfolded), cx)
                }
                Kind::Weekly => {
                    let steps = &draft(one)["schedulePreview"];
                    let steps = steps["actionsPerRun"]
                        .as_i64()
                        .zip(steps["observedWeeks"].as_i64());
                    let words = match steps {
                        Some((count, weeks)) => {
                            let given = [("count", count.into()), ("weeks", weeks.into())];
                            cx.text_with("agents.assets.weeklyChecks", &given)
                        }
                        None if is_planned => seen,
                        None => text(one, "description").to_owned().into(),
                    };
                    let first = caption(words, cx)
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(cx.paint().outline_variant);
                    column().child(first)
                }
                _ => this.method(one, cx),
            };
            let body = match kind {
                Kind::Approval => body,
                _ => body.children(rests_on(kind, one, &from, cx)),
            };
            body.when(kind == Kind::Skill, |body| {
                body.child(this.choices(text(one, "id"), ready, cx))
            })
        };
        self.folds(&id, line, panel, cx)
    }

    /// What was done in the same way again and again, and what a skill of it would save.
    fn method(&self, one: &Value, cx: &mut Context<Self>) -> Div {
        let preview = &draft(one)["methodPreview"];
        let days = preview["days"].as_array().into_iter().flatten();
        let days = days.filter_map(|day| day.as_str()?.get(..10)?.parse().ok());
        let days: Vec<_> = days.map(|day| cx.clock().dated(day)).collect();
        if days.is_empty() {
            return column().child(text(one, "description").to_owned());
        }
        let days = [("days", days.join(", ").into())];
        let said = column().says(cx.text_with("agents.assets.method", &days));
        let Some(outcomes) = preview["outcomes"].as_object() else {
            return said;
        };
        let count = |name: &str| outcomes.get(name).and_then(Value::as_i64).unwrap_or(0);
        let edited = count("edited");
        let used = [
            (
                "count",
                (count("accepted") + count("approved") + edited).into(),
            ),
            ("edited", edited.into()),
        ];
        let said = said.says(cx.text_with("agents.assets.methodResults", &used));
        let number = |of: &Value, name: &str| of[name].as_i64().filter(|count| *count != 0);
        let (effort, compared) = (&preview["effort"], &preview["comparison"]);
        let combined = number(effort, "potentialReduction").map(|_| {
            let count = effort["distinctActions"].as_i64().unwrap_or_default();
            cx.text_with("agents.assets.combined", &[("count", count.into())])
        });
        let saves = number(compared, "estimatedFewerRequests").map(|saved| {
            let count = compared["repeatedTasks"].as_i64().unwrap_or_default();
            let given = [("count", count.into()), ("saved", saved.into())];
            cx.text_with("agents.assets.estimate", &given)
        });
        let details: Vec<_> = combined.into_iter().chain(saves).collect();
        if details.is_empty() {
            return said;
        }
        let folds = This(cx.entity(), &self.unfolded);
        let name = format!("details {}", text(one, "id"));
        let held = folds
            .is_open(&name)
            .then(|| column().children(details.into_iter().map(|line| div().says(line))));
        let words = cx.text("agents.assets.details");
        let more = more(
            name.clone(),
            words.clone(),
            words,
            held,
            folds.turn(name),
            cx,
        );
        said.child(more.relative())
    }

    fn choices(&self, id: &str, ready: bool, cx: &mut Context<Self>) -> Div {
        let (declined, accepted) = (id.to_owned(), id.to_owned());
        let decline = bare(button("decline-method"), cx)
            .label(cx.text("agents.learning.proposalDecline"))
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, _, cx| this.decide(declined.clone(), false, cx)))
            .named("decline-method");
        let accept = button("accept-method")
            .primary()
            .label(cx.text("agents.learning.accept"))
            .disabled(self.busy || !ready)
            .on_click(cx.listener(move |this, _, _, cx| this.decide(accepted.clone(), true, cx)))
            .named("accept-method");
        row()
            .relative()
            .mt(px(12.))
            .gap(px(4.))
            .justify_to_end()
            .child(div().relative().child(decline))
            .child(div().relative().child(accept))
    }

    /// Something that is used and is to be looked at, with what the workspace advises.
    fn review(&self, one: &Review, version: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = Kind::of(&one.about.kind)?;
        let (state, good) = one.state();
        let line = Line::new(kind, one.name.clone(), caption(cx.text(kind.label()), cx));
        let line = line.back(vec![badge(cx.text(state), good, cx)]);
        let input = AssetsReviewInput {
            target: Target {
                kind: one.about.kind.clone(),
                id: one.about.id.clone(),
            },
            version: version.to_owned(),
            review_only: Some(true),
            ..Default::default()
        };
        let panel = |this: &Self, cx: &mut Context<Self>| this.advice(one, input, cx);
        Some(self.folds(&one.key(), line, panel, cx))
    }
    fn advice(&self, one: &Review, input: AssetsReviewInput, cx: &mut Context<Self>) -> Div {
        let confirm =
            |name: &str, words: &'static str, input: AssetsReviewInput, cx: &Context<Self>| {
                let name = SharedString::from(name.to_owned());
                small_button(name.clone())
                    .worded(cx.text(words))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| this.confirm(input.clone(), cx)))
                    .named(name)
            };
        let renews = |action: &str| AssetsReviewInput {
            action: Some(action.into()),
            ..input.clone()
        };
        let group = || row().relative().flex_wrap().gap(px(8.));
        let held = |button: Button| div().relative().child(button);
        let advised = one.advice.filter(|advice| *advice != Advice::Schedule);
        let advised = advised.map(|advice| {
            let method = (advice == Advice::Promote)
                .then(|| self.method_of(&one.about.id))
                .flatten();
            let submit = method.map(|(id, to)| self.submits(id, to, cx));
            let skill = (advice == Advice::Update && one.about.kind == "skill").then(|| {
                bare(small_button("open-skills"), cx)
                    .icon(glyph("open_in_new"))
                    .worded(cx.text("agents.assets.skill"))
                    .on_click(|_, window, cx| open_link("#/flows/skills", window, cx))
                    .named("open-skills")
            });
            let keep = "agents.assets.keepUsing";
            let retire = (advice == Advice::Retire).then(|| {
                let words = "agents.assets.retire";
                bare(confirm("retire-asset", words, renews("retire"), cx), cx)
            });
            group()
                .children(submit.into_iter().flatten())
                .children(skill.map(held))
                .child(held(confirm("keep-asset", keep, renews("renew"), cx)))
                .children(retire.map(held))
        });
        let rule = one.rule.as_ref().map(|rule| {
            let gone = cx.text("agents.assets.unavailable").to_string();
            let name = rule.template.clone().unwrap_or(gone);
            let now = rule.current.filter(|now| *now != rule.expected);
            let now = now.map(|now| format!(" \u{2192} v{now}"));
            format!(
                "{name} \u{b7} v{}{}",
                rule.expected,
                now.unwrap_or_default()
            )
        });
        let sources = one.sources.iter().enumerate();
        let sources = sources.map(|(at, source)| self.source(at, source, one, &input, cx));
        let sources: Parts = sources.collect();
        let until = one.until.map(|until| {
            let restore = "agents.assets.restore";
            let restore = bare(confirm("restore-asset", restore, renews("renew"), cx), cx);
            group().child(cx.clock().long(until)).child(held(restore))
        });
        let schedule = one.advice == Some(Advice::Schedule);
        let flow = (one.about.kind == "flow").then(|| {
            let to = format!("#/flows/f/{}", one.about.id);
            let open = bare(small_button("open-flow"), cx)
                .icon(glyph("open_in_new"))
                .worded(cx.text("agents.learning.openFlowEditor"))
                .on_click(move |_, window, cx| open_link(&to, window, cx))
                .named("open-flow");
            let dismiss = schedule.then(|| {
                let words = "agents.assets.dismiss";
                bare(confirm("dismiss-asset", words, renews("renew"), cx), cx)
            });
            group().child(held(open)).children(dismiss.map(held))
        });
        column()
            .gap(px(8.))
            .children(schedule.then(|| cx.text("agents.learning.flowDisabledNote")))
            .children(advised)
            .children(one.issue.map(|issue| cx.text(issue)))
            .children(rule)
            .children(sources)
            .children(until)
            .children(flow)
    }
    /// The method that became a skill, and the department it can be submitted to besides the organization.
    fn method_of(&self, asset: &str) -> Option<(String, Department)> {
        let mine = &self.found.ready()?.mine;
        let methods = mine.saved_methods.iter().flatten();
        let mut methods = methods.filter(|one| one["assetId"] == asset);
        Some((text(methods.next()?, "id").to_owned(), department(mine)))
    }
    fn submits(&self, id: String, to: Department, cx: &mut Context<Self>) -> Vec<Div> {
        submits(&id, to, cx, |button, department| {
            let id = id.clone();
            button
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.nominate(id.clone(), department.clone(), cx);
                }))
        })
    }
    fn source(
        &self,
        at: usize,
        source: &Source,
        of: &Review,
        input: &AssetsReviewInput,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let why = cx.text(match source.why {
            Why::Conflict => "agents.assets.resultConflict",
            Why::Changed => "agents.assets.changedSource",
            Why::Needed => "agents.assets.depends",
        });
        let name = match &source.known {
            None => div()
                .says(cx.text("agents.assets.unavailable"))
                .into_any_element(),
            Some((Ref { id, .. }, name)) if source.is_file => {
                let to = format!("#/file/{id}");
                way_to(format!("source {at}"), name.clone(), to, cx)
            }
            Some((_, name)) => div().says(name.clone()).into_any_element(),
        };
        let versions = source.versions.as_ref().map(|(before, now)| {
            let before = before.iter().map(|before| format!("v{before} \u{2192} "));
            format!("\u{b7} {}v{now}", before.collect::<String>())
        });
        let confirm = source.known.as_ref().filter(|_| source.confirms);
        let confirm = confirm.map(|(about, _)| {
            let input = AssetsReviewInput {
                source: Some(Target {
                    kind: about.kind.clone(),
                    id: about.id.clone(),
                }),
                organization: of.organization,
                ..input.clone()
            };
            let name = SharedString::from(format!("confirm-source {at}"));
            let confirm = small_button(name.clone())
                .worded(cx.text("agents.assets.confirm"))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, _, cx| this.confirm(input.clone(), cx)))
                .named(name);
            div().relative().child(confirm)
        });
        row()
            .w_full()
            .flex_wrap()
            .gap(px(12.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .bg(paint.surface_container)
            .child(
                symbol("link")
                    .flex_none()
                    .size(px(20.))
                    .text_color(paint.on_surface_variant),
            )
            .child(
                column()
                    .flex_grow_1()
                    .flex_basis(px(85.))
                    .min_w_0()
                    .child(caption(why, cx))
                    .child(row().flex_wrap().gap(px(4.)).child(name).children(versions)),
            )
            .children(confirm)
            .into_any_element()
    }

    fn draw(&self, found: &Found, cx: &mut Context<Self>) -> Div {
        let category = self.about.category.as_str();
        let mut parts: Parts = vec![];
        let reviews = &found.reviews;
        for one in &reviews.items {
            parts.extend(self.review(one, &reviews.version, cx));
        }
        parts.extend(self.topics(&found.topics, cx));
        parts.extend(self.preferences(&found.preferences, cx));
        let mut offers = 0;
        for kind in kinds(category) {
            for one in proposals(&found.mine, *kind, &self.about.id) {
                offers += 1;
                parts.push(self.proposal(*kind, one, &found.names, cx));
            }
        }
        // What was suggested may be done, or no longer so, by the time somebody looks.
        let nothing = offers == 0 && found.topics.is_empty() && found.preferences.is_empty();
        let outdated = (nothing && self.said.is_none() && category != "assets").then(|| {
            let what = if category == "memory" {
                "agents.assets.outdated"
            } else {
                "agents.assets.replaced"
            };
            div()
                .relative()
                .w_full()
                .py(px(18.))
                .text_center()
                .text_color(cx.paint().on_surface_variant)
                .says(cx.text(what))
                .named("outdated")
        });
        column()
            .w_full()
            .children(reviews.problem.clone().map(|text| problem(text, cx)))
            .children(outdated)
            .children(lines("suggested", parts, cx))
            .children(self.made.as_ref().and_then(|made| created(made, cx)))
    }
}

/// What unfolds in one of its lines.
struct This<'a>(Entity<Suggestion>, &'a HashSet<String>);
impl Folds for This<'_> {
    fn is_open(&self, name: &str) -> bool {
        self.1.contains(name)
    }
    fn turn(&self, name: String) -> approval::Turn {
        let this = self.0.clone();
        Box::new(move |_, cx| {
            this.update(cx, |this, cx| {
                if !this.unfolded.remove(&name) {
                    this.unfolded.insert(name.clone());
                }
                cx.notify();
            });
        })
    }
}

/// The kinds of suggestion that a category brings, in their order.
fn kinds(category: &str) -> &'static [Kind] {
    match category {
        "skill" => &[Kind::Skill],
        "flow" => &[Kind::Weekly, Kind::Approval],
        _ => &[],
    }
}

/// A department by its id, and by its name where it has one.
pub type Department = Option<(String, String)>;
pub fn department(mine: &LearningMineOutput) -> Department {
    let id = mine.department_id.clone()?;
    let name = mine.department_name.clone().unwrap_or_else(|| id.clone());
    Some((id, name))
}
/// The buttons that submit a method to the department and to the organization. `does` says what each is pressed for.
pub fn submits(
    id: &str,
    to: Department,
    cx: &App,
    does: impl Fn(Button, Option<String>) -> Button,
) -> Vec<Div> {
    let held = |button: Button| div().relative().child(button);
    let near = to.map(|(department, name)| {
        let words = cx.text_with(
            "agents.learning.departmentReview",
            &[("name", name.as_str().into())],
        );
        let name = SharedString::from(format!("to-department {id}"));
        let button = bare(small_button(name.clone()), cx).worded(words);
        held(does(button, Some(department)).named(name))
    });
    let name = SharedString::from(format!("to-organization {id}"));
    let all = tonal(small_button(name.clone()), cx);
    let all = all.worded(cx.text("agents.learning.organizationReview"));
    let all = held(does(all, None).named(name));
    near.into_iter().chain([all]).collect()
}
/// Submits a method for others to use it. False where the department is there no longer.
pub fn nominate(api: &Api, id: String, department: Option<String>) -> Answer<bool> {
    use ows_api::organization::{DepartmentList, DepartmentListInput};
    let group = match department {
        None => None,
        Some(department) => {
            let all = api.call::<DepartmentList>(&DepartmentListInput::default())?;
            let mut all = all.departments.into_iter();
            let Some(group) = all.find(|one| one.id == department) else {
                return Ok(false);
            };
            match group.direct_group_id {
                Some(group) => Some(group),
                None => return Ok(false),
            }
        }
    };
    api.call::<LearningProposalsDecide>(&LearningProposalsDecideInput {
        id,
        decision: "nominate".into(),
        department_group_id: group,
        ..Default::default()
    })?;
    Ok(true)
}

/// When a weekly flow runs, and for the first time.
fn runs(draft: &Value, cx: &App) -> Option<AnyElement> {
    let day = weekly::day(text(draft, "weekday"))?;
    let paint = cx.paint();
    let clock = cx.clock();
    let varies = draft["timeUndetermined"] == true;
    let zone = Some(text(draft, "timeZone")).filter(|zone| !zone.is_empty());
    let zone = zone.unwrap_or("UTC");
    let line = |words: SharedString| {
        div()
            .mt(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(paint.on_surface)
            .says(words)
    };
    if varies {
        let words = caption(cx.text("agents.learning.varying"), cx);
        return Some(words.into_any_element());
    }
    let hour = weekly::hour(draft);
    let given = [
        ("schedule", clock.weekday_name(day).into()),
        ("time", hour.as_str().into()),
        ("zone", zone.into()),
    ];
    let words = cx.text_with("agents.learning.weekly", &given);
    let first = TimeZone::get(zone).ok().and_then(|zone| {
        let now = clock.now().timestamp();
        let now = Timestamp::from_millisecond(now.as_millisecond()).ok()?;
        weekly::next(day, &hour, &zone, now)
    });
    let Some(first) = first else {
        return Some(caption(words, cx).into_any_element());
    };
    let date = clock.dated(first.date());
    let date = cx.text_with("agents.learning.firstRun", &[("date", date.into())]);
    let words = column().child(line(words)).child(caption(date, cx));
    Some(words.into_any_element())
}

/// The files that something was learned from.
fn files(one: &Value) -> Vec<Value> {
    let draft = draft(one);
    match draft["sourcePreviews"].as_array() {
        Some(files) => files.clone(),
        None => draft
            .get("sourcePreview")
            .filter(|file| file.is_object())
            .cloned()
            .into_iter()
            .collect(),
    }
}
/// The files, the steps and the places that it works with.
fn rests_on(kind: Kind, one: &Value, files: &[Value], cx: &App) -> Parts {
    let mut parts: Parts = vec![];
    if kind == Kind::Skill && files.len() > 1 {
        let words = cx.text("agents.assets.sourceUse");
        parts.push(div().says(words).into_any_element());
    }
    for (at, file) in files.iter().enumerate() {
        let to = format!("#/file/{}", text(file, "id"));
        let name = way_to(
            format!("source {at}"),
            text(file, "name").to_owned(),
            to,
            cx,
        );
        let version = text(file, "revision");
        let numbered =
            matches!(version.len(), 1..=8) && version.bytes().all(|digit| digit.is_ascii_digit());
        let line = row()
            .flex_wrap()
            .gap(px(4.))
            .child(format!("{} \u{b7}", cx.text("agents.assets.depends")))
            .child(name)
            .children(numbered.then(|| format!("\u{b7} v{version}")));
        parts.push(line.into_any_element());
    }
    let draft = draft(one);
    if let Some(steps) = draft["capabilityIds"].as_array() {
        let steps = steps.iter().filter_map(Value::as_str);
        let steps: Vec<_> = steps.map(|id| capability(id, cx).to_string()).collect();
        parts.push(caption(steps.join(" \u{2192} "), cx).into_any_element());
    }
    let paths = draft["paths"].as_array().into_iter().flatten();
    let paths = paths.filter_map(|path| Some(path.as_str()?.to_owned()));
    parts.extend(paths.map(|path| div().child(path).into_any_element()));
    parts
}

fn way(name: &'static str, words: &str, cx: &App) -> AnyElement {
    let button = bare(small_button(name), cx)
        .worded(cx.text(words))
        .on_click(|_, window, cx| open_link("#/admin/knowledge", window, cx))
        .named(name);
    div().relative().child(button).into_any_element()
}

fn problem(words: SharedString, cx: &App) -> AnyElement {
    div()
        .relative()
        .pb(px(12.))
        .text_color(cx.paint().error)
        .says(words)
        .named("suggestion-problem")
        .into_any_element()
}

/// The skill that was made of a method, and who has it.
fn created(made: &LearningProposalsDecideOutput, cx: &App) -> Option<AnyElement> {
    if made.created_skill_id.is_none() && made.drafted_skill.is_none() {
        return None;
    }
    let paint = cx.paint();
    let name = made.drafted_skill.as_ref();
    let name = name.and_then(|skill| skill["name"].as_str());
    let name = name.unwrap_or_else(|| text(&made.proposal, "title"));
    let whose = if made.published_skill_id.is_some() {
        "agents.learning.skillPublishedNote"
    } else {
        "agents.learning.skillPersonalNote"
    };
    let title = div()
        .font_weight(MEDIUM)
        .says(cx.text("agents.learning.skillCreated"));
    let made = column()
        .relative()
        .w_full()
        .mt(px(12.))
        .gap(px(4.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(8.))
        .bg(paint.surface_container_low)
        .child(title)
        .child(div().font_weight(MEDIUM).says(name.to_owned()))
        .child(caption(cx.text(whose), cx))
        .named("skill-made");
    Some(made.into_any_element())
}

impl Page for Suggestion {
    /// `notifications/suggestion/<category>/<id>`, as the notifications ask for it.
    fn go(&mut self, route: &Route, _: &mut Window, cx: &mut Context<Self>) {
        let part = |at: usize| route.part(at).unwrap_or_default().to_owned();
        self.about = About {
            category: part(2),
            id: part(3),
        };
        // A flow is all that its notification tells of, so it is unfolded.
        self.open = (self.about.category == "flow").then(|| self.about.id.clone());
        self.read(cx);
    }
    /// Whether the notification's own buttons can decide it as it stands now.
    fn waiting(&self, _: &App) -> Option<usize> {
        let found = self.found.ready()?;
        let flows = [Kind::Weekly, Kind::Approval].into_iter();
        let flows = flows.flat_map(|kind| proposals(&found.mine, kind, &self.about.id));
        Some(flows.filter(|one| is_ready(one)).count())
    }
}

impl Render for Suggestion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let said = self.said.clone().map(|said| {
            div()
                .relative()
                .pb(px(12.))
                .text_color(paint.on_surface_variant)
                .says(said)
                .named("suggestion-said")
        });
        let body = match &self.found {
            Loaded::Waiting => waiting_rows(2).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(found) => {
                let found = found.clone();
                self.draw(&found, cx).into_any_element()
            }
        };
        column()
            .relative()
            .w_full()
            .children(self.problem.clone().map(|text| problem(text, cx)))
            .children(said)
            .child(body)
            .named(format!("suggestion {}", self.about.category))
    }
}
