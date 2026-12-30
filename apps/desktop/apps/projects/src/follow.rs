//! What a person follows of a project: the project itself, or one of its tasks.

use gpui::{App, Div, Entity, prelude::*, px};
use gpui_component::{Disableable, Selectable};
use ows_ui::{Named, Words, parts::row};

use crate::{
    fold::{act, wrong},
    prefs::{Own, Prefs, preferences_get},
};

fn is_followed(own: &Own, project: &str, kind: &str, id: &str) -> bool {
    let mut all = own.follows.iter().flatten();
    all.any(|one| one.project_id == project && one.kind == kind && one.id == id)
}
/// Follows it, or no longer.
fn turn(own: &mut Own, project: &str, kind: &str, id: &str) {
    let was = is_followed(own, project, kind, id);
    let all = own.follows.get_or_insert_default();
    if was {
        all.retain(|one| !(one.project_id == project && one.kind == kind && one.id == id));
    } else {
        all.push(preferences_get::Follow {
            project_id: project.into(),
            kind: kind.into(),
            id: id.into(),
        });
    }
}
/// The button that does it. `prefs` are those of all projects.
pub fn follow(prefs: &Entity<Prefs>, project: &str, kind: &'static str, id: &str, cx: &App) -> Div {
    let read = prefs.read(cx);
    let own = read.value();
    let on = own.is_some_and(|own| is_followed(own, project, kind, id));
    let words = if on {
        "projects.updates.following"
    } else {
        "projects.updates.follow"
    };
    let (project, id, held) = (project.to_owned(), id.to_owned(), prefs.clone());
    let name = format!("follow {kind}");
    let button = act(name.clone(), cx.text(words), cx)
        .selected(on)
        .disabled(own.is_none() || read.busy)
        .on_click(move |_, window, cx| {
            let (project, id) = (project.clone(), id.clone());
            held.update(cx, |prefs, cx| {
                let change = move |own: &mut Own| turn(own, &project, kind, &id);
                prefs.change(change, window, cx, |_, _, _| {});
            });
        });
    row()
        .gap(px(8.))
        .child(button.named(name))
        .children(read.error.clone().map(|words| wrong(words, cx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_followed_until_it_is_not() {
        let mut own = Own::default();
        turn(&mut own, "p", "task", "a");
        turn(&mut own, "p", "project", "p");
        assert!(is_followed(&own, "p", "task", "a"));
        assert!(!is_followed(&own, "q", "task", "a"));
        turn(&mut own, "p", "task", "a");
        assert!(!is_followed(&own, "p", "task", "a"));
        assert!(is_followed(&own, "p", "project", "p"));
    }
}
