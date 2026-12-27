//! What is chosen in a document, and what the menus, the toolbar and the keys do to it: a shape, part of a text, a
//! table and its cells, a picture, a chart, a group. The bars stand outside of the page, so each press on them has to
//! leave the choice and the keyboard where they are. What came of it is read from the saved document.

use super::{
    bars::{copy, opens},
    hands::{click, double_click, key},
    walk::{api, at, file, language, make, patient, trash, uncovered, upload},
};
use gpui_component::WindowExt;
use ows_ui::{Route, tour::Stands};
use ows_web::testing::{OnPage, Stage, Stages, choose};
use std::time::{Duration, Instant};

/// Keeps what the page says of the bars, where the walk can read it.
const HEARS: &str = "window.openWorkspaceSaid ??= (() => { const said = {}; \
    window.addEventListener('message', (event) => { \
        const it = event.data?.openWorkspaceEditor; if (it) said[it.kind] = it; }); return said; })(); \
    window.postMessage({ openWorkspaceFrame: { do: 'say' } }, window.location.origin); return ''";
const TEXT_IN_SHAPE: &str =
    "document.querySelector('[data-u-comp=shape-text-editor-content]')?.getClientRects().length";
/// The rectangle in the page's own gallery. The first one there is a line, which holds no text.
const RECTANGLE: &str = "[...document.querySelectorAll('.office-shape-gallery button')].find((one) => \
    ['Rectangle', '\u{77e9}\u{5f62}'].includes(one.getAttribute('aria-label') || one.title))";
const LINK: &str = "document.querySelector('[data-u-comp=form-layout] input')";
const INSERTS: &str = "[...document.querySelectorAll('[role=dialog] button')].find((one) => /^(Insert|\\u63d2\\u5165)$/.test(one.textContent.trim()))";
const WRITES: &str = "document.activeElement?.closest('[data-u-comp=editor]')";

/// A document of the walk's own in a window as wide as the ones people have.
pub(crate) struct Paper<'a> {
    client: &'a Stage,
    pub id: String,
    kind: &'static str,
}

