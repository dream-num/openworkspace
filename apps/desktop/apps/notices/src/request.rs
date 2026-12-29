//! One request: who asks, what exactly will be done, who decides and until when; and the decision, or taking it back.
//! The page's is `modules/identity/client/RequestsPage.tsx`.

use crate::{
    asked::{
        self, APPROVAL, FILE, administration, asks_first, decider, definition, highlights, is,
        moves, reply, unseen,
    },
    notice,
    preview::{Fact, definition_preview, facts, preview},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, SharedString, Subscription, Task, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{Textarea, TextareaState},
    scroll::ScrollableElement,
};
use ows_api::{
    approvals::{HubList, HubListInput},
    contacts::{AddressbookResolve, AddressbookResolveInput},
    workspace::{
        RequestCancel, RequestCancelInput, RequestDecide, RequestDecideInput, RequestGet,
        RequestGetInput, request_list::Request,
    },
};
use ows_ui::{
    CallError, Calls, Loaded, Named, Off, Paints, Route, Sides, When, Words, Workspace, open,
    open_link,
    parts::{
        Ask, Waits, button, card, column, empty, failed, glyph, heading, icon_button, main_head,
        quiet, row, symbol, toast_with, waiting_rows,
    },
    people::{self, Owner},
    pieces::{ground, page},
    who::{self, Card},
    workspace::open_in_browser,
};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

/// How long a reason may be, as the server has it.
const REASON: usize = 1000;

pub struct One {
    id: String,
    shown: Loaded<Request>,
    /// The names of the guests, whom a request holds by their ids.
    names: HashMap<String, String>,
    /// The names of the attached files this person may see. A request names them by their ids alone, for not everyone
    /// who decides may know what they are called.
    files: HashMap<String, Option<String>>,
    /// The pictures of those who ask and decide, whom a request names without one.
    pictures: HashMap<String, Option<String>>,
    /// It is not there, or not for this person.
    missing: bool,
    /// Whether the field for a reason is open.
    explaining: bool,
    reason: Entity<TextareaState>,
    busy: bool,
    problem: Option<SharedString>,
    focus: FocusHandle,
    /// Asks again while who decides may change without a word of it.
    again: Option<Task<()>>,
    _heard: Subscription,
}
impl Focusable for One {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Decision {
    Approve,
    Decline,
}

/// Who asks, as they are shown everywhere: a person who can be opened, an agent by its face, or a program.
pub fn asker(request: &Request, picture: Option<String>, size: f32, cx: &App) -> Div {
    let asker = &request.asker;
    let line = row().gap(px(8.)).min_w_0();
    if request.app.is_none() && asker.kind == "person" {
        let card = Card::person(&asker.id, &asker.name).picture(picture);
        return line.child(who::chip("asker", card, 24., cx));
    }
    let face = asker.face.as_ref().map(|face| people::Face {
        shape: face.shape.clone(),
        color: face.color.clone(),
        eyes: face.eyes.clone(),
    });
    // An agent of the organization asks as a service of it, by its own face.
    let whole = asker.kind == "service" && face.is_some();
    let waits = match request.state.as_str() {
        "waiting" => "waiting",
        _ => "idle",
    };
    let face: AnyElement = if request.app.is_none() && (whole || asker.kind == "agent") {
        people::agent(&asker.id, asker.name.clone(), face, waits, size)
            .owned(whole.then_some(Owner::Organization))
            .into_any_element()
    } else {
        notice::mark("app-agent", size, cx).into_any_element()
    };
    line.child(face).map(|line| {
        let who = asked::who(request).to_owned();
        if size < 20. {
            line.child(quiet(who, cx).flex_none())
        } else {
            line.says(who)
        }
    })
}

/// The title of one of the page's cards.
pub fn card_title(text: SharedString) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .says(text)
}

