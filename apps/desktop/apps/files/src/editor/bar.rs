//! What an editor has in the bar of its window: the menus, whether the file is saved, who else is there, and what is
//! done with it.

use super::{At, Editor, muted, quiet_button, wide};
use crate::outline::{breathing, pill};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use gpui_component::{Disableable, button::ButtonVariants, tooltip::Tooltip};
use ows_ui::{
    Named, Paints, Words,
    parts::{avatar, chip, column, glyph, icon_button, lifted, quiet, row, small_button, symbol},
};
use ows_web::frame::{Command, Frame, Head, Named as Person, Saving, Tool};

/// How many people are shown before their number.
const FACES: usize = 4;
/// The id of the one menu that holds all others.
const ALL: &str = "all";
/// How high the line of the menus is.
pub(crate) const MENUS: f32 = 26.;

/// What an editor has in the bar over it.
#[derive(Default)]
pub(crate) struct Bar {
    /// Beside the name: the star, whether it is saved, and what is said of it.
    pub beside: Option<AnyElement>,
    pub menus: Option<AnyElement>,
    /// At the other end: who is there, and what is done with the file.
    pub acts: Option<AnyElement>,
}

/// What has room in the width there is.
#[derive(Default)]
pub(super) struct Room {
    /// How many of the menus.
    pub menus: usize,
    /// How many controls of the toolbar.
    pub tools: usize,
    /// The other controls.
    pub rest: Vec<Tool>,
}
impl Room {
    pub fn has_tools(&self) -> bool {
        self.tools > 0 || !self.rest.is_empty()
    }
}

/// How wide a menu's button is.
fn menu_width(label: &str) -> f32 {
    wide(label) + 18.
}
/// How many of these widths have room, where the last place is needed for the button to the others.
pub(super) fn fit(widths: impl Iterator<Item = f32>, room: f32, more: f32) -> usize {
    let widths: Vec<_> = widths.collect();
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut taken = more;
    widths
        .iter()
        .take_while(|&&width| {
            taken += width;
            taken <= room
        })
        .count()
}

/// How much of the row is not the menus'.
fn beside_menus(head: &Head, frame: &Frame) -> f32 {
    let badges = head.badges.iter().map(|badge| wide(&badge.text) + 24.);
    let actions = head
        .actions
        .iter()
        .map(|tool| super::tools::width(tool, &frame.stand(&tool.id)));
    let people = head.people.len().min(FACES + 1) as f32 * 22. + 12.;
    // The history, the comments and Share, and a piece of the bar to take hold of the window.
    let acts = 220. + actions.sum::<f32>() + people;
    // In a line of their own the menus have the star, whether it is saved and the badges over them.
    let beside = 70. + badges.sum::<f32>();
    if lines(head) { acts } else { acts + beside }
}
/// Whether the menus stand in a line of their own under the name. One button for all of them stands beside it.
fn lines(head: &Head) -> bool {
    head.menus.first().is_some_and(|menu| menu.id != ALL)
}
pub(super) fn menus_with_room(head: &Head, frame: &Frame, width: f32) -> usize {
    let widths = head.menus.iter().map(|menu| menu_width(&menu.label));
    fit(widths, width - beside_menus(head, frame), 32.)
}

impl Editor {
    /// Whether the menus have a line under the name, or will have one.
    pub(crate) fn has_line(&self, cx: &gpui::App) -> bool {
        let frame = self.frame(cx);
        match &frame.head {
            Some(head) if frame.is_whole() || !head.menus.is_empty() => lines(head),
            _ => self.is_expected(cx) && self.high > 0.,
        }
    }

