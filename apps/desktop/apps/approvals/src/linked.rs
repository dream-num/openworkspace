//! Requests that stand behind another one: finding them, and reading one without leaving where it is linked.

use crate::{
    about::About,
    answers,
    filter::{Filter, Narrowed},
    model::{HubItem, HubList, Request, RequestGet},
    tone::{day_of, inked},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Selectable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_api::approvals as api;
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words,
    checkbox::Checkbox,
    cut::cut,
    money::money,
    open,
    parts::{
        Ask, Pressed, Waits, bare, button, column, failed, framed, glyph, icon_button, input,
        quiet, row, toast_problem, waiting,
    },
};
use std::{rc::Rc, time::Duration};

const PAGE: i64 = 25;
/// How wide a request is that is shown over what is open, and the list of those that can be linked.
const WIDE: f32 = 760.;
/// How high the title, the field and the buttons around the list are.
const AROUND: f32 = 210.;

pub struct Linked {
    input: Entity<InputState>,
    filter: Entity<Filter>,
    /// Whether what narrows the list is shown.
    narrowing: bool,
    found: Loaded<Vec<HubItem>>,
    more: bool,
    chosen: Vec<String>,
    without: Vec<String>,
    turn: usize,
    _heard: [Subscription; 2],
}

/// Asks for requests to link.
pub fn ask<V: 'static>(
    without: Vec<String>,
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl Fn(&mut V, Vec<String>, &mut Context<V>) + 'static,
) {
    let list = cx.new(|cx| Linked::new(without, window, cx));
    let view = cx.entity();
    let then = Rc::new(move |chosen: Vec<String>, cx: &mut App| {
        view.update(cx, |view, cx| then(view, chosen, cx));
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let chosen = list.read(cx).chosen.clone();
        let label = cx.text_with("approvals.materials.add", &[("count", chosen.len().into())]);
        let then = then.clone();
        let leave = bare(button("cancel"), cx)
            .label(cx.text("approvals.action.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx));
        let add = button("confirm")
            .primary()
            .label(label)
            .waits(chosen.is_empty(), cx)
            .on_click(move |_, window, cx| {
                then(chosen.clone(), cx);
                window.close_dialog(cx);
            });
        framed(dialog, cx.text("approvals.materials.link"), WIDE)
            .child(list.clone())
            .footer(
                row()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(leave.named("cancel"))
                    .child(add.named("confirm")),
            )
    });
}

/// Shows a request over what is open, with a way to its own page.
pub fn show(request: Request, window: &mut Window, cx: &mut App) {
    let id = request.id.clone();
    Ask::new(request.title.clone(), cx.text("approvals.materials.open"))
        .icon("open_in_new")
        .width(WIDE)
        .closes()
        .open(
            move |_, cx| {
                let words = [
                    cx.text(&format!("approvals.status.{}", request.status))
                        .to_string(),
                    request.requester_name.clone(),
                    day_of(request.created_at, cx),
                ];
                let steps = request.steps.iter().map(|step| {
                    let state = cx.text(&format!("approvals.stepStatus.{}", step.status));
                    div().child(format!("{} \u{b7} {state}", step.label))
                });
                let shown = column()
                    .id("linked-request")
                    .gap(px(16.))
                    .max_h(px(480.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(words.join(" \u{b7} ")),
                    )
                    .child(answers::draw(&request, None, WIDE - 48., cx))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(ows_ui::MEDIUM)
                            .child(cx.text("approvals.detail.chainHeading")),
                    )
                    .children(steps)
                    .overflow_y_scrollbar();
                let shown = div().relative().child(shown);
                shown.named("linked-request").into_any_element()
            },
            move |window, cx| {
                window.close_all_dialogs(cx);
                open(Route::of(["approvals", &id]), window, cx);
                false
            },
            window,
            cx,
        );
}

impl Linked {
    fn new(without: Vec<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("approvals.materials.searchShort");
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let about = About::shared(cx);
        let filter = cx.new(|cx| Filter::linking(about, window, cx));
        let heard = [
            cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.look(cx);
                }
            }),
            cx.subscribe(&filter, |this, _, _: &Narrowed, cx| {
                this.look(cx);
                cx.notify();
            }),
        ];
        input.update(cx, |input, cx| input.focus(window, cx));
        let mut this = Self {
            input,
            filter,
            narrowing: false,
            found: Loaded::Waiting,
            more: false,
            chosen: vec![],
            without,
            turn: 0,
            _heard: heard,
        };
        this.look(cx);
        this
    }
    fn look(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.read(None, cx);
                }
            });
        })
        .detach();
    }
    fn read(&mut self, after: Option<api::hub_list::After>, cx: &mut Context<Self>) {
        let turn = self.turn;
        let words = self.input.read(cx).value().trim().to_owned();
        let on = after.is_some();
        let narrowed = self.filter.update(cx, |filter, cx| filter.input(cx));
        let input = api::HubListInput {
            kind: Some("template".into()),
            state: narrowed.state,
            template_id: narrowed.template_id,
            date_from: narrowed.date_from,
            date_to: narrowed.date_to,
            picker: Some(api::hub_list::Picker {
                query: Some(words),
                after,
            }),
            limit: Some(PAGE),
            ..Default::default()
        };
        cx.call::<HubList>(input, move |this, answer, _| {
            if this.turn != turn {
                return;
            }
            this.more = answer.as_ref().is_ok_and(|answer| answer.has_more);
            match (answer, this.found.ready_mut()) {
                (Ok(answer), Some(found)) if on => found.extend(answer.items),
                (answer, _) => this.found.take(answer.map(|answer| answer.items)),
            }
        });
    }
    /// Shows a request before it is chosen.
    fn look_into(&self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let input = api::RequestGetInput { id };
        cx.call_in::<RequestGet>(window, input, |_, answer, window, cx| match answer {
            Ok(request) => show(request, window, cx),
            Err(error) => toast_problem(&error, window, cx),
        });
    }
    fn turn(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.chosen.iter().position(|known| known == id) {
            Some(at) => drop(self.chosen.remove(at)),
            None => self.chosen.push(id.to_owned()),
        }
        cx.notify();
    }

    fn draw_item(&self, item: &HubItem, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let on = self.chosen.contains(&item.id);
        let (id, of) = (item.id.clone(), item.id.clone());
        let whose = match &item.template_name {
            Some(template) => format!("{} \u{b7} {template}", item.requester.name),
            None => item.requester.name.clone(),
        };
        let state = cx.text(&format!("approvals.status.{}", item.status));
        let sum = item
            .amount
            .map(|sum| money(sum, item.currency.as_deref(), cx));
        let small = |words: SharedString| div().text_size(px(12.)).child(words).into_any_element();
        let facts = row()
            .flex_none()
            .gap(px(14.))
            .text_size(px(13.))
            .children(sum)
            .child(state)
            .child(small(day_of(item.created_at, cx).into()));
        let look = icon_button(
            SharedString::from(format!("look {}", item.id)),
            "visibility",
            cx.text_with(
                "approvals.materials.preview",
                &[("name", item.title.clone().into())],
            ),
        )
        .icon(glyph("visibility").text_color(cx.paint().primary))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.look_into(of.clone(), window, cx);
        }));
        row()
            .id(SharedString::from(format!("link {}", item.id)))
            .role(Role::CheckBox)
            .aria_label(item.title.clone())
            .aria_toggled(on.into())
            .relative()
            .flex_none()
            .gap(px(12.))
            .pl(px(12.))
            .pr(px(6.))
            .py(px(10.))
            .rounded(px(8.))
            .border_1()
            .cursor_pointer()
            .pressed(paint.focus_ring)
            .map(|line| {
                if on {
                    line.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                        .border_color(paint.primary)
                } else {
                    line.border_color(paint.outline_variant)
                        .text_color(paint.on_surface_variant)
                        .hover(|line| line.bg(paint.state_hover))
                }
            })
            // The whole line is pressed: what stands in it only shows whether it is chosen.
            .child(Checkbox::new("chosen").checked(on).tab_stop(false))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().truncate().child(cut(item.title.clone())))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .child(cut(whose)),
                    ),
            )
            .child(facts)
            .child(look.named(format!("look {}", item.title)))
            .on_click(cx.listener(move |this, _, _, cx| this.turn(&id, cx)))
            .named(format!("link {}", item.title))
    }

    fn draw_found(&self, cx: &mut Context<Self>) -> AnyElement {
        let items = match &self.found {
            Loaded::Waiting => return div().h(px(24.)).child(waiting(cx)).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.look(cx));
                return failed(error, again, cx).into_any_element();
            }
            Loaded::Ready(items) => items,
        };
        let shown = items.iter().filter(|item| !self.without.contains(&item.id));
        let lines: Vec<_> = shown.map(|item| self.draw_item(item, cx)).collect();
        if lines.is_empty() && !self.more {
            return quiet(cx.text("approvals.materials.empty"), cx)
                .py(px(12.))
                .into_any_element();
        }
        let last = items.last().map(|item| api::hub_list::After {
            created_at: item.created_at,
            id: item.id.clone(),
        });
        let more = self.more.then(|| {
            let words = cx.text("approvals.materials.loadMore");
            button("load-more")
                .ghost()
                .accessibility_label(words.clone())
                .child(inked(None, words, cx.paint().primary, false))
                .on_click(cx.listener(move |this, _, _, cx| this.read(last.clone(), cx)))
                .named("load-more")
        });
        column()
            .gap(px(8.))
            .children(lines)
            .children(more.map(|more| row().justify_center().child(more)))
            .into_any_element()
    }
}
impl Render for Linked {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The dialog is as high as what it lists, up to most of the window.
        let most = (window.viewport_size().height * 0.92).min(px(740.)) - px(AROUND);
        let label = match self.filter.update(cx, |filter, cx| filter.count(cx)) {
            0 => cx.text("approvals.filter.toggle"),
            count => cx.text_with("approvals.filter.count", &[("count", count.into())]),
        };
        let toggle = button("link-filters")
            .ghost()
            .accessibility_label(label.clone())
            .child(inked(Some("filter_list"), label, cx.paint().primary, false))
            .selected(self.narrowing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.narrowing = !this.narrowing;
                cx.notify();
            }))
            .named("link-filters");
        let find = div()
            .relative()
            .flex_1()
            .child(input(&self.input, cx))
            .named("find-request");
        column()
            .gap(px(12.))
            .child(row().gap(px(8.)).child(find).child(toggle))
            .children(self.narrowing.then(|| self.filter.clone()))
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("requests-to-link")
                            .min_h(px(200.))
                            .max_h(most)
                            .overflow_y_scroll()
                            .child(self.draw_found(cx)),
                    )
                    .named("to-link"),
            )
    }
}
