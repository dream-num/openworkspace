//! The search of the menus: a command by its name, wherever it stands.

use super::{
    Lies,
    menu::{Drawings, drawings},
    pieces::{bare, drawing, inks, line, own, popup_at},
    tools::FIND_OPEN,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, Role, StatefulInteractiveElement,
    Styled, Subscription, Window, anchored, deferred, div, prelude::FluentBuilder, px,
};
use gpui_component::input::{Escape, InputEvent, InputState, MoveDown, MoveUp};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{quiet, row},
    tip::Tip,
};
use ows_web::{
    WebPage,
    frame::{Command, Item},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Entry(String),
    /// Something that opens: the page draws what is in it, all of it or the one entry that was found there.
    Panel(String),
    Nothing,
}

pub struct Find {
    page: Entity<WebPage>,
    typed: Entity<InputState>,
    /// None until something was asked for.
    found: Option<Vec<Item>>,
    drawings: Drawings,
    /// Where what was found lies: a press there is one within the search.
    lies: Lies,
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
    pub fn new(
        page: Entity<WebPage>,
        lies: Lies,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
            drawings: Drawings::new(),
            lies,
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
                    this.drawings = drawings(&entries, this.page.read(cx).frame());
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
            let id = item.id.clone();
            cx.emit(match item.panel {
                Some(_) => Found::Panel(id),
                None => Found::Entry(id),
            });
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

    /// What was found, under the field: its icon, its name, and the menu it stands in.
    fn line(&self, at: usize, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let off = item.off.clone();
        let chosen = self.chosen == at && off.is_none();
        let inks = inks(chosen, off.is_some(), cx);
        let icon = item.icon.as_ref();
        let icon = icon.and_then(|icon| {
            let drawn = self.drawings.get(icon);
            drawing(icon, drawn, 18., Some(inks.icon), cx)
        });
        let end = if chosen {
            inks.end
        } else {
            paint.on_surface_variant
        };
        line(("found", at), chosen, off.is_some(), cx)
            .role(Role::MenuItem)
            .aria_label(item.label.clone())
            .ps(px(12.))
            .pe(px(20.))
            .child(div().w(px(22.)).flex_none().children(icon))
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
                    .ps(px(20.))
                    .text_size(px(12.))
                    .text_color(end)
                    .child(path)
            }))
            .when_some(off, |line, why| line.tip(why))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over && this.chosen != at {
                    this.chosen = at;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.take(at, cx)))
            .named(item.id.clone())
            .into_any_element()
    }
}

impl Render for Find {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let found = self.found.as_ref().map(|found| {
            let found = found.iter().enumerate();
            let lines: Vec<_> = found.map(|(at, item)| self.line(at, item, cx)).collect();
            let nothing = lines.is_empty().then(|| {
                let nothing = quiet(cx.text("files.editor.nothing"), cx);
                nothing.px(px(12.)).py(px(6.))
            });
            // As wide as what was found, as in the page.
            let found = popup_at(&self.lies, cx)
                .min_w(px(120.))
                .py(px(6.))
                .children(lines)
                .children(nothing);
            let found = anchored().snap_to_window_with_margin(px(8.)).child(found);
            div()
                .absolute()
                .at_start()
                .top_full()
                .pt(px(6.))
                .child(deferred(found).with_priority(1))
        });
        let icon = own("Search", 18., self.page.read(cx).frame(), cx);
        let field = row()
            .relative()
            .w(px(FIND_OPEN))
            .h(px(26.))
            .px(px(7.))
            .gap(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(paint.line())
            .bg(paint.surface)
            .text_color(paint.on_surface_variant)
            .children(icon)
            .child(div().flex_1().min_w_0().child(bare(&self.typed, 13., 24.)))
            .named("menus-field");
        div()
            .relative()
            .key_context("Popover")
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.walk(-1, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.walk(1, cx)))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Found::Nothing);
            }))
            .child(field)
            .children(found)
    }
}
