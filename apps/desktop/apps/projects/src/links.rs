//! What the project leans on: other projects that come first, an earlier one to learn from, and the flows that work
//! for it.

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, input::InputState};
use ows_api::projects::project_get::Project;
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, When, Words, Workspace,
    beside::ask,
    cut::cut,
    open,
    parts::{
        Ask, Pressed, Worded, bare, column, field, glyph, measured, quiet, row, small_button,
        symbol, toast_problem, waiting, waiting_rows,
    },
    pieces::star,
};
use serde_json::json;

use crate::{
    bits::{again, assistant, section_head, small, state_badge, tool, whose},
    form::written,
    goal::{Goal, Record, bound, name_of, zone},
    link,
    reference::{Counts, PARTS},
    sources::{self, Item, Kind, PROJECT, Row, ms},
    task,
};

/// Which of the three sections it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which {
    Related,
    Reference,
    Automation,
}
impl Which {
    fn kind(self) -> Kind {
        match self {
            Self::Related => Kind::Dependency,
            Self::Reference => Kind::Reference,
            Self::Automation => Kind::Flow,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Related => "related",
            Self::Reference => "reference",
            Self::Automation => "automation",
        }
    }
}

pub struct Links {
    goal: Entity<Goal>,
    which: Which,
    /// The link that is unfolded.
    shown: Option<String>,
    /// The flows of the earlier project that is unfolded.
    flows: Option<(String, Loaded<Vec<Item>>)>,
    busy: bool,
    /// The flow that was copied last, with its name.
    copied: Option<(String, String)>,
    /// How wide the section is, as it was drawn last.
    room: f32,
    _heard: Subscription,
}
/// Up to which width each link has several lines, in the place of columns with a head.
const NARROW: f32 = 680.;
impl Links {
    pub fn new(goal: Entity<Goal>, which: Which, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&goal, |_, _, cx| cx.notify());
        Self {
            goal,
            which,
            shown: None,
            flows: None,
            busy: false,
            copied: None,
            room: 0.,
            _heard: heard,
        }
    }
    fn unfold(&mut self, one: &Row, cx: &mut Context<Self>) {
        let id = one.binding.id.clone();
        self.shown = Some(id.clone()).filter(|id| self.shown.as_ref() != Some(id));
        let project = one.item.as_ref().and_then(|item| item.project.clone());
        if let (Some(project), Which::Reference, Some(_)) = (project, self.which, &self.shown) {
            self.flows = Some((id.clone(), Loaded::Waiting));
            let zone = zone(cx);
            cx.work(
                move |api| sources::rows(&api, &project, &[Kind::Flow], &zone, (0, 0)),
                move |this, rows, _| {
                    if this.flows.as_ref().is_some_and(|flows| flows.0 == id) {
                        let flows = rows.into_iter().filter_map(|row| row.item).collect();
                        this.flows = Some((id, Loaded::Ready(flows)));
                    }
                },
            );
        }
        cx.notify();
    }
    fn ask_unlink(&mut self, one: Row, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let goal = self.goal.clone();
        let lead = if one.kind == Kind::Flow {
            "projects.links.unlinkFlow"
        } else {
            "projects.links.unlinkProject"
        };
        let title = cx.text_with("projects.links.unlink", &[("name", name.into())]);
        let ask = Ask::new(title, cx.text("projects.links.remove"));
        let mut ask = ask.width(440.).keeps(cx.text("projects.links.keep"));
        ask.danger = true;
        ask.sure(
            cx.text(lead),
            move |window, cx| goal.update(cx, |goal, cx| goal.unlink(&one.binding, window, cx)),
            window,
            cx,
        );
    }
    /// Copies a flow of the earlier project: the copy is off until someone has looked at it.
    fn ask_copy(&mut self, flow: Item, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let name = cx.text_with(
            "projects.panel.flowName",
            &[
                ("project", goal.title.clone().into()),
                ("flow", flow.title.clone().into()),
            ],
        );
        let line = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let from = cx.text_with(
            "projects.links.copyFrom",
            &[("name", flow.title.clone().into())],
        );
        let (view, shown) = (cx.entity(), line.clone());
        Ask::new(
            cx.text("projects.links.copyTitle"),
            cx.text("projects.panel.copyFlow"),
        )
        .width(520.)
        .open(
            move |_, cx| {
                column()
                    .gap(px(12.))
                    .child(div().child(from.clone()))
                    .child(field(
                        cx.text("projects.links.copyName"),
                        written(&shown, "copy-name", false, cx),
                        cx,
                    ))
                    .child(quiet(cx.text("projects.links.flowDraft"), cx))
                    .into_any_element()
            },
            move |window, cx| {
                let name = line.read(cx).value().trim().to_owned();
                if !name.is_empty() {
                    view.update(cx, |this, cx| this.copy(flow.id.clone(), name, window, cx));
                }
                false
            },
            window,
            cx,
        );
    }
    fn copy(&mut self, id: String, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let goal = self.goal.read(cx);
        let (project, workspace) = (goal.id.clone(), goal.workspace());
        let called = name.clone();
        let copy = move |api: ows_client::Api| {
            let flow = api.call_value("automation.flow.get", &json!({ "id": id }))?;
            let input = json!({ "definition": flow["definition"], "name": name });
            let made = api.call_value("automation.flow.create", &input)?;
            let made = made["id"].as_str().unwrap_or_default().to_owned();
            let input = bound(&project, &workspace, Kind::Flow.resource(), &made);
            api.call_value(&format!("{PROJECT}.bind"), &input)?;
            Ok::<_, CallError>(made)
        };
        cx.work_in(window, copy, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(made) => {
                    window.close_dialog(cx);
                    this.copied = Some((made, called));
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.goal.update(cx, |goal, cx| goal.read(cx));
            cx.notify();
        });
    }

    fn is_narrow(&self) -> bool {
        self.room > 0. && self.room <= NARROW
    }
    /// The four columns: what it is, whose, when, and how it stands.
    fn columns(cells: [AnyElement; 4]) -> Div {
        let [name, owner, time, state] = cells;
        let part = |cell: AnyElement| div().flex_1().min_w_0().child(cell);
        let mut name = part(name);
        name.style().flex_grow = Some(2.);
        row()
            .gap(px(16.))
            .child(name)
            .child(part(owner))
            .child(part(time))
            .child(div().flex_none().w(px(110.)).child(state))
    }
    /// When the project ends or was put away, or how the flow ran last.
    fn time_of(&self, item: &Item, cx: &App) -> Div {
        let clock = cx.clock();
        let day = |at: i64| clock.dated(clock.at(at).date());
        match self.which {
            Which::Automation => match &item.run {
                None => div().child(cx.text("projects.links.never")),
                Some(run) => {
                    let words = cx.text(&format!("projects.panel.run.{}", run.state));
                    let is_failed = run.state == "failed";
                    let words = div()
                        .when(is_failed, |words| words.text_color(cx.paint().error))
                        .child(words);
                    let when = small(cx.short(run.at), false, cx);
                    if self.is_narrow() {
                        row().gap(px(8.)).child(words).child(when)
                    } else {
                        column().child(words).child(when)
                    }
                }
            },
            which => {
                let project = item.project.as_ref();
                let date = project.and_then(|project| {
                    if which == Which::Reference {
                        project.archived_at.as_deref().and_then(ms)
                    } else {
                        project.deadline()
                    }
                });
                div().child(date.map_or("\u{2014}".into(), day))
            }
        }
    }
    fn time_words(&self) -> &'static str {
        match self.which {
            Which::Related => "projects.links.deadline",
            Which::Reference => "projects.links.archiveDate",
            Which::Automation => "projects.links.lastRun",
        }
    }
    fn draw_line(&self, one: &Row, edits: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let Some(item) = &one.item else {
            let words = cx.text("projects.panel.unavailable");
            let label = cx.text(&format!("projects.panel.kind.{}", one.kind.id()));
            return row()
                .justify_between()
                .px(px(12.))
                .py(px(10.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .child(div().child(words))
                .children(edits.then(|| self.draw_unlink(one, label.to_string(), cx)))
                .into_any_element();
        };
        let is_open = self.shown.as_ref() == Some(&one.binding.id);
        let owner = item.owner.as_ref().map(|owner| {
            let who = (owner.id.as_str(), owner.name.as_str());
            whose("owner", who, owner.picture.clone(), 24., cx)
        });
        let state = (!item.status.is_empty()).then(|| state_badge(&item.status, cx));
        let sign = if is_open {
            "keyboard_arrow_down"
        } else {
            "chevron_right"
        };
        let shown = one.clone();
        let name = row()
            .id(SharedString::from(format!("linked {}", one.binding.id)))
            .aria_label(item.title.clone())
            .aria_expanded(is_open)
            .relative()
            .max_w_full()
            .min_h(px(36.))
            .ml(px(-8.))
            .px(px(8.))
            .gap(px(6.))
            .rounded(px(8.))
            .font_weight(MEDIUM)
            .when(is_open, |name| name.text_color(paint.primary))
            .hover(|name| name.text_color(paint.primary))
            .pressed(paint.focus_ring)
            .on_click(cx.listener(move |this, _, _, cx| this.unfold(&shown, cx)))
            .child(symbol(sign).size(px(18.)).flex_none())
            .child(div().min_w_0().truncate().child(cut(item.title.clone())))
            .named(format!("linked {}", item.title));
        let name = row().min_w_0().child(name);
        let time = self.time_of(item, cx);
        let line = if self.is_narrow() {
            let part = |label: SharedString, value: AnyElement| {
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(quiet(label, cx))
                    .child(value)
            };
            let owner =
                owner.map(|owner| part(cx.text("projects.links.owner"), owner.into_any_element()));
            column()
                .gap(px(8.))
                .px(px(8.))
                .py(px(12.))
                .child(
                    row()
                        .justify_between()
                        .gap(px(8.))
                        .child(name.flex_1())
                        .children(state),
                )
                .children(owner)
                .child(part(cx.text(self.time_words()), time.into_any_element()))
        } else {
            Self::columns([
                name.into_any_element(),
                row().children(owner).into_any_element(),
                time.into_any_element(),
                row().children(state).into_any_element(),
            ])
            .px(px(12.))
            .py(px(12.))
        };
        let more = is_open.then(|| self.draw_more(one, item, edits, cx));
        column()
            .border_b_1()
            .border_color(paint.outline_variant)
            .when(is_open, |all| all.bg(paint.surface_container_low))
            .child(line)
            .children(more)
            .into_any_element()
    }
    fn draw_unlink(&self, one: &Row, name: String, cx: &mut Context<Self>) -> AnyElement {
        let gone = one.clone();
        let named = format!("unlink {name}");
        let id = SharedString::from(format!("unlink {}", one.binding.id));
        let button = tool(id, "", cx.text("projects.panel.unlink"), cx);
        button
            .text_color(cx.paint().on_surface_variant)
            .disabled(self.goal.read(cx).busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_unlink(gone.clone(), name.clone(), window, cx);
            }))
            .named(named)
            .into_any_element()
    }
    fn draw_more(&self, one: &Row, item: &Item, edits: bool, cx: &mut Context<Self>) -> AnyElement {
        let is_flow = self.which == Which::Automation;
        let label = if is_flow {
            "projects.links.openFlow"
        } else {
            "projects.links.openProject"
        };
        let see = item.route.clone().map(|to| {
            tool("open-linked", "", cx.text(label), cx)
                .ml(px(-10.))
                .child(glyph("open_in_new").size(px(16.)))
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named("open-linked")
        });
        let about = match (&item.project, self.which) {
            (_, Which::Automation) => Some(draw_flow(item, cx).into_any_element()),
            (Some(project), Which::Related) => Some(draw_project(project, cx)),
            _ => None,
        };
        let past = item.project.as_ref();
        let past = past.filter(|_| self.which == Which::Reference);
        let past = past.map(|project| {
            if project.state == "archived" {
                self.draw_preparation(one, project, edits, cx)
            } else {
                quiet(cx.text("projects.panel.unavailable"), cx).into_any_element()
            }
        });
        let unlink = edits.then(|| self.draw_unlink(one, item.title.clone(), cx));
        let (left, right) = if self.is_narrow() {
            (8., 8.)
        } else {
            (36., 16.)
        };
        column()
            .pl(px(left))
            .pr(px(right))
            .pb(px(14.))
            .gap(px(8.))
            .children(about)
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(12.))
                    .child(row().children(see))
                    .children(unlink),
            )
            .children(past)
            .into_any_element()
    }
    /// What the earlier project had, each to be made a task of, and its flows to be copied.
    fn draw_preparation(
        &self,
        one: &Row,
        past: &Arc<Project>,
        edits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let counts = Counts::of(past).0;
        let faces = past
            .participants
            .iter()
            .enumerate()
            .map(|(at, one)| whose(("who", at), (&one.user_id, &name_of(one)), None, 20., cx));
        let lines = PARTS.iter().zip(counts).filter(|part| part.1 > 0);
        let lines = lines.map(|((id, _), count)| {
            let title = cx.text(&format!("projects.panel.check.{id}"));
            let words = cx.text_with("projects.panel.precedent", &[("count", count.into())]);
            let make = edits.then(|| {
                let (goal, title) = (self.goal.clone(), title.to_string());
                let named = SharedString::from(format!("prepare {id}"));
                tool(named.clone(), "", cx.text("projects.panel.createTask"), cx)
                    .disabled(self.busy)
                    .on_click(move |_, window, cx| {
                        let draft = task::Draft {
                            title: title.clone(),
                            ..task::Draft::default()
                        };
                        task::create(&goal, draft, window, cx);
                    })
                    .named(named)
            });
            row()
                .justify_between()
                .gap(px(8.))
                .min_h(px(44.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap_x(px(10.))
                        .gap_y(px(2.))
                        .child(title)
                        .child(small(words, false, cx)),
                )
                .children(make)
        });
        let lines = lines.collect::<Vec<_>>();
        // Two stand beside each other where there is room for both.
        let is_wide = self.room > 840.;
        let half = px((self.room - 36. - 16. - 32. - 32.) / 2.);
        let lines = lines
            .into_iter()
            .map(|line| if is_wide { line.w(half) } else { line.w_full() });
        let flows = self.flows.as_ref();
        let flows = flows.filter(|flows| flows.0 == one.binding.id && edits);
        let is_read = flows.is_none_or(|flows| flows.1.ready().is_some());
        let reading = (!is_read).then(|| div().h(px(3.)).child(waiting(cx)));
        let flows = flows
            .and_then(|flows| flows.1.ready())
            .filter(|flows| !flows.is_empty());
        let flows = flows.map(|flows| {
            let lines = flows.iter().map(|flow| {
                let taken = flow.clone();
                let id = SharedString::from(format!("copy {}", flow.id));
                let copy = tool(id, "", cx.text("projects.panel.copyFlow"), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.ask_copy(taken.clone(), window, cx);
                    }))
                    .named(format!("copy {}", flow.title));
                let id = SharedString::from(format!("flow {}", flow.id));
                let see = flow.route.clone().map(|to| {
                    tool(id, "", flow.title.clone(), cx)
                        .ml(px(-10.))
                        .child(glyph("open_in_new").size(px(16.)))
                        .on_click(move |_, window, cx| open(to.clone(), window, cx))
                });
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(row().min_w_0().children(see))
                    .child(copy)
            });
            column()
                .gap(px(6.))
                .child(title_of(cx.text("projects.links.workflows")))
                .child(quiet(cx.text("projects.panel.flowCopyNotice"), cx))
                .children(lines.collect::<Vec<_>>())
        });
        let plan = cx.text_with(
            "projects.panel.plan",
            &[("title", past.title.clone().into())],
        );
        let people = (!past.participants.is_empty()).then(|| {
            row()
                .flex_wrap()
                .gap_x(px(16.))
                .gap_y(px(6.))
                .child(quiet(cx.text("projects.links.historyPeople"), cx))
                .children(faces.collect::<Vec<_>>())
        });
        column()
            .p(px(16.))
            .gap(px(10.))
            .rounded(px(12.))
            .bg(paint.surface)
            .child(title_of(plan))
            .children(people)
            .child(row().flex_wrap().gap_x(px(32.)).children(lines))
            .child(quiet(cx.text("projects.panel.noCopy"), cx))
            .children(reading)
            .children(flows)
            .into_any_element()
    }
}
fn title_of(words: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(MEDIUM)
        .child(words.into())
}
/// Whether the flow runs as it was edited last, with the way to its last run.
fn draw_flow(item: &Item, cx: &App) -> Div {
    let words = if item.status == "disabled" {
        Some("projects.links.off")
    } else {
        item.current.map(|current| {
            if current {
                "projects.links.current"
            } else {
                "projects.links.changed"
            }
        })
    };
    let run = item.run.as_ref().filter(|run| !run.id.is_empty());
    let run = run.map(|run| {
        let to = Route::of(["flows", "r", run.id.as_str()]);
        tool("open-run", "", cx.text("projects.links.openRun"), cx)
            .child(glyph("open_in_new").size(px(16.)))
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named("open-run")
    });
    row()
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(6.))
        .children(words.map(|words| quiet(cx.text(words), cx)))
        .children(run)
}
fn draw_project(project: &Project, cx: &App) -> AnyElement {
    let note = project
        .archive_snapshot
        .as_ref()
        .and_then(|kept| kept["note"].as_str());
    let note = note.filter(|note| !note.is_empty()).map(|note| {
        quiet(
            cx.text_with(
                "projects.panel.archiveNote",
                &[("note", note.to_owned().into())],
            ),
            cx,
        )
    });
    let faces = project
        .participants
        .iter()
        .enumerate()
        .map(|(at, one)| whose(("who", at), (&one.user_id, &name_of(one)), None, 24., cx));
    column()
        .gap(px(8.))
        .children(project.summary.clone().map(|summary| div().child(summary)))
        .children(note)
        .child(
            row()
                .flex_wrap()
                .gap(px(4.))
                .child(quiet(cx.text("projects.links.team"), cx))
                .children(faces.collect::<Vec<_>>()),
        )
        .into_any_element()
}

