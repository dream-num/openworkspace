//! A message that is set as a whole: a title on a tinted ground, a lead, points, and what it leads to. It has the
//! measures of the page's (`modules/chat/client/rich-post.css`).

use crate::{
    resource,
    rich::blocks,
    text::{Block, Inline, Mark},
    wire::Presentation,
};
use gpui::{
    AnyElement, App, ClickEvent, FontWeight, IntoElement, ParentElement, Pixels, SharedString,
    Styled, Window, div, prelude::*, px,
};
use ows_api::chat::message_get::Card;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Parts, Pressed, column, quiet, row, symbol},
};
use std::rc::Rc;

/// What a click on a link of it does.
type Opens = Rc<dyn Fn(&Card, &mut Window, &mut App)>;

/// How wide a message that is set as a whole gets, what it leaves free at both sides, and what a button needs.
const WIDE: f32 = 520.;
const SIDE: f32 = 16.;
const BUTTON: f32 = 184.;

impl Presentation {
    /// Whether it says all that the message says, with every link in its order. Else the text is shown.
    pub fn matches(&self, text: &str, cards: &[Card]) -> bool {
        let points = self.points.iter();
        let points = points.map(|point| format!("- {} \u{b7} {}", point.label, point.detail));
        let mut lines = vec![self.title.clone(), self.lead.clone()];
        lines.extend(points);
        for card in cards {
            let Some(url) = &card.url else { return false };
            lines.push(url.clone());
        }
        lines.join("\n") == text
    }

