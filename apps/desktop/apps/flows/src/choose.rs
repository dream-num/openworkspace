//! Choosing one of many: a field to search in, and the list below it. It opens under the field that holds the choice,
//! as on the page, and in a dialog where there is no such field. Used wherever a menu would be too long.

use crate::draw::{self, NARROW, finds, mark, narrows, sought};
use gpui::{
    App, AppContext, Context, Div, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    Render, Role, ScrollStrategy, SharedString, StyleRefinement, Subscription,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};
use gpui_component::{
    WindowExt,
    button::Button,
    input::{InputEvent, InputState},
    popover::Popover,
};
use ows_ui::{
    Named, Paints, Words,
    parts::{column, quiet, row, symbol},
};
use std::rc::Rc;

#[derive(Clone, Default)]
pub struct Offer {
    pub value: String,
    pub label: SharedString,
    pub line: SharedString,
    pub icon: Option<&'static str>,
    /// What it stands with, where there are so many that they are told apart.
    pub group: SharedString,
}
impl Offer {
    pub fn new(value: impl Into<String>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = line.into();
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = group.into();
        self
    }
}

type Chosen = Rc<dyn Fn(String, &mut Window, &mut App)>;
type Closes = Rc<dyn Fn(&mut Window, &mut App)>;
/// How high a line of the list under a field is, and how high the list gets before it scrolls: less under the groups.
const LINE: f32 = 36.;
const HIGH: f32 = 280.;

struct Chooser {
    options: Vec<Offer>,
    /// The options that fit what is typed, by their places.
    found: Vec<usize>,
    at: usize,
    search: Entity<InputState>,
    chosen: Chosen,
    closes: Closes,
    /// The value that holds now, where the list stands under its field.
    holds: Option<String>,
    group: SharedString,
    list: UniformListScrollHandle,
    _typed: Subscription,
}

