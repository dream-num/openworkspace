use super::*;
use crate::{
    sources::Kind,
    work::{
        model::{Line as Kept, Says, Table, empty_view},
        table::Spot,
    },
};

fn task(id: &str) -> Item {
    Item {
        kind: Kind::Task,
        id: id.into(),
        title: id.into(),
        status: "open".into(),
        ..Item::default()
    }
}
fn under(id: &str, parent: &str) -> Kept {
    Kept {
        task_id: id.into(),
        parent_task: Some(parent.into()),
        ..Kept::default()
    }
}
fn model(items: &[Item], rows: Vec<Kept>) -> Model {
    let table = Table {
        rows,
        ..Table::default()
    };
    let says = Says {
        word: &|id| id.to_owned().into(),
        days: &|_, _| String::new(),
    };
    let today = "2026-12-29".parse().unwrap();
    Model::new(&Default::default(), &table, items, &says, "ada", today)
}
fn columns(pinned: usize) -> Vec<Column> {
    let all = ["owner", "due", "state", "priority", "stage"].into_iter();
    let all = all.enumerate().map(|(at, field)| Column {
        field: field.into(),
        pinned: (at < pinned).then_some(true),
        ..Column::default()
    });
    all.collect()
}

#[test]
fn the_title_takes_the_room_that_is_left() {
    let model = model(&[], vec![]);
    let wide = Columns::new(&columns(0), &model, true, 1600.);
    // 184 + 212 + 128 + 128 + 144, and 40 for the column that adds one.
    assert_eq!(wide.edges[0], 1600. - 836.);
    assert_eq!(wide.total, 1600.);
    assert!(!wide.is_divided);
    let close = Columns::new(&columns(0), &model, true, 900.);
    assert_eq!((close.edges[0], close.total), (296., 1132.));
    assert!(close.is_divided);
}
#[test]
fn a_narrow_window_lets_go_of_columns_that_would_stay() {
    let model = model(&[], vec![]);
    let of = |room: f32| Columns::new(&columns(3), &model, false, room);
    assert_eq!((of(1700.).limit, of(1700.).frozen), (5, 3));
    // Beside what stays, 200 are left to scroll in.
    assert_eq!((of(900.).limit, of(900.).frozen), (2, 2));
    assert_eq!(of(900.).boundary(), 296. + 184. + 212.);
    assert_eq!((of(700.).limit, of(700.).frozen), (0, 0));
    assert_eq!(of(700.).boundary(), 0.);
}
#[test]
fn a_place_on_the_screen_finds_its_column() {
    let model = model(&[], vec![]);
    let columns = Columns::new(&columns(1), &model, true, 900.);
    assert_eq!(columns.at(100., 0.), None);
    assert_eq!(columns.at(300., 0.), Some(0));
    // The first stays, and the others went 220 to the left.
    assert_eq!(columns.at(300., 220.), Some(0));
    assert_eq!(columns.at(490., 220.), Some(2));
    assert_eq!(columns.left(0, 220.), 296.);
    assert_eq!(columns.left(1, 220.), 260.);
    assert_eq!(columns.at(5000., 0.), None);
}
#[test]
fn the_edge_goes_to_the_nearest_column() {
    let model = model(&[], vec![]);
    let columns = Columns::new(&columns(0), &model, true, 1100.);
    assert_eq!(columns.frozen_at(300.), 0);
    assert_eq!(columns.frozen_at(296. + 93.), 1);
    assert_eq!(columns.frozen_at(296. + 184. + 107.), 2);
}

