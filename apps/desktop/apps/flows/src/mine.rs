//! The person's flows and those others shared with them: what starts each, how it went last, and whether it is on.

use crate::{
    catalog::{Catalog, Made, Sort},
    choose::{Offer, narrowed},
    draw::{
        column_line, column_names, finds, flow_tabs, narrows, nothing, place, quilt, soft, state_of,
    },
    flow::{self, Flow, Plain},
    home, report,
    short::{Short, Sign},
    start, words,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
};
use ows_api::automation::{FlowList, FlowTurnoff, FlowTurnon};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, Words, Workspace,
    cut::cut_in,
    lists, open,
    parts::{
        Worded, chip, column, empty, failed, glyph, icon_button, quiet, row, signed, small_button,
        switch, symbol, tiny_icon_button, toast_problem, waiting_rows,
    },
    tip::Tip,
};
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Mine {
    /// Someone looked at it: until then nothing is read.
    asked: bool,
    /// How often the flows were asked for.
    turn: usize,
    catalog: Entity<Catalog>,
    flows: Loaded<Vec<Flow>>,
    made: HashMap<String, Made>,
    search: Entity<InputState>,
    status: &'static str,
    starter: Option<crate::model::schedule::Start>,
    app: Option<SharedString>,
    sort: Option<Sort>,
    outside: bool,
    view: &'static str,
    favorites: Vec<String>,
    /// The flows whose switch was pressed and has no answer yet.
    busy: Vec<String>,
    /// Whether the person looks after the flows of the organization.
    manages: bool,
    /// It stands beside a conversation, where there is room for the names and the switches.
    small: bool,
    _subscriptions: Vec<Subscription>,
}

/// How wide the columns after the name are.
const STARTER: f32 = 200.;
const LAST: f32 = 150.;
const STATE: f32 = 130.;

const STATUSES: [(&str, &str); 4] = [
    ("", "flows.mine.all"),
    ("draft", "flows.versions.draft"),
    ("on", "flows.editor.on"),
    ("off", "flows.editor.off"),
];
const VIEWS: [(&str, &str); 5] = [
    ("", "flows.mine.views"),
    ("owned", "flows.mine.owned"),
    ("shared", "flows.mine.shared"),
    ("favorites", "flows.catalog.favorites"),
    ("attention", "flows.mine.attention"),
];

/// A flow was started beside a conversation: what it does is in the activity there.
pub struct Ran;
impl EventEmitter<Ran> for Mine {}

fn kept(cx: &App) -> String {
    format!("flows favorites {}", Workspace::of(cx).me.user.id)
}