impl<'a> Paper<'a> {
    pub async fn new(client: &'a Stage, kind: &'static str) -> Self {
        let (id, _) = make(&api(client), kind);
        Self::of(client, kind, id).await
    }
    pub async fn of(client: &'a Stage, kind: &'static str, id: String) -> Self {
        let place = Route::of(["file", &id]);
        client.update(|window, cx| ows_ui::open(place, window, cx));
        let paper = Self { client, id, kind };
        paper.comes().await;
        paper
    }
    async fn comes(&self) {
        // The first editor after a new page may take longer than anything else on a busy computer.
        for _ in 0..90 {
            if Stands::place("acts").is_some() {
                break;
            }
            self.client.draws_after(Duration::from_secs(1)).await;
        }
        uncovered(self.client).await;
        patient(self.client, || Stands::place("acts").is_some()).await;
        self.client.wait("acts").await;
        let page = self.page().await;
        page.wait(
            "!document.querySelector('[data-u-comp=workbench-skeleton-content]') && \
             document.querySelector('.univer-host canvas, .univer-host [contenteditable=true]')",
        )
        .await;
        self.pass(2500).await;
        page.run(HEARS).await;
        self.pass(300).await;
    }
    pub async fn page(&self) -> OnPage<'_> {
        self.client.page().await
    }
    async fn pass(&self, time: u64) {
        self.client.pass(Duration::from_millis(time)).await;
    }
    /// A notice of the workspace may lie over the bars.
    fn undisturbed(&self) {
        self.client
            .update(|window, cx| window.clear_notifications(cx));
    }

    /// The middle of the shape that Insert puts there, and a place beside it.
    fn shape(&self) -> (f32, f32) {
        match self.kind {
            "doc" => (438., 157.),
            "smartdoc" => (350., 173.),
            "sheet" => (156., 157.),
            _ => (590., 339.),
        }
    }
    fn beside(&self) -> (f32, f32) {
        match self.kind {
            "doc" | "smartdoc" => (700., 500.),
            "sheet" => (720., 470.),
            _ => (828., 700.),
        }
    }
    pub async fn click(&self, (x, y): (f32, f32)) {
        click(self.client, &self.page().await, x, y).await;
        self.pass(500).await;
    }
    /// One click on the shape.
    async fn take(&self) {
        self.click(self.shape()).await;
        self.is_shape(true).await;
    }
    async fn double(&self, (x, y): (f32, f32)) {
        double_click(self.client, &self.page().await, x, y).await;
        self.pass(500).await;
    }
    pub async fn keys(&self, keys: &[&str]) {
        for name in keys {
            key(self.client, name).await;
        }
        println!("{} pressed {}", self.kind, keys.join(" "));
        self.pass(200).await;
    }
    pub async fn write(&self, text: &str) {
        self.client.write(text).await;
        self.pass(300).await;
    }

    /// Goes through the menus with the mouse: the first is pressed, the last is taken, and those between only pointed at.
    pub async fn menu(&self, names: &[&str]) {
        self.undisturbed();
        self.client.click(&format!("menu {}", names[0])).await;
        for (at, name) in names.iter().enumerate().skip(1) {
            match at + 1 == names.len() {
                true => self.client.click(name).await,
                false => self.client.hover(name).await,
            }
        }
        self.kept(names).await;
    }
    /// Presses a control of the toolbar, and what opens from it. One without room stands behind the three points.
    pub async fn tool(&self, names: &[&str]) {
        self.undisturbed();
        self.client.wait("acts").await;
        if Stands::place(names[0]).is_none() && Stands::place("tools-more").is_some() {
            self.client.click("tools-more").await;
        }
        for name in names {
            self.client.click(name).await;
        }
        self.kept(names).await;
    }
    /// What was pressed outside of the page has given the keyboard back to it.
    async fn kept(&self, names: &[&str]) {
        self.pass(250).await;
        let has_keyboard = self.page().await.has_keyboard();
        assert!(has_keyboard, "{}: {names:?} kept the keyboard", self.kind);
        println!("{} took {}", self.kind, names.join(" > "));
    }
    /// Takes an entry from the search of the menus: the first that is found has this id.
    async fn find(&self, words: &str, entry: &str) {
        self.undisturbed();
        self.client.click("menus-find").await;
        self.client.wait("menus-field").await;
        self.client.write(words).await;
        self.client.wait(entry).await;
        self.client.click(entry).await;
        self.kept(&["menus-find", entry]).await;
    }
    /// Presses an entry of what the page has opened for the client.
    async fn panel(&self, entry: &str) {
        let page = self.page().await;
        let entry = format!(
            "document.querySelector('.editor-outside-panel [data-entry=\"{entry}\"]:not([data-disabled])')"
        );
        page.wait(&entry).await;
        self.pass(300).await;
        self.shot("panel").await;
        page.click(&entry).await;
        page.wait("!document.querySelector('.editor-outside-panel')")
            .await;
        println!("{} took it from the page's panel", self.kind);
    }
    /// Command and K is a link in a document, wherever the client has its search there.
    async fn links(&self) {
        self.keys(&["cmd-k"]).await;
        let page = self.page().await;
        page.wait(LINK).await;
        assert!(
            page.has_keyboard(),
            "{}: the client took Command K",
            self.kind
        );
        // Escape does not close it, in the page either.
        page.click("[...document.querySelectorAll('button')].find((one) => /^(Cancel|\\u53d6\\u6d88)$/.test(one.textContent.trim()))")
            .await;
        page.wait(&format!("!{LINK}")).await;
    }
    async fn size(&self, points: &str) {
        self.undisturbed();
        self.client.click("tool.size").await;
        self.client.key("cmd-a").await;
        self.client.write(points).await;
        self.client.key("enter").await;
        self.kept(&["tool.size", points]).await;
        self.says("tool.size", &format!("s.value === {points}"))
            .await;
    }
    /// Waits until the page says this of a control, whose state is `s`.
    pub async fn says(&self, control: &str, what: &str) {
        let what = format!(
            "((s) => {what})(window.openWorkspaceSaid.states?.states['{control}'] ?? {{}})"
        );
        self.page().await.wait(&what).await;
    }
    async fn is_shape(&self, chosen: bool) {
        match chosen {
            // Beside a shape stands its line, and in a table of Docs that of the table.
            true => drop(self.client.wait("tool.stroke").await),
            false => self.client.wait_gone("tool.stroke").await,
        }
    }
    /// Asks the page what a menu holds, and waits until this is true of one of its entries, `e`.
    async fn offers(&self, menu: &str, entry: &str, what: &str) {
        self.undisturbed();
        self.client.click(&format!("menu {menu}")).await;
        self.client.wait(entry.split(' ').next().unwrap()).await;
        let last = entry.split(' ').next_back().unwrap();
        let answer = self
            .page()
            .await
            .run(&format!(
                "const all = (entries) => entries.flatMap((one) => one ? [one, ...all(one.items ?? [])] : []); \
                 const e = all(window.openWorkspaceSaid.list.entries).find((one) => one.id === '{last}') ?? {{ none: true }}; \
                 return ({what}) ? '' : JSON.stringify(e)"
            ))
            .await;
        assert!(
            answer.is_empty(),
            "{} {entry}: {what} of {answer}",
            self.kind
        );
        self.client.key("escape").await;
        self.client
            .wait_gone(entry.split(' ').next().unwrap())
            .await;
    }

    /// Waits until this is true of the saved document: `d` is all of it, `shape` its first shape, `runs` the parts of
    /// the shape's text, `cells` and `style(cell)` the first sheet's.
    pub async fn saved(&self, what: &str) {
        let body = format!(
            r"const answer = await fetch('/workspace-api/files/{}/content');
            // A document that was never written in has no content yet.
            const text = await answer.text();
            if (!answer.ok || !text) return 'nothing is saved yet';
            const d = JSON.parse(text);
            const kept = (name) => JSON.parse(d.resources?.find((one) => one.name === name)?.data || 'null');
            const slide = d.slides?.[d.slideOrder[0]];
            const drawn = Object.values(slide?.elements ?? {{}}).filter((one) => one.shapeData);
            const sheet = d.sheets?.[d.sheetOrder[0]];
            const shape = kept('DOC_SHAPE_PLUGIN')?.[0] ?? kept('SHEET_SHAPE_PLUGIN')?.[d.sheetOrder?.[0]]?.[0] ?? drawn[0];
            const runs = shape?.shapeData.shapeText?.dataModel?.doc.body.textRuns;
            const cells = sheet?.cellData, style = (cell) => typeof cell?.s === 'string' ? d.styles[cell.s] : cell?.s;
            let is = false; try {{ is = {what}; }} catch (error) {{ is = false; }}
            return is ? '' : JSON.stringify({{ shape: shape?.shapeData, runs, cells, body: d.body, merges: sheet?.mergeData }}).slice(0, 4000);",
            self.id
        );
        let longest = std::env::var("OWS_TOUR_PATIENCE").ok();
        let longest = longest.and_then(|said| said.parse().ok()).unwrap_or(25);
        let until = Instant::now() + Duration::from_secs(longest);
        loop {
            let said = self.page().await.run(&body).await;
            if said.is_empty() {
                return println!("{} has saved {what}", self.kind);
            }
            if Instant::now() > until {
                self.client.shot(&format!("{}-not-saved", self.kind)).await;
                panic!("{}: {what} is not saved: {said}", self.kind);
            }
            self.pass(500).await;
        }
    }
    pub async fn shot(&self, name: &str) {
        self.undisturbed();
        self.client
            .shot(&format!("chosen-{}-{name}", self.kind))
            .await;
    }
    pub async fn leave(self) {
        self.undisturbed();
        self.client.click("leave-place").await;
        self.client.wait_gone("page").await;
        trash(&api(self.client), &self.id);
    }

    /// A rectangle out of the page's own gallery, with nothing chosen afterwards.
    async fn rectangle(&self) {
        let entry = if self.kind == "slide" {
            "insert.shape"
        } else {
            "insert.drawing"
        };
        self.menu(&["insert", entry]).await;
        let page = self.page().await;
        page.click(RECTANGLE).await;
        self.pass(1200).await;
        self.click(self.beside()).await;
        self.is_shape(false).await;
    }
}

