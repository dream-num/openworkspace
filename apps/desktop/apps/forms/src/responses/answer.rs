//! One answer, drawn: `FormattedAnswer` in the page's `ResponsesTab.tsx`.

use super::{
    look::chip,
    value::{File, Items, Named as Column, Shown, places, plain},
};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use gpui_component::tooltip::Tooltip;
use jiff::civil::{Date, DateTime};
use ows_ui::{
    Language, Named, Paints, Route, When, Words,
    money::{money, number},
    parts::{Pressed, column, row, symbol},
    prose::Prose,
};
use std::collections::HashMap;

/// The names of the people and the departments that answers name by their ids.
#[derive(Default)]
pub struct Names {
    pub people: HashMap<String, SharedString>,
    pub departments: HashMap<String, SharedString>,
}
impl Names {
    /// The name, or the id as long as nobody told whose it is.
    pub fn of(&self, id: &str) -> SharedString {
        let known = self.people.get(id).or_else(|| self.departments.get(id));
        known.cloned().unwrap_or_else(|| id.to_owned().into())
    }
}

/// A number with all that was entered after its point.
pub fn amount(value: f64) -> SharedString {
    number(value, places(value)).into()
}
/// Money with all that was entered. A currency that is none stands behind the number as it is.
pub fn sum(value: f64, currency: &str, cx: &App) -> SharedString {
    let code = currency.trim();
    if code.len() != 3 || !code.chars().all(|letter| letter.is_ascii_alphabetic()) {
        return format!("{} {code}", amount(value)).trim().to_owned().into();
    }
    let usual = money(value, Some(&code.to_uppercase()), cx);
    let after = usual.split_once('.').map_or(0, |(_, after)| after.len());
    if places(value) <= after {
        return usual;
    }
    let sign: String = usual
        .chars()
        .take_while(|one| !one.is_ascii_digit())
        .collect();
    format!("{sign}{}", amount(value.abs())).into()
}
fn day(date: Date, cx: &App) -> String {
    date.strftime(match cx.language() {
        Language::English => "%b %-d, %Y",
        Language::Chinese => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
    })
    .to_string()
}
fn moment(at: DateTime, cx: &App) -> String {
    let join = match cx.language() {
        Language::English => ", ",
        Language::Chinese => " ",
    };
    format!(
        "{}{join}{}",
        day(at.date(), cx),
        cx.clock().time_as(at.time())
    )
}

/// What an answer says in one line, or nothing where it is more than a line.
pub fn line(shown: &Shown, names: &Names, cx: &App) -> Option<SharedString> {
    Some(match shown {
        Shown::Nothing => "\u{2014}".into(),
        Shown::Step(value, last) => format!("{} / {last}", plain(*value)).into(),
        Shown::Money(value, currency) => sum(*value, currency, cx),
        Shown::Number(value) => amount(*value),
        Shown::Date(date) => day(*date, cx).into(),
        Shown::Moment(at) => moment(*at, cx).into(),
        Shown::Time(time) => cx.clock().time_as(*time).into(),
        Shown::Person(id) | Shown::Department(id) => names.of(id),
        Shown::Text(text) => text.clone().into(),
        _ => return None,
    })
}

/// The answer to one question. `id` tells it from the others on the page.
pub fn draw(
    id: impl Into<ElementId>,
    shown: &Shown,
    question: &str,
    names: &Names,
    accent: Hsla,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let chips = |words: &[String]| {
        let all = words.iter().map(|word| chip(word.clone(), accent, cx));
        wrapped().children(all.collect::<Vec<_>>())
    };
    let drawn = match shown {
        Shown::Words(words) => chips(words),
        Shown::Step(..) => {
            wrapped().children(line(shown, names, cx).map(|text| chip(text, accent, cx)))
        }
        Shown::Rating { value, most, icon } => {
            let said = format!("{} / {most}", plain(*value));
            let signs = (1..=*most).map(|step| {
                let filled = f64::from(step) <= *value;
                let ink = if filled {
                    paint.warning
                } else {
                    paint.outline_variant
                };
                symbol(icon.symbol(filled))
                    .size(px(16.))
                    .flex_none()
                    .text_color(ink)
            });
            row()
                .flex_wrap()
                .gap(px(4.))
                .children(signs.collect::<Vec<_>>())
                .child(
                    div()
                        .ml(px(4.))
                        .text_size(px(13.))
                        .text_color(paint.on_surface_variant)
                        .child(said),
                )
        }
        Shown::Money(..) => div()
            .text_size(px(15.))
            .font_weight(FontWeight::BOLD)
            .children(line(shown, names, cx)),
        Shown::Nothing => div()
            .text_color(paint.on_surface_variant)
            .children(line(shown, names, cx)),
        Shown::Files(all) => files(all, accent, cx),
        Shown::Grid(rows) => {
            let head = [
                cx.text("forms.responses.gridRowHeader"),
                question.to_owned().into(),
            ];
            let rows = rows.iter().map(|(label, words)| {
                let name = div().font_weight(ows_ui::MEDIUM).child(label.clone());
                vec![name.into_any_element(), chips(words).into_any_element()]
            });
            table(head.into(), rows.collect(), |_, cell| cell, cx)
        }
        Shown::Items(all) => items(all, names, cx),
        Shown::Text(text) => div()
            .w_full()
            .min_w_0()
            .child(Prose::new("words", text.clone())),
        _ => div().children(line(shown, names, cx)),
    };
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .child(drawn)
        .into_any_element()
}
fn wrapped() -> Div {
    row().flex_wrap().min_w_0().gap(px(6.))
}

