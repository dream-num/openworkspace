//! What a model does with the file that is open in an editor, beside the conversation: a table, a draft, a picture,
//! speech. It is shown first, and nothing changes before the person puts it in. All of it is asked of the workspace:
//! the editor beside it shows what became of the file, as it does with the work of anybody else.
//! `#/copilot/<which>/<file>` says what it is about. The page's are `SheetAiForms.tsx`, `DocDraft.tsx` and their like.

mod canvas;
mod deck;
mod doc;
mod image;
mod sheet;
mod sound;

use crate::{
    frame::{Part, board},
    on_screen::OnScreen,
    proposal::signal,
    rating::Rating,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::Button,
    input::{InputState, TextareaState},
};
use ows_api::{
    drive::file_search::File,
    office::{VersionCurrent, VersionCurrentInput},
};
use ows_client::{Api, CallError};
use ows_ui::{
    Calls, MEDIUM, Named, Off, Paints, Route, Sides, Words,
    board::{Board, Body, Reading, Sheet, press_said, reading},
    cards::block,
    drive::ask_files,
    fields::problem,
    parts::{Parts, area, card, column, field, icon_button, input, quiet, row},
    pick::choice_line,
};
use serde::Deserialize;
use serde_json::Value;

/// How many documents one question may be about, the open one with them, as in `CONTEXT_MAX_RESOURCES`.
const MOST: usize = 20;

pub const PARTS: [Part; 15] = [
    part(
        "table",
        "table",
        "copilot.sheetAi.generate.title",
        board!(Office::<sheet::Table>::default()),
    ),
    part(
        "revise",
        "edit",
        "copilot.sheetAi.revise.title",
        board!(Office::<sheet::Revise>::default()),
    ),
    part(
        "cells",
        "table",
        "copilot.sheetAi.cell.title",
        board!(Office::<sheet::Cells>::default()),
    ),
    part(
        "canvas",
        "table",
        "copilot.sheetAi.canvas.title",
        board!(Office::<canvas::Sketch>::default()),
    ),
    part(
        "draft",
        "description",
        "copilot.docDraft.title",
        board!(Office::<doc::Draft>::default()),
    ),
    part(
        "proofread",
        "description",
        "copilot.docProofread.title",
        board!(Office::<doc::Proofread>::default()),
    ),
    part(
        "condense",
        "notes",
        "copilot.docCondense.title",
        board!(Office::<doc::Condense>::default()),
    ),
    part(
        "listen",
        "volume_up",
        "copilot.spokenDoc.title",
        board!(Office::<sound::Listen>::default()),
    ),
    part(
        "image",
        "image",
        "copilot.illustration.doc.title",
        board!(Office::<image::Drawn<false>>::default()),
    ),
    part(
        "isolate",
        "image",
        "copilot.imageIsolate.title",
        board!(Office::<image::Cut<false>>::default()),
    ),
    part(
        "isolate-slide",
        "image",
        "copilot.imageIsolate.title",
        board!(Office::<image::Cut<true>>::default()),
    ),
    part(
        "deck",
        "slideshow",
        "copilot.deck.title",
        board!(Office::<deck::Plan>::default()),
    ),
    part(
        "slide",
        "slideshow",
        "copilot.slideDraft.title",
        board!(Office::<deck::Slide>::default()),
    ),
    part(
        "narrate",
        "volume_up",
        "copilot.slideNarration.title",
        board!(Office::<sound::Narrate>::default()),
    ),
    part(
        "illustrate",
        "image",
        "copilot.illustration.slide.title",
        board!(Office::<image::Drawn<true>>::default()),
    ),
];
const fn part(
    name: &'static str,
    icon: &'static str,
    title: &'static str,
    page: fn(&mut Window, &mut App) -> Box<dyn ows_ui::workspace::Opened>,
) -> Part {
    Part::new(name, icon, title, page).by_address()
}

