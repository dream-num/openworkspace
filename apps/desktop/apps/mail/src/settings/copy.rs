//! The guided copy of a whole mailbox at another server, which the workspace's import worker makes: it is prepared,
//! signed in to apart from everything else, started, looked after, and ended with what was kept for it erased.

use super::{is_stale, server::Server, wrong};
use gpui::{
    AppContext, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString, Stateful,
    Subscription, Task, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, input::InputState};
use ows_api::mail::{
    ImportPersonalCreate, ImportPersonalCreateInput, ImportPersonalEnd, ImportPersonalEndInput,
    ImportPersonalList, ImportPersonalListInput, ImportPersonalListOutput, ImportPersonalRetry,
    ImportPersonalRetryInput, ImportPersonalRun, ImportPersonalRunInput, ImportPersonalStop,
    ImportPersonalStopInput,
    import_personal_create::{Personal, SourceServer},
};
use ows_client::{CallError, new_id};
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Sides, Words, open_link,
    parts::{bare, button, column, failed, field, input, quiet, row, waiting},
    pick::choice_field,
};
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

/// How often a copy that was asked for something is looked at.
const LOOK: Duration = Duration::from_millis(1500);
/// How long an authorization in the browser is waited for, as the workspace does.
const SIGN_IN: Duration = Duration::from_secs(600);

const SIGN_IN_TO: &str = "/workspace-api/mail/import/personal/private-source";
const AUTHORIZE: &str = "/workspace-api/mail/import/authorize";

/// The way into the old mailbox, for one copy. What is typed here goes into the one call and nowhere else.
struct Login {
    name: Entity<InputState>,
    secret: Entity<InputState>,
    /// `password` or `oauth`.
    kind: &'static str,
    /// Whether a token of one's own is given instead of the way through the browser.
    by_hand: bool,
    _typed: [Subscription; 2],
}

/// What a copy is asked to do.
#[derive(Clone, Copy)]
enum Act {
    Run,
    Retry,
    Stop,
    End,
}

pub struct Copies {
    mailbox: String,
    known: Loaded<ImportPersonalListOutput>,
    server: Server,
    /// What was last asked for, under the id it was given: asked again, it is the same copy.
    asked: Option<(String, ImportPersonalCreateInput)>,
    logins: HashMap<String, Login>,
    /// The copy whose service is asked in the browser, and until when that is waited for.
    away: Option<(String, i64, Duration)>,
    /// The copy that is about to be ended.
    ends: Option<String>,
    busy: bool,
    /// What was asked for last, a copy by its id or a new one, and what went wrong with it: it is said there.
    at: Option<String>,
    problem: Option<SharedString>,
    looks: Option<Task<()>>,
    _follows: Vec<Subscription>,
}

impl Copies {
    pub fn new(mailbox: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let server = Server::new("copy", window, cx);
        let mut follows = Vec::from(server.follow(cx));
        follows.push(cx.follow(&["mail.import."], |this: &mut Self, cx| this.read(cx)));
        let this = Self {
            mailbox,
            known: Loaded::Waiting,
            server,
            asked: None,
            logins: HashMap::new(),
            away: None,
            ends: None,
            busy: false,
            at: None,
            problem: None,
            looks: None,
            _follows: follows,
        };
        this.read(cx);
        this
    }

