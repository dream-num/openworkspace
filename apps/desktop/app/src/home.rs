//! The window: the first run until someone is connected, and the shell from then on.

use crate::{
    apps,
    arriving::Arriving,
    first_run::{Connected, FirstRun, Services},
};
use gpui::{AnyView, Context, Entity, Render, Subscription, Window, div, prelude::*};
use gpui_component::WindowExt;
use ows_client::{Address, Api, Link, Store};
use ows_computer::{again, reports::Report};
use ows_shell::{
    Begin, Ended, Setup, Shell, arrived,
    fell::{Fell, Onward},
    report,
};
use ows_sync::link::DocumentLink;
use ows_ui::{
    Paints, Route, Words, Workspace,
    frame::window_bar,
    parts::{column, toast_note},
    work,
};
use std::time::Duration;

/// How long the start waits for the workspace before it asks about the last run without one.
const PATIENCE: Duration = Duration::from_secs(5);

/// What stands in the window: the client, or what it says first where the last run ended unexpectedly.
pub struct Front {
    services: Services,
    store: Store,
    shown: Shown,
    /// What came from outside before the client stood here.
    waiting: Vec<Arriving>,
}

enum Shown {
    Fell(Entity<Fell>),
    Home(Entity<Home>),
}

impl Front {
    pub fn new(
        services: Services,
        store: Store,
        ended: Option<Option<Report>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown = match ended {
            Some(report) => {
                let fell = cx.new(|_| Fell::new(report));
                cx.subscribe_in(&fell, window, |this, _, onward: &Onward, window, cx| {
                    this.go_on(onward.0.clone(), window, cx);
                })
                .detach();
                Shown::Fell(fell)
            }
            None => {
                again::goes_on();
                let (services, store) = (services.clone(), store.clone());
                Shown::Home(cx.new(|cx| Home::new(services, store, window, cx)))
            }
        };
        Self {
            services,
            store,
            shown,
            waiting: vec![],
        }
    }

    fn go_on(&mut self, report: Option<Report>, window: &mut Window, cx: &mut Context<Self>) {
        again::goes_on();
        let (services, store) = (self.services.clone(), self.store.clone());
        let home = cx.new(|cx| Home::new(services, store, window, cx));
        let waiting = std::mem::take(&mut self.waiting);
        home.update(cx, |home, cx| {
            if let Some(report) = report {
                home.ask_about(report, window, cx);
            }
            for what in waiting {
                home.arrive(what, window, cx);
            }
        });
        self.shown = Shown::Home(home);
        cx.notify();
    }

    pub fn arrive(&mut self, what: Arriving, window: &mut Window, cx: &mut Context<Self>) {
        match &self.shown {
            Shown::Home(home) => home.update(cx, |home, cx| home.arrive(what, window, cx)),
            Shown::Fell(_) => {
                self.waiting.push(what);
                crate::show(cx);
            }
        }
    }
}

impl Render for Front {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown: AnyView = match &self.shown {
            Shown::Fell(fell) => fell.clone().into(),
            Shown::Home(home) => home.clone().into(),
        };
        div().size_full().child(shown)
    }
}

pub struct Home {
    services: Services,
    store: Store,
    first_run: Entity<FirstRun>,
    shell: Option<(Entity<Shell>, Subscription)>,
    /// What is offered once on a new computer, over the workspace that is open already.
    setup: Option<(Entity<Setup>, Subscription)>,
    /// What the last run wrote down when it ended unexpectedly, until the person was asked about it.
    report: Option<Report>,
    /// A link whose place opens once its workspace has.
    open: Option<Link>,
    /// What the person sees first in the organization they went to.
    first: Option<Route>,
    /// A document that was opened before the workspace was.
    document: Option<DocumentLink>,
    _connected: Subscription,
}

