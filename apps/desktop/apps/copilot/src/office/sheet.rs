//! A table out of words, a change of cells that are there, and cells that a model fills. The page's are
//! `SheetGenerate`, `SheetRevise` and `SheetAiCell` of `SheetAiForms.tsx`.

use super::{
    Desk, Work, act, acts, asks, asks_at_length, ids, line, lines, notices, preview, read_cells,
    run, said, small, some, sources, title, told, version,
};
use gpui::{AnyElement, Context, Entity, SharedString, Window, prelude::*};
use gpui_component::input::{InputState, TextareaState};
use ows_api::{
    drive::file_search::File,
    office::{
        SheetAiCell, SheetAiCellInput, SheetAiCellOutput, SheetGenerate, SheetGenerateInput,
        SheetGenerateOutput, SheetRevise, SheetReviseInput, SheetReviseOutput, sheet_generate,
        sheet_revise,
    },
};
use ows_ui::{
    Named, Words,
    board::{press, press_first},
    markdown::markdown,
    parts::Parts,
};

fn waits(does: &str) -> &'static str {
    match does {
        "ask" => "copilot.sheetAi.working",
        _ => "copilot.sheetAi.applying",
    }
}
/// The button that asks says so once something was made.
fn again(made: bool) -> &'static str {
    match made {
        true => "copilot.docDraft.again",
        false => "copilot.sheetAi.preview",
    }
}

/// A table that is written from words.
pub struct Table {
    about: Entity<TextareaState>,
    name: Entity<InputState>,
    at: Entity<InputState>,
    from: Vec<File>,
    /// With the version it was made for.
    made: Option<(SheetGenerateOutput, i64)>,
}
impl Table {
    /// Where it goes: the name of the sheet, and the cell it begins in.
    fn place(&self, cx: &gpui::App) -> (Option<String>, Option<String>) {
        (some(said(&self.name, cx)), some(said(&self.at, cx)))
    }
}
impl Work for Table {
    const TITLE: &'static str = "copilot.sheetAi.generate.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            about: lines("copilot.sheetAi.generate.example", window, cx),
            name: line("copilot.sheetAi.sheetNameExample", "", window, cx),
            at: line("copilot.sheetAi.startCellExample", "A1", window, cx),
            from: vec![],
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        waits(does)
    }
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        Some(&mut self.from)
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|(made, _)| {
            let plan = &made.plan;
            let words = plan.summary.clone().filter(|words| !words.is_empty());
            preview("made", "copilot.sheetAi.generate.preview", cx)
                .child(title(&plan.title))
                .children(words.map(|words| markdown("table-summary", words, cx)))
                .child(read_cells("table-cells", &plan.headers, &plan.rows, 12, cx))
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let ask = press("ask-table", again(made.is_some()), cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            ask_table,
            cx,
        );
        let put = made.is_some().then(|| {
            let put = press_first("put-table", "copilot.sheetAi.generate.insert", cx);
            act(desk, "put", put, true, put_table, cx)
        });
        [
            asks_at_length(
                "about",
                "copilot.sheetAi.generate.about",
                &self.about,
                busy,
                cx,
            ),
            asks(
                "sheet-name",
                "copilot.sheetAi.sheetName",
                &self.name,
                busy,
                cx,
            ),
            asks(
                "start-cell",
                "copilot.sheetAi.startCell",
                &self.at,
                busy,
                cx,
            ),
            sources(&self.from, desk, cx),
        ]
        .into_iter()
        .chain(made)
        .chain([acts([Some(ask), put].into_iter().flatten())])
        .collect()
    }
}
fn ask_table(desk: &mut Desk<Table>, window: &mut Window, cx: &mut Context<Desk<Table>>) {
    let Some(work) = &desk.sheet.work else { return };
    let (sheet, cell) = work.place(cx);
    let input = SheetGenerateInput {
        instructions: Some(told(&work.about, cx)),
        sources: ids(&work.from),
        apply: Some(false),
        sheet,
        cell,
        ..Default::default()
    };
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = SheetGenerateInput {
            id: Some(id),
            expected_revision: Some(now),
            ..input
        };
        Ok((api.call::<SheetGenerate>(&input)?, now))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put_table(desk: &mut Desk<Table>, window: &mut Window, cx: &mut Context<Desk<Table>>) {
    let Some(work) = &desk.sheet.work else { return };
    let Some((made, at)) = work.made.clone() else {
        return;
    };
    let (sheet, cell) = work.place(cx);
    let plan = sheet_generate::Plan {
        title: made.plan.title,
        sheet_name: made.plan.sheet_name,
        summary: made.plan.summary,
        headers: made.plan.headers,
        rows: made.plan.rows,
    };
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<SheetGenerate>(&SheetGenerateInput {
            id: Some(id),
            plan: Some(plan),
            expected_revision: Some(at),
            apply: Some(true),
            sheet,
            cell,
            ..Default::default()
        })?)
    };
    run(desk, "put", window, cx, put, |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text("copilot.sheetAi.generate.applied"));
    });
}