/// One of them as a new conversation offers it: its part, what it says, and the capability it needs.
#[derive(Debug, PartialEq)]
pub struct Offered {
    pub part: &'static str,
    pub words: &'static str,
    pub needs: &'static str,
    /// The text that says that it is not there, where the workspace gives no reason.
    pub missing: &'static str,
    /// The text that says why it cannot be done with this file.
    pub blocked: Option<String>,
}

/// What can be done with the file that was open, in the page's order. Whoever may only read it, and a file that is
/// protected, have the reason beside it: the page's are `sheetAiReason`, `docGenerationReason` and their like.
pub fn offered(seen: &OnScreen) -> Vec<Offered> {
    let (safe, edits) = (!seen.protected, seen.edits);
    let of = |part, words, needs, missing, blocked: Option<String>| Offered {
        part,
        words,
        needs,
        missing,
        blocked,
    };
    let either = |texts: &str| match (safe, edits) {
        (false, _) => Some(format!("{texts}protected")),
        (_, false) => Some(format!("{texts}readOnly")),
        _ => None,
    };
    let isolates = |part, blocked| {
        of(
            part,
            "copilot.imageIsolate.start",
            "office.image.isolate",
            "copilot.imageIsolate.unavailable",
            blocked,
        )
    };
    match seen.context.provider_id.as_str() {
        "office.sheet" => {
            let one = |part, words| {
                let missing = "copilot.sheetAi.unavailable";
                let blocked = either("copilot.sheetAi.blocked.");
                of(part, words, "office.sheet.ai.cell", missing, blocked)
            };
            vec![
                one("table", "copilot.sheetAi.generate.start"),
                one("revise", "copilot.sheetAi.revise.start"),
                one("cells", "copilot.sheetAi.cell.start"),
                one("canvas", "copilot.sheetAi.canvas.start"),
            ]
        }
        "office.doc" | "office.smartdoc" => {
            let blocked = || either("copilot.docDraft.blocked.");
            let one = |part, words| {
                let missing = "copilot.docDraft.unavailable";
                of(part, words, "office.doc.draft", missing, blocked())
            };
            let unheard = (!safe).then(|| "copilot.spokenDoc.blocked.protected".to_owned());
            vec![
                one("draft", "copilot.docDraft.start"),
                one("proofread", "copilot.docProofread.start"),
                one("condense", "copilot.docCondense.start"),
                of(
                    "listen",
                    "copilot.spokenDoc.start",
                    "office.doc.speak",
                    "copilot.spokenDoc.unavailable",
                    unheard,
                ),
                of(
                    "image",
                    "copilot.illustration.doc.start",
                    "office.doc.illustrate",
                    "copilot.illustration.unavailable",
                    blocked(),
                ),
                isolates("isolate", blocked()),
            ]
        }
        "office.slide" => {
            let reads = (!edits).then(|| "copilot.deck.blocked.readOnly".to_owned());
            let hidden = |text: &str| (!safe).then(|| text.to_owned());
            let pictures = || hidden("copilot.illustration.blocked.protected").or(reads.clone());
            let one = |part, words| {
                let missing = "copilot.deck.unavailable";
                let needs = "office.presentation.outline";
                of(part, words, needs, missing, reads.clone())
            };
            vec![
                one("deck", "copilot.deck.start"),
                one("slide", "copilot.slideDraft.start"),
                of(
                    "narrate",
                    "copilot.slideNarration.start",
                    "office.slide.narrate",
                    "copilot.slideNarration.unavailable",
                    hidden("copilot.slideNarration.blocked.protected"),
                ),
                of(
                    "illustrate",
                    "copilot.illustration.slide.start",
                    "office.slide.illustrate",
                    "copilot.illustration.unavailable",
                    pictures(),
                ),
                isolates("isolate-slide", pictures()),
            ]
        }
        _ => vec![],
    }
}

