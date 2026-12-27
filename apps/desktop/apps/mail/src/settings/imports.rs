//! Old mail that is brought in, from another mail server or from a file.

use super::{room, wrong};
use crate::known::Job;
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputState, TextareaState},
    scroll::ScrollableElement,
};
use ows_api::mail::{
    ImportPersonalJobCancel, ImportPersonalJobCancelInput, ImportPersonalJobList,
    ImportPersonalJobListInput, ImportPersonalJobListOutput, ImportPersonalJobStart,
    ImportPersonalJobStartInput,
};
use ows_ui::{
    Calls, Loaded, Named, Off, Paints, Route, Words, files,
    parts::{banner, button, chip, column, failed, field, glyph, input, quiet, row, waiting},
    pick::choice_field,
    workspace::open_in_browser,
};
use std::path::PathBuf;

/// The mail services whose server is known, with it. Every one of them is reached at 993 over TLS.
const SERVICES: [(&str, &str, &str); 3] = [
    ("imap", "mail.import.customImap", ""),
    ("gmail", "mail.add.gmail", "imap.gmail.com"),
    ("microsoft", "mail.add.microsoft", "outlook.office365.com"),
];
/// The usual port of each kind of connection.
fn usual_port(security: &str) -> &'static str {
    if security == "tls" { "993" } else { "143" }
}

/// As much of a file as one request carries.
const MOST: u64 = 20 * 1024 * 1024;