/// A change of cells that are there.
pub struct Revise {
    range: Entity<InputState>,
    about: Entity<TextareaState>,
    made: Option<(SheetReviseOutput, i64)>,
}
impl Work for Revise {
    const TITLE: &'static str = "copilot.sheetAi.revise.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            range: line("copilot.sheetAi.revise.rangePlaceholder", "", window, cx),
            about: lines("copilot.sheetAi.revise.example", window, cx),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        waits(does)
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|(made, _)| {
            let edits = made.edits.iter().enumerate().flat_map(|(at, edit)| {
                let cells = SharedString::from(format!("edit {at}"));
                [
                    small(&edit.cell, cx).into_any_element(),
                    read_cells(cells, &[], &edit.rows, 8, cx),
                ]
            });
            let edits: Vec<AnyElement> = edits.collect();
            preview("made", "copilot.sheetAi.revise.preview", cx)
                .child(markdown("revise-summary", made.summary.clone(), cx))
                .children(edits)
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let ask = press("ask-change", again(made.is_some()), cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            ask_change,
            cx,
        );
        let put = made.is_some().then(|| {
            let put = press_first("put-change", "copilot.sheetAi.revise.apply", cx);
            act(desk, "put", put, true, put_change, cx)
        });
        [
            asks(
                "range",
                "copilot.sheetAi.revise.range",
                &self.range,
                busy,
                cx,
            ),
            asks_at_length(
                "about",
                "copilot.sheetAi.revise.about",
                &self.about,
                busy,
                cx,
            ),
        ]
        .into_iter()
        .chain(made)
        .chain([acts([Some(ask), put].into_iter().flatten())])
        .collect()
    }
}
fn ask_change(desk: &mut Desk<Revise>, window: &mut Window, cx: &mut Context<Desk<Revise>>) {
    let Some(work) = &desk.sheet.work else { return };
    let (range, words) = (some(said(&work.range, cx)), told(&work.about, cx));
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = SheetReviseInput {
            id,
            instructions: Some(words),
            expected_revision: Some(now),
            apply: Some(false),
            range,
            ..Default::default()
        };
        Ok((api.call::<SheetRevise>(&input)?, now))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put_change(desk: &mut Desk<Revise>, window: &mut Window, cx: &mut Context<Desk<Revise>>) {
    let Some(work) = &desk.sheet.work else { return };
    let Some((made, at)) = work.made.clone() else {
        return;
    };
    let range = some(said(&work.range, cx));
    let edits = made.edits.into_iter().map(|edit| sheet_revise::Edit {
        cell: edit.cell,
        rows: edit.rows,
    });
    let edits = edits.collect();
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<SheetRevise>(&SheetReviseInput {
            id,
            sheet: Some(made.sheet),
            expected_revision: Some(at),
            edits: Some(edits),
            summary: Some(made.summary),
            apply: Some(true),
            range,
            ..Default::default()
        })?)
    };
    run(desk, "put", window, cx, put, |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text("copilot.sheetAi.revise.applied"));
    });
}

