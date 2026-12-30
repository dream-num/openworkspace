//! What an answer holds beside words and numbers: formulas, drawings and a page the assistant wrote.

use crate::{
    looks,
    support::{answers, call, go, stamp, start, trash},
};
use ows_ui::{Language, tour::Tour};
use serde_json::json;
use std::time::Duration;

const SOON: Duration = Duration::from_millis(700);

const FORMULAS: &str = r"Every order costs $5 to start and $0.4 for each part. With $n$ parts, the mean cost is $\bar{c} = \frac{5}{n} + 0.4$, and it falls as $n \to \infty$.

$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
$$

$$
\sigma^2 = \frac{1}{N} \sum_{i=1}^{N} \left( x_i - \mu \right)^2, \qquad \int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}
$$

$$
f(x) = \begin{cases} x^2 & \text{if } x \ge 0 \\ -x & \text{otherwise} \end{cases} \qquad A = \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}, \quad \mathbf{x} \in \mathbb{R}^n
$$

$$
\begin{aligned} \nabla \cdot \vec{E} &= \frac{\rho}{\varepsilon_0} \\ \lim_{x \to 0} \frac{\sin x}{x} &= 1 \\ \underbrace{a_1 + \dots + a_n}_{n \text{ parts}} &\le \left\lceil \sqrt[3]{\hat{y}} \right\rceil \end{aligned}
$$

One it does not know stays as it is written: $\unknown{x}$.";

fn formulas(look: &str, language: Language) {
    let Some(mut tour) = start("copilot-formulas", look, language) else {
        return;
    };
    asked(&mut tour, "Show me the formulas", FORMULAS);
    tour.shot("formulas");
}

/// More beside each other than the conversation has room for.
const WIDE: &str = "```mermaid
flowchart LR
  A[Order comes in] -->|new| B{In stock?}
  B -->|yes| C[Pick the parts]
  B -->|no| D[Order the parts]
  D -->|two days| E[Take them in]
  E -->|counted| C
  C -->|complete| F[Assemble and test]
```";
const DRAWINGS: &str = "An order goes through the workshop like this.

```mermaid
flowchart TD
  A[Order comes in] --> B{In stock?}
  B -->|yes| C[Pick the parts]
  B -->|no| D[Order the parts]
  D --> E{Supplier can deliver on time?}
  E -->|yes| C
  E -->|no| F[Tell the customer]
  F --> A
  C --> G[Assemble and test]
```

What it depends on:

```mermaid
mindmap
  root((Line 4))
    Scrap
      Mould temperature
      Hinge \u{94f0}\u{94fe}\u{516c}\u{5dee}
    Orders
      1042 for Monday
      1043 for Friday
    People
      Ada
```

And this one is more than can be drawn:

```mermaid
sequenceDiagram
  Ada->>Grace: Who takes the keys?
```
";
const PAGE: &str = "Here is the page.

```workspace-html
<!doctype html><html><head><title>Shift plan for line 4</title><style>
body{font-family:system-ui;color:#1f2937}h1{font-size:28px;margin:0 0 12px}
.days{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:12px}
.day{border:1px solid #d5dae1;border-radius:12px;padding:16px;background:#f7f9fc}
.day b{color:#1a56db}</style></head><body><main><h1>Shift plan for line 4</h1>
<div class=days><section class=day><b>Monday</b><p>Ada, early. The mould is changed at ten.</p></section>
<section class=day><b>Tuesday</b><p>Grace, early. Order 1042 leaves at noon.</p></section>
<section class=day><b>Wednesday</b><p>Ada, late.</p></section></div>
<details open><summary>Before you begin</summary><label><input type=checkbox> The hinge is fitted</label></details>
<script>document.body.textContent = document.cookie || 'a script ran'</script></main></body></html>
```
";

/// Asks for something in a conversation of its own, and waits until it is there.
fn asked(tour: &mut Tour, words: &str, answer: &str) {
    let mark = stamp();
    go(tour, "copilot?new=1");
    tour.wait("welcome");
    answers(&mark, [json!({ "text": answer })]);
    tour.click("field");
    tour.write(&format!("{words} {mark}"));
    tour.keys("enter");
    tour.wait("copy-answer");
    tour.pass(SOON);
}

fn drawings(look: &str, language: Language) {
    let Some(mut tour) = start("copilot-drawings", look, language) else {
        return;
    };
    asked(&mut tour, "Draw a flowchart and a mind map", DRAWINGS);
    tour.shot("map");
    tour.scroll("diagram", -900.);
    tour.pass(SOON);
    tour.shot("flow");
    asked(&mut tour, "Draw it from left to right", WIDE);
    tour.wait("diagram-size");
    tour.shot("fitted");
    tour.click("diagram-size");
    tour.pass(SOON);
    tour.shot("own-size");
}

fn page(look: &str, language: Language) {
    let Some(mut tour) = start("copilot-page", look, language) else {
        return;
    };
    asked(&mut tour, "Make a page of the shifts", PAGE);
    tour.shot("card");
    tour.click("show-page");
    // What the web view draws is in `tests/pages`.
    tour.wait("page-shown");
    tour.pass(SOON);
    tour.shot("page");
    tour.click("edit-page");
    tour.wait("apply-code");
    tour.pass(SOON);
    tour.shot("code");
    // What has nothing to show is not taken.
    tour.click("page-code");
    tour.keys("cmd-a");
    tour.write("<script>go()</script>");
    tour.click("apply-code");
    tour.wait("page-trouble");
    tour.shot("invalid");
    tour.click("page-code");
    tour.keys("cmd-a");
    tour.write("<title>Shifts</title><h1>Shifts</h1><p>Ada, early.</p>");
    tour.click("apply-code");
    tour.wait("save-site");
    tour.click("save-site");
    tour.wait("open-site");
    tour.pass(SOON);
    tour.shot("saved");
    let made = call("sites.project.list", json!({}));
    let made = made.as_array().cloned();
    let made = made
        .into_iter()
        .flatten()
        .find(|one| one["name"] == "Shifts");
    let id = made.expect("the site is kept")["id"]
        .as_str()
        .map(str::to_owned);
    trash(&id.expect("a site has an id"));
}

looks! {
    written_drawings: drawings;
    written_page: page;
    written_formulas: formulas;
}