    /// What stands in the bar, where there are `wide` for the menus and the acts. Nothing until the page says what its
    /// frame holds.
    pub(crate) fn bar(&mut self, wide: f32, cx: &mut Context<Self>) -> Bar {
        // The bar is drawn before anything else of the frame.
        self.lists.borrow_mut().clear();
        self.wide = wide;
        let head = self.frame(cx).head.clone();
        let Some(head) = head.filter(|head| !head.menus.is_empty()) else {
            let bars = row().flex_none().h(px(MENUS)).gap(px(18.)).px(px(8.));
            let menus = self.has_line(cx).then(|| {
                let menus = [26., 30., 34., 40., 46., 34.].map(|width| pill(width, 10., cx));
                breathing("menus-come", bars.children(menus))
            });
            return Bar {
                menus,
                ..Bar::default()
            };
        };
        let ready = self.is_ready(cx);
        let (head, room, paint) = (&head, self.room(cx), cx.paint());
        let menus: Vec<_> = head
            .menus
            .iter()
            .take(room.menus)
            .map(|menu| {
                let at = At::Menu(menu.id.clone());
                let open = self.is_open(&at);
                // An editor with tools of its own in the page has one button for all menus.
                let button = if menu.id == ALL {
                    icon_button("all", "more_horiz", menu.label.clone())
                } else {
                    quiet_button(SharedString::from(menu.id.clone()), false, cx)
                        .h(px(MENUS))
                        .label(menu.label.clone())
                        .font_weight(FontWeight::NORMAL)
                };
                let button = button
                    .when(open, |button| button.bg(paint.state_hover))
                    .named(format!("menu {}", menu.id));
                self.opener(at, button, false, cx)
            })
            .collect();
        let others = (room.menus < head.menus.len()).then(|| {
            let button = icon_button("menus", "more_horiz", cx.text("files.editor.menus"));
            self.opener(At::Menus, button.named("menus"), false, cx)
        });
        let star = self.star(head, cx);
        let badges = head.badges.iter().enumerate().map(|(at, badge)| {
            let hint = badge.hint.clone();
            div()
                .id(("badge", at))
                .child(chip(
                    badge.text.clone(),
                    paint.secondary_container,
                    paint.on_secondary_container,
                ))
                .when(!hint.is_empty(), |badge| {
                    badge.tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                })
        });
        let actions: Vec<_> = head
            .actions
            .iter()
            .map(|tool| self.tool_button(tool, cx))
            .collect();
        let beside = muted(row(), !ready)
            .flex_none()
            .occlude()
            .gap(px(2.))
            .child(star)
            .children(self.saved(head, cx))
            .child(row().pl(px(4.)).gap(px(4.)).children(badges));
        let menus = muted(row(), !ready)
            .flex_none()
            .occlude()
            .gap(px(1.))
            .children(menus)
            .children(others);
        let end = muted(row(), !ready)
            .flex_none()
            .children(self.faces(head, cx))
            .child(
                row()
                    .gap(px(4.))
                    .child(self.act(
                        "history",
                        "history",
                        "files.editor.history",
                        head.has.history,
                        head.off.history.as_ref(),
                        Command::History,
                        cx,
                    ))
                    .child(self.act(
                        "comments",
                        "comment",
                        "files.editor.comments",
                        head.has.comments,
                        None,
                        Command::Comments,
                        cx,
                    ))
                    .children(actions)
                    .child(self.share(head, cx)),
            );
        let end = end
            .relative()
            .named(if ready { "acts" } else { "acts-waiting" });
        Bar {
            beside: Some(beside.into_any_element()),
            menus: Some(menus.into_any_element()),
            acts: Some(end.into_any_element()),
        }
    }
    /// Whether a row of tools stands under the bar.
    pub(crate) fn has_tools(&self, cx: &gpui::App) -> bool {
        self.room(cx).has_tools()
    }

