//! Where whoever presents a file is in it. The page's editors say it as their own operations
//! (`platform/core/src/call-presentation.ts`), and an editor and the page's stage are led by their addresses.

use ows_api::meet::present_get::{Operation, Presentation, View};
use ows_ui::Route;
use serde_json::{Value, json};

const SLIDE: &str = "slide.operation.set-active-slide";
/// The slide of a slideshow, which everyone who follows sees over the whole of the stage.
const PLAYED: &str = "slide.operation.presentation.go-to-slide";
const SHEET: &str = "sheet.operation.set-worksheet-active";
const SCROLL: &str = "sheet.operation.set-scroll";
const RANGE: &str = "sheet.operation.scroll-to-range";

fn given<'a>(view: Option<&'a View>, operation: &str) -> Option<&'a Value> {
    Some(&view?.operations.get(operation)?.params)
}
fn text(params: Option<&Value>, name: &str) -> Option<String> {
    let text = params?.get(name)?.as_str()?;
    (!text.is_empty()).then(|| text.to_owned())
}

/// The slide that is shown now.
pub fn slide(view: Option<&View>) -> Option<String> {
    text(given(view, PLAYED), "slideId").or_else(|| text(given(view, SLIDE), "subUnitId"))
}
pub fn plays(view: Option<&View>) -> bool {
    given(view, PLAYED).is_some()
}

/// The one operation that says best where the presenter is, for whoever goes on from there.
pub fn best(view: Option<&View>) -> Option<&Operation> {
    let operations = &view?.operations;
    let known = [PLAYED, SLIDE, RANGE, SCROLL, SHEET];
    let known = known.iter().find_map(|id| operations.get(*id));
    known.or_else(|| operations.values().next())
}

/// What of a spreadsheet is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    pub first: String,
    range: String,
    sheet: Option<String>,
}

/// A cell as a spreadsheet names it, counted from nothing: `C12`.
fn cell(row: u64, column: u64) -> String {
    let (mut letters, mut left) = (String::new(), column + 1);
    while left > 0 {
        let letter = b'A' + ((left - 1) % 26) as u8;
        letters.insert(0, letter as char);
        left = (left - 1) / 26;
    }
    format!("{letters}{}", row + 1)
}

pub fn cells(view: Option<&View>) -> Option<Cells> {
    let active = text(given(view, SHEET), "subUnitId");
    let number = |of: &Value, name: &str| of.get(name).and_then(Value::as_u64);
    if let Some(range) = given(view, RANGE).and_then(|it| it.get("range"))
        && let (Some(row), Some(column)) = (number(range, "startRow"), number(range, "startColumn"))
    {
        let first = cell(row, column);
        let last = cell(
            number(range, "endRow").unwrap_or(row),
            number(range, "endColumn").unwrap_or(column),
        );
        let range = if first == last {
            first.clone()
        } else {
            format!("{first}:{last}")
        };
        return Some(Cells {
            first,
            range,
            sheet: active,
        });
    }
    let scroll = given(view, SCROLL)?;
    let row = number(scroll, "sheetViewStartRow")?;
    let first = cell(row, number(scroll, "sheetViewStartColumn")?);
    Some(Cells {
        range: first.clone(),
        first,
        sheet: text(Some(scroll), "sheetId").or(active),
    })
}

/// Where the presenter sent a deck, and the how manieth time that was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    pub count: usize,
    pub slide: String,
    pub plays: bool,
}
/// What the client has the page's stage do.
#[derive(Clone, Copy, Debug)]
pub struct Led<'a> {
    pub presents: bool,
    pub follows: bool,
    pub dark: bool,
    pub turned: Option<&'a Turned>,
}

/// The page's stage, led as `modules/meet/client/PresentedFile.tsx` says.
pub fn stage(call: &str, now: &Presentation, led: &Led) -> Route {
    let revision = now.view.as_ref().map_or(0, |view| view.revision);
    let lecture = now.narration.as_ref().and_then(|it| it.lecture.as_deref());
    let at = format!("{}.{revision}.{}", now.since, lecture.unwrap_or_default());
    let mut route = Route::of(["meet", "present", call]).with("at", at);
    route = route.with("dark", if led.dark { "1" } else { "0" });
    if led.presents {
        route = route.with("presenter", "1");
        if let Some(turned) = led.turned {
            route = route.with("turn", turned.count.to_string());
            route = route.with("slide", turned.slide.clone());
            if turned.plays {
                route = route.with("play", "1");
            }
        }
    } else if !led.follows {
        route = route.with(OWN, "1");
    }
    route
}
const OWN: &str = "own";
/// Whether the page goes where the presenter goes.
pub fn follows(stage: &Route) -> bool {
    stage.get(OWN).is_none()
}

