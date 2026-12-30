//! Where a Site is drawn from. A Site's pages run in frames of an origin of their own, so that they reach nothing of the
//! workspace (docs/design/sites.md, section 4), and a view that shows one has to allow that origin beside its own.

use gpui::{App, Task};
use ows_ui::{Answer, Workspace, work::aside};
use serde_json::Value;

/// The origins for [`crate::WebPage::framing`]: the one that the workspace serves all its Sites from, drafts and
/// published ones alike. Empty where it serves none.
pub fn origins_of_sites(cx: &App) -> Task<Vec<String>> {
    let api = Workspace::of(cx).api.clone();
    let asked = aside(move || {
        let server: Answer<Value> = api.get("/workspace-api/server");
        let origin = server.ok()?["modules"]["sites"]["origin"]
            .as_str()?
            .to_owned();
        Some(origin)
    });
    cx.background_executor()
        .spawn(async move { asked.await.ok().flatten().into_iter().collect() })
}