/// Files as chips that open them. The smaller the chip, the more of a long name is left out.
pub fn files(all: &[File], accent: Hsla, cx: &App) -> Div {
    let paint = cx.paint();
    let chips = all.iter().enumerate().map(|(at, file)| {
        let icon = |name| {
            let icon = symbol(name).size(px(14.)).flex_none();
            icon.text_color(paint.on_surface_variant)
        };
        let label = SharedString::from(file.name.clone());
        let chip = row()
            .id(("file", at))
            .relative()
            .max_w_full()
            .min_w_0()
            .gap(px(8.))
            .px(px(12.))
            .py(px(7.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .text_size(px(13.))
            .line_height(px(18.))
            .child(icon("attach_file"))
            // A name in the middle of a row has no width of its own as `cut` has it: its letters ask for the room.
            .child(div().min_w_0().truncate().child(label.clone()))
            .children(file.size.filter(|size| *size > 0).map(|size| {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(paint.on_surface_variant)
                    .child(ows_ui::when::size(size))
            }))
            .children(file.at.is_some().then(|| icon("open_in_new")))
            .aria_label(label.clone());
        match file.at.clone() {
            Some(id) => {
                let hint = cx.text("forms.responses.openFile");
                let to = Route::of(["file", &id]);
                chip.role(Role::Link)
                    .pressed(paint.focus_ring)
                    .hover(|chip| chip.border_color(accent).bg(paint.surface_container))
                    .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                    .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx))
                    .named(format!("file {label}"))
            }
            None => chip.named(format!("file {label}")),
        }
    });
    wrapped().relative().children(chips.collect::<Vec<_>>())
}

/// A table in a card: the first column at the left, and the others as `placed` says. One that has more columns than there
/// is room for goes sideways. What it stands in has an id of its own.
pub fn table(
    head: Vec<SharedString>,
    rows: Vec<Vec<AnyElement>>,
    placed: impl Fn(usize, Div) -> Div,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let least = px(80. * head.len() as f32);
    let cell = |at: usize, content: AnyElement| {
        let cell = div().flex_1().min_w_0().px(px(8.)).py(px(10.));
        placed(at, cell).child(content)
    };
    let line = || row().w_full().border_b_1().border_color(paint.divider_soft);
    let titles = head.into_iter().enumerate();
    let titles = titles.map(|(at, title)| cell(at, title.into_any_element()));
    let head = line()
        .bg(paint.surface_container_low)
        .text_color(paint.on_surface_variant)
        .font_weight(ows_ui::MEDIUM)
        .children(titles.collect::<Vec<_>>());
    let rows = rows.into_iter().map(|cells| {
        let cells = cells.into_iter().enumerate();
        line().children(
            cells
                .map(|(at, content)| cell(at, content))
                .collect::<Vec<_>>(),
        )
    });
    let table = column()
        .w_full()
        .min_w(least)
        .text_size(px(13.))
        .line_height(px(18.))
        .child(head)
        .children(rows.collect::<Vec<_>>());
    let place = div().id("table").w_full().min_w_0();
    div().w_full().min_w_0().child(
        place
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(table),
    )
}
fn items(all: &Items, names: &Names, cx: &App) -> Div {
    let total = |value: f64| match &all.currency {
        Some(currency) => sum(value, currency, cx),
        None => amount(value),
    };
    let last = all.columns.len();
    let head = all.columns.iter().map(|column| match column {
        Column::Said(name) => name.clone().into(),
        Column::Text(id) => cx.text(id),
    });
    let head = head.chain([cx.text("forms.lineItems.amount")]).collect();
    let rows = all.rows.iter().map(|(cells, of)| {
        let cells = cells
            .iter()
            .map(|cell| line(cell, names, cx).unwrap_or_default());
        let cells = cells.chain([total(*of)]);
        cells.map(IntoElement::into_any_element).collect()
    });
    let rows = rows.collect();
    let placed = |at: usize, cell: Div| cell.when(at == last, |cell| cell.text_right());
    column()
        .w_full()
        .gap(px(8.))
        .child(table(head, rows, placed, cx))
        .child(
            div()
                .text_right()
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .child(cx.text_with(
                    "forms.lineItems.total",
                    &[("total", total(all.total).into())],
                )),
        )
}
