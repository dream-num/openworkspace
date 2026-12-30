//! Drive's quick guide, which the page has in the help of Drive: how to search, where files are kept and what tells
//! more about the editors. The help centre is one for all apps here, so it stands there whichever was in front.

use gpui::{App, Role, Window, div, prelude::*, px};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_ui::shortcuts::Key;
use ows_ui::{
    Named, Paints, Sides, Words, Workspace, open_link,
    parts::{Pressed, Worded, button, column, framed, row, small_button, symbol},
};

const EDITORS: &str = "https://docs.univer.ai";

/// What opens it, for whoever has Drive.
pub(super) fn opener(cx: &App) -> Option<impl IntoElement + use<>> {
    Workspace::of(cx).has("drive").then(|| {
        let opener = small_button("quick-guide")
            .icon(symbol("menu_book").size(px(16.)))
            .worded(cx.text("shell.help.quick"))
            .on_click(|_, window, cx| show(window, cx));
        div().relative().child(opener).named("help-quick")
    })
}

fn show(window: &mut Window, cx: &mut App) {
    let title = cx.text("shell.help.quick");
    window.open_dialog(cx, move |dialog, _, cx| {
        framed(dialog, title.clone(), 480.).child(lines(cx))
    });
}

fn lines(cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let line = |title: &str| {
        let title = div().font_weight(ows_ui::MEDIUM).says(cx.text(title));
        column().gap(px(4.)).child(title)
    };
    let ink = paint.on_surface_variant;
    let editors = row()
        .id("editors")
        .role(Role::Link)
        .aria_label(EDITORS.trim_start_matches("https://"))
        .relative()
        .gap(px(4.))
        .rounded(px(4.))
        .pressed(paint.focus_ring)
        .text_color(paint.primary)
        .hover(|link| link.underline())
        .child(EDITORS.trim_start_matches("https://"))
        .child(symbol("open_in_new").size(px(14.)))
        .named("quick-editors")
        .on_click(|_, window, cx| open_link(EDITORS, window, cx));
    let close = button("close")
        .primary()
        .label(cx.text("shell.help.quick.close"))
        .on_click(|_, window, cx| window.close_dialog(cx));
    let search = cx.text_with(
        "shell.help.quick.searchLead",
        &[("key", Key::Search.hint().to_string().into())],
    );
    column()
        .gap(px(16.))
        .child(line("shell.help.quick.search").child(div().text_color(ink).says(search)))
        .child(
            line("shell.help.quick.saved").child(
                div()
                    .text_color(ink)
                    .says(cx.text("shell.help.quick.savedLead")),
            ),
        )
        .child(line("shell.help.quick.editors").child(row().child(editors)))
        .child(
            row()
                .justify_to_end()
                .child(div().relative().child(close).named("quick-close")),
        )
}
