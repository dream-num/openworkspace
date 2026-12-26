//! The frame of the editor: what the flow says about itself on top, the chart with its tools, and one panel beside it.

use super::{Editor, Side, Status, export, sides::drift, test::Test};
use crate::{
    chart::Chart,
    flow::{Flow, needs_review},
    model::{schedule::Start, tree::STARTER},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable, Pixels, Render, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_api::Capability;
use ows_ui::{
    Loaded, Named, Paints, Route, Words, Workspace, apart,
    cards::Tone,
    pane::Pane,
    parts::{
        Worded, banner, column, glyph, icon_button, measured, menu_item, row, small_button,
        small_input, waiting,
    },
    place::Head,
};
use serde_json::json;

/// From how much room on the buttons of the head have words.
const CHECKS_FROM: f32 = 680.;
const RUNS_FROM: f32 = 820.;

/// The button of the panel that is shown.
fn shown(button: Button, on: bool, cx: &App) -> Button {
    let paint = cx.paint();
    match on {
        true => button
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container),
        false => button,
    }
}

impl Editor {
    /// A strip about the whole flow, with what can be done about it.
    fn strip(icon: &str, text: impl Into<SharedString>, act: Option<Button>, cx: &App) -> Div {
        banner(icon, text, cx).children(act.map(|act| div().flex_none().child(act)))
    }

