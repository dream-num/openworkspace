//! List levels and board lanes belong to one popover. Edits take effect in the
//! current view, so the table remains visible while a hierarchy is being built.

use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, column, row, small_button, small_input, symbol, tiny_icon_button},
    pick::choice_line,
    written::seeks,
};

use super::criteria::{close, head};
use crate::work::{
    Work, label,
    model::{MAX_LEVELS, levels},
    popup::Drafts,
    table::Ghost,
    tone::icon_of,
};

pub struct Groups {
    work: Entity<Work>,
    focus: FocusHandle,
    /// The index to replace, or the next index when adding a subgroup.
    editing: Option<usize>,
    search: Entity<InputState>,
    _heard: [Subscription; 2],
}

#[derive(Clone)]
struct Level(usize, gpui::SharedString);

impl EventEmitter<DismissEvent> for Groups {}
impl Drafts for Groups {
    fn is_changed(&self, _: &App) -> bool {
        false
    }
}
impl Focusable for Groups {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Groups {
    pub fn new(work: Entity<Work>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = label("fieldName", cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.observe(&work, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            work,
            focus: cx.focus_handle(),
            editing: None,
            search,
            _heard: heard,
        }
    }
    fn toggle(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = (self.editing != Some(at)).then_some(at);
        self.search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            if self.editing.is_some() && self.work.read(cx).model.grouped.len() > 10 {
                search.focus(window, cx);
            }
        });
        cx.notify();
    }

    fn position(&mut self, at: usize, to: Option<usize>, cx: &mut Context<Self>) {
        self.editing = None;
        self.work.update(cx, |work, cx| {
            let mut fields = levels(&work.view);
            if at >= fields.len() || to == Some(at) {
                return;
            }
            let field = fields.remove(at);
            if let Some(to) = to {
                fields.insert(to.min(fields.len()), field);
            }
            work.set_groups(fields, cx);
        });
    }

