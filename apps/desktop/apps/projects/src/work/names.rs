//! Names that are written where they stand: a new one for a task or a stage, and the title of a task that is added.

use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, Focusable, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{Escape, InputEvent, InputState},
};
use ows_ui::{
    Named, Paints, Sides,
    parts::{Worded, glyph, row, small_button, small_input, tiny_icon_button},
};

use super::{Work, changes::Place, label};

/// Escape or the cross was pressed, or what was asked for is done.
pub struct Left;

type Saves = dyn Fn(String, &mut Window, &mut App);

/// A name in the place of the old one.
pub struct Naming {
    work: Entity<Work>,
    field: Entity<InputState>,
    before: String,
    label: SharedString,
    save: Rc<Saves>,
    _heard: Subscription,
}
impl EventEmitter<Left> for Naming {}
impl Naming {
    /// `save` gets the new name, and says itself when this may go.
    pub fn new(
        work: Entity<Work>,
        before: &str,
        label: SharedString,
        save: impl Fn(String, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = before.to_owned();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let heard = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        let writes = field.clone();
        window.defer(cx, move |window, cx| {
            writes.update(cx, |field, cx| {
                field.focus(window, cx);
                field.select_all(window, cx);
            });
        });
        Self {
            work,
            field,
            before: before.into(),
            label,
            save: Rc::new(save),
            _heard: heard,
        }
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.field.read(cx).value().trim().to_owned();
        if name.is_empty() || self.work.read(cx).is_busy(cx) {
            return;
        }
        if name == self.before {
            return cx.emit(Left);
        }
        (self.save.clone())(name, window, cx);
    }
}
impl Render for Naming {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.field.read(cx).value().trim().is_empty();
        let is_busy = self.work.read(cx).is_busy(cx);
        row()
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Left);
            }))
            // What it stands on opens something with a click.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div().flex_1().min_w_0().child(
                    small_input(&self.field, cx)
                        .aria_label(self.label.clone())
                        .readonly(is_busy),
                ),
            )
            .child(
                tiny_icon_button("name-save", "check", label("save", cx))
                    .disabled(is_empty || is_busy)
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.save(window, cx);
                    }))
                    .named("name-save"),
            )
            .child(
                tiny_icon_button("name-cancel", "close", label("cancel", cx))
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(Left);
                    }))
                    .named("name-cancel"),
            )
            .named("naming")
    }
}

type Puts = dyn Fn(&App) -> Place;

/// A task that is added by its title alone, and the next one after it.
pub struct Making {
    work: Entity<Work>,
    field: Entity<InputState>,
    put: Rc<Puts>,
    /// Whether its buttons stand beside the field, as in a list, or under it, as in a column.
    is_wide: bool,
    _heard: Subscription,
}
impl EventEmitter<Left> for Making {}
impl Making {
    /// `put` says where the next one goes, each time one is made.
    pub fn new(
        work: Entity<Work>,
        is_wide: bool,
        put: impl Fn(&App) -> Place + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = label("title", cx);
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe_in(
            &field,
            window,
            |this, field, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    if field.read(cx).value().trim().is_empty() {
                        cx.emit(Left);
                    } else {
                        this.make(true, window, cx);
                    }
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        );
        let writes = field.focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&writes, cx));
        Self {
            work,
            field,
            put: Rc::new(put),
            is_wide,
            _heard: heard,
        }
    }
    fn make(&mut self, again: bool, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.field.read(cx).value().trim().to_owned();
        if title.is_empty() || self.work.read(cx).is_busy(cx) {
            return;
        }
        let place = (self.put)(cx);
        let this = cx.entity().downgrade();
        self.work.update(cx, |work, cx| {
            work.create(title, place, window, cx, move |_, window, cx| {
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        if !again {
                            return cx.emit(Left);
                        }
                        this.field.update(cx, |field, cx| {
                            field.set_value("", window, cx);
                            field.focus(window, cx);
                        });
                        cx.notify();
                    });
                });
            });
        });
    }
}
impl Render for Making {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let is_empty = self.field.read(cx).value().trim().is_empty();
        let is_busy = self.work.read(cx).is_busy(cx);
        let hint = label("title", cx);
        let field = small_input(&self.field, cx)
            .aria_label(hint)
            .readonly(is_busy);
        let buttons = row()
            .flex_none()
            .gap(px(8.))
            .child(
                small_button("make-task")
                    .primary()
                    .disabled(is_empty || is_busy)
                    .worded(label("addTask", cx))
                    .on_click(cx.listener(|this, _, window, cx| this.make(false, window, cx)))
                    .named("make-task"),
            )
            .child(
                tiny_icon_button("make-cancel", "close", label("cancel", cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Left)))
                    .named("make-cancel"),
            );
        let form = div()
            .relative()
            .along()
            .gap(px(8.))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Left);
            }));
        let form = if self.is_wide {
            form.items_center()
                .w(px(390.))
                .max_w_full()
                .child(div().flex_1().min_w_0().child(field.h(px(36.))))
        } else {
            form.flex_col()
                .p(px(9.))
                .mb(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .child(field.h(px(34.)))
        };
        form.child(buttons).named("making")
    }
}
/// What begins it.
pub fn add_button(id: impl Into<SharedString>, cx: &App) -> gpui_component::button::Button {
    small_button(id.into())
        .ghost()
        .text_color(cx.paint().on_surface_variant)
        .icon(glyph("add").size(px(16.)))
        .worded(label("addTask", cx))
}
/// How much is done of some tasks, or what their numbers come to, as the view asks.
pub fn summary(
    work: &Work,
    items: &[&crate::sources::Item],
    is_done_only: bool,
    cx: &App,
) -> Option<gpui::Stateful<gpui::Div>> {
    use super::{cells::number, model, tone::bar};
    use crate::sources::Kind;
    use ows_ui::{Words, tip::Tip};
    let paint = cx.paint();
    let tasks = items.iter().filter(|item| item.kind == Kind::Task);
    let tasks = tasks.copied().collect::<Vec<_>>();
    if tasks.is_empty() {
        return None;
    }
    let line = row()
        .id(SharedString::from(format!("summary {}", tasks[0].id)))
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(paint.on_surface_variant);
    let how = work.view.aggregate.as_deref().filter(|_| !is_done_only);
    if let (Some(how), Some(measure)) = (
        how.filter(|how| *how != "completion"),
        work.view.measure.as_deref(),
    ) {
        let values = tasks
            .iter()
            .flat_map(|item| work.model.values(item, measure));
        let values = values.filter_map(|value| value.parse().ok());
        let result = model::aggregate(how, &values.collect::<Vec<f64>>());
        let field = work.model.field(measure);
        let value = match result.filter(|result| result.is_finite()) {
            Some(value) => number(value, field, 3),
            None => "\u{2014}".into(),
        };
        let name = field.map(|field| field.name.clone()).unwrap_or_default();
        let name = format!("{name} \u{b7} {}", label(how, cx));
        return Some(line.says(name).says(value));
    }
    let done = tasks.iter().filter(|item| item.status == "done").count();
    let share = done as f32 / tasks.len() as f32;
    let told = [("done", done.into()), ("total", tasks.len().into())];
    let line = line
        .tip(cx.text_with("projects.work.groupCount", &told))
        .child(bar(share, paint.success, cx).w(px(72.)))
        .child(format!("{done}/{}", tasks.len()))
        .child(ows_ui::money::percent((share * 100.).into(), 0));
    Some(line)
}
