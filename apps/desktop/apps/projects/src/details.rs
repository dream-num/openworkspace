//! One task as its project shows it: what it is, what it has in the fields of the project, what was said of it, and when
//! it is worked on.

use gpui::{App, Entity, Window};

use crate::{sources::Kind, task, work::Work};

/// Opens a task of the project. From it lead ways to the ones before and after it in the open view.
pub fn open(work: &Entity<Work>, id: &str, window: &mut Window, cx: &mut App) {
    let read = work.read(cx);
    let Some(found) = read.task(id).filter(|one| one.kind == Kind::Task) else {
        return;
    };
    let (goal, found) = (read.goal.clone(), found.clone());
    task::show(&goal, found, window, cx);
}