/// Where a request stands, and how many of its approvals are in.
pub fn state(request: &Request, cx: &App) -> Div {
    let paint = cx.paint();
    let (icon, ink) = match request.state.as_str() {
        "approved" => ("check_circle", paint.primary),
        "waiting" | "lapsed" => ("schedule", paint.on_surface_variant),
        _ => ("close", paint.on_surface_variant),
    };
    let required = request.required_approvals.unwrap_or(1);
    row()
        .flex_wrap()
        .gap(px(6.))
        .child(
            row()
                .relative()
                .gap(px(4.))
                .text_size(px(13.))
                .text_color(ink)
                .child(symbol(icon).size(px(16.)))
                .child(asked::state(cx.language(), request))
                .named(format!("state {}", request.state)),
        )
        .children((required > 1).then(|| {
            let approved = request.approvals.as_ref().map_or(0, Vec::len);
            let given = [("approved", approved.into()), ("required", required.into())];
            notice::note(cx.text_with("notices.request.quorumProgress", &given), cx)
        }))
}

impl One {
    pub fn new(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("notices.request.reason");
        let reason = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder(hint)
        });
        let kinds = &["workspace.request.", "automation.flow.taskownerchanged"];
        let heard = cx.follow(kinds, |this, cx| {
            // It is read again without a window, and leads elsewhere only when it is opened.
            this.read(None, cx);
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut this = Self {
            id,
            shown: Loaded::Waiting,
            names: HashMap::new(),
            files: HashMap::new(),
            pictures: HashMap::new(),
            missing: false,
            explaining: false,
            reason,
            busy: false,
            problem: None,
            focus,
            again: None,
            _heard: heard,
        };
        this.read(Some(window), cx);
        this
    }

    fn read(&mut self, window: Option<&Window>, cx: &mut Context<Self>) {
        let input = RequestGetInput {
            id: self.id.clone(),
        };
        let Some(window) = window else {
            let id = self.id.clone();
            return cx.read::<RequestGet>(&id, input, Self::heard);
        };
        let own = format!("/#/requests/{}", ows_ui::route::encode(&self.id));
        cx.call_in::<RequestGet>(window, input, move |this, answer, window, cx| {
            // Some are decided where they came from.
            let elsewhere = answer.as_ref().ok().map(|request| request.link.clone());
            let elsewhere = elsewhere.filter(|link| link.starts_with("/#/") && *link != own);
            match elsewhere {
                Some(link) => open_link(&link, window, cx),
                None => this.heard(answer, cx),
            }
        });
    }
    fn heard(&mut self, answer: Result<Request, CallError>, cx: &mut Context<Self>) {
        self.missing = answer
            .as_ref()
            .is_err_and(|error| error.code() == "not_found");
        if self.missing {
            self.shown = Loaded::Waiting;
        }
        self.shown.take(answer);
        self.name_guests(cx);
        self.name_files(cx);
        let moves = self.shown.ready().is_some_and(moves);
        self.again = moves.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let _ = this.update(cx, |this: &mut Self, cx| this.read(None, cx));
            })
        });
        cx.notify();
    }

    fn name_guests(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown.ready().and_then(|it| it.shown.as_ref());
        let guests = shown.and_then(|shown| shown.guests.as_ref());
        let unknown = guests.into_iter().flatten().filter(|guest| {
            // An address says who it is.
            !guest.contains('@') && !self.names.contains_key(*guest)
        });
        let mut unknown: Vec<_> = unknown.cloned().collect();
        if let Some(request) = self.shown.ready() {
            let asker = Some(&request.asker).filter(|asker| asker.kind == "person");
            let votes = request.approvals.iter().flatten().map(|vote| &vote.id);
            let people = asker.map(|asker| &asker.id).into_iter().chain(votes);
            let unseen = people.filter(|id| !self.pictures.contains_key(*id));
            let unseen: Vec<_> = unseen.cloned().collect();
            // Asked once for each, also where nothing is known.
            let asked = unseen.iter().map(|id| (id.clone(), None));
            self.pictures.extend(asked);
            unknown.extend(unseen);
        }
        if unknown.is_empty() {
            return;
        }
        let input = AddressbookResolveInput {
            ids: Some(unknown),
            emails: None,
        };
        cx.call::<AddressbookResolve>(input, |this, answer, _| {
            let found = answer.map(|answer| answer.entries).unwrap_or_default();
            for one in found {
                this.pictures.insert(one.id.clone(), one.picture);
                this.names.insert(one.id, one.name);
            }
        });
    }
    fn name_files(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown.ready().and_then(|it| it.shown.as_ref());
        let files = shown
            .into_iter()
            .flat_map(|it| it.attachments.iter().flatten());
        let nameless =
            files.filter(|file| file.name.is_none() && !self.files.contains_key(&file.id));
        let nameless: Vec<_> = nameless.map(|file| file.id.clone()).collect();
        for id in nameless {
            let path = format!("/workspace-api/files/{}", ows_ui::route::encode(&id));
            cx.work(
                move |api| api.get::<Value>(&path),
                move |this, answer, cx| {
                    let name = answer
                        .ok()
                        .and_then(|file| file["name"].as_str().map(str::to_owned));
                    this.files.insert(id, name);
                    cx.notify();
                },
            );
        }
    }
    fn picture(&self, id: &str) -> Option<String> {
        self.pictures.get(id).cloned().flatten()
    }
    /// The request with the names of its guests and its files, as far as they are known.
    fn named(&self, request: &Request) -> Request {
        let mut request = request.clone();
        let guests = request.shown.iter_mut().flat_map(|it| &mut it.guests);
        for guest in guests.flatten() {
            if let Some(name) = self.names.get(guest) {
                *guest = name.clone();
            }
        }
        let files = request.shown.iter_mut().flat_map(|it| &mut it.attachments);
        for file in files.flatten().filter(|file| file.name.is_none()) {
            file.name = self.files.get(&file.id).cloned().flatten();
        }
        request
    }

    fn answered(
        &mut self,
        answer: Result<Request, CallError>,
        decided: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match answer {
            Ok(request) => {
                let goes_on = decided && (asks_first(&request) || definition(&request));
                self.heard(Ok(request), cx);
                if goes_on {
                    self.look_for_next(window, cx);
                }
            }
            Err(error) if error.code() == "not_found" => self.heard(Err(error), cx),
            // A refusal says why in words a person can act on.
            Err(CallError::Refused(refused)) => self.problem = Some(refused.message.into()),
            Err(CallError::Offline) => self.problem = Some(cx.problem(&CallError::Offline)),
            Err(_) => self.problem = Some(cx.text("notices.request.actionFailed")),
        }
        cx.notify();
    }
    fn decide(&mut self, decision: Decision, window: &Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        (self.busy, self.problem) = (true, None);
        let reason = self.reason.read(cx).value().trim().to_owned();
        let says = decision == Decision::Decline && !reason.is_empty();
        let input = RequestDecideInput {
            id: self.id.clone(),
            decision: match decision {
                Decision::Approve => "approve",
                Decision::Decline => "decline",
            }
            .into(),
            reason: says.then_some(reason),
            ..Default::default()
        };
        cx.call_in::<RequestDecide>(window, input, |this, answer, window, cx| {
            this.answered(answer, true, window, cx);
        });
        cx.notify();
    }
    fn take_back(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        (self.busy, self.problem) = (true, None);
        let input = RequestCancelInput {
            id: self.id.clone(),
        };
        cx.call_in::<RequestCancel>(window, input, |this, answer, window, cx| {
            this.answered(answer, false, window, cx);
        });
        cx.notify();
    }
    /// Whoever approves one thing after another is led to the next.
    fn look_for_next(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !Workspace::of(cx).has("approvals") {
            return;
        }
        let input = HubListInput {
            view: Some("awaiting_me".into()),
            state: Some("pending".into()),
            ..Default::default()
        };
        let this = self.id.clone();
        cx.call_in::<HubList>(window, input, move |_, answer, window, cx| {
            let items = answer.map(|answer| answer.items).unwrap_or_default();
            if let Some(link) = items.iter().find_map(|item| next_link(item, &this)) {
                let text = cx.text("notices.request.saved");
                let label = cx.text("notices.request.next");
                toast_with(
                    text,
                    label,
                    move |window, cx| open_link(&link, window, cx),
                    window,
                    cx,
                );
            }
        });
    }

    /// Asks once more before what locks a file or moves an approval on.
    fn choose(&mut self, decision: Decision, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = self.shown.ready().filter(|request| request.may_decide) else {
            return;
        };
        if !asks_first(request) {
            return self.decide(decision, window, cx);
        }
        let (title, action) = match decision {
            Decision::Approve => ("approveTitle", "confirmApprove"),
            Decision::Decline => ("declineTitle", "confirmDecline"),
        };
        let name = request.resource.as_ref().and_then(|it| it.name.clone());
        let name = name.or_else(|| request.description.clone());
        let name = name.map(SharedString::from);
        let name = name.unwrap_or_else(|| asked::title(cx.language(), request));
        let version = request.shown.as_ref();
        let version = version.and_then(|shown| shown.target_version.clone());
        let version = version.map(|version| {
            let label = cx.text("notices.request.file.version");
            format!("{label} \u{b7} {version}")
        });
        let reason = self.reason.read(cx).value().trim().to_owned();
        let reason = (decision == Decision::Decline && !reason.is_empty()).then_some(reason);
        let this = cx.entity();
        let text = |id: &str| cx.text(&format!("notices.request.file.{id}"));
        Ask::new(text(title), text(action)).width(440.).open(
            move |_, cx| {
                column()
                    .gap(px(6.))
                    .child(div().font_weight(ows_ui::MEDIUM).says(name.clone()))
                    .children(version.clone().map(|version| quiet(version, cx)))
                    .children(reason.clone().map(|reason| div().says(reason)))
                    .into_any_element()
            },
            move |window, cx| {
                this.update(cx, |this, cx| this.decide(decision, window, cx));
                true
            },
            window,
            cx,
        );
    }
    fn back(&self, window: &mut Window, cx: &mut App) {
        let ruled = self.shown.ready().is_some_and(definition);
        let route = if ruled && Workspace::of(cx).has("approvals") {
            Route::of(["approvals"])
        } else {
            Route::of(["requests"])
        };
        open(route, window, cx);
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            if std::mem::take(&mut self.explaining) {
                self.focus.focus(window, cx);
                return cx.notify();
            }
            self.back(window, cx);
        }
    }

    fn decision(&self, request: &Request, cx: &mut Context<Self>) -> Div {
        let language = cx.language();
        // Where the words are missing, nothing is said about them either.
        let lost = reply(request) == Some(None)
            || highlights(request) == Some(None)
            || (definition(request) && request.input.is_none());
        let explains = !lost;
        let label = cx.text("notices.request.addReason");
        let field = self.explaining.then(|| {
            column()
                .gap(px(4.))
                .child(quiet(cx.text("notices.request.reason"), cx))
                .child(
                    div()
                        .relative()
                        .child(Textarea::new(&self.reason).off(self.busy, cx))
                        .named("reason"),
                )
        });
        let long = self.reason.read(cx).value().chars().count() > REASON;
        let long = long.then(|| {
            let given = [("count", REASON.into())];
            div()
                .text_color(cx.paint().error)
                .says(cx.text_with("notices.request.reasonLong", &given))
        });
        let blocked = self.busy || long.is_some();
        let elsewhere = administration(request).then(|| Route::of(["requests", &request.id]));
        let mark = if elsewhere.is_some() {
            "open_in_new"
        } else {
            "check"
        };
        card(cx)
            .p(px(16.))
            .gap(px(12.))
            .child(card_title(cx.text("notices.request.decision")))
            .child(div().child(asked::effect(language, request)))
            .children(field)
            .children(long)
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children((explains && !self.explaining).then(|| {
                        button("add-reason")
                            .ghost()
                            .icon(glyph("chat"))
                            .label(label)
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.explaining = true;
                                this.reason.focus_handle(cx).focus(window, cx);
                                cx.notify();
                            }))
                            .named("add-reason")
                    }))
                    .child(div().flex_1())
                    .child(
                        button("decline")
                            .label(cx.text("notices.request.decline"))
                            .disabled(blocked)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.choose(Decision::Decline, window, cx);
                            }))
                            .named("decline"),
                    )
                    .child(
                        button("approve")
                            .primary()
                            .icon(glyph(mark))
                            .label(asked::approve(language, request))
                            .waits(blocked || unseen(request), cx)
                            .on_click(cx.listener(move |this, _, window, cx| match &elsewhere {
                                Some(page) => open_in_browser(page, cx),
                                None => this.choose(Decision::Approve, window, cx),
                            }))
                            .named("approve"),
                    ),
            )
            .relative()
            .named("decision")
    }

    fn quorum(&self, request: &Request, cx: &App) -> Option<Div> {
        (request.required_approvals.unwrap_or(1) > 1).then(|| {
            let votes = request.approvals.iter().flatten();
            let votes = votes.map(|vote| {
                row()
                    .gap(px(6.))
                    .child(
                        symbol("check")
                            .size(px(14.))
                            .flex_none()
                            .text_color(cx.paint().success),
                    )
                    .child(who::chip(
                        SharedString::from(format!("vote {}", vote.id)),
                        Card::person(&vote.id, &vote.name).picture(self.picture(&vote.id)),
                        20.,
                        cx,
                    ))
                    .children(vote.reason.clone().map(|reason| quiet(reason, cx)))
            });
            let votes: Vec<_> = votes.collect();
            let none = votes
                .is_empty()
                .then(|| quiet(cx.text("notices.request.quorumNone"), cx));
            column()
                .gap(px(6.))
                .child(quiet(cx.text("notices.request.quorumApprovedBy"), cx))
                .children(votes)
                .children(none)
        })
    }

    fn draw(&self, request: &Request, cx: &mut Context<Self>) -> Div {
        let language = cx.language();
        let paint = cx.paint();
        let about = if definition(request) {
            definition_preview(request, cx).into_any_element()
        } else {
            preview(&self.named(request), cx)
        };
        let declined = request.reason.as_ref();
        let declined = declined.filter(|_| request.state == "declined");
        page(808.)
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::BOLD)
                    .child(asked::title(language, request)),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(quiet(cx.text("notices.request.from"), cx))
                    .child(
                        asker(request, self.picture(&request.asker.id), 24., cx)
                            .relative()
                            .named("asker"),
                    )
                    .child(div().flex_1())
                    .child(state(request, cx)),
            )
            .children(declined.map(|reason| {
                div()
                    .relative()
                    .text_color(paint.on_surface_variant)
                    .says(reason.clone())
                    .named("declined-because")
            }))
            .child(card(cx).p(px(16.)).gap(px(16.)).child(about))
            .children(self.quorum(request, cx))
            .children(self.problem.clone().map(|problem| {
                div()
                    .relative()
                    .text_color(paint.error)
                    .says(problem)
                    .named("problem")
            }))
            .children(request.may_decide.then(|| self.decision(request, cx)))
            .children(
                (!request.may_decide && request.state == "waiting").then(|| {
                    row().child(
                        button("take-back")
                            .label(cx.text("notices.request.cancel"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, window, cx| this.take_back(window, cx)))
                            .named("take-back"),
                    )
                }),
            )
            .children(facts(details(request, cx), cx).map(|facts| {
                card(cx)
                    .gap(px(12.))
                    .p(px(16.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(symbol("admin_panel_settings").size(px(18.)))
                            .child(card_title(cx.text("notices.request.details"))),
                    )
                    .child(facts)
            }))
    }
}

