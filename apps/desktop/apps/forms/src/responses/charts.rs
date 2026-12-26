//! The answers to one question together, as the page's summary draws them: a pie with its legend, bars, and a grid with
//! its numbers. Every number stands there as a text too.

use super::{
    look::{badge, mark},
    value::{self, Slice, plain, slice_at, slices},
};
use crate::{model::Share, said::ink_on};
use gpui::{
    App, Bounds, Div, FontWeight, Hsla, InteractiveElement, ParentElement, PathBuilder, Pixels,
    Point, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point,
    prelude::FluentBuilder, px, relative,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Paints, Words,
    cut::cut,
    look::hsla,
    parts::{column, row},
};
use std::{cell::Cell, f32::consts::TAU, rc::Rc};

/// The colors of the page's pie, one after the other. They are told apart on a pale and on a dark ground.
const TONES: [u32; 10] = [
    0x4285_f4ff,
    0xea43_35ff,
    0xfbbc_04ff,
    0x34a8_53ff,
    0xab47_bcff,
    0x00ac_c1ff,
    0xff70_43ff,
    0x9e9d_24ff,
    0x5c6b_c0ff,
    0xf062_92ff,
];
/// The pie with the room around it, and how far it goes from its middle.
const SIZE: f32 = 184.;
const RADIUS: f32 = 82.;

fn tone(at: usize) -> Hsla {
    hsla(TONES[at % TONES.len()])
}
/// `3 (37.5%)`.
fn said(share: &Share) -> SharedString {
    format!("{} ({}%)", plain(share.count), plain(share.percent)).into()
}