    fn read(&self, cx: &mut Context<Self>) {
        let target = self.mailbox.clone();
        let input = ImportPersonalListInput { target };
        cx.call::<ImportPersonalList>(input, |this, answer, cx| {
            this.known.take(answer);
            this.look_on(cx);
            cx.notify();
        });
    }
    /// The worker tells the workspace nothing on its own: while a copy waits for it, it is looked at again.
    fn look_on(&mut self, cx: &mut Context<Self>) {
        let imports = self.known.ready().map(|known| &known.imports[..]);
        let imports = imports.unwrap_or_default();
        // The authorization came when its copy is another one than before.
        let still = |away: &(String, i64, Duration)| {
            let one = imports.iter().find(|one| one.id == away.0);
            one.is_some_and(|one| one.revision == away.1) && !away.2.is_zero()
        };
        self.away = self.away.take().filter(still);
        if let Some(away) = &mut self.away {
            away.2 = away.2.saturating_sub(LOOK);
        }
        let waits = self.away.is_some() || imports.iter().any(|one| one.pending.is_some());
        self.looks = waits.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOK).await;
                let _ = this.update(cx, |this, cx| this.read(cx));
            })
        });
    }

    fn took(&mut self, answer: Result<Personal, CallError>, cx: &mut Context<Self>) -> bool {
        self.busy = false;
        cx.notify();
        match answer {
            Ok(item) => {
                self.ends = None;
                // What was typed is not kept once the copy goes on.
                if item.state != "awaiting_source" || item.pending.is_some() {
                    self.logins.remove(&item.id);
                }
                if let Some(known) = self.known.ready_mut() {
                    known.imports.retain(|one| one.id != item.id);
                    known.imports.push(item);
                    known.imports.sort_by(|one, other| one.id.cmp(&other.id));
                }
                self.look_on(cx);
                true
            }
            Err(error) => {
                self.problem = Some(cx.problem(&error));
                if is_stale(&error) {
                    self.ends = None;
                    self.read(cx);
                }
                false
            }
        }
    }
    fn begin(&mut self, at: Option<&str>, cx: &mut Context<Self>) {
        self.busy = true;
        self.at = at.map(str::to_owned);
        self.problem = None;
        cx.notify();
    }

    /// Prepares the copy that the fields describe.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(written) = self.server.written(cx).filter(|_| !self.busy) else {
            return;
        };
        let mut input = ImportPersonalCreateInput {
            id: String::new(),
            source: written.address,
            target: self.mailbox.clone(),
            source_server: SourceServer {
                host: written.host,
                port: written.port,
                security: self.server.security.to_owned(),
            },
            imap_provider: self.server.given().map(|_| self.server.service.to_owned()),
        };
        let same = self.asked.take().filter(|(_, asked)| *asked == input);
        let id = same.map_or_else(new_id, |(id, _)| id);
        self.asked = Some((id.clone(), input.clone()));
        input.id = id;
        self.begin(None, cx);
        cx.call_in::<ImportPersonalCreate>(window, input, |this, answer, window, cx| {
            if this.took(answer, cx) {
                this.asked = None;
                this.server.clear(window, cx);
            }
        });
    }

    /// Signs in to the old mailbox for one copy, with what is typed.
    fn sign_in(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(login), Some(item)) = (self.logins.get(id), self.item(id)) else {
            return;
        };
        let (name, secret) = (login.name.read(cx).value(), login.secret.read(cx).value());
        if self.busy || name.trim().is_empty() || secret.is_empty() {
            return;
        }
        let kind = match item.imap_provider {
            Some(_) => "oauth",
            None => login.kind,
        };
        let input = json!({ "id": id, "revision": item.revision, "login": name.trim(),
            "authentication": kind, "credential": &*secret });
        self.begin(Some(id), cx);
        cx.work_in(
            window,
            move |api| api.post::<Personal>(SIGN_IN_TO, &input),
            move |this, answer, _, cx| {
                this.took(answer, cx);
            },
        );
    }
    /// The same between the person and the service, in their browser.
    fn authorize(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(revision) = self.item(id).map(|item| item.revision) else {
            return;
        };
        let input = json!({ "id": id, "revision": revision, "personal": true });
        let id = id.to_owned();
        self.begin(Some(&id), cx);
        cx.work_in(
            window,
            move |api| api.post::<Value>(AUTHORIZE, &input),
            move |this, answer, window, cx| {
                this.busy = false;
                let address = answer.map(|mut answer| answer["authorizationUrl"].take());
                match address {
                    Ok(address) => {
                        open_link(address.as_str().unwrap_or_default(), window, cx);
                        this.away = Some((id, revision, SIGN_IN));
                        this.look_on(cx);
                    }
                    Err(error) => this.problem = Some(cx.problem(&error)),
                }
                cx.notify();
            },
        );
    }
    fn item(&self, id: &str) -> Option<&Personal> {
        let known = self.known.ready()?;
        known.imports.iter().find(|one| one.id == id)
    }

    fn act(&mut self, act: Act, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(revision) = self.item(id).map(|item| item.revision) else {
            return;
        };
        let (id, target) = (id.to_owned(), self.mailbox.clone());
        self.begin(Some(&id), cx);
        macro_rules! ask {
            ($call:ty, $input:ident) => {
                cx.call_in::<$call>(
                    window,
                    $input {
                        id,
                        revision,
                        target,
                    },
                    |this, answer, _, cx| {
                        this.took(answer, cx);
                    },
                )
            };
        }
        match act {
            Act::Run => ask!(ImportPersonalRun, ImportPersonalRunInput),
            Act::Retry => ask!(ImportPersonalRetry, ImportPersonalRetryInput),
            Act::Stop => ask!(ImportPersonalStop, ImportPersonalStopInput),
            Act::End => ask!(ImportPersonalEnd, ImportPersonalEndInput),
        }
    }

    fn draw_form(&self, cx: &mut Context<Self>) -> Div {
        let mut fields = self
            .server
            .draw(self.busy, |this: &mut Self| &mut this.server, cx);
        if let Some(host) = self.server.given() {
            let hint = cx.text_with("mail.import.allowedHost", &[("host", host.into())]);
            fields.insert(1, quiet(hint, cx));
        }
        let prepare = button("copy-prepare")
            .disabled(self.busy || self.server.written(cx).is_none())
            .label(cx.text("mail.import.prepare"))
            .on_click(cx.listener(|this, _, window, cx| this.prepare(window, cx)))
            .named("copy-prepare");
        column()
            .gap(px(12.))
            .children(fields)
            .child(row().child(prepare))
    }

    /// How the old mailbox is signed in to: what is typed, or the way through the browser of a service that has one.
    fn draw_login(&mut self, item: &Personal, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let login = self.logins.entry(item.id.clone()).or_insert_with(|| {
            let source = item.source.clone();
            let name = cx.new(|cx| InputState::new(window, cx).default_value(source));
            let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
            let typed = [&name, &secret].map(|field| cx.observe(field, |_, _, cx| cx.notify()));
            Login {
                name,
                secret,
                kind: "password",
                by_hand: false,
                _typed: typed,
            }
        });
        let (busy, id) = (self.busy, item.id.clone());
        let (kind, by_hand) = (login.kind, login.by_hand);
        let (name, secret) = (login.name.clone(), login.secret.clone());
        let service = item.imap_provider.as_deref();
        let enough =
            !name.read(cx).value().trim().is_empty() && !secret.read(cx).value().is_empty();
        let kinds = service.is_none().then(|| {
            let kinds =
                ["password", "oauth"].map(|kind| (kind, cx.text(&format!("mail.import.{kind}"))));
            let (view, id) = (cx.entity(), id.clone());
            let kinds = choice_field("copy-kind", &kind, kinds.into(), move |kind, _, cx| {
                view.update(cx, |this, cx| {
                    if let Some(login) = this.logins.get_mut(&id) {
                        login.kind = kind;
                    }
                    cx.notify();
                });
            });
            field(cx.text("mail.import.authentication"), kinds, cx)
        });
        let words = cx.text(match service {
            Some(_) => "mail.import.oauth",
            None => "mail.import.credential",
        });
        let secret = input(&secret, cx).off(busy, cx).mask_toggle();
        let secret = div().relative().child(secret).named("copy-secret");
        let name = div().relative().child(input(&name, cx).off(busy, cx));
        let test = {
            let id = id.clone();
            button("copy-test")
                .disabled(busy || !enough)
                .label(cx.text("mail.import.test"))
                .on_click(cx.listener(move |this, _, window, cx| this.sign_in(&id, window, cx)))
                .named("copy-test")
        };
        let typed = column()
            .gap(px(12.))
            .child(field(
                cx.text("mail.import.login"),
                name.named("copy-login"),
                cx,
            ))
            .children(kinds)
            .child(field(words, secret, cx))
            .child(row().child(test));
        let Some((service, known)) = service.zip(service.and_then(of_service)) else {
            return typed;
        };
        let given = [("host", known.host.into()), ("scope", known.scope.into())];
        let guide = bare(button("copy-guide"), cx)
            // Its words stand under the button when the line breaks.
            .px(px(4.))
            .ms(px(-4.))
            .label(cx.text("mail.import.imapGuide"))
            .on_click(|_, window, cx| open_link(known.guide, window, cx))
            .named("copy-guide");
        let named = [(
            "service",
            cx.text(&format!("mail.add.{service}")).to_string().into(),
        )];
        let away = self.away.as_ref().is_some_and(|away| away.0 == id);
        let words = cx.text_with("mail.import.authorize", &named);
        let authorize = {
            let id = id.clone();
            button("copy-authorize")
                .disabled(busy)
                .accessibility_label(words.clone())
                .child(
                    row()
                        .gap(px(8.))
                        .child(crate::add::brands::mark(service, 16.))
                        .says(words),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.authorize(&id, window, cx)))
                .named("copy-authorize")
        };
        let words = cx.text("mail.import.manualToken");
        let turn = crate::fold("copy-by-hand", words, by_hand, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(login) = this.logins.get_mut(&id) {
                    login.by_hand = !login.by_hand;
                }
                cx.notify();
            }))
            .named("copy-by-hand");
        column()
            .gap(px(12.))
            .child(quiet(cx.text_with("mail.import.providerToken", &given), cx))
            .child(row().flex_wrap().gap(px(12.)).child(authorize).child(guide))
            .children(away.then(|| quiet(cx.text("mail.import.inBrowser"), cx).named("copy-away")))
            .child(row().child(turn))
            .children(by_hand.then_some(typed))
    }

    fn draw_counts(item: &Personal, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let line = |cells: [SharedString; 6], name: Option<String>| {
            let mut cells = cells.into_iter();
            let folder = cells.next().unwrap_or_default();
            let line = row()
                .gap(px(8.))
                .py(px(6.))
                .child(div().flex_1().min_w_0().child(ows_ui::cut::cut(folder)))
                .children(cells.map(|cell| div().flex_none().w(px(60.)).text_end().child(cell)));
            match name {
                Some(name) => line.relative().named(name),
                None => line.items_end().text_color(paint.on_surface_variant),
            }
        };
        let heads = [
            "folder",
            "sourceCount",
            "targetCount",
            "copied",
            "skipped",
            "failed",
        ];
        let heads = heads.map(|head| cx.text(&format!("mail.import.{head}")));
        let folders = item.folders.iter().map(|one| {
            let counts = [one.source, one.target, one.copied, one.skipped, one.failed];
            let [source, target, copied, skipped, failed] =
                counts.map(|count| SharedString::from(count.to_string()));
            let cells = [
                one.folder.clone().into(),
                source,
                target,
                copied,
                skipped,
                failed,
            ];
            line(cells, Some(format!("copied {} {}", item.state, one.folder)))
                .border_t_1()
                .border_color(paint.outline_variant)
        });
        let folders: Vec<_> = folders.collect();
        (!folders.is_empty()).then(|| {
            column()
                .text_size(px(12.))
                .line_height(px(16.))
                .child(line(heads, None))
                .children(folders)
        })
    }

    fn draw_import(
        &mut self,
        item: &Personal,
        can_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let mut states = vec![cx.text(&format!("mail.import.state.{}", item.state))];
        let pending = item.pending.as_deref();
        states.extend(pending.map(|pending| cx.text(&format!("mail.import.pending.{pending}"))));
        let reason = item.reason.as_deref();
        states.extend(reason.map(|reason| cx.text(&format!("mail.import.reason.{reason}"))));
        let again = item.state == "awaiting_source" || reason == Some("reconnect");
        let signs_in = can_start && item.private_source == Some(true) && again;
        let login = signs_in.then(|| self.draw_login(item, window, cx));
        let failures = item.failures.iter().map(|failure| {
            let given = [
                ("folder", (&failure.folder).into()),
                ("uid", failure.uid.into()),
                ("size", failure.size.into()),
                (
                    "reason",
                    cx.text(&format!("mail.import.reason.{}", failure.reason))
                        .to_string()
                        .into(),
                ),
            ];
            quiet(cx.text_with("mail.import.failure", &given), cx)
        });
        let failures: Vec<_> = failures.collect();
        let starts = can_start && pending.is_none();
        let runs = matches!(pending, Some("run" | "retry"));
        let first = item.state == "ready";
        let acts = [
            (
                "copy-run",
                if first {
                    "mail.import.start"
                } else {
                    "mail.import.again"
                },
                Act::Run,
                starts && item.state != "awaiting_source",
            ),
            (
                "copy-retry",
                "mail.import.retry",
                Act::Retry,
                starts && !item.failures.is_empty(),
            ),
            ("copy-stop", "mail.import.stop", Act::Stop, runs),
            (
                "copy-end",
                "mail.import.end",
                Act::End,
                pending != Some("end"),
            ),
        ];
        let ended = item.state == "ended";
        let acts = acts.into_iter().filter(|act| act.3 && !ended);
        let acts = acts.map(|(name, words, act, _)| {
            let id = item.id.clone();
            button(name)
                .disabled(self.busy)
                .label(cx.text(words))
                .on_click(cx.listener(move |this, _, window, cx| match act {
                    Act::End => {
                        this.ends = Some(id.clone());
                        cx.notify();
                    }
                    act => this.act(act, &id, window, cx),
                }))
                .named(name)
        });
        let acts: Vec<_> = acts.collect();
        let here = self.at.as_deref() == Some(&*item.id);
        let problem = wrong(self.problem.clone().filter(|_| here), cx);
        let asks = self.ends.as_deref() == Some(&*item.id);
        let ends = asks.then(|| {
            let id = item.id.clone();
            let erase = button("copy-erase")
                .disabled(self.busy)
                .label(cx.text("mail.import.erase"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(Act::End, &id, window, cx);
                }))
                .named("copy-erase");
            let cancel = button("copy-stay")
                .disabled(self.busy)
                .label(cx.text("mail.import.cancel"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.ends = None;
                    cx.notify();
                }))
                .named("copy-stay");
            column()
                .gap(px(8.))
                .says(cx.text("mail.import.eraseHelp"))
                .child(row().flex_wrap().gap(px(8.)).child(erase).child(cancel))
        });
        let name = format!("{} \u{2192} {}", item.source, item.target);
        column()
            // Each copy has the same buttons: their names are told apart by it.
            .id(SharedString::from(item.id.clone()))
            .relative()
            .gap(px(10.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(
                div()
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ows_ui::cut::cut(name)),
            )
            .child(quiet(states.join(" \u{b7} "), cx))
            .children(login)
            .children(problem)
            .children(Self::draw_counts(item, cx))
            .children(failures)
            .when(!acts.is_empty(), |one| {
                one.child(row().flex_wrap().gap(px(8.)).children(acts))
            })
            .children(ends)
            .named(format!("copy {}", pending.unwrap_or(&item.state)))
    }
}