/// The place in the workspace where the file stands as the presenter shows it.
pub fn address(file: &str, kind: &str, view: Option<&View>) -> Route {
    let route = Route::of(["file", file]);
    match kind {
        "slide" => match slide(view) {
            Some(slide) => route.with("slide", slide),
            None => route,
        },
        "sheet" => {
            let turned = || text(given(view, SHEET), "subUnitId");
            let (range, sheet) = match cells(view) {
                Some(cells) => (cells.range, cells.sheet),
                // Another sheet was opened, and nothing in it scrolled to yet.
                None => match turned() {
                    Some(sheet) => ("A1".into(), Some(sheet)),
                    None => return route,
                },
            };
            let route = route.with("range", range);
            match sheet {
                Some(sheet) => route.with("sheet", sheet),
                None => route,
            }
        }
        _ => route,
    }
}

/// What tells everyone to go to a slide, in a slideshow or beside one.
pub fn turn(file: &str, slide: &str, plays: bool) -> Operation {
    let (id, params) = if plays {
        (PLAYED, json!({ "slideId": slide }))
    } else {
        (SLIDE, json!({ "unitId": file, "subUnitId": slide }))
    };
    Operation {
        id: id.into(),
        params,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(operations: &[(&str, Value)]) -> View {
        let operations = operations.iter().map(|(id, params)| {
            let (id, params) = ((*id).to_owned(), params.clone());
            (id.clone(), Operation { id, params })
        });
        View {
            operations: operations.collect(),
            revision: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn a_cell_is_named_as_a_spreadsheet_names_it() {
        assert_eq!(cell(0, 0), "A1");
        assert_eq!(cell(11, 25), "Z12");
        assert_eq!(cell(0, 26), "AA1");
        assert_eq!(cell(4, 701), "ZZ5");
        assert_eq!(cell(4, 702), "AAA5");
    }

    #[test]
    fn a_deck_is_led_by_its_slide() {
        assert_eq!(address("f", "slide", None).to_string(), "#/file/f");
        let turned = turn("f", "s2", false);
        let shown = view(&[(&turned.id, turned.params)]);
        assert_eq!(slide(Some(&shown)).as_deref(), Some("s2"));
        assert!(!plays(Some(&shown)));
        let to = address("f", "slide", Some(&shown));
        assert_eq!(to.to_string(), "#/file/f?slide=s2");
        let played = turn("f", "s3", true);
        let shown = view(&[(&played.id, played.params)]);
        assert!(plays(Some(&shown)));
        assert_eq!(slide(Some(&shown)).as_deref(), Some("s3"));
        assert_eq!(best(Some(&shown)).unwrap().id, PLAYED);
        assert!(best(None).is_none());
    }

    #[test]
    fn the_stage_is_led_by_its_address() {
        let now = Presentation {
            since: 7,
            view: Some(view(&[(SLIDE, json!({ "subUnitId": "s2" }))])),
            ..Default::default()
        };
        let mut led = Led {
            presents: false,
            follows: true,
            dark: false,
            turned: None,
        };
        let to = stage("c", &now, &led);
        assert_eq!(to.to_string(), "#/meet/present/c?at=7.1.&dark=0");
        assert!(follows(&to));
        (led.follows, led.dark) = (false, true);
        let to = stage("c", &now, &led);
        assert_eq!(to.to_string(), "#/meet/present/c?at=7.1.&dark=1&own=1");
        assert!(!follows(&to));
        // Whoever presents is led by nobody, and sends the deck where they want it.
        let turned = Turned {
            count: 2,
            slide: "s3".into(),
            plays: true,
        };
        (led.presents, led.turned) = (true, Some(&turned));
        let to = stage("c", &now, &led).to_string();
        assert!(to.ends_with("&presenter=1&turn=2&slide=s3&play=1"), "{to}");
    }

    #[test]
    fn a_spreadsheet_is_led_by_its_cells() {
        let range = json!({ "startRow": 2, "startColumn": 1, "endRow": 4, "endColumn": 3 });
        let shown = view(&[
            (SHEET, json!({ "unitId": "f", "subUnitId": "s" })),
            (RANGE, json!({ "unitId": "f", "range": range })),
        ]);
        assert_eq!(cells(Some(&shown)).unwrap().first, "B3");
        let to = address("f", "sheet", Some(&shown));
        assert_eq!(to.get("range"), Some("B3:D5"));
        assert_eq!(to.get("sheet"), Some("s"));

        let at = json!({ "sheetId": "t", "sheetViewStartRow": 9, "sheetViewStartColumn": 0 });
        let to = address("f", "sheet", Some(&view(&[(SCROLL, at)])));
        assert_eq!((to.get("range"), to.get("sheet")), (Some("A10"), Some("t")));

        let turned = view(&[(SHEET, json!({ "unitId": "f", "subUnitId": "s" }))]);
        let to = address("f", "sheet", Some(&turned));
        assert_eq!((to.get("range"), to.get("sheet")), (Some("A1"), Some("s")));
        assert_eq!(address("f", "doc", Some(&turned)).to_string(), "#/file/f");
    }
}
