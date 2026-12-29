//! What a suggested flow is about, read with the person's own rights when they ask for it.

use crate::panel::{detail, link};
use gpui::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{Sizable, spinner::Spinner};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Sides, When, Words, open,
    parts::{column, row},
};
use serde_json::{Value, json};

struct Known {
    name: String,
    owner: Option<String>,
    status: Option<String>,
    at: Option<String>,
    task: Option<String>,
    current: bool,
}
/// What is known of it now. None where it is gone, or may not be seen.
fn known(api: &Api, entity: &str) -> Answer<Option<Known>> {
    let context = api.call_value("knowledge.graph.context", &json!({ "entity": entity }))?;
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let entities = context["entities"].as_array().cloned().unwrap_or_default();
    let Some(item) = entities.into_iter().find(|one| one["id"] == entity) else {
        return Ok(None);
    };
    if item["resource"]["type"] == "todos.item" {
        let input = json!({ "item": item["resource"]["id"] });
        let task = api.call_value("todos.item.get", &input)?;
        let owner = text(&task["assignedTo"]["name"]);
        return Ok(Some(Known {
            name: text(&task["title"]).unwrap_or_default(),
            owner: owner.or_else(|| text(&task["owner"]["name"])),
            status: None,
            at: text(&task["updatedAt"]),
            task: text(&item["resource"]["id"]),
            current: task["state"] == "open",
        }));
    }
    let risks = context["risks"].as_array().cloned().unwrap_or_default();
    Ok(text(&item["name"]).map(|name| Known {
        name,
        owner: None,
        status: text(&item["observation"]["status"]),
        at: text(&item["observation"]["seenAt"]),
        task: None,
        current: risks.iter().any(|risk| risk["entity"] == entity),
    }))
}

pub struct Evidence {
    /// None until it was read.
    known: Option<Option<Known>>,
}
impl Evidence {
    pub fn new(entity: String, cx: &mut Context<Self>) -> Self {
        cx.work(
            move |api| known(&api, &entity),
            |this, answer, cx| {
                this.known = Some(answer.ok().flatten());
                cx.notify();
            },
        );
        Self { known: None }
    }
}
impl Render for Evidence {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let known = match &self.known {
            Some(Some(known)) => known,
            Some(None) => return div().says(cx.text("copilot.work.sourceUnavailable")),
            None => return row().child(Spinner::new().small()),
        };
        let say = |id: &str, name: &'static str, value: &Option<String>| {
            let value = value.as_ref()?;
            Some(cx.text_with(id, &[(name, value.into())]))
        };
        let at = known.at.as_ref();
        let at = at.and_then(|at| at.parse::<jiff::Timestamp>().ok());
        let at = at.map(|at| cx.clock().long(at.as_millisecond()));
        let gone = (!known.current).then(|| cx.text("copilot.work.noLongerOpen"));
        let under: [Option<SharedString>; 4] = [
            say("copilot.work.responsible", "name", &known.owner),
            say("copilot.work.observation", "status", &known.status),
            say("copilot.work.sourceTime", "time", &at),
            gone,
        ];
        let task = known.task.clone().map(|task| {
            let place = Route::of(["calendar", "tasks", "item", &task]);
            let words = cx.text("copilot.work.viewTask");
            link("view-task", Some("open_in_new"), words, cx)
                .on_click(move |_, window, cx| open(place.clone(), window, cx))
                .named("view-task")
        });
        column()
            .relative()
            .w_full()
            .gap(px(4.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(cx.paint().surface_container_low)
            .child(div().font_weight(MEDIUM).says(known.name.clone()))
            .children(
                under
                    .into_iter()
                    .flatten()
                    .map(|words| detail(words, cx).text_size(px(14.)).line_height(px(20.))),
            )
            .children(task)
            .named("evidence")
    }
}
