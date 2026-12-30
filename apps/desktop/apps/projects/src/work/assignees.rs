//! The project supplies the candidate list. A directory search could offer people who cannot take this task.
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render,
    Role, ScrollHandle, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    Named, Paints, Words,
    parts::{column, quiet, row, symbol},
    pick::Someone,
    pieces::finder,
};

use super::{model::Project, popup::Drafts};

pub struct Picked(pub String);

pub struct Assignees {
    search: Entity<InputState>,
    people: Vec<Someone>,
    selected: String,
    at: usize,
    scroll: ScrollHandle,
    _heard: Subscription,
}
impl EventEmitter<Picked> for Assignees {}
impl Drafts for Assignees {
    fn is_changed(&self, _: &App) -> bool {
        false
    }
}
impl Focusable for Assignees {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Assignees {
    pub fn new(
        project: &Project,
        choices: Vec<(String, String)>,
        selected: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("projects.team.find");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe(&search, |this: &mut Self, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.at = 0;
                this.scroll.scroll_to_item(0);
                cx.notify();
            }
        });
        let direct = project
            .participants
            .iter()
            .map(|one| (&one.user_id, &one.email));
        let team = project
            .team_members
            .iter()
            .flatten()
            .map(|one| (&one.user_id, &one.email));
        let emails: std::collections::HashMap<_, _> = direct.chain(team).collect();
        let mut people: Vec<_> = choices
            .into_iter()
            .map(|(id, name)| {
                let mut person = Someone::person(id, name);
                person.email = emails.get(&person.id).and_then(|email| (*email).clone());
                person
            })
            .collect();
        people.sort_by_key(|person| person.id != selected);
        Self {
            search,
            people,
            selected,
            at: 0,
            scroll: ScrollHandle::new(),
            _heard: heard,
        }
    }

    fn matches(&self, cx: &App) -> Vec<&Someone> {
        let query = self.search.read(cx).value().to_lowercase();
        self.people
            .iter()
            .filter(|person| {
                let text = format!(
                    "{} {}",
                    person.name,
                    person.email.as_deref().unwrap_or_default()
                )
                .to_lowercase();
                query.split_whitespace().all(|word| text.contains(word))
            })
            .collect()
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let results = self.matches(cx);
        let count = results.len().max(1);
        match event.keystroke.key.as_str() {
            "down" => self.at = (self.at + 1) % count,
            "up" => self.at = (self.at + count - 1) % count,
            "enter" => {
                if let Some(person) = results.get(self.at) {
                    cx.emit(Picked(person.id.clone()));
                }
            }
            _ => return,
        }
        self.scroll.scroll_to_item(self.at);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Assignees {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let results = self.matches(cx);
        let empty = results.is_empty().then(|| {
            quiet(cx.text("projects.plan.noResults"), cx)
                .px(px(10.))
                .py(px(8.))
                .relative()
                .named("no-assignee-match")
        });
        let rows = results
            .into_iter()
            .enumerate()
            .map(|(at, person)| {
                let chosen = person.id == self.selected;
                let detail = if chosen {
                    Some(cx.text("projects.work.currentAssignee"))
                } else {
                    person.email.clone().map(Into::into)
                };
                let id = person.id.clone();
                row()
                    .id(("assignee", at))
                    .role(Role::MenuItem)
                    .aria_label(person.name.clone())
                    .w_full()
                    .h(px(44.))
                    .flex_none()
                    .gap(px(10.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(at == self.at, |row| {
                        row.bg(paint.primary_container)
                            .text_color(paint.on_primary_container)
                    })
                    .hover(|row| row.bg(paint.surface_container).text_color(paint.on_surface))
                    .child(person.face(32., cx))
                    .child(
                        column()
                            .min_w_0()
                            .flex_1()
                            .text_size(px(14.))
                            .line_height(px(18.))
                            .child(div().truncate().child(person.name.clone()))
                            .children(
                                detail.map(|text| div().text_size(px(12.)).truncate().child(text)),
                            ),
                    )
                    .when(chosen, |line| {
                        line.child(symbol("check").size(px(16.)).flex_none())
                    })
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Picked(id.clone()))))
                    .relative()
                    .named(format!("owner {}", person.name))
            })
            .collect::<Vec<_>>();
        column()
            .w_full()
            .gap(px(6.))
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .relative()
                    .child(
                        Styled::h(finder(&self.search, cx), px(36.))
                            .w_full()
                            .rounded(px(9.))
                            .cleanable(true)
                            .aria_label(cx.text("projects.team.find")),
                    )
                    .named("assignee-search"),
            )
            .child(
                column()
                    .id("assignee-list")
                    .max_h(px(308.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .children(empty),
            )
    }
}
