//! How the client looks on this computer: light, dark or as the system, and its colors.

use crate::shell::{Appearance, palettes};
use gpui::{
    App, Context, Div, FontWeight, Render, Role, SharedString, Window, div, prelude::*, px,
    relative, rgba,
};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    look::worn,
    palette::{PALETTES, Palette},
    parts::{Pressed, column, row, symbol},
    pieces,
};

pub struct Look;
impl Look {
    fn look(&mut self, change: impl FnOnce(&mut Appearance), cx: &mut Context<Self>) {
        let store = Workspace::of(cx).store.clone();
        let mut look = Appearance::kept(&store);
        change(&mut look);
        look.keep(&store);
        look.apply(cx);
        cx.notify();
    }

    fn look_part(&self, cx: &mut Context<Self>) -> Div {
        let kept = Appearance::kept(&Workspace::of(cx).store);
        let modes = [
            ("shell.look.auto", None),
            ("shell.look.light", Some(false)),
            ("shell.look.dark", Some(true)),
        ];
        let now = worn(Palette::named(&kept.palette), cx);
        let modes = modes.map(|(label, dark)| {
            let window = match dark {
                Some(dark) => row().child(miniature(now.colors(dark), true, true)),
                // Half of each, as it is the one by day and the other by night.
                None => row()
                    .child(miniature(now.colors(false), true, false))
                    .child(miniature(now.colors(true), false, true)),
            };
            sample(label, cx.text(label), window, kept.dark == dark, cx)
                .named(label)
                .on_click(cx.listener(move |this, _, _, cx| this.look(|look| look.dark = dark, cx)))
        });
        let dark = cx.global::<ows_ui::Look>().dark;
        let palettes = palettes(cx).into_iter().zip(&PALETTES);
        let palettes = palettes.map(|((id, name), palette)| {
            let colors = worn(palette, cx).colors(dark);
            let window = row().child(miniature(colors, true, true));
            sample(id, name, window, kept.palette == id, cx)
                .named(format!("palette {id}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.look(|look| look.palette = id.to_owned(), cx)
                }))
        });
        let palettes: Vec<_> = palettes.collect();
        let part = |title: &str, samples: Div| {
            column()
                .py(px(16.))
                .gap(px(10.))
                .child(div().font_weight(ows_ui::MEDIUM).says(cx.text(title)))
                // Six in a row, and fewer where a panel stands beside: each has room for its name and the check.
                .child(samples.along().flex_wrap().mx(px(-5.)).gap_y(px(8.)))
                .into_any_element()
        };
        let parts = vec![
            part("shell.look.theme", div().children(modes)),
            part("shell.look.palette", div().children(palettes)),
        ];
        pieces::group(Some(cx.text("shell.look.title")), parts, cx)
    }
}

/// One of several looks: a window drawn in it, and its name. The chosen one has a ring around the window, with a space
/// between: the ring's color is also that of a window.
fn sample(
    id: &'static str,
    name: SharedString,
    window: Div,
    chosen: bool,
    cx: &App,
) -> gpui::Stateful<Div> {
    let paint = cx.paint();
    column()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(name.clone())
        .aria_selected(chosen)
        .relative()
        .w(gpui::relative(1. / 6.))
        .min_w(px(96.))
        .gap(px(4.))
        .rounded(px(12.))
        .pressed(paint.focus_ring)
        .child(
            div()
                .p(px(3.))
                .rounded(px(12.))
                .border_2()
                .border_color(if chosen {
                    paint.primary
                } else {
                    gpui::transparent_black()
                })
                .child(
                    div()
                        .relative()
                        .child(window.h(px(84.)).rounded(px(8.)).overflow_hidden())
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(8.))
                                .border_1()
                                .border_color(paint.outline_variant),
                        ),
                ),
        )
        .child(
            row()
                .h(px(20.))
                .px(px(5.))
                .gap(px(6.))
                .text_size(px(13.))
                .when(chosen, |foot| foot.font_weight(FontWeight::BOLD))
                .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name)))
                .when(chosen, |foot| {
                    let mark = symbol("check").size(px(16.)).flex_none();
                    foot.child(mark.text_color(paint.primary))
                }),
        )
}
/// The client's window in small, or the part of it at one end. What lies in a round corner is round itself, since the
/// renderer clips to rectangles alone.
fn miniature(colors: &ows_ui::palette::Colors, begins: bool, ends: bool) -> Div {
    let stroke = |share: f32, height: f32, color: u32| {
        div()
            .w(relative(share))
            .h(px(height))
            .rounded(px(height / 2.))
            .bg(rgba(color))
    };
    let app = |chosen: bool| {
        div()
            .size(px(8.))
            .rounded(px(2.))
            .bg(rgba(if chosen {
                colors.chrome_selected
            } else {
                colors.on_chrome
            }))
            .when(!chosen, |app| app.opacity(0.4))
    };
    let place = |share: f32, chosen: bool| {
        row()
            .h(px(11.))
            .px(px(4.))
            .rounded(px(3.))
            .when(chosen, |place| place.bg(rgba(colors.side_selected)))
            .child(
                stroke(
                    share,
                    3.,
                    if chosen {
                        colors.on_side_selected
                    } else {
                        colors.on_chrome_container
                    },
                )
                .when(!chosen, |line| line.opacity(0.5)),
            )
    };
    let line = |name: f32, text: f32| {
        row()
            .gap(px(6.))
            .child(
                div()
                    .flex_none()
                    .size(px(12.))
                    .rounded(px(3.))
                    .bg(rgba(colors.primary_container)),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(stroke(name, 3., colors.on_surface_variant))
                    .child(stroke(text, 3., colors.outline_variant)),
            )
    };
    let bar = row()
        .flex_none()
        .h(px(14.))
        .justify_center()
        .bg(rgba(colors.chrome))
        .when(begins, |bar| bar.rounded_ts(px(7.)))
        .when(ends, |bar| bar.rounded_te(px(7.)))
        .child(stroke(0.4, 6., colors.on_chrome).opacity(0.25));
    let rail = column()
        .flex_none()
        .w(px(16.))
        .h_full()
        .items_center()
        .gap(px(6.))
        .pt(px(4.))
        .bg(rgba(colors.chrome))
        .when(begins, |rail| rail.rounded_bs(px(7.)))
        .children([app(true), app(false), app(false), app(false)]);
    let side = column()
        .flex_none()
        .w(relative(0.27))
        .h_full()
        .p(px(5.))
        .gap(px(2.))
        .bg(rgba(colors.chrome_container))
        .child(place(0.7, false))
        .child(place(0.8, true))
        .child(place(0.6, false))
        .child(place(0.75, false))
        .child(place(0.5, false));
    let head = row()
        .flex_none()
        .h(px(18.))
        .px(px(8.))
        .justify_between()
        .border_b_1()
        .border_color(rgba(colors.outline_variant))
        .child(stroke(0.35, 4., colors.on_surface))
        .child(stroke(0.2, 8., colors.primary).rounded(px(2.)));
    let page = column()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .bg(rgba(colors.surface))
        .when(ends, |page| page.rounded_be(px(7.)))
        .child(head)
        .child(
            column()
                .p(px(8.))
                .gap(px(8.))
                .child(line(0.4, 0.85))
                .child(line(0.3, 0.7))
                .child(line(0.45, 0.8))
                .child(line(0.35, 0.6)),
        );
    column()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .child(bar)
        .child(
            row()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(rail)
                .child(side)
                .child(page),
        )
}

impl Render for Look {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.look_part(cx)
    }
}