/// One kind of work with a file: what it asks for, what it made of it, and how both are drawn.
pub trait Work: Sized + 'static {
    /// The text id of what it is called.
    const TITLE: &'static str;

    fn new(file: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self;
    /// What the person waits for, by the name that [`run`] was given.
    fn waits(does: &str) -> &'static str;
    fn draw(&self, desk: &Desk<Self>, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts;
    /// The documents it is written from, where it takes any.
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        None
    }
    /// What kind of thing it makes, where people are asked what they think of it.
    const MAKES: Option<&'static str> = None;
    /// Whether something is there to be judged, and put in.
    fn has_made(&self) -> bool {
        false
    }
}

pub type Desk<W> = Board<Office<W>>;
pub struct Office<W> {
    /// The file it is about.
    pub of: Option<String>,
    pub work: Option<W>,
    does: &'static str,
    problem: Option<SharedString>,
    /// What became of the file.
    said: Option<SharedString>,
    rating: Option<Entity<Rating>>,
}
impl<W> Default for Office<W> {
    fn default() -> Self {
        Self {
            of: None,
            work: None,
            does: "",
            problem: None,
            said: None,
            rating: None,
        }
    }
}

#[derive(Deserialize)]
pub struct Known {
    name: String,
    pub kind: String,
}

impl<W: Work> Sheet for Office<W> {
    type Read = Known;

    fn read(&self, at: &Route, _: &App) -> Reading<Known> {
        let id = at.part(0).unwrap_or_default().to_owned();
        reading(move |api| api.get(&format!("/workspace-api/files/{id}")))
    }
    fn title(&self, file: Option<&Known>, cx: &App) -> SharedString {
        match file {
            Some(file) => (&file.name).into(),
            None => cx.text(W::TITLE),
        }
    }
    fn went(desk: &mut Board<Self>, window: &mut Window, cx: &mut Context<Board<Self>>) {
        let of = desk.at.part(0).map(str::to_owned);
        if desk.sheet.of != of {
            let work = of.as_ref().map(|of| W::new(of, window, cx));
            let rating = of.clone().zip(W::MAKES);
            let rating = rating.map(|(of, kind)| cx.new(|_| Rating::new(of, kind)));
            desk.sheet = Self {
                of,
                work,
                rating,
                ..Self::default()
            };
            (desk.read, desk.busy) = (ows_ui::Loaded::Waiting, false);
            cx.notify();
        }
    }
    fn draw(
        desk: &Board<Self>,
        _: &Known,
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let Some(work) = &desk.sheet.work else {
            return Body::Parts(vec![]);
        };
        // The head of the panel says it already.
        let beside = desk.at.get(crate::beside::PANEL).is_some();
        let parts = work.draw(desk, window, cx);
        let form = match beside {
            true => card(cx).w_full().p(px(16.)).gap(px(12.)),
            false => block(cx.text(W::TITLE), None, vec![], cx),
        };
        let waits = desk.busy.then(|| {
            let waits = quiet(cx.text(W::waits(desk.sheet.does)), cx);
            div().id("waits").role(Role::Status).child(waits)
        });
        let said = desk.sheet.said.clone().map(|said| {
            div()
                .id("became")
                .role(Role::Status)
                .relative()
                .px(px(16.))
                .py(px(12.))
                .rounded(px(12.))
                .bg(cx.paint().surface_container_low)
                .says(said)
                .named("became")
        });
        let wrong = desk.sheet.problem.clone();
        let wrong = wrong.map(|words| problem(words, cx).into_any_element());
        let judged = work.has_made() || said.is_some();
        let rating = desk.sheet.rating.clone().filter(|_| judged);
        let wanted = rating.as_ref();
        let wanted = wanted.and_then(|it| it.update(cx, |it, cx| it.wanted("office", None, cx)));
        let form = form
            .children(parts)
            .children(waits)
            .children(wrong)
            .children(said)
            .children(rating)
            .children(wanted);
        Body::Parts(vec![form.into_any_element()])
    }
}