    /// One of the page's own buttons, where the editor has it.
    #[allow(clippy::too_many_arguments)]
    fn act(
        &self,
        id: &'static str,
        icon: &str,
        text: &str,
        has: bool,
        off: Option<&SharedString>,
        command: Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !has {
            return div().into_any_element();
        }
        let label = cx.text(text);
        icon_button(id, icon, off.cloned().unwrap_or(label))
            .disabled(off.is_some())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.tell(command.clone(), window, cx);
            }))
            .named(id)
            .into_any_element()
    }

    fn star(&self, head: &Head, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let starred = head.file.starred;
        let (icon, text) = if starred {
            ("star-fill", "files.editor.unstar")
        } else {
            ("star", "files.editor.star")
        };
        icon_button("star", icon, cx.text(text))
            .icon(glyph(icon).text_color(if starred {
                paint.warning
            } else {
                paint.on_surface_variant
            }))
            .on_click(cx.listener(|this, _, window, cx| this.tell(Command::Star, window, cx)))
            .named("star")
    }

    /// Whether what was written is safe. Words only while it is not.
    fn saved(&self, head: &Head, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let save = head.save.as_ref()?;
        let text = save.text.clone();
        if save.state == Saving::Error {
            let again = small_button("save")
                .ghost()
                .text_color(paint.error)
                .icon(glyph("error"))
                .label(text)
                .tooltip(cx.text("files.editor.saveAgain"))
                .on_click(cx.listener(|this, _, window, cx| this.tell(Command::Save, window, cx)));
            return Some(again.named("save").into_any_element());
        }
        let icon = match save.state {
            Saving::Saved => "cloud_done",
            Saving::Saving => "cloud_sync",
            _ => "cloud_off",
        };
        let words = (save.state != Saving::Saved).then(|| quiet(text.clone(), cx));
        let state = row()
            .id("saved")
            .aria_label(text.clone())
            .h(px(28.))
            .px(px(5.))
            .gap(px(6.))
            .text_size(px(12.))
            .child(
                symbol(icon)
                    .size(px(18.))
                    .text_color(paint.on_surface_variant),
            )
            .children(words)
            .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx));
        Some(state.into_any_element())
    }

    fn share(&self, head: &Head, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let off = head.off.share.clone();
        div().pl(px(4.)).child(
            small_button("share")
                .primary()
                .icon(glyph("person_add"))
                .label(cx.text("files.editor.share"))
                .disabled(off.is_some())
                .when_some(off, |button, why| button.tooltip(why))
                .on_click(cx.listener(|this, _, window, cx| this.tell(Command::Share, window, cx)))
                .named("share"),
        )
    }

    /// Who else is in the file. Their names stand under their pictures.
    fn faces(&self, head: &Head, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let count = head.people.len();
        if count == 0 {
            return None;
        }
        let shown = head
            .people
            .iter()
            .take(FACES)
            .enumerate()
            .map(|(at, person)| {
                div()
                    .when(at > 0, |face| face.ml(px(-6.)))
                    .rounded_full()
                    .border_2()
                    .border_color(paint.surface)
                    .child(avatar(person.name.clone(), None::<String>, 22.))
            });
        let more = (count > FACES).then(|| {
            div()
                .pl(px(4.))
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(format!("+{}", count - FACES))
        });
        let label = cx.text_with("files.editor.people", &[("count", count.into())]);
        let button = quiet_button("people", false, cx)
            .px(px(4.))
            .accessibility_label(label.clone())
            .tooltip(label)
            .child(row().children(shown).children(more))
            .named("people");
        Some(
            self.opener(At::People, button, false, cx)
                .pr(px(4.))
                .into_any_element(),
        )
    }

    pub(super) fn people(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let head = self.page.read(cx).frame().head.as_ref();
        let one = |person: &Person| {
            row()
                .h(px(32.))
                .gap(px(8.))
                .child(avatar(person.name.clone(), None::<String>, 22.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(person.name.clone())),
                )
        };
        let people = head.iter().flat_map(|head| &head.people).map(one);
        sheet(paint)
            .px(px(12.))
            .py(px(6.))
            .min_w(px(180.))
            .max_w(px(300.))
            .max_h(px(360.))
            .children(people)
            .into_any_element()
    }
}

/// What the frame opens and draws itself.
pub(super) fn sheet(paint: ows_ui::palette::Paint) -> gpui::Div {
    column()
        .rounded(px(8.))
        .border_1()
        .border_color(paint.card_outline)
        .bg(paint.raised())
        .shadow(lifted())
        .text_size(px(13.))
        .text_color(paint.on_surface)
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn what_has_no_room_leaves_a_place_for_the_way_to_it() {
        let widths = [40., 40., 40.];
        assert_eq!(fit(widths.into_iter(), 120., 30.), 3);
        assert_eq!(fit(widths.into_iter(), 119., 30.), 2);
        assert_eq!(fit(widths.into_iter(), 60., 30.), 0);
        assert_eq!(fit([].into_iter(), 0., 30.), 0);
    }

    #[test]
    fn keys_are_written_as_the_mac_writes_them() {
        assert_eq!(super::super::keys("⌘+Shift+X"), "⇧⌘X");
        assert_eq!(super::super::keys("⌘+Option+M"), "⌥⌘M");
        assert_eq!(super::super::keys("Ctrl+M"), "⌃M");
        for kept in ["⌘B", "⌘\\", "F11", "⌘++", "Fn+F"] {
            assert_eq!(super::super::keys(kept), kept);
        }
    }
}
