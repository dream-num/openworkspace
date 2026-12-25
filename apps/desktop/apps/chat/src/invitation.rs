//! The invitation to a meeting: a picture of a meeting, and the way in.

use crate::kinds::within;
use gpui::{
    AnyElement, App, FontWeight, Hsla, Image, ImageFormat, ImageSource, IntoElement, ParentElement,
    Rgba, SharedString, Styled, img, prelude::*, px, rgb,
};
use gpui_component::tooltip::Tooltip;
use ows_ui::{
    Named, Paints, Words, Workspace,
    look::over,
    open_link,
    parts::{column, row, symbol},
};
use std::sync::{Arc, Mutex};

/// The ground of the picture and the sign under it are of the page's yellow, in every look.
fn yellow() -> Hsla {
    rgb(0xff_c107).into()
}

/// The page's drawing (its `HairlineStage`, `meet-empty`) in the colors of the look. It is made once for each.
fn drawing(cx: &App) -> Arc<Image> {
    static MADE: Mutex<Vec<([Hsla; 3], Arc<Image>)>> = Mutex::new(vec![]);
    let paint = cx.paint();
    let colors = [paint.on_surface, paint.surface, paint.success];
    let mut made = MADE.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, image)) = made.iter().find(|(of, _)| *of == colors) {
        return image.clone();
    }
    let [ink, ground, live] = colors;
    let mut drawing = include_str!("../art/meeting.svg").to_owned();
    for (name, color) in [
        ("ink", ink),
        ("ground", ground),
        ("live", live),
        ("tint", over(live, 0.11, ground)),
    ] {
        let of = |part: f32| (part * 255.).round() as u8;
        let Rgba { r, g, b, .. } = color.into();
        let color = format!("\"#{:02x}{:02x}{:02x}\"", of(r), of(g), of(b));
        drawing = drawing.replace(&format!("\"{name}\""), &color);
    }
    let image = Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into_bytes()));
    made.push((colors, image.clone()));
    image
}

/// The address of a meeting: a picture of one, and the way in.
pub fn draw(id: &str, link: String, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let label = cx.text("chat.meeting.joinVideo");
    let link = within(link);
    let meets = Workspace::of(cx).has("meet") || !link.starts_with("#/");
    column()
        .id(SharedString::from(format!("invitation {id}")))
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .relative()
        .w(px(320.))
        .max_w_full()
        .mt(px(4.))
        .overflow_hidden()
        .rounded(px(20.))
        .border_2()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .map(|card| match meets {
            true => card
                .tab_index(0)
                .cursor_pointer()
                .hover(|card| card.bg(paint.surface_hover))
                .on_click(move |_, window, cx| open_link(&link, window, cx)),
            false => {
                let waits = cx.text("chat.meetingWaits");
                card.tooltip(move |window, cx| Tooltip::new(waits.clone()).build(window, cx))
            }
        })
        .child(
            row()
                .h(px(180.))
                .justify_center()
                .rounded_t(px(18.))
                .bg(over(yellow(), 0.78, paint.warning_container))
                .child(img(ImageSource::Image(drawing(cx))).h(px(154.)).w(px(243.))),
        )
        .child(
            row()
                .min_h(px(44.))
                .px(px(12.))
                .gap(px(8.))
                .font_weight(FontWeight::MEDIUM)
                .child(symbol("videocam-fill").size(px(20.)).text_color(yellow()))
                .child(label),
        )
        .named("join-meeting")
        .into_any_element()
}
