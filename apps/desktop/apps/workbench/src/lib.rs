//! Workbench: the person's desk, with a widget of every app on it, and the things they answer for. The page's app is
//! `modules/workbench/client/Workbench.tsx`.

mod desk;
mod duties;
mod file;
mod held;
mod rows;

use desk::Desk;
use duties::Duties;
use gpui::{AppContext, Context, Entity, IntoElement, Render, Window, div, prelude::*};
use ows_ui::{Entry, Named, Page, Paints, Route, page};

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    ows_ui::desk::offer(&[desk::rhythm::WIDGET]);
    Entry {
        id: "workbench",
        name: "workbench.title",
        module: "workbench",
        routes: &["workbench"],
        pinned: true,
        page: page!(Workbench),
    }
}

/// The two pages of the app. Each is made when it is first opened, and kept.
pub struct Workbench {
    desk: Option<Entity<Desk>>,
    duties: Option<Entity<Duties>>,
    /// Whether the things the person answers for are open.
    managing: bool,
}

impl Workbench {
    fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            desk: None,
            duties: None,
            managing: false,
        }
    }
}

impl Page for Workbench {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        self.managing = route.get("view") == Some("management");
        if self.managing {
            let duties = self
                .duties
                .get_or_insert_with(|| cx.new(|cx| Duties::new(window, cx)));
            duties.update(cx, |duties, cx| duties.enter(window, cx));
        } else {
            let desk = self
                .desk
                .get_or_insert_with(|| cx.new(|cx| Desk::new(window, cx)));
            desk.update(cx, |desk, cx| desk.enter(window, cx));
        }
        cx.notify();
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(desk) = &self.desk {
            desk.update(cx, |desk, cx| desk.shown(shown, window, cx));
        }
    }
}

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .text_color(cx.paint().on_surface)
            .map(|page| match (&self.duties, &self.desk) {
                (Some(duties), _) if self.managing => page.child(duties.clone()),
                (_, Some(desk)) => page.child(desk.clone()),
                _ => page,
            })
            .named("workbench")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_text_is_there_in_both_languages() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("desk.rs"),
                include_str!("desk/gallery.rs"),
                include_str!("desk/looks.rs"),
                include_str!("desk/pick.rs"),
                include_str!("desk/rhythm.rs"),
                include_str!("desk/state.rs"),
                include_str!("duties.rs"),
                include_str!("held.rs"),
                include_str!("lib.rs"),
            ],
            &["workbench."],
        );
    }
}
