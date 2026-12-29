//! The frame of the editor: what the flow says about itself on top, the chart with its tools, and one panel beside it.

use super::{Editor, Side, Status, export, sides::drift, test::Test};
use crate::{
    chart::Chart,
    flow::{Flow, is_personal, needs_review},
    model::{schedule::Start, tree::STARTER},
    told::Told,
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, Focusable, Hsla, Pixels, Render, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_api::Capability;
use ows_ui::{
    Loaded, Named, Paints, Route, Sides, Words, apart,
    pane::Pane,
    parts::{
        Waits, Worded, bare, button, column, glyph, held, icon_button, icon_mark, large, measured,
        menu_danger, menu_item, row, small_button, small_input, waiting,
    },
    place::Head,
};
use serde_json::json;

/// From how much room on the buttons of the head have words.
const CHECKS_FROM: f32 = 680.;
const RUNS_FROM: f32 = 820.;

impl Editor {
    /// A line about the whole flow over its chart, on the chart's ground, with what can be done about it.
    fn strip(said: impl IntoElement, act: Option<Button>, cx: &App) -> Div {
        row()
            .flex_none()
            .w_full()
            .gap(px(8.))
            .px(px(16.))
            .py(px(8.))
            .bg(cx.paint().surface_container)
            .child(div().min_w_0().child(said))
            .children(act.map(|act| div().flex_none().child(act)))
    }
    /// Several of them in a box of a color.
    fn boxed(ground: Hsla, ink: Hsla, lines: Vec<Div>, cx: &App) -> Div {
        let lines = column()
            .w_full()
            .gap(px(6.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(8.))
            .bg(ground)
            .text_color(ink)
            .text_size(px(13.))
            .children(lines);
        div()
            .flex_none()
            .w_full()
            .px(px(16.))
            .py(px(8.))
            .bg(cx.paint().surface_container)
            .child(lines)
    }
    fn line(said: impl Into<SharedString>, act: Option<Button>) -> Div {
        row()
            .w_full()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().says(said.into()))
            .children(act.map(|act| div().flex_none().child(act)))
    }

    fn strips(&mut self, flow: &Flow, cx: &mut Context<Self>) -> Vec<Div> {
        let paint = cx.paint();
        let (wrong, wrong_ink) = (paint.error_container, paint.on_error_container);
        let mut strips = vec![];
        if let Some(problem) = &self.problem {
            let said = Self::line(problem.clone(), None);
            strips.push(Self::boxed(wrong, wrong_ink, vec![said], cx).named("problem"));
        }
        if let Some(paused) = &flow.paused {
            let words = [("reason", (&paused.reason).into())];
            let said = div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(10.))
                .bg(wrong)
                .text_color(wrong_ink)
                .text_size(px(12.))
                .says(cx.text_with("flows.editor.paused", &words));
            strips.push(Self::strip(said, None, cx).named("paused"));
        }
        let mut newest = vec![];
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
            newest.push(Self::line(said, upgrade));
        }
        if !newest.is_empty() {
            let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
            strips.push(Self::boxed(ground, ink, newest, cx));
        }
        let paused = flow.paused.as_ref().map(|paused| paused.reason.clone());
        if let Some(reason) = paused.filter(|reason| reason.contains("paused_schema_drift")) {
            let drifted = self.drifted(reason, cx);
            strips.push(Self::boxed(wrong, wrong_ink, drifted, cx));
        }
        if !self.is_editable() {
            let words = [("name", (&flow.owner.name).into())];
            let copy = small_button("make-copy").worded(cx.text("flows.editor.copy"));
            let copy = bare(copy, cx)
                .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx)))
                .named("make-copy");
            let said = cx.text_with("flows.editor.readOnly", &words);
            strips.push(Self::strip(said, Some(copy), cx));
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
        let mut lines = vec![Self::line(title, None).font_weight(gpui::FontWeight::BOLD)];
        for (step, said) in known.into_iter().flatten().filter_map(|one| drift(one, cx)) {
            let id = SharedString::from(format!("accept {step}"));
            let accept = self.is_editable().then(|| {
                small_button(id.clone())
                    .primary()
                    .waits(self.busy, cx)
                    .worded(cx.text("flows.datasync.acceptSchemaResume"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.accept_columns(step.clone(), window, cx);
                    }))
                    .named(id)
            });
            lines.push(Self::line(said, accept));
        }
        if lines.len() == 1 {
            lines.push(Self::line(reason, None));
        }
        lines
    }

    /// Its name with what is undone right beside it, how it stands, and what can be done with it.
    pub fn head(&mut self, room: Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        self.room = room;
        let name = self.called().unwrap_or_default();
        let mut head = Head::of("flows", name);
        head.route = Some(Route::of(["flows", "f", &self.id]));
        if self.flow.ready().is_none() {
            return head.draw(room, window, cx);
        }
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
        let shows = self.side == Side::Checks && self.adding.is_none();
        // What is wrong stays red while its list is shown.
        let status = match (wrong, shows) {
            (true, true) => status.custom(
                ButtonCustomVariant::new(cx)
                    .color(paint.error_container)
                    .foreground(paint.on_error_container)
                    .hover(paint.error_container)
                    .active(paint.error_container),
            ),
            (true, false) => status.custom(
                ButtonCustomVariant::new(cx)
                    .foreground(paint.error)
                    .hover(paint.state_hover)
                    .active(paint.state_hover),
            ),
            (false, _) => held(status, shows, cx),
        };
        div()
            .child(status.named("checks"))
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
        held(runs, shows, cx).named("runs").into_any_element()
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
                    .says(said),
            )
            .child(div().when(!writes, |field| field.opacity(0.)).child(name))
            .children(seen)
            .named("flow-name");
        row()
            .occlude()
            .min_w_0()
            // What is written begins where a title does.
            .ms(px(-10.))
            .gap(px(4.))
            .child(name)
            .child(undo)
            .child(redo)
            .into_any_element()
    }

    /// Whether the menu offers to run the flow as the organization, and whether it can be done now.
    fn organization_run(&mut self, cx: &mut Context<Self>) -> Option<bool> {
        let manages = self.manages_flows(cx);
        let flow = self
            .flow
            .ready()
            .filter(|_| manages && self.is_editable())?;
        let offers = if flow.enabled {
            flow.service.is_some()
        } else {
            !needs_review(&self.definition) && !is_personal(&self.definition)
        };
        offers.then(|| flow.enabled || self.may_run())
    }
    fn more(&mut self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let editable = self.is_editable();
        let organization = self.organization_run(cx);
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
        let button = button.dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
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
            let menu = match organization {
                None => menu,
                Some(ready) => {
                    let label = cx.text("flows.orgApprovals.organization");
                    let settings = item(
                        "organization",
                        "admin_panel_settings",
                        label,
                        Self::settle_organization,
                    );
                    menu.item(settings.disabled(!ready))
                }
            };
            if !editable {
                return menu;
            }
            let trash = menu_danger("trash", "delete", cx.text("flows.editor.trash"), cx);
            let view = view.clone();
            menu.separator().item(trash.on_click(move |_, window, cx| {
                view.update(cx, |this, cx| this.trash(window, cx)).ok();
            }))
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
            // As large as on the page, where these stand alone over the chart.
            icon_mark(id, large(icon).size(px(24.)), cx.text(label))
                .size(px(36.))
                .text_color(paint.on_surface_variant)
                .on_click(move |_, _, cx| chart.update(cx, act))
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
        let test = button("test")
            .min_w(px(108.))
            .h(px(40.))
            .border_color(paint.outline_variant)
            .text_color(paint.on_surface_variant)
            .icon(glyph("science"))
            .disabled(!editable)
            .when(!editable, |test| test.opacity(0.5))
            .label(cx.text("flows.editor.test"))
            .on_click(cx.listener(|this, _, window, cx| this.turn_to(Side::Test, window, cx)));
        // What runs as the organization's own account is turned on by those who may review it.
        let reviewed = flow.service.is_some() || needs_review(&self.definition);
        let allowed = !reviewed || self.manages_flows(cx);
        // It stays the main button once the flow is on, as on the page.
        let turn = button("turn")
            .min_w(px(108.))
            .h(px(40.))
            .primary()
            .waits(
                self.busy || !editable || !allowed || !flow.enabled && !self.may_run(),
                cx,
            )
            .loading(self.busy)
            .label(cx.text(if flow.enabled {
                "flows.editor.turnOff"
            } else {
                "flows.editor.turnOn"
            }))
            .on_click(cx.listener(|this, _, window, cx| this.turn(window, cx)));
        // Two boxes in the middle under the chart: how large it is seen, and what is done with the flow.
        let frame = || {
            row()
                .p(px(4.))
                .gap(px(4.))
                .rounded(px(8.))
                .bg(paint.surface)
        };
        let line = div().w(px(1.)).h(px(20.)).bg(paint.outline_variant);
        let scale = frame()
            .child(out.disabled(zoom <= 30).named("zoom-out"))
            .child(
                row()
                    .w(px(44.))
                    .justify_center()
                    .font_weight(ows_ui::MEDIUM)
                    .child(format!("{zoom}%"))
                    .named("zoom"),
            )
            .child(into.disabled(zoom >= 150).named("zoom-in"))
            .child(line)
            .child(fit.named("fit"));
        let runs = frame()
            .p(px(6.))
            .gap(px(6.))
            .child(held(test, testing, cx).named("test"))
            .child(turn.named(if flow.enabled { "turn-off" } else { "turn" }));
        row()
            .flex_none()
            .flex_wrap()
            .justify_center()
            .gap_x(px(16.))
            .gap_y(px(6.))
            .p(px(8.))
            .bg(paint.surface_container)
            .child(scale)
            .child(runs)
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
                    .child(
                        div()
                            .px(px(16.))
                            .pt(px(16.))
                            .child(super::form::heading(title)),
                    )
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
