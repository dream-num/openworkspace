//! The assistant beside whichever app is open: the conversation, what it works on, and the conversations that there
//! were. What can be asked about is what the person looks at in the app, and changes as they go on. The page's is
//! `Panel.tsx`.

use crate::{
    copilot::PLACES,
    frame::{Frame, is_member},
    mode::Mode,
    office,
    past::Past,
    summon::deliver,
    talk::Talk,
    welcome::Welcome,
    who::Who,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Global, IntoElement, ParentElement, Render,
    Role, SharedString, Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable, button::Button, menu::DropdownMenu, scroll::ScrollableElement, spinner::Spinner,
};
use ows_api::copilot::{AgentStop, AgentStopInput, session_list::Session};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Page, Paints, Route, Sides, When, Words, Workspace, apart,
    beside::{self, Now},
    open,
    parts::{
        column, empty, failed, hinted_button, icon_button, main_head, menu_item, quiet, row,
        symbol, toast_problem, waiting_rows,
    },
};

/// Tells a part that it is shown in the panel, whose head says what it is called.
pub const PANEL: &str = "panel";

/// Where the person was when they opened the page out of the panel, for as long as they are on it.
struct Host {
    at: Route,
    /// Whether the page is open by now.
    left: bool,
}
impl Global for Host {}

/// Opens the panel again where the person comes back to the place from which they opened the page, whichever way they
/// take. Their settings are no other place: they lead back to the page.
fn come_back(now: &Entity<Now>, window: &mut Window, cx: &mut App) {
    let Some(host) = cx.try_global::<Host>() else {
        return;
    };
    let at = now.read(cx).at.clone();
    let first = at.as_ref().and_then(|at| at.part(0));
    if matches!(first, None | Some("copilot" | "agent" | "settings")) {
        return cx.global_mut::<Host>().left = true;
    }
    if host.left {
        let is_there = at.as_ref() == Some(&host.at);
        cx.remove_global::<Host>();
        if is_there {
            window.defer(cx, |window, cx| {
                beside::ask(Route::of(["copilot"]), window, cx);
            });
        }
    }
}

/// Leaves the page for the panel, with the conversation that is open and what was written in it and not yet asked. The
/// page's is `dockToSide()`.
pub fn dock(talk: &Entity<Talk>, window: &mut Window, cx: &mut App) {
    let to = carry(talk, window, cx);
    let host = cx.try_global::<Host>().map(|host| host.at.clone());
    if cx.has_global::<Host>() {
        cx.remove_global::<Host>();
    }
    let home = match Workspace::of(cx).has("workbench") {
        true => "workbench",
        false => "drive",
    };
    open(host.unwrap_or_else(|| Route::of([home])), window, cx);
    window.defer(cx, move |window, cx| beside::ask(to, window, cx));
}