/// The lines of one list, with what each is and how high it is.
fn lay(items: &[Item], rows: Vec<Kept>, folded: &[&str], writes: Option<&Spot>) -> Lines {
    let model = model(items, rows);
    let groups = [Group {
        id: String::new(),
        name: "".into(),
        color: String::new(),
        items: (0..items.len()).collect(),
        ..Group::default()
    }];
    let folded = folded.iter().map(|id| (*id).to_owned()).collect();
    Lines::new(&Asks {
        model: &model,
        items: &model.sorted(items, &empty_view("list")),
        by: "",
        depth: 0,
        groups: &groups,
        closed: &HashSet::new(),
        folded: &folded,
        writes,
        adds: &|_| true,
        is_compact: false,
        is_narrow: false,
    })
}
#[test]
fn a_task_stands_under_the_one_it_belongs_to() {
    let items = ["a", "b", "c"].map(task);
    let lines = lay(&items, vec![under("c", "a")], &[], None);
    assert!(lines.is_tree);
    assert_eq!(lines.rows.len(), 3);
    assert_eq!(lines.high, 3. * 40. + 36.);
    assert_eq!(lines.at(0.), Some(0));
    assert_eq!(lines.at(119.), Some(2));
    assert_eq!(lines.at(121.), Some(3));
    assert_eq!(lines.at(500.), None);
    let closed = lay(&items, vec![under("c", "a")], &["a"], None);
    assert_eq!(closed.rows.len(), 2);
}
#[test]
fn a_line_that_is_written_in_makes_room() {
    let items = ["a", "b"].map(task);
    let spot = Spot::Under("a".into());
    let lines = lay(&items, vec![], &[], Some(&spot));
    assert_eq!(lines.lines[1].what, What::Under("a".into()));
    assert_eq!(lines.lines[2].top, 40. + 46.);
}
#[test]
fn large_lists_keep_the_add_row_compact() {
    let items = (0..60).map(|at| task(&format!("t{at:02}")));
    let lines = lay(&items.collect::<Vec<_>>(), vec![], &[], None);
    assert_eq!(lines.high, 60. * 40. + 36.);
}

#[test]
fn a_manual_resize_moves_the_separator_even_on_a_wide_screen() {
    let model = model(&[], vec![]);
    let mut changed = columns(0);
    let start = Columns::new(&changed, &model, true, 1800.);
    changed[0].width = Some(284);
    let wide = Columns::new(&changed, &model, true, 1800.);
    assert_eq!(wide.edges[0], start.edges[0]);
    assert_eq!(wide.edges[1], start.edges[1] + 100.);
    assert_eq!(wide.total, 1900.);
    assert!(wide.is_divided);
}

#[test]
fn a_wide_table_paints_only_the_columns_around_the_viewport() {
    let model = model(&[], vec![]);
    let mut many = columns(1);
    many.extend((0..100).map(|at| super::super::model::column(&format!("field{at}"))));
    let wide = Columns::new(&many, &model, true, 920.);
    let start = wide.visible(0., 920.);
    assert_eq!(start.start, wide.frozen);
    let end = wide.visible(wide.total - 920., 920.);
    assert_eq!(end.end, many.len());
    assert!(start.end < end.start && end.len() < 10);
}

#[test]
fn nested_headings_have_no_duplicate_rows_and_paste_stays_in_one_leaf() {
    let tasks = [task("a"), task("b"), task("c")];
    let model = model(
        &tasks,
        vec![Kept {
            task_id: "a".into(),
            priority: Some("high".into()),
            ..Kept::default()
        }],
    );
    let mut view = empty_view("list");
    super::super::model::set_levels(&mut view, vec!["priority".into(), "state".into()]);
    let folded = HashSet::new();
    let groups = model.list_groups(&tasks, &view, &folded, "none".into());
    let build = |closed: &HashSet<String>| {
        Lines::new(&Asks {
            model: &model,
            items: &tasks,
            by: "priority",
            depth: 2,
            groups: &groups,
            closed,
            folded: &folded,
            writes: None,
            adds: &|_| true,
            is_compact: false,
            is_narrow: false,
        })
    };
    let layout = build(&folded);
    assert_eq!(layout.rows.len(), 3);
    assert_eq!(
        layout
            .lines
            .iter()
            .filter(|line| line.what == What::Add)
            .count(),
        2
    );
    let area = super::super::Area::one((0, 0));
    assert!(layout.in_group(&[area], 2));
    assert!(!layout.in_group(&[area], 3));
    assert!(!layout.in_group(&[area, super::super::Area::one((2, 0))], 1));
    assert_eq!(layout.at(layout.lines[5].top - 1.), None);
    let closed = build(&HashSet::from([groups[1].key.clone()]));
    assert_eq!(closed.rows.len(), 1);
}