/// A field that holds one of many, and opens the list of them under itself. `label` says what is chosen.
pub fn choice(
    name: impl Into<SharedString>,
    field: Button,
    label: impl Into<SharedString>,
    holds: impl Into<String>,
    offers: Vec<Offer>,
    chosen: impl Fn(String, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let (name, holds): (SharedString, String) = (name.into(), holds.into());
    let hint = cx.text_with(
        "flows.catalog.searchOptions",
        &[("name", label.into().into())],
    );
    let is_grouped = groups(&offers).len() > 1;
    let (offers, chosen): (_, Chosen) = (Rc::new(offers), Rc::new(chosen));
    let id = SharedString::from(format!("list {name}"));
    let list = Popover::new(id.clone())
        .trigger(field.w_full())
        .trigger_style(StyleRefinement::default().w_full())
        .rounded(px(12.))
        .p(px(8.))
        .w(px(if is_grouped { 420. } else { 280. }))
        .content(move |_, window, cx| {
            let popover = cx.entity();
            let (offers, chosen) = (offers.clone(), chosen.clone());
            let (hint, holds) = (hint.clone(), holds.clone());
            window.use_keyed_state(id.clone(), cx, move |window, cx| {
                let closes = move |window: &mut Window, cx: &mut App| {
                    popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                };
                let mut chooser =
                    Chooser::new(hint, (*offers).clone(), chosen, Rc::new(closes), window, cx);
                let at = offers.iter().position(|offer| offer.value == holds);
                chooser.at = at.unwrap_or_default();
                chooser
                    .list
                    .scroll_to_item(chooser.at, ScrollStrategy::Center);
                chooser.holds = Some(holds);
                let focus = chooser.focus_handle(cx);
                window.defer(cx, move |window, cx| window.focus(&focus, cx));
                chooser
            })
        });
    div().relative().min_w_0().child(list).named(name)
}
/// How many there may be before they are searched for, as on the page.
pub const FEW: usize = 11;
/// The one of the choices over a list that may be long: a menu while there are few.
pub fn narrowed(
    name: &str,
    label: SharedString,
    holds: &str,
    offers: Vec<Offer>,
    chosen: impl Fn(String, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    if offers.len() <= FEW {
        let choices = offers.into_iter().map(|offer| (offer.value, offer.label));
        return narrows(name, &holds.to_owned(), choices.collect(), cx, chosen);
    }
    let shown = offers.iter().find(|offer| offer.value == holds);
    let shown = shown.map(|offer| offer.label.clone()).unwrap_or_default();
    let field = draw::seeks(format!("{name} field"), shown, cx).h(px(NARROW));
    let field = choice(name.to_owned(), field, label, holds, offers, chosen, cx);
    field.flex_1().min_w(px(100.))
}
/// The groups the offers stand in, in the order each first comes.
fn groups(offers: &[Offer]) -> Vec<SharedString> {
    let mut groups: Vec<SharedString> = vec![];
    for offer in offers {
        if !offer.group.is_empty() && !groups.contains(&offer.group) {
            groups.push(offer.group.clone());
        }
    }
    groups
}

/// Opens the dialog, its field saying `hint` while it is empty. `chosen` gets the value and the dialog closes.
pub fn choose(
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    options: Vec<Offer>,
    chosen: impl Fn(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, hint) = (title.into(), hint.into());
    let closes = |window: &mut Window, cx: &mut App| window.close_dialog(cx);
    let chooser =
        cx.new(|cx| Chooser::new(hint, options, Rc::new(chosen), Rc::new(closes), window, cx));
    let focus = chooser.focus_handle(cx);
    window.open_dialog(cx, move |dialog, _, _| {
        ows_ui::parts::framed(dialog, title.clone(), 520.).child(chooser.clone())
    });
    window.focus(&focus, cx);
}

impl Focusable for Chooser {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}
impl Chooser {
    fn new(
        hint: SharedString,
        options: Vec<Offer>,
        chosen: Chosen,
        closes: Closes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.find(cx),
            InputEvent::PressEnter { .. } => this.take(this.at, window, cx),
            _ => {}
        });
        Self {
            found: (0..options.len()).collect(),
            options,
            at: 0,
            search,
            chosen,
            closes,
            holds: None,
            group: SharedString::default(),
            list: UniformListScrollHandle::new(),
            _typed: typed,
        }
    }
    fn find(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let fits = |option: &Offer| {
            let text = format!("{} {} {}", option.label, option.line, option.value).to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        };
        let options = self.options.iter().enumerate();
        self.found = options
            .filter(|(_, option)| self.group.is_empty() || option.group == self.group)
            .filter(|(_, option)| fits(option))
            .map(|(at, _)| at)
            .collect();
        self.at = 0;
        self.list.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }
    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(option) = self.found.get(at).map(|at| &self.options[*at]) else {
            return;
        };
        let (value, chosen) = (option.value.clone(), self.chosen.clone());
        (self.closes.clone())(window, cx);
        window.defer(cx, move |window, cx| chosen(value, window, cx));
    }
    fn pressed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.found.len().saturating_sub(1);
        self.at = match event.keystroke.key.as_str() {
            "down" => (self.at + 1).min(last),
            "up" => self.at.saturating_sub(1),
            _ => return,
        };
        self.list.scroll_to_item(self.at, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Chooser {
    /// The list under a field: what it is chosen from in lines, the one that holds with a tick.
    fn under(&self, holds: &str, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let groups = groups(&self.options);
        let is_grouped = groups.len() > 1;
        let tags = is_grouped && self.group.is_empty();
        let holds = holds.to_owned();
        let rows = uniform_list(
            "options",
            self.found.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let line = |at: usize| {
                    let option = this.options.get(*this.found.get(at)?)?.clone();
                    let is_held = option.value == holds;
                    let value = option.value.clone();
                    let line = row()
                        .id(at)
                        .role(Role::ListBoxOption)
                        .aria_selected(is_held)
                        .aria_label(option.label.clone())
                        .h(px(LINE))
                        .w_full()
                        .gap(px(8.))
                        .px(px(12.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .map(|line| match (is_held, at == this.at) {
                            (true, _) => line
                                .bg(paint.secondary_container)
                                .text_color(paint.on_secondary_container),
                            (_, true) => line.bg(paint.state_hover),
                            _ => line.hover(|line| line.bg(paint.state_hover)),
                        })
                        .on_click(cx.listener(move |this, _, window, cx| this.take(at, window, cx)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(ows_ui::cut::cut(option.label.clone())),
                        )
                        .when(tags && !option.group.is_empty(), |line| {
                            let group = quiet(option.group.clone(), cx).text_size(px(12.));
                            line.child(group.flex_none())
                        })
                        .when(is_held, |line| {
                            line.child(symbol("check").size(px(18.)).flex_none())
                        })
                        .named(format!("option {value}"));
                    Some(line)
                };
                range.filter_map(line).collect()
            }),
        )
        .track_scroll(&self.list)
        .h(px(
            (LINE * self.found.len().max(1) as f32).min(HIGH - if is_grouped { 72. } else { 0. })
        ));
        let all = std::iter::once(SharedString::default()).chain(groups);
        let pills: Vec<_> = all
            .map(|group| {
                let label = if group.is_empty() {
                    cx.text("flows.groups.all")
                } else {
                    group.clone()
                };
                let id = format!("group {label}");
                crate::home::choice(id, label, group == self.group, cx)
                    .h(px(30.))
                    .px(px(8.))
                    .font_weight(gpui::FontWeight::NORMAL)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.group = group.clone();
                        this.find(cx);
                        window.focus(&this.focus_handle(cx), cx);
                    }))
            })
            .collect();
        let none = self.found.is_empty();
        column()
            .gap(px(8.))
            .text_color(paint.on_surface)
            .on_key_down(cx.listener(Self::pressed))
            .child(finds("search", &self.search, cx))
            .when(is_grouped, |list| {
                list.child(row().flex_wrap().gap(px(4.)).children(pills))
            })
            .child(if none {
                let none = quiet(cx.text("flows.catalog.empty"), cx);
                none.p(px(8.)).into_any_element()
            } else {
                rows.into_any_element()
            })
    }
}