    /// `room` is how wide it may be.
    pub fn draw(
        &self,
        id: &str,
        cards: &[Card],
        room: Pixels,
        opens: impl Fn(&Card, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let paint = cx.paint();
        let opens: Opens = Rc::new(opens);
        // What the person may not see is a count, and no card of its own.
        let shown: Vec<_> = cards
            .iter()
            .filter(|card| card.state != "restricted")
            .collect();
        let shut = cards.len() - shown.len();
        let pictured = |card: &&&Card| {
            card.state == "ok" && card.url.is_some() && resource::cover_of(card).is_some()
        };
        let pictures: Vec<_> = shown.iter().filter(pictured).copied().collect();
        let of_kind = |kind: &'static str| {
            move |card: &&Card| card.state == "ok" && card.kind.as_deref() == Some(kind)
        };
        // A site with its form is one invitation.
        let invites = shown.len() == 2 && shown.iter().copied().any(|card| of_kind("form")(&card));
        let site = pictures.iter().copied().find(of_kind("site"));
        let front = site
            .filter(|_| invites)
            .or_else(|| (pictures.len() == 1).then(|| pictures[0]));
        let gallery = front.is_none() && pictures.len() > 1;
        let wide = room.min(px(WIDE));
        let inside = wide - px(2. * SIDE + 2.);
        // Things with pictures stand beside each other where all of them fit in one line, else under each other.
        let side_by_side = match shown.len() {
            2 => wide >= px(311.),
            3 => wide >= px(441.),
            _ => false,
        };
        let columns = match (gallery, side_by_side) {
            (true, true) => shown.len(),
            (true, false) => 1,
            (false, _) => resource::columns(shown.len(), inside, BUTTON),
        };

        let cover = front.map(|card| {
            let cover = resource::cover_or_sign(card, 56., window, cx);
            let (opened, opens) = (card.clone(), opens.clone());
            div()
                .id(SharedString::from(format!("{id} cover")))
                .w_full()
                .aspect_ratio(3.)
                .min_h(px(88.))
                .mb(px(12.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .overflow_hidden()
                .aria_label(card.name.clone().unwrap_or_default())
                .pressed(cx.paint().focus_ring)
                .on_click(move |_, window, cx| opens(&opened, window, cx))
                .child(cover)
        });
        let words = |at: &str, words: Vec<Inline>, window: &Window, cx: &App| {
            blocks(
                &format!("{id} {at}"),
                &[Block::Paragraph(words)],
                &[],
                window,
                cx,
            )
            .line_height(px(22.))
        };
        let lead = words("lead", vec![Inline::Text(self.lead.clone())], window, cx);
        let points = self.points.iter().enumerate().map(|(at, point)| {
            let label = Inline::Text(point.label.clone());
            let label = Inline::Marked(Mark::Bold, vec![label]);
            let detail = Inline::Text(format!("  {}", point.detail));
            let sign = div().size(px(5.)).rounded_full().bg(paint.primary);
            let sign = div().w(px(20.)).pt(px(8.5)).ps(px(4.5)).child(sign);
            let sign = sign.flex_none();
            let words = words(&at.to_string(), vec![label, detail], window, cx);
            let words = words.flex_1();
            row().items_start().child(sign).child(words)
        });
        let points = column().mt(px(8.)).gap(px(6.)).children(points);
        let links = shown.iter().map(|card| {
            let id = SharedString::from(format!("{id} {}", card.r#ref.id));
            if card.state != "ok" || card.url.is_none() {
                return resource::shut(card, id, None, cx);
            }
            let (opened, opens) = ((*card).clone(), opens.clone());
            let press = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                opens(&opened, window, cx);
            };
            if gallery {
                asset(card, id, !side_by_side, press, window, cx)
            } else {
                let first = invites && of_kind("form")(card);
                action(card, id, first, press, cx)
            }
        });
        let links: Parts = links.collect();
        let restricted = (shut > 0).then(|| {
            let words = quiet(
                cx.text_with("chat.post.restricted", &[("count", shut.into())]),
                cx,
            );
            row()
                .relative()
                .w_full()
                .gap(px(6.))
                .child(symbol("lock").size(px(16.)))
                .child(words)
                .named("restricted")
        });
        let links = (!links.is_empty() || restricted.is_some()).then(|| {
            // A last line that is not full does not make its things wider.
            let gaps = 8. * (columns - 1) as f32;
            let each = ((f32::from(inside) - gaps) / columns as f32).floor();
            let links = links.into_iter().map(|link| {
                let place = div().along().flex_none().w(px(each)).max_w_full();
                place.child(link)
            });
            let links = row()
                .flex_wrap()
                .items_stretch()
                .gap(px(8.))
                .children(links);
            column()
                .gap(px(8.))
                .mt(px(12.))
                .pt(px(12.))
                .border_t_1()
                .border_color(paint.outline_variant)
                .child(links)
                .children(restricted)
        });
        column()
            .w(wide)
            .max_w_full()
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .overflow_hidden()
            .child(
                div()
                    .px(px(SIDE))
                    .py(px(12.))
                    // What is cut off at the edge of the card is cut off squarely.
                    .rounded_t(px(11.))
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .says(self.title.clone()),
            )
            .child(
                column()
                    .px(px(SIDE))
                    .pt(px(14.))
                    .pb(px(16.))
                    .children(cover)
                    .child(lead)
                    .child(points)
                    .children(links),
            )
            .into_any_element()
    }
}

/// A thing the message leads to, as a button with its name.
fn action(
    card: &Card,
    id: SharedString,
    first: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let name = card.name.clone().unwrap_or_default();
    row()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(name.clone())
        .tab_index(0)
        .relative()
        .w_full()
        .min_h(px(32.))
        .px(px(12.))
        .py(px(4.))
        .gap(px(6.))
        .justify_center()
        .rounded(px(6.))
        .text_size(px(13.))
        .font_weight(ows_ui::MEDIUM)
        .cursor_pointer()
        .map(|button| match first {
            true => button
                .bg(paint.secondary_container)
                .text_color(paint.on_secondary_container)
                .hover(|button| button.opacity(0.85)),
            false => button
                .border_1()
                .border_color(paint.soft_line())
                .hover(|button| button.bg(paint.state_hover)),
        })
        .on_click(press)
        .child(div().min_w_0().text_center().says(name.clone()))
        .child(symbol("open_in_new").size(px(14.)).flex_none())
        .named(format!("link {name}"))
        .into_any_element()
}

/// One of several things with pictures: beside each other as long as they are few, else a line for each.
fn asset(
    card: &Card,
    id: SharedString,
    lines: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let paint = cx.paint();
    let name = card.name.clone().unwrap_or_default();
    let cover = resource::cover_or_sign(card, if lines { 28. } else { 48. }, window, cx);
    let preview = div()
        .flex_none()
        .flex()
        .flex_col()
        .aspect_ratio(16. / 9.)
        .bg(paint.surface_container)
        .border_color(paint.outline_variant)
        .overflow_hidden()
        .child(cover);
    let outside = symbol("open_in_new").size(px(14.)).flex_none();
    let label = row()
        .flex_1()
        .min_w_0()
        .p(px(8.))
        .gap(px(6.))
        .line_height(px(22.))
        .child(div().flex_none().child(resource::icon(card, 18., cx)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(ows_ui::MEDIUM)
                .says(name.clone()),
        )
        .child(outside.text_color(paint.on_surface_variant));
    let frame = div().id(id).relative().w_full().along().overflow_hidden();
    let frame = match lines {
        true => frame
            .child(preview.w(px(80.)).rounded_s(px(7.)).border_e_1())
            .child(label),
        false => frame
            .flex_col()
            .child(preview.w_full().rounded_t(px(7.)).border_b_1())
            .child(label),
    };
    frame
        .rounded(px(8.))
        .border_1()
        .border_color(paint.outline_variant)
        .cursor_pointer()
        .hover(|card| card.border_color(paint.primary).bg(paint.state_hover))
        .on_click(press)
        .named(format!("link {name}"))
        .into_any_element()
}