/// Why something was not made.
pub enum Trouble {
    Call(CallError),
    /// The file is only kept, and has no version that something can be put into.
    Alone,
    /// The id of the text that says it.
    Text(&'static str),
}
impl From<CallError> for Trouble {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}

/// The version of the file that the workspace has now. What is made from it goes in at that version, and is refused
/// once the file is another.
pub fn version(api: &Api, id: &str) -> Result<i64, Trouble> {
    let input = VersionCurrentInput { id: id.to_owned() };
    let now = api.call::<VersionCurrent>(&input)?;
    now.native_revision.ok_or(Trouble::Alone)
}

/// Asks for something, off the main thread. What went wrong stands in the form.
pub fn run<W: Work, T: Send + 'static>(
    desk: &mut Desk<W>,
    does: &'static str,
    window: &mut Window,
    cx: &mut Context<Desk<W>>,
    work: impl FnOnce(&Api, String) -> Result<T, Trouble> + Send + 'static,
    then: impl FnOnce(&mut Desk<W>, T, &mut Window, &mut Context<Desk<W>>) + 'static,
) {
    let Some(id) = desk.sheet.of.clone().filter(|_| !desk.busy) else {
        return;
    };
    (desk.busy, desk.sheet.does) = (true, does);
    (desk.sheet.problem, desk.sheet.said) = (None, None);
    let of = id.clone();
    cx.notify();
    cx.work_in(
        window,
        move |api| work(&api, id),
        move |desk, answer, window, cx| {
            if desk.sheet.of.as_ref() != Some(&of) {
                return;
            }
            desk.busy = false;
            match answer {
                Ok(answer) => then(desk, answer, window, cx),
                Err(trouble) => {
                    let kind = desk.read.ready().map_or("", |file| &file.kind);
                    desk.sheet.problem = Some(match trouble {
                        Trouble::Call(error) => cx.problem(&error),
                        Trouble::Alone => cx.text(alone(kind)),
                        Trouble::Text(words) => cx.text(words),
                    });
                }
            }
            cx.notify();
        },
    );
}
fn alone(kind: &str) -> &'static str {
    match kind {
        "sheet" => "copilot.sheetAi.blocked.standalone",
        "slide" => "copilot.deck.blocked.standalone",
        _ => "copilot.docDraft.blocked.standalone",
    }
}

impl<W: Work> Office<W> {
    /// The work, while its file is open.
    pub fn change(&mut self, change: impl FnOnce(&mut W)) {
        self.work.as_mut().map(change);
    }
    pub fn says(&mut self, words: SharedString) {
        self.said = Some(words);
    }
    pub fn fails(&mut self, words: SharedString) {
        self.problem = Some(words);
    }
}
/// Tells the workspace what became of what it made: `regenerated`, or `inserted`.
pub fn tells<W: Work>(desk: &Desk<W>, what: &'static str, cx: &mut Context<Desk<W>>) {
    if let Some((of, kind)) = desk.sheet.of.as_ref().zip(W::MAKES) {
        signal(of, kind, what, cx);
    }
}

/// A field for a line, with an example in it.
pub fn line(example: &str, value: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let (example, value) = (cx.text(example), value.to_owned());
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(example)
            .default_value(value)
    })
}
/// A field for several lines, likewise.
pub fn lines(example: &str, window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    let example = cx.text(example);
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(3, 10)
            .placeholder(example)
    })
}
pub fn said(field: &Entity<InputState>, cx: &App) -> String {
    field.read(cx).value().trim().to_owned()
}
pub fn told(field: &Entity<TextareaState>, cx: &App) -> String {
    field.read(cx).value().trim().to_owned()
}
/// What stands in a field, where something does.
pub fn some(words: String) -> Option<String> {
    (!words.is_empty()).then_some(words)
}