impl Mine {
    pub fn new(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = cx.text("flows.mine.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = vec![
            cx.subscribe(&search, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
            cx.observe(&catalog, |this, _, cx| this.describe(cx)),
            cx.follow(&["automation."], Self::again),
            flow::follow(None, Self::again, cx),
        ];
        let favorites = Workspace::of(cx)
            .store
            .choice(&kept(cx))
            .unwrap_or_default();
        Self {
            asked: false,
            turn: 0,
            catalog,
            flows: Loaded::Waiting,
            made: HashMap::new(),
            search,
            status: "",
            starter: None,
            app: None,
            sort: None,
            outside: false,
            view: "",
            favorites,
            busy: vec![],
            manages: false,
            small: false,
            _subscriptions: subscriptions,
        }
    }
    /// The same beside a conversation.
    pub fn small(catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            small: true,
            ..Self::new(catalog, window, cx)
        }
    }
    /// It comes to be looked at.
    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.asked = true;
        self.read(cx);
    }
    fn again(&mut self, cx: &mut Context<Self>) {
        if self.asked {
            self.read(cx);
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = json!({ "format": "document" });
        self.turn += 1;
        let turn = self.turn;
        cx.read::<Plain<FlowList>>("", input, move |this, answer, cx| {
            // Of two that are on their way the one asked for first may come last.
            if this.turn != turn {
                return;
            }
            this.flows.take(answer.map(Flow::list));
            this.describe(cx);
        });
        cx.read::<ows_api::admin::Me>("", Default::default(), |this, answer, cx| {
            this.manages = answer.is_ok_and(|me| flow::manages(&me));
            cx.notify();
        });
    }
    fn describe(&mut self, cx: &mut Context<Self>) {
        let catalog = self.catalog.read(cx);
        let flows = self.flows.ready().into_iter().flatten();
        self.made = flows
            .map(|flow| (flow.id.clone(), Made::of(&flow.definition, catalog, cx)))
            .collect();
        cx.notify();
    }

    fn fits(&self, flow: &Flow, query: &str, cx: &App) -> bool {
        let me = &Workspace::of(cx).me.user.id;
        let in_view = match self.view {
            "owned" => flow.owner.id == *me,
            "shared" => flow.shared == Some(true),
            "favorites" => self.favorites.contains(&flow.id),
            "attention" => flow.needs_attention(),
            _ => true,
        };
        let Some(made) = self.made.get(&flow.id) else {
            return in_view;
        };
        let catalog = self.catalog.read(cx);
        in_view
            && (self.status.is_empty() || flow.state() == self.status)
            && self.starter.is_none_or(|starter| made.start == starter)
            && self
                .app
                .as_ref()
                .is_none_or(|app| made.apps.contains_key(app))
            && self.sort.is_none_or(|sort| made.sorts.contains(&sort))
            && (!self.outside
                || made
                    .calls
                    .iter()
                    .any(|id| catalog.effect(id) == Some("external")))
            && made.has(&flow.name, query)
    }
    /// Something besides the state they are in is chosen.
    fn is_narrowed(&self) -> bool {
        self.starter.is_some()
            || self.app.is_some()
            || self.sort.is_some()
            || self.outside
            || !self.view.is_empty()
    }
    fn is_filtered(&self) -> bool {
        self.is_narrowed() || !self.status.is_empty()
    }
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.starter, self.app, self.sort) = (None, None, None);
        (self.outside, self.view, self.status) = (false, "", "");
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }

    fn mark(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.favorites.iter().any(|one| one == id) {
            self.favorites.retain(|one| one != id);
        } else {
            self.favorites.push(id.to_owned());
        }
        Workspace::of(cx).store.choose(&kept(cx), &self.favorites);
        cx.notify();
    }

    fn switch(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let flows = self.flows.ready().into_iter().flatten();
        let Some(flow) = flows.into_iter().find(|flow| flow.id == id) else {
            return;
        };
        if !flow.enabled && flow.is_reviewed() {
            return open(Route::of(["flows", "f", id]), window, cx);
        }
        let (on, revision) = (!flow.enabled, flow.draft_revision);
        self.busy.push(id.to_owned());
        cx.notify();
        let done = {
            let id = id.to_owned();
            move |this: &mut Self,
                  answer: ows_ui::Answer<Value>,
                  window: &mut Window,
                  cx: &mut Context<Self>| {
                this.busy.retain(|busy| *busy != id);
                if let Err(error) = answer {
                    // Why it cannot be on is in its checks, which the flow itself shows.
                    toast_problem(&error, window, cx);
                }
                this.read(cx);
                cx.notify();
            }
        };
        if on {
            let input = json!({ "id": id, "revision": revision });
            cx.call_in::<Plain<FlowTurnon>>(window, input, done);
        } else {
            cx.call_in::<Plain<FlowTurnoff>>(window, json!({ "id": id }), done);
        }
    }

    /// The flows that fit what was looked for and chosen, once they are read.
    fn found(&self, cx: &App) -> Option<Vec<Flow>> {
        let query = self.search.read(cx).value().to_string();
        let flows = self.flows.ready()?.iter();
        let found = flows.filter(|flow| self.fits(flow, &query, cx));
        Some(found.cloned().collect())
    }
    /// They stand beside one that is open: each by what starts it, its name, and whether it is on.
    pub fn shorts(&self, cx: &App) -> Option<Vec<Short>> {
        let short = |flow: &Flow| {
            let event = self.catalog.read(cx).starts(&flow.definition);
            let starter = words::starter(
                &flow.definition,
                event.map(|event| event.description.as_str()),
                cx,
            );
            let state = cx.text(flow.state_words());
            Short {
                id: flow.id.clone(),
                name: flow.name.clone().into(),
                lead: format!("{state} \u{b7} {starter}").into(),
                sign: Sign::Of(words::starter_icon(&flow.definition)),
                troubled: flow.needs_attention(),
            }
        };
        Some(self.found(cx)?.iter().map(short).collect())
    }
    /// What stands over them there: the search, and what narrows them where something does.
    pub fn over(&self, cx: &mut Context<Self>) -> Div {
        let narrowed = self.is_filtered().then(|| {
            let clear = small_button("clear-filters")
                .ghost()
                .icon(glyph("filter_list"))
                .worded(cx.text("flows.activity.clearFilters"))
                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
                .named("clear-filters");
            row().px(px(10.)).pb(px(4.)).child(clear)
        });
        column()
            .flex_none()
            .child(lists::search(&self.search, cx))
            .children(narrowed)
    }
    /// What stands there instead of them.
    pub fn instead(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let none = match &self.flows {
            Loaded::Waiting => return Some(waiting_rows(6).into_any_element()),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return Some(failed(error, again, cx).into_any_element());
            }
            Loaded::Ready(flows) if flows.is_empty() => ("conversion_path", "flows.mine.empty"),
            Loaded::Ready(_) if self.found(cx)?.is_empty() => ("search", "flows.catalog.empty"),
            Loaded::Ready(_) => return None,
        };
        Some(empty(none.0, cx.text(none.1), None, cx).into_any_element())
    }

    /// Runs a flow that a person starts, where this person may.
    fn run_button(&self, flow: &Flow, cx: &mut Context<Self>) -> Option<Button> {
        let mine = flow.enabled_by.as_ref().map(|by| &by.id) == Some(&Workspace::of(cx).me.user.id);
        // What runs as the organization is started by those who look after its flows.
        let may = match flow.service {
            Some(_) => self.manages,
            None => mine,
        };
        let runs = flow.by_hand() && flow.enabled && flow.report_delivery.is_none() && may;
        runs.then(|| {
            let label = cx.text_with("flows.mine.run", &[("name", (&flow.name).into())]);
            let (flow, name, small) = (flow.clone(), flow.name.clone(), self.small);
            let id = SharedString::from(format!("run {}", flow.id));
            let run = icon_button(id, "play_arrow", label).on_click(cx.listener(
                move |_, _, window, cx| {
                    cx.stop_propagation();
                    let this = cx.entity().downgrade();
                    let then = move |run: &str, window: &mut Window, cx: &mut App| {
                        if small {
                            let _ = this.update(cx, |_, cx| cx.emit(Ran));
                        } else {
                            open(Route::of(["flows", "r", run]), window, cx);
                        }
                    };
                    start::run(&flow, then, window, cx);
                },
            ));
            run.named(format!("run {name}"))
        })
    }
    fn on_switch(&self, flow: &Flow, cx: &mut Context<Self>) -> Div {
        let id = flow.id.clone();
        let on = cx.text_with("flows.mine.toggle", &[("name", (&flow.name).into())]);
        let off = flow.can_edit != Some(true)
            || flow.is_reviewed() && !self.manages
            || self.busy.contains(&id);
        let switch = switch(SharedString::from(format!("on {id}")), cx)
            .checked(flow.enabled)
            .accessibility_label(on)
            .disabled(off)
            .on_click(cx.listener(move |this, _: &bool, window, cx| {
                cx.stop_propagation();
                this.switch(&id, window, cx);
            }));
        div()
            .relative()
            .child(switch)
            .named(format!("on {}", flow.name))
    }
    /// That a flow of another person is shared with this one, and by whom.
    fn shared(&self, flow: &Flow, cx: &App) -> Option<impl IntoElement + use<>> {
        (flow.shared == Some(true)).then(|| {
            let (paint, name) = (cx.paint(), (&flow.owner.name).into());
            let by = cx.text_with("flows.mine.sharedBy", &[("name", name)]);
            let words = cx.text("flows.mine.shared");
            let ground = paint.surface_container_high;
            let shared = chip(words, ground, paint.on_surface_variant)
                .id(SharedString::from(format!("shared {}", flow.id)))
                .gap(px(4.))
                .tip(by);
            signed(shared, "group")
        })
    }

    /// A flow beside a conversation: its name, and whether it is on.
    fn small_line(&self, flow: &Flow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let route = Route::of(["flows", "f", &flow.id]);
        let id = SharedString::from(format!("flow {}", flow.id));
        column_line(id, flow.name.clone(), 56., cx)
            .px(px(12.))
            .py(px(8.))
            .on_click(move |_, window, cx| open(route.clone(), window, cx))
            .child(quilt(&flow.definition, cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .items_to_start()
                    .gap(px(2.))
                    .child(div().w_full().child(cut_in(flow.name.clone(), 2)))
                    .children(self.shared(flow, cx)),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(4.))
                    .children(self.run_button(flow, cx))
                    .child(self.on_switch(flow, cx)),
            )
            .named(format!("flow {}", flow.name))
    }
    fn small_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let none = |words: SharedString, cx: &App| {
            let none = div().py(px(8.)).says(words);
            none.text_color(cx.paint().on_surface_variant)
        };
        let flows = match &self.flows {
            Loaded::Waiting => return waiting_rows(4).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(flows) if flows.is_empty() => {
                return none(cx.text("flows.mine.empty"), cx).into_any_element();
            }
            Loaded::Ready(flows) => flows,
        };
        let names = column_names(cx)
            .child(div().flex_1().says(cx.text("flows.mine.name")))
            .child(div().flex_none().says(cx.text("flows.mine.on")));
        let lines = flows.iter().map(|flow| self.small_line(flow, cx));
        let lines: Vec<_> = lines.map(IntoElement::into_any_element).collect();
        column()
            .gap(px(4.))
            .children(self.notices(flows, cx))
            .child(names)
            .children(lines)
            .into_any_element()
    }

    fn line(&self, flow: &Flow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = flow.id.clone();
        let marked = self.favorites.contains(&id);
        let event = self.catalog.read(cx).starts(&flow.definition).cloned();
        let starter = words::starter(
            &flow.definition,
            event.as_ref().map(|event| event.description.as_str()),
            cx,
        );
        let next = flow
            .schedule
            .as_ref()
            .and_then(|schedule| schedule.next.as_ref());
        let next = next.filter(|_| flow.enabled).and_then(|next| {
            let at: jiff::Timestamp = next.at.parse().ok()?;
            let when = words::when(at.as_millisecond(), cx);
            Some(cx.text_with("flows.schedule.nextRow", &[("when", when.into())]))
        });
        let name = flow.name.clone();
        let last = match &flow.last_run {
            Some(run) => {
                let route = Route::of(["flows", "r", &run.id]);
                let words = format!(
                    "{} \u{b7} {}",
                    cx.text(&format!("flows.state.{}", run.state)),
                    words::when(run.at as i64, cx)
                );
                state_of(&run.state, words, cx)
                    .id(SharedString::from(format!("last {id}")))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        open(route.clone(), window, cx);
                    })
                    .named(format!("last {name}"))
                    .into_any_element()
            }
            None => "\u{2014}".into_any_element(),
        };
        let favorite = cx.text_with("flows.catalog.favorite", &[("name", (&flow.name).into())]);
        let star = tiny_icon_button(
            SharedString::from(format!("star {id}")),
            if marked { "star-fill" } else { "star" },
            favorite,
        )
        .on_click(cx.listener({
            let id = id.clone();
            move |this, _, _, cx| {
                cx.stop_propagation();
                this.mark(&id, cx);
            }
        }))
        .named(format!("star {}", flow.name));
        let shared = self.shared(flow, cx);
        let (switch, run) = (self.on_switch(flow, cx), self.run_button(flow, cx));
        let reports = flow.report_delivery.as_ref().and(flow.service.as_ref());
        let report = reports.map(|service| {
            let label = cx.text_with("flows.report.share", &[("name", (&service.name).into())]);
            let (flow, flow_name) = (flow.clone(), flow.name.clone());
            let name = SharedString::from(format!("report {id}"));
            // Its words are as long as the account's name: they stand under the state, where the line has room.
            crate::editor::form::link(name, "", label, cx)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    report::share(&flow, window, cx);
                })
                .named(format!("report {}", flow_name))
        });
        let route = Route::of(["flows", "f", &flow.id]);
        let line = SharedString::from(format!("flow {}", flow.id));
        column_line(line, flow.name.clone(), 72., cx)
            .on_click(move |_, window, cx| open(route.clone(), window, cx))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .child(quilt(&flow.definition, cx))
                    .child(
                        div()
                            .min_w_0()
                            .ms(px(12.))
                            .me(px(4.))
                            .child(cut_in(flow.name.clone(), 2)),
                    )
                    .child(star)
                    .children(shared.map(|shared| div().ms(px(8.)).flex_none().child(shared))),
            )
            .child(
                column()
                    .w(px(STARTER))
                    .flex_none()
                    .child(cut_in(starter, 2))
                    .children(next.map(|next| quiet(next, cx))),
            )
            .child(row().w(px(LAST)).flex_none().child(last))
            .child(
                column()
                    .w(px(STATE))
                    .flex_none()
                    .items_to_end()
                    .child(
                        row()
                            .gap(px(8.))
                            .text_color(cx.paint().on_surface_variant)
                            .says(cx.text(flow.state_words()))
                            .children(run)
                            .child(switch),
                    )
                    .children(report),
            )
            .named(format!("flow {}", flow.name))
    }

    /// Those of the shown ones that ask for the person.
    fn notices(&self, flows: &[Flow], cx: &App) -> Vec<Div> {
        let paint = cx.paint();
        flows
            .iter()
            .filter_map(|flow| {
                let name = (&flow.name).into();
                let said = if let Some(paused) = &flow.paused {
                    let reason = (&paused.reason).into();
                    cx.text_with("flows.mine.paused", &[("name", name), ("reason", reason)])
                } else {
                    let failing = flow.failing.as_ref()?;
                    let message = failing.error.as_ref().map(|error| error.message.clone());
                    cx.text_with(
                        "flows.mine.failing",
                        &[
                            ("name", name),
                            ("count", failing.runs.into()),
                            ("message", message.unwrap_or_default().into()),
                        ],
                    )
                };
                let route = Route::of(["flows", "f", &flow.id]);
                let icon = match flow.paused {
                    Some(_) => "pause_circle",
                    None => "error",
                };
                Some(
                    row()
                        .gap(px(10.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .bg(paint.error_container)
                        .text_color(paint.on_error_container)
                        .child(symbol(icon).size(px(18.)))
                        .child(div().flex_1().min_w_0().says(said))
                        .child(
                            small_button(SharedString::from(format!("attend {}", flow.id)))
                                .worded(cx.text("flows.mine.open"))
                                .on_click(move |_, window, cx| open(route.clone(), window, cx)),
                        ),
                )
            })
            .collect()
    }

    /// What the flows are chosen by: how they stand, beside the ways one begins; a word; and what they are made of.
    fn filters(&self, cx: &mut Context<Self>) -> Div {
        use crate::model::schedule::Start;
        let this = cx.entity();
        let begins = home::begins(false, cx);
        let named = |all: &[(&'static str, &str)]| -> Vec<(&'static str, SharedString)> {
            all.iter()
                .map(|(key, label)| (*key, cx.text(label)))
                .collect()
        };
        let set = |change: fn(&mut Self, &'static str)| {
            let this = this.clone();
            move |value: &'static str, _: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    change(this, value);
                    cx.notify();
                });
            }
        };
        let mut starters = vec![(None, cx.text("flows.mine.starters"))];
        starters.extend(Start::ALL.map(|start| (Some(start), cx.text(start.label()))));
        let mut sorts = vec![((None, false), cx.text("flows.mine.steps"))];
        let kinds = Sort::ALL.into_iter().filter(|sort| *sort != Sort::Event);
        sorts.extend(kinds.map(|sort| ((Some(sort), false), cx.text(sort.label()))));
        sorts.push(((None, true), cx.text("flows.mine.external")));
        let mut apps: Vec<_> = self
            .made
            .values()
            .flat_map(|made| made.apps.iter().map(|(app, group)| (app.clone(), *group)))
            .collect();
        apps.sort();
        apps.dedup();
        let title = cx.text("flows.catalog.apps");
        let mut offers = vec![Offer::new("", title.clone())];
        let named_apps = apps
            .iter()
            .map(|(app, group)| Offer::new(app.to_string(), app.clone()).group(cx.text(group)));
        offers.extend(named_apps);
        let holds = self.app.clone().unwrap_or_default();
        let of = this.clone();
        let by_app = move |app: String, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.app = (!app.is_empty()).then(|| app.into());
                cx.notify();
            });
        };
        let of = this.clone();
        let by_starter = move |starter, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                this.starter = starter;
                cx.notify();
            });
        };
        let of = this.clone();
        let by_step = move |step, _: &mut Window, cx: &mut App| {
            of.update(cx, |this, cx| {
                (this.sort, this.outside) = step;
                cx.notify();
            });
        };
        let step = (self.sort, self.outside);
        let filter = quiet(cx.text("flows.mine.filter"), cx).text_size(px(14.));
        let by_status = set(|this, value| this.status = value);
        let statuses = named(&STATUSES);
        let begins = row()
            .gap(px(12.))
            .child(filter)
            .child(soft("filter-status", &self.status, statuses, cx, by_status))
            .child(div().flex_1())
            .child(begins);
        let by_view = set(|this, value| this.view = value);
        let choices = row()
            .gap(px(8.))
            .child(narrows(
                "filter-starter",
                &self.starter,
                starters,
                cx,
                by_starter,
            ))
            .child(narrowed("filter-app", title, &holds, offers, by_app, cx))
            .child(narrows("filter-step", &step, sorts, cx, by_step))
            .child(narrows(
                "filter-view",
                &self.view,
                named(&VIEWS),
                cx,
                by_view,
            ))
            .when(
                self.is_filtered() || !self.search.read(cx).value().is_empty(),
                |filters| {
                    filters.child(
                        small_button("clear-filters")
                            .ghost()
                            .worded(cx.text("flows.activity.clearFilters"))
                            .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
                            .named("clear-filters"),
                    )
                },
            );
        column()
            .gap(px(12.))
            .child(begins)
            .child(finds("search-flows", &self.search, cx))
            .child(choices)
    }
}

