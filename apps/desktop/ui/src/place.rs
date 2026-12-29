//! The head of a place that stands alone, such as a form, a flow or a site: at the right of its app's list in the
//! client's window, or in a window of its own, where it is the window's bar. In both it has the same height and the same
//! order: what it is, how it stands, what can be done with it, and at the end the button that closes it.

use crate::{
    Named, Route, Words, apart,
    cards::{Tone, state},
    cut::cut,
    parts::{icon_button, main_head, quiet, row},
    pieces::app_mark,
    sides::Sides,
    workspace::open_in_browser,
};
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString, Styled,
    Window, div, px,
};

/// From how wide the head shows how the place stands, and whether it is saved.
const BADGES: f32 = 480.;
const SAVED: f32 = 640.;

pub struct Head {
    /// The app whose mark stands first.
    pub app: &'static str,
    pub name: SharedString,
    /// The name as a field, for a place that is named where it stands, with what belongs right beside it.
    pub field: Option<AnyElement>,
    /// How it stands, such as that it is a draft.
    pub badges: Vec<(SharedString, Tone)>,
    /// Whether what was typed is saved.
    pub save: Option<SharedString>,
    pub actions: Vec<AnyElement>,
    /// Where it is in the browser, for a place that has one there.
    pub route: Option<Route>,
}

impl Head {
    pub fn of(app: &'static str, name: impl Into<SharedString>) -> Self {
        Self {
            app,
            name: name.into(),
            field: None,
            badges: vec![],
            save: None,
            actions: vec![],
            route: None,
        }
    }

    /// `wide` is how much room the place has. A page draws this over itself where it is no window of its own, and
    /// answers it from `Page::bar` where it is one.
    pub fn draw(self, wide: Pixels, window: &Window, cx: &App) -> AnyElement {
        let room = f32::from(wide);
        let badges = self.badges.into_iter().filter(|_| room >= BADGES);
        let badges = badges.map(|(text, tone)| state(text, tone, cx).flex_none());
        let save = self.save.filter(|_| room >= SAVED);
        let name = self.field.unwrap_or_else(|| {
            div()
                .relative()
                .min_w_0()
                .text_size(px(16.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::BOLD)
                .truncate()
                .child(cut(self.name.clone()))
                .named(format!("name {}", self.name))
                .into_any_element()
        });
        let front = row()
            .flex_1()
            .min_w_0()
            .gap(px(10.))
            .child(app_mark(self.app, 24., cx))
            .child(name)
            .children(badges)
            .children(save.map(|save| quiet(save, cx).flex_none()));
        let end = row()
            .occlude()
            .flex_none()
            .pe(px(8.))
            .gap(px(4.))
            .children(self.actions)
            .children(apart::marks(false, window, cx))
            .children(self.route.map(|route| browser(route, cx)))
            .children(apart::leave(false, window, cx));
        if apart::is_apart(window, cx) {
            return apart::bar(cx).child(front).child(end).into_any_element();
        }
        let head = main_head(cx).pe(px(0.)).gap(px(12.));
        head.child(front).child(end).into_any_element()
    }
}

/// The button that opens the same place in the browser.
pub fn browser(route: Route, cx: &App) -> AnyElement {
    icon_button("browser", "open_in_new", cx.text("ui.window.browser"))
        .on_click(move |_, _, cx| open_in_browser(&route, cx))
        .named("browser")
        .into_any_element()
}
