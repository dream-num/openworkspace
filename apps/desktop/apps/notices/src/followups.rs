//! What the person's agent follows up, looked at in the notification itself. The agent's app draws each part, with the
//! way on; here it gets its place in the list, under the bell and on the card. The page's is
//! `modules/notifications/client/NoticeReview.tsx`.

use crate::{notice, told::Told, words::waits};
use gpui::{Anchor, AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_component::menu::DropdownMenu;
use ows_api::notifications::attention_list::Item;
use ows_ui::{
    MEDIUM, Named, Route, Words, inside,
    parts::{column, icon_button, menu_item, quiet, row},
    workspace::Opened,
};
use std::collections::HashMap;

/// Whether the agent's app shows it in place. What is decided, or has to be read in full first, has its own way.
pub fn in_place(item: &Item) -> bool {
    let about = item.resource.as_ref();
    let told = about.is_some_and(|about| about.r#type == "copilot.notice");
    told && !item.decision
        && !item.requires_detail_review
        && item.actions.is_empty()
        && item.level != "P0"
        && item.state != "dismissed"
}

/// The parts of the notifications that are shown, by the notification.
pub struct FollowUps {
    place: &'static str,
    parts: HashMap<String, Box<dyn Opened>>,
}
impl FollowUps {
    /// `place`: where they stand, as `ows_copilot` knows it.
    pub fn new(place: &'static str) -> Self {
        Self {
            place,
            parts: HashMap::new(),
        }
    }
    /// Has a part for each that is shown now, and none for the rest.
    pub fn keep<'a>(
        &mut self,
        items: impl IntoIterator<Item = &'a Item>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(make) = inside::page("notifications", "follow-ups") else {
            return;
        };
        let mut before = std::mem::take(&mut self.parts);
        for item in items.into_iter().filter(|item| in_place(item)) {
            let Some(about) = &item.resource else {
                continue;
            };
            let part = before.remove(&item.id).unwrap_or_else(|| {
                let part = make(window, cx);
                let route = Route::of(["notifications", "follow-ups", &about.id]);
                let route = route.with("item", &*item.id).with("place", self.place);
                part.go(&route, window, cx);
                part
            });
            self.parts.insert(item.id.clone(), part);
        }
    }
    pub fn part(&self, item: &Item) -> Option<&dyn Opened> {
        self.parts.get(&item.id).map(Box::as_ref)
    }
}

/// One of them in a list: that it is one, when it came, and what can be done with all of it, over its lines.
pub fn entry(
    item: &Item,
    when: impl Into<SharedString>,
    part: &dyn Opened,
    told: &Entity<Told>,
    cx: &App,
) -> AnyElement {
    let unread = item.read_at.is_none();
    let (id, told, open) = (item.id.clone(), told.clone(), waits(&item.state));
    let label = cx.text("notices.groupActions");
    let name = SharedString::from(format!("follow-ups-menu {id}"));
    let menu = icon_button(name.clone(), "more_horiz", label)
        .named(name)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
            let (icon, words) = match unread {
                true => ("check", "notices.markRead"),
                false => ("mark_chat_unread", "notices.markUnread"),
            };
            let (marked, gone) = ((id.clone(), told.clone()), (id.clone(), told.clone()));
            let mark = menu_item("mark", icon, cx.text(words));
            let menu = menu.item(mark.on_click(move |_, window, cx| {
                let ids = Some(vec![marked.0.clone()]);
                marked
                    .1
                    .update(cx, |told, cx| told.mark(ids, unread, window, cx));
            }));
            if !open {
                return menu;
            }
            let dismiss = menu_item("dismiss", "close", cx.text("notices.dismissGroup"));
            menu.item(dismiss.on_click(move |_, window, cx| {
                gone.1
                    .update(cx, |told, cx| told.dismiss(gone.0.clone(), window, cx));
            }))
        });
    let head = row()
        .gap(px(8.))
        .pl(px(8.))
        .children(notice::dot(item, cx))
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(MEDIUM)
                .child(cx.text("notices.followUps")),
        )
        .child(quiet(when, cx).flex_1())
        .child(div().relative().child(menu));
    column()
        .w_full()
        .px(px(10.))
        .pt(px(4.))
        .pb(px(8.))
        .child(head)
        .child(part.view())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::notifications::attention_list::{Action, Resource};

    #[test]
    fn what_has_its_own_way_on_is_not_shown_in_place() {
        let told = |kind: &str| Item {
            level: "P1".into(),
            state: "new".into(),
            resource: Some(Resource {
                r#type: kind.into(),
                id: "n1".into(),
            }),
            ..Default::default()
        };
        let notice = || told("copilot.notice");
        assert!(in_place(&notice()));
        assert!(!in_place(&told("drive.file")));
        assert!(!in_place(&Item::default()));
        let others: [fn(&mut Item); 5] = [
            |item| item.decision = true,
            |item| item.requires_detail_review = true,
            |item| item.actions = vec![Action::default()],
            |item| item.level = "P0".into(),
            |item| item.state = "dismissed".into(),
        ];
        for (which, change) in others.iter().enumerate() {
            let mut item = notice();
            change(&mut item);
            assert!(!in_place(&item), "{which}");
        }
    }
}
