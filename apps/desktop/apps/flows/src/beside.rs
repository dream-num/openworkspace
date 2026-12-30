//! Studio beside a conversation: Discover, the person's flows and their activity, smaller, and the way to the app. A flow
//! that a person starts is started here. The page's is `Panel.tsx`.

use crate::{activity::Activity, catalog::Catalog, home::Discover, mine::Mine, mine::Ran, route};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use ows_ui::{
    MEDIUM, Named, Page, Paints, Route, Sides, Words,
    beside::{self, Beside},
    open, page,
    parts::{column, glyph, icon_button, main_head, row, small_button},
    sides,
};

/// The app it stands beside, as on the page: `panelHosts`.
const HOST: &str = "chat";

pub fn add() {
    beside::add(Beside {
        id: "flows",
        name: |cx| cx.text("flows.nav.studio"),
        face: |_, _| None,
        whole: is_elsewhere,
        module: "automation",
        page: page!(Panel),
    });
}

fn is_elsewhere(place: &Route) -> bool {
    place.part(0) != Some(HOST)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tab {
    Discover,
    Mine,
    Activity,
}
impl Tab {
    const ALL: [Self; 3] = [Self::Discover, Self::Mine, Self::Activity];
    /// What it is called, and its place in the app.
    fn told(self) -> (&'static str, &'static str) {
        match self {
            Self::Discover => ("flows.nav.discover", ""),
            Self::Mine => ("flows.nav.label", "mine"),
            Self::Activity => ("flows.nav.activity", "activity"),
        }
    }
    /// The one a key of the row leads to.
    fn after(self, key: &str) -> Option<Self> {
        let (all, at) = (Self::ALL, self as usize);
        let to = match sides::arrow(key) {
            "right" => (at + 1) % all.len(),
            "left" => (at + all.len() - 1) % all.len(),
            "home" => 0,
            "end" => all.len() - 1,
            _ => return None,
        };
        Some(all[to])
    }
}

struct Panel {
    tab: Tab,
    discover: Entity<Discover>,
    mine: Entity<Mine>,
    activity: Entity<Activity>,
    _ran: Subscription,
}
impl Panel {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = Catalog::shared(cx);
        let mine = cx.new(|cx| Mine::small(catalog, window, cx));
        Self {
            tab: Tab::Discover,
            discover: cx.new(|cx| Discover::small(window, cx)),
            activity: cx.new(Activity::small),
            _ran: cx.subscribe(&mine, |this, _, _: &Ran, cx| this.look(Tab::Activity, cx)),
            mine,
        }
    }
    fn look(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        match tab {
            Tab::Discover => {}
            Tab::Mine => self.mine.update(cx, Mine::show),
            Tab::Activity => self.activity.update(cx, Activity::show),
        }
        cx.notify();
    }

    fn head(&self, cx: &mut Context<Self>) -> Div {
        let close = icon_button("beside-close", "close", cx.text("flows.add.close"))
            .on_click(|_, window, cx| beside::close(window, cx))
            .named("beside-close");
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(MEDIUM)
            .says(cx.text("flows.nav.studio"));
        main_head(cx)
            .ps(px(16.))
            .pe(px(8.))
            .child(title)
            .child(close)
    }
    fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let tabs = Tab::ALL.map(|tab| {
            let (words, name) = (cx.text(tab.told().0), format!("panel {tab:?}"));
            let here = tab == self.tab;
            let line = div().absolute().bottom_0().at_start().at_end().h(px(3.));
            let line = line.rounded_t(px(8.)).bg(paint.primary);
            let said = words.clone();
            let words = row().relative().h_full().says(words);
            row()
                .id(SharedString::from(name.clone()))
                .role(Role::Tab)
                .aria_label(said)
                .aria_selected(here)
                .relative()
                .flex_1()
                .h_full()
                .justify_center()
                .tab_index(0)
                .font_weight(MEDIUM)
                .cursor_pointer()
                .text_color(if here {
                    paint.primary
                } else {
                    paint.on_surface_variant
                })
                .hover(|tab| tab.bg(paint.state_hover))
                .focus_visible(|tab| tab.bg(paint.state_hover))
                .child(words.children(here.then_some(line)))
                .on_click(cx.listener(move |this, _, _, cx| this.look(tab, cx)))
                .named(name.to_lowercase())
        });
        row()
            .id("panel-tabs")
            .role(Role::TabList)
            .flex_none()
            .h(px(48.))
            .px(px(8.))
            .border_b_1()
            .border_color(paint.outline_variant)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if let Some(tab) = this.tab.after(&event.keystroke.key) {
                    cx.stop_propagation();
                    this.look(tab, cx);
                }
            }))
            .children(tabs)
    }
}

impl Page for Panel {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
    /// What happened to the flows while it was away is read when it comes back.
    fn shown(&mut self, shown: bool, _: &mut Window, cx: &mut Context<Self>) {
        if shown {
            self.look(self.tab, cx);
        }
    }
}
impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown: AnyElement = match self.tab {
            Tab::Discover => self.discover.clone().into_any_element(),
            Tab::Mine => self.mine.clone().into_any_element(),
            Tab::Activity => self.activity.clone().into_any_element(),
        };
        let to = self.tab.told().1;
        let whole = small_button("panel-open")
            .icon(glyph("open_in_new"))
            .label(cx.text("flows.panel.openApp"))
            .on_click(move |_, window, cx: &mut App| open(route(to), window, cx))
            .named("panel-open");
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(self.head(cx))
            .child(self.tabs(cx))
            .child(
                column()
                    .id("panel")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(12.))
                    .p(px(16.))
                    .child(shown)
                    .child(row().flex_none().child(whole)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_beside_chat_alone_and_its_tabs_go_round() {
        assert!(!is_elsewhere(&Route::of(["chat"])));
        assert!(is_elsewhere(&Route::of(["mail"])) && is_elsewhere(&Route::of(["flows"])));
        assert_eq!(Tab::Activity.after("right"), Some(Tab::Discover));
        assert_eq!(Tab::Discover.after("left"), Some(Tab::Activity));
        assert_eq!(Tab::Mine.after("end"), Some(Tab::Activity));
        assert_eq!(Tab::Mine.after("a"), None);
    }
}
