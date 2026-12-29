//! A whole sheet out of words: figures over tables, which the person changes before it is put into the workbook. The
//! page's is `SheetCanvas` of `SheetAiForms.tsx`.

use super::{
    Desk, Work, act, acts, asks, asks_at_length, cell, cells, ids, line, lines, notices, preview,
    run, said, some, sources, told, version,
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Sizable,
    input::{InputState, TextareaState},
};
use ows_api::{
    drive::file_search::File,
    office::{
        SheetCanvas, SheetCanvasInput, SheetCanvasOutput,
        sheet_canvas::{Canvas, Kpi, Table},
    },
};
use ows_ui::{
    MEDIUM, Named, Off, Sides, Words,
    board::{press, press_first},
    parts::{Parts, column, input, row},
};
use serde_json::{Number, Value};

pub struct Sketch {
    about: Entity<TextareaState>,
    from: Vec<File>,
    /// What was made, with a field for all of it that can be changed.
    made: Option<Fields>,
}

/// The canvas as the person has it now.
struct Fields {
    title: Entity<InputState>,
    name: Entity<InputState>,
    kpis: Vec<[Entity<InputState>; 2]>,
    tables: Vec<Vec<Vec<Entity<InputState>>>>,
    change: Entity<InputState>,
    /// As it was made, for what has no field.
    made: Canvas,
    notices: Option<Vec<String>>,
}
impl Fields {
    fn new(answer: SheetCanvasOutput, window: &mut Window, cx: &mut App) -> Self {
        let made = answer.canvas;
        let made = Canvas {
            title: made.title,
            sheet_name: made.sheet_name,
            summary: made.summary,
            kpis: (made.kpis.into_iter())
                .map(|kpi| Kpi {
                    label: kpi.label,
                    value: kpi.value,
                    formula: kpi.formula,
                })
                .collect(),
            tables: (made.tables.into_iter())
                .map(|table| Table {
                    title: table.title,
                    headers: table.headers,
                    rows: table.rows,
                })
                .collect(),
            accent_color: made.accent_color,
        };
        let mut holds = |value: &str| {
            let value = value.to_owned();
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        };
        let kpis = made.kpis.iter().map(|kpi| {
            let value = kpi.value.as_ref().map(cell).unwrap_or_default();
            let value = kpi.formula.clone().unwrap_or(value);
            [holds(&kpi.label), holds(&value)]
        });
        let kpis = kpis.collect();
        let mut tables = vec![];
        for table in &made.tables {
            let rows = table.rows.iter();
            let rows = rows.map(|row| row.iter().map(|value| holds(&cell(value))).collect());
            tables.push(rows.collect());
        }
        Self {
            title: holds(&made.title),
            name: holds(&made.sheet_name),
            kpis,
            tables,
            change: line("copilot.sheetAi.canvas.refineExample", "", window, cx),
            made,
            notices: answer.notices,
        }
    }
    /// What stands in the fields.
    fn now(&self, cx: &App) -> Canvas {
        let read = |field: &Entity<InputState>| field.read(cx).value().to_string();
        let kpis = self.kpis.iter().map(|[label, value]| {
            let value = read(value);
            let counts = value.trim().starts_with('=');
            Kpi {
                label: read(label),
                formula: counts.then(|| value.clone()),
                value: (!counts).then(|| value.into()),
            }
        });
        let tables = self.made.tables.iter().zip(&self.tables);
        let tables = tables.map(|(table, rows)| {
            let rows = table.rows.iter().zip(rows).map(|(row, fields)| {
                let row = row.iter().zip(fields);
                row.map(|(was, field)| kept(was, &read(field))).collect()
            });
            Table {
                title: table.title.clone(),
                headers: table.headers.clone(),
                rows: rows.collect(),
            }
        });
        Canvas {
            title: read(&self.title),
            sheet_name: read(&self.name),
            kpis: kpis.collect(),
            tables: tables.collect(),
            ..self.made.clone()
        }
    }
}
/// What a cell holds once the person wrote in it. One they left alone stays what it was: `0012` is no number.
fn kept(was: &Value, words: &str) -> Value {
    if cell(was) == words {
        return was.clone();
    }
    let number = words.trim().parse::<f64>().ok();
    match number.and_then(Number::from_f64) {
        _ if words.is_empty() => Value::Null,
        Some(number) => match words.trim().parse::<i64>() {
            Ok(whole) => whole.into(),
            Err(_) => Value::Number(number),
        },
        None => words.into(),
    }
}