pub struct Imports {
    mailbox: String,
    known: Loaded<ImportPersonalJobListOutput>,
    /// `imap`, `mbox` or `eml`.
    kind: &'static str,
    service: &'static str,
    security: &'static str,
    address: Entity<InputState>,
    host: Entity<InputState>,
    port: Entity<InputState>,
    password: Entity<InputState>,
    folder: Entity<InputState>,
    pasted: Entity<TextareaState>,
    /// The file that is chosen, with what it holds.
    file: Option<(String, String)>,
    busy: bool,
    said: Option<SharedString>,
    problem: Option<SharedString>,
    _follows: gpui::Subscription,
    _typed: Vec<gpui::Subscription>,
}
impl Imports {
    pub fn new(mailbox: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut line = |value: &str, secret: bool| {
            let value = value.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(secret)
                    .default_value(value)
            })
        };
        let (address, host) = (line("", false), line("", false));
        let (port, password) = (line("993", false), line("", true));
        let pasted = cx.new(|cx| TextareaState::new(window, cx));
        // The button waits until the fields say enough.
        let typed = [&address, &host, &port, &password]
            .map(|field| cx.observe(field, |_, _, cx| cx.notify()));
        let mut typed = Vec::from(typed);
        typed.push(cx.observe(&pasted, |_, _, cx| cx.notify()));
        let this = Self {
            mailbox,
            known: Loaded::Waiting,
            kind: "imap",
            service: "imap",
            security: "tls",
            address,
            host,
            port,
            password,
            folder: cx.new(|cx| InputState::new(window, cx).default_value("INBOX")),
            pasted,
            file: None,
            busy: false,
            said: None,
            problem: None,
            _follows: cx.follow(&["mail.import."], |this, cx| this.read(cx)),
            _typed: typed,
        };
        this.read(cx);
        this
    }
    fn read(&self, cx: &mut Context<Self>) {
        cx.call::<ImportPersonalJobList>(ImportPersonalJobListInput {}, |this, answer, cx| {
            this.known.take(answer);
            cx.notify();
        });
    }
    fn choose(&mut self, paths: Vec<PathBuf>, _: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if path.metadata().is_ok_and(|about| about.len() > MOST) {
            let most = [("megabytes", ((MOST / 1024 / 1024) as i64).into())];
            self.problem = Some(cx.text_with("mail.import.tooLarge", &most));
            return cx.notify();
        }
        match std::fs::read(&path) {
            Ok(bytes) => {
                let ends = name.to_lowercase();
                self.kind = if ends.ends_with(".eml") {
                    "eml"
                } else {
                    "mbox"
                };
                self.file = Some((name, String::from_utf8_lossy(&bytes).into_owned()));
                self.problem = None;
            }
            Err(error) => self.problem = Some(error.to_string().into()),
        }
        cx.notify();
    }
    fn written(field: &Entity<InputState>, cx: &App) -> String {
        field.read(cx).value().trim().to_owned()
    }
    /// What the fields ask for, once they say enough.
    fn asked(&self, cx: &App) -> Option<ImportPersonalJobStartInput> {
        let input = ImportPersonalJobStartInput {
            source_kind: self.kind.to_owned(),
            target_address: self.mailbox.clone(),
            ..Default::default()
        };
        if self.kind == "imap" {
            let (address, host) = (
                Self::written(&self.address, cx),
                Self::written(&self.host, cx),
            );
            let password = self.password.read(cx).value().to_string();
            let port: i64 = Self::written(&self.port, cx).parse().ok()?;
            let enough = !address.is_empty() && !host.is_empty() && !password.is_empty();
            return (enough && (1..=65535).contains(&port)).then(|| ImportPersonalJobStartInput {
                provider: Some(self.service.to_owned()),
                host: Some(host),
                port: Some(port),
                security: Some(self.security.to_owned()),
                source_address: Some(address),
                password: Some(password),
                ..input
            });
        }
        let content = match &self.file {
            Some((_, content)) => content.clone(),
            None => self.pasted.read(cx).value().to_string(),
        };
        let folder = Self::written(&self.folder, cx);
        (!content.trim().is_empty()).then(|| ImportPersonalJobStartInput {
            content: Some(content),
            target_folder: Some(if folder.is_empty() {
                "INBOX".into()
            } else {
                folder
            }),
            ..input
        })
    }
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.asked(cx).filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        self.said = None;
        self.problem = None;
        cx.call_in::<ImportPersonalJobStart>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(job) => {
                    let done = [
                        ("copied", job.messages_copied.into()),
                        ("skipped", job.messages_skipped.into()),
                    ];
                    this.said = Some(cx.text_with("mail.import.personal.done", &done));
                    this.file = None;
                    this.pasted
                        .update(cx, |pasted, cx| pasted.set_value("", window, cx));
                    this.password
                        .update(cx, |password, cx| password.set_value("", window, cx));
                    this.read(cx);
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }
    fn cancel(&mut self, job: String, cx: &mut Context<Self>) {
        let input = ImportPersonalJobCancelInput { job_id: job };
        cx.call::<ImportPersonalJobCancel>(input, |this, answer, cx| {
            if let Err(error) = answer {
                this.problem = Some(cx.problem(&error));
            }
            this.read(cx);
        });
    }

    /// The fields of a mailbox at another server.
    fn draw_server(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let (busy, given) = (self.busy, self.service != "imap");
        let view = cx.entity();
        let services = SERVICES.map(|(id, name, _)| (id, cx.text(name)));
        let service = choice_field(
            "import-service",
            &self.service,
            services.into(),
            move |service, window, cx| {
                view.update(cx, |this, cx| {
                    this.service = service;
                    let known = SERVICES.iter().find(|one| one.0 == service);
                    if let Some((_, _, host)) = known.filter(|one| !one.2.is_empty()) {
                        this.security = "tls";
                        this.host
                            .update(cx, |field, cx| field.set_value(*host, window, cx));
                        this.port
                            .update(cx, |field, cx| field.set_value("993", window, cx));
                    }
                    cx.notify();
                });
            },
        );
        let view = cx.entity();
        let kinds = vec![
            ("tls", "TLS".into()),
            ("starttls", "STARTTLS".into()),
            ("none", cx.text("mail.import.loopback")),
        ];
        let security = choice_field(
            "import-security",
            &self.security,
            kinds,
            move |security, window, cx| {
                view.update(cx, |this, cx| {
                    // A service that is known has one way in.
                    if this.service == "imap" {
                        this.security = security;
                        this.port.update(cx, |field, cx| {
                            field.set_value(usual_port(security), window, cx)
                        });
                    }
                    cx.notify();
                });
            },
        );
        let line = |name: &'static str, words: &str, state: &Entity<InputState>, off: bool| {
            let input = input(state, cx).off(off, cx);
            let input = if name == "import-password" {
                input.mask_toggle()
            } else {
                input
            };
            field(
                cx.text(words),
                div().relative().child(input).named(name),
                cx,
            )
        };
        vec![
            field(cx.text("mail.import.imapProvider"), service, cx),
            line(
                "import-address",
                "mail.import.oldAddress",
                &self.address,
                busy,
            ),
            line("import-host", "mail.import.host", &self.host, busy || given),
            field(cx.text("mail.import.transport"), security, cx),
            line("import-port", "mail.import.port", &self.port, busy || given),
            line(
                "import-password",
                "mail.import.credential",
                &self.password,
                busy,
            ),
        ]
    }

    fn draw_job(&self, job: &Job, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let state = cx.text(&format!("mail.import.jobState.{}", job.state));
        let sums = [
            ("completed", job.completed_items.into()),
            ("total", job.total_items.into()),
            ("copied", job.messages_copied.into()),
            ("skipped", job.messages_skipped.into()),
            ("failed", job.messages_failed.into()),
        ];
        let goes = matches!(job.state.as_str(), "queued" | "running");
        let cancel = goes.then(|| {
            let id = job.id.clone();
            let cancel = button(SharedString::from(format!("cancel {id}")))
                .disabled(self.busy)
                .label(cx.text("mail.import.cancel"))
                .on_click(cx.listener(move |this, _, _, cx| this.cancel(id.clone(), cx)));
            row().child(cancel)
        });
        let items = job.items.iter().flatten();
        let folders = items.flat_map(|item| &item.folders).map(|folder| {
            let words = format!(
                "{}: {} / {}",
                folder.target_folder, folder.copied, folder.total
            );
            chip(words, paint.surface_container_high, paint.on_surface)
        });
        let folders: Vec<_> = folders.collect();
        column()
            .relative()
            .gap(px(10.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(ows_ui::cut::cut(job.name.clone())),
                    )
                    .child(state),
            )
            .child(cx.text_with("mail.import.wizard.summary", &sums))
            .when(!folders.is_empty(), |job| {
                job.child(row().flex_wrap().gap(px(6.)).children(folders))
            })
            .children(cancel)
            .named(format!("import {}", job.state))
    }
}
impl Render for Imports {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let known = match &self.known {
            Loaded::Waiting => return column().child(waiting(cx)),
            Loaded::Failed(error) => {
                let again = cx.listener(|this: &mut Self, _, _, cx| this.read(cx));
                return column().child(failed(error, again, cx));
            }
            Loaded::Ready(known) => known.clone(),
        };
        let shut = (!known.enabled)
            .then(|| banner("info", cx.text("mail.import.personalUnavailable"), cx));
        let off = self.busy;
        let view = cx.entity();
        let kinds = ["imap", "mbox", "eml"]
            .map(|kind| (kind, cx.text(&format!("mail.import.personal.kind.{kind}"))));
        let kind = choice_field(
            "import-kind",
            &self.kind,
            kinds.into(),
            move |kind, _, cx| {
                view.update(cx, |this, cx| {
                    this.kind = kind;
                    cx.notify();
                });
            },
        );
        let choose = button("import-file")
            .disabled(off)
            .icon(glyph("upload_file").size(px(18.)))
            .label(cx.text("mail.import.personal.uploadFile"))
            .on_click(
                cx.listener(|_, _, window, cx| files::choose(false, window, cx, Self::choose)),
            )
            .named("import-file");
        let file = self
            .file
            .as_ref()
            .map(|(name, _)| quiet(name.clone(), cx).min_w_0().truncate());
        let start = button("import-start")
            .loading(self.busy)
            .disabled(off || self.asked(cx).is_none())
            .label(cx.text("mail.import.start"))
            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))
            .named("import-start");
        // Preparing a program that copies the mail is done once, by who knows how: that is the page's.
        let worker = button("import-worker")
            .ghost()
            .icon(glyph("open_in_new").size(px(18.)))
            .label(cx.text("mail.import.personal.workerToggle"))
            .on_click(|_, _, cx| open_in_browser(&Route::of(["mail"]), cx))
            .named("import-worker");
        let folder = div()
            .relative()
            .child(input(&self.folder, cx).off(off, cx))
            .named("import-folder");
        let pasted = self.file.is_none().then(|| {
            let area = ows_ui::parts::area(&self.pasted, cx)
                .h(px(90.))
                .off(off, cx);
            let area = div().relative().child(area).named("import-content");
            field(cx.text("mail.import.personal.archiveContent"), area, cx)
        });
        let address = [("address", (&self.mailbox).into())];
        let jobs: Vec<_> = known
            .jobs
            .iter()
            .map(|job| self.draw_job(job, cx))
            .collect();
        let said = self
            .said
            .clone()
            .map(|said| div().relative().child(said).named("import-said"));
        // Where the administrator allows no import, only the reason and what was imported before are shown.
        let form = known.enabled.then(|| {
            let form = column().gap(px(12.)).child(field(
                cx.text("mail.import.personal.sourceKind"),
                kind,
                cx,
            ));
            let form = if self.kind == "imap" {
                form.children(self.draw_server(cx))
            } else {
                form.child(field(
                    cx.text("mail.import.personal.targetFolder"),
                    folder,
                    cx,
                ))
                .child(row().gap(px(8.)).child(choose).children(file))
                .children(pasted)
            };
            form.child(row().child(start))
        });
        let inside = column()
            .gap(px(12.))
            .child(cx.text_with("mail.import.toPersonal", &address))
            .children(shut)
            .children(form)
            .children(said)
            .children(wrong(self.problem.clone(), cx))
            .children(jobs)
            .child(row().child(worker));
        column().child(
            div()
                .max_h(room(window))
                .overflow_y_scrollbar()
                .child(inside),
        )
    }
}