impl Home {
    pub fn new(
        services: Services,
        store: Store,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first_run = cx.new(|cx| FirstRun::new(services.clone(), window, cx));
        let _connected = cx.subscribe_in(&first_run, window, |this, _, connected, window, cx| {
            this.enter(connected, window, cx)
        });
        Self {
            services,
            store,
            first_run,
            shell: None,
            setup: None,
            report: None,
            open: None,
            first: None,
            document: None,
            _connected,
        }
    }

    /// Asks about the last run once the workspace is open, where the report can be sent, or soon after the start where
    /// none is.
    pub fn ask_about(&mut self, report: Report, window: &mut Window, cx: &mut Context<Self>) {
        self.report = Some(report);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = this.update_in(cx, |this, window, cx| this.ask(window, cx));
        })
        .detach();
    }

    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.setup.is_none()
            && let Some(report) = self.report.take()
        {
            report::ask(report, window, cx);
        }
    }

    /// Opens the workspace the person is connected to.
    fn enter(&mut self, connected: &Connected, window: &mut Window, cx: &mut Context<Self>) {
        self.close(&Ended::SignedOut, window, cx);
        let api = Api::new(
            &self.services.client,
            connected.address.clone(),
            connected.session.as_ref(),
            cx.language().tag(),
        );
        // Without a network the bar says so itself.
        let notice = connected
            .notice
            .filter(|notice| *notice != "connected.offline");
        let store = self.store.clone();
        let (asked, kept) = (api.clone(), store.clone());
        // The apps come first: some have the workspace asked whether they are for the person.
        let entries = apps::all();
        let begun = work::aside(move || Begin::read(&asked, &kept));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(begun) = begun.await else { return };
            let _ = this.update_in(cx, |this, window, cx| match begun {
                Ok(begin) => {
                    let api = api.speaking(begin.language().unwrap_or(cx.language()).tag());
                    let shell = cx.new(|cx| Shell::new(api, store, begin, entries, window, cx));
                    let ended = cx.subscribe_in(&shell, window, |this, _, ended, window, cx| {
                        this.leave(ended.clone(), window, cx)
                    });
                    this.shell = Some((shell, ended));
                    ows_web::get_editors(window, cx);
                    ows_files::make_ready(window, cx);
                    this.setup = Setup::due(&this.store, cx).map(|setup| {
                        let done = cx.subscribe_in(&setup, window, |this, _, done, window, cx| {
                            this.setup = None;
                            if let (Some(route), Some((shell, _))) = (done.0.clone(), &this.shell) {
                                shell.update(cx, |shell, cx| shell.go(route, window, cx));
                            }
                            this.ask(window, cx);
                            cx.notify();
                        });
                        (setup, done)
                    });
                    this.ask(window, cx);
                    if let Some(notice) = notice {
                        let text = cx.text(notice);
                        toast_note(text, window, cx);
                    }
                    let here = Workspace::of(cx).api.address().clone();
                    if let Some(link) = this.open.take_if(|link| link.address == here)
                        && let Some(place) = link.open
                    {
                        this.go(&place, window, cx);
                    }
                    if let (Some(first), Some((shell, _))) = (this.first.take(), &this.shell) {
                        shell.update(cx, |shell, cx| shell.go(first.clone(), window, cx));
                        arrived(&first, cx);
                    }
                    if let Some(document) = this.document.take() {
                        this.open_document(document, window, cx);
                    }
                    cx.notify();
                }
                Err(error) => this
                    .first_run
                    .update(cx, |first_run, cx| first_run.not_opened(&error, cx)),
            });
        })
        .detach();
    }

    /// Ends what is open, and with it what this computer kept: all of it where the person signs out, and the answers of
    /// the workspace where their session ended, while what they wrote and could not send waits for them. Where they only
    /// move to another organization of theirs, everything stays. Says whether anything was open.
    fn close(&mut self, ended: &Ended, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((shell, _)) = self.shell.take() else {
            return false;
        };
        let workspace = Workspace::of(cx);
        let account = workspace.account();
        match ended {
            Ended::SignOut => self.store.sign_out(&account),
            Ended::SignedOut => self.store.forget(&account),
            Ended::Moved(_) => {}
        }
        self.store.forget(&workspace.api.address().to_string());
        window.close_all_dialogs(cx);
        // The shell's views may still be on their way out, and keep what was written in them when they go.
        let kept = (*ended == Ended::SignOut).then(|| (self.store.clone(), account));
        let cleans = move || {
            if let Some((store, account)) = kept {
                store.sign_out(&account);
            }
        };
        Workspace::end_after(&shell, cleans, cx);
        true
    }

    fn leave(&mut self, ended: Ended, window: &mut Window, cx: &mut Context<Self>) {
        if !self.close(&ended, window, cx) {
            return;
        }
        match ended {
            Ended::Moved(first) => {
                self.first = first;
                if let Some(connected) = self.first_run.read(cx).connected_to() {
                    self.enter(&connected, window, cx);
                }
            }
            Ended::SignOut => self.first_run.update(cx, FirstRun::sign_out),
            Ended::SignedOut => self.first_run.update(cx, FirstRun::expired),
        }
        cx.notify();
    }

    fn go(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        let route = Route::parse(place, "").or_else(|| Route::parse(&format!("#/{place}"), ""));
        if let (Some(route), Some((shell, _))) = (route, &self.shell) {
            shell.update(cx, |shell, cx| shell.go(route, window, cx));
        }
    }

    pub fn arrive(&mut self, what: Arriving, window: &mut Window, cx: &mut Context<Self>) {
        crate::show(cx);
        match what {
            Arriving::Link(link) => self.open_link(link, window, cx),
            Arriving::Document(document) => self.open_document(document, window, cx),
        }
    }

    /// A document of the sync folder, or a file that is only in Drive so far and comes now. What stands for either may
    /// have come from anyone, so it opens in the workspace the person is connected to and leads to no other.
    fn open_document(
        &mut self,
        document: DocumentLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell.is_none() {
            self.document = Some(document);
            return;
        }
        let Ok(address) = Address::parse(&document.address) else {
            return;
        };
        if *Workspace::of(cx).api.address() == address {
            if document.kind == "file" {
                return ows_drive::computer::open_file(&document.file, window, cx);
            }
            return self.go(&format!("#/file/{}", document.file), window, cx);
        }
        let address = address.name().as_str().into();
        let text = cx.text_with("link.elsewhere", &[("address", address)]);
        toast_note(text, window, cx);
    }

    /// A link of the page: to a place of the workspace that is open, or from one the person is not connected to yet.
    fn open_link(&mut self, link: Link, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.shell.is_some() && *Workspace::of(cx).api.address() == link.address;
        if here {
            if let Some(place) = &link.open {
                self.go(&place.clone(), window, cx);
            }
            return;
        }
        self.open = Some(link.clone());
        self.first_run
            .update(cx, |first_run, cx| first_run.open_link(link, cx));
        // Another workspace asks: the question is shown over the one that is open, which stays connected until it is
        // answered.
        cx.notify();
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let asks = self.first_run.read(cx).asks();
        let page: AnyView = match (&self.shell, &self.setup) {
            (Some(_), Some((setup, _))) if !asks => setup.clone().into(),
            (Some((shell, _)), None) if !asks => return div().size_full().child(shell.clone()),
            _ => self.first_run.clone().into(),
        };
        let paint = cx.paint();
        column()
            .size_full()
            .bg(paint.page)
            .child(window_bar(34., paint.page, paint.on_surface))
            .child(div().flex_1().min_h_0().child(page))
    }
}

/// Speaks a language from the client's first window on.
pub fn speak(language: ows_ui::Language, cx: &mut gpui::App) {
    ows_ui::speak(language, cx);
}

#[cfg(test)]
#[path = "home_tour.rs"]
mod tour;
