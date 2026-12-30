//! The agent of a space: whose it is, what it does and may use. A manager who may appoints one here, changes it and
//! stops it; anyone else reads the same and why it is not theirs to change.

mod digest;
mod draft;
mod notes;
mod questions;
mod watch;

use crate::{form::choice_row, wire::Room};
use digest::Digest;
use draft::Draft;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use notes::Notes;
use ows_api::chat;
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    parts::{
        Pressed, Waits, Worded, button, chip, column, confirm, failed, field, input, quiet,
        quiet_cut, row, small_button, switch, symbol, toast_problem, waiting,
    },
    people::{self, Face, Owner},
    pieces::star,
    radio::{Radio, RadioGroup},
    tip::Tip,
};
use questions::Questions;
use serde_json::{Value, json};
use std::collections::HashSet;
use watch::Watch;

/// What an agent can be asked to do in a space, in the page's order.
const DUTIES: [&str; 7] = [
    "answering",
    "welcoming",
    "housekeeping",
    "todos",
    "summaries",
    "meetings",
    "polls",
];

/// The mark beside an agent's name wherever it is shown: nobody takes it for a person.
pub fn agent_mark(cx: &App) -> AnyElement {
    let paint = cx.paint();
    let mark = cx.text("chat.spaceAgent.mark");
    let means = cx.text("chat.spaceAgent.markMeans");
    chip(mark, paint.primary_container, paint.on_primary_container)
        .id("agent-mark")
        .flex_none()
        .tip(means)
        .into_any_element()
}

/// Whose agent it is, in words.
fn whose(kind: &str, of: Option<&str>, cx: &App) -> SharedString {
    match of {
        _ if kind == "space" => cx.text("chat.spaceAgent.dedicated"),
        Some(person) => cx.text_with("chat.spaceAgent.of", &[("person", person.into())]),
        None => cx.text("chat.spaceAgent.organization"),
    }
}

fn portrait(agent: &chat::conversation_get::Agent, size: f32) -> impl IntoElement {
    let face = agent.face.as_ref().map(|face| Face {
        shape: face.shape.clone(),
        color: face.color.clone(),
        eyes: face.eyes.clone(),
    });
    let owner = owner_of(agent);
    people::agent(&agent.id, agent.name.clone(), face, "idle", size).owned(owner)
}
/// Whose agent it is. The one of a space has a face of its own.
pub fn owner_of(agent: &chat::conversation_get::Agent) -> Option<Owner> {
    if agent.kind == "space" {
        return None;
    }
    if let Some(owner) = agent.owner.clone() {
        let chat::conversation_get::Owner {
            kind,
            id,
            name,
            picture,
            state,
        } = owner;
        return Some(Owner::of(&kind, id, name, picture, state));
    }
    if agent.kind == "organization" {
        return Some(Owner::Organization);
    }
    let of = agent.of.as_ref()?;
    Some(Owner::person(&of.id, &of.name).with(of.picture.clone(), of.state.clone()))
}

