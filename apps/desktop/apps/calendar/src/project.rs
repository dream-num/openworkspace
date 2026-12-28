//! The calendar of one project, which a link from the project asks for: what is on it, and the events, calendars and
//! tasks from elsewhere that the project is linked with.

use crate::Calendar;
use gpui::{App, Context, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::{
    calendar::calendar_list::Calendar as Shared,
    projects::{ProjectGet, ProjectGetInput, project_get::Binding},
};
use ows_ui::{
    Calls, Named, Paints, Route, Words, Workspace, open,
    parts::{Worded, small_button, symbol},
};
use std::collections::HashSet;

/// The project whose calendar this is, by the calendar's id. Its list of tasks has the same id.
fn project_of(calendar: &str) -> Option<&str> {
    calendar.strip_prefix("project:")
}

/// What a project is linked with, by the ids.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Linked {
    pub tasks: HashSet<String>,
    pub events: HashSet<String>,
    pub calendars: HashSet<String>,
}
impl Linked {
    fn of(bindings: Vec<Binding>) -> Self {
        let mut linked = Self::default();
        for binding in bindings {
            let all = match binding.resource.r#type.split_once('.') {
                Some(("todos", "item")) => &mut linked.tasks,
                Some(("calendar", "event")) => &mut linked.events,
                Some(("calendar", "calendar")) => &mut linked.calendars,
                _ => continue,
            };
            all.insert(binding.resource.id);
        }
        linked
    }
}

impl Calendar {
    /// The project's calendar that alone is shown. One the person cannot see leaves theirs as they are.
    pub(crate) fn scope(&self) -> Option<&Shared> {
        let only = self.only.as_ref()?;
        project_of(only)?;
        self.calendar(only)
    }
    pub(crate) fn show_only(&mut self, only: Option<String>, cx: &mut Context<Self>) {
        if self.only != only {
            self.only = only;
            self.linked = Linked::default();
            self.read_linked(cx);
            self.arrange(cx);
            cx.notify();
        }
    }
    pub(crate) fn read_linked(&mut self, cx: &mut Context<Self>) {
        if self.within.is_some() {
            return;
        }
        let project = self.only.as_deref().and_then(project_of);
        let Some(project) = project.filter(|_| Workspace::of(cx).has("projects")) else {
            return;
        };
        let input = ProjectGetInput {
            project_id: project.to_owned(),
            ..Default::default()
        };
        let asked = self.only.clone();
        cx.read::<ProjectGet>(project, input, move |this, answer, cx| {
            if this.only == asked {
                let bindings = answer.map(|project| project.bindings);
                this.linked = Linked::of(bindings.unwrap_or_default());
                this.arrange(cx);
            }
        });
    }

    /// The way back to the project.
    pub(crate) fn draw_project(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let project =
            project_of(&self.scope()?.id).filter(|_| Workspace::of(cx).has("projects"))?;
        let there = Route::of(["projects", "p", project]).with("section", "progress");
        let button = small_button("open-project")
            .ghost()
            .text_color(cx.paint().primary)
            .worded(cx.text("calendar.tasks.openProject"))
            .child(symbol("open_in_new").size(px(16.)))
            .on_click(move |_, window, cx| open(there.clone(), window, cx));
        Some(button.named("open-project"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_project_shows_the_events_calendars_and_tasks_it_is_linked_with() {
        assert_eq!(project_of("project:launch"), Some("launch"));
        assert_eq!(project_of("primary:ada"), None);
        let binding = |module: &str, kind: &str, id: &str| {
            json!({
                "id": id, "projectId": "launch", "bindingRole": "supporting",
                "resource": { "workspace": "w", "type": format!("{module}.{kind}"), "id": id },
            })
        };
        let bindings = json!([
            binding("todos", "item", "order"),
            binding("calendar", "event", "review"),
            binding("calendar", "calendar", "team"),
            binding("drive", "file", "plan"),
        ]);
        let linked = Linked::of(serde_json::from_value(bindings).unwrap());
        let one = |id: &str| HashSet::from([id.to_owned()]);
        assert_eq!(linked.tasks, one("order"));
        assert_eq!(linked.events, one("review"));
        assert_eq!(linked.calendars, one("team"));
    }
}