impl Render for Mine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.small {
            return column().child(self.small_body(cx));
        }
        let body = match &self.flows {
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(flows) if flows.is_empty() => {
                let (title, lead) = (cx.text("flows.mine.empty"), cx.text("flows.mine.emptyHint"));
                let begins = home::begins(false, cx);
                nothing(title, lead, Some(begins), cx).into_any_element()
            }
            Loaded::Ready(_) => {
                let shown = self.found(cx).unwrap_or_default();
                let notices = self.notices(&shown, cx);
                let list = if shown.is_empty() {
                    // Only the state was chosen, or something was looked for as well.
                    let words = !self.search.read(cx).value().trim().is_empty();
                    let none = if words || self.is_narrowed() {
                        "flows.catalog.empty"
                    } else {
                        "flows.mine.noMatches"
                    };
                    let none = div().py(px(14.)).says(cx.text(none));
                    none.text_color(cx.paint().on_surface_variant)
                } else {
                    let title = |id: &str| div().flex_none().says(cx.text(id));
                    let names = column_names(cx)
                        .child(title("flows.mine.name").flex_1())
                        .child(title("flows.mine.starter").w(px(STARTER)))
                        .child(title("flows.mine.lastRun").w(px(LAST)))
                        .child(title("flows.activity.state").w(px(STATE)).text_end());
                    let lines: Vec<_> = shown.iter().map(|flow| self.line(flow, cx)).collect();
                    column()
                        .gap(px(4.))
                        .child(names)
                        .children(lines.into_iter().map(IntoElement::into_any_element))
                };
                column()
                    .gap(px(12.))
                    .child(self.filters(cx))
                    .children(notices)
                    .child(list)
                    .into_any_element()
            }
        };
        let tabs = flow_tabs("mine", cx);
        place(cx.text("flows.nav.label"), Some(tabs), body, cx)
    }
}