/// The agent of a conversation among its members: whose it is, when it acts, and the way to all about it.
pub fn agent_member(room: &Room, cx: &App) -> Option<AnyElement> {
    let agent = room.agent.as_ref()?;
    let of = agent.of.as_ref().map(|person| person.name.as_str());
    let mode = cx.text(&format!("chat.spaceAgent.mode.{}", agent.mode));
    let words = format!("{} \u{b7} {mode}", whose(&agent.kind, of, cx));
    let shown = room.clone();
    let about = small_button("about-agent")
        .ghost()
        .worded(cx.text("chat.spaceAgent.about"))
        .on_click(move |_, window, cx| open_agent(&shown, window, cx));
    let name = row()
        .gap(px(6.))
        .child(div().truncate().child(ows_ui::cut::cut(agent.name.clone())))
        .child(agent_mark(cx));
    let line = row()
        .w_full()
        .gap(px(10.))
        .px(px(12.))
        .py(px(6.))
        .child(portrait(agent, 32.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(name)
                .child(quiet(words, cx).truncate()),
        )
        .child(about.flex_none().named("about-agent"));
    Some(line.into_any_element())
}

/// The agent of a conversation, with its face, its name and when it acts: the head's button.
pub fn agent_entry(room: &Room, cx: &App) -> Option<AnyElement> {
    let agent = room.agent.as_ref()?;
    let shown = room.clone();
    let mode = cx.text(&format!("chat.spaceAgent.mode.{}", agent.mode));
    let entry = row()
        .id("space-agent")
        .group("space-agent")
        .relative()
        .min_w_0()
        .gap(px(4.))
        .text_size(px(12.))
        .line_height(px(18.))
        .aria_label(agent.name.clone())
        .pressed(cx.paint().focus_ring)
        .child(portrait(agent, 20.))
        .child(
            div()
                .min_w_0()
                .child(ows_ui::cut::cut(agent.name.clone()))
                .group_hover("space-agent", Styled::underline),
        )
        .child(agent_mark(cx))
        .child(quiet_cut(format!("\u{b7} {mode}"), cx))
        .on_click(move |_, window, cx| open_agent(&shown, window, cx))
        .named("space-agent");
    Some(entry.into_any_element())
}

/// Opens "About this agent", or where one is appointed.
pub fn open_agent(room: &Room, window: &mut Window, cx: &mut App) {
    let room = room.clone();
    let view = cx.new(|cx| SpaceAgent::new(room, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let title = cx.text(if view.read(cx).agent().is_some() {
            "chat.spaceAgent.about"
        } else {
            "chat.spaceAgent.title"
        });
        let title = row().gap(px(8.)).child(star(22.)).says(title);
        ows_ui::parts::framed(dialog, title, 640.).child(view.clone())
    });
}

/// A small button beside something in a list of the dialog.
pub fn small<V: 'static>(
    name: String,
    label: &str,
    busy: bool,
    cx: &mut Context<V>,
    does: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let button = small_button(SharedString::from(name.clone()))
        .ghost()
        .worded(cx.text(label))
        .disabled(busy)
        .on_click(cx.listener(move |this, _, window, cx| does(this, window, cx)));
    div()
        .relative()
        .flex_none()
        .child(button)
        .named(name)
        .into_any_element()
}

struct SpaceAgent {
    room: Room,
    found: Loaded<chat::AgentGetOutput>,
    draft: Option<Draft>,
    /// The parts that are unfolded.
    open: HashSet<&'static str>,
    busy: bool,
    problem: Option<SharedString>,
    questions: Entity<Questions>,
    notes: Entity<Notes>,
    watch: Option<Entity<Watch>>,
    digest: Entity<Digest>,
    _follows: Subscription,
}

