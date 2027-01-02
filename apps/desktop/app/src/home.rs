//! The window: the first run until someone is connected, and the shell from then on.

use crate::{
    apps,
    arriving::Arriving,
    first_run::{Connected, FirstRun, Services},
};
use futures_channel::oneshot;
use gpui::{AnyView, App, Context, Entity, Render, Subscription, Task, Window, div, prelude::*};
use gpui_component::WindowExt;
use ows_client::{Address, Api, CallError, Link, Store, workspaces};
use ows_computer::preview::Library;
use ows_computer::{again, reports::Report};
use ows_shell::{
    Begin, Elsewhere, Ended, Setup, Shell, arrived,
    fell::{Fell, Onward},
    local::{Here, Maintenance},
    report,
};
use ows_sync::link::DocumentLink;
use ows_ui::files::LocalFiles;
use ows_ui::{
    Entry, Paints, Route, Words, Workspace,
    frame::window_bar,
    offer::leave,
    parts::{column, toast_note},
    said::{Kind, Said},
    work,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

/// How long the start waits for the workspace before it asks about the last run without one.
const PATIENCE: Duration = Duration::from_secs(5);

/// The OS can create the native window while the saved workspace is checked. Never
/// wait for the network in the window builder. A slow answer continues on the usual
/// opening screen, with the same worker and the same session.
pub struct Opening {
    address: Address,
    keys: oneshot::Receiver<()>,
    entries: Vec<Entry>,
    connection: oneshot::Receiver<Option<(Connected, Start)>>,
}

struct Start {
    api: Api,
    begun: oneshot::Receiver<Result<Begin, CallError>>,
}

impl Start {
    fn read(services: &Services, connected: &Connected, language: &str) -> Self {
        let api = Api::new(
            &services.client,
            connected.address.clone(),
            connected.session.as_ref(),
            language,
        );
        let (asked, kept, lost) = (api.clone(), services.store.clone(), connected.lost);
        let begun = work::aside(move || Begin::read(&asked, &kept, lost));
        Self { api, begun }
    }
}

impl Opening {
    pub fn start(services: &Services) -> Option<Self> {
        let last = workspaces::all(&services.store).into_iter().next()?;
        if last.local {
            return None;
        }
        let address = last.address.clone();
        let (unlocked, keys) = oneshot::channel();
        let services = services.clone();
        // Register app contributions before Begin asks which of them are available.
        let entries = apps::all();
        let connection = work::aside(move || {
            let connected = services.restore(last, unlocked)?;
            let start = Start::read(&services, &connected, services.language.tag());
            Some((connected, start))
        });
        Some(Self {
            address,
            keys,
            entries,
            connection,
        })
    }
}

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
        opening: Option<Opening>,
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
                Shown::Home(cx.new(|cx| Home::new(services, store, opening, window, cx)))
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
        let home = cx.new(|cx| Home::new(services, store, None, window, cx));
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

/// A tray selection waits until the workspace is visible. Opening a conversation earlier
/// would mark it read behind the new computer setup page.
pub(super) struct AfterSetup(pub Option<Route>);
impl gpui::Global for AfterSetup {}

pub struct Home {
    services: Services,
    store: Store,
    first_run: Entity<FirstRun>,
    opening: Option<Task<()>>,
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
    local_files: Vec<PathBuf>,
    previews: Option<Arc<Library>>,
    _connected: Subscription,
}

impl Home {
    #[cfg(all(windows, test))]
    pub(super) fn first_run(&self) -> Entity<FirstRun> {
        self.first_run.clone()
    }

    pub fn new(
        services: Services,
        store: Store,
        opening: Option<Opening>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first_run = cx.new(|cx| FirstRun::new(services.clone(), window, cx));
        cx.observe(&first_run, |_, _, cx| cx.notify()).detach();
        let _connected = cx.subscribe_in(&first_run, window, |this, _, connected, window, cx| {
            this.enter(connected, window, cx)
        });
        let mut home = Self {
            services,
            store,
            first_run,
            opening: None,
            shell: None,
            setup: None,
            report: None,
            open: None,
            first: None,
            document: None,
            local_files: Vec::new(),
            previews: None,
            _connected,
        };
        if let Some(opening) = opening {
            home.restore(opening, window, cx);
        }
        home
    }

    fn restore(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        let Opening {
            address,
            keys,
            entries,
            connection,
        } = opening;
        let turn = self
            .first_run
            .update(cx, |first, cx| first.restoring(keys, cx));
        self.receive(connection, window, cx, move |this, answer, window, cx| {
            let accepted = this.first_run.update(cx, |first, cx| {
                first.restored(
                    turn,
                    address,
                    answer.as_ref().map(|(connected, _)| connected),
                    cx,
                )
            });
            if accepted && let Some((connected, start)) = answer {
                this.open_workspace(start, entries, &connected, window, cx);
            }
        });
    }

    /// Take a ready answer on the first draw without blocking the UI for a slow one.
    fn receive<T: 'static>(
        &mut self,
        mut work: oneshot::Receiver<T>,
        window: &mut Window,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if let Ok(Some(value)) = work.try_recv() {
            finish(self, value, window, cx);
            return;
        }
        self.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let Ok(value) = work.await else { return };
            let _ = this.update_in(cx, |this, window, cx| finish(this, value, window, cx));
        }));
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
        // The person stays signed in to the one that was open.
        self.close(None, window, cx);
        let entries = apps::all();
        let start = Start::read(&self.services, connected, cx.language().tag());
        self.open_workspace(start, entries, connected, window, cx);
    }

    fn open_workspace(
        &mut self,
        start: Start,
        entries: Vec<Entry>,
        connected: &Connected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Start { api, begun } = start;
        let (notice, is_local) = (connected.notice, connected.local);
        let store = self.store.clone();
        self.receive(
            begun,
            window,
            cx,
            move |this, result, window, cx| match result {
                Ok(begin) => {
                    let api = api.speaking(begin.language(cx).tag());
                    let shell = cx.new(|cx| Shell::new(api, store, begin, entries, window, cx));
                    let ended =
                        cx.subscribe_in(&shell, window, |this, _, ended: &Ended, window, cx| {
                            this.leave(ended.clone(), window, cx)
                        });
                    this.shell = Some((shell, ended));
                    ows_web::get_editors(window, cx);
                    this.begin_previews(cx);
                    ows_files::make_ready(window, cx);
                    // Who only looks around on this computer sets nothing up on it. It is offered with the first workspace
                    // they sign in to.
                    let due = (!is_local).then(|| Setup::due(&this.store, cx)).flatten();
                    this.setup = due.map(|setup| {
                        cx.set_global(AfterSetup(None));
                        let done = cx.subscribe_in(&setup, window, |this, _, done, window, cx| {
                            this.setup = None;
                            let pending = cx.remove_global::<AfterSetup>().0;
                            if let (Some(route), Some((shell, _))) =
                                (done.0.clone().or(pending), &this.shell)
                            {
                                shell.update(cx, |shell, cx| shell.go(route, window, cx));
                            }
                            this.open_files(window, cx);
                            this.ask(window, cx);
                            cx.notify();
                        });
                        (setup, done)
                    });
                    this.ask(window, cx);
                    this.open_files(window, cx);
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
            },
        );
    }

    /// Ends what is open, and with it what this computer kept: all of it where the person signs out, and the answers of
    /// the workspace where their session ended, while what they wrote and could not send waits for them. Where they only
    /// go to another organization, that is all still theirs, and where another workspace opens (`None`) nothing of this
    /// one ended. Says whether anything was open.
    fn close(
        &mut self,
        ended: Option<&Ended>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A link can change workspaces before the previous one has a shell. Its
        // late success or signed-out response must never apply to the next one.
        self.opening = None;
        if self.shell.take().is_none() {
            return false;
        }
        if let Some(library) = self.previews.take() {
            library.stop();
            cx.remove_global::<LocalFiles>();
        }
        if self.setup.take().is_some() {
            cx.remove_global::<AfterSetup>();
        }
        match ended {
            Some(Ended::SignOut) => Workspace::sign_out(cx),
            // Keep drafts and queued changes until a confirmed deletion has actually succeeded.
            Some(Ended::SignedOut | Ended::Maintain(_) | Ended::AllRemoved(_)) => {
                Workspace::forget(cx)
            }
            Some(Ended::Moved(_) | Ended::Elsewhere(_)) | None => {}
        }
        if ended.is_some() {
            let workspace = Workspace::of(cx);
            self.store.forget(&workspace.api.address().to_string());
        }
        window.close_all_dialogs(cx);
        // The shell's views may still be on their way out: the workspace ends after them.
        let language = self.first_run.read(cx).language();
        window.defer(cx, move |_, cx| {
            Workspace::end(cx);
            // What is asked before a workspace is open is asked in the language of the computer, and the window's own
            // buttons and the menus follow it.
            ows_ui::speak(language, cx);
            ows_shell::signed_out_menus(cx);
        });
        true
    }

    fn leave(&mut self, ended: Ended, window: &mut Window, cx: &mut Context<Self>) {
        match ended {
            Ended::Elsewhere(to) => return self.go_elsewhere(to, cx),
            Ended::Maintain(action) => return self.maintain_local(action, window, cx),
            _ => {}
        }
        if !self.close(Some(&ended), window, cx) {
            return;
        }
        match ended {
            Ended::Elsewhere(_) | Ended::Maintain(_) => {}
            Ended::AllRemoved(server) => self
                .first_run
                .update(cx, |first, cx| first.remove_all(server, cx)),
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

    /// The one that is open stays until the other one is: whoever changes their mind is back at once.
    fn go_elsewhere(&mut self, to: Elsewhere, cx: &mut Context<Self>) {
        self.first_run.update(cx, |first_run, cx| match to {
            Elsewhere::New => first_run.add(cx),
            Elsewhere::Known(known) => first_run.switch(known, cx),
            Elsewhere::Local => first_run.local(cx),
        });
        cx.notify();
    }

    /// Close only the workspace being maintained. Leave a different open workspace alone.
    fn maintain_local(&mut self, action: Maintenance, window: &mut Window, cx: &mut Context<Self>) {
        let here = Here::of(cx);
        if here.read(cx).is_under_way() {
            return;
        }
        let open = self.first_run.read(cx).connected_to();
        if open.is_some_and(|open| open.local) {
            self.close(Some(&Ended::Maintain(action.clone())), window, cx);
            self.first_run.update(cx, FirstRun::pause_local);
        }
        let done = match action {
            Maintenance::Stop => "shell.local.stopped",
            Maintenance::Backup(_) => "shell.local.backedUp",
            Maintenance::Remove { data: true } => "shell.local.erased",
            Maintenance::Remove { data: false } => "shell.local.removed",
        };
        let store = self.store.clone();
        let vault = self.services.vault.clone();
        let progress = here.update(cx, |here, cx| here.maintain(action.clone(), cx));
        cx.spawn_in(window, async move |_, cx| {
            let ok = progress.await;
            if ok && let Some(address) = after_maintenance(&store, &action) {
                cx.background_spawn(async move {
                    let _ = vault.forget(&address);
                })
                .await;
            }
            let _ = cx.update(|window, cx| {
                if ok {
                    toast_note(cx.text(done), window, cx);
                } else {
                    Said::new(Kind::Problem, cx.text("shell.local.maintenanceFailed"))
                        .say(window, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn go(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        let route = Route::parse(place, "").or_else(|| Route::parse(&format!("#/{place}"), ""));
        if let (Some(route), Some((shell, _))) = (route, &self.shell) {
            shell.update(cx, |shell, cx| shell.go(route, window, cx));
        }
    }

    pub fn arrive(&mut self, what: Arriving, window: &mut Window, cx: &mut Context<Self>) {
        // A deferred activation of the main window would hide the file and its recovery actions.
        if matches!(what, Arriving::Office(_)) && self.shell.is_some() && self.setup.is_none() {
            cx.activate(true);
        } else {
            crate::show(cx);
        }
        match what {
            Arriving::Link(link) => self.open_link(link, window, cx),
            Arriving::Workspace(address) => {
                let first_run = self.first_run.clone();
                self.once_free(window, cx, move |cx| {
                    first_run.update(cx, |first_run, cx| first_run.offer(address, cx));
                });
            }
            Arriving::Document(document) => self.open_document(document, window, cx),
            Arriving::Office(path) => {
                self.local_files.push(path);
                self.open_files(window, cx);
                cx.notify();
            }
        }
    }

    fn begin_previews(&mut self, cx: &mut Context<Self>) {
        let here = Workspace::of(cx);
        if !here.has("office") {
            return;
        }
        let library = Arc::new(Library::for_account(self.store.clone(), here.account()));
        self.previews = Some(library.clone());
        cx.set_global(LocalFiles {
            importer: library,
            show: ows_files::open_local,
        });
    }

    fn open_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shell.is_some() && self.setup.is_none() {
            for path in self.local_files.drain(..) {
                ows_files::open_local(path, window, cx);
            }
        }
    }

    /// Does what may lead to another workspace, once everything that is open here may go.
    fn once_free(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut App) + 'static,
    ) {
        if self.shell.is_none() {
            return then(cx);
        }
        let this = cx.weak_entity();
        leave(window, cx, move |_, cx| {
            then(cx);
            let _ = this.update(cx, |_, cx| cx.notify());
        });
    }

    /// A document of the sync folder, or a file that is only in Drive so far and comes now. What stands for either may
    /// have come from anyone, so it opens in the workspace that is open. Where it is of another one the person is signed
    /// in to, they are asked, and it leads to no address that this computer does not know.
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
        let known = workspaces::of(&self.store, &address);
        let address = [("address", address.name().as_str().into())];
        let Some(known) = known else {
            return toast_note(cx.text_with("link.elsewhere", &address), window, cx);
        };
        let this = cx.weak_entity();
        Said::new(Kind::Note, cx.text_with("link.other", &address))
            .action(cx.text("link.switch"), move |window, cx| {
                let (this, known, document) = (this.clone(), known.clone(), document.clone());
                leave(window, cx, move |_, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.document = Some(document);
                        this.go_elsewhere(Elsewhere::Known(known), cx);
                    });
                });
            })
            .say(window, cx);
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
        // Another workspace asks: the question is shown over the one that is open, which stays connected until it is
        // answered.
        let first_run = self.first_run.clone();
        self.once_free(window, cx, move |cx| {
            first_run.update(cx, |first_run, cx| first_run.open_link(link, cx));
        });
        cx.notify();
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.first_run.read(cx).showing_demo() {
            return div().size_full().child(self.first_run.clone());
        }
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
            .when(
                !self.local_files.is_empty() && self.shell.is_none(),
                |body| {
                    body.child(
                        ows_ui::parts::quiet(cx.text("link.localPreview"), cx).p(gpui::px(12.)),
                    )
                },
            )
            .child(div().flex_1().min_h_0().child(page))
    }
}

/// A stop or backup has no effect on accounts. After a server-only uninstall, the workspace
/// can still be restored or explicitly erased later, even if its address is no longer listed.
fn after_maintenance(store: &Store, action: &Maintenance) -> Option<Address> {
    const RETAINED: &str = "retainedLocalAddress";
    let Maintenance::Remove { data } = action else {
        return None;
    };
    let known = workspaces::local(store);
    if let Some(local) = &known {
        workspaces::left(store, &local.address);
        if !data {
            store.choose(RETAINED, &local.address);
        }
    }
    if *data {
        let saved: Option<Address> = store.choice(RETAINED);
        let current = known.as_ref().map(|local| &local.address);
        for address in current.into_iter().chain(saved.as_ref()) {
            // Workspace account keys begin with the exact address followed by a space.
            store.sign_out_of(&format!("{address} "));
        }
        store.choose(RETAINED, &None::<Address>);
    }
    known
        .filter(|local| local.account.is_some())
        .map(|local| local.address)
}

#[cfg(test)]
#[path = "home_tour.rs"]
pub(super) mod tour;
