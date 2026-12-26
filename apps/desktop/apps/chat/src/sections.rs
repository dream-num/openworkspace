//! The sections conversations stand in: the two the chat has itself, for direct messages and for spaces, and those a
//! person made. The person's own are the workspace's, and so is their order. Which conversation was put into the other
//! two against its kind is kept on this computer.

use crate::book::Book;
use gpui::{Context, Window};
use ows_api::chat;
use ows_ui::{Answer, Calls, Workspace, parts::toast_problem};

/// Where the choice of section is kept on this computer.
pub const GROUPS: &str = "chat.groups";
const BUILT: [&str; 2] = ["direct", "spaces"];

/// The order once a section was put where another one stands: before it, or behind it on the way down.
fn moved(mut order: Vec<String>, section: &str, to: &str) -> Vec<String> {
    let at = |id: &str| order.iter().position(|one| one == id);
    if let (Some(from), Some(to)) = (at(section), at(to)) {
        let section = order.remove(from);
        order.insert(to, section);
    }
    order
}

impl Book {
    /// The section a conversation stands in: one of the person's own by its id, or `direct` or `spaces`.
    pub fn place_of(&self, room: &str) -> String {
        let has = |section: &&chat::section_list::Section| {
            section.conversations.iter().any(|id| id == room)
        };
        if let Some(section) = self.sections.iter().find(has) {
            return section.id.clone();
        }
        let built =
            self.room(room).map_or(
                "direct",
                |room| {
                    if room.is_space() { "spaces" } else { "direct" }
                },
            );
        let kept = self.groups.get(room).cloned();
        kept.unwrap_or_else(|| built.to_owned())
    }
    /// Moves a conversation into a section.
    pub fn put(&mut self, room: &str, section: &str, window: &Window, cx: &mut Context<Self>) {
        if self.place_of(room) == section {
            return;
        }
        let built = BUILT.contains(&section);
        if built {
            self.groups.insert(room.to_owned(), section.to_owned());
            let store = &Workspace::of(cx).store;
            store.choose(GROUPS, &self.groups);
        }
        let own = self
            .sections
            .iter()
            .any(|own| own.conversations.iter().any(|id| id == room));
        for own in &mut self.sections {
            own.conversations.retain(|id| id != room);
            if own.id == section {
                own.conversations.push(room.to_owned());
            }
        }
        cx.notify();
        if own || !built {
            let input = chat::SectionAssignInput {
                conversation: room.to_owned(),
                section: (!built).then(|| section.to_owned()),
            };
            cx.call_in::<chat::SectionAssign>(window, input, Self::arranged);
        }
    }
    /// Moves one of the person's own sections up or down.
    pub fn shift(&mut self, section: &str, by: isize, window: &Window, cx: &mut Context<Self>) {
        let Some(at) = self.sections.iter().position(|own| own.id == section) else {
            return;
        };
        let to = at.saturating_add_signed(by).min(self.sections.len() - 1);
        self.sections.swap(at, to);
        self.reorder(window, cx);
    }
    /// Puts one of the person's own sections where another one stands.
    pub fn move_section(
        &mut self,
        section: &str,
        to: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let order = self.sections.iter().map(|own| own.id.clone()).collect();
        let order = moved(order, section, to);
        let at = |id: &str| order.iter().position(|one| one == id);
        let before = self.sections.clone();
        self.sections.sort_by_key(|own| at(&own.id));
        if self.sections != before {
            self.reorder(window, cx);
        }
    }
    fn reorder(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.notify();
        let sections = self.sections.iter().map(|own| own.id.clone()).collect();
        let input = chat::SectionReorderInput { sections };
        cx.call_in::<chat::SectionReorder>(window, input, Self::arranged);
    }
    /// Runs a change of sections and reads them again.
    pub fn arranged<T>(&mut self, answer: Answer<T>, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = answer {
            toast_problem(&error, window, cx);
        }
        self.read_sections(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_is_put_where_another_one_stands() {
        let order = ["one", "two", "three"].map(str::to_owned).to_vec();
        let down = moved(order.clone(), "one", "two");
        assert_eq!(down, ["two", "one", "three"]);
        assert_eq!(moved(down, "three", "two"), ["three", "two", "one"]);
        assert_eq!(moved(order.clone(), "gone", "one"), order);
    }
}