/// The address of a conversation, with the words that are taken out of its field.
fn carry(talk: &Entity<Talk>, window: &mut Window, cx: &mut App) -> Route {
    let page = Route::of(["copilot"]);
    let to = match &talk.read(cx).session {
        Some(session) => page.with("conversation", session),
        None => page.with("new", "1"),
    };
    let composer = talk.read(cx).composer.clone();
    let words = composer.read(cx).text(cx);
    composer.update(cx, |composer, cx| composer.write("", window, cx));
    match words.trim() {
        "" => to,
        words => to.with("prompt", words),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Conversation,
    History,
    /// One of the parts that work with the place beside the panel.
    Part,
    /// What the app beside the panel brings into it.
    Tool,
}

pub struct Panel {
    talk: Entity<Talk>,
    past: Entity<Past>,
    who: Entity<Who>,
    parts: Frame,
    view: View,
    now: Entity<Now>,
    shown: bool,
    /// Whether the agent is being stopped.
    stops: bool,
    _observed: [Subscription; 4],
}

impl Panel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The window may be one of its own, for a file or a whole app.
        let now = beside::now(window, cx);
        let talk = cx.new(|cx| Talk::new(Mode::Open, window, cx));
        let welcome = cx.new(|cx| Welcome::new(&talk, cx));
        talk.update(cx, |talk, cx| {
            talk.welcome = Some(welcome.into());
            talk.stand_beside(now.clone(), cx);
        });
        let past = cx.new(|cx| Past::new(&talk, cx));
        let who = Who::here(cx);
        Self {
            _observed: [
                cx.observe(&past, |_, _, cx| cx.notify()),
                cx.observe(&who, |_, _, cx| cx.notify()),
                cx.observe(&talk, |_, _, cx| cx.notify()),
                cx.observe_in(&now, window, |this, now, window, cx| {
                    come_back(&now, window, cx);
                    let tool = now.read(cx).tool().is_some();
                    if tool != (this.view == View::Tool) {
                        let view = if tool { View::Tool } else { View::Conversation };
                        this.look(view, window, cx);
                    }
                    cx.notify();
                }),
            ],
            now,
            talk,
            past,
            who,
            parts: Frame::new("copilot", PLACES.into_iter().chain(office::PARTS)),
            view: View::Conversation,
            shown: false,
            stops: false,
        }
    }

    fn look(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.attend(false, window, cx);
        self.view = view;
        self.attend(self.shown, window, cx);
        if view == View::Conversation {
            let composer = self.talk.read(cx).composer.clone();
            composer.update(cx, |composer, cx| composer.focus(window, cx));
        }
        cx.notify();
    }

    /// Tells what is on screen that somebody looks at it, or that they no longer do.
    fn attend(&self, here: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.view {
            View::Conversation => self.talk.update(cx, |talk, cx| talk.attend(here, cx)),
            View::Part => self.parts.shown(here, window, cx),
            View::History | View::Tool => {}
        }
    }

    /// The same conversation on Copilot's own page. What was written and not yet asked goes along.
    fn widen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = carry(&self.talk, window, cx);
        let at = self.now.read(cx).at.clone();
        if let Some(at) = at.filter(|_| !apart::is_apart(window, cx)) {
            cx.set_global(Host { at, left: false });
        }
        beside::close(window, cx);
        open(to, window, cx);
    }

    fn head(&self, cx: &mut Context<Self>) -> Div {
        let title = match self.view {
            View::Conversation => {
                let agent = self.who.read(cx).agent.as_ref();
                let name = agent.map(|agent| SharedString::from(&agent.name));
                name.unwrap_or_else(|| cx.text("copilot.panelTitle"))
            }
            View::History => cx.text("copilot.conversations"),
            View::Part => cx.text(self.parts.title().unwrap_or("copilot.panelTitle")),
            View::Tool => {
                (self.now.read(cx).tool()).map_or_else(Default::default, |tool| tool.label.clone())
            }
        };
        let talks = self.view == View::Conversation;
        let front = if talks {
            let does = self.talk.read(cx).does();
            self.who.read(cx).face(does, 24., cx)
        } else {
            icon_button("beside-back", "arrow_back", cx.text("copilot.back"))
                .on_click(cx.listener(|this, _, window, cx| match this.view {
                    View::Tool => beside::use_tool(false, window, cx),
                    _ => this.look(View::Conversation, window, cx),
                }))
                .named("beside-back")
                .into_any_element()
        };
        let actions = talks.then(|| {
            let new = icon_button("beside-new", "add", cx.text("copilot.newConversation"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.talk.update(cx, |talk, cx| talk.show(None, window, cx));
                }))
                .named("beside-new");
            let past = icon_button(
                "beside-history",
                "history",
                cx.text("copilot.conversations"),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.look(View::History, window, cx);
            }))
            .named("beside-history");
            let more = icon_button("beside-more", "more_vert", cx.text("copilot.tools.menu"));
            let settings = is_member(cx);
            let more = Button::dropdown_menu(more, move |menu, _, cx| {
                let to = match settings {
                    true => Route::of(["agent", "profile"]),
                    false => Route::of(["settings", "personal"]),
                };
                let words = cx.text("shell.settings");
                menu.item(menu_item("beside-settings", "tune", words).on_click(
                    move |_, window, cx| {
                        beside::close(window, cx);
                        open(to.clone(), window, cx);
                    },
                ))
            });
            let wide = icon_button(
                "beside-full",
                "fullscreen",
                cx.text("copilot.tools.openFull"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.widen(window, cx)))
            .named("beside-full");
            row()
                .child(new)
                .child(past)
                .child(div().relative().child(more).named("beside-more"))
                .child(wide)
        });
        let close = icon_button("beside-close", "close", cx.text("copilot.close"))
            .on_click(|_, window, cx| beside::close(window, cx))
            .named("beside-close");
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(MEDIUM)
            .child(ows_ui::cut::cut(title));
        main_head(cx)
            .ps(px(if talks { 16. } else { 10. }))
            .pe(px(8.))
            .gap(px(8.))
            .child(front)
            .child(title)
            .child(row().flex_none().children(actions).child(close))
    }

    /// One way to the agent's own work, over the conversation. What it works on now takes the place of the shortcut.
    fn work(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let who = self.who.read(cx);
        let status = who.status.as_ref()?;
        let paint = cx.paint();
        let line = |id: &'static str| {
            row()
                .id(id)
                .relative()
                .flex_none()
                .min_h(px(36.))
                .mb(px(8.))
                .gap(px(8.))
                .font_weight(MEDIUM)
                .cursor_pointer()
        };
        if let Some(work) = status.current.first() {
            let given = [
                ("name", (&status.agent.name).into()),
                ("work", (&work.prompt).into()),
            ];
            let words = cx.text_with("copilot.work.background", &given);
            let stop = hinted_button(
                "beside-stop",
                "stop_circle",
                cx.text("copilot.work.stop"),
                cx.text("copilot.work.stopEffect"),
            )
            .loading(self.stops)
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.stop(window, cx);
            }))
            .named("beside-stop");
            let line = line("beside-work")
                .role(Role::Status)
                .mt(px(4.))
                .mx(px(16.))
                .p(px(4.))
                .ps(px(12.))
                .rounded(px(8.))
                .bg(paint.secondary_container)
                .text_size(px(13.))
                .text_color(paint.on_secondary_container)
                .child(Spinner::new().small())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(words)),
                )
                .child(stop)
                .on_click(|_, window, cx| {
                    beside::close(window, cx);
                    open(Route::of(["copilot", "tasks"]), window, cx);
                });
            return Some(line.named("beside-work").into_any_element());
        }
        if !status.proactive.on && who.waiting == 0 {
            return None;
        }
        let (words, part) = match who.waiting {
            0 => ("copilot.nav.tasks", "tasks"),
            _ => ("copilot.nav.approvals", "approvals"),
        };
        let given = [("count", who.waiting.into())];
        let words = cx.text(words);
        let waiting = (who.waiting > 0).then(|| cx.text_with("copilot.nav.waiting", &given));
        let named = match &waiting {
            Some(waiting) => format!("{words}, {waiting}").into(),
            None => words.clone(),
        };
        let waiting = waiting.map(|words| {
            row()
                .flex_none()
                .h(px(20.))
                .px(px(6.))
                .rounded(px(10.))
                .bg(paint.primary)
                .text_size(px(12.))
                .text_color(paint.on_primary)
                .says(words)
        });
        let hover = paint.state_hover;
        let line = line("beside-work")
            .role(Role::Button)
            .aria_label(named)
            .mx(px(12.))
            .px(px(14.))
            .rounded(px(4.))
            .text_color(paint.primary)
            .hover(move |line| line.bg(hover))
            .child(symbol("checklist").size(px(18.)).flex_none())
            .child(div().min_w_0().truncate().child(ows_ui::cut::cut(words)))
            .children(waiting)
            .child(symbol("chevron_right").size(px(18.)).flex_none().ms_auto())
            .on_click(move |_, window, cx| {
                beside::close(window, cx);
                open(Route::of(["copilot", part]), window, cx);
            });
        Some(line.named("beside-work").into_any_element())
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stops = true;
        cx.call_in::<AgentStop>(
            window,
            AgentStopInput::default(),
            |this, answer, window, cx| {
                this.stops = false;
                if let Err(error) = answer {
                    toast_problem(&error, window, cx);
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn history(&self, cx: &mut Context<Self>) -> AnyElement {
        let sessions = match &self.past.read(cx).sessions {
            Loaded::Waiting => return waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.past.update(cx, Past::read));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(sessions) => sessions.clone(),
        };
        if sessions.is_empty() {
            let none = cx.text("copilot.noConversations");
            return empty("history", none, None, cx).into_any_element();
        }
        let rows = sessions.iter().enumerate();
        let rows = rows.map(|(at, session)| self.session(at, session, cx));
        let rows: Vec<_> = rows.collect();
        div()
            .size_full()
            .overflow_y_scrollbar()
            .child(column().px(px(16.)).py(px(12.)).children(rows))
            .into_any_element()
    }

    fn session(&self, at: usize, session: &Session, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let title = session.title.clone();
        let is_open = self.talk.read(cx).session.as_ref() == Some(&session.id);
        let named = [("title", (&title).into())];
        let words = cx.text_with("copilot.deleteConversation", &named);
        let gone = session.clone();
        let away = icon_button(("beside-remove", at), "delete", words)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.past
                    .update(cx, |past, cx| past.remove(&gone, window, cx));
            }))
            .named(format!("remove {title}"));
        let id = session.id.clone();
        row()
            .id(("beside-session", at))
            .role(Role::Button)
            .aria_label(title.clone())
            .relative()
            .min_h(px(56.))
            .ps(px(12.))
            .pe(px(4.))
            .gap(px(8.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(is_open, |line| line.bg(paint.secondary_container))
            .when(!is_open, |line| {
                line.hover(|line| line.bg(paint.state_hover))
            })
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(ows_ui::cut::cut(title.clone())))
                    .child(quiet(
                        crate::panel::full_time(session.updated_at as i64, cx.clock()),
                        cx,
                    )),
            )
            .child(away)
            .on_click(cx.listener(move |this, _, window, cx| {
                let id = Some(id.clone());
                this.talk.update(cx, |talk, cx| talk.show(id, window, cx));
                this.look(View::Conversation, window, cx);
            }))
            .named(format!("session {title}"))
            .into_any_element()
    }
}

