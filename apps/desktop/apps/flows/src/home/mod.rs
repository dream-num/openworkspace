//! Where flows begin: a box to describe one in words, an empty one, one from a file, and the templates by what they
//! are for. A described flow is a proposal a model wrote; it is saved off, and runs only once a person turned it on.

mod templates;

use crate::{
    draw::{head, marks, pill, quilt},
    flow::{self, Plain},
    import,
};
use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, IntoElement, Render, Role, SharedString,
    Stateful, Subscription, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{Enter, InputEvent, InputState, Textarea, TextareaState},
};
use ows_api::Capability;
use ows_api::automation::{FlowDraft, TemplateList};
use ows_ui::{
    CallError, Calls, Loaded, Named, Off, Paints, Words, Workspace,
    look::over,
    parts::{
        Waits, Worded, button, column, glyph, icon_button, quiet, resting, row, small_button,
        symbol, toast_problem, waiting_rows,
    },
    pieces::{page, star},
};
use serde_json::{Value, json};
use templates::{Approval, Template, topic_name};

/// How wide the templates are together, as on the page.
const WIDE: f32 = 960.;
const NEEDS: [&str; 9] = [
    "history", "effects", "source", "target", "state", "action", "schedule", "binding", "starter",
];

pub struct Discover {
    answer: Loaded<Value>,
    templates: Vec<Template>,
    approvals: Vec<Approval>,
    description: Entity<TextareaState>,
    search: Entity<InputState>,
    topic: Option<&'static str>,
    featured: usize,
    /// What is being made now: a template by its id, or the described flow as `draft`.
    making: Option<String>,
    /// Why the description did not become a flow.
    problem: Option<SharedString>,
    /// The template whose steps are shown.
    unfolded: Option<String>,
    /// It stands beside a conversation: the description, and the way to begin from nothing.
    small: bool,
    _typed: [Subscription; 2],
}