    fn level(
        &self,
        at: usize,
        field: &str,
        count: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let model = &self.work.read(cx).model;
        let name = model.name(field);
        let caption = cx.text_with(
            "projects.work.replaceGroup",
            &[("name", name.to_string().into())],
        );
        let can_replace = model.grouped.len() > count;
        let editing = self.editing == Some(at);
        row()
            .id(("level", at))
            .w_full()
            .rounded(px(9.))
            .px(px(6.))
            .h(px(40.))
            .gap(px(2.))
            .flex_none()
            .border_1()
            .border_color(if editing {
                paint.primary
            } else {
                paint.outline_variant
            })
            .when(count > 1, |line| {
                line.cursor_grab()
                    .on_drag(Level(at, name.clone()), |level, _, _, cx| {
                        cx.new(|_| Ghost(level.1.clone()))
                    })
                    .drag_over::<Level>(move |line, _, _, _| {
                        line.bg(paint.primary_container)
                            .text_color(paint.on_primary_container)
                    })
            })
            .on_drop(
                cx.listener(move |this, level: &Level, _, cx| this.position(level.0, Some(at), cx)),
            )
            .when(count > 1, |line| {
                line.child(
                    symbol("drag_indicator")
                        .size(px(16.))
                        .text_color(paint.on_surface_variant),
                )
            })
            .child(
                small_button("field")
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .px(px(6.))
                    .h(px(30.))
                    .accessibility_label(caption)
                    .disabled(!can_replace)
                    .child(
                        row()
                            .w_full()
                            .min_w_0()
                            .gap(px(8.))
                            .child(symbol(icon_of(model.kind(field))).size(px(16.)).flex_none())
                            .child(div().flex_1().min_w_0().truncate().says(name))
                            .when(can_replace, |line| {
                                line.child(
                                    symbol(if editing {
                                        "keyboard_arrow_up"
                                    } else {
                                        "keyboard_arrow_down"
                                    })
                                    .size(px(16.))
                                    .flex_none(),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.toggle(at, window, cx)))
                    .named(format!("replace {field}")),
            )
            .when(count > 1, |line| {
                line.child(
                    tiny_icon_button("up", "arrow_upward", label("up", cx))
                        .disabled(at == 0)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.position(at, Some(at.saturating_sub(1)), cx)
                        }))
                        .named(format!("level-up {field}")),
                )
                .child(
                    tiny_icon_button("down", "arrow_downward", label("down", cx))
                        .disabled(at + 1 == count)
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.position(at, Some(at + 1), cx)),
                        )
                        .named(format!("level-down {field}")),
                )
            })
            .child(
                tiny_icon_button("remove", "close", label("removeRule", cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.position(at, None, cx)))
                    .named(format!("level-remove {field}")),
            )
            .named(format!("level {field}"))
    }
    fn choices(&self, at: usize, cx: &Context<Self>) -> gpui::Div {
        let work = self.work.read(cx);
        let board = work.view.layout == "board";
        let fields = levels(&work.view);
        let long = work.model.grouped.len() > 10;
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        let mut choices = column().gap(px(2.)).flex_none().when(long, |list| {
            list.child(small_input(seeks(&self.search, cx), cx).h(px(34.)))
        });
        let mut any = false;
        for field in &work.model.grouped {
            if !board && fields.contains(field) {
                continue;
            }
            let name = work.model.name(field);
            if long && !name.to_lowercase().contains(&wanted) {
                continue;
            }
            any = true;
            let id = field.clone();
            let selected = board && field == work.group();
            choices = choices.child(
                small_button(gpui::SharedString::from(format!("field {field}")))
                    .ghost()
                    .w_full()
                    .h(px(36.))
                    .flex_none()
                    .accessibility_label(name.clone())
                    .child(
                        row()
                            .w_full()
                            .gap(px(10.))
                            .child(
                                symbol(icon_of(work.model.kind(field)))
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(cx.paint().on_surface_variant),
                            )
                            .child(div().min_w_0().flex_1().truncate().says(name))
                            .when(selected, |line| line.child(symbol("check").size(px(16.)))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.work.update(cx, |work, cx| {
                            let mut fields = levels(&work.view);
                            if board {
                                // Keep the list's subgroup order when the board takes one of its fields.
                                if let Some(index) = fields.iter().position(|field| field == &id) {
                                    fields.swap(0, index);
                                } else if fields.is_empty() {
                                    fields.push(id.clone());
                                } else {
                                    fields[0] = id.clone();
                                }
                            } else if !fields.contains(&id) {
                                if let Some(previous) = fields.get_mut(at) {
                                    *previous = id.clone();
                                } else if fields.len() < MAX_LEVELS {
                                    fields.push(id.clone());
                                }
                            }
                            work.set_groups(fields, cx);
                        });
                        this.editing = None;
                        this.search
                            .update(cx, |search, cx| search.set_value("", window, cx));
                        window.focus(&this.focus, cx);
                        if board {
                            cx.emit(DismissEvent);
                        }
                    }))
                    .named(format!("group {field}")),
            );
        }
        choices.when(!any, |list| {
            list.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .text_color(cx.paint().on_surface_variant)
                    .says(cx.text("projects.plan.noResults")),
            )
        })
    }
}