/// A field with what it is over it. The tour finds it by `name`.
pub fn asks(
    name: &'static str,
    label: &str,
    state: &Entity<InputState>,
    busy: bool,
    cx: &App,
) -> AnyElement {
    let label = cx.text(label);
    let input = input(state, cx).aria_label(label.clone()).off(busy, cx);
    let input = div().relative().w_full().child(input).named(name);
    field(label, input, cx).w_full().into_any_element()
}
pub fn asks_at_length(
    name: &'static str,
    label: &str,
    state: &Entity<TextareaState>,
    busy: bool,
    cx: &App,
) -> AnyElement {
    let label = cx.text(label);
    let area = area(state, cx).aria_label(label.clone()).off(busy, cx);
    let area = div().relative().w_full().child(area).named(name);
    field(label, area, cx).w_full().into_any_element()
}
/// One of a few things, each by its value and its words.
pub fn one_of<W: Work>(
    name: &'static str,
    label: &str,
    value: &str,
    offered: Vec<(String, SharedString)>,
    busy: bool,
    set: impl Fn(&mut W, String) + Clone + 'static,
    cx: &mut Context<Desk<W>>,
) -> AnyElement {
    let label = cx.text(label);
    let desk = cx.entity().downgrade();
    let set = move |chosen: String, _: &mut Window, cx: &mut App| {
        let _ = desk.update(cx, |desk, cx| {
            desk.sheet.change(|work| set(work, chosen));
            cx.notify();
        });
    };
    let offered = offered
        .into_iter()
        .map(|(value, words)| (value, words, false));
    let value = value.to_owned();
    let choice = choice_line(name, label.clone(), &value, offered.collect(), busy, set);
    field(label, choice, cx).w_full().into_any_element()
}

/// What can be done, under what it is about. One that waits says so.
pub fn acts(buttons: impl IntoIterator<Item = Button>) -> AnyElement {
    row()
        .flex_wrap()
        .gap(px(8.))
        .children(buttons)
        .into_any_element()
}
/// A button that asks for something by the name of what [`run`] does.
pub fn act<W: Work>(
    desk: &Desk<W>,
    does: &'static str,
    button: Button,
    can: bool,
    run: impl Fn(&mut Desk<W>, &mut Window, &mut Context<Desk<W>>) + 'static,
    cx: &Context<Desk<W>>,
) -> Button {
    button
        .loading(desk.busy && desk.sheet.does == does)
        .disabled(desk.busy || !can)
        .on_click(cx.listener(move |desk, _, window, cx| run(desk, window, cx)))
}

/// What was made, before it is put in.
pub fn preview(name: &'static str, label: &str, cx: &App) -> gpui::Stateful<Div> {
    column()
        .id(name)
        .relative()
        .role(Role::Article)
        .aria_label(cx.text(label))
        .w_full()
        .min_w_0()
        .p(px(16.))
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(cx.paint().outline_variant)
}
pub fn title(words: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(24.))
        .font_weight(MEDIUM)
        .says(words.into())
}
/// What the workspace adds to its answer.
pub fn notices(notices: Option<&Vec<String>>, cx: &App) -> Vec<Div> {
    let notices = notices.into_iter().flatten();
    notices.map(|notice| small(notice, cx)).collect()
}
pub fn small(words: impl Into<SharedString>, cx: &App) -> Div {
    quiet(words, cx).text_size(px(12.)).line_height(px(16.))
}

