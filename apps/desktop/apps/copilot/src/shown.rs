//! The parts of an answer that are used and not only read: charts to look into, tabs, forms and drafts. Each is a
//! view of its own, which keeps what the person typed or opened while the conversation around it goes on.

use crate::{
    lines::{lines, range},
    panel::triangle,
    prose::{Copy, prose},
    visual::{Field, Item, Series, Visual, amount},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, HighlightStyle, Hsla,
    IntoElement, ParentElement, Render, Role, SharedString, Styled, Subscription, Window, div,
    prelude::*, px, relative,
};
use gpui_component::{
    button::ButtonVariants,
    chart::PieChart,
    date_picker::{DatePickerEvent, DatePickerState},
    input::{InputState, TextareaState},
    slider::{Slider, SliderEvent, SliderState},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    flow::Rich,
    parts::{Waits, Worded, bare, button, column, input, row, small_button, tonal},
    pick::{Day, choice_button, choice_field, date_field},
    picture::picture,
};
use std::collections::HashSet;

/// Words for the person's message: a filled form.
pub struct Insert(pub String);

/// The pictures an item may name: the files of the turn, by the addresses the answer knows them by.
pub type Pictures = Vec<(String, String)>;

/// What is written into a field of a form.
enum Entry {
    Line(Entity<InputState>),
    Day {
        day: Entity<DatePickerState>,
        _heard: Subscription,
    },
    Choice(String),
}
impl Entry {
    fn new(field: &Field, window: &mut Window, cx: &mut Context<Shown>) -> Self {
        match field.kind.as_str() {
            "select" => Self::Choice(String::new()),
            "date" => {
                let day = date_field(None, window, cx);
                let heard = cx.subscribe(&day, |_, _, _: &DatePickerEvent, cx| cx.notify());
                Self::Day { day, _heard: heard }
            }
            kind => {
                let hint = if kind == "time" { "09:00" } else { "" };
                Self::Line(cx.new(|cx| InputState::new(window, cx).placeholder(hint)))
            }
        }
    }
    fn value(&self, cx: &App) -> String {
        match self {
            Self::Line(line) => line.read(cx).value().trim().to_owned(),
            Self::Day { day, .. } => {
                let day = day.read(cx).date().start();
                day.map_or(String::new(), |day| day.to_string())
            }
            Self::Choice(choice) => choice.clone(),
        }
    }
}

pub struct Shown {
    visual: Visual,
    /// Which series, or which tab.
    chosen: usize,
    /// The label of a chart whose values are written out. Until the person looks at one it is the last, or the largest part.
    active: Option<usize>,
    /// The same with the keys, under a chart of lines.
    slider: Option<(Entity<SliderState>, Subscription)>,
    /// Whether the numbers of a chart are listed too.
    numbers: bool,
    /// The details that are open.
    open: HashSet<usize>,
    entries: Vec<Entry>,
    pictures: Pictures,
}
impl EventEmitter<Insert> for Shown {}

impl Shown {
    pub fn new(
        visual: Visual,
        pictures: Pictures,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fields = match &visual {
            Visual::Form { fields, .. } => fields.clone(),
            _ => vec![],
        };
        let last = match &visual {
            Visual::Chart { kind, labels, .. } if kind == "line" => labels.len() - 1,
            _ => 0,
        };
        let slider = (last > 0).then(|| {
            let slider = cx.new(|_| {
                let slider = SliderState::new().min(0.).max(last as f32).step(1.);
                slider.default_value(last as f32)
            });
            let heard = cx.subscribe(&slider, |this, _, event, cx| {
                if let SliderEvent::Change(value) = event {
                    this.active = Some(value.end() as usize);
                    cx.notify();
                }
            });
            (slider, heard)
        });
        Self {
            active: None,
            slider,
            entries: (fields.iter())
                .map(|field| Entry::new(field, window, cx))
                .collect(),
            visual,
            chosen: 0,
            numbers: false,
            open: HashSet::new(),
            pictures,
        }
    }

