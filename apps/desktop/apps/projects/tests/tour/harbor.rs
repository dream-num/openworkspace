//! "Harbor app", the project of a team with stages, fields and views of its own. The walks through the table and the
//! board look at it and change nothing of it.

use serde_json::{Value, json};

use crate::seed::{begin, day, known, person};

const AREAS: [(&str, &str); 7] = [
    ("Mobile", "blue"),
    ("Design", "pink"),
    ("Research", "purple"),
    ("Platform", "teal"),
    ("Support", "yellow"),
    ("Marketing", "orange"),
    ("Legal", "red"),
];
struct Work {
    title: &'static str,
    /// Grace does it, or Ada.
    is_hers: bool,
    due: i64,
    stage: &'static str,
    priority: &'static str,
    points: u8,
    area: &'static str,
    under: Option<&'static str>,
}
/// One task: its title, who does it, the day it is due, its stage, priority, points and area, and what it is part of.
const fn work(
    title: &'static str,
    is_hers: bool,
    due: i64,
    (stage, priority): (&'static str, &'static str),
    (points, area): (u8, &'static str),
    under: Option<&'static str>,
) -> Work {
    Work {
        title,
        is_hers,
        due,
        stage,
        priority,
        points,
        area,
        under,
    }
}
const TRIPS: &str = "Offline trips";
const BOOKING: &str = "New booking flow";
/// What is at the last stage is done.
#[rustfmt::skip]
const ALL: [Work; 14] = [
    work(TRIPS, true, 17, ("active", "high"), (21, "Mobile"), None),
    work("Cache the next seven days of trips", true, 6, ("review", "high"), (8, "Mobile"), Some(TRIPS)),
    work("Show what is not synced yet", true, 9, ("active", "medium"), (5, "Mobile"), Some(TRIPS)),
    work("Agree on the sync rules", false, -3, ("ready", "medium"), (3, "Mobile"), Some(TRIPS)),
    work(BOOKING, false, 20, ("active", "high"), (13, "Design"), None),
    work("Copy for the payment step", false, 3, ("review", "medium"), (2, "Design"), Some(BOOKING)),
    work("Usability round with six travelers", false, -1, ("active", "high"), (5, "Research"), Some(BOOKING)),
    work("Search answers in under 200 ms", true, 13, ("planned", "medium"), (8, "Platform"), None),
    work("Load test with last summer's traffic", true, 16, ("planned", "low"), (5, "Platform"), None),
    work("Brief the support team", false, 24, ("planned", "medium"), (3, "Support"), None),
    work("Store pictures and texts in 12 languages", false, 27, ("planned", "low"), (5, "Marketing"), None),
    work("Contract with the map provider", false, 2, ("review", "high"), (2, "Legal"), None),
    work("Choose the beta group", true, -8, ("ready", "medium"), (2, "Research"), None),
    work("Retire the old interface", true, 45, ("planned", "low"), (8, "Platform"), None),
];

fn view(id: &str, name: &str, layout: &str, group: &str) -> Value {
    json!({
        "id": id, "name": name, "layout": layout, "group": group, "query": "", "scope": "", "any": false,
        "filters": [], "sorts": [], "columns": [], "hidden": [],
    })
}
/// The id of the project, which is made where it is not there yet.
pub fn harbor() -> String {
    const TITLE: &str = "Harbor app";
    let Some(own) = begin(TITLE) else {
        return known(TITLE).expect("it is there");
    };
    let grace = person("Grace Hopper");
    let ids = ALL.map(|work| {
        let mut more = json!({ "due": day(work.due).to_string() });
        if work.is_hers {
            more["projectAssignee"] = grace.clone();
        }
        let id = own.task(work.title, more);
        if work.stage == "ready" {
            own.call("todos.item.complete", &json!({ "item": id }));
        }
        (work.title, id)
    });
    let id = |title: &str| &ids.iter().find(|one| one.0 == title).expect("a task").1;
    let rows = ALL.map(|work| {
        let mut row = json!({
            "taskId": id(work.title), "stage": work.stage, "priority": work.priority,
            "values": [
                { "fieldId": "points", "values": [work.points.to_string()] },
                { "fieldId": "area", "values": [work.area.to_lowercase()] },
            ],
        });
        if let Some(under) = work.under {
            row["parentTask"] = json!(id(under));
        }
        row
    });
    let areas = AREAS
        .map(|(name, color)| json!({ "id": name.to_lowercase(), "name": name, "color": color }));
    let mut by_area = view("by-area", "By area", "list", "area");
    by_area["aggregate"] = "sum".into();
    by_area["measure"] = "points".into();
    let mut board = view("sprint", "Sprint board", "board", "");
    board["colorBy"] = "area".into();
    board["columnLimit"] = 4.into();
    own.plan(|plan| {
        plan["work"] = json!({
            "stages": [
                { "id": "planned", "name": "To do", "color": "slate" },
                { "id": "active", "name": "In progress", "color": "blue" },
                { "id": "review", "name": "In review", "color": "purple" },
                { "id": "ready", "name": "Ready", "color": "teal" },
            ],
            "gates": [{ "stage": "ready", "dependencies": true }],
            "fields": [
                { "id": "points", "name": "Points", "kind": "number", "options": [] },
                { "id": "area", "name": "Area", "kind": "single", "options": areas },
                {
                    "id": "total", "name": "Points of subtasks", "kind": "rollup", "options": [],
                    "sourceField": "points", "operand": "children", "operation": "sum",
                },
            ],
            "rows": rows, "views": [by_area, board],
        });
    });
    own.id.clone()
}
