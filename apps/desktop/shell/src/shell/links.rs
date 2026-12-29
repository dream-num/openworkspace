//! What the organization adds to the apps: pages of its own, and places of the workspace it leads its people to.

use super::{Shell, guides::Guide};
use gpui::{App, Context, Div, FontWeight, Role, SharedString, div, prelude::*, px};
use ows_ui::{
    Named, Paints, Route, Sides, Workspace,
    apart::alone_at,
    brand::{self, Link},
    open_link,
    parts::{Pressed, card, column, lifted, row, symbol},
};

impl Shell {
    /// Whether a link opens here, and not in the browser.
    fn holds(&self, link: &Link, cx: &App) -> bool {
        let address = Workspace::of(cx).api.address().to_string();
        let Some(route) = Route::parse(&link.href, &address) else {
            return false;
        };
        let route = self.moved(route);
        let first = route.part(0).unwrap_or_default();
        let mut entries = self.entries.iter();
        first == "settings"
            || Guide::of(&route).is_some()
            || entries.any(|entry| entry.routes.contains(&first))
            || alone_at(&route, cx).is_some()
    }

    /// The links, under the organization's name, as cards like those of the apps.
    pub(super) fn links(&self, columns: u16, cx: &mut Context<Self>) -> Option<Div> {
        let links = brand::links(cx);
        let title = brand::name(cx).filter(|_| !links.is_empty())?;
        let links = links.into_iter().enumerate();
        let cards: Vec<_> = links.map(|(at, link)| self.link(at, link, cx)).collect();
        let title = div()
            .text_size(px(15.))
            .font_weight(FontWeight::BOLD)
            .says(title);
        let cards = div().grid().grid_cols(columns).gap(px(12.)).children(cards);
        Some(column().gap(px(10.)).child(title).child(cards))
    }

    fn link(&self, at: usize, link: Link, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let label = SharedString::from(link.label.trim().to_owned());
        let first: String = label.chars().take(1).flat_map(char::to_uppercase).collect();
        let mark = row()
            .justify_center()
            .flex_none()
            .size(px(36.))
            .rounded(px(10.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .text_size(px(16.))
            .font_weight(FontWeight::BOLD)
            .says(first);
        let away = (!self.holds(&link, cx)).then(|| {
            symbol("open_in_new")
                .size(px(16.))
                .text_color(paint.on_surface_variant)
        });
        let name = format!("link {label}");
        card(cx)
            .id(("link", at))
            .flex_row()
            .items_center()
            .role(Role::Link)
            .aria_label(label.clone())
            .relative()
            .min_w_0()
            .h(px(56.))
            .gap(px(12.))
            .px(px(12.))
            .pressed(paint.focus_ring)
            .hover(|card| card.bg(paint.card_hover).shadow(lifted()))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(2)
                    .text_ellipsis()
                    .font_weight(ows_ui::MEDIUM)
                    .says(label),
            )
            .children(away)
            .named(name)
            .on_click(move |_, window, cx| open_link(&link.href, window, cx))
    }
}