impl SpaceAgent {
    fn new(room: Room, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let manages = room.allows("appointAgent");
        let follows = cx.follow(&["chat.agent.", "chat.conversation."], Self::read);
        let mut this = Self {
            questions: cx.new(|cx| Questions::new(room.id.clone(), manages, cx)),
            notes: cx.new(|cx| Notes::new(room.id.clone(), manages, window, cx)),
            watch: room
                .manages()
                .then(|| cx.new(|cx| Watch::new(room.id.clone(), cx))),
            digest: cx.new(|cx| Digest::new(room.id.clone(), manages, cx)),
            room,
            found: Loaded::Waiting,
            draft: None,
            open: HashSet::new(),
            busy: false,
            problem: None,
            _follows: follows,
        };
        this.read(cx);
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = chat::AgentGetInput {
            conversation: self.room.id.clone(),
        };
        cx.call::<chat::AgentGet>(input, |this, answer, cx| {
            this.found.take(answer);
            let agent = this.agent();
            let keeps =
                agent.is_some_and(|agent| agent.duties.iter().any(|one| one == "housekeeping"));
            if let Some(watch) = &this.watch {
                watch.update(cx, |watch, _| watch.keeps = keeps);
            }
            this.busy = false;
            cx.notify();
        });
    }
    fn agent(&self) -> Option<&chat::agent_get::Agent> {
        self.found.ready()?.agent.as_ref()
    }
    /// Changes what is entered.
    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Draft)) {
        if let Some(draft) = &mut self.draft {
            change(draft);
        }
        cx.notify();
    }
    /// Does something to the agent, and shows what came of it.
    fn act(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Api) -> Answer<Value> + Send + 'static,
    ) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        self.problem = None;
        cx.work_in(
            window,
            move |api| work(&api),
            |this, answer, _, cx| {
                match answer {
                    // What is entered is drawn again from what the workspace kept.
                    Ok(_) => {
                        this.draft = None;
                        this.found = Loaded::Waiting;
                        this.read(cx);
                    }
                    Err(error) => {
                        this.busy = false;
                        this.problem = Some(cx.problem(&error));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }
    fn save(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.draft else { return };
        let found = self.found.ready();
        let renames = found.is_some_and(|found| draft.renames(found));
        let mut input = draft.entered(renames, cx);
        input["conversation"] = self.room.id.clone().into();
        let name = match self.agent() {
            Some(agent) => {
                input["revision"] = agent.revision.into();
                "chat.agent.update"
            }
            None => {
                if !draft.who.is_empty() {
                    input["agent"] = draft.who.clone().into();
                }
                "chat.agent.appoint"
            }
        };
        self.act(window, cx, move |api| api.call_value(name, &input));
    }
    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.agent().map(|agent| agent.agent.name.clone()) else {
            return;
        };
        let view = cx.entity().downgrade();
        let input = json!({ "conversation": self.room.id });
        confirm(
            cx.text_with("chat.spaceAgent.stopTitle", &[("name", (&name).into())]),
            cx.text("chat.spaceAgent.stopText"),
            cx.text("chat.spaceAgent.stop"),
            true,
            move |window, cx| {
                let input = input.clone();
                view.update(cx, |_, cx| {
                    cx.work_in(
                        window,
                        move |api| api.call_value("chat.agent.stop", &input),
                        |this: &mut Self, answer, window, cx| match answer {
                            Ok(_) => window.close_dialog(cx),
                            Err(error) => {
                                toast_problem(&error, window, cx);
                                this.read(cx);
                            }
                        },
                    );
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn who_it_is(&self, agent: &chat::agent_get::Agent, cx: &App) -> AnyElement {
        let face = agent.agent.face.as_ref().map(|face| Face {
            shape: face.shape.clone(),
            color: face.color.clone(),
            eyes: face.eyes.clone(),
        });
        let name = &agent.agent.name;
        let of = agent.agent.person.as_deref();
        let mut people = self.room.people().iter();
        let of = of.and_then(|of| people.find(|person| person.id == of));
        let here = self.room.agent.as_ref();
        let here = here.filter(|here| here.id == agent.agent.id);
        let owner = here.and_then(owner_of).or_else(|| {
            let person = of.map(|of| Owner::person(&of.id, &of.name));
            person.or((agent.agent.kind == "organization").then_some(Owner::Organization))
        });
        let of = of.map(|person| person.name.as_str());
        let picture = people::agent(&agent.agent.id, name.clone(), face, "idle", 40.);
        row()
            .gap(px(12.))
            .child(picture.owned(owner))
            .child(
                column()
                    .child(
                        row()
                            .gap(px(6.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .says(name.clone())
                            .child(agent_mark(cx)),
                    )
                    .child(quiet(whose(&agent.agent.kind, of, cx), cx)),
            )
            .into_any_element()
    }
    fn mode(
        &self,
        agent: &chat::agent_get::Agent,
        may: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let managed = agent.mode == "managed";
        let title = cx.text(if may {
            "chat.spaceAgent.managed"
        } else if managed {
            "chat.spaceAgent.mode.managed"
        } else {
            "chat.spaceAgent.mode.mentioned"
        });
        let means = cx.text(if managed {
            "chat.spaceAgent.mode.managedMeans"
        } else {
            "chat.spaceAgent.mode.mentionedMeans"
        });
        let id = self.room.id.clone();
        let switch = switch("managed", cx)
            .checked(managed)
            .disabled(self.busy)
            .accessibility_label(title.clone())
            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                let mode = if *on { "managed" } else { "mentioned" };
                let input = json!({ "conversation": id, "mode": mode });
                this.act(window, cx, move |api| {
                    api.call_value("chat.agent.mode.set", &input)
                });
            }));
        row()
            .items_start()
            .gap(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .says(title)
                    .child(quiet(means, cx)),
            )
            .children(may.then(|| div().relative().flex_none().child(switch).named("managed")))
            .into_any_element()
    }
    fn duties(&self, draft: &Draft, may: bool, cx: &mut Context<Self>) -> AnyElement {
        let duties = DUTIES.map(|duty| {
            let check = Checkbox::new(duty)
                .label(cx.text(&format!("chat.spaceAgent.duty.{duty}")))
                .checked(draft.duties.iter().any(|one| one == duty))
                .disabled(!may || self.busy)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.change(cx, |draft| {
                        draft.duties.retain(|one| one != duty);
                        if *on {
                            draft.duties.push(duty.into());
                        }
                    });
                }));
            div()
                .relative()
                .w(px(270.))
                .child(check)
                .named(format!("duty {duty}"))
        });
        let duties = div().along().flex_wrap().gap(px(8.)).children(duties);
        field(cx.text("chat.spaceAgent.duties"), duties, cx).into_any_element()
    }
    /// A part that is folded until someone wants it.
    fn fold(
        &self,
        name: &'static str,
        icon: &str,
        title: &str,
        body: impl FnOnce(&mut Context<Self>) -> AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let open = self.open.contains(name);
        let arrow = if open {
            "keyboard_arrow_up"
        } else {
            "keyboard_arrow_down"
        };
        let head = row()
            .id(name)
            .relative()
            .gap(px(8.))
            .h(px(40.))
            .px(px(8.))
            .rounded(px(6.))
            .aria_label(cx.text(title))
            .pressed(cx.paint().focus_ring)
            .hover(|head| head.bg(paint.surface_hover))
            .child(symbol(icon).size(px(18.)))
            .child(div().flex_1().min_w_0().says(cx.text(title)))
            .child(symbol(arrow).size(px(18.)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(name) {
                    this.open.insert(name);
                }
                cx.notify();
            }))
            .named(name);
        let body = open.then(|| body(cx));
        column()
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(8.))
            .child(head)
            .children(body.map(|body| div().p(px(12.)).pt(px(4.)).child(body)))
            .into_any_element()
    }
    /// Which agent the space is given, where it has none.
    fn offers(&self, draft: &Draft, cx: &mut Context<Self>) -> AnyElement {
        let offers = self.found.ready().and_then(|found| found.offers.as_ref());
        let Some(offers) = offers else {
            return div().into_any_element();
        };
        let named = |id: &str, name: &String, cx: &App| cx.text_with(id, &[("name", name.into())]);
        let mut choices = vec![];
        if let Some(space) = &offers.space {
            let label = cx.text("chat.spaceAgent.dedicated");
            let hint = "chat.spaceAgent.sharedHint";
            choices.push((space.id.clone(), "group", label, hint));
        }
        if let Some(own) = &offers.own {
            let label = named("chat.spaceAgent.own", &own.name, cx);
            let hint = "chat.spaceAgent.personalHint";
            choices.push((String::new(), "contacts", label, hint));
        }
        for one in &offers.organization {
            let label = named("chat.spaceAgent.ofOrganization", &one.name, cx);
            let hint = "chat.spaceAgent.organizationHint";
            choices.push((one.id.clone(), "corporate_fare", label, hint));
        }
        if choices.is_empty() {
            return quiet(cx.text("chat.spaceAgent.noOwn"), cx).into_any_element();
        }
        let selected = choices.iter().position(|choice| choice.0 == draft.who);
        let options = choices
            .iter()
            .enumerate()
            .map(|(at, (id, icon, label, hint))| {
                let words = column()
                    .flex_1()
                    .min_w_0()
                    .says(label.clone())
                    .child(quiet(cx.text(hint), cx));
                let contents = row()
                    .items_start()
                    .gap(px(8.))
                    .child(symbol(icon).size(px(20.)).flex_none())
                    .child(words);
                let radio = Radio::new(("who", at))
                    .accessibility_label(label.clone())
                    .child(contents);
                choice_row(radio, *id == draft.who, self.busy, cx)
                    .relative()
                    .named(format!("agent-choice {at}"))
            });
        let choices = RadioGroup::vertical("agent-choice")
            .disabled(self.busy)
            .selected_index(selected)
            .children(options)
            .on_click(cx.listener(move |this, at: &usize, _, cx| {
                this.change(cx, |draft| draft.who.clone_from(&choices[*at].0));
            }));
        field(cx.text("chat.spaceAgent.which"), choices, cx).into_any_element()
    }
    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let found = match &self.found {
            Loaded::Waiting => return waiting(cx).h(px(240.)).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(found) => found.clone(),
        };
        let may = self.room.allows("appointAgent");
        let draft = match self.draft.take() {
            Some(draft) => draft,
            None => Draft::of(&found, window, cx),
        };
        let body = self.parts(&found, &draft, may, cx);
        self.draft = Some(draft);
        body
    }
    fn parts(
        &self,
        found: &chat::AgentGetOutput,
        draft: &Draft,
        may: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let agent = found.agent.as_ref();
        let body = column().gap(px(16.));
        // A person who may not appoint reads why.
        let why = self.room.may("appointAgent", cx).err();
        let why = why.map(|why| quiet(why, cx).relative().named("agent-why"));
        let body = match agent {
            Some(agent) => body
                .child(self.who_it_is(agent, cx))
                .child(self.mode(agent, may, cx))
                .child(self.duties(draft, may, cx)),
            None if may => body
                .child(self.offers(draft, cx))
                .child(self.duties(draft, may, cx))
                .child(
                    row()
                        .gap(px(6.))
                        .child(symbol("chat").size(px(16.)).flex_none())
                        .child(quiet(cx.text("chat.spaceAgent.startMode"), cx)),
                ),
            None => body.says(cx.text("chat.spaceAgent.none")),
        };
        // Only an agent that belongs to this space takes its name here; any other is named by who it belongs to.
        let named = (may && draft.renames(found)).then(|| {
            let name = div().relative().child(input(&draft.name, cx));
            let name = name.named("agent-name");
            field(cx.text("chat.spaceAgent.identity"), name, cx)
        });
        let body = body.children(named);
        let folds = column()
            .gap(px(8.))
            .when(agent.is_some() || may, |folds| {
                folds
                    .child(self.fold(
                        "agent-sources",
                        "description",
                        "chat.spaceAgent.sources",
                        |cx| draft.draw_sources(may, cx),
                        cx,
                    ))
                    .child(self.fold(
                        "agent-behavior",
                        "tune",
                        "chat.spaceAgent.behavior",
                        |cx| draft.draw_behavior(found, may, cx),
                        cx,
                    ))
                    .child(self.fold(
                        "agent-rules",
                        "chat",
                        "chat.spaceAgent.rules",
                        |cx| draft.draw_rules(may, cx),
                        cx,
                    ))
            })
            .child(self.fold(
                "agent-memory",
                "menu_book",
                "chat.spaceMemory.title",
                |_| self.notes.clone().into_any_element(),
                cx,
            ));
        let body = body.child(folds);
        let Some(agent) = agent else {
            return body.children(why).into_any_element();
        };
        let summarizes = agent.duties.iter().any(|duty| duty == "summaries");
        let appointer = self.room.name_of(&agent.appointed_by, cx);
        let by = [("name", (&*appointer).into())];
        let until = match agent.expires_at {
            Some(until) => cx.text_with(
                "chat.spaceAgent.until",
                &[("date", (&cx.clock().date(until)).into())],
            ),
            None => cx.text("chat.spaceAgent.untilRevoked"),
        };
        let appointed = cx.text_with("chat.spaceAgent.appointedBy", &by);
        body.children(draft.draw_acts(agent, may, cx))
            .children(draft.draw_contacts(&self.room, may, cx))
            .child(self.questions.clone())
            .children(self.watch.clone())
            .children(summarizes.then(|| self.digest.clone()))
            .child(quiet(format!("{appointed} · {until}"), cx))
            .child(quiet(cx.text_with("chat.spaceAgent.whom", &by), cx))
            .children(why)
            .into_any_element()
    }
}

