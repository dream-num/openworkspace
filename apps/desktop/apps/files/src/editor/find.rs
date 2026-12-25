//! The search of the menus: a command by its name, wherever it stands.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Role, StatefulInteractiveElement, Styled, Subscription,
    Window, div, prelude::FluentBuilder, px,
};
use gpui_component::input::{Escape, InputEvent, InputState, MoveDown, MoveUp};
use ows_ui::{
    Named, Paints, Words,
    parts::{column, quiet, row, small_input},
};
use ows_web::{
    WebPage,
    frame::{Command, Item},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Entry(String),
    Nothing,
}

pub struct Find {
    page: Entity<WebPage>,
    typed: Entity<InputState>,
    /// None until something was asked for.
    found: Option<Vec<Item>>,
    chosen: usize,
    asked: usize,
    _typing: Subscription,
}
impl EventEmitter<Found> for Find {}
impl Focusable for Find {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.typed.focus_handle(cx)
    }
}

impl Find {
    pub fn new(page: Entity<WebPage>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("files.editor.find");
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let _typing = cx.subscribe_in(&typed, window, |this, _, event, _, cx| match event {
            InputEvent::Change => this.ask(cx),
            InputEvent::PressEnter { .. } => this.take(this.chosen, cx),
            _ => {}
        });
        Self {
            page,
            typed,
            found: None,
            chosen: 0,
            asked: 0,
            _typing,
        }
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        self.asked += 1;
        let asked = self.asked;
        let text = self.typed.read(cx).value().trim().to_owned();
        if text.is_empty() {
            self.found = None;
            return cx.notify();
        }
        let answer = self
            .page
            .update(cx, |page, _| page.ask(|ask| Command::Find { ask, text }));
        cx.spawn(async move |this, cx| {
            let Ok(entries) = answer.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.asked == asked {
                    this.found = Some(entries.into_iter().flatten().collect());
                    this.chosen = 0;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn take(&self, at: usize, cx: &mut Context<Self>) {
        let item = self.found.as_ref().and_then(|found| found.get(at));
        if let Some(item) = item.filter(|item| item.off.is_none()) {
            cx.emit(Found::Entry(item.id.clone()));
        }
    }
    fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let count = self.found.as_ref().map_or(0, Vec::len);
        if count > 0 {
            self.chosen = (self.chosen as isize + by).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }
}

impl Render for Find {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let lines = self.found.iter().flatten().enumerate().map(|(at, item)| {
            let off = item.off.clone();
            let ink = if off.is_some() {
                paint.on_surface.opacity(0.4)
            } else {
                paint.on_surface
            };
            row()
                .id(("found", at))
                .role(Role::MenuItem)
                .aria_label(item.label.clone())
                .relative()
                .min_h(px(32.))
                .px(px(8.))
                .gap(px(12.))
                .rounded(px(5.))
                .text_color(ink)
                .when(self.chosen == at && off.is_none(), |line| {
                    line.bg(paint.state_hover)
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(item.label.clone())),
                )
                .children(item.path.clone().map(|path| {
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(paint.on_surface_variant)
                        .child(path)
                }))
                .when_some(off, |line, why| {
                    line.tooltip(move |window, cx| {
                        gpui_component::tooltip::Tooltip::new(why.clone()).build(window, cx)
                    })
                })
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if *over {
                        this.chosen = at;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.take(at, cx)))
                .named(item.id.clone())
        });
        let lines: Vec<_> = lines.collect();
        let nothing = self.found.as_ref().is_some_and(Vec::is_empty);
        super::bar::sheet(paint)
            .key_context("Popover")
            .w(px(340.))
            .p(px(6.))
            .gap(px(4.))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.walk(-1, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.walk(1, cx)))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Found::Nothing);
            }))
            .child(
                div()
                    .relative()
                    .child(small_input(&self.typed, cx))
                    .named("menus-field"),
            )
            .when(!lines.is_empty(), |sheet| {
                sheet.child(column().children(lines))
            })
            .when(nothing, |sheet| {
                sheet.child(
                    quiet(cx.text("files.editor.nothing"), cx)
                        .px(px(8.))
                        .py(px(6.)),
                )
            })
    }
}
