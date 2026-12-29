//! Where everything stands in the table: how wide the columns are and which of them stay in place, and which line
//! begins where. The page's side is `useColumnLayout` and `useWorkRows`.

use std::collections::HashSet;

use crate::{
    sources::Item,
    work::{
        cells::is_right,
        model::{Column, Group, Model, Stands, outline, width_of},
    },
};

pub const HEAD: f32 = 38.;
/// The narrowest title of a list without tasks under tasks, and with them.
const TITLE: f32 = 296.;
const TITLE_WITH_TREE: f32 = 340.;
/// Up to this room there is only space for the title to stay.
pub const NARROW: f32 = 720.;
/// What has to be left of the room beside the columns that stay.
const LEFT: f32 = 200.;
/// The column that adds a field.
pub const PLUS: f32 = 40.;
/// A line in which a task is written.
const MAKING: f32 = 46.;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    pub keys: Vec<String>,
    pub widths: Vec<f32>,
    /// Which of them hold numbers, and stand at their right edge.
    pub right: Vec<bool>,
    /// Where the title ends, and then each of the columns.
    pub edges: Vec<f32>,
    pub total: f32,
    /// The most columns that can stay in place in this room, and how many do.
    pub limit: usize,
    pub frozen: usize,
    pub is_wide: bool,
    /// The edge of what stays is drawn: there is something to scroll beside it, or somebody chose it.
    pub is_divided: bool,
}
impl Columns {
    pub fn new(columns: &[Column], model: &Model, can_edit: bool, room: f32) -> Self {
        let widths = columns
            .iter()
            .map(|one| width_of(one, model.field(&one.field)))
            .collect::<Vec<_>>();
        let is_wide = room > NARROW;
        let least = match model.progress.is_empty() {
            true => TITLE,
            false => TITLE_WITH_TREE,
        };
        // Size against the original tracks so a wider column never borrows space from the title.
        let natural = columns
            .iter()
            .map(|one| width_of(&super::model::column(&one.field), model.field(&one.field)))
            .sum::<f32>()
            + if can_edit { PLUS } else { 0. };
        let fields = widths.iter().sum::<f32>() + if can_edit { PLUS } else { 0. };
        let title = least.max(room - natural.max(LEFT));
        let mut edges = vec![title];
        for width in &widths {
            edges.push(edges[edges.len() - 1] + width);
        }
        // A narrower window can let go of columns for a while, without another view for the others who read it.
        let scrolls = title + fields > room;
        let mut limit = if is_wide { columns.len() } else { 0 };
        while scrolls && limit > 0 && edges[limit] > room - LEFT {
            limit -= 1;
        }
        let pinned = columns.iter().filter(|one| one.pinned == Some(true));
        let frozen = limit.min(pinned.count());
        Self {
            keys: columns.iter().map(|one| one.field.clone()).collect(),
            right: columns
                .iter()
                .map(|one| is_right(model, &one.field))
                .collect(),
            total: title + fields,
            is_divided: is_wide && (scrolls || frozen > 0),
            widths,
            edges,
            limit,
            frozen,
            is_wide,
        }
    }
    /// Keep frozen cells mounted separately. Overscan either edge during horizontal scrolling.
    pub fn visible(&self, left: f32, room: f32) -> std::ops::Range<usize> {
        let start = self.edges[1..]
            .partition_point(|edge| *edge < left + self.boundary() - 200.)
            .max(self.frozen);
        let end = self.edges[..self.keys.len()].partition_point(|edge| *edge <= left + room + 200.);
        start..end.max(start)
    }
    /// The width of what stays while the rest scrolls.
    pub fn boundary(&self) -> f32 {
        match self.is_wide {
            true => self.edges.get(self.frozen).copied().unwrap_or_default(),
            false => 0.,
        }
    }
    /// Where a column begins on the screen, with `scrolled` of the table gone at its left.
    pub fn left(&self, column: usize, scrolled: f32) -> f32 {
        let left = self.edges[column];
        match column < self.frozen {
            true => left,
            false => left - scrolled,
        }
    }
    /// The column at a place of the screen. None over the title and behind the last one.
    pub fn at(&self, x: f32, scrolled: f32) -> Option<usize> {
        let x = if x < self.boundary() { x } else { x + scrolled };
        let column = self.edges.iter().take_while(|edge| x >= **edge).count();
        (column > 0 && column < self.edges.len()).then(|| column - 1)
    }
    /// How many columns would stay if their edge were let go of here.
    pub fn frozen_at(&self, x: f32) -> usize {
        let middle = |next: usize| (self.edges[next] + self.edges[next + 1]) / 2.;
        (0..self.limit)
            .take_while(|next| x >= middle(*next))
            .count()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Heading,
    /// A task or an event, and which row of all it is.
    Row {
        stands: Stands,
        row: usize,
    },
    /// Where a task under another one is written.
    Under(String),
    /// Where a task is added to the group.
    Add,
}
#[derive(Clone, Debug)]
pub struct Line {
    pub group: usize,
    pub what: What,
    pub top: f32,
    pub high: f32,
}

/// What there is to know of a table before its lines are laid out.
pub struct Asks<'a> {
    pub model: &'a Model,
    pub items: &'a [Item],
    pub depth: usize,
    pub by: &'a str,
    pub groups: &'a [Group],
    /// The groups that are closed, and the tasks whose own tasks are.
    pub closed: &'a HashSet<String>,
    pub folded: &'a HashSet<String>,
    /// Where a task is being written: in a group, or under a task.
    pub writes: Option<&'a super::Spot>,
    /// Whether tasks can be added to a group.
    pub adds: &'a dyn Fn(&Group) -> bool,
    pub is_compact: bool,
    pub is_narrow: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Lines {
    pub lines: Vec<Line>,
    /// Which line and which item each row is.
    pub rows: Vec<(usize, usize)>,
    /// Some tasks have others under them.
    pub is_tree: bool,
    pub high: f32,
}
impl Lines {
    pub fn new(asks: &Asks) -> Self {
        let mut whats = vec![];
        let mut row = 0;
        for (at, group) in asks.groups.iter().enumerate() {
            let is_closed = !asks.by.is_empty() && asks.closed.contains(&group.key);
            if !asks.by.is_empty() {
                whats.push((at, What::Heading));
            }
            if is_closed || group.path.len() != asks.depth {
                continue;
            }
            for stands in outline(asks.model, asks.items, &group.items, asks.by, asks.folded) {
                let id = &asks.items[stands.item].id;
                let under = matches!(asks.writes, Some(super::Spot::Under(one)) if one == id);
                let id = id.clone();
                whats.push((at, What::Row { stands, row }));
                row += 1;
                if under {
                    whats.push((at, What::Under(id)));
                }
            }
            if (asks.adds)(group) && (!asks.by.is_empty() || !asks.items.is_empty()) {
                whats.push((at, What::Add));
            }
        }
        let usual = match (asks.is_narrow, asks.is_compact) {
            (true, _) => 44.,
            (_, true) => 34.,
            _ => 40.,
        };
        let mut lines = Self::default();
        for (group, what) in whats {
            let writes =
                matches!(asks.writes, Some(super::Spot::In(id)) if *id == asks.groups[group].key);
            let high = match &what {
                What::Under(_) => MAKING,
                What::Add if writes => MAKING,
                What::Heading => 44.,
                What::Add => 36.,
                _ => usual,
            };
            if let What::Row { stands, .. } = &what {
                lines.rows.push((lines.lines.len(), stands.item));
                lines.is_tree |= stands.branch;
            }
            if matches!(what, What::Heading)
                && lines.high > 0.
                && asks.groups[group].path.len() == 1
            {
                lines.high += 12.;
            }
            lines.lines.push(Line {
                group,
                what,
                top: lines.high,
                high,
            });
            lines.high += high;
        }
        lines
    }
    /// A rectangular paste can grow past the last selected row. Include that
    /// extension and every disjoint range when checking the destination group.
    pub fn in_group(&self, areas: &[super::Area], height: usize) -> bool {
        let group = |row: usize| self.rows.get(row).map(|(at, _)| self.lines[*at].group);
        let Some(first) = areas.first().and_then(|area| group(area.top)) else {
            return false;
        };
        areas.iter().all(|a| {
            let last = a.bottom.max(a.top + height.saturating_sub(1));
            group(a.top) == Some(first) && group(last).is_none_or(|id| id == first)
        })
    }
    /// The line at a height of the list, without the head above it.
    pub fn at(&self, y: f32) -> Option<usize> {
        if y < 0. || y >= self.high {
            return None;
        }
        let after = self.lines.partition_point(|line| line.top <= y);
        after
            .checked_sub(1)
            .filter(|&at| y < self.lines[at].top + self.lines[at].high)
    }
    pub fn row_at(&self, y: f32) -> Option<usize> {
        match &self.lines[self.at(y)?].what {
            What::Row { row, .. } => Some(*row),
            _ => None,
        }
    }
    /// The lines of which something is to be seen between two heights, and one more at either end.
    pub fn shown(&self, top: f32, end: f32) -> std::ops::Range<usize> {
        let first = self
            .lines
            .partition_point(|line| line.top + line.high <= top);
        let last = self.lines.partition_point(|line| line.top < end);
        first.saturating_sub(1)..(last + 1).min(self.lines.len())
    }
}

#[cfg(test)]
mod tests;
