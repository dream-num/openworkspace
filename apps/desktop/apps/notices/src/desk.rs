//! The widgets of the Workbench's desk that this app draws: what waits for a decision, and how loud the day was. The
//! page's are `modules/notifications/client/DecisionsWidget.tsx` and `StatisticsWidget.tsx`.

mod asks;
mod decisions;
mod layouts;
mod statistics;

use gpui::{Context, Window, px};
use ows_ui::{desk::Widget, tile};
use std::time::Duration;

/// What the server tells while the page looks at notifications.
const TOLD: &[&str] = &[
    "notifications.attention.updated",
    "notifications.attention.escalated",
    "notifications.attention.digest.created",
];

pub fn offer() {
    ows_ui::desk::offer(&[
        Widget {
            id: "notifications.decisions",
            app: "notifications",
            icon: Some("fact_check"),
            color: 0x1a73e8ff,
            label: "notices.widget.decisions.label",
            about: "notices.widget.decisions.description",
            view: tile!(decisions::Decisions),
        },
        Widget {
            id: "notifications.statistics",
            app: "notifications",
            icon: Some("insert_chart"),
            color: 0xc26401ff,
            label: "notices.widget.statistics.label",
            about: "notices.widget.statistics.description",
            view: tile!(statistics::Statistics),
        },
    ]);
}

/// What is measured in plain pixels, a face or a mark, at the size the widget is drawn in now.
fn drawn(size: f32, window: &Window) -> f32 {
    size * (window.rem_size() / px(16.))
}

/// Calls `then` once a minute: what is written of the time grows old without a word from the workspace.
fn each_minute<V: 'static>(
    then: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> gpui::Task<()> {
    cx.spawn(async move |view, cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_secs(60))
                .await;
            if view.update(cx, |view, cx| then(view, cx)).is_err() {
                return;
            }
        }
    })
}
