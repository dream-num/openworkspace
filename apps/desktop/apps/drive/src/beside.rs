//! Drive at the left of a file that is open: its list alone, with names and nothing more, from which a click goes on to
//! the next file. Where there is room for three, or where the person draws it wide enough, its places stand before the
//! list.

use crate::{
    Drive, go, menus,
    place::{OFFICE, PLACES, Place},
};
use gpui::{AnyElement, Context, Entity, IntoElement, Pixels, ScrollStrategy, div, prelude::*, px};
use gpui_component::{
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenu},
};
use ows_ui::{
    Named, Paints, Route, Words, Workspace,
    edge::Limits,
    parts::{SIDE, button, column, glyph, heading, icon_button, main_head, menu_item, row, symbol},
    workspace::Neighbor,
};

/// What a document keeps before the places have room as well.
const DOCUMENT: f32 = 900.;
/// How narrow and how wide it can be drawn there. The places come as soon as it is wide enough for both.
const LEAST: f32 = 220.;
const MOST: f32 = 720.;

/// The document that is open beside the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub file: String,
    /// The places stand before the list.
    places: bool,
}

impl Drive {
    /// Makes room for a document, or takes it back. Answers how wide the list stays.
    pub fn stand_beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let other = other.filter(|_| self.place.lists_files());
        let stands = other.map(|other| {
            let three = other.room >= px(2. * SIDE + DOCUMENT);
            let usual = px(if three { 2. * SIDE } else { SIDE });
            other.leaves(usual, LEAST, MOST)
        });
        let open = other.zip(stands).and_then(|(other, (wide, _))| {
            Some(Open {
                file: other.place.path.last()?.clone(),
                places: wide >= px(2. * SIDE),
            })
        });
        let before = std::mem::replace(&mut self.beside, open);
        if before != self.beside {
            if before.is_some() != self.beside.is_some() {
                // The whole list has its order again.
                if self.beside.is_none() {
                    self.arrange(cx);
                }
                self.lay_out();
                // The lines are of another height now: the file stays in sight.
                let file = before.as_ref().or(self.beside.as_ref());
                if let Some(row) = file.and_then(|open| self.rows.of(&open.file)) {
                    self.scroll.scroll_to_item(row, ScrollStrategy::Center);
                }
            }
            cx.notify();
        }
        stands.filter(|_| self.beside.is_some())
    }

    pub fn draw_beside(&self, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let line = cx.paint().outline_variant;
        let list = column()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(cx.paint().surface)
            .when(open.places, |list| list.border_l_1().border_color(line))
            .child(self.draw_short_head(open.places, cx))
            .children(self.draw_over(cx))
            .child(div().flex_1().min_h_0().child(self.draw_files(cx)))
            .child(self.transfers.clone());
        row()
            .size_full()
            .items_stretch()
            .children(open.places.then(|| self.draw_side(cx)))
            .child(list)
            .into_any_element()
    }

    /// Where one is. Without the places at the left it is a menu of them, and has the button for a new file.
    fn draw_short_head(&self, places: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let head = main_head(cx).gap(px(4.));
        let title = self.title_of(&self.place, cx);
        if places {
            return head.child(heading(title));
        }
        let (view, make) = (cx.entity(), cx.entity());
        let title = button("places")
            .ghost()
            .px(px(8.))
            .max_w_full()
            .accessibility_label(title.clone())
            .child(heading(title))
            .child(glyph("keyboard_arrow_down").size(px(18.)))
            .dropdown_menu(move |menu, _, cx| places_menu(menu, &view, cx));
        let new = icon_button("new", "add", cx.text("drive.new"))
            .dropdown_menu(move |menu, window, cx| menus::new_files(menu, &make, window, cx));
        head.pl(px(8.))
            .pr(px(8.))
            .child(
                row().flex_1().min_w_0().child(
                    div()
                        .relative()
                        .min_w_0()
                        .child(title)
                        .named("beside-place"),
                ),
            )
            .child(div().relative().flex_none().child(new).named("new"))
    }

    /// The way out of a folder, as the first line of its list.
    fn draw_over(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let folder = self.folder()?;
        let over = self.place_of(folder);
        let name = self.title_of(&over, cx);
        let paint = cx.paint();
        let line = row()
            .id("over")
            .role(gpui::Role::Button)
            .relative()
            .flex_none()
            .h(px(34.))
            .mx(px(8.))
            .mt(px(4.))
            .px(px(8.))
            .gap(px(10.))
            .rounded(px(6.))
            .cursor_pointer()
            .text_color(paint.on_surface_variant)
            .hover(|line| line.bg(paint.state_hover))
            .child(symbol("arrow_upward").size(px(18.)))
            .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name)))
            .on_click(move |_, window, cx| go(&over, window, cx))
            .named("over");
        Some(line.into_any_element())
    }
}

/// The places of the list on the left, and the shared drives.
fn places_menu(menu: PopupMenu, view: &Entity<Drive>, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let office = Workspace::of(cx).has("office");
    let mut menu = menu.max_h(px(560.)).scrollable(true);
    for (group, places) in PLACES.iter().enumerate() {
        if group > 0 {
            menu = menu.separator();
        }
        for (name, icon) in *places {
            if OFFICE.contains(name) {
                if office {
                    let text = cx.text(&format!("drive.page.{name}"));
                    let app = menu_item(format!("to {name}"), icon, text);
                    menu = menu.item(app.on_click(move |_, window, cx| {
                        ows_ui::open(Route::of([*name]), window, cx);
                    }));
                }
                continue;
            }
            let place = Place::named(name);
            let drive = view.read(cx);
            let (text, open) = (drive.title_of(&place, cx), drive.is_open(&place));
            let to = place.clone();
            menu = menu.item(
                menu_item(format!("to {name}"), icon, text)
                    .checked(open)
                    .on_click(move |_, window, cx| go(&to, window, cx)),
            );
            if place == Place::Drives {
                let drives: Vec<_> = view.read(cx).drives().cloned().collect();
                for drive in drives {
                    let to = Place::Folder(drive.id.clone());
                    menu = menu.item(
                        menu_item(
                            format!("drive {}", drive.name),
                            "folder_special",
                            drive.name.clone(),
                        )
                        .on_click(move |_, window, cx| go(&to, window, cx)),
                    );
                }
            }
        }
    }
    menu
}
