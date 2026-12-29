//! Naming somebody with `@` in what is written about a to-do. Whoever is named belongs to its people from then on, as on
//! the page, and is told so after the workspace's delay: [`ows_ui::mention`] shows it, with Undo.

use super::Detail;
use crate::filter::is_project;
use gpui::{
    Anchor, Context, IntoElement, MouseButton, Role, Window, anchored, deferred, div, point,
    prelude::*, px,
};
use ows_api::contacts::{AddressbookSearch, AddressbookSearchInput};
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{column, lifted, row},
    pick::Someone,
};
use std::time::Duration;

/// How many are offered.
const MOST: i64 = 6;
/// How high a line of the list is.
const LINE: f32 = 44.;
/// How long somebody may still be typing.
const WAIT: Duration = Duration::from_millis(120);

/// Who may be named, once somebody typed `@`.
pub(super) struct Offers {
    /// Where the sign stands.
    at: usize,
    people: Vec<Someone>,
    chosen: usize,
}

/// Where the `@` stands that somebody writes a name behind, and what is written of it.
fn asked(before: &str) -> Option<(usize, &str)> {
    let at = before.rfind('@')?;
    let begins = before[..at].chars().next_back();
    let name = &before[at + 1..];
    let fits = begins.is_none_or(char::is_whitespace) && !name.contains(char::is_whitespace);
    fits.then_some((at, name))
}

impl Detail {
    /// Whether people can be added to the to-do. Those of a project are the people of the project.
    pub(super) fn has_people(&self) -> bool {
        let own = self.item.parent.is_none() && !is_project(&self.item.list);
        own && self.item.access == "manage" && self.may_edit()
    }

    /// Looks at what stands before the cursor, and offers whose name it may become.
    pub(super) fn offer_names(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.asked += 1;
        let (turn, field) = (self.asked, self.notes.read(cx));
        let text = field.value();
        let before = text.get(..field.selected_range().end).unwrap_or_default();
        let Some((at, name)) = asked(before).filter(|_| self.has_people()) else {
            if self.offers.take().is_some() {
                cx.notify();
            }
            return;
        };
        let input = AddressbookSearchInput {
            query: Some(name.to_owned()),
            sources: Some(vec!["directory".into()]),
            kinds: Some(vec!["person".into()]),
            limit: Some(MOST + 1),
            ..Default::default()
        };
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(WAIT).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.asked != turn {
                    return;
                }
                cx.call_in::<AddressbookSearch>(window, input, move |this, answer, _, cx| {
                    if this.asked != turn {
                        return;
                    }
                    let found = answer.map(|answer| answer.results).unwrap_or_default();
                    let people = found.into_iter().map(Someone::from);
                    // Whose to-do it is belongs to it already.
                    let people = people.filter(|one| one.id != this.item.owner.id);
                    let people: Vec<_> = people.take(MOST as usize).collect();
                    this.offers = (!people.is_empty()).then_some(Offers {
                        at,
                        people,
                        chosen: 0,
                    });
                    cx.notify();
                });
            });
        })
        .detach();
    }
    pub(super) fn end_offer(&mut self, cx: &mut Context<Self>) -> bool {
        self.asked += 1;
        let ends = self.offers.take().is_some();
        if ends {
            cx.notify();
        }
        ends
    }
    pub(super) fn walk_names(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offers) = &mut self.offers {
            let count = offers.people.len() as isize;
            offers.chosen = (offers.chosen as isize + by).rem_euclid(count) as usize;
            cx.stop_propagation();
            cx.notify();
        }
    }
    /// Names whom the list has at `at`, or whoever is chosen in it. False where nobody is offered.
    pub(super) fn take_name(
        &mut self,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(mut offers) = self.offers.take() else {
            return false;
        };
        let one = offers.people.swap_remove(at.unwrap_or(offers.chosen));
        self.notes.update(cx, |field, cx| {
            let end = field.selected_range().end;
            field.set_selected_range(offers.at..end, cx);
            field.replace(format!("@{} ", one.name), window, cx);
        });
        self.named.push(one);
        cx.notify();
        true
    }
    /// Everybody of the to-do with those who are named in the text now, or none where that adds nobody.
    pub(super) fn with_named(&mut self, text: &str) -> Option<Vec<String>> {
        let named = std::mem::take(&mut self.named);
        let mut all: Vec<_> = self.item.related.iter().map(|one| one.id.clone()).collect();
        let before = all.len();
        for one in named {
            let written = text.contains(&format!("@{}", one.name));
            if written && one.id != self.item.owner.id && !all.contains(&one.id) {
                all.push(one.id);
            }
        }
        (all.len() > before).then_some(all)
    }

    /// The list at the line that is written, while a name is.
    pub(super) fn draw_names(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let offers = self.offers.as_ref()?;
        let line = self
            .notes
            .read(cx)
            .range_to_bounds(&(offers.at..offers.at))?;
        // Low in the window the list stands over the line.
        let high = LINE * offers.people.len() as f32 + 14.;
        let below = window.viewport_size().height - line.bottom() > px(high + 8.);
        let paint = cx.paint();
        let rows = offers.people.iter().enumerate().map(|(at, one)| {
            let chosen = at == offers.chosen;
            row()
                .id(at)
                .role(Role::ListBoxOption)
                .aria_label(one.name.clone())
                .aria_selected(chosen)
                .relative()
                .flex_none()
                .gap(px(10.))
                .px(px(12.))
                .h(px(LINE))
                .cursor_pointer()
                .when(chosen, |row| row.bg(paint.state_hover))
                .hover(|row| row.bg(paint.state_hover))
                .child(one.face(28., cx))
                .child(div().min_w_0().truncate().says(one.name.clone()))
                // The field keeps the focus: losing it would save the text before the name is in it.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.take_name(Some(at), window, cx);
                    }),
                )
                .named(format!("mention {}", one.name))
        });
        let names = column()
            .id("mentions")
            .role(Role::ListBox)
            .aria_label(cx.text("todos.mentionPeople"))
            .occlude()
            .w(px(280.))
            .py(px(6.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(8.))
            .shadow(lifted())
            .children(rows);
        let (corner, at) = match below {
            true => (Anchor::TopLeft, line.bottom_left() + point(px(0.), px(4.))),
            false => (Anchor::BottomLeft, line.origin - point(px(0.), px(4.))),
        };
        let list = anchored().anchor(corner).position(at);
        let list = list.snap_to_window_with_margin(px(8.)).child(names);
        Some(deferred(list).with_priority(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_begins_with_a_word() {
        assert_eq!(asked("Ask @Gra"), Some((4, "Gra")));
        assert_eq!(asked("@"), Some((0, "")));
        assert_eq!(asked("ada@example"), None);
        assert_eq!(asked("@Grace Hopper"), None);
    }
}
