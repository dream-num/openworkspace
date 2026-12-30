//! What a site looks like while the workspace has no picture of it: the picture of the template it was made from, or a
//! page drawn small, as `SiteMiniature` of the page draws it.

use crate::start;
use gpui::{App, Div, ObjectFit, Rgba, Window, div, img, prelude::*, px, rgb};
use ows_ui::{Sides, start::cover};

/// The colors of sites from the first templates there were, and of all others: the banner's and the page's.
fn look(template: Option<&str>) -> (Rgba, Rgba) {
    let (banner, page) = match template.unwrap_or_default() {
        "event" => (0xc5221f, 0xffffff),
        "club" => (0x0b8043, 0xffffff),
        "project" => (0x1a73e8, 0xffffff),
        "team" => (0xe37400, 0xfffbf5),
        "help-center" => (0x7b1fa2, 0xfaf5ff),
        _ => (0x5e35b1, 0xffffff),
    };
    (rgb(banner), rgb(page))
}

/// Drawn as wide as `width` in a frame four to three, with these round corners above and below. A site is a light page
/// in every look, so the colors are its own.
pub fn drawn(
    template: Option<&str>,
    width: f32,
    (above, below): (f32, f32),
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let known = template.filter(|id| start::is_template(id));
    match known.map(|id| cover(start::ABOUT.kind, id, window, cx)) {
        Some(Some(Some(picture))) => {
            let picture = img(picture)
                .size_full()
                .rounded_t(px(above))
                .rounded_b(px(below))
                .object_fit(ObjectFit::Cover);
            div().size_full().child(picture)
        }
        // It is on its way.
        Some(None) => div().size_full(),
        _ => small(template, width, (above, below)),
    }
}

/// The page that is drawn small.
pub fn small(template: Option<&str>, width: f32, (above, below): (f32, f32)) -> Div {
    let at = |size: f32| px(size * width / 160.);
    let (banner, page) = look(template);
    let part = |(left, top): (f32, f32), (wide, high): (f32, f32), color: Rgba| {
        div()
            .absolute()
            .starts_at(at(left))
            .top(at(top))
            .w(at(wide))
            .h(at(high))
            .rounded(at(2.))
            .bg(color)
    };
    let lines = [(60., 120.), (72., 120.), (84., 80.)];
    div()
        .relative()
        .size_full()
        .rounded_t(px(above))
        .rounded_b(px(below))
        .bg(page)
        .child(div().w_full().h(at(46.)).rounded_t(px(above)).bg(banner))
        .child(part((14., 20.), (70., 8.), rgb(0xffffff)).opacity(0.9))
        .children(lines.map(|(top, wide)| part((14., top), (wide, 5.), rgb(0xdadce0))))
        .child(part((14., 98.), (36., 10.), banner))
}