/// Cells that a model fills, each from the same words, and the `=AI()` formulas that stand in the sheet.
pub struct Cells {
    into: Entity<InputState>,
    about: Entity<TextareaState>,
    context: Entity<InputState>,
    made: Option<SheetAiCellOutput>,
}
impl Work for Cells {
    const TITLE: &'static str = "copilot.sheetAi.cell.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            into: line("copilot.sheetAi.cell.targetExample", "C2", window, cx),
            about: lines("copilot.sheetAi.cell.promptExample", window, cx),
            context: line("copilot.sheetAi.cell.contextExample", "", window, cx),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        waits(does)
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|made| {
            let heads = [
                "copilot.sheetAi.cell.colCell",
                "copilot.sheetAi.cell.colValue",
            ];
            let heads = heads.map(|head| cx.text(head)).to_vec();
            let rows = made.results.iter().map(|one| {
                let cells = [&one.cell, &one.value];
                let cells = cells.map(|words| SharedString::from(words).into_any_element());
                cells.into()
            });
            preview("made", "copilot.sheetAi.cell.results", cx)
                .child(super::cells("filled", heads, rows.collect(), cx))
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let can = !told(&self.about, cx).is_empty() && !said(&self.into, cx).is_empty();
        let ask = press("ask-cells", "copilot.sheetAi.preview", cx);
        let put = press_first("put-cells", "copilot.sheetAi.cell.run", cx);
        let find = press("find-formulas", "copilot.sheetAi.cell.scanFormulas", cx);
        let fill = |does| {
            move |desk: &mut Desk<Self>, window: &mut Window, cx: &mut Context<_>| {
                fill(desk, does, window, cx);
            }
        };
        [
            small(cx.text("copilot.sheetAi.cell.hint"), cx).into_any_element(),
            asks("into", "copilot.sheetAi.cell.target", &self.into, busy, cx),
            asks_at_length(
                "about",
                "copilot.sheetAi.cell.prompt",
                &self.about,
                busy,
                cx,
            ),
            asks(
                "context",
                "copilot.sheetAi.cell.context",
                &self.context,
                busy,
                cx,
            ),
        ]
        .into_iter()
        .chain(made)
        .chain([acts([
            act(desk, "ask", ask, can, fill("ask"), cx),
            act(desk, "put", put, can, fill("put"), cx),
            act(desk, "find", find, true, fill("find"), cx),
        ])])
        .collect()
    }
}
fn fill(
    desk: &mut Desk<Cells>,
    does: &'static str,
    window: &mut Window,
    cx: &mut Context<Desk<Cells>>,
) {
    let Some(work) = &desk.sheet.work else { return };
    let into = some(said(&work.into, cx));
    let (cell, range) = match into {
        Some(into) if into.contains(':') => (None, Some(into)),
        into => (into, None),
    };
    // The formulas in the sheet have their own words.
    let asks = does != "find";
    let prompt = some(told(&work.about, cx)).filter(|_| asks);
    let context_range = some(said(&work.context, cx)).filter(|_| prompt.is_some());
    let fill = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        Ok(api.call::<SheetAiCell>(&SheetAiCellInput {
            id,
            expected_revision: Some(now),
            apply: Some(does != "ask"),
            cell,
            range,
            prompt,
            context_range,
            ..Default::default()
        })?)
    };
    run(desk, does, window, cx, fill, |desk, made, _, cx| {
        if made.applied {
            let given = [
                ("count", made.results.len().into()),
                ("range", (&made.range).into()),
            ];
            desk.sheet
                .says(cx.text_with("copilot.sheetAi.cell.applied", &given));
        }
        desk.sheet.change(|work| work.made = Some(made));
    });
}
