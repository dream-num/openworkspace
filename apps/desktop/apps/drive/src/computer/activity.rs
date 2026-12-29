//! What happened: the files that came and went, what was out of the ordinary, what is not synced on purpose, and how
//! much came from computers nearby.

use super::{
    on::{line, there},
    trouble::what,
    view::SyncFolder,
};
use gpui::{AnyElement, App, Context, Div, div, prelude::*, px};
use ows_sync::{known::What, report::Weight, run::Shown};
use ows_ui::{
    Named, Paints, When, Words,
    cards::bare,
    parts::{card, column, quiet, tiny_button},
    when::size,
};

impl SyncFolder {
    pub(crate) fn activity(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let happened = self.happened(shown, cx);
        let told = self.troubles(Weight::Told, shown, cx);
        let nothing = happened
            .is_none()
            .then(|| bare("history", cx.text("drive.sync.happened.nothing"), cx));
        column()
            .gap(px(16.))
            .children(nothing)
            .children(happened)
            .children(nearby(shown, cx))
            .children(told)
    }

    /// What was out of the ordinary and which files came and went, in one list by time.
    fn happened(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let mut rows = self.unusual(shown, cx);
        rows.extend(shown.passed.iter().enumerate().map(|(at, one)| {
            let (icon, text) = if one.up {
                ("arrow_upward", "drive.sync.passed.up")
            } else {
                ("arrow_downward", "drive.sync.passed.down")
            };
            let lead = [
                cx.clock().short(one.at_ms),
                cx.text(text).to_string(),
                size(one.size as i64),
            ];
            let here = shown.folder.join(&one.path);
            let show = tiny_button(("passed", at))
                .label(cx.text("drive.sync.show"))
                .on_click(move |_, _, cx| cx.reveal_path(there(&here)))
                .into_any_element();
            let look = (icon, cx.paint().on_surface_variant);
            let lead = lead.join(" \u{b7} ").into();
            (one.at_ms, line(look, &one.path, lead, Some(show), cx))
        }));
        rows.sort_by_key(|(at_ms, _)| std::cmp::Reverse(*at_ms));
        let rows: Vec<_> = rows.into_iter().map(|(_, row)| row).collect();
        let list = (!rows.is_empty()).then(|| self.first_few("happened", rows, cx))?;
        let list = card(cx).w_full().px(px(16.)).py(px(4.)).child(list);
        Some(list.relative().named("happened"))
    }

    fn unusual(&self, shown: &Shown, cx: &App) -> Vec<(i64, AnyElement)> {
        let rows = shown.happened.iter().enumerate().map(|(at, one)| {
            let lead = format!(
                "{} \u{b7} {}",
                cx.clock().short(one.at_ms),
                what(one.what, cx)
            );
            let here = shown.folder.join(&one.name);
            let show = one.what.leaves_a_file().then(|| {
                tiny_button(("happened", at))
                    .label(cx.text("drive.sync.show"))
                    .on_click(move |_, _, cx| cx.reveal_path(there(&here)))
                    .into_any_element()
            });
            let look = (sign(one.what), cx.paint().on_surface_variant);
            (one.at_ms, line(look, &one.name, lead.into(), show, cx))
        });
        rows.collect()
    }
}

/// How much came from computers nearby and went to them, where anything did.
fn nearby(shown: &Shown, cx: &App) -> Option<Div> {
    let (came, gave) = (shown.nearby.came, shown.nearby.gave);
    if came == 0 && gave == 0 {
        return None;
    }
    let given = [
        ("came", size(came as i64).into()),
        ("gave", size(gave as i64).into()),
    ];
    let said = quiet(cx.text_with("drive.sync.nearby.much", &given), cx);
    Some(div().relative().px(px(2.)).child(said).named("nearby much"))
}

/// The sign of something that happened to a file.
fn sign(what: What) -> &'static str {
    match what {
        What::Conflict => "call_split",
        What::CopyOfReadOnly => "content_copy",
        What::Replaced => "history",
        What::TrashedHere | What::TrashedThere => "delete",
        What::RemovedProtected => "lock",
        What::Recovered | What::PutBack => "undo",
        What::PlaceGone => "folder",
    }
}