impl Render for Groups {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let board = work.view.layout == "board";
        let fields = levels(&work.view);
        let mut body = column()
            .id("groups")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .gap(px(4.))
            .p(px(10.))
            .text_size(px(13.));
        let mut foot = row()
            .flex_none()
            .flex_wrap()
            .gap(px(4.))
            .px(px(8.))
            .py(px(6.))
            .border_t_1()
            .border_color(paint.outline_variant);
        if board {
            let choices = work
                .model
                .grouped
                .iter()
                .filter(|id| id.as_str() != work.group() && id.as_str() != "parentTask")
                .map(|id| (id.clone(), work.model.name(id), false));
            let choices = std::iter::once((String::new(), label("none", cx), false))
                .chain(choices)
                .collect();
            let state = self.work.clone();
            body = body.child(label("swimlane", cx)).child(choice_line(
                "swimlane",
                label("swimlane", cx),
                &work.view.swimlane.clone().unwrap_or_default(),
                choices,
                false,
                move |field: String, _, cx| {
                    state.update(cx, |work, cx| {
                        work.update(
                            |view| view.swimlane = Some(field).filter(|v| !v.is_empty()),
                            cx,
                        )
                    });
                },
            ));
            body = body.child(label("group", cx)).child(self.choices(0, cx));
        } else if fields.is_empty() {
            body = body.child(self.choices(0, cx));
        } else {
            for (at, field) in fields.iter().enumerate() {
                body = body.child(self.level(at, field, fields.len(), cx));
                if self.editing == Some(at) {
                    body = body.child(
                        self.choices(at, cx)
                            .ps(px(12.))
                            .border_s(px(2.))
                            .border_color(paint.outline_variant),
                    );
                }
            }
            let count = fields.len();
            if count >= MAX_LEVELS {
                let words = cx.text_with(
                    "projects.work.groupLimit",
                    &[("count", (MAX_LEVELS as i64).into())],
                );
                body = body.child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .text_color(paint.on_surface_variant)
                        .says(words),
                );
            } else if count < work.model.grouped.len() {
                let add = label("addSubgroup", cx);
                body = body.child(
                    small_button("add-level")
                        .ghost()
                        .h(px(36.))
                        .w_full()
                        .flex_none()
                        .accessibility_label(add.clone())
                        .child(
                            row()
                                .w_full()
                                .gap(px(10.))
                                .text_color(paint.primary)
                                .child(symbol("add").size(px(16.)))
                                .says(add),
                        )
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.toggle(count, window, cx)),
                        )
                        .named("add-level"),
                );
                if self.editing == Some(count) {
                    body = body.child(self.choices(count, cx));
                }
            }
            if !work.items.is_empty() {
                let closed = !work.folded.is_empty();
                let toggle = if closed { "expandAll" } else { "collapseAll" };
                foot = foot.child(
                    small_button("fold")
                        .ghost()
                        .worded(label(toggle, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.work.update(cx, |work, cx| {
                                let keys = if closed {
                                    Default::default()
                                } else {
                                    work.model
                                        .list_groups(
                                            &work.items,
                                            &work.view,
                                            &work.folded,
                                            label("ungrouped", cx),
                                        )
                                        .into_iter()
                                        .map(|g| g.key)
                                        .collect()
                                };
                                work.fold(keys, cx);
                            });
                        }))
                        .named("fold-groups"),
                );
            }
        }
        if !work.view.hidden.is_empty() {
            foot = foot.child(
                small_button("show-hidden")
                    .ghost()
                    .worded(label("showAll", cx))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.work
                            .update(cx, |work, cx| work.update(|view| view.hidden.clear(), cx))
                    }))
                    .named("show-hidden"),
            );
        }
        if !board && !fields.is_empty() {
            foot = foot.child(div().flex_1()).child(
                small_button("clear")
                    .ghost()
                    .worded(label("clearGroups", cx))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.editing = None;
                        this.search
                            .update(cx, |search, cx| search.set_value("", window, cx));
                        this.work.update(cx, |work, cx| work.set_groups(vec![], cx));
                    }))
                    .named("clear-groups"),
            );
        }
        column()
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .max_h((ows_ui::frame::inner(window).size.height * 0.8).min(px(520.)))
            .text_color(paint.on_surface)
            .child(
                head("flip_to_front", label("groupTool", cx), cx)
                    .child(close(cx))
                    .border_b_1()
                    .border_color(paint.outline_variant),
            )
            .child(body)
            .when(
                !board && !fields.is_empty() || !work.view.hidden.is_empty(),
                |panel| panel.child(foot),
            )
            .named("group-panel")
    }
}
