//! What stands in the place of a file until its page has drawn it: the shape of a file of its kind, as the editor lays
//! it out, so that nothing jumps when the file itself comes.

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Div, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, Window, bounce, canvas, div,
    ease_in_out, fill, point, px, size,
};
use ows_ui::{
    Paints, Sides, Words,
    palette::Paint,
    parts::{column, row},
};
use std::time::Duration;

/// How long it takes to give way to the file.
pub(crate) const FADES: Duration = Duration::from_millis(180);
/// How long it breathes in and out once.
const BREATH: Duration = Duration::from_secs(2);

/// A thing that is not there yet.
pub(crate) fn pill(width: f32, height: f32, cx: &App) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .rounded(px((height / 2.).min(4.)))
        .bg(cx.paint().surface_container_highest)
}
/// Things that are not there yet, breathing.
pub(crate) fn breathing(id: &'static str, things: Div) -> AnyElement {
    let breath = Animation::new(BREATH).repeat();
    things
        .with_animation(id, breath.with_easing(bounce(ease_in_out)), |things, at| {
            things.opacity(1. - at * 0.45)
        })
        .into_any_element()
}

/// A file of this kind that is not there yet. While it `fades` the file is seen through it.
pub(crate) fn outline(kind: &str, fades: bool, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let place = div()
        .id("outline")
        .aria_label(cx.text("files.untitled"))
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(paint.surface)
        .child(match kind {
            "sheet" => sheet(cx).into_any_element(),
            "doc" => paper(cx).into_any_element(),
            "slide" => slides(cx).into_any_element(),
            "base" => base(cx).into_any_element(),
            "board" => board(cx).into_any_element(),
            _ => page(cx).into_any_element(),
        });
    if !fades {
        return place.occlude().into_any_element();
    }
    let gives_way = Animation::new(FADES).with_easing(ease_in_out);
    place
        .with_animation("outline-fades", gives_way, |place, at| {
            place.opacity(1. - at)
        })
        .into_any_element()
}

/// Lines of a text, each as wide as a part of its place.
fn text(widths: &[f32], cx: &App) -> Div {
    column().gap(px(14.)).children(
        widths
            .iter()
            .map(|&part| pill(0., 10., cx).w(gpui::relative(part))),
    )
}
const TEXT: [f32; 9] = [0.94, 1., 0.97, 0.62, 0., 0.98, 0.91, 1., 0.44];

/// A page of a text without a sheet of paper, such as a smart document or a site.
fn page(cx: &App) -> impl IntoElement + use<> {
    let content = column()
        .w_full()
        .max_w(px(820.))
        .gap(px(28.))
        .child(pill(320., 24., cx))
        .child(text(&TEXT, cx));
    let place = row().size_full().items_start().justify_center();
    breathing("breathes", place.pt(px(56.)).px(px(40.)).child(content))
}

/// A sheet of paper, as wide as an A4 page on a screen.
fn paper(cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let content = column()
        .gap(px(28.))
        .child(pill(260., 20., cx))
        .child(text(&TEXT, cx));
    row()
        .size_full()
        .items_start()
        .justify_center()
        .pt(px(20.))
        .bg(paint.surface_container)
        .child(
            div()
                .flex_none()
                .w(px(794.))
                .h(px(1123.))
                .p(px(72.))
                .bg(paint.surface)
                .child(breathing("breathes", content)),
        )
}