    /// Writes out the values of one label.
    pub fn look_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = Some(at);
        if let Some((slider, _)) = &self.slider {
            slider.update(cx, |slider, cx| slider.set_value(at as f32, window, cx));
        }
        cx.notify();
    }

    fn chart(
        &self,
        kind: &str,
        title: &str,
        labels: &[String],
        series: &[Series],
        unit: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let chosen = self.chosen.min(series.len() - 1);
        let picker = (series.len() > 1).then(|| {
            let names = series.iter().enumerate();
            let names = names
                .map(|(at, row)| (at, row.name.clone().into()))
                .collect();
            let view = cx.entity();
            choice_button("series", &self.chosen, names, move |at, _, cx| {
                view.update(cx, |this, cx| {
                    this.chosen = at;
                    cx.notify();
                });
            })
        });
        let head = row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(strong(title).flex_1().min_w(px(120.)))
            .children(picker)
            .when(series.len() == 1 && series[0].name != title, |head| {
                head.child(small(series[0].name.clone(), cx))
            });
        let last = labels.len() - 1;
        let values = &series[chosen].values;
        let drawn = match kind {
            "pie" => self.pie(labels, values, unit, cx),
            "line" => {
                let active = self.active.unwrap_or(last);
                lines(labels, series, chosen, active, unit, cx)
            }
            _ => bars(labels, values, unit, cx),
        };
        let slider = self.slider.as_ref().map(|(slider, _)| {
            let slider = Slider::new(slider)
                .horizontal()
                .bg(paint.primary)
                .text_color(paint.primary)
                .accessibility_label(cx.text("copilot.visual.point"));
            // The control is higher than the page's by the room around it.
            let slider = div().relative().my(px(-4.)).child(slider);
            slider.named("points")
        });
        let open = self.numbers;
        let fold = row()
            .id("numbers")
            .relative()
            .role(Role::Button)
            .aria_label(cx.text("copilot.visual.data"))
            .aria_expanded(open)
            .tab_index(0)
            .self_to_start()
            .gap(px(3.))
            .ms(px(-5.))
            .cursor_pointer()
            .child(triangle(open).text_color(paint.primary))
            .child(small(cx.text("copilot.visual.data"), cx))
            .on_click(cx.listener(|this, _, _, cx| {
                this.numbers = !this.numbers;
                cx.notify();
            }))
            .named("numbers");
        let numbers = column()
            .gap(px(10.))
            .pt(px(12.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(fold)
            .children(open.then(|| table(labels, series, unit, cx)));
        column()
            .gap(px(14.))
            .child(head)
            .child(drawn)
            .children(slider)
            .child(numbers)
            .into_any_element()
    }

    fn pie(
        &self,
        labels: &[String],
        values: &[f64],
        unit: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let total: f64 = values.iter().sum();
        let slices: Vec<(usize, f64)> = values.iter().copied().enumerate().collect();
        let tones: Vec<_> = (0..slices.len()).map(|at| tone(at, cx)).collect();
        // The first of the largest parts, as the page takes it.
        let largest = slices.iter().rev().max_by(|a, b| a.1.total_cmp(&b.1));
        let active = self.active.or(largest.map(|(at, _)| *at)).unwrap_or(0);
        let parts = labels.iter().zip(&slices).map(|(label, (at, value))| {
            let at = *at;
            row()
                .id(("part", at))
                .relative()
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_selected(at == active)
                .tab_index(0)
                .gap(px(10.))
                .p(px(9.))
                .rounded(px(8.))
                .cursor_pointer()
                .when(at == active, |part| part.bg(paint.surface_container_low))
                .child(div().size(px(10.)).flex_none().rounded_full().bg(tones[at]))
                .child(div().min_w_0().says(label.clone()))
                .child(div().ms_auto().flex_none().child(amount(*value, unit)))
                .on_hover(cx.listener(move |this, over, window, cx| {
                    if *over {
                        this.look_at(at, window, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| this.look_at(at, window, cx)))
                .named(format!("part {label}"))
        });
        let parts: Vec<_> = parts.collect();
        let share = (values[active] * 1000. / total).round() / 10.;
        let wheel = PieChart::new(slices)
            .id("pie")
            .value(|slice| slice.1 as f32)
            .color(move |slice| tones[slice.0])
            .outer_radius(80.)
            .inner_radius(55.)
            .appear(false);
        let share = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(18.))
            .font_weight(FontWeight::BOLD)
            .says(format!("{share}%"));
        row()
            .flex_wrap()
            .justify_center()
            .gap(px(20.))
            .child(
                div()
                    .relative()
                    .size(px(160.))
                    .flex_none()
                    .child(wheel)
                    .child(share),
            )
            .child(column().flex_1().min_w(px(190.)).children(parts))
            .into_any_element()
    }

    fn items(
        &self,
        kind: &str,
        title: &str,
        items: &[Item],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let body = column().gap(px(14.));
        let body = body.when(kind != "details" || items[0].label != title, |body| {
            body.child(strong(title))
        });
        let mut held: Vec<_> = (items.iter().enumerate())
            .map(|(at, item)| self.held(at, item, kind == "metrics", window, cx))
            .collect();
        match kind {
            "tabs" => {
                let chosen = self.chosen.min(items.len() - 1);
                let tabs = items.iter().enumerate().map(|(at, item)| {
                    let tab = small_button(("tab", at)).worded(item.label.clone());
                    let tab = match at == chosen {
                        true => tonal(tab, cx),
                        false => bare(tab, cx),
                    };
                    tab.h(px(34.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.chosen = at;
                            cx.notify();
                        }))
                        .named(format!("tab {}", item.label))
                });
                let tabs = row().flex_wrap().gap(px(4.)).children(tabs);
                body.child(tabs)
                    .child(held.swap_remove(chosen))
                    .into_any_element()
            }
            "details" => {
                let parts = items.iter().zip(held).enumerate();
                let parts = parts.map(|(at, (item, held))| {
                    let open = self.open.contains(&at);
                    let head = row()
                        .id(("detail", at))
                        .relative()
                        .role(Role::Button)
                        .aria_label(item.label.clone())
                        .aria_expanded(open)
                        .tab_index(0)
                        .gap(px(3.))
                        .ms(px(-5.))
                        .cursor_pointer()
                        .child(triangle(open).text_color(paint.primary))
                        .child(div().min_w_0().says(item.label.clone()))
                        .named(format!("detail {}", item.label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.open.remove(&at) {
                                this.open.insert(at);
                            }
                            cx.notify();
                        }));
                    column()
                        .gap(px(10.))
                        .when(at > 0, |part| {
                            let part = part.pt(px(12.)).border_t_1();
                            part.border_color(paint.outline_variant)
                        })
                        .child(head)
                        .children(open.then_some(held))
                });
                let parts: Vec<_> = parts.collect();
                body.child(column().gap(px(12.)).children(parts))
                    .into_any_element()
            }
            "timeline" => {
                let last = items.len() - 1;
                let parts = items.iter().zip(held).enumerate();
                let parts = parts.map(|(at, (item, held))| {
                    let line = (at < last).then(|| {
                        div()
                            .absolute()
                            .starts_at(px(6.))
                            .top(px(8.))
                            .bottom_0()
                            .w(px(2.))
                            .bg(paint.outline_variant)
                    });
                    let dot = div()
                        .absolute()
                        .starts_at(px(-1.))
                        .top(px(2.))
                        .size(px(16.))
                        .rounded_full()
                        .border(px(3.))
                        .border_color(paint.surface)
                        .bg(paint.primary);
                    column()
                        .relative()
                        .gap(px(3.))
                        .ps(px(24.))
                        .when(at < last, |part| part.pb(px(18.)))
                        .children(line)
                        .child(dot)
                        .child(strong(item.label.clone()).text_color(paint.primary))
                        .child(held)
                });
                body.child(column().children(parts)).into_any_element()
            }
            _ => {
                let cells = items.iter().zip(held).map(|(item, held)| {
                    let label = match kind {
                        "metrics" => div()
                            .text_size(px(13.))
                            .font_weight(ows_ui::MEDIUM)
                            .text_color(paint.on_surface_variant)
                            .says(item.label.clone()),
                        _ => strong(item.label.clone()),
                    };
                    column()
                        .flex_1()
                        .min_w(px(if kind == "metrics" { 165. } else { 225. }))
                        .gap(px(6.))
                        .when(kind != "gallery", |cell| {
                            let cell = cell.p(px(14.)).rounded(px(12.));
                            cell.bg(paint.surface_container_low)
                        })
                        .child(label)
                        .child(held)
                });
                let cells: Vec<_> = cells.collect();
                let cells = row()
                    .items_stretch()
                    .flex_wrap()
                    .gap(px(12.))
                    .children(cells);
                body.child(cells).into_any_element()
            }
        }
    }

    /// What an item holds under its label. The text of a number stands out.
    fn held(
        &self,
        at: usize,
        item: &Item,
        stands_out: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let paint = cx.paint();
        let shown = item.image.as_ref().and_then(|name| {
            let path = self.pictures.iter().find(|(known, _)| known == name)?;
            picture(&path.1, window, cx)
        });
        let shown = shown.map(|shown| {
            div()
                .my(px(6.))
                .overflow_hidden()
                .rounded(px(12.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface_container_low)
                .child(shown.w_full().max_h(px(360.)).rounded(px(11.)))
        });
        let progress = item.progress.map(|share| {
            let track = div()
                .id(("share", at))
                .role(Role::ProgressIndicator)
                .aria_label(item.label.clone())
                .aria_numeric_value(f64::from(share))
                .flex_1()
                .h(px(8.))
                .rounded_full()
                .bg(paint.surface_container_highest)
                .child(
                    div()
                        .h_full()
                        .w(relative(share / 100.))
                        .rounded_full()
                        .bg(paint.primary),
                );
            row()
                .gap(px(10.))
                .mt_auto()
                .pt(px(4.))
                .text_size(px(12.))
                .child(track)
                .says(format!("{share}%"))
        });
        column()
            .flex_1()
            .gap(px(6.))
            .min_w_0()
            .children(shown)
            .child(
                div()
                    .when(stands_out, |text| {
                        text.text_size(px(20.))
                            .line_height(px(27.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(paint.primary)
                    })
                    .child(said(&item.text)),
            )
            .children(progress)
    }

    fn form(&self, title: &str, fields: &[Field], cx: &mut Context<Self>) -> AnyElement {
        let values: Vec<_> = self.entries.iter().map(|entry| entry.value(cx)).collect();
        let whole = values.iter().all(|value| !value.is_empty());
        let filled = fields.iter().zip(&values);
        let filled: Vec<_> = filled
            .map(|(field, value)| format!("{}: {value}", field.label))
            .collect();
        let lines = fields.iter().enumerate().map(|(at, field)| {
            let entry = match &self.entries[at] {
                Entry::Choice(choice) => {
                    let none = (String::new(), cx.text("copilot.visual.choose"));
                    let options = field.options.iter();
                    let options = options.map(|option| (option.clone(), option.clone().into()));
                    let view = cx.entity();
                    choice_field(
                        format!("choice {}", field.label),
                        choice,
                        std::iter::once(none).chain(options).collect(),
                        move |choice, _, cx| {
                            view.update(cx, |this, cx| {
                                this.entries[at] = Entry::Choice(choice);
                                cx.notify();
                            });
                        },
                    )
                }
                Entry::Day { day, .. } => div().child(
                    Day::new(day)
                        .placeholder("")
                        .accessibility_label(field.label.clone()),
                ),
                Entry::Line(line) => div().child(input(line, cx).aria_label(field.label.clone())),
            };
            let entry = entry.relative().named(format!("form {}", field.label));
            // Two stand beside each other where there is room, and the last of an odd number takes the whole line.
            column()
                .flex_1()
                .min_w(px(210.))
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(ows_ui::MEDIUM)
                        .says(field.label.clone()),
                )
                .child(entry)
        });
        let lines = lines.collect::<Vec<_>>();
        column()
            .gap(px(14.))
            .child(strong(title))
            .child(row().flex_wrap().gap(px(12.)).children(lines))
            .child(small(cx.text("copilot.visual.local"), cx))
            .child(
                row().child(
                    button("insert")
                        .primary()
                        .label(cx.text("copilot.visual.insert"))
                        .waits(!whole, cx)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(Insert(filled.join("\n")));
                        }))
                        .named("insert"),
                ),
            )
            .into_any_element()
    }
}