/// Who it is for, who decides and until when, and by which rule it is asked at all.
fn details(request: &Request, cx: &App) -> Vec<Fact> {
    let language = cx.language();
    let mut rows: Vec<Fact> = vec![];
    let label = |id: &str| cx.text(&format!("notices.request.{id}"));
    if request.app.is_some() {
        let asker = &request.asker;
        let shown = if asker.kind == "person" {
            let card = Card::person(&asker.id, &asker.name);
            who::chip("for", card, 24., cx).into_any_element()
        } else {
            asker.name.clone().into_any_element()
        };
        rows.push((label("fact.for"), shown));
    }
    let mut put = |id: &str, value: SharedString| rows.push((label(id), value.into_any_element()));
    // The id of a file whose name is not to be known tells a person nothing. That of a definition is its name.
    let word = request.resource.as_ref().filter(|_| definition(request));
    if let Some(word) = word {
        put("fact.resource", word.id.clone().into());
    }
    if definition(request) {
        let version = request.input.as_ref().map(|input| input["version"].clone());
        if let Some(version) = version.filter(|version| !version.is_null()) {
            let version = version
                .as_str()
                .map_or_else(|| version.to_string(), str::to_owned);
            let given = [("version", version.into())];
            put(
                "definition.version",
                cx.text_with("notices.request.definition.base", &given),
            );
        }
    }
    if request.state == "waiting" {
        let who: Vec<_> = request
            .deciders
            .iter()
            .map(|one| decider(language, one).to_string())
            .collect();
        put("fact.deciders", who.join(", ").into());
        put("fact.until", cx.long(request.expires_at as i64));
    }
    if let Some(by) = &request.decided_by {
        let at = request.decided_at;
        let at = at.map(|at| format!("\u{b7} {}", cx.long(at as i64)));
        let who = who::chip("decided", Card::person(&by.id, &by.name), 24., cx);
        let shown = row().flex_wrap().gap_x(px(4.)).child(who).children(at);
        rows.push((label("fact.decidedBy"), shown.into_any_element()));
    }
    let mut put = |id: &str, value: SharedString| rows.push((label(id), value.into_any_element()));
    if request.system_message.as_deref() == Some("organizationReview") {
        let why = cx.text("notices.request.organizationReview");
        put("fact.review", why);
    }
    if let Some(rule) = &request.rule {
        let name = rule.key.strip_prefix("copilot.").unwrap_or(&rule.key);
        let name = language.text_if(&format!("notices.rule.{name}"));
        let name = name.unwrap_or_else(|| rule.key.clone().into());
        let given = [
            ("rule", name.as_ref().into()),
            ("level", (&rule.level).into()),
        ];
        put(
            "fact.rule",
            cx.text_with("notices.request.fact.ruleLevel", &given),
        );
    }
    rows
}

