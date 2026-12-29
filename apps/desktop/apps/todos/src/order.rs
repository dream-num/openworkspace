//! In which order a list shows its to-dos, where one goes that is moved in it, and what of this is kept.

use ows_api::todos::item_list::Item;
use ows_ui::Workspace;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

/// The order somebody chose for a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// The places the to-dos were put in.
    Own,
    Date,
    Starred,
    Title,
}
impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Own, Sort::Date, Sort::Starred, Sort::Title];

    /// Its name, as the page keeps it too.
    pub fn name(self) -> &'static str {
        match self {
            Sort::Own => "order",
            Sort::Date => "date",
            Sort::Starred => "starred",
            Sort::Title => "title",
        }
    }
    fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sort| sort.name() == name)
    }

    fn compare(self, one: &Item, other: &Item) -> Ordering {
        let when = |item: &Item| match &item.due {
            Some(due) => due.at.clone().unwrap_or_else(|| due.date.clone()),
            None => "9999-12-31".to_owned(),
        };
        let first = match self {
            Sort::Own => Ordering::Equal,
            Sort::Date => when(one).cmp(&when(other)),
            Sort::Starred => other.starred.cmp(&one.starred),
            Sort::Title => one.title.to_lowercase().cmp(&other.title.to_lowercase()),
        };
        first.then(one.position.total_cmp(&other.position))
    }
}

/// Puts to-dos in the order. `own` is the list whose places count: what the person's own list shows out of the lists of
/// spaces and projects has places there, and stands after what is in the list itself.
pub fn sort(items: &mut [&Item], sort: Sort, own: Option<&str>) {
    items.sort_by(|one, other| {
        let elsewhere = |item: &Item| own.is_some_and(|own| item.list != own);
        let apart = match sort {
            Sort::Own => elsewhere(one).cmp(&elsewhere(other)),
            _ => Ordering::Equal,
        };
        apart.then_with(|| sort.compare(one, other))
    });
}

/// The position between two others, as `positionBetween` of the page.
pub fn between(before: Option<f64>, after: Option<f64>) -> f64 {
    match (before, after) {
        (None, None) => 0.,
        (None, Some(after)) => after - 1.,
        (Some(before), None) => before + 1.,
        (Some(before), Some(after)) => f64::midpoint(before, after),
    }
}
/// The position of the to-do that is put before the one at `onto`, or at the end. `order` is what the list shows in the
/// order of its places. None where it stands there already.
pub fn put(order: &[(String, f64)], id: &str, onto: usize) -> Option<f64> {
    let from = order.iter().position(|(one, _)| one == id)?;
    // It leaves its own place first.
    let to = if onto > from { onto - 1 } else { onto };
    if to == from {
        return None;
    }
    let others: Vec<_> = order.iter().filter(|(one, _)| one != id).collect();
    let at = |at: Option<usize>| Some(others.get(at?)?.1);
    Some(between(at(to.checked_sub(1)), at(Some(to))))
}
/// The position of the to-do that is moved up or down by one.
pub fn step(order: &[(String, f64)], id: &str, down: bool) -> Option<f64> {
    let from = order.iter().position(|(one, _)| one == id)?;
    match down {
        true if from + 1 < order.len() => put(order, id, from + 2),
        false => put(order, id, from.checked_sub(1)?),
        true => None,
    }
}

/// What the person chose for the lists, kept on this computer: those that "All tasks" leaves out, and in which order each
/// one shows its to-dos.
pub struct Kept {
    hidden: BTreeSet<String>,
    sorts: BTreeMap<String, String>,
}
impl Kept {
    pub fn read(cx: &gpui::App) -> Self {
        let here = Workspace::of(cx);
        let (hidden, sorts) = Self::names(here);
        Self {
            hidden: here.store.choice(&hidden).unwrap_or_default(),
            sorts: here.store.choice(&sorts).unwrap_or_default(),
        }
    }
    fn names(here: &Workspace) -> (String, String) {
        let account = here.account();
        (
            format!("todos hidden {account}"),
            format!("todos sort {account}"),
        )
    }

    pub fn is_hidden(&self, list: &str) -> bool {
        self.hidden.contains(list)
    }
    pub fn hide(&mut self, list: &str, hidden: bool, cx: &gpui::App) {
        if hidden {
            self.hidden.insert(list.to_owned());
        } else {
            self.hidden.remove(list);
        }
        let here = Workspace::of(cx);
        here.store.choose(&Self::names(here).0, &self.hidden);
    }
    /// `usual` is the order while none was chosen.
    pub fn sort(&self, place: &str, usual: Sort) -> Sort {
        let chosen = self.sorts.get(place).and_then(|name| Sort::of(name));
        chosen.unwrap_or(usual)
    }
    pub fn choose(&mut self, place: &str, sort: Sort, cx: &gpui::App) {
        self.sorts.insert(place.to_owned(), sort.name().to_owned());
        let here = Workspace::of(cx);
        here.store.choose(&Self::names(here).1, &self.sorts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::tests::item;
    use serde_json::json;

    fn titles(of: &[Item], order: Sort, own: Option<&str>) -> Vec<String> {
        let mut items: Vec<_> = of.iter().collect();
        sort(&mut items, order, own);
        items.iter().map(|item| item.title.clone()).collect()
    }

    #[test]
    fn each_order_falls_back_to_the_places() {
        let of = [
            item(json!({"title": "b", "position": 3, "due": {"date": "2026-12-24"}})),
            item(json!({"title": "C", "position": 2, "due": null, "starred": true})),
            item(json!({"title": "a", "position": 1, "due": null})),
        ];
        assert_eq!(titles(&of, Sort::Own, None), ["a", "C", "b"]);
        assert_eq!(titles(&of, Sort::Date, None), ["b", "a", "C"]);
        assert_eq!(titles(&of, Sort::Starred, None), ["C", "a", "b"]);
        assert_eq!(titles(&of, Sort::Title, None), ["a", "b", "C"]);
    }

    #[test]
    fn what_is_elsewhere_stands_after_the_lists_own() {
        let of = [
            item(json!({"title": "there", "position": 0, "list": "project:launch"})),
            item(json!({"title": "here", "position": 5})),
        ];
        assert_eq!(titles(&of, Sort::Own, Some("mine")), ["here", "there"]);
        assert_eq!(titles(&of, Sort::Title, Some("mine")), ["here", "there"]);
        assert_eq!(titles(&of, Sort::Own, None), ["there", "here"]);
    }

    #[test]
    fn a_to_do_is_put_between_its_neighbors() {
        let order: Vec<_> = [("a", 1.), ("b", 2.), ("c", 4.)]
            .map(|(id, at)| (id.to_owned(), at))
            .into();
        // Before the first, between two, at the end.
        assert_eq!(put(&order, "c", 0), Some(0.));
        assert_eq!(put(&order, "a", 2), Some(3.));
        assert_eq!(put(&order, "a", 3), Some(5.));
        assert_eq!(put(&order, "c", 1), Some(1.5));
        // Before itself, and before the one that follows, is where it is.
        assert_eq!(put(&order, "b", 1), None);
        assert_eq!(put(&order, "b", 2), None);
        assert_eq!(put(&order, "x", 0), None);

        assert_eq!(step(&order, "b", false), Some(0.));
        assert_eq!(step(&order, "b", true), Some(5.));
        assert_eq!(step(&order, "a", true), Some(3.));
        assert_eq!(step(&order, "a", false), None);
        assert_eq!(step(&order, "c", true), None);
    }
}