/// What a service that is known asks of a program that reads its mail: `importImapProviders` of
/// platform/core/src/mail-import.ts.
struct Service {
    host: &'static str,
    scope: &'static str,
    guide: &'static str,
}
fn of_service(name: &str) -> Option<&'static Service> {
    match name {
        "gmail" => Some(&Service {
            host: "imap.gmail.com",
            scope: "https://mail.google.com/",
            guide: "https://developers.google.com/workspace/gmail/imap/xoauth2-protocol",
        }),
        "microsoft" => Some(&Service {
            host: "outlook.office365.com",
            scope: "https://outlook.office.com/IMAP.AccessAsUser.All",
            guide: "https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth",
        }),
        _ => None,
    }
}

impl Render for Copies {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let known = match &self.known {
            Loaded::Waiting => return column().child(waiting(cx)),
            Loaded::Failed(error) => {
                let again = cx.listener(|this: &mut Self, _, _, cx| this.read(cx));
                return column().child(failed(error, again, cx));
            }
            Loaded::Ready(known) => known.clone(),
        };
        let start = if known.can_start {
            self.draw_form(cx)
        } else {
            quiet(cx.text("mail.import.personalUnavailable"), cx).named("copy-shut")
        };
        // What has ended stands below what still waits for somebody.
        let (ended, open): (Vec<_>, Vec<_>) =
            known.imports.iter().partition(|one| one.state == "ended");
        let imports: Vec<_> = open
            .into_iter()
            .chain(ended)
            .map(|item| self.draw_import(item, known.can_start, window, cx))
            .collect();
        column()
            .gap(px(12.))
            .child(start)
            .children(wrong(
                self.problem.clone().filter(|_| self.at.is_none()),
                cx,
            ))
            .children(imports)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a service asks of a program, and where, is the page's.
    #[test]
    fn the_services_are_the_pages() {
        let page = ows_page::flat(include_str!(
            "../../../../../../platform/core/src/mail-import.ts"
        ));
        for name in ["gmail", "microsoft"] {
            let known = of_service(name).unwrap();
            let line = format!(
                "{name}: {{ host: \"{}\", scope: \"{}\", guide: \"{}\" }}",
                known.host, known.scope, known.guide
            );
            assert!(page.contains(&line), "{line}");
        }
        assert!(of_service("imap").is_none());
        assert!(page.contains(AUTHORIZE) && page.contains(SIGN_IN_TO));
    }
}