    fn strips(&mut self, flow: &Flow, cx: &mut Context<Self>) -> Vec<Div> {
        let mut strips = vec![];
        if let Some(problem) = &self.problem {
            strips.push(Self::strip("error", problem.clone(), None, cx).named("problem"));
        }
        if let Some(paused) = &flow.paused
            && !paused.reason.contains("paused_schema_drift")
        {
            let words = [("reason", (&paused.reason).into())];
            let said = cx.text_with("flows.editor.paused", &words);
            strips.push(Self::strip("pause_circle", said, None, cx).named("paused"));
        }
        if !self.is_editable() {
            let words = [("name", (&flow.owner.name).into())];
            let copy = small_button("make-copy")
                .worded(cx.text("flows.editor.copy"))
                .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx)))
                .named("make-copy");
            let said = cx.text_with("flows.editor.readOnly", &words);
            strips.push(Self::strip("visibility", said, Some(copy), cx));
        }
        for (at, newer) in flow.node_upgrades.iter().flatten().enumerate() {
            let latest = newer.latest_version;
            let words = [
                ("name", (&newer.node_name).into()),
                ("pinned", newer.pinned_version.into()),
                ("latest", latest.into()),
            ];
            let upgrade = self.is_editable().then(|| {
                let words = [("latest", latest.into())];
                let pointer = format!("{}/with/nodeVersion", newer.pointer);
                let id = SharedString::from(format!("upgrade {at}"));
                small_button(id.clone())
                    .worded(cx.text_with("flows.datasync.upgradeVersion", &words))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.put(&pointer, Some(json!(latest)), cx);
                        if let Some(flow) = this.flow.ready_mut() {
                            flow.upgraded(&pointer);
                        }
                    }))
                    .named(id)
            });
            let said = cx.text_with("flows.datasync.newerVersionBanner", &words);
            strips.push(Self::strip("info", said, upgrade, cx));
        }
        let paused = flow.paused.as_ref().map(|paused| paused.reason.clone());
        if let Some(reason) = paused.filter(|reason| reason.contains("paused_schema_drift")) {
            strips.extend(self.drifted(reason, cx));
        }
        strips
    }

    /// The flow stopped because the columns it reads are others now: which, and the way to accept them.
    fn drifted(&mut self, reason: String, cx: &mut Context<Self>) -> Vec<Div> {
        let ask = json!({ "flowId": self.id });
        let known = self
            .fact(ows_api::automation::DatasyncSchemaList::ID, ask, cx)
            .ready();
        let known = known.as_ref().and_then(|known| known["schemas"].as_array());
        let title = cx.text("flows.datasync.schemaDriftTitle");
        let mut strips = vec![];
        for (step, said) in known.into_iter().flatten().filter_map(|one| drift(one, cx)) {
            let id = SharedString::from(format!("accept {step}"));
            let accept = self.is_editable().then(|| {
                small_button(id.clone())
                    .primary()
                    .disabled(self.busy)
                    .worded(cx.text("flows.datasync.acceptSchemaResume"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.accept_columns(step.clone(), window, cx);
                    }))
                    .named(id)
            });
            strips.push(Self::strip(
                "warning",
                format!("{title}. {said}"),
                accept,
                cx,
            ));
        }
        if strips.is_empty() {
            strips.push(Self::strip(
                "warning",
                format!("{title}. {reason}"),
                None,
                cx,
            ));
        }
        strips
    }

    /// Its name with what is undone right beside it, how it stands, and what can be done with it.
    pub fn head(&mut self, room: Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        self.room = room;
        let name = self.called().unwrap_or_default();
        let mut head = Head::of("flows", name);
        head.route = Some(Route::of(["flows", "f", &self.id]));
        let Some(flow) = self.flow.ready() else {
            return head.draw(room, window, cx);
        };
        let tone = if flow.enabled {
            Tone::Good
        } else {
            Tone::Plain
        };
        head.badges = vec![(cx.text(flow.state_words()), tone)];
        head.field = Some(self.named_field(window, cx));
        head.actions = vec![
            self.draw_status(room, cx),
            self.draw_runs(room, cx),
            self.more(cx).into_any_element(),
        ];
        head.draw(room, window, cx)
    }

    fn draw_status(&self, room: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let errors = self.errors();
        let (icon, said) = match self.status {
            Status::Saving => ("progress_activity", cx.text("flows.editor.saving")),
            Status::Checking => ("progress_activity", cx.text("flows.editor.checking")),
            Status::Failed => ("error", cx.text("flows.editor.notSaved")),
            Status::Saved if errors > 0 => {
                let words = [("count", errors.into())];
                ("error", cx.text_with("flows.editor.problems", &words))
            }
            Status::Saved => ("check_circle", cx.text("flows.editor.checksPass")),
        };
        let status = if room >= px(CHECKS_FROM) {
            small_button("checks")
                .ghost()
                .icon(glyph(icon))
                .worded(said)
        } else {
            icon_button("checks", icon, said)
        };
        let status = status
            .disabled(self.status != Status::Saved)
            .on_click(cx.listener(|this, _, window, cx| this.turn_to(Side::Checks, window, cx)));
        let wrong = self.status == Status::Failed || self.status == Status::Saved && errors > 0;
        let status = if wrong {
            status.text_color(paint.error)
        } else {
            status
        };
        let shows = self.side == Side::Checks && self.adding.is_none();
        div()
            .child(shown(status, shows, cx).named("checks"))
            .named(if self.is_checked() {
                "checked"
            } else {
                "checking"
            })
            .into_any_element()
    }
    fn draw_runs(&self, room: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let said = cx.text("flows.editor.side.activity");
        let runs = if room >= px(RUNS_FROM) {
            small_button("runs")
                .ghost()
                .icon(glyph("format_list_bulleted"))
                .worded(said)
        } else {
            icon_button("runs", "format_list_bulleted", said)
        };
        let runs = runs
            .on_click(cx.listener(|this, _, window, cx| this.turn_to(Side::Activity, window, cx)));
        let shows = self.side == Side::Activity && self.adding.is_none();
        shown(runs, shows, cx).named("runs").into_any_element()
    }

    /// The name reads as the title of the page, and is a field as soon as the pointer is over it. It is as wide as its
    /// words, which stand unseen under it to say so. While nobody writes, a name that is too long ends in dots, which a
    /// field cannot do: the words lie over it, and it takes the click through them. Beside it, undo and redo stay where they are while the words about
    /// saving and checking change.
    fn named_field(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let editable = self.is_editable();
        let restore = |id: &'static str, label: &str, back: bool, any: bool| {
            icon_button(id, id, cx.text(label))
                .disabled(!editable || !any)
                .on_click(cx.listener(move |this, _, window, cx| this.restore(back, window, cx)))
                .named(id)
        };
        let undo = restore("undo", "flows.editor.undo", true, !self.past.is_empty());
        let redo = restore("redo", "flows.editor.redo", false, !self.future.is_empty());
        let said = self.name.read(cx).value();
        let name = small_input(&self.name, cx)
            .appearance(false)
            .text_size(px(16.))
            .font_weight(gpui::FontWeight::BOLD);
        let writes = self.name.focus_handle(cx).is_focused(window);
        let seen = (!writes).then(|| {
            let words = div()
                .w_full()
                .truncate()
                .child(ows_ui::cut::cut(said.clone()));
            row()
                .absolute()
                .inset_0()
                .px(px(12.))
                .text_size(px(16.))
                .font_weight(gpui::FontWeight::BOLD)
                .child(words)
        });
        let hover = cx.paint().state_hover;
        let name = div()
            .relative()
            .flex_shrink_1()
            .min_w(px(120.))
            .max_w(px(420.))
            .rounded(px(6.))
            .hover(move |name| name.bg(hover))
            .child(
                div()
                    .invisible()
                    .h_0()
                    .px(px(12.))
                    .text_size(px(16.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child(said),
            )
            .child(div().when(!writes, |field| field.opacity(0.)).child(name))
            .children(seen)
            .named("flow-name");
        row()
            .occlude()
            .min_w_0()
            // What is written begins where a title does.
            .ml(px(-10.))
            .gap(px(4.))
            .child(name)
            .child(undo)
            .child(redo)
            .into_any_element()
    }

    fn more(&self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let editable = self.is_editable();
        let item = {
            let view = view.clone();
            move |id: &'static str,
                  icon: &'static str,
                  label: SharedString,
                  act: fn(&mut Self, &mut Window, &mut Context<Self>)|
                  -> PopupMenuItem {
                let view = view.clone();
                menu_item(id, icon, label).on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| act(this, window, cx)).ok();
                })
            }
        };
        let button = icon_button("more", "more_horiz", cx.text("flows.editor.more"));
        let button = button.dropdown_menu(move |menu, _, cx| {
            let menu = menu
                .item(item(
                    "versions",
                    "history",
                    cx.text("flows.editor.versions"),
                    |this, window, cx| this.show(Side::Versions, window, cx),
                ))
                .item(item(
                    "export",
                    "download",
                    cx.text("flows.export.button"),
                    |this, window, cx| {
                        let name = this.flow.ready().map(|flow| flow.name.clone());
                        export(
                            &this.id,
                            &name.unwrap_or_default(),
                            this.revision,
                            window,
                            cx,
                        );
                    },
                ));
            if !editable {
                return menu;
            }
            menu.separator().item(item(
                "trash",
                "delete",
                cx.text("flows.editor.trash"),
                |this, window, cx| this.trash(window, cx),
            ))
        });
        div().child(button).named("more")
    }

    /// A button of the head turns its panel on, and off again.
    fn turn_to(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.side == side && self.adding.is_none();
        self.show(if shown { Side::Step } else { side }, window, cx);
    }

    fn tools(&mut self, flow: &Flow, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let editable = self.is_editable();
        let zoom = self.chart.read(cx).zoom();
        let chart = &self.chart;
        let act = |id: &'static str,
                   icon: &str,
                   label: &str,
                   act: fn(&mut Chart, &mut Context<Chart>)| {
            let chart: Entity<Chart> = chart.clone();
            icon_button(id, icon, cx.text(label)).on_click(move |_, _, cx| chart.update(cx, act))
        };
        let out = act(
            "zoom-out",
            "zoom_out",
            "flows.editor.zoomOut",
            |chart, cx| {
                chart.zoom_by(-1, cx);
            },
        );
        let into = act("zoom-in", "zoom_in", "flows.editor.zoomIn", |chart, cx| {
            chart.zoom_by(1, cx);
        });
        let fit = act("fit", "fullscreen", "flows.editor.fit", Chart::fit);
        let testing = self.side == Side::Test && self.adding.is_none();
        let test = small_button("test")
            .icon(glyph("science"))
            .disabled(!editable)
            .worded(cx.text("flows.editor.test"))
            .on_click(cx.listener(|this, _, window, cx| this.turn_to(Side::Test, window, cx)));
        // What runs as the organization's own account is turned on by those who may review it.
        let reviewed = flow.service.is_some() || needs_review(&self.definition);
        let allowed = !reviewed || Workspace::of(cx).me.administers();
        let turn = small_button("turn")
            .disabled(self.busy || !editable || !allowed || !flow.enabled && !self.may_run())
            .loading(self.busy)
            .worded(cx.text(if flow.enabled {
                "flows.editor.turnOff"
            } else {
                "flows.editor.turnOn"
            }))
            .on_click(cx.listener(|this, _, window, cx| this.turn(window, cx)));
        let turn = if flow.enabled { turn } else { turn.primary() };
        row()
            .flex_none()
            .h(px(49.))
            .px(px(16.))
            .gap(px(4.))
            .border_t_1()
            .border_color(paint.divider)
            .child(out.disabled(zoom <= 30).named("zoom-out"))
            .child(
                row()
                    .w(px(44.))
                    .justify_center()
                    .text_size(px(12.))
                    .child(format!("{zoom}%"))
                    .named("zoom"),
            )
            .child(into.disabled(zoom >= 150).named("zoom-in"))
            .child(fit.named("fit"))
            .child(div().flex_1())
            .child(shown(test, testing, cx).named("test"))
            .child(
                turn.ml(px(4.))
                    .named(if flow.enabled { "turn-off" } else { "turn" }),
            )
    }

    fn panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(add) = &self.adding {
            return add.clone().into_any_element();
        }
        let shown = match self.side {
            Side::Step => {
                let agent = self.selected == STARTER && Start::of(&self.definition) == Start::Agent;
                let panel = self.step_panel(window, cx);
                let decided = agent.then(|| self.judgments(cx));
                column().w_full().child(panel).children(decided)
            }
            Side::Checks => self.checks_panel(cx),
            Side::Test => {
                let test: Option<Entity<Test>> = self.test.clone();
                div().w_full().children(test)
            }
            Side::Activity => {
                let title = cx.text("flows.editor.side.activity");
                column()
                    .w_full()
                    .child(div().p(px(16.)).child(super::step::heading(
                        "format_list_bulleted",
                        title,
                        cx,
                    )))
                    .children(self.aside.clone())
            }
            Side::Versions => div().w_full().children(self.aside.clone()),
        };
        let name = match self.side {
            Side::Step => format!("panel {}", self.selected),
            side => format!("panel {side:?}"),
        };
        // Its own place for each step: another one begins at its top.
        let shown = div()
            .id(SharedString::from(name))
            // A name that is still typed is written before a menu opens, which would else keep the name before it.
            .capture_any_mouse_down(|_, window, cx| window.blur(cx))
            .size_full()
            .overflow_y_scroll()
            .child(shown);
        div()
            .size_full()
            .child(shown)
            .named("panel")
            .into_any_element()
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let apart = apart::is_apart(window, cx);
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                cx.notify();
            }
        };
        let page = column()
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .text_color(cx.paint().on_surface)
            .child(measured(room, cx))
            .children((!apart).then(|| self.head(self.room, window, cx)));
        let flow = match &self.flow {
            Loaded::Waiting => return page.child(waiting(cx)),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.flow = Loaded::Waiting;
                    this.read(cx);
                });
                return page.child(crate::draw::unread(error, "flows.gone.flow", again, cx));
            }
            Loaded::Ready(flow) => flow.clone(),
        };
        self.name_shown(&flow, window, cx);
        let strips = self.strips(&flow, cx);
        let tools = self.tools(&flow, cx);
        let panel = self.panel(window, cx);
        let canvas = column()
            .size_full()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.chart.clone())
                    .named("canvas"),
            )
            .child(tools);
        page.on_key_down(cx.listener(Self::pressed))
            .children(strips)
            .child(both(&self.pane, |this| &mut this.pane, canvas, panel, cx))
    }
}

/// The chart and the panel: beside each other, or where there is no room for that one above the other.
pub fn both<V: 'static>(
    pane: &Pane,
    of: fn(&mut V) -> &mut Pane,
    chart: Div,
    panel: AnyElement,
    cx: &mut Context<V>,
) -> Div {
    let (content, panel) = if pane.is_alone() {
        let line = cx.paint().outline_variant;
        let below = div().h_1_2().min_h_0().border_t_1().border_color(line);
        let chart = chart.flex_1().min_h_0();
        (
            column().size_full().child(chart).child(below.child(panel)),
            None,
        )
    } else {
        (chart, Some(panel))
    };
    div()
        .flex_1()
        .min_h_0()
        .child(pane.draw(of, content, panel, cx))
}