/// Paints a slice, with the thin line of the ground around it.
fn paint_slice(slice: Slice, bounds: Bounds<Pixels>, ink: Hsla, ground: Hsla, window: &mut Window) {
    let middle = bounds.center();
    let at = |turn: f32| {
        let (sin, cos) = (turn * TAU).sin_cos();
        point(middle.x + px(RADIUS * sin), middle.y - px(RADIUS * cos))
    };
    let whole = slice.share >= 0.9999;
    let steps = (slice.share * 128.).ceil().max(2.) as usize;
    let mut draw = |mut path: PathBuilder, ink: Hsla| {
        let begin = at(slice.from);
        if whole {
            path.move_to(begin);
        } else {
            path.move_to(middle);
            path.line_to(begin);
        }
        for step in 1..=steps {
            path.line_to(at(slice.from + slice.share * step as f32 / steps as f32));
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    };
    draw(PathBuilder::fill(), ink);
    if !whole {
        draw(PathBuilder::stroke(px(1.5)), ground);
    }
}

/// What is told when the pointer comes to one of the values (`true`), or leaves it. It may leave one after it came to the
/// next.
pub type Over = Rc<dyn Fn(usize, bool, &mut App)>;

/// How the answers to a choice are shared out: a pie, and beside it what each color means. The value the pointer is on
/// stands out in both.
pub fn pie(shares: &[Share], over: Option<usize>, tell: Over, cx: &App) -> Div {
    let paint = cx.paint();
    let all = slices(shares);
    let drawn = all.clone();
    let place: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let kept = place.clone();
    let ground = paint.surface;
    // What is left behind is mixed with the ground, so that the line around it is not seen through it.
    let ink = move |at: usize| match over.is_some_and(|over| over != at) {
        true => ows_ui::look::over(tone(at), 0.55, ground),
        false => tone(at),
    };
    let picture = canvas(
        move |bounds, _, _| kept.set(bounds),
        move |bounds, (), window, _| {
            for slice in &drawn {
                paint_slice(*slice, bounds, ink(slice.at), ground, window);
            }
        },
    )
    .size_full();
    let words = all.iter().filter_map(|slice| {
        let share = &shares[slice.at];
        let whole = all.len() == 1;
        let percent = if whole { 100. } else { share.percent };
        (percent >= 8.).then(|| {
            let turn = (slice.from + slice.share / 2.) * TAU;
            let far = if whole { 0. } else { RADIUS * 0.62 };
            let (x, y) = (SIZE / 2. + far * turn.sin(), SIZE / 2. - far * turn.cos());
            div()
                .absolute()
                .left(px(x - 30.))
                .top(px(y - 8.))
                .w(px(60.))
                .text_center()
                .text_size(px(if whole { 13. } else { 11. }))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink_on(ink(slice.at)))
                .child(format!("{}%", plain(percent)))
        })
    });
    let on = {
        let all = all.clone();
        move |at: Point<Pixels>| {
            let from = at - place.get().center();
            slice_at(&all, from.x / px(RADIUS), from.y / px(RADIUS))
        }
    };
    let (gone, legends) = (tell.clone(), tell.clone());
    let hint =
        over.map(|at| SharedString::from(format!("{}: {}", shares[at].label, said(&shares[at]))));
    let chart = div()
        .id("pie")
        .relative()
        .flex_none()
        .size(px(SIZE))
        .role(Role::Image)
        .aria_label(cx.text("forms.responses.distributionChart"))
        .child(picture)
        .children(words.collect::<Vec<_>>())
        .on_mouse_move(move |event, _, cx| {
            let slice = on(event.position);
            if slice == over {
                return;
            }
            match (slice, over) {
                (Some(slice), _) => tell(slice, true, cx),
                (None, Some(over)) => tell(over, false, cx),
                (None, None) => {}
            }
        })
        .on_hover(move |inside, _, cx| {
            if let Some(over) = over.filter(|_| !inside) {
                gone(over, false, cx);
            }
        })
        .when_some(hint, |chart, hint| {
            chart.tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        })
        .named("pie");
    let legend = shares.iter().enumerate().map(|(at, share)| {
        let tell = legends.clone();
        row()
            .id(("value", at))
            .relative()
            .w_full()
            .gap(px(10.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .text_size(px(13.))
            .line_height(px(18.))
            .when(over == Some(at), |line| line.bg(paint.state_hover))
            .on_hover(move |inside, _, cx| tell(at, *inside, cx))
            .child(div().size(px(12.)).flex_none().rounded_full().bg(tone(at)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(cut(share.label.clone())),
            )
            .child(count(share, cx))
            .named(format!("value {}", share.label))
    });
    row()
        .w_full()
        .flex_wrap()
        .gap(px(24.))
        .py(px(6.))
        .child(chart)
        .child(
            column()
                .flex_1()
                .min_w(px(180.))
                .gap(px(6.))
                .children(legend.collect::<Vec<_>>()),
        )
}
fn count(share: &Share, cx: &App) -> Div {
    div()
        .flex_none()
        .min_w(px(78.))
        .text_right()
        .text_color(cx.paint().on_surface_variant)
        .child(said(share))
}

/// How often each value was given, as a bar in the form's color.
pub fn bars(shares: &[Share], accent: Hsla, small: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let lines = shares.iter().enumerate().map(|(at, share)| {
        let part = (share.percent / 100.).clamp(0., 1.) as f32;
        row()
            .id(("bar", at))
            .relative()
            .w_full()
            .gap(px(10.))
            .text_size(px(13.))
            .line_height(px(18.))
            .child(
                div()
                    .flex_none()
                    .w(px(if small { 110. } else { 160. }))
                    .truncate()
                    .child(cut(share.label.clone())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(16.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(paint.surface_container_highest)
                    .child(
                        div()
                            .h_full()
                            .w(relative(part))
                            .rounded(px(8.))
                            .bg(mark(accent, cx)),
                    ),
            )
            .child(count(share, cx))
            .named(format!("value {}", share.label))
    });
    column()
        .w_full()
        .gap(px(8.))
        .children(lines.collect::<Vec<_>>())
}

/// How often each column of a grid was chosen in each of its rows.
pub fn grid((columns, rows): value::Counted, cx: &App) -> Div {
    let head = std::iter::once(cx.text("forms.responses.gridRowHeader"));
    let head = head.chain(columns.into_iter().map(SharedString::from));
    let rows = rows.into_iter().map(|(label, counts)| {
        let name = div().font_weight(ows_ui::MEDIUM).child(label);
        let counts = counts.into_iter().map(|count| {
            let shown = SharedString::from(plain(count));
            match count > 0. {
                true => badge(None, shown, cx),
                false => div().child(shown),
            }
        });
        std::iter::once(name)
            .chain(counts)
            .map(gpui::IntoElement::into_any_element)
            .collect()
    });
    let placed =
        |at: usize, cell: Div| cell.when(at > 0, |cell| cell.flex().justify_center().text_center());
    super::answer::table(head.collect(), rows.collect(), placed, cx)
}
