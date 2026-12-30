//! The files that came with a conversation, each with its picture.

use super::{
    Messages,
    draw::{Inks, scale},
    talk::Line,
};
use crate::{links::follow, resource};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, Hsla, IntoElement, ObjectFit, PathBuilder, Pixels,
    Role, SharedString, StyledImage, Window, canvas, div, fill, point, prelude::*, size,
};
use ows_api::chat::message_get::Card;
use ows_ui::{
    MEDIUM, Named, Sides, Words,
    desk::{Tints, note, says, u},
    parts::column,
    picture::picture,
};

impl Messages {
    /// The files that came with the messages, each with its picture.
    pub fn files(
        &self,
        shared: &[Card],
        wide: f32,
        inks: Inks,
        tints: &Tints,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let cards = if self.frame.sample { 2 } else { shared.len() };
        let across = self.frame.columns < 6;
        // The note above them, and what is above the conversation where the people stand in a row.
        let room = self.frame.room().1 - if across { 56. + 14. } else { 0. } - 18.;
        let high = ((room / cards as f32) - 10.).min(170.);
        let cover = (wide - 20., high - 34.);
        let card = |name: SharedString, cover: AnyElement| {
            column()
                .h(u(high))
                .rounded(u(16.))
                .overflow_hidden()
                .bg(inks.quiet)
                .child(
                    says(name, 1, 13., 18.)
                        .flex_none()
                        .pt(u(9.))
                        .px(u(13.))
                        .pb(u(7.))
                        .font_weight(MEDIUM),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .mx(u(10.))
                        .overflow_hidden()
                        .rounded_t(u(8.))
                        .bg(gpui::white())
                        .child(cover),
                )
        };
        let mut drawn: Vec<AnyElement> = vec![];
        if self.frame.sample {
            for (at, name) in ["chat.desk.sample.file1", "chat.desk.sample.file2"]
                .into_iter()
                .enumerate()
            {
                let paper = paper(at == 0, tints).into_any_element();
                drawn.push(card(cx.text(name), paper).into_any_element());
            }
        }
        for (at, file) in shared.iter().enumerate() {
            let name = SharedString::from(file.name.clone().unwrap_or_default());
            let cover = cover_of(file, cover, tints, window, cx);
            let card = card(name.clone(), cover)
                .id(("chat-desk-shared", at))
                .role(Role::Link)
                .aria_label(name)
                .relative()
                .cursor_pointer()
                .tab_index(0)
                .hover(move |card| card.bg(inks.hover))
                .focus_visible(move |card| card.bg(inks.hover))
                .on_click(follows(file))
                .named(format!("chat-desk-shared-{at}"));
            drawn.push(card.into_any_element());
        }
        column()
            .flex_none()
            .w(u(wide))
            .min_h_0()
            .gap(u(10.))
            .child(note(cx.text("chat.desk.files"), 1, tints))
            .children(drawn)
    }
}

pub fn follows(card: &Card) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let card = card.clone();
    move |_, window, cx| {
        cx.stop_propagation();
        follow(&card, window, cx);
    }
}
/// The last two files of these messages that have a picture, each once.
pub fn shared(lines: &[Line]) -> Vec<Card> {
    let mut shared: Vec<Card> = vec![];
    for card in lines.iter().rev().flat_map(|line| &line.files) {
        let known = shared.iter().any(|known| known.r#ref.id == card.r#ref.id);
        if !known && card.url.is_some() && resource::cover_of(card).is_some() {
            shared.push(card.clone());
        }
    }
    shared.truncate(2);
    shared
}

/// The picture of a file, its top in a place so large. Until it is there, a file is a page of plain lines with its kind
/// on it.
fn cover_of(
    card: &Card,
    (wide, high): (f32, f32),
    tints: &Tints,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let path = resource::cover_of(card);
    let size = path
        .as_deref()
        .and_then(|path| resource::size_of(path, window, cx));
    if let Some(path) = path
        && let Some((across, down)) = size
        && let Some(shown) = picture(&path, window, cx)
    {
        let by = (wide / across).max(high / down);
        let (across, down) = (across * by, down * by);
        let shown = shown.size_full().object_fit(ObjectFit::Fill);
        return div()
            .ms(u((wide - across) / 2.))
            .w(u(across))
            .h(u(down))
            .child(shown.rounded_t(u(8.)))
            .into_any_element();
    }
    let lines = (0..12).map(|at| {
        div()
            .absolute()
            .starts_at(u(14.))
            .ends_at(u(14.))
            .top(u(49. + 12. * at as f32))
            .h(u(3.))
            .bg(tints.line)
    });
    div()
        .relative()
        .size_full()
        .children(lines)
        .child(
            div()
                .absolute()
                .starts_at(u(14.))
                .top(u(12.))
                .child(resource::icon(card, 22. * scale(window), cx)),
        )
        .into_any_element()
}

/// An invented file, for the dialogs. The page draws it on a sheet of 160 by 96, cut off at both sides and below.
fn paper(chart: bool, tints: &Tints) -> impl IntoElement + use<> {
    let (ink, hue) = (tints.on, tints.hue(5));
    canvas(
        |_, _, _| {},
        move |place, (), window, _| draw_paper(place, chart, ink, hue, window),
    )
    .size_full()
}
fn draw_paper(place: Bounds<Pixels>, chart: bool, ink: Hsla, hue: Hsla, window: &mut Window) {
    let unit = (place.size.width / 160.).max(place.size.height / 96.);
    let left = place.left() + (place.size.width - unit * 160.) / 2.;
    let at = |x: f32, y: f32| point(left + unit * x, place.top() + unit * y);
    let mut bar = |y: f32, wide: f32, high: f32, round: f32, ink: Hsla| {
        let bounds = Bounds::new(at(14., y), size(unit * wide, unit * high));
        window.paint_quad(fill(bounds, ink).corner_radii(unit * round));
    };
    if chart {
        bar(14., 132., 44., 6., hue.opacity(0.16));
    }
    let rows: &[f32] = if chart {
        &[72., 84.]
    } else {
        &[18., 32., 44., 56., 72., 84.]
    };
    for (nth, (y, wide)) in rows
        .iter()
        .zip([132., 118., 126., 84., 130., 102.])
        .enumerate()
    {
        if !chart && nth == 0 {
            bar(*y, 62., 5., 2., ink.opacity(0.4));
        } else {
            bar(*y, wide, 3., 1.5, ink.opacity(0.16));
        }
    }
    if chart {
        let style = gpui::StrokeOptions {
            line_width: f32::from(unit * 3.4),
            line_cap: gpui::LineCap::Round,
            line_join: gpui::LineJoin::Round,
            ..Default::default()
        };
        let mut line = PathBuilder::default().with_style(gpui::PathStyle::Stroke(style));
        let points = [
            (22., 49.),
            (46., 38.),
            (64., 42.),
            (86., 28.),
            (108., 32.),
            (138., 20.),
        ];
        for (nth, (x, y)) in points.into_iter().enumerate() {
            match nth {
                0 => line.move_to(at(x, y)),
                _ => line.line_to(at(x, y)),
            }
        }
        if let Ok(line) = line.build() {
            window.paint_path(line, hue);
        }
    }
}