impl Render for Chooser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(holds) = self.holds.clone() {
            return self.under(&holds, cx);
        }
        let paint = cx.paint();
        let lined = self.options.iter().any(|option| !option.line.is_empty());
        let height = px(if lined { 52. } else { 36. });
        let rows = uniform_list(
            "options",
            self.found.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|at| {
                        let option = this.options.get(*this.found.get(at)?)?.clone();
                        Some(
                            row()
                                .id(at)
                                .role(Role::ListBoxOption)
                                .aria_label(option.label.clone())
                                .h(height)
                                .w_full()
                                .gap(px(10.))
                                .px(px(10.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .map(|row| match at == this.at {
                                    true => row.bg(paint.item_highlight),
                                    false => row.hover(|row| row.bg(paint.state_hover)),
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.take(at, window, cx);
                                }))
                                .children(option.icon.map(|icon| mark(icon, 28., cx)))
                                .child(
                                    column()
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .truncate()
                                                .child(ows_ui::cut::cut(option.label.clone())),
                                        )
                                        .when(!option.line.is_empty(), |text| {
                                            text.child(quiet(option.line.clone(), cx).truncate())
                                        }),
                                )
                                .named(format!("option {}", option.value)),
                        )
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.list)
        .h(height * (self.found.len().clamp(1, 8) as f32));
        column()
            .gap(px(10.))
            .on_key_down(cx.listener(Self::pressed))
            .child(sought("search", &self.search, cx))
            .child(if self.found.is_empty() {
                quiet(cx.text("flows.catalog.empty"), cx)
                    .py(px(8.))
                    .into_any_element()
            } else {
                rows.into_any_element()
            })
    }
}
