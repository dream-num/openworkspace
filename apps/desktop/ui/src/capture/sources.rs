//! Choosing the display or window that is recorded, for a system that has no window of its own for that: a picture of
//! each and its name.

use super::Source;
use crate::{
    Named, Paints, Words,
    cut::cut,
    parts::{column, framed, glyph, row},
    sides::Sides,
};
use gpui::{
    AnyElement, App, IntoElement, ObjectFit, ParentElement, RenderImage, Styled, Window, div, img,
    prelude::*, px,
};
use gpui_component::WindowExt;
use std::{rc::Rc, sync::Arc};

const WIDE: f32 = 208.;
const HIGH: f32 = 130.;

/// Shows them in a dialog. `chosen` is told the id of the one that is clicked.
pub fn choose(
    sources: Vec<Source>,
    chosen: impl Fn(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    // Windows and Linux name no screen.
    let screens = sources.iter().filter(|source| !source.window).count();
    let mut number = 0;
    let sources: Vec<_> = sources
        .into_iter()
        .map(|mut source| {
            if !source.window {
                number += 1;
                if source.name.is_empty() {
                    let nth = [("number", i64::from(number).into())];
                    source.name = match screens {
                        1 => cx.text("ui.capture.region.whole"),
                        _ => cx.text_with("ui.capture.display", &nth),
                    }
                    .into();
                }
            }
            let picture = source.picture.take().map(super::Picture::image);
            (source, picture)
        })
        .collect();
    let (sources, chosen) = (Rc::new(sources), Rc::new(chosen));
    window.open_dialog(cx, move |dialog, _, cx| {
        let part = |title: &str, windows: bool| {
            let those = sources
                .iter()
                .filter(|(source, _)| source.window == windows);
            let cards = those.map(|(source, picture)| card(source, picture, &chosen, cx));
            let cards: Vec<_> = cards.collect();
            let title = div().font_weight(crate::MEDIUM).says(cx.text(title));
            (!cards.is_empty()).then(|| {
                let cards = row().flex_wrap().items_start().gap(px(12.)).children(cards);
                column().gap(px(8.)).child(title).child(cards)
            })
        };
        let all = column()
            .id("sources")
            .gap(px(20.))
            .max_h(px(460.))
            .overflow_y_scroll()
            .children(part("ui.capture.displays", false))
            .children(part("ui.capture.windows", true));
        framed(dialog, cx.text("ui.capture.choose"), 3. * WIDE + 72. + 8.).child(all)
    });
}

type Chosen = Rc<dyn Fn(String, &mut Window, &mut App)>;
fn card<F>(
    source: &Source,
    picture: &Option<Arc<RenderImage>>,
    chosen: &Rc<F>,
    cx: &App,
) -> AnyElement
where
    F: Fn(String, &mut Window, &mut App) + 'static,
{
    let chosen: Chosen = chosen.clone();
    let (paint, id) = (cx.paint(), source.id.clone());
    let icon = if source.window {
        "select_window"
    } else {
        "screenshot_monitor"
    };
    let shown = match picture {
        Some(picture) => img(picture.clone())
            .size_full()
            .rounded(px(4.))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => glyph(icon).into_any_element(),
    };
    let place = row()
        .w_full()
        .h(px(HIGH))
        .justify_center()
        .rounded(px(8.))
        .overflow_hidden()
        .bg(paint.surface_container)
        .child(shown);
    column()
        .id(gpui::SharedString::from(format!("source {id}")))
        .relative()
        .w(px(WIDE))
        .p(px(8.))
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .cursor_pointer()
        .tab_index(0)
        .role(gpui::Role::Button)
        .aria_label(source.name.clone())
        .hover(|card| card.bg(paint.state_hover))
        .child(place)
        .child(
            row()
                .gap(px(6.))
                .child(glyph(icon))
                .child(div().min_w_0().truncate().child(cut(source.name.clone()))),
        )
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            chosen(id.clone(), window, cx);
        })
        .named(format!("source {}", source.name))
        .into_any_element()
}
