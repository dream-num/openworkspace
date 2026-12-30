//! Keep the primary group compatible with older views and boards. Nested list headings
//! partition the existing row indices, without copying tasks or constructing empty groups.

use super::{Group, Item, Model, SharedString, View};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAX_LEVELS: usize = 5;

pub fn levels(view: &View) -> Vec<String> {
    if view.group.is_empty() {
        return vec![];
    }
    std::iter::once(&view.group)
        .chain(view.subgroups.iter().flatten())
        .take(MAX_LEVELS)
        .cloned()
        .collect()
}

pub fn set_levels(view: &mut View, fields: Vec<String>) {
    let mut fields = fields.into_iter().take(MAX_LEVELS);
    let first = fields.next().unwrap_or_default();
    if first != view.group {
        view.hidden.clear();
    }
    view.group = first;
    let rest: Vec<_> = fields.collect();
    view.subgroups = (!rest.is_empty()).then_some(rest);
    if view.swimlane.as_ref() == Some(&view.group) {
        view.swimlane = None;
    }
}

impl Model {
    pub fn list_groups(
        &self,
        items: &[Item],
        view: &View,
        folded: &HashSet<String>,
        other: SharedString,
    ) -> Vec<Group> {
        let fields = levels(view);
        let root = Group {
            items: (0..items.len()).collect(),
            ..Group::default()
        };
        if fields.is_empty() {
            return vec![root];
        }
        // Index choices only once per level. Parent tasks may have one option per record.
        let indices: Vec<HashMap<_, _>> = fields
            .iter()
            .map(|field| {
                self.options(field)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, option)| (option.id.as_str(), i + 1))
                    .collect()
            })
            .collect();
        let mut sections = Vec::new();
        let mut pending = vec![root];
        while let Some(parent) = pending.pop() {
            let depth = parent.path.len();
            if depth < fields.len() && (depth == 0 || !folded.contains(&parent.key)) {
                let field = &fields[depth];
                let mut buckets = BTreeMap::<usize, Vec<usize>>::new();
                for &row in &parent.items {
                    let id = self.values(&items[row], field).into_iter().next();
                    let index = id
                        .and_then(|id| indices[depth].get(id.as_str()))
                        .copied()
                        .unwrap_or_default();
                    buckets.entry(index).or_default().push(row);
                }
                for (index, rows) in buckets.into_iter().rev() {
                    let option = index
                        .checked_sub(1)
                        .and_then(|i| self.options(field)?.get(i));
                    let id = option.map(|v| v.id.clone()).unwrap_or_default();
                    if depth == 0 && view.hidden.contains(&id) {
                        continue;
                    }
                    let mut path = parent.path.clone();
                    path.push((field.clone(), id.clone()));
                    pending.push(Group {
                        key: serde_json::to_string(&path)
                            .expect("group paths contain only strings"),
                        path,
                        id,
                        name: option.map_or_else(|| other.clone(), |v| v.name.clone().into()),
                        color: option.map_or_else(|| "slate".into(), |v| v.color.clone()),
                        items: rows,
                    });
                }
            }
            if depth > 0 {
                sections.push(parent);
            }
        }
        sections
    }
}
