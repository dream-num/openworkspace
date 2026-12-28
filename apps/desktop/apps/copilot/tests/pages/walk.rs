//! A page the assistant wrote, as the web view shows it: with its look, and without anything that runs.

use ows_ui::{Language, Route};
use ows_web::testing::{Stages, play};
use serde_json::json;
use std::time::Duration;

const PAGE: &str = "Here is the page.

```workspace-html
<!doctype html><html><head><title>Shift plan for line 4</title><style>
h1{font-size:28px;margin:0 0 12px}
.days{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:12px}
.day{border:1px solid #d5dae1;border-radius:12px;padding:16px;background:#f7f9fc}
.day b{color:#1a56db}</style></head><body><main><h1 onclick=\"document.title='run'\">Shift plan for line 4</h1>
<div class=days><section class=day><b>Monday</b><p>Ada, early. The mould is changed at ten.</p></section>
<section class=day><b>Tuesday</b><p>Grace, early. Order 1042 leaves at noon.</p></section>
<section class=day><b>Wednesday</b><p>Ada, late.</p></section></div>
<details open><summary>Before you begin</summary><label><input type=checkbox> The hinge is fitted</label></details>
<script>document.body.textContent = 'a script ran ' + document.cookie</script></main></body></html>
```
";

async fn page(stages: &Stages, look: &'static str, language: Language, model: &str) {
    let entries = vec![ows_copilot::copilot(), ows_copilot::agent()];
    let stage = stages
        .shell("copilot", look, language, (1280., 800.), entries)
        .await;
    let answers = json!({ "model": "gpt-4.1", "responses": [{ "text": PAGE }] });
    ureq::post(format!("{model}/stub/script"))
        .send_json(answers)
        .expect("the stand-in takes its script");
    let words = "Make a page of the shifts";
    let route = Route::of(["copilot"])
        .with("new", "1")
        .with("prompt", words);
    stage.update(|window, cx| ows_ui::open(route, window, cx));
    stage.wait("send").await;
    stage.pass(Duration::from_millis(700)).await;
    stage.click("send").await;
    stage.wait("show-page").await;
    stage.click("show-page").await;
    stage.wait("web-text").await;
    stage.pass(Duration::from_secs(1)).await;
    stage.shot("written-page").await;
    let page = stage.page().await;
    let said = page.run("return document.body.innerText").await;
    assert!(said.contains("Shift plan for line 4"), "{said}");
    assert!(!said.contains("a script ran"), "{said}");
    // Nor is there a cookie, or a place of the workspace, for one that would.
    let held = page.run("return document.scripts.length + document.cookie + location.protocol");
    assert_eq!(held.await, "0about:");
    page.click("document.querySelector('h1')").await;
    page.click("document.querySelector('input')").await;
    stage.pass(Duration::from_millis(300)).await;
    let title = page.run("return document.title").await;
    assert_ne!(title, "run", "a press runs nothing");
    let ticked = page.run("return String(document.querySelector('input').checked)");
    assert_eq!(ticked.await, "true", "a control of its own works");
    stage.close();
}

pub fn main() {
    let Ok(model) = std::env::var("OWS_TOUR_MODEL") else {
        return;
    };
    play(async move |stages| {
        page(stages, "clear:light", Language::Chinese, &model).await;
        page(stages, "slack.emerald:dark", Language::English, &model).await;
        println!("page ... ok");
    });
}