/// Where another approval that waits for the person is decided, out of what the Approvals app lists.
fn next_link(item: &Value, this: &str) -> Option<String> {
    let text = |name: &str| item[name].as_str();
    let same = ["id", "subjectRefId", "ap3RequestId"]
        .iter()
        .any(|name| text(name) == Some(this));
    if same || item["canDecide"] != true {
        return None;
    }
    match (text("kind")?, text("ap3RequestId")) {
        ("template" | "file", Some(request)) => {
            Some(format!("/#/requests/{}", ows_ui::route::encode(request)))
        }
        _ => crate::words::safe(text("link")).map(str::to_owned),
    }
}

impl Render for One {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.missing {
            empty("lock", cx.text("notices.request.missing"), None, cx)
                .relative()
                .named("missing")
                .into_any_element()
        } else {
            match &self.shown {
                Loaded::Waiting => waiting_rows(6).into_any_element(),
                Loaded::Failed(error) => {
                    let again = cx.listener(|this, _, window, cx| this.read(Some(window), cx));
                    failed(error, again, cx).into_any_element()
                }
                Loaded::Ready(request) => {
                    let request = request.clone();
                    div()
                        .id("request")
                        .relative()
                        .size_full()
                        .overflow_y_scrollbar()
                        .child(self.draw(&request, cx))
                        .named("request")
                        .into_any_element()
                }
            }
        };
        let approvals = self.shown.ready().is_some_and(definition);
        let back = if approvals && Workspace::of(cx).has("approvals") {
            "notices.request.definition.back"
        } else {
            "notices.request.all"
        };
        column()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                main_head(cx)
                    .child(
                        icon_button("back", "arrow_back", cx.text(back))
                            .on_click(cx.listener(|this, _, window, cx| this.back(window, cx)))
                            .named("back"),
                    )
                    .child(heading(cx.text(back))),
            )
            .child(ground(cx).child(div().size_full().child(content)))
    }
}

/// The app a request belongs to, whose mark stands on its row.
pub fn app(request: &Request) -> &'static str {
    let act = request.capability.as_deref().unwrap_or_default();
    if request.kind == "access" || is(request, FILE) {
        "drive"
    } else if is(request, APPROVAL) {
        "approvals"
    } else if act.starts_with("calendar.") {
        "calendar"
    } else if act.starts_with("mail.") {
        "mail"
    } else if request.kind == "plan" {
        "projects"
    } else {
        "copilot"
    }
}

#[cfg(test)]
mod tests {
    use super::next_link;
    use serde_json::json;

    #[test]
    fn the_next_approval_is_another_one() {
        let item = |id: &str, kind: &str, decides: bool| {
            json!({ "id": id, "kind": kind, "canDecide": decides, "ap3RequestId": "r2",
                "link": "/#/approvals/a9" })
        };
        let next = |item| next_link(&item, "r1");
        assert_eq!(next(item("r1", "template", true)), None);
        assert_eq!(next(item("a", "template", false)), None);
        assert_eq!(
            next(item("a", "template", true)).as_deref(),
            Some("/#/requests/r2")
        );
        assert_eq!(
            next(item("a", "other", true)).as_deref(),
            Some("/#/approvals/a9")
        );
    }
}