/// What stands in a cell.
pub fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(words) => words.clone(),
        value => value.to_string(),
    }
}
/// How wide a column is at least.
const COLUMN: f32 = 84.;
/// Cells under their headings. What is wider than the room is scrolled to the side.
pub fn cells(
    id: impl Into<gpui::ElementId>,
    headings: Vec<SharedString>,
    rows: Vec<Vec<AnyElement>>,
    cx: &App,
) -> AnyElement {
    let paint = cx.paint();
    let edge = paint.outline_variant;
    let wide = rows.iter().map(Vec::len).chain([headings.len()]).max();
    let wide = wide.unwrap_or_default();
    let one = |content: AnyElement| {
        div()
            .flex_1()
            .min_w(px(COLUMN))
            .px(px(8.))
            .py(px(6.))
            .border_e_1()
            .border_b_1()
            .border_color(edge)
            .child(content)
    };
    let blank = || div().into_any_element();
    let line = |mut cells: Vec<AnyElement>| {
        cells.resize_with(wide, blank);
        div().along().w_full().children(cells.into_iter().map(one))
    };
    let head = (!headings.is_empty()).then(|| {
        let cells = headings.into_iter().map(IntoElement::into_any_element);
        line(cells.collect())
            .bg(paint.surface_container)
            .font_weight(MEDIUM)
    });
    let table = column()
        .w_full()
        .min_w(px(COLUMN * wide as f32))
        .border_t_1()
        .border_s_1()
        .border_color(edge)
        .text_size(px(12.))
        .line_height(px(16.))
        .children(head)
        .children(rows.into_iter().map(line));
    div()
        .id(id)
        .w_full()
        .overflow_x_scroll()
        .child(table)
        .into_any_element()
}
/// The same where they are only read.
pub fn read_cells(
    id: impl Into<gpui::ElementId>,
    headings: &[String],
    rows: &[Vec<Value>],
    most: usize,
    cx: &App,
) -> AnyElement {
    let shown = |value| SharedString::from(cell(value)).into_any_element();
    let rows = rows.iter().take(most);
    let rows = rows.map(|row| row.iter().map(shown).collect());
    cells(
        id,
        headings.iter().map(Into::into).collect(),
        rows.collect(),
        cx,
    )
}

