use super::*;
use crate::sources::Who;
use ows_api::projects::project_get::{Dependency, Milestone, Participant, Plan};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}
fn some(values: &[&str]) -> Vec<String> {
    values.iter().map(|one| (*one).to_owned()).collect()
}
fn field(id: &str, kind: &str) -> Field {
    Field {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        ..Field::default()
    }
}
fn task(id: &str) -> Item {
    Item {
        kind: Kind::Task,
        id: id.into(),
        title: format!("Task {id}"),
        status: "open".into(),
        ..Item::default()
    }
}
fn line(id: &str, cells: &[(&str, &[&str])]) -> Line {
    let mut line = Line {
        task_id: id.into(),
        ..Line::default()
    };
    for (key, values) in cells {
        match *key {
            "stage" => line.stage = Some(values[0].into()),
            "priority" => line.priority = Some(values[0].into()),
            "parentTask" => line.parent_task = Some(values[0].into()),
            _ => line.values.push(Cell {
                field_id: (*key).into(),
                values: some(values),
            }),
        }
    }
    line
}
fn goal() -> Project {
    Project {
        owner_id: "ada".into(),
        participants: vec![Participant {
            user_id: "ada".into(),
            name: Some("Ada".into()),
            ..Participant::default()
        }],
        ..Project::default()
    }
}
fn said(id: &str) -> SharedString {
    id.to_owned().into()
}
fn model(goal: &Project, work: &Table, tasks: &[Item]) -> Model {
    let says = Says {
        word: &said,
        days: &|first, last| format!("{first}..{last}"),
    };
    Model::new(goal, work, tasks, &says, "ada", day("2026-03-11"))
}
fn table(fields: Vec<Field>, rows: Vec<Line>) -> Table {
    Table {
        fields,
        rows,
        ..initial(&said)
    }
}
fn ids(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

#[test]
fn a_cycle_begins_on_its_day() {
    let weeks = Field {
        cycle_days: Some(7),
        cycle_start: Some("2026-03-02".into()),
        ..field("c", "cycle")
    };
    assert_eq!(
        cycle_of(&weeks, day("2026-03-11"), 0),
        Some(day("2026-03-09"))
    );
    assert_eq!(
        cycle_of(&weeks, day("2026-03-01"), 0),
        Some(day("2026-02-23"))
    );
    assert_eq!(
        cycle_of(&weeks, day("2026-03-11"), 1),
        Some(day("2026-03-16"))
    );
    let months = Field {
        cycle_days: Some(0),
        ..field("c", "cycle")
    };
    assert_eq!(
        cycle_of(&months, day("2026-01-31"), 1),
        Some(day("2026-02-01"))
    );
    let model = model(
        &goal(),
        &table(vec![weeks], vec![line("a", &[("c", &["2025-01-06"])])]),
        &[task("a")],
    );
    let options = model.options("c").unwrap();
    assert_eq!(options.len(), 14);
    assert_eq!(options[0].id, "2025-01-06");
    let now = options.iter().find(|one| one.color == "blue").unwrap();
    assert_eq!(now.name, "current \u{b7} 2026-03-09..2026-03-15");
    assert_eq!(model.resolved("c", "@next"), "2026-03-16");
}

#[test]
fn what_is_reckoned_reads_the_cells_as_they_are() {
    let reckons =
        |id: &str, kind: &str, source: &str, operand: &str, operation: Option<&str>| Field {
            source_field: Some(source.into()),
            operand: Some(operand.into()),
            operation: operation.map(str::to_owned),
            ..field(id, kind)
        };
    let hours = Field {
        defaults: Some(some(&["2"])),
        ..field("hours", "number")
    };
    let fields = vec![
        hours,
        field("rate", "currency"),
        reckons("cost", "formula", "hours", "rate", Some("multiply")),
        reckons("ratio", "formula", "hours", "rate", Some("divide")),
        reckons("total", "rollup", "hours", "children", Some("sum")),
        reckons("above", "lookup", "hours", "parentTask", None),
    ];
    let rows = vec![
        line("a", &[("hours", &["1.5"]), ("rate", &["10"])]),
        line("b", &[("parentTask", &["a"]), ("rate", &["0"])]),
        line("c", &[("parentTask", &["a"]), ("hours", &["4"])]),
    ];
    let tasks = [
        task("a"),
        task("b"),
        Item {
            status: "done".into(),
            ..task("c")
        },
    ];
    let model = model(&goal(), &table(fields, rows), &tasks);
    let has = |at: usize, key: &str| model.values(&tasks[at], key);
    assert_eq!(has(0, "cost"), ["15"]);
    assert_eq!(has(0, "total"), ["6"]);
    assert_eq!(has(1, "above"), ["1.5"]);
    assert!(has(1, "ratio").is_empty() && has(2, "cost").is_empty() && has(1, "total").is_empty());
    assert_eq!(has(0, "children"), ["1/2"]);
    assert!(
        !model.can_parent("a", "b") && model.can_parent("c", "b") && !model.can_parent("a", "a")
    );
}

#[test]
fn a_view_finds_and_orders() {
    let rows = vec![
        line("c", &[("priority", &["low"])]),
        line("a", &[("priority", &["high"]), ("stage", &["review"])]),
    ];
    let mut tasks = ["a", "b", "c", "d"].map(task);
    tasks[0].assignee = Some(Who {
        id: "ada".into(),
        name: "Ada".into(),
        picture: None,
    });
    tasks[1].status = "done".into();
    tasks[2].due_date = Some("2026-03-13".into());
    tasks[3].overdue = true;
    let model = model(&goal(), &table(vec![], rows), &tasks);
    let found = |view: &View| ids(&model.sorted(&tasks, view)).join("");
    let base = empty_view("list");
    // Those somebody moved come first, then the others, and what is done after them.
    assert_eq!(found(&base), "cadb");
    let by = |field: &str, desc: bool| View {
        sorts: vec![Sort {
            field: field.into(),
            desc,
        }],
        ..base.clone()
    };
    assert_eq!(found(&by("priority", false)), "acdb");
    assert_eq!(found(&by("priority", true)), "cadb");
    let with = |field: &str, op: &str, value: &str| Filter {
        field: field.into(),
        op: op.into(),
        value: value.into(),
    };
    let view = |any: bool, filters: Vec<Filter>| View {
        any,
        filters,
        ..base.clone()
    };
    assert_eq!(found(&view(false, vec![with("owner", "is", "@me")])), "a");
    assert_eq!(
        found(&view(false, vec![with("stage", "is", PLANNED)])),
        "cdb"
    );
    assert_eq!(found(&view(false, vec![with("due", "inWeek", "")])), "c");
    assert_eq!(found(&view(false, vec![with("state", "is", "late")])), "d");
    assert_eq!(
        found(&view(
            true,
            vec![with("state", "is", "late"), with("owner", "filled", "")]
        )),
        "ad"
    );
    assert_eq!(
        found(&view(false, vec![with("priority", "before", "low")])),
        "a"
    );
    assert_eq!(
        found(&view(false, vec![with("title", "contains", "TASK A")])),
        "a"
    );
    assert_eq!(
        found(&View {
            scope: "open".into(),
            ..base.clone()
        }),
        "cad"
    );
    assert_eq!(
        found(&View {
            query: " task b ".into(),
            ..base.clone()
        }),
        "b"
    );
}

#[test]
fn an_edit_keeps_the_place_and_a_move_changes_it() {
    let work = table(vec![], vec![line("a", &[]), line("b", &[]), line("x", &[])]);
    let shown = some(&["a", "b", "c"]);
    let order = |work: &Table| {
        work.rows
            .iter()
            .map(|line| line.task_id.clone())
            .collect::<String>()
    };
    let edited = change_rows(
        &work,
        &shown,
        &some(&["c"]),
        "stage",
        &some(&["active"]),
        &Put::Stay,
    );
    assert_eq!(order(&edited), "abcx");
    assert_eq!(edited.rows[2].stage.as_deref(), Some("active"));
    let moved = change_rows(
        &edited,
        &shown,
        &some(&["c"]),
        "",
        &[],
        &Put::Before("a".into()),
    );
    assert_eq!(order(&moved), "cabx");
    assert_eq!(moved.rows[0].stage.as_deref(), Some("active"));
    let last = change_rows(
        &moved,
        &shown,
        &some(&["a", "b"]),
        "f",
        &some(&["1"]),
        &Put::Last,
    );
    assert_eq!(order(&last), "cxab");
    assert_eq!(stored(last.rows.last(), "f"), ["1"]);
    assert!(stored(last.rows.last(), "stage").is_empty());
}

#[test]
fn groups_are_there_where_a_task_can_go() {
    let model = model(
        &goal(),
        &table(vec![], vec![line("a", &[("stage", &["review"])])]),
        &[task("a"), task("b")],
    );
    let tasks = [task("a"), task("b")];
    let of = |by: &str, hidden: &[String], board: bool| {
        let groups = model.groups(&tasks, by, hidden, board, "none".into());
        groups
            .iter()
            .map(|one| format!("{}{}", one.id, one.items.len()))
            .collect::<Vec<_>>()
    };
    assert_eq!(of("stage", &[], false), ["planned1", "review1"]);
    assert_eq!(
        of("stage", &some(&["ready"]), true),
        ["planned1", "active0", "review1"]
    );
    assert_eq!(of("priority", &[], true), ["2", "high0", "medium0", "low0"]);
    assert_eq!(of("owner", &[], true), ["2", "ada0"]);
    assert_eq!(of("state", &[], true), ["open2", "done0"]);
}

#[test]
fn subtasks_stand_under_their_task() {
    let rows = vec![
        line("b", &[("parentTask", &["a"])]),
        line("c", &[("parentTask", &["b"])]),
        line("e", &[("parentTask", &["gone"])]),
    ];
    let tasks = ["c", "a", "e", "b"].map(task);
    let model = model(&goal(), &table(vec![], rows), &tasks);
    let of = |folded: &[&str], by: &str| {
        let folded = folded.iter().map(|one| (*one).to_owned()).collect();
        let lines = outline(&model, &tasks, &[0, 1, 2, 3], by, &folded);
        lines
            .iter()
            .map(|one| format!("{}{}", tasks[one.item].id, one.depth))
            .collect::<String>()
    };
    assert_eq!(of(&[], ""), "a0b1c2e0");
    assert_eq!(of(&["b"], ""), "a0b1e0");
    assert_eq!(of(&[], "parentTask"), "c0a0e0b0");
}

#[test]
fn what_waits_and_what_is_marked() {
    let plan = Plan {
        dependencies: vec![
            Dependency {
                before: "a".into(),
                after: "b".into(),
            },
            Dependency {
                before: "c".into(),
                after: "a".into(),
            },
        ],
        milestones: vec![Milestone {
            id: "m".into(),
            title: "Launch".into(),
            task_ids: some(&["a"]),
            ..Milestone::default()
        }],
        ..Plan::default()
    };
    let goal = Project {
        plan: Some(plan),
        ..goal()
    };
    let tasks = [
        task("a"),
        task("b"),
        Item {
            status: "done".into(),
            ..task("c")
        },
    ];
    let model = model(&goal, &table(vec![], vec![]), &tasks);
    assert_eq!(model.values(&tasks[1], "blocked"), ["yes"]);
    assert_eq!(model.values(&tasks[0], "blocked"), ["no"]);
    assert_eq!(model.text(&tasks[0], "milestone"), "Launch");
}

#[test]
fn columns_stay_first_and_a_view_forgets_a_field() {
    let columns = ["a", "b", "c", "d"].map(column);
    let frozen = freeze(&columns, 2);
    assert_eq!(
        frozen.iter().filter(|one| one.pinned == Some(true)).count(),
        2
    );
    let moved = move_column(&frozen, 3, 0);
    assert_eq!(
        moved
            .iter()
            .map(|one| one.field.as_str())
            .collect::<String>(),
        "dabc"
    );
    assert_eq!(
        moved
            .iter()
            .map(|one| one.pinned.is_some())
            .collect::<Vec<_>>(),
        [true, true, false, false]
    );
    let view = View {
        group: "b".into(),
        hidden: some(&["x"]),
        measure: Some("b".into()),
        aggregate: Some("sum".into()),
        columns: moved,
        sorts: vec![Sort {
            field: "b".into(),
            desc: true,
        }],
        ..View::default()
    };
    let left = without_field(&view, "b");
    assert!(left.group.is_empty() && left.hidden.is_empty() && left.sorts.is_empty());
    assert_eq!((left.columns.len(), left.aggregate), (3, None));
    let wide = |field: &Field| width_of(&column("x"), Some(field)) as i64;
    assert_eq!(
        [
            wide(&field("x", "range")),
            wide(&field("x", "text")),
            wide(&field("x", "formula"))
        ],
        [206, 152, 112]
    );
}

#[test]
fn numbers_in_names_count() {
    assert!(in_words("Task 2", "task 10").is_lt());
    assert!(in_words("b", "A").is_gt() && in_words("same", "SAME").is_eq());
    assert!(in_words("v007", "v7").is_eq() && in_words("a", "ab").is_lt());
}

#[test]
fn list_sections_keep_the_full_path_even_with_the_same_child_value() {
    let tasks = [task("a"), task("b"), task("c")];
    let model = model(
        &goal(),
        &table(
            vec![field("check", "checkbox")],
            vec![
                line("a", &[("stage", &["review"]), ("check", &["0"])]),
                line("b", &[("check", &["0"])]),
                line("c", &[("check", &["1"])]),
            ],
        ),
        &tasks,
    );
    let mut view = empty_view("list");
    set_levels(&mut view, some(&["stage", "check", "priority"]));
    let sections =
        |closed: &HashSet<String>| model.list_groups(&tasks, &view, closed, "missing".into());
    let all = sections(&HashSet::new());
    let leaves = all.iter().filter(|g| g.path.len() == 3).collect::<Vec<_>>();
    assert_eq!(leaves.len(), 3);
    let unchecked = all.iter().filter(|g| g.id == "0").collect::<Vec<_>>();
    assert_eq!(unchecked.len(), 2);
    assert_ne!(unchecked[0].key, unchecked[1].key);
    let closed = sections(&HashSet::from([unchecked[0].key.clone()]));
    assert_eq!(closed.len(), all.len() - 1);
    assert!(closed.iter().any(|g| g.key == unchecked[1].key));
    view.hidden.push("review".into());
    let visible = model.list_groups(&tasks, &view, &HashSet::new(), "missing".into());
    assert!(visible.iter().all(|g| !g.items.contains(&0)));
}

#[test]
fn web_view_round_trips_and_promotes_the_next_level_when_a_field_is_removed() {
    let mut view = empty_view("list");
    set_levels(
        &mut view,
        some(&[
            "custom",
            "stage",
            "priority",
            "owner",
            "state",
            "parentTask",
        ]),
    );
    let mut json = serde_json::to_value(&view).unwrap();
    json["columnNames"] =
        serde_json::json!([{"field":"custom","name":"Area"},{"field":"owner","name":"Lead"}]);
    json["hidden"] = serde_json::json!(["x"]);
    let from_web: View = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&from_web).unwrap(), json);
    assert_eq!(levels(&from_web).len(), MAX_LEVELS);
    let next = without_field(&from_web, "custom");
    assert_eq!(
        levels(&next),
        some(&["stage", "priority", "owner", "state"])
    );
    assert!(next.hidden.is_empty());
    assert_eq!(next.column_names.unwrap()[0].name, "Lead");
}