impl Render for Shown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visual = self.visual.clone();
        let body = match &visual {
            Visual::Chart {
                kind,
                title,
                labels,
                series,
                unit,
            } => self.chart(kind, title, labels, series, unit, cx),
            Visual::Items { kind, title, items } => self.items(kind, title, items, window, cx),
            Visual::Form { title, fields } => self.form(title, fields, cx),
        };
        framed(cx).child(body)
    }
}

/// The frame around what an answer shows: a line on the ground of the conversation.
pub fn framed(cx: &App) -> gpui::Div {
    let paint = cx.paint();
    column()
        .w_full()
        .min_w_0()
        .p(px(16.))
        .rounded(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .text_color(paint.on_surface)
        .line_height(px(20.))
}

fn strong(text: impl Into<SharedString>) -> gpui::Div {
    div().font_weight(FontWeight::BOLD).says(text.into())
}
/// A word beside the rest.
fn small(text: impl Into<SharedString>, cx: &App) -> gpui::Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .says(text.into())
}
/// The words of an item. Two stars around a part make it bold, and nothing else is read into them.
fn said(text: &str) -> Rich {
    let (whole, bold) = apart(text);
    let heavy = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    Rich::new(whole).with_highlights(bold.into_iter().map(|part| (part, heavy)))
}
/// The words without their stars, and which of them are bold.
fn apart(text: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut whole = String::new();
    let mut bold = vec![];
    let mut rest = text;
    while let Some(at) = rest.find("**") {
        let after = &rest[at + 2..];
        let end = after.find("**").filter(|end| {
            let part = &after[..*end];
            !part.is_empty() && !part.contains(['*', '\n'])
        });
        let Some(end) = end else {
            whole.push_str(&rest[..at + 2]);
            rest = after;
            continue;
        };
        whole.push_str(&rest[..at]);
        bold.push(whole.len()..whole.len() + end);
        whole.push_str(&after[..end]);
        rest = &after[end + 2..];
    }
    whole.push_str(rest);
    (whole, bold)
}

