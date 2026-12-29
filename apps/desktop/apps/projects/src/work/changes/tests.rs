use super::*;
use crate::work::model::{Field, Line, Model, Says};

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
fn parts() -> (Model, Vec<Item>) {
    let item = |id: &str, kind: Kind| Item {
        kind,
        id: id.into(),
        title: id.to_uppercase(),
        ..Item::default()
    };
    let items = vec![
        item("a", Kind::Task),
        item("b", Kind::Task),
        item("e", Kind::Event),
    ];
    let said = |id: &str| SharedString::from(id.to_owned());
    let table = Table {
        fields: vec![
            field("n", "number"),
            field("r", "relation"),
            field("f", "formula"),
        ],
        rows: vec![Line {
            task_id: "b".into(),
            parent_task: Some("a".into()),
            ..Line::default()
        }],
        ..model::initial(&said)
    };
    let says = Says {
        word: &said,
        days: &|_, _| String::new(),
    };
    let today = "2026-03-11".parse().unwrap();
    let model = Model::new(&Project::default(), &table, &items, &says, "", today);
    (model, items)
}

#[test]
fn a_copy_fills_what_it_fits_into() {
    let (model, items) = parts();
    let fields = some(&["n", "stage", "parentTask", "r", "f"]);
    let paste = |text: &str, from: (usize, usize), to: (usize, usize)| {
        pasted(&model, &items, &fields, text, &[Area::of(from, to)])
    };
    let filled = paste("5", (0, 0), (1, 0)).unwrap();
    assert_eq!(filled.len(), 2);
    assert_eq!(filled[1].task, "b");
    assert_eq!(filled[1].values, ["5"]);
    let two = paste("1\tactive\n2\treview", (0, 0), (0, 0)).unwrap();
    assert_eq!(two.len(), 4);
    assert_eq!(
        (two[3].field.as_str(), &two[3].values),
        ("stage", &some(&["review"]))
    );
    // A name is as good as an id, and an empty cell empties.
    assert_eq!(paste("", (0, 1), (0, 1)).unwrap()[0].values, some(&[]));
    assert_eq!(paste("x", (0, 0), (0, 0)), Err(Refusal::Cell(1, 1)));
    assert_eq!(paste("1\t2\n3", (0, 0), (0, 0)), Err(Refusal::Cell(2, 2)));
    assert_eq!(paste("1\n2", (0, 0), (2, 0)), Err(Refusal::Shape));
}

#[test]
fn a_copy_never_goes_where_it_must_not() {
    let (model, items) = parts();
    let fields = some(&["n", "stage", "parentTask", "r", "f"]);
    let one =
        |text: &str, at: (usize, usize)| pasted(&model, &items, &fields, text, &[Area::one(at)]);
    // An event has no cells, a task does not stand under what stands under it, and nothing is related to itself.
    assert_eq!(one("5", (2, 0)), Err(Refusal::Cell(1, 1)));
    assert_eq!(one("b", (0, 2)), Err(Refusal::Cell(1, 1)));
    assert_eq!(one("a", (0, 3)), Err(Refusal::Cell(1, 1)));
    assert!(one("b", (0, 3)).is_ok());
    assert_eq!(one("5", (0, 4)), Err(Refusal::Cell(1, 1)));
    let twice = [Area::one((0, 0)), Area::one((0, 0))];
    let twice = pasted(&model, &items, &fields, "5", &twice);
    assert_eq!(twice, Err(Refusal::Cell(1, 1)));
    let many = [Area::of((0, 0), (500, 0))];
    assert_eq!(
        pasted(&model, &items, &fields, "5", &many),
        Err(Refusal::TooMany)
    );
}