impl Work for Sketch {
    const TITLE: &'static str = "copilot.sheetAi.canvas.title";

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            about: lines("copilot.sheetAi.canvas.example", window, cx),
            from: vec![],
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "put" => "copilot.sheetAi.applying",
            _ => "copilot.sheetAi.working",
        }
    }
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        Some(&mut self.from)
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let Some(made) = &self.made else {
            let make = press_first("make-canvas", "copilot.sheetAi.canvas.create", cx);
            let can = !told(&self.about, cx).is_empty();
            let about = "copilot.sheetAi.canvas.about";
            return vec![
                asks_at_length("about", about, &self.about, desk.busy, cx),
                sources(&self.from, desk, cx),
                acts([act(
                    desk,
                    "ask",
                    make,
                    can,
                    |desk, window, cx| ask(desk, false, window, cx),
                    cx,
                )]),
            ];
        };
        let refine = press("refine-canvas", "copilot.sheetAi.canvas.refineAction", cx);
        let can = !said(&made.change, cx).is_empty();
        let refine = act(
            desk,
            "refine",
            refine,
            can,
            |desk, window, cx| ask(desk, true, window, cx),
            cx,
        );
        let keep = press_first("put-canvas", "copilot.sheetAi.canvas.apply", cx);
        let keep = act(desk, "put", keep, true, put, cx);
        vec![made.draw(desk.busy, cx), acts([refine, keep])]
    }
}
impl Fields {
    fn draw(&self, busy: bool, cx: &App) -> AnyElement {
        let holds = |field: &Entity<InputState>, label: SharedString| {
            input(field, cx).aria_label(label).small().off(busy, cx)
        };
        let heading = |words: SharedString| div().font_weight(MEDIUM).says(words);
        let kpis = self.kpis.iter().enumerate().map(|(at, [label, value])| {
            let number = [("number", (at + 1).into())];
            let one = |field, words: &str| {
                let words = cx.text_with(words, &number);
                div().flex_1().min_w_0().child(holds(field, words))
            };
            row()
                .w_full()
                .gap(px(6.))
                .child(one(label, "copilot.sheetAi.canvas.kpiLabel"))
                .child(one(value, "copilot.sheetAi.canvas.kpiValue"))
        });
        let kpis = (!self.kpis.is_empty()).then(|| {
            column()
                .w_full()
                .gap(px(6.))
                .child(heading(cx.text("copilot.sheetAi.canvas.kpis")))
                .children(kpis)
        });
        let tables = self.made.tables.iter().zip(&self.tables).enumerate();
        let tables = tables.map(|(which, (table, rows))| {
            let rows = rows.iter().enumerate().map(|(down, fields)| {
                let fields = fields.iter().enumerate().map(|(across, field)| {
                    let name = match table.headers.get(across) {
                        Some(name) => name.into(),
                        None => {
                            let number = [("number", (across + 1).into())];
                            cx.text_with("copilot.sheetAi.canvas.column", &number)
                        }
                    };
                    let given = [
                        ("table", (&table.title).into()),
                        ("column", (&*name).into()),
                        ("row", (down + 1).into()),
                    ];
                    let words = cx.text_with("copilot.sheetAi.canvas.cell", &given);
                    let name = format!("cell {which} {down} {across}");
                    let field = div().relative().child(holds(field, words));
                    field.named(name).into_any_element()
                });
                fields.collect()
            });
            let heads = table.headers.iter().map(Into::into).collect();
            column()
                .w_full()
                .gap(px(6.))
                .child(heading((&table.title).into()))
                .child(cells(("canvas", which), heads, rows.collect(), cx))
        });
        preview("made", "copilot.sheetAi.canvas.preview", cx)
            .gap(px(12.))
            .child(asks(
                "canvas-title",
                "copilot.sheetAi.canvas.planTitle",
                &self.title,
                busy,
                cx,
            ))
            .child(asks(
                "sheet-name",
                "copilot.sheetAi.sheetName",
                &self.name,
                busy,
                cx,
            ))
            .children(kpis)
            .children(tables)
            .child(asks(
                "change",
                "copilot.sheetAi.canvas.refine",
                &self.change,
                busy,
                cx,
            ))
            .children(notices(self.notices.as_ref(), cx))
            .named("made")
            .into_any_element()
    }
}

fn ask(
    desk: &mut Desk<Sketch>,
    refines: bool,
    window: &mut Window,
    cx: &mut Context<Desk<Sketch>>,
) {
    let Some(work) = &desk.sheet.work else { return };
    let made = work.made.as_ref().filter(|_| refines);
    let words = match made {
        Some(made) => said(&made.change, cx),
        None => told(&work.about, cx),
    };
    let input = SheetCanvasInput {
        instructions: some(words),
        canvas: made.map(|made| made.now(cx)),
        sources: ids(&work.from),
        apply: Some(false),
        ..Default::default()
    };
    let does = if refines { "refine" } else { "ask" };
    let ask = move |api: &ows_client::Api, id: String| {
        let id = Some(id);
        Ok(api.call::<SheetCanvas>(&SheetCanvasInput { id, ..input })?)
    };
    run(desk, does, window, cx, ask, |desk, answer, window, cx| {
        let made = Fields::new(answer, window, cx);
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put(desk: &mut Desk<Sketch>, window: &mut Window, cx: &mut Context<Desk<Sketch>>) {
    let work = desk.sheet.work.as_ref();
    let Some(canvas) = work.and_then(|work| Some(work.made.as_ref()?.now(cx))) else {
        return;
    };
    let name = canvas.sheet_name.clone();
    let put = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        Ok(api.call::<SheetCanvas>(&SheetCanvasInput {
            id: Some(id),
            expected_revision: Some(now),
            canvas: Some(canvas),
            apply: Some(true),
            ..Default::default()
        })?)
    };
    run(desk, "put", window, cx, put, move |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        let given = [("sheet", name.into())];
        desk.sheet
            .says(cx.text_with("copilot.sheetAi.canvas.applied", &given));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_cell_that_was_left_alone_stays_what_it_was() {
        assert_eq!(kept(&json!("0012"), "0012"), json!("0012"));
        assert_eq!(kept(&json!(12.5), "12.5"), json!(12.5));
        assert_eq!(kept(&json!("a"), "42"), json!(42));
        assert_eq!(kept(&json!("a"), "4.5"), json!(4.5));
        assert_eq!(kept(&json!(1), "=A1*2"), json!("=A1*2"));
        assert_eq!(kept(&json!(1), ""), Value::Null);
        assert_eq!(kept(&json!(1), "NaN"), json!("NaN"));
    }
}