/// The colors of the page for the parts of a chart, in its order.
pub fn tone(at: usize, cx: &App) -> Hsla {
    let paint = cx.paint();
    let tones = [
        paint.primary,
        paint.success,
        paint.warning,
        paint.tertiary,
        paint.error,
        paint.secondary,
        paint.outline,
        paint.on_surface,
    ];
    tones[at % tones.len()]
}

/// All numbers of a chart. Many are looked through sideways.
fn table(labels: &[String], series: &[Series], unit: &str, cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let cell = |text: SharedString| {
        let cell = div().flex_1().min_w(px(64.)).px(px(8.)).py(px(8.));
        cell.says(text)
    };
    let head = std::iter::once(cx.text("copilot.visual.category"))
        .chain(series.iter().map(|row| row.name.clone().into()));
    let head = row()
        .items_start()
        .bg(paint.surface_container_low)
        .font_weight(ows_ui::MEDIUM)
        .children(head.map(cell));
    let lines = labels.iter().enumerate().map(|(at, label)| {
        let values = series.iter().map(|row| amount(row.values[at], unit).into());
        let label = cell(label.clone().into()).font_weight(ows_ui::MEDIUM);
        row()
            .items_stretch()
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(label.bg(paint.surface_container_low))
            .children(values.map(cell))
    });
    div()
        .id("numbers-table")
        .overflow_x_scroll()
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .child(
            column()
                .min_w_full()
                .flex_none()
                .child(head)
                .children(lines),
        )
}