/// Rows and columns, in the measures the editor begins with.
fn sheet(cx: &App) -> impl IntoElement + use<> {
    const LEFT: f32 = 46.;
    const TOP: f32 = 20.;
    const WIDE: f32 = 88.;
    const HIGH: f32 = 24.;
    let paint = cx.paint();
    let draw = move |place: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App| {
        let line = |at: (f32, f32), of: (Pixels, Pixels), color: Hsla, window: &mut Window| {
            let from = place.origin + point(px(at.0), px(at.1));
            window.paint_quad(fill(Bounds::new(from, size(of.0, of.1)), color));
        };
        let (width, height) = (place.size.width, place.size.height);
        line((0., 0.), (width, px(TOP)), paint.surface_container, window);
        line(
            (0., 0.),
            (px(LEFT), height),
            paint.surface_container,
            window,
        );
        let across = ((f32::from(width) - LEFT) / WIDE).max(0.) as usize;
        for at in 0..=across {
            let x = LEFT + at as f32 * WIDE;
            line((x, 0.), (px(1.), height), paint.divider_soft, window);
        }
        let down = ((f32::from(height) - TOP) / HIGH).max(0.) as usize;
        for at in 0..=down {
            let y = TOP + at as f32 * HIGH;
            line((0., y), (width, px(1.)), paint.divider_soft, window);
        }
    };
    let soft = |bar: Div| bar.border_color(paint.divider_soft);
    column()
        .size_full()
        .child(
            soft(
                row()
                    .flex_none()
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(16.))
                    .border_b_1(),
            )
            .child(pill(44., 10., cx))
            .child(pill(220., 10., cx)),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(canvas(|_, _, _| (), draw).size_full()),
        )
        .child(
            soft(
                row()
                    .flex_none()
                    .h(px(36.))
                    .px(px(16.))
                    .gap(px(12.))
                    .border_t_1(),
            )
            .child(pill(72., 12., cx))
            .child(div().flex_1())
            .child(pill(120., 8., cx)),
        )
}

/// The list of the slides and the one that is open.
fn slides(cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let small = |paint: Paint| {
        div()
            .w_full()
            .h(px(144.))
            .rounded(px(6.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
    };
    let open = column()
        .w_full()
        .h(px(520.))
        .max_h_full()
        .justify_center()
        .items_center()
        .gap(px(28.))
        .bg(paint.surface)
        .border_y_1()
        .border_color(paint.outline_variant)
        .child(breathing(
            "breathes",
            column()
                .items_center()
                .gap(px(28.))
                .child(pill(380., 30., cx))
                .child(pill(240., 14., cx)),
        ));
    div()
        .along()
        .size_full()
        .child(
            column()
                .flex_none()
                .w(px(292.))
                .h_full()
                .p(px(16.))
                .gap(px(14.))
                .border_e_1()
                .border_color(paint.divider_soft)
                .child(pill(0., 30., cx).w_full())
                .children((0..3).map(|_| small(paint))),
        )
        .child(
            row()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(paint.surface_container)
                .child(open),
        )
}

/// The list of the tables, and the records of the first.
fn base(cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let line = |high: f32| {
        row()
            .flex_none()
            .h(px(high))
            .px(px(20.))
            .gap(px(24.))
            .border_b_1()
            .border_color(paint.divider_soft)
    };
    let record = |name: f32| {
        line(34.)
            .child(pill(14., 14., cx))
            .child(div().w(px(200.)).child(pill(name, 10., cx)))
            .child(pill(90., 10., cx))
            .child(pill(130., 10., cx))
    };
    let names = [120., 88., 146., 104., 132., 76., 118.];
    let table = column()
        .flex_1()
        .min_w_0()
        .child(line(34.).child(pill(70., 10., cx)))
        .child(line(44.).children([88., 110., 76., 60., 54.].map(|width| pill(width, 10., cx))))
        .child(breathing("breathes", column().children(names.map(record))));
    div()
        .along()
        .size_full()
        .child(
            column()
                .flex_none()
                .w(px(250.))
                .h_full()
                .p(px(16.))
                .gap(px(18.))
                .border_e_1()
                .border_color(paint.divider_soft)
                .children([210., 96., 128., 82.].map(|width| pill(width, 10., cx))),
        )
        .child(table)
}

/// An empty ground with the two bars of tools that lie on it.
fn board(cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let bar = |bar: Div| {
        bar.absolute()
            .gap(px(16.))
            .p(px(14.))
            .rounded(px(10.))
            .border_1()
            .border_color(paint.outline_variant)
    };
    let tool = |_| pill(18., 18., cx);
    div()
        .size_full()
        .child(
            bar(row())
                .top(px(16.))
                .ends_at(px(20.))
                .children((0..8).map(tool)),
        )
        .child(
            bar(column())
                .top(px(120.))
                .starts_at(px(20.))
                .children((0..10).map(tool)),
        )
}