impl Render for Links {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let (edits, kind) = (goal.editable(), self.which.kind());
        let is_read = self.goal.read(cx).rows.ready().is_some();
        let rows = self.goal.read(cx).all();
        let rows = rows
            .iter()
            .filter(|row| row.kind == kind)
            .cloned()
            .collect::<Vec<_>>();
        // One earlier project is what the section is about, so it is open at once.
        if self.which == Which::Reference && rows.len() == 1 && self.flows.is_none() {
            self.shown = None;
            self.unfold(&rows[0], cx);
        }
        let add = edits.then(|| {
            let goal = self.goal.clone();
            small_button("link-more")
                .primary()
                .h(px(32.))
                .px(px(14.))
                .icon(glyph("link").size(px(16.)))
                .worded(cx.text(&format!("projects.panel.add.{}", kind.id())))
                .disabled(self.busy)
                .on_click(move |_, window, cx| link::open(&goal, kind, window, cx))
                .named("link-more")
        });
        let is_flows = self.which == Which::Automation;
        let asks = is_flows && edits && Workspace::of(cx).has("copilot");
        let asks = asks.then(|| {
            bare(small_button("ask-secretary"), cx)
                .child(star(16.))
                .worded(cx.text("projects.secretary.workflow"))
                .on_click(|_, window, cx| {
                    let words = cx.text("projects.secretary.flowPrompt").to_string();
                    ask(assistant(words), window, cx);
                })
                .named("ask-secretary")
        });
        let studio = is_flows.then(|| {
            tool("open-studio", "", cx.text("projects.panel.studio"), cx)
                .child(glyph("open_in_new").size(px(16.)))
                .on_click(|_, window, cx| open(Route::of(["flows", "mine"]), window, cx))
                .named("open-studio")
        });
        let tools = row()
            .flex_wrap()
            .gap(px(6.))
            .children(asks)
            .children(studio)
            .children(add)
            .child(again(&self.goal, cx));
        let hint = match self.which {
            Which::Related => "projects.links.relatedHint",
            Which::Reference => "projects.links.referenceHint",
            Which::Automation => "projects.links.flowHint",
        };
        let body = if rows.is_empty() && !is_read {
            waiting_rows(3)
        } else if rows.is_empty() {
            let words = cx.text(&format!("projects.panel.empty.{}", self.which.id()));
            quiet(words, cx).text_size(px(14.)).line_height(px(22.))
        } else {
            let first = if is_flows {
                "projects.links.flow"
            } else {
                "projects.links.project"
            };
            let name = |label: &str| {
                div()
                    .truncate()
                    .child(cut(cx.text(label)))
                    .into_any_element()
            };
            let head = (!self.is_narrow()).then(|| {
                Self::columns([
                    name(first),
                    name("projects.links.owner"),
                    name(self.time_words()),
                    name("projects.links.state"),
                ])
                .px(px(12.))
                .py(px(10.))
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .border_b_1()
                .border_color(paint.outline_variant)
            });
            let lines = rows.iter().map(|one| self.draw_line(one, edits, cx));
            let lines = lines.collect::<Vec<_>>();
            column()
                .child(quiet(cx.text(hint), cx).mb(px(10.)))
                .children(head)
                .children(lines)
        };
        let title = cx.text(&format!("projects.panel.title.{}", self.which.id()));
        let copied = self.copied.as_ref().map(|(id, name)| {
            let to = Route::of(["flows", "f", id.as_str()]);
            let see = tool("open-copied", "", name.clone(), cx)
                .child(glyph("open_in_new").size(px(16.)))
                .on_click(move |_, window, cx| open(to.clone(), window, cx));
            row()
                .relative()
                .flex_wrap()
                .gap(px(8.))
                .px(px(16.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(paint.surface_container_low)
                .child(cx.text("projects.links.copySuccess"))
                .child(see)
                .named("flow-copied")
        });
        let measure = measured(
            |this: &mut Self, room, cx| {
                let now = f32::from(room.width);
                if std::mem::replace(&mut this.room, now) != now {
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .gap(px(14.))
            .child(measure)
            .child(section_head(title, tools))
            .children(copied)
            .child(body)
    }
}