/// Bars that begin at zero, wherever that stands between the lowest and the highest.
fn bars(labels: &[String], values: &[f64], unit: &str, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let (low, high) = range(values.iter().copied());
    let whole = if high > low { high - low } else { 1. };
    let place = |value: f64| ((value - low) / whole) as f32;
    // Where some are under zero, a line says where that is.
    let zero = (low < 0. && high > 0.).then(|| place(0.));
    column()
        .gap(px(12.))
        .text_size(px(13.))
        .children(labels.iter().zip(values).map(|(label, value)| {
            let ink = if *value < 0. {
                paint.error
            } else {
                paint.primary
            };
            column()
                .gap(px(5.))
                .child(
                    row()
                        .items_start()
                        .justify_between()
                        .gap(px(12.))
                        .child(div().min_w_0().says(label.clone()))
                        .child(div().flex_none().child(amount(*value, unit))),
                )
                .child(
                    div()
                        .relative()
                        .h(px(9.))
                        .rounded_full()
                        .bg(paint.surface_container_high)
                        .child(
                            div()
                                .absolute()
                                .h_full()
                                .rounded_full()
                                .starts_at(relative(place(value.min(0.))))
                                .w(relative((value.abs() / whole) as f32))
                                .bg(ink),
                        )
                        .children(zero.map(|zero| {
                            div()
                                .absolute()
                                .top(px(-2.))
                                .starts_at(relative(zero))
                                .w(px(1.))
                                .h(px(13.))
                                .bg(paint.on_surface_variant)
                        })),
                )
        }))
        .into_any_element()
}