/// The documents something is written from: the page's `DocumentSources`.
pub fn sources<W: Work>(chosen: &[File], desk: &Desk<W>, cx: &mut Context<Desk<W>>) -> AnyElement {
    let words = match chosen.len() {
        0 => cx.text("copilot.sources"),
        count => cx.text_with("copilot.sources.count", &[("count", count.into())]),
    };
    let without = chosen.iter().map(|file| file.id.clone());
    let without: Vec<String> = without.chain(desk.sheet.of.clone()).collect();
    let add = press_said("sources", words)
        .icon(ows_ui::parts::glyph("add"))
        .disabled(desk.busy || without.len() >= MOST)
        .on_click(cx.listener(move |_, _, window, cx| {
            let find = cx.text("copilot.sources.find");
            let then =
                |desk: &mut Desk<W>, files: Vec<File>, _: &mut Window, cx: &mut Context<_>| {
                    desk.sheet.change(|work| {
                        if let Some(sources) = work.sources() {
                            sources.extend(files);
                            sources.truncate(MOST - 1);
                        }
                    });
                    cx.notify();
                };
            ask_files(find, true, &DOCUMENTS, without.clone(), window, cx, then);
        }));
    let chosen = chosen.iter().map(|file| {
        let id = file.id.clone();
        let leave = cx.listener(move |desk: &mut Desk<W>, _, _, cx| {
            desk.sheet.change(|work| {
                if let Some(sources) = work.sources() {
                    sources.retain(|file| file.id != id);
                }
            });
            cx.notify();
        });
        taken(&file.name, desk.busy, leave, cx)
    });
    column()
        .gap(px(4.))
        .child(row().child(add))
        .children(chosen)
        .into_any_element()
}
pub const DOCUMENTS: [&str; 2] = ["doc", "smartdoc"];
/// The ids of documents, where there are any.
pub fn ids(files: &[File]) -> Option<Vec<String>> {
    let ids = files.iter().map(|file| file.id.clone());
    (!files.is_empty()).then(|| ids.collect())
}
/// A file that was chosen, and can be left out again.
pub fn taken(
    name: &str,
    busy: bool,
    leave: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let words = cx.text_with("copilot.office.leaveOut", &[("name", name.into())]);
    let id = SharedString::from(format!("leave {name}"));
    let leave = icon_button(id.clone(), "close", words)
        .disabled(busy)
        .on_click(leave)
        .named(id);
    let name = ows_ui::cut::cut(name.to_owned());
    let icon = ows_ui::parts::symbol("description").size(px(18.));
    row()
        .w_full()
        .gap(px(8.))
        .child(icon.flex_none())
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(leave)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(kind: &str, edits: bool, protected: bool) -> OnScreen {
        let mut seen = OnScreen {
            name: Ok("A".into()),
            part: None,
            kind: Some(kind.into()),
            edits,
            protected,
            context: Default::default(),
        };
        seen.context.provider_id = format!("office.{kind}");
        seen
    }
    fn blocked(kind: &str, edits: bool, protected: bool) -> Vec<Option<String>> {
        let offered = offered(&seen(kind, edits, protected));
        offered.into_iter().map(|one| one.blocked).collect()
    }

    #[test]
    fn what_can_be_done_with_a_file_follows_what_it_is() {
        let names = |kind| {
            let offered = offered(&seen(kind, true, false));
            offered.into_iter().map(|one| one.part).collect::<Vec<_>>()
        };
        assert_eq!(names("sheet"), ["table", "revise", "cells", "canvas"]);
        let doc = [
            "draft",
            "proofread",
            "condense",
            "listen",
            "image",
            "isolate",
        ];
        assert_eq!(names("doc"), doc);
        assert_eq!(names("smartdoc"), doc);
        let slide = ["deck", "slide", "narrate", "illustrate", "isolate-slide"];
        assert_eq!(names("slide"), slide);
        assert!(names("board").is_empty());
        // Each of them has a page.
        for kind in ["sheet", "doc", "slide"] {
            for part in names(kind) {
                assert!(PARTS.iter().any(|one| one.name == part), "{part}");
            }
        }
        for kind in ["sheet", "doc", "smartdoc", "slide"] {
            assert!(
                blocked(kind, true, false).iter().all(Option::is_none),
                "{kind}"
            );
        }
    }

    #[test]
    fn whoever_may_not_change_a_file_or_show_it_to_a_model_is_told_why() {
        let no = |why: &str| Some(why.to_owned());
        let sheet = no("copilot.sheetAi.blocked.readOnly");
        assert_eq!(blocked("sheet", false, false), vec![sheet; 4]);
        let sheet = no("copilot.sheetAi.blocked.protected");
        assert_eq!(blocked("sheet", false, true), vec![sheet; 4]);
        // Whoever may read a document may hear it.
        let doc = blocked("doc", false, false);
        assert_eq!(doc[3], None);
        assert_eq!(doc[4], no("copilot.docDraft.blocked.readOnly"));
        assert_eq!(
            blocked("doc", true, true)[3],
            no("copilot.spokenDoc.blocked.protected")
        );
        // A plan is made from words alone, also for a presentation that no model may see.
        let deck = blocked("slide", true, true);
        assert_eq!(deck[..2], [None, None]);
        assert_eq!(deck[2], no("copilot.slideNarration.blocked.protected"));
        assert_eq!(deck[3], no("copilot.illustration.blocked.protected"));
        let deck = blocked("slide", false, false);
        assert_eq!(deck[0], no("copilot.deck.blocked.readOnly"));
        assert_eq!(deck[2], None);
        assert_eq!(deck[4], no("copilot.deck.blocked.readOnly"));
    }

    #[test]
    fn a_cell_says_what_stands_in_it() {
        assert_eq!(cell(&Value::Null), "");
        assert_eq!(cell(&serde_json::json!("0012")), "0012");
        assert_eq!(cell(&serde_json::json!(12.5)), "12.5");
        assert_eq!(cell(&serde_json::json!(true)), "true");
    }
}
