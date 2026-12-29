//! The templates of the home, by what they are for, and the ones the approval center makes.

use super::{Discover, choice, title};
use crate::draw::{finds, marker, marks};
use gpui::{AnyElement, App, Context, Div, Role, SharedString, div, prelude::*, px};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_ui::{
    Language, Loaded, Named, Paints, Route, Sides, Words, open,
    parts::{Worded, button, column, quiet, row, small_button},
};
use serde_json::Value;

/// The topic of the approvals, which flows carry out and the approval center makes.
const APPROVALS: &str = "approvals";

/// The topics of the templates the workspace brings. The first owns the card; the others find it too.
const TOPICS: [(&str, &[&str]); 18] = [
    ("summarize", &["files", "ai"]),
    ("brief", &["reports", "files", "ai"]),
    ("research", &["reports", "ai"]),
    ("new-file", &["team", "files"]),
    ("reviewed-announcement", &["team"]),
    ("addressed-announcement", &["team"]),
    ("meeting-minutes", &["meetings", "ai"]),
    ("meeting-notes-doc", &["meetings", "files"]),
    ("meeting-action-tasks", &["tasks", "meetings"]),
    ("meeting-preparation", &["meetings", "ai"]),
    ("meeting-followup-calendar", &["meetings", "tasks"]),
    ("meeting-followup-mail", &["mail", "meetings"]),
    ("meeting-report-delivery", &["reports", "meetings"]),
    ("personal-weekly-report", &["reports", "files"]),
    ("personal-mail-followups", &["mail", "tasks"]),
    ("watch-sources-weekly", &["reports", "ai"]),
    ("org-database-sync", &["sync"]),
    ("org-api-sync", &["sync"]),
];

#[derive(Clone)]
pub(super) struct Template {
    pub id: String,
    pub category: String,
    pub name: SharedString,
    pub lead: SharedString,
    pub steps: Vec<SharedString>,
    pub definition: Option<Value>,
    missing: Option<String>,
}
impl Template {
    pub fn read(answer: &Value, cx: &App) -> Self {
        let text = |key: &str| answer[key].as_str().unwrap_or_default().to_owned();
        let id = text("id");
        let own = |part: &str, given: String| {
            cx.language()
                .text_if(&format!("flows.template.{id}.{part}"))
                .unwrap_or_else(|| given.into())
        };
        let steps = answer["steps"].as_array().into_iter().flatten().enumerate();
        Self {
            category: text("category"),
            name: own("name", text("name")),
            lead: own("description", text("description")),
            steps: steps
                .map(|(at, step)| {
                    own(
                        &format!("step{}", at + 1),
                        step.as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect(),
            definition: answer.get("definition").cloned(),
            missing: answer["missing"][0].as_str().map(str::to_owned),
            id,
        }
    }
    pub fn topics(&self) -> Vec<&'static str> {
        if let Some((_, topics)) = TOPICS.iter().find(|(id, _)| *id == self.id) {
            return topics.to_vec();
        }
        vec![match self.category.as_str() {
            "ai" => "ai",
            "files" => "files",
            _ => "other",
        }]
    }
    fn has(&self, query: &str, cx: &App) -> bool {
        let topics = self.topics().into_iter().map(|topic| topic_name(topic, cx));
        let all: Vec<_> = [self.name.clone(), self.lead.clone()]
            .into_iter()
            .chain(self.steps.iter().cloned())
            .chain(topics)
            .collect();
        all.join(" ").to_lowercase().contains(query)
    }
}
pub(super) fn topic_name(topic: &str, cx: &App) -> SharedString {
    cx.text(&format!("flows.templates.{topic}"))
}

/// An approval the approval center is ready to make.
pub(super) struct Approval {
    slug: String,
    name: SharedString,
    lead: SharedString,
}
impl Approval {
    pub fn read(answer: &Value, cx: &App) -> Self {
        let chinese = cx.language() == Language::Chinese;
        let text = |key: &str| answer[key].as_str().unwrap_or_default().to_owned();
        let said = |key: &str| {
            text(&if chinese {
                format!("{key}Zh")
            } else {
                key.to_owned()
            })
        };
        Self {
            slug: text("slug"),
            name: said("name").into(),
            lead: said("description").into(),
        }
    }
    fn has(&self, query: &str, cx: &App) -> bool {
        let all = [&self.name, &self.lead, &topic_name(APPROVALS, cx)];
        all.iter().any(|one| one.to_lowercase().contains(query))
    }
}

/// A card of the home: what is offered and what it is for, `more` such as its steps, and the button that takes it. The
/// only one of its topic has the whole line, with its button at the right.
fn offer(
    (name, lead): (SharedString, SharedString),
    more: Vec<AnyElement>,
    button: impl IntoElement,
    alone: bool,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let said = column()
        .min_w_0()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(ows_ui::MEDIUM)
                .says(name),
        )
        .child(div().text_color(paint.on_surface_variant).says(lead))
        .children(more);
    let card = div().along().min_w_0().rounded(px(12.)).bg(paint.page);
    if alone {
        return card
            .items_center()
            .gap(px(24.))
            .px(px(20.))
            .py(px(20.))
            .child(said.flex_1())
            .child(button);
    }
    card.flex_col()
        .items_to_start()
        .gap(px(8.))
        .min_h(px(200.))
        .p(px(24.))
        .child(said.w_full())
        .child(div().flex_1())
        .child(button)
}

impl Discover {
    pub(super) fn lacks(&self, template: &Template, cx: &App) -> Div {
        let why = template.missing.clone().map_or_else(
            || cx.text("flows.templates.unavailable"),
            SharedString::from,
        );
        div().text_size(px(12.)).says(why)
    }