/// Things to tick off. What is ticked is for this view alone.
pub struct Checklist {
    items: Vec<(bool, String)>,
}

impl Checklist {
    pub fn new(items: Vec<(bool, String)>) -> Self {
        Self { items }
    }
}

impl Render for Checklist {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let items = self.items.iter().enumerate().map(|(at, (is_done, text))| {
            let press = cx.listener(move |this, ticked: &bool, _, cx| {
                this.items[at].0 = *ticked;
                cx.notify();
            });
            let words = div()
                .flex_1()
                .min_w_0()
                .when(*is_done, |words| words.text_color(paint.on_surface_variant))
                .child(prose(format!("item-{at}"), text.clone(), cx));
            let tick = Checkbox::new(("tick", at))
                .checked(*is_done)
                .accessibility_label(text.clone())
                .on_click(press);
            let tick = div().relative().pt(px(3.)).child(tick);
            row()
                .items_start()
                .gap(px(10.))
                .line_height(px(22.))
                .child(tick.named(format!("tick {text}")))
                .child(words)
        });
        let items: Vec<_> = items.collect();
        let lead = div()
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(paint.on_surface_variant)
            .says(cx.text("copilot.answer.checklist"));
        framed(cx)
            .gap(px(12.))
            .child(lead)
            .child(column().gap(px(4.)).children(items))
    }
}

/// A text the assistant proposes, for the person to change and take along.
pub struct Draft {
    text: Entity<TextareaState>,
}

impl Draft {
    pub fn new(text: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 14)
                .default_value(text)
        });
        Self { text }
    }
}

impl Render for Draft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = cx.text("copilot.answer.draft");
        let text = self.text.clone();
        let copy = Copy::new(
            "draft",
            "copy-draft",
            "copilot.answer.copyDraft",
            move |cx| text.read(cx).value().to_string(),
        );
        framed(cx)
            .gap(px(6.))
            .pb(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(label.clone()),
            )
            .child(
                div()
                    .relative()
                    .child(ows_ui::parts::area(&self.text, cx).aria_label(label))
                    .named("draft"),
            )
            .child(row().justify_to_end().child(copy))
    }
}

#[cfg(test)]
mod tests {
    use super::apart;

    #[test]
    fn two_stars_make_a_part_bold_and_nothing_else_is_read_into_it() {
        let text = |text: &str| apart(text).0;
        assert_eq!(text("Up **12 %** since *May*"), "Up 12 % since *May*");
        assert_eq!(text("2 ** 3 and # one"), "2 ** 3 and # one");
        assert_eq!(text("**a\nb**"), "**a\nb**");
    }
}