impl Page for Panel {
    /// It takes the addresses of the page, and what the page has beside its conversations opens there.
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        beside::use_tool(false, window, cx);
        match route.part(1) {
            None => {
                self.talk
                    .update(cx, |talk, cx| talk.converse(route, window, cx));
                self.look(View::Conversation, window, cx);
                deliver(&self.talk, window, cx);
            }
            Some(_) if self.parts.go(&route.clone().with(PANEL, "1"), window, cx) => {
                self.look(View::Part, window, cx)
            }
            Some(_) => {
                beside::close(window, cx);
                open(route.clone(), window, cx);
            }
        }
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = shown;
        self.attend(shown, window, cx);
        if !shown {
            beside::use_tool(false, window, cx);
        }
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let talks = self.view == View::Conversation;
        let over = talks.then(|| self.work(cx)).flatten();
        let body = match self.view {
            View::Conversation => self.talk.clone().into_any_element(),
            View::History => self.history(cx),
            View::Part => div()
                .size_full()
                .children(self.parts.view(cx))
                .into_any_element(),
            View::Tool => div()
                .size_full()
                .children(self.now.read(cx).tool().map(|tool| tool.content.clone()))
                .into_any_element(),
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(self.head(cx))
            .children(over)
            .child(div().flex_1().min_h_0().child(body))
    }
}