    fn card(&self, template: &Template, alone: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let id = template.id.clone();
        let open = self.unfolded.as_ref() == Some(&id);
        let fold = {
            let id = id.clone();
            let name = format!("steps {id}");
            row()
                .id(SharedString::from(name.clone()))
                .role(Role::Button)
                .aria_label(cx.text("flows.chart.steps"))
                .aria_expanded(open)
                .tab_index(0)
                .relative()
                .gap(px(4.))
                .cursor_pointer()
                .text_color(paint.primary)
                .focus_visible(|fold| fold.underline())
                .child(marker(open, 14.).ms(px(-3.)))
                .says(cx.text("flows.chart.steps"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.unfolded = (this.unfolded.as_ref() != Some(&id)).then(|| id.clone());
                    cx.notify();
                }))
                .named(name)
        };
        let steps = template.steps.iter().enumerate().map(|(at, step)| {
            row()
                .items_start()
                .gap(px(4.))
                .ps(px(4.))
                .child(format!("{}.", at + 1))
                .child(div().flex_1().min_w_0().child(step.clone()))
        });
        let steps = open.then(|| {
            column()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .children(steps)
        });
        let joins = template.definition.as_ref();
        let joins = joins.map(|definition| marks(definition, 4, 32., cx));
        let lacks = template.definition.is_none().then(|| {
            let lacks = self.lacks(template, cx);
            lacks.text_color(paint.on_surface_variant)
        });
        let named = cx.text_with(
            "flows.templates.useNamed",
            &[("name", template.name.clone().into())],
        );
        let use_it = button(SharedString::from(format!("use {id}")))
            .disabled(template.definition.is_none())
            .loading(self.making.as_ref() == Some(&id))
            .label(cx.text("flows.templates.use"))
            .accessibility_label(named)
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, window, cx| this.start(&id, window, cx)
            }))
            .named(format!("use {id}"));
        let fold = column().items_to_start().child(fold).children(steps);
        let more = [joins, Some(fold), lacks].into_iter().flatten();
        let more = more.map(IntoElement::into_any_element).collect();
        let said = (template.name.clone(), template.lead.clone());
        offer(said, more, use_it.flex_none(), alone, cx)
    }

    /// The approval center makes these: it asks who decides what.
    fn approval(approval: &Approval, alone: bool, cx: &App) -> Div {
        let words = [("name", approval.name.clone().into())];
        let named = cx.text_with("flows.templates.useApprovalStarterNamed", &words);
        let id = format!("approval {}", approval.slug);
        let route = Route::of([APPROVALS, "templates"]).with("starter", &approval.slug);
        let button = button(SharedString::from(id.clone()))
            .label(cx.text("flows.templates.useApprovalStarter"))
            .accessibility_label(named)
            .on_click(move |_, window, cx| open(route.clone(), window, cx))
            .named(id);
        let said = (approval.name.clone(), approval.lead.clone());
        offer(said, vec![], button.flex_none(), alone, cx)
    }

    /// The examples: what they are looked for by, and the cards under the topics they are for.
    pub(super) fn templates(&self, across: u16, cx: &mut Context<Self>) -> Div {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut topics: Vec<&'static str> = vec![];
        for topic in self.templates.iter().flat_map(Template::topics) {
            if !topics.contains(&topic) {
                topics.push(topic);
            }
        }
        // They have an answer of their own. Shown before the flows' templates, they would move under the pointer.
        let approvals: &[Approval] = match self.answer {
            Loaded::Waiting => &[],
            _ => &self.approvals,
        };
        topics.extend((!approvals.is_empty()).then_some(APPROVALS));
        let choices: Vec<_> = std::iter::once(None)
            .chain(topics.into_iter().map(Some))
            .map(|topic| {
                let label = topic.map_or_else(
                    || cx.text("flows.studio.all"),
                    |topic| topic_name(topic, cx),
                );
                let id = format!("topic {}", topic.unwrap_or("all"));
                choice(id, label, self.topic == topic, cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.topic = topic;
                        cx.notify();
                    },
                ))
            })
            .collect();
        let filtered = self.topic.is_some() || !query.is_empty();
        let clear = filtered.then(|| {
            small_button("clear-filters")
                .ghost()
                .worded(cx.text("flows.activity.clearFilters"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.topic = None;
                    this.search
                        .update(cx, |search, cx| search.set_value("", window, cx));
                    cx.notify();
                }))
                .named("clear-filters")
        });
        // Those of one topic stand together under its name, in the order the first of each comes in.
        let mut groups: Vec<(&'static str, Vec<&Template>)> = vec![];
        for template in &self.templates {
            let topics = template.topics();
            if self.topic.is_some_and(|topic| !topics.contains(&topic))
                || !query.is_empty() && !template.has(&query, cx)
            {
                continue;
            }
            let of = self.topic.unwrap_or(topics[0]);
            match groups.iter_mut().find(|(topic, _)| *topic == of) {
                Some((_, all)) => all.push(template),
                None => groups.push((of, vec![template])),
            }
        }
        let group = |topic: &str, cards: Vec<Div>, cx: &App| {
            let across = if cards.len() == 1 { 1 } else { across };
            column()
                .gap(px(8.))
                .child(
                    div()
                        .pt(px(8.))
                        .font_weight(ows_ui::MEDIUM)
                        .child(topic_name(topic, cx)),
                )
                .child(div().grid().grid_cols(across).gap(px(16.)).children(cards))
        };
        let mut shown: Vec<_> = groups
            .iter()
            .map(|(topic, all)| {
                let cards = all.iter().map(|one| self.card(one, all.len() == 1, cx));
                let cards = cards.collect();
                group(topic, cards, cx)
            })
            .collect();
        if self.topic.is_none_or(|topic| topic == APPROVALS) {
            let approvals = approvals.iter();
            let fit = approvals.filter(|one| query.is_empty() || one.has(&query, cx));
            let fit: Vec<_> = fit.collect();
            let cards = fit
                .iter()
                .map(|one| Self::approval(one, fit.len() == 1, cx));
            let cards: Vec<_> = cards.collect();
            shown.extend((!cards.is_empty()).then(|| group(APPROVALS, cards, cx)));
        }
        let none = shown.is_empty() && matches!(self.answer, Loaded::Ready(_));
        column()
            .gap(px(16.))
            .child(
                row()
                    .gap(px(8.))
                    .child(title(cx.text("flows.catalog.examples")).flex_1())
                    .child(finds("search-templates", &self.search, cx).w(px(320.))),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(choices)
                    .children(clear),
            )
            .children(none.then(|| quiet(cx.text("flows.catalog.empty"), cx)))
            .children(shown)
    }
}
