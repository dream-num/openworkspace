//! An output that somebody looked at, which the workspace hears of once: what is asked for again and again and never
//! read is worth less than what is opened. It says that a report was opened and nothing of what is in it.

use gpui::{App, Context, IntoElement, RenderOnce, SharedString, Task, Window, canvas, prelude::*};
use ows_api::automation::run_get::Run;
use ows_ui::{Answer, Calls, Workspace};
use serde_json::{Value, json};
use std::time::Duration;

const RECORD: &str = "models.learning.capture.record";
/// Shorter than this it was only passed by.
const LONG: Duration = Duration::from_millis(1500);

/// Lies over an output and watches whether it is in sight, in a window that is in front. Only a run for real that
/// went well is worth it: a test is looked at by whoever builds the flow.
pub fn eye(run: &Run, at: usize) -> Option<Eye> {
    (run.mode == "live" && run.state == "done").then(|| Eye {
        run: run.id.clone(),
        at,
    })
}

#[derive(IntoElement)]
pub struct Eye {
    run: String,
    at: usize,
}
/// How long one output has been in sight. It is forgotten with the output, so that nothing is told of one that is gone.
#[derive(Default)]
struct Sight {
    lasts: Option<Task<()>>,
    told: bool,
}

impl RenderOnce for Eye {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = SharedString::from(format!("sight {} {}", self.run, self.at));
        let sight = window.use_keyed_state(key, cx, |_, _| Sight::default());
        let run = self.run;
        canvas(
            move |place, window, cx| {
                let seen =
                    window.is_window_active() && window.content_mask().bounds.intersects(&place);
                sight.update(cx, |sight, cx| sight.look(seen, run, cx));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

impl Sight {
    fn look(&mut self, seen: bool, run: String, cx: &mut Context<Self>) {
        if self.told || seen == self.lasts.is_some() {
            return;
        }
        self.lasts = seen.then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LONG).await;
                this.update(cx, |this, cx| {
                    this.told = true;
                    tell(&run, cx);
                })
                .ok();
            })
        });
    }
}

/// Tells the workspace, where it learns from such signals and the person is one of its members. Nobody waits for it, and
/// nobody hears if it fails.
fn tell(run: &str, cx: &mut Context<Sight>) {
    let me = Workspace::of(cx).me.workspace.as_ref();
    if me.is_none_or(|own| own.role == "guest") {
        return;
    }
    let signal = json!({
        "kind": "ai_outcome",
        "audience": "private",
        "app": "automation",
        "sourceResourceType": "automation.run",
        "sourceResourceId": run,
        "objectTypes": ["report_opened"],
        "outcome": "accepted",
    });
    let own = cx.entity();
    cx.usable(RECORD, move |_, ready, cx| {
        // It is still told where the output has been left since.
        let _own = own;
        if !ready {
            return;
        }
        cx.work(
            move |api| {
                let session: Answer<Value> = api.get("/workspace-api/session");
                if session.is_ok_and(|session| session["modelsConfigured"] != false) {
                    let _ = api.call_value(RECORD, &signal);
                }
            },
            |_, (), _| {},
        );
    });
}