pub(crate) async fn begin(stages: &Stages) -> Stage {
    let look = std::env::var("OWS_LOOK").unwrap_or("clear:light".to_owned());
    let client = at(stages, &look, language()).await;
    client.resize(1440., 900.).await;
    client
}
fn kinds(all: &'static str) -> impl Iterator<Item = &'static str> {
    let only = std::env::var("OWS_KINDS").ok();
    all.split(' ').filter(move |kind| {
        only.as_ref()
            .is_none_or(|only| only.split(' ').any(|one| one == *kind))
    })
}

/// A shape: from one click on it by the toolbar, the menus and the keys, and a part of the text in it.
pub(crate) async fn shapes(stages: &Stages) {
    let client = begin(stages).await;
    for kind in kinds("doc smartdoc sheet slide") {
        let paper = Paper::new(&client, kind).await;
        paper.rectangle().await;
        paper.take().await;
        // The toolbar, after one click on the shape. It stays chosen through each of these.
        paper.size("24").await;
        for (tool, color) in [
            ("tool.fill", "#e06666"),
            ("tool.stroke", "#ff9900"),
            ("tool.color", "#073763"),
        ] {
            paper.tool(&[tool, &format!("color {color}")]).await;
            paper
                .says(tool, &format!("s.value?.toLowerCase() === '{color}'"))
                .await;
        }
        paper.tool(&["tool.line-width", "tool.line-width.3"]).await;
        paper.tool(&["tool.line-dash", "tool.line-dash.dash"]).await;
        paper
            .saved("shape.shapeData.stroke.width === 3 && shape.shapeData.stroke.dashType === 4 && shape.shapeData.fill.color === '#e06666'")
            .await;
        let page = paper.page().await;
        assert_eq!(
            page.run(&format!("return {TEXT_IN_SHAPE} ? 'open' : ''"))
                .await,
            "",
            "{kind}: one click opened the text"
        );
        paper.shot("shape").await;

        // Beside it the toolbar is the page's again, without a value of the shape's.
        paper.click(paper.beside()).await;
        paper.is_shape(false).await;
        if kind != "slide" {
            paper.says("tool.size", "s.value === 11").await;
        }
        paper.take().await;
        paper.says("tool.size", "s.value === 24").await;

        // A part of the text in it.
        paper.double(paper.shape()).await;
        page.wait(TEXT_IN_SHAPE).await;
        paper.write("Team 2026").await;
        paper.keys(&["shift-left"; 4]).await;
        let sizes = if kind == "sheet" {
            ["format", "format.size"].to_vec()
        } else {
            ["format", "format.text", "format.text.size"].to_vec()
        };
        paper.tool(&["tool.italic"]).await;
        paper.says("tool.italic", "s.on === true").await;
        paper.tool(&["tool.color", "color #980000"]).await;
        paper.keys(&["cmd-b"]).await;
        paper.says("tool.bold", "s.on === true").await;
        // A slide's text loses what is chosen in it with a new size, in the page as well: Univer 1.7.0.
        let points: &[&str] = if kind == "slide" {
            &["14"]
        } else {
            &["48", "14"]
        };
        for points in points {
            let entry = format!("format.size.{points}");
            let path: Vec<_> = sizes.iter().copied().chain([entry.as_str()]).collect();
            paper.menu(&path).await;
            paper
                .says("tool.size", &format!("s.value === {points}"))
                .await;
        }
        paper.shot("part").await;
        paper.click(paper.beside()).await;
        paper.is_shape(false).await;
        paper
            .saved(
                "runs[0].st === 0 && runs[0].ed === 5 && runs[0].ts.fs === 24 && !runs[0].ts.it && !runs[0].ts.bl && \
                 runs[1].st === 5 && runs[1].ed === 9 && runs[1].ts.fs === 14 && runs[1].ts.it === 1 && runs[1].ts.bl === 1 && \
                 /980000/i.test(runs[1].ts.cl.rgb)",
            )
            .await;

        // The menus and the keys, on the whole of it.
        paper.take().await;
        paper
            .menu(&["format", "format.shape.font", "format.shape.font.1"])
            .await;
        paper.says("tool.font", "s.value === 'Georgia'").await;
        for (keys, tool) in [
            ("cmd-u", "tool.underline"),
            ("cmd-shift-x", "tool.strikethrough"),
        ] {
            paper.keys(&[keys]).await;
            paper.says(tool, "s.on === true").await;
        }
        paper.keys(&["cmd-z"]).await;
        paper.says("tool.strikethrough", "!s.on").await;
        paper
            .menu(&["format", "format.text", "format.text.strikethrough"])
            .await;
        paper.says("tool.strikethrough", "s.on === true").await;
        // The same from the search of the menus, which has the keyboard meanwhile.
        if language() == ows_ui::Language::English {
            for on in ["!s.on", "s.on === true"] {
                paper
                    .find("strikethrough", "format.text.strikethrough")
                    .await;
                paper.says("tool.strikethrough", on).await;
            }
        }
        paper.keys(&["cmd-shift-l"]).await;
        paper
            .saved("shape.shapeData.shapeText.dataModel.ha === 1")
            .await;
        paper.keys(&["cmd-shift-e"]).await;
        paper
            .saved("shape.shapeData.shapeText.dataModel.ha === 2")
            .await;
        paper.keys(&["cmd-shift-r"]).await;
        paper
            .saved("shape.shapeData.shapeText.dataModel.ha === 3 && runs.every((one) => one.ts.ff === 'Georgia' && one.ts.ul.s === 1 && one.ts.st.s === 1)")
            .await;

        // The bar that the SDK can hang over a shape is off until someone turns it on.
        let hangs = "document.querySelector('[data-u-comp=shape-floating-toolbar]')?.getClientRects().length";
        assert_eq!(
            page.run(&format!("return {hangs} ? 'there' : ''")).await,
            ""
        );
        let switch = "document.querySelector('[data-entry=\"shape-editor-ui.operation.toggle-floating-toolbar\"]')";
        for shown in [true, false] {
            paper.menu(&["format", "format.shape"]).await;
            page.click(switch).await;
            page.wait(&if shown {
                hangs.to_owned()
            } else {
                format!("!{hangs}")
            })
            .await;
        }
        // Nothing of it fell on what stands behind.
        match kind {
            "sheet" => paper.saved("!cells?.[0]?.[0]?.s").await,
            "slide" => {}
            _ => paper.saved("!d.body.textRuns?.length").await,
        }
        paper.leave().await;
    }
    client.close();
}

/// Texts beside each other that each have their own, in the body, over it and under it, and a table with its cells.
pub(crate) async fn texts(stages: &Stages) {
    let client = begin(stages).await;
    for kind in kinds("doc smartdoc") {
        let paper = Paper::new(&client, kind).await;
        let text = if kind == "doc" {
            (430., 117.)
        } else {
            (350., 118.)
        };
        paper.click(text).await;
        paper.write("Selected words").await;
        paper.keys(&["cmd-a", "cmd-shift-.", "cmd-shift-."]).await;
        paper.says("tool.size", "s.value === 13").await;
        paper.keys(&["cmd-shift-,"]).await;
        paper.says("tool.size", "s.value === 12").await;
        paper.keys(&["cmd-i"]).await;
        paper.says("tool.italic", "s.on === true").await;
        paper.keys(&["cmd-\\"]).await;
        paper.says("tool.italic", "!s.on").await;
        // A comma with Command is the subscript here, and not the client's settings.
        paper.keys(&["cmd-,"]).await;
        paper
            .saved("d.body.textRuns.some((one) => one.ts.va === 2)")
            .await;
        paper.keys(&["cmd-,", "cmd-."]).await;
        paper
            .saved("d.body.textRuns.some((one) => one.ts.va === 3)")
            .await;
        paper.keys(&["cmd-."]).await;
        assert!(Stands::place("acts").is_some(), "the client went elsewhere");
        if kind == "doc" {
            paper.links().await;
            paper.click(text).await;
            paper.keys(&["cmd-a"]).await;
        }
        // The same with the keys that the client has for its own ways.
        paper.keys(&["cmd-]"]).await;
        paper
            .saved("d.body.paragraphs[0].paragraphStyle?.indentStart?.v > 0")
            .await;
        paper.keys(&["cmd-["]).await;
        paper
            .saved("!d.body.paragraphs[0].paragraphStyle?.indentStart?.v")
            .await;
        paper.keys(&["cmd-b"]).await;
        paper.size("15").await;
        if kind == "doc" {
            for (part, points, keys) in [("header", "18", "cmd-i"), ("footer", "24", "cmd-u")] {
                let entry = format!("insert.page-elements.{part}");
                paper
                    .menu(&["insert", "insert.page-elements", &entry])
                    .await;
                paper.pass(600).await;
                paper.write(part).await;
                paper.keys(&["shift-left"; 6]).await;
                paper.keys(&[keys]).await;
                paper.size(points).await;
                paper.shot(part).await;
                paper.keys(&["escape"]).await;
            }
            paper
                .saved(
                    "d.body.textRuns[0].ts.fs === 15 && d.body.textRuns[0].ts.bl === 1 && \
                     Object.values(d.headers)[0].body.textRuns[0].ts.fs === 18 && Object.values(d.headers)[0].body.textRuns[0].ts.it === 1 && \
                     Object.values(d.footers)[0].body.textRuns[0].ts.fs === 24 && Object.values(d.footers)[0].body.textRuns[0].ts.ul.s === 1",
                )
                .await;
        } else {
            paper
                .saved("d.body.textRuns[0].ts.fs === 15 && d.body.textRuns[0].ts.bl === 1")
                .await;
        }

        // Someone who writes in a dialog, in the search of the menus or in a comment changes nothing of the document.
        paper.click(text).await;
        paper.keys(&["cmd-a", "cmd-shift-h"]).await;
        let page = paper.page().await;
        page.wait("document.querySelector('[role=dialog] input')")
            .await;
        page.click("document.querySelector('[role=dialog] input')")
            .await;
        paper.write("words").await;
        paper.keys(&["cmd-shift-.", "cmd-b", "cmd-i"]).await;
        assert_eq!(
            page.run("return document.querySelector('[role=dialog] input').value")
                .await,
            "words"
        );
        paper.keys(&["escape"]).await;
        page.wait("!document.querySelector('[role=dialog]')").await;
        client.click("menus-find").await;
        client.wait("menus-field").await;
        paper.write("bold").await;
        paper.keys(&["cmd-b", "cmd-i", "cmd-shift-."]).await;
        client.key("escape").await;
        client.wait("menus-find").await;
        paper
            .saved("d.body.textRuns[0].ts.fs === 15 && d.body.textRuns[0].ts.bl === 1 && !d.body.textRuns[0].ts.it")
            .await;

        // What the search finds may open instead of running: a menu of its own, by a press and by the keys.
        let words = if language() == ows_ui::Language::Chinese {
            "\u{95f4}\u{8ddd}"
        } else {
            "paragraph spacing"
        };
        paper.find(words, "format.spacing").await;
        paper.panel("format.spacing.double").await;
        paper
            .saved("d.body.paragraphs[0].paragraphStyle.lineSpacing === 2")
            .await;
        client.click("menus-find").await;
        client.wait("menus-field").await;
        paper.write(words).await;
        client.wait("format.spacing").await;
        client.key("enter").await;
        page.wait("document.querySelector('.editor-outside-panel')")
            .await;
        paper.pass(700).await;
        paper.shot("found").await;
        paper.keys(&["down", "down", "enter"]).await;
        paper
            .saved("d.body.paragraphs[0].paragraphStyle.lineSpacing !== 2")
            .await;

        // The search in the document and a comment have the keys for themselves as well.
        const FIND: &str = "document.querySelector('[data-u-comp=find-replace-dialog] input')";
        const REMARK: &str = "document.activeElement?.closest('[id*=COMMENT_EDITOR]')";
        paper.keys(&["cmd-f"]).await;
        page.wait(FIND).await;
        paper.write("Selected").await;
        paper.keys(&["cmd-b", "cmd-i"]).await;
        assert_eq!(page.run(&format!("return {FIND}.value")).await, "Selected");
        paper.keys(&["escape"]).await;
        page.wait(&format!("!{FIND}")).await;
        paper.click(text).await;
        paper.keys(&["cmd-a", "cmd-alt-m"]).await;
        page.wait(REMARK).await;
        paper.write("Remark").await;
        paper.keys(&["cmd-a", "cmd-b", "cmd-shift-."]).await;
        paper.shot("comment").await;
        page.click("[...document.querySelectorAll('button')].find((one) => /^(Cancel|\\u53d6\\u6d88)$/.test(one.textContent.trim()))")
            .await;
        paper
            .saved("d.body.dataStream.startsWith('Selected words') && d.body.textRuns.every((one) => one.ts.fs === 15 && one.ts.bl === 1 && !one.ts.it)")
            .await;
        paper.leave().await;
    }

    // The way to a table of contents of one's own asks for its levels before there is one.
    for kind in kinds("doc") {
        let paper = Paper::new(&client, kind).await;
        paper.click((430., 117.)).await;
        paper.write("Agenda").await;
        paper.keys(&["cmd-alt-1", "enter"]).await;
        paper
            .menu(&[
                "insert",
                "insert.page-elements",
                "insert.page-elements.toc",
                "insert.page-elements.toc.custom",
            ])
            .await;
        let page = paper.page().await;
        page.wait("/Show levels[^]*Show page numbers|\u{663e}\u{793a}[^]*\u{9875}\u{7801}/.test(document.querySelector('[role=dialog]')?.textContent)")
            .await;
        paper.shot("contents").await;
        paper.keys(&["escape"]).await;
        paper
            .saved("d.body.dataStream.startsWith('Agenda') && d.body.paragraphs[0].paragraphStyle.namedStyleType > 0")
            .await;
        paper.leave().await;
    }
    client.close();
}

/// A table: its colors and lines, its rows, and the text of one cell.
pub(crate) async fn tables(stages: &Stages) {
    let client = begin(stages).await;
    for kind in kinds("doc smartdoc slide") {
        let paper = Paper::new(&client, kind).await;
        if kind != "slide" {
            let text = if kind == "doc" {
                (430., 117.)
            } else {
                (350., 118.)
            };
            paper.click(text).await;
        }
        paper.menu(&["insert", "insert.table", "cell 3 3"]).await;
        paper.pass(1200).await;
        if kind == "slide" {
            paper.click((526., 209.)).await;
            paper.is_shape(true).await;
            paper.keys(&["cmd-i"]).await;
            paper.says("tool.italic", "s.on === true").await;
        }
        paper.tool(&["tool.fill", "color #e06666"]).await;
        paper.tool(&["tool.stroke", "color #0000ff"]).await;
        paper.tool(&["tool.line-width", "tool.line-width.3"]).await;
        paper.tool(&["tool.line-dash", "tool.line-dash.dash"]).await;
        paper.shot("table").await;
        if kind == "slide" {
            let table = "Object.values(kept('SLIDE_TABLE_PLUGIN').tables)[0]";
            paper
                .saved(&format!(
                    "{table}.rows.flatMap((row) => row.cells).every((cell) => cell.style.fill.color === '#e06666' && \
                     cell.style.borders.top.color === '#0000ff' && cell.style.borders.top.width === 3 && \
                     cell.style.borders.top.dash === 'dash' && cell.textData.documentStyle.textStyle.it === 1)"
                ))
                .await;
            // A double click goes into the cell. Its text and its alignment are its own.
            paper.double((526., 209.)).await;
            paper.page().await.wait(WRITES).await;
            paper.write("Team").await;
            paper.keys(&["shift-left", "shift-left", "cmd-u"]).await;
            paper.tool(&["tool.bold"]).await;
            paper
                .menu(&["format", "format.align", "format.align.bottom"])
                .await;
            paper.shot("cell").await;
            paper.click((1000., 700.)).await;
            paper
                .saved(&format!(
                    "(() => {{ const cells = {table}.rows.flatMap((row) => row.cells); \
                     const its = cells.filter((cell) => cell.textData?.body?.dataStream.trim() === 'Team'); \
                     return its.length === 1 && its[0].style.verticalAlign === 'bottom' && \
                     its[0].textData.body.textRuns.some((one) => one.st === 2 && one.ed === 4 && one.ts.ul?.s === 1 && one.ts.bl === 1) && \
                     cells.filter((cell) => cell.style.verticalAlign === 'bottom').length === 1; }})()"
                ))
                .await;
        } else {
            paper
                .menu(&["format", "format.table", "format.table.row-below"])
                .await;
            paper
                .saved(
                    "(() => { const { tableRows } = Object.values(d.tableSource)[0]; const [first, next] = tableRows[0].tableCells; \
                     return tableRows.length === 4 && first.backgroundColor.rgb === '#e06666' && first.borderTop.color.rgb === '#0000ff' && \
                     first.borderTop.width.v === 3 && first.borderTop.dashStyle === 3 && !next.backgroundColor; })()",
                )
                .await;
        }
        paper.leave().await;
    }
    client.close();
}

/// Cells: text in one, several made one and apart again, sums, and what a drawing over them keeps from them.
pub(crate) async fn grid(stages: &Stages) {
    let client = begin(stages).await;
    let paper = Paper::new(&client, "sheet").await;
    // The middle of a cell, by its column and row.
    let cell = |column: f32, row: f32| (90. + 88. * column, 63. + 24. * row);
    paper.click(cell(0., 0.)).await;
    paper.write("Team").await;
    paper.keys(&["shift-left", "shift-left", "cmd-i"]).await;
    paper.tool(&["tool.bold"]).await;
    paper.size("21").await;
    paper.shot("part").await;
    paper.says("tool.align", "s.off").await;
    paper.click(cell(1., 5.)).await;
    paper
        .saved(
            "cells[0][0].p.body.dataStream.trim() === 'Team' && cells[0][0].p.body.textRuns.some((one) => \
             one.st === 2 && one.ed === 4 && one.ts.bl === 1 && one.ts.it === 1 && one.ts.fs === 21)",
        )
        .await;

    paper.links().await;

    // One cell cannot be merged, two can, and the same press parts them.
    paper.click(cell(0., 2.)).await;
    paper.says("tool.merge", "s.off").await;
    paper.keys(&["shift-right"]).await;
    paper.says("tool.merge", "!s.off && !s.on").await;
    paper.tool(&["tool.merge"]).await;
    paper.says("tool.merge", "s.on === true").await;
    paper.saved("sheet.mergeData.length === 1").await;
    paper.tool(&["tool.merge"]).await;
    paper.says("tool.merge", "!s.on").await;
    paper.saved("!sheet.mergeData?.length").await;

    // A function takes the chosen cells and writes under them, and none falls on a result.
    paper.click(cell(3., 0.)).await;
    paper.write("100").await;
    paper.keys(&["enter"]).await;
    paper.write("200").await;
    paper.keys(&["enter"]).await;
    paper.click(cell(3., 0.)).await;
    paper.keys(&["shift-down"]).await;
    paper
        .menu(&["insert", "insert.function", "insert.function.SUM"])
        .await;
    paper
        .saved("cells[2][3].f === '=SUM(D1:D2)' && cells[2][3].v === 300 && cells[0][3].v === 100")
        .await;
    paper.click(cell(3., 0.)).await;
    paper.keys(&["shift-down"]).await;
    paper
        .offers("insert", "insert.function insert.function.AVERAGE", "e.off")
        .await;

    // The keys of a range, after a drawing was chosen, fall on the range and not before.
    paper.click(cell(0., 0.)).await;
    paper.menu(&["insert", "insert.drawing"]).await;
    let page = paper.page().await;
    page.click(RECTANGLE).await;
    paper.pass(1200).await;
    paper.click(cell(8., 0.)).await;
    paper.is_shape(false).await;
    let before = page
        .run("return JSON.stringify(window.openWorkspaceSaid.states.states['tool.stroke'] ?? null)")
        .await;
    assert_eq!(before, "null", "the shape's line is still said");
    shape_over_cells(&paper, &page).await;
    paper.click(cell(8., 0.)).await;
    paper.is_shape(false).await;
    paper.keys(&["shift-right"]).await;
    paper
        .keys(&["cmd-b", "cmd-i", "cmd-u", "cmd-shift-x", "cmd-shift-e"])
        .await;
    paper
        .saved(
            "[8, 9].every((column) => { const s = style(cells[0][column]); \
             return s.bl === 1 && s.it === 1 && s.ul.s === 1 && s.st.s === 1 && s.ht === 2; })",
        )
        .await;
    paper.leave().await;

    // A chart: nothing of the toolbar's reaches the cells behind it, and the cells have it back afterwards.
    let paper = Paper::new(&client, "sheet").await;
    paper.menu(&["insert", "insert.chart"]).await;
    let page = paper.page().await;
    page.click(INSERTS).await;
    paper.pass(2500).await;
    page.click("document.querySelector('[data-u-comp=sidebar] header button')")
        .await;
    paper.pass(700).await;
    paper.shot("chart").await;
    paper.click((603., 254.)).await;
    paper.says("tool.bold", "s.off").await;
    paper
        .says("tool.size", "s.off || s.value === undefined")
        .await;
    paper
        .keys(&["cmd-b", "cmd-i", "cmd-u", "cmd-shift-x", "cmd-shift-e"])
        .await;
    paper.offers("format", "format.text", "e.off").await;
    paper.click(cell(0., 0.)).await;
    paper.says("tool.bold", "!s.off && !s.on").await;
    paper.saved("!cells?.[0]?.[0]?.s").await;
    paper.keys(&["cmd-b"]).await;
    paper.says("tool.bold", "s.on === true").await;
    paper.leave().await;
    client.close();
}

/// What a chosen drawing keeps from the cells behind it.
async fn shape_over_cells(paper: &Paper<'_>, page: &OnPage<'_>) {
    page.run(
        "const cell = new Blob([\"<table><tr><td style='font-weight: bold'>100</td></tr></table>\"], { type: 'text/html' }); \
         Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { readText: async () => '100', \
             read: async () => [{ types: ['text/html'], getType: async () => cell }] } }); return ''",
    )
    .await;
    paper.take().await;
    paper.says("tool.comment", "s.off").await;
    paper
        .keys(&["cmd-alt-m", "shift-f2", "cmd-shift-v", "cmd-alt-v"])
        .await;
    assert_eq!(
        page.run("return document.querySelectorAll('[id*=COMMENT_EDITOR][contenteditable=true], [data-u-comp=note-textarea]').length ? 'open' : ''").await,
        "",
        "a note opened for the cell behind the drawing"
    );
    for entry in ["insert.comment", "insert.note", "insert.link"] {
        paper.offers("insert", entry, "e.off").await;
    }
    for entry in ["edit.paste-special", "edit.delete"] {
        paper.offers("edit", entry, "e.off").await;
    }
    paper.click((90. + 88. * 8., 63. + 24. * 2.)).await;
    paper.is_shape(false).await;
    paper.says("tool.comment", "!s.off").await;
    paper.keys(&["cmd-shift-v", "cmd-alt-v"]).await;
    paper
        .saved("cells[2][8].v == 100 && style(cells[2][8]).bl === 1 && !cells[0]?.[8]?.v && style(cells[0][0])?.bl !== 1")
        .await;
}

/// Slides: lists in a text alone, a group made and undone, and the way to a chart.
pub(crate) async fn slides(stages: &Stages) {
    let client = begin(stages).await;
    let paper = Paper::new(&client, "slide").await;
    paper.rectangle().await;
    paper.take().await;
    paper.offers("format", "format.lists", "e.off").await;
    paper.double(paper.shape()).await;
    let page = paper.page().await;
    page.wait(TEXT_IN_SHAPE).await;
    paper.write("Team").await;
    paper.offers("format", "format.lists", "!e.off").await;
    paper
        .menu(&["format", "format.lists", "format.lists.bullet"])
        .await;
    paper.click(paper.beside()).await;
    paper
        .saved("shape.shapeData.shapeText.dataModel.doc.body.paragraphs[0].bullet")
        .await;
    paper.leave().await;

    let paper = Paper::new(&client, "slide").await;
    for _ in 0..2 {
        paper.tool(&["tool.shape"]).await;
        paper.pass(900).await;
    }
    paper.menu(&["edit", "edit.select-all"]).await;
    let (grouped, apart) = ("!e.off", "e.off");
    paper.keys(&["cmd-alt-g"]).await;
    paper.offers("arrange", "arrange.ungroup", grouped).await;
    paper.shot("group").await;
    paper.keys(&["cmd-alt-shift-g"]).await;
    paper.offers("arrange", "arrange.ungroup", apart).await;
    paper.menu(&["arrange", "arrange.group"]).await;
    paper.offers("arrange", "arrange.ungroup", grouped).await;
    paper.menu(&["arrange", "arrange.ungroup"]).await;
    paper.offers("arrange", "arrange.group", grouped).await;
    paper.click(paper.beside()).await;
    paper.take().await;
    for (key, is) in [
        ("cmd-down", "<"),
        ("cmd-up", ">"),
        ("cmd-shift-down", "<"),
        ("cmd-shift-up", ">"),
    ] {
        paper.keys(&[key]).await;
        let order = format!(
            "((at) => at(drawn[1]) {is} at(drawn[0]))((one) => slide.elementOrder.indexOf(one.id))"
        );
        paper.saved(&order).await;
    }
    paper.leave().await;

    let paper = Paper::new(&client, "slide").await;
    paper.menu(&["insert", "insert.chart"]).await;
    let page = paper.page().await;
    page.click(INSERTS).await;
    let editor = "document.querySelector('[data-u-comp=sidebar] header')?.textContent";
    page.wait(editor).await;
    paper.pass(1500).await;
    page.click("document.querySelector('[data-u-comp=sidebar] header button')")
        .await;
    page.wait(&format!("!{editor}")).await;
    paper.pass(600).await;
    paper.click((828., 381.)).await;
    client.wait("tool.edit-chart").await;
    paper.keys(&["cmd-b"]).await;
    client.click("tool.edit-chart").await;
    page.wait(editor).await;
    // Who writes in the panel beside the slide takes nothing off it.
    const FIELD: &str = "document.querySelector('[data-u-comp=sidebar] input[type=text]')";
    for part in [
        "Customize|\\u81ea\\u5b9a\\u4e49\\u6837\\u5f0f",
        "Chart and axis titles|\\u56fe\\u8868\\u548c\\u5750\\u6807\\u8f74\\u6807\\u9898",
    ] {
        page.click(&format!("[...document.querySelectorAll('[data-u-comp=sidebar] button')].find((one) => /^({part})$/.test(one.textContent.trim()))"))
            .await;
        paper.pass(500).await;
    }
    page.click(FIELD).await;
    paper.write("Cranes").await;
    paper.keys(&["cmd-b", "cmd-a", "backspace", "cmd-d"]).await;
    paper.shot("chart").await;
    client.wait("tool.edit-chart").await;
    paper
        .saved("Object.values(slide.elements).filter((one) => !one.shapeData).length === 1")
        .await;
    paper.leave().await;
    client.close();
}

/// A picture takes none of the formats of a text, and gives none on to what is behind it.
pub(crate) async fn pictures(stages: &Stages) {
    let client = begin(stages).await;
    let folder = std::env::temp_dir().join("ows-picture.png");
    image(&folder);
    for kind in kinds("doc smartdoc sheet slide") {
        let paper = Paper::new(&client, kind).await;
        choose(vec![folder.clone()]);
        let entry = if kind == "sheet" {
            "insert.image.float"
        } else {
            "insert.image.upload"
        };
        paper.menu(&["insert", "insert.image", entry]).await;
        paper.saved(r#"/imageSourceType|"image"/.test(text)"#).await;
        paper.pass(1000).await;
        let place = match kind {
            "doc" => (486., 197.),
            "smartdoc" => (400., 215.),
            "sheet" => (176., 139.),
            _ => (506., 201.),
        };
        paper.click(place).await;
        if kind == "slide" {
            client.wait_gone("tool.background").await;
        } else {
            paper.says("tool.italic", "s.off").await;
            paper
                .says("tool.size", "s.off || s.value === undefined")
                .await;
        }
        paper.shot("picture").await;
        paper.keys(&["cmd-i", "cmd-b"]).await;
        paper.click(paper.beside()).await;
        if kind == "slide" {
            client.wait("tool.background").await;
        } else {
            paper.says("tool.italic", "!s.off && !s.on").await;
        }
        paper.leave().await;
    }
    client.close();
}
/// A picture of one color.
fn image(path: &std::path::Path) {
    const PICTURE: &[u8] = include_bytes!("../picture.png");
    std::fs::write(path, PICTURE).unwrap();
}

/// The text of a PDF's boxes, from the menu and from the search of the menus.
pub(crate) async fn boxes(stages: &Stages) {
    let client = begin(stages).await;
    let (sent, _) = upload(&api(&client));
    opens(&client, &sent).await;
    let id = copy(&client.page().await).await;
    opens(&client, &id).await;
    let paper = Paper {
        client: &client,
        id,
        kind: "pdf",
    };
    paper.comes().await;
    paper.offers("format", "format.text", "e.off").await;
    for by_search in [false, true] {
        client.click("tool.text").await;
        let page = paper.page().await;
        page.wait(WRITES).await;
        paper.pass(900).await;
        let words = if by_search { "Found" } else { "Sample" };
        paper.write(words).await;
        paper.keys(&["cmd-a", "cmd-,", "cmd-."]).await;
        const BOLD: &str = "doc.command.set-inline-format-bold";
        // The page draws what formats the text: it stands under the client's menu, and the text stays chosen.
        match by_search {
            true => {
                let bold = if language() == ows_ui::Language::Chinese {
                    "\u{7c97}\u{4f53}"
                } else {
                    "bold"
                };
                paper.find(bold, &format!("format.text#{BOLD}")).await;
            }
            false => {
                paper.offers("format", "format.text", "!e.off").await;
                paper.menu(&["format", "format.text"]).await;
                for script in ["superscript", "subscript"] {
                    page.wait(&format!(
                        "document.querySelector('.editor-outside-panel [data-entry=\"doc.command.set-inline-format-{script}\"][data-disabled]')"
                    ))
                    .await;
                }
            }
        }
        paper.panel(BOLD).await;
        paper.click((740., 640.)).await;
        page.wait("!document.querySelector('[data-pdf-docs-text-editor]')")
            .await;
        paper
            .saved(&format!(
                "Object.values(d.editState.overlayObjects).some(({{ object }}) => object.type === 'textBox' && \
                 object.runs.length === 1 && object.runs[0].text === '{words}' && object.runs[0].bold === true)"
            ))
            .await;
    }
    paper.leave().await;
    trash(&api(&client), &sent);
    client.close();
}

/// What the client draws of a whiteboard and of a smart table is one menu. All keys are the page's.
pub(crate) async fn boards(stages: &Stages) {
    let client = begin(stages).await;
    for kind in kinds("board base") {
        let paper = Paper::new(&client, kind).await;
        let page = paper.page().await;
        if kind == "board" {
            // A note: the page asks for its color beside the button, and then for a place.
            const NOTE: &str = "document.querySelector('.univer-host button:is([aria-label=\"Sticky note\"], [aria-label=\"\u{4fbf}\u{7b7e}\"])')";
            let color = format!(
                "((note) => [...document.querySelectorAll('button')].find((one) => {{ const at = one.getBoundingClientRect(); \
                 return at.x > note.right && at.x < note.right + 60 && at.width < 60 && Math.abs(at.y - note.y) < 60; }}))({NOTE}.getBoundingClientRect())"
            );
            page.click(NOTE).await;
            page.wait(&color).await;
            paper.pass(300).await;
            page.click(&color).await;
            paper.click((560., 380.)).await;
            paper.keys(&["escape"]).await;
            let notes = |count: usize| format!("Object.keys(slide.elements).length === {count}");
            paper.saved(&notes(1)).await;
            paper.keys(&["cmd-d"]).await;
            paper.saved(&notes(2)).await;
            paper.shot("notes").await;
            paper.keys(&["cmd-z"]).await;
            paper.saved(&notes(1)).await;
            paper.keys(&["cmd-shift-z"]).await;
            paper.saved(&notes(2)).await;
            // Three of them, the last a little too far, stand evenly afterwards.
            paper.keys(&["cmd-d"]).await;
            paper.saved(&notes(3)).await;
            paper.keys(&["shift-right"; 4]).await;
            let even = |even: &str| {
                format!(
                    "((x) => x.length === 3 && Math.abs(x[2] - 2 * x[1] + x[0]) {even})\
                     (Object.values(slide.elements).map((one) => one.transform.left).sort((a, b) => a - b))"
                )
            };
            paper.saved(&even("> 5")).await;
            paper.keys(&["cmd-a", "ctrl-alt-h"]).await;
            paper.saved(&even("< 1")).await;
        } else {
            paper
                .menu(&["all", "view.watermark", "view.watermark.draft"])
                .await;
            paper.pass(1500).await;
            paper.shot("draft").await;
            // The workspace keeps it with the file, and the menu says so.
            let draft = "view.watermark view.watermark.draft";
            paper.offers("all", draft, "e.checked").await;
        }
        paper.leave().await;
    }
    client.close();
}

/// The same in a window of its own, and in one where a part of the toolbar stands behind the three points.
pub(crate) async fn elsewhere(stages: &Stages) {
    let client = begin(stages).await;
    for kind in kinds("doc sheet") {
        let (id, _) = make(&api(&client), kind);
        let own = file(&client, &id).await;
        own.resize(1000., 800.).await;
        let paper = Paper {
            client: &own,
            id,
            kind,
        };
        paper.comes().await;
        assert!(
            Stands::place("tools-more").is_some(),
            "{kind}: all has room in 1000"
        );
        let text = if kind == "doc" {
            (247., 117.)
        } else {
            (90., 63.)
        };
        paper.click(text).await;
        paper.write("Selected words").await;
        paper.keys(&["cmd-a"]).await;
        if kind == "sheet" {
            paper.keys(&["enter"]).await;
            paper.click(text).await;
        }
        // The last tools are the first to go behind the points.
        let last = if kind == "doc" {
            "tool.list.ordered"
        } else {
            "tool.wrap"
        };
        assert!(Stands::place(last).is_none(), "{kind}: {last} has room");
        own.click("tools-more").await;
        own.wait(last).await;
        paper.shot("more").await;
        own.key("escape").await;
        if kind == "doc" {
            paper.tool(&[last]).await;
            paper
                .saved("d.body.paragraphs[0].bullet?.listType.startsWith('ORDER')")
                .await;
        }
        paper.tool(&["tool.bold"]).await;
        paper.tool(&["tool.color", "color #ff0000"]).await;
        paper.keys(&["cmd-i"]).await;
        paper
            .menu(&["format", "format.text", "format.text.strikethrough"])
            .await;
        for tool in ["tool.bold", "tool.italic"] {
            paper.says(tool, "s.on === true").await;
        }
        let what = if kind == "doc" {
            "d.body.textRuns[0].ts"
        } else {
            "style(cells[0][0])"
        };
        paper
            .saved(&format!(
                "(({{ bl, it, st, cl }}) => bl === 1 && it === 1 && st.s === 1 && /ff0000/i.test(cl.rgb))({what})"
            ))
            .await;
        paper.shot("own").await;
        let id = paper.id;
        own.close();
        client.pass(Duration::from_millis(1500)).await;
        trash(&api(&client), &id);
    }
    client.close();
}
