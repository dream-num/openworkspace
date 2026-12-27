//! The bars over every kind of editor: how they stand, what opens from them, what they change in the document and how
//! they show it, and what is left of them in a narrow window.

use super::walk::{api, at, call, language, make, trash, uncovered, upload};
use gpui_component::WindowExt;
use ows_ui::{Route, tour::Stands};
use ows_web::testing::{OnPage, Stage, Stages};
use serde_json::json;
use std::time::Duration;

/// Keeps what the page says of its controls, where the walk can read it.
const LISTENS: &str = "window.openWorkspaceStates ??= {}; \
    window.addEventListener('message', (event) => { \
        const said = event.data?.openWorkspaceEditor; \
        if (said?.kind === 'states') window.openWorkspaceStates = said.states; \
    }); return ''";

/// A name after `>` is only pointed at.
enum Step {
    /// Opens something, takes its picture and closes it.
    Look(&'static str, &'static [&'static str]),
    /// Looks for a word in the menus.
    Finds(&'static str),
    /// Points at a control until it says its name.
    Names(&'static str),
    /// Changes the document, and the page says so of a control, whose state is `s`.
    Does(&'static [&'static str], &'static str, &'static str),
    /// Changes it by a control that has no state. Its picture shows it.
    Press(&'static [&'static str]),
}
use Step::{Does, Finds, Look, Names, Press};

const SHEET: &[Step] = &[
    Look("menu", &["menu insert"]),
    Look("menu-in-menu", &["menu format", ">format.number"]),
    Look("tiles", &["menu format", ">format.wrapping"]),
    Finds("bo"),
    Names("tool.undo"),
    Look("zoom", &["tool.zoom"]),
    Look("fonts", &["tool.font"]),
    Look("numbers", &["tool.number"]),
    Look("fill", &["tool.fill"]),
    Look("borders", &["tool.borders"]),
    Look("merge", &["tool.merge more"]),
    Look("share", &["share"]),
    Does(&["tool.bold"], "tool.bold", "s.on === true"),
    Does(&["tool.size more"], "tool.size", "s.value === 12"),
    // The page does not say the colors of a cell.
    Press(&["tool.fill", "color #ffd966"]),
    Press(&["tool.color", "color #980000"]),
    Does(&["tool.italic"], "tool.italic", "s.on === true"),
    Press(&["tool.currency"]),
    Press(&["tool.align", "tool.align.center"]),
    Look("align", &["tool.align"]),
];
const DOC: &[Step] = &[
    Look("menu-in-menu", &["menu format", ">format.text"]),
    Look(
        "tiles",
        &["menu format", ">format.lists", ">format.lists.ordered"],
    ),
    Look("table", &["menu insert", ">insert.table"]),
    Look("styles", &["tool.style"]),
    Look("fonts", &["tool.font"]),
    Look("colors", &["tool.color"]),
    Look("spacing", &["tool.spacing"]),
    Look("mode", &["editing-mode"]),
    Look("share", &["share"]),
    Does(&["tool.bold"], "tool.bold", "s.on === true"),
    Does(&["tool.size more"], "tool.size", "s.value === 12"),
    Does(
        &["tool.highlight", "color #ffff00"],
        "tool.highlight",
        "/ffff00/i.test(s.value)",
    ),
    Does(
        &["tool.color", "color #980000"],
        "tool.color",
        "/980000/i.test(s.value)",
    ),
    Does(
        &["tool.align", "tool.align.center"],
        "tool.align",
        "/center/i.test(s.icon)",
    ),
    Look("align", &["tool.align"]),
];
const SLIDE: &[Step] = &[
    Look("menu", &["menu insert"]),
    Look("shapes", &["tool.shape more"]),
    Look("present", &["action.present more"]),
    Look("share", &["share"]),
    Press(&["tool.text"]),
    // The page puts a box in without choosing it.
    Does(
        &["menu edit", "edit.select-all"],
        "tool.bold",
        "Object.keys(window.openWorkspaceStates).length && !s.off",
    ),
    Does(&["tool.bold"], "tool.bold", "s.on === true"),
    Does(
        &["tool.color", "color #980000"],
        "tool.color",
        "/980000/i.test(s.value)",
    ),
    Does(&["tool.italic"], "tool.italic", "s.on === true"),
    Press(&["tool.shape"]),
    Press(&["tool.slide"]),
];
const PDF: &[Step] = &[
    Look("menu", &["menu insert"]),
    Look("zoom", &["tool.zoom"]),
    Look("share", &["share"]),
    Does(
        &["tool.mode.highlight"],
        "tool.mode.highlight",
        "s.on === true",
    ),
    Does(&["tool.zoom", "0.75"], "tool.zoom", "s.value === '0.75'"),
    Press(&["tool.page"]),
    Press(&["tool.text"]),
];
const BASE: &[Step] = &[
    Look("menu", &["menu all"]),
    Look("share", &["share"]),
    Press(&["star"]),
];
const BOARD: &[Step] = &[
    Look("menu", &["menu all"]),
    Look("share", &["share"]),
    Press(&["menu all", "own.star"]),
];

/// Makes a copy of an uploaded PDF that can be edited, as a person does in the page that shows it. The copy is a file of
/// its own. The page has no window to open it in and offers a link for another tab, which the walk reads and does not
/// press.
pub(crate) async fn copy(page: &OnPage<'_>) -> String {
    for button in [
        "[data-testid=drive-preview-edit-btn]:not(:disabled)",
        "[data-testid=drive-edit-copy-confirm]:not(:disabled)",
    ] {
        page.click(&format!("document.querySelector('{button}')"))
            .await;
    }
    let link = "document.querySelector('.dv-copy-dialog a[target=_blank]')";
    page.wait(link).await;
    let copy = page
        .run(&format!("return {link}.getAttribute('href')"))
        .await;
    page.click("document.querySelector('.dv-copy-dialog .dialog-actions button')")
        .await;
    copy.trim_start_matches("#/file/").to_owned()
}
/// Opens a file in the client's window and waits for its page.
pub(crate) async fn opens(client: &Stage, id: &str) {
    let place = Route::of(["file", id]);
    client.update(|window, cx| ows_ui::open(place, window, cx));
    uncovered(client).await;
}

async fn press(client: &Stage, names: &[&str]) {
    for name in names {
        undisturbed(client);
        match name.strip_prefix('>') {
            Some(name) => client.hover(name).await,
            None => client.click(name).await,
        }
    }
}
/// Takes away the notes of what others do in the workspace, which come up over the bars.
fn undisturbed(client: &Stage) {
    client.update(|window, cx| window.clear_notifications(cx));
}
async fn shot(client: &Stage, kind: &str, name: &str) {
    undisturbed(client);
    client.pass(Duration::from_millis(300)).await;
    client.shot(&format!("bars-{kind}{name}")).await;
}
/// What stands where the document has the keyboard: a cell with text, or all words of a text.
async fn begin(client: &Stage, page: &OnPage<'_>, kind: &str) {
    match kind {
        "sheet" => page.click_at(140., 88.).await,
        "doc" | "smartdoc" => {
            page.click_into_text(500., 160.).await;
            client.key("cmd-a").await;
        }
        _ => {}
    }
    client.pass(Duration::from_millis(400)).await;
}

pub(crate) async fn bars(stages: &Stages) {
    let kinds = std::env::var("OWS_KINDS");
    let kinds = kinds.unwrap_or("sheet doc smartdoc slide pdf base board".to_owned());
    let look = std::env::var("OWS_LOOK").unwrap_or("clear:light".to_owned());
    let client = at(stages, &look, language()).await;
    // The document has the same room as in the page of a window as wide.
    client.resize(1440., 900.).await;
    let api = api(&client);
    for kind in kinds.split(' ') {
        let (id, _) = match kind {
            "pdf" => upload(&api),
            _ => make(&api, kind),
        };
        match kind {
            "sheet" => {
                let rows = json!([["Item", "Cost", "Share"], ["Crane", 1200, 0.5]]);
                let input = json!({ "id": id, "cell": "A1", "rows": rows });
                call(&api, "office.sheet.write", input);
            }
            "doc" | "smartdoc" => {
                let text = "The crane comes at ten.\nBring the plan.";
                call(&api, "office.doc.write", json!({ "id": id, "text": text }));
            }
            _ => {}
        }
        opens(&client, &id).await;
        let copied = match kind {
            "pdf" => Some(copy(&client.page().await).await),
            _ => None,
        };
        if let Some(copy) = &copied {
            opens(&client, copy).await;
        }
        client.wait("acts").await;
        let page = client.page().await;
        page.wait(
            "!document.querySelector('[data-u-comp=workbench-skeleton-content]') && \
             document.querySelector('.univer-host canvas, .univer-host [contenteditable=true]')",
        )
        .await;
        client.pass(Duration::from_millis(2500)).await;
        page.run(LISTENS).await;
        shot(&client, kind, "").await;
        begin(&client, &page, kind).await;
        let steps = match kind {
            "sheet" => SHEET,
            "doc" | "smartdoc" => DOC,
            "slide" => SLIDE,
            "pdf" => PDF,
            "base" => BASE,
            _ => BOARD,
        };
        for step in steps {
            match step {
                Look(name, names) => {
                    press(&client, names).await;
                    shot(&client, kind, &format!("-{name}")).await;
                    // One level after the other.
                    for _ in *names {
                        client.key("escape").await;
                    }
                }
                Finds(words) => {
                    press(&client, &["menus-find"]).await;
                    client.write(words).await;
                    shot(&client, kind, "-find").await;
                    client.key("escape").await;
                }
                Names(control) => {
                    undisturbed(&client);
                    client.hover(control).await;
                    client.pass(Duration::from_millis(700)).await;
                    shot(&client, kind, "-named").await;
                }
                Does(names, control, says) => {
                    press(&client, names).await;
                    page.wait(&format!(
                        "((s) => {says})(window.openWorkspaceStates['{control}'] ?? {{}})"
                    ))
                    .await;
                }
                Press(names) => {
                    press(&client, names).await;
                    client.pass(Duration::from_millis(700)).await;
                }
            }
        }
        shot(&client, kind, "-changed").await;
        client.resize(900., 900.).await;
        shot(&client, kind, "-narrow").await;
        if Stands::place("tools-more").is_some() {
            press(&client, &["tools-more"]).await;
            shot(&client, kind, "-narrow-more").await;
            client.key("escape").await;
        }
        if Stands::place("menus-hide").is_some() {
            press(&client, &["menus-hide"]).await;
            client.wait_gone("acts").await;
            shot(&client, kind, "-hidden").await;
            press(&client, &["menus-hide"]).await;
            client.wait("acts").await;
        }
        client.resize(1440., 900.).await;
        press(&client, &["leave-place"]).await;
        client.wait_gone("page").await;
        for id in copied.iter().chain([&id]) {
            trash(&api, id);
        }
    }
    client.close();
}