impl Discover {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = Self::made(false, window, cx);
        // The words of a flow can be typed at once, unless something else is typed in just now.
        if window.focused(cx).is_none() {
            window.focus(&this.description.focus_handle(cx), cx);
        }
        this
    }
    /// The same beside a conversation, whose field keeps the focus.
    pub fn small(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::made(true, window, cx)
    }
    fn made(small: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The field cuts its hint at the end of the line, so where there is little room it is drawn over it.
        let placeholder = match small {
            true => "".into(),
            false => cx.text("flows.describe.placeholder"),
        };
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .auto_grow(2, 8)
        });
        let placeholder = cx.text("flows.templates.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let typed = [
            cx.subscribe(&description, |this, _, event, cx| {
                if let InputEvent::Change = event {
                    this.problem = None;
                    cx.notify();
                }
            }),
            cx.subscribe(&search, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            answer: Loaded::Waiting,
            templates: vec![],
            approvals: vec![],
            description,
            search,
            topic: None,
            featured: 0,
            making: None,
            problem: None,
            unfolded: None,
            small,
            _typed: typed,
        };
        this.read(cx);
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<Plain<TemplateList>>("", json!({}), |this, answer, cx| {
            if let Ok(answer) = &answer {
                let templates = answer["templates"].as_array().into_iter().flatten();
                this.templates = templates.map(|one| Template::read(one, cx)).collect();
            }
            this.answer.take(answer);
        });
        if !self.small && Workspace::of(cx).has("approvals") {
            cx.work(
                |api| api.call_value(ows_api::approvals::TemplateStarters::ID, &json!({})),
                |this, answer, cx| {
                    let answer = answer.unwrap_or_default();
                    let starters = answer["starters"].as_array().into_iter().flatten();
                    this.approvals = starters.map(|one| Approval::read(one, cx)).collect();
                    cx.notify();
                },
            );
        }
    }

    /// Whether a model can write a flow here: `ready`, or why not.
    fn drafting(&self) -> &str {
        let answer = self.answer.ready();
        answer
            .and_then(|answer| answer["drafting"]["state"].as_str())
            .unwrap_or_default()
    }
    fn describe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.description.read(cx).value().trim().to_owned();
        if words.is_empty() || self.making.is_some() || self.drafting() != "ready" {
            return;
        }
        self.making = Some("draft".into());
        self.problem = None;
        cx.notify();
        let input = json!({ "description": words });
        cx.call_in::<Plain<FlowDraft>>(window, input, |this, answer, window, cx| match answer {
            Ok(draft) => {
                let name = draft["name"].as_str().unwrap_or_default();
                flow::create(
                    &draft["definition"],
                    name,
                    window,
                    cx,
                    |this: &mut Self, error, _, cx| {
                        this.refused(&error, cx);
                    },
                );
            }
            Err(error) => this.refused(&error, cx),
        });
    }
    fn refused(&mut self, error: &CallError, cx: &mut Context<Self>) {
        self.making = None;
        let needs = match error {
            CallError::Refused(refused) => refused.detail["draftNeeds"].as_str(),
            _ => None,
        };
        let needs = needs.filter(|needs| NEEDS.contains(needs));
        self.problem = Some(cx.text(&match (needs, error.code()) {
            (Some(needs), _) => format!("flows.describe.{needs}"),
            (_, "not_enabled") => "flows.describe.disabled".to_owned(),
            (_, "not_configured") => "flows.describe.unavailable".to_owned(),
            (_, "rate_limited" | "unavailable") => "flows.describe.busy".to_owned(),
            (_, "forbidden") => "flows.describe.forbidden".to_owned(),
            _ => "flows.describe.failed".to_owned(),
        }));
        cx.notify();
    }

    fn start(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let template = self.templates.iter().find(|one| one.id == id).cloned();
        let Some((definition, template)) =
            template.and_then(|template| Some((template.definition.clone()?, template)))
        else {
            return;
        };
        if self.making.is_some() {
            return;
        }
        self.making = Some(id.to_owned());
        cx.notify();
        flow::create(
            &definition,
            &template.name,
            window,
            cx,
            |this: &mut Self, error, window, cx| {
                this.making = None;
                toast_problem(&error, window, cx);
                cx.notify();
            },
        );
    }

    /// Why no flow is written from words here, where none is.
    fn refusal(&self, words: bool) -> Option<&'static str> {
        match self.drafting() {
            "ready" => None,
            "" if matches!(self.answer, Loaded::Waiting) => {
                words.then_some("flows.describe.checking")
            }
            "not_enabled" => Some("flows.describe.disabled"),
            _ => Some("flows.describe.unavailable"),
        }
    }

    /// What the page is for, the field a flow is described in, and the other ways one begins. Without a model a line
    /// says so in the place of the field, unless something was written in it already.
    fn hero(&self, failed: Option<Div>, window: &Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let words = !self.description.read(cx).value().trim().is_empty();
        let refused = self.refusal(words);
        let field = match refused {
            Some(refused) if !words => quiet(cx.text(refused), cx).into_any_element(),
            _ => self
                .box_(words, refused, window, cx)
                .w_full()
                .into_any_element(),
        };
        let clear = |color: gpui::Hsla| linear_color_stop(color, 0.);
        // Two colors at the sides, which run out below into the ground.
        let sides = linear_gradient(
            90.,
            clear(over(paint.primary_container, 0.75, paint.surface)),
            linear_color_stop(over(paint.tertiary_container, 0.75, paint.surface), 1.),
        );
        let fades = linear_gradient(
            180.,
            clear(paint.surface.opacity(0.)),
            linear_color_stop(paint.surface, 1.),
        );
        let content = column()
            .relative()
            .items_center()
            .w_full()
            .max_w(px(760.))
            .mx_auto()
            .gap(px(16.))
            .child(
                div()
                    .pb(px(4.))
                    .text_size(px(36.))
                    .line_height(px(44.))
                    .font_weight(ows_ui::MEDIUM)
                    .text_center()
                    .child(cx.text("flows.studio.hero")),
            )
            .child(field)
            .child(begins(true, cx))
            .children(failed);
        let layer = |ground| div().absolute().inset_0().bg(ground);
        div()
            .relative()
            .w_full()
            .px(px(24.))
            .pt(px(32.))
            .pb(px(12.))
            .child(layer(sides))
            .child(layer(fades))
            .child(content)
    }
    fn box_(
        &self,
        words: bool,
        refused: Option<&str>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let held = self.description.focus_handle(cx);
        let is_held = held.contains_focused(window, cx);
        let making = self.making.as_deref() == Some("draft");
        let examples = ["summary", "meeting", "schedule"].map(|example| {
            let text = cx.text(&format!("flows.example.{example}"));
            let label = cx.text(&format!("flows.example.{example}Label"));
            pill(format!("example {example}"), label, false, cx)
                .h(px(32.))
                .border_color(gpui::transparent_black())
                .bg(paint.page)
                .text_size(px(14.))
                .font_weight(ows_ui::MEDIUM)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let text = text.clone();
                    this.description.update(cx, |description, cx| {
                        description.set_value(text, window, cx)
                    });
                    window.focus(&this.description.focus_handle(cx), cx);
                    cx.notify();
                }))
        });
        let field = div()
            .relative()
            .on_action(cx.listener(|this, action: &Enter, window, cx| {
                if action.secondary {
                    this.describe(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                Textarea::new(&self.description)
                    .appearance(false)
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .aria_label(cx.text("flows.describe.title"))
                    .off(making, cx),
            )
            .children(
                (self.small && self.description.read(cx).value().is_empty()).then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        // Where the words will stand: the room the field has of its own.
                        .px(px(10.))
                        .py(px(8.))
                        .text_size(px(16.))
                        .line_height(px(24.))
                        .text_color(paint.on_surface_variant)
                        .child(cx.text("flows.describe.placeholder"))
                }),
            )
            .named("description");
        let make = button("describe")
            .primary()
            .when(!self.small, |make| make.h(px(48.)).px(px(24.)))
            .loading(making)
            .waits(!words || self.drafting() != "ready", cx)
            .map(|make| {
                // While it works, what turns takes the place of the star.
                if making {
                    return make.label(cx.text("flows.describe.creating"));
                }
                let label = cx.text("flows.describe.create");
                make.accessibility_label(label.clone())
                    .child(row().gap(px(8.)).child(star(18.)).child(label))
            })
            .on_click(cx.listener(|this, _, window, cx| this.describe(window, cx)))
            .named("describe");
        let note = cx.text(refused.unwrap_or("flows.describe.note"));
        let note = || quiet(note.clone(), cx);
        let title = row()
            .items_baseline()
            .gap(px(12.))
            .child(
                div()
                    .flex_none()
                    .font_weight(ows_ui::MEDIUM)
                    .child(cx.text("flows.describe.title")),
            )
            .children((!self.small).then(|| note().flex_1().min_w_0()));
        let foot = row().flex_1().min_w_0().gap(px(8.)).flex_wrap();
        let foot = if self.small {
            foot.child(note().min_w_0())
        } else {
            foot.when(!words, |row| row.children(examples))
        };
        let around = if self.small { [12., 12.] } else { [20., 16.] };
        column().child(
            column()
                .px(px(around[0]))
                .py(px(around[1]))
                .gap(px(8.))
                .bg(paint.surface)
                .border_1()
                .border_color(if is_held {
                    paint.primary
                } else {
                    paint.outline_variant
                })
                .rounded(px(12.))
                .shadow(resting())
                .child(title)
                // The words begin where the title does: the field has room of its own around them.
                .child(field.mx(px(-8.)))
                .children(self.problem.clone().map(|problem| {
                    row()
                        .items_start()
                        .gap(px(8.))
                        .text_color(paint.error)
                        .child(symbol("error").size(px(18.)).flex_none())
                        .child(div().min_w_0().child(problem))
                }))
                .child(row().gap(px(12.)).child(foot).child(make)),
        )
    }

    /// The templates that are offered in turn, from the first on.
    fn offered(&self) -> Vec<&Template> {
        let has = |one: &&Template| one.definition.is_some();
        let mut all: Vec<_> = self.templates.iter().filter(has).collect();
        if all.is_empty() {
            all = self.templates.iter().collect();
        }
        let first = self.featured % all.len().max(1);
        all.rotate_left(first);
        all
    }
    fn turn(&mut self, by: usize, many: usize, cx: &mut Context<Self>) {
        self.featured = (self.featured + by) % many;
        cx.notify();
    }
    /// What is offered: one with all it does, and beside it what comes next.
    fn offers(&self, across: u16, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let offered = self.offered();
        let many = offered.len();
        let first = self.star(offered.first()?, cx);
        let arrows = [
            (
                "previous",
                "chevron_left",
                "flows.studio.previous",
                many - 1,
            ),
            ("next", "chevron_right", "flows.studio.next", 1),
        ];
        let arrows = arrows.map(|(name, icon, label, by)| {
            icon_button(name, icon, cx.text(label))
                .on_click(cx.listener(move |this, _, _, cx| this.turn(by, many, cx)))
                .named(name)
        });
        let title = row()
            .justify_between()
            .child(title(cx.text("flows.studio.featured")))
            .when(many > 1, |title| {
                title.child(row().gap(px(8.)).children(arrows))
            });
        let next: Vec<_> = (1..usize::from(across).min(many))
            .map(|by| {
                let template = offered[by];
                let ground = if by == 1 {
                    paint.tertiary_container
                } else {
                    paint.primary_container
                };
                let line = paint.primary;
                column()
                    .id(("next", by))
                    .role(Role::Button)
                    .aria_label(template.name.clone())
                    .tab_index(0)
                    .relative()
                    .items_start()
                    .w(gpui::relative(0.22))
                    .flex_none()
                    .p(px(20.))
                    .gap(px(12.))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .bg(over(ground, 0.55, paint.surface))
                    .cursor_pointer()
                    .hover(move |card| card.border_color(line))
                    .focus_visible(move |card| card.border_color(line))
                    .children(
                        (template.definition.as_ref()).map(|definition| quilt(definition, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(ows_ui::MEDIUM)
                            .child(template.name.clone()),
                    )
                    .child(div().flex_1())
                    .child(
                        row()
                            .w_full()
                            .justify_end()
                            .text_color(paint.primary)
                            .child(symbol("chevron_right").size(px(20.))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.turn(by, many, cx)))
                    .named(format!("next {by}"))
            })
            .collect();
        Some(
            column().gap(px(12.)).pb(px(8.)).child(title).child(
                row()
                    .items_stretch()
                    .gap(px(12.))
                    .child(first)
                    .children(next),
            ),
        )
    }
    /// A template on a card: what it is for, what it joins, and one button.
    fn star(&self, template: &Template, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let id = template.id.clone();
        // The one that is offered because something waits for the person says why, and what it would look at.
        let is_for_you = template.id == "business-review";
        let plain = |icon| symbol(icon).size(px(18.)).into_any_element();
        let icon = match template.category.as_str() {
            _ if is_for_you => plain("auto_awesome"),
            "ai" => star(18.),
            _ => plain("star"),
        };
        let label = if is_for_you {
            cx.text("flows.studio.personalReview")
        } else {
            topic_name(template.topics()[0], cx)
        };
        let lead = if is_for_you {
            cx.text("flows.studio.reviewReason")
        } else {
            template.lead.clone()
        };
        let steps = is_for_you.then(|| {
            let line = |icon, text: SharedString| {
                let icon = symbol(icon).size(px(16.)).flex_none();
                let icon = icon.text_color(paint.primary);
                row().gap(px(10.)).child(icon).child(text)
            };
            let when = template.steps.first().cloned().unwrap_or_default();
            row().child(
                column()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(12.))
                    .rounded(px(12.))
                    .bg(paint.surface_container_low)
                    .child(line("schedule", when))
                    .child(line("search", cx.text("flows.studio.reviewCheck")))
                    .child(line("check", cx.text("flows.studio.reviewTask"))),
            )
        });
        let kicker = row()
            .gap(px(8.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(if is_for_you {
                paint.primary
            } else {
                paint.tertiary
            })
            .child(icon)
            .child(label);
        let make = button("use-featured")
            .primary()
            .loading(self.making.as_ref() == Some(&id))
            .waits(template.definition.is_none(), cx)
            .label(cx.text("flows.templates.use"))
            .on_click(cx.listener(move |this, _, window, cx| this.start(&id, window, cx)))
            .named("use-featured");
        let foot = if is_for_you {
            let off = row()
                .gap(px(6.))
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .child(symbol("pause_circle").size(px(16.)))
                .child(cx.text("flows.studio.inactive"));
            Some(off)
        } else {
            let joins = template.definition.as_ref();
            joins.map(|definition| marks(definition, 4, 32., cx))
        };
        column()
            .flex_1()
            .min_w_0()
            .p(px(20.))
            .bg(paint.surface)
            .border_1()
            .border_color(if is_for_you {
                paint.primary_container
            } else {
                paint.outline_variant
            })
            .rounded(px(16.))
            .child(kicker)
            .child(
                div()
                    .pt(px(8.))
                    .pb(px(4.))
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .font_weight(ows_ui::MEDIUM)
                    .child(template.name.clone()),
            )
            .child(
                div()
                    .pb(px(16.))
                    .text_color(paint.on_surface_variant)
                    .child(lead),
            )
            .children(steps)
            .children(
                template
                    .definition
                    .is_none()
                    .then(|| self.lacks(template, cx)),
            )
            .child(div().flex_1().min_h(px(16.)))
            .child(
                row()
                    .gap(px(12.))
                    .justify_between()
                    .child(div().flex_1().min_w_0().children(foot))
                    .child(make),
            )
    }
}

/// The name of a part of the page.
fn title(words: SharedString) -> Div {
    div()
        .text_size(px(20.))
        .line_height(px(28.))
        .font_weight(ows_ui::MEDIUM)
        .child(words)
}
/// One of the topics the templates are chosen by, which has a ground while it is chosen.
pub fn choice(id: String, label: SharedString, on: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(SharedString::from(id.clone()))
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(on)
        .relative()
        .flex_none()
        .tab_index(0)
        .h(px(32.))
        .px(px(12.))
        .rounded(px(8.))
        .border_1()
        .font_weight(ows_ui::MEDIUM)
        .cursor_pointer()
        .focus_visible(|choice| choice.border_color(paint.primary))
        .map(|choice| {
            if on {
                choice
                    .border_color(gpui::transparent_black())
                    .bg(paint.secondary_container)
                    .text_color(paint.on_secondary_container)
            } else {
                choice
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .hover(|choice| choice.bg(paint.state_hover))
            }
        })
        .child(label)
        .named(id)
}

impl Discover {
    /// Beside a conversation.
    fn draw_small(&self, failed: Option<Div>, window: &Window, cx: &mut Context<Self>) -> Div {
        let words = !self.description.read(cx).value().trim().is_empty();
        let refused = self.refusal(words);
        let field = match refused {
            Some(refused) if !words => quiet(cx.text(refused), cx).into_any_element(),
            _ => self
                .box_(words, refused, window, cx)
                .w_full()
                .into_any_element(),
        };
        let scratch = button("scratch")
            .label(cx.text("flows.discover.scratch"))
            .on_click(cx.listener(|_, _, window, cx| from_nothing(window, cx)))
            .named("scratch");
        column()
            .gap(px(16.))
            .child(field)
            .child(row().child(scratch))
            .children(failed.map(|failed| failed.flex_wrap()))
    }
}

impl Render for Discover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let failed = match &self.answer {
            Loaded::Failed(_) => Some(
                row()
                    .gap(px(12.))
                    .text_color(paint.error)
                    .child(cx.text("flows.templates.failed"))
                    .child(
                        small_button("retry")
                            .worded(cx.text("flows.templates.retry"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.answer = Loaded::Waiting;
                                this.read(cx);
                                cx.notify();
                            }))
                            .named("retry"),
                    ),
            ),
            _ => None,
        };
        if self.small {
            return self.draw_small(failed, window, cx);
        }
        let waits = matches!(self.answer, Loaded::Waiting);
        // What the list at the left and the rail leave, in cards that can be read.
        let room = f32::from(ows_ui::frame::inner(window).size.width) - 360.;
        let across = (room.min(WIDE) / 276.).floor().clamp(1., 3.) as u16;
        let body = page(WIDE + 32.)
            .mx_auto()
            .children(self.offers(across, cx))
            .child(self.templates(across, cx))
            .when(waits, |page| page.child(waiting_rows(6)));
        let head = head(cx.text("flows.nav.discover"), vec![], cx);
        column().size_full().child(head).child(
            column()
                .id("page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(self.hero(failed, window, cx).flex_none())
                .child(body.flex_none()),
        )
    }
}

/// The other ways a flow begins: from nothing, and from a file. At home they stand in this order, and over the list of
/// the flows the other way round.
pub fn begins<V: 'static>(at_home: bool, cx: &mut Context<V>) -> Div {
    let import = button("import")
        .icon(glyph("upload"))
        .label(cx.text("flows.import.button"))
        .on_click(cx.listener(|_, _, window, cx| import::ask(window, cx)))
        .named("import");
    let scratch = button("scratch")
        .when(at_home, |scratch| scratch.icon(glyph("add")))
        .label(cx.text("flows.discover.scratch"))
        .on_click(cx.listener(|_, _, window, cx| from_nothing(window, cx)))
        .named("scratch");
    let both = row().flex_none().gap(px(8.));
    if at_home {
        both.child(scratch).child(import)
    } else {
        both.child(import).child(scratch)
    }
}

pub fn from_nothing<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    let title = cx.text("flows.discover.untitled");
    flow::create(
        &flow::empty(&title),
        &title,
        window,
        cx,
        |_: &mut V, error, window, cx| {
            toast_problem(&error, window, cx);
        },
    );
}