impl Render for SpaceAgent {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let may = self.room.allows("appointAgent");
        let body = self.body(window, cx);
        let paint = cx.paint();
        let appointed = self.agent().is_some();
        let problem = self.problem.clone().map(|problem| {
            let words = div().relative().text_color(paint.error).says(problem);
            words.named("agent-problem")
        });
        let stop = (appointed && self.room.manages()).then(|| {
            button("stop-agent")
                .danger()
                .ghost()
                .label(cx.text("chat.spaceAgent.stop"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.stop(window, cx)))
        });
        let label = cx.text(if appointed {
            "chat.spaceAgent.save"
        } else {
            "chat.spaceAgent.appoint"
        });
        let nobody = |draft: &Draft| !appointed && draft.who.is_empty() && !draft.own;
        let nobody = self.draft.as_ref().is_none_or(nobody);
        let save = may.then(|| {
            button("save-agent")
                .primary()
                .label(label)
                .waits(self.busy || nobody, cx)
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
        });
        column()
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .h(px(520.))
                    .child(
                        div()
                            .size_full()
                            .overflow_y_scrollbar()
                            .child(div().pe(px(12.)).child(body)),
                    )
                    .named("agent-body"),
            )
            .children(problem)
            .child(
                row()
                    .gap(px(8.))
                    .children(stop.map(|stop| div().relative().child(stop).named("stop-agent")))
                    .child(div().flex_1())
                    .children(save.map(|save| div().relative().child(save).named("save-agent"))),
            )
    }
}
