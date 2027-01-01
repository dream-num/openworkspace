//! The rail of apps on the left. The person draws it as wide as they like: wide, each name stands beside its icon; in
//! the middle under it; and narrow, the icon stands alone and says its name under the pointer.

use super::{At, Grip, Shell};
use crate::{account::account_button, settings::among};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FontWeight, Pixels, Role, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    menu::{ContextMenuExt, PopupMenu},
    scroll::ScrollableElement,
};
use ows_client::Store;
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    cut::cut,
    edge::{GRIP, Limits, Moved, Side, edge},
    parts::{Pressed, column, count, menu_item, row, symbol},
    pieces::{app_shape, app_tile},
    tip::Tip,
};

/// How wide it is before anyone draws it, as on the page (`docs/ui/slack/shell.md`), and what it can be.
const WIDTH: f32 = 70.;
const NARROW: f32 = 52.;
const WIDE: f32 = 240.;
/// From these widths on there is room for a name under its icon, and beside it.
const UNDER: f32 = 62.;
const BESIDE: f32 = 128.;
/// How many letters a name has at most to stand under its icon in the usual size. One in Chinese is shorter than that.
const LONG: usize = 12;
/// Under which names the client keeps the width, and the apps the person chose.
const KEPT: &str = "railWidth";
const CHOSEN: &str = "railApps";

/// Where the names stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Names {
    None,
    Under,
    Beside,
}
fn names(width: Pixels) -> Names {
    match f32::from(width) {
        ..UNDER => Names::None,
        ..BESIDE => Names::Under,
        _ => Names::Beside,
    }
}
/// How large the grounds of its icons are, how far its marks stand from each other, and how many apps have room over the
/// foot.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Room {
    tile: f32,
    gap: f32,
    holds: usize,
}
/// With names they stand as far from each other as in Slack: the ground that lights up under an icon keeps clear of the
/// name over it. Before an app is left out they stand closer, on smaller grounds. What has no room even so is among all
/// apps, whose mark is always there.
fn room(names: Names, window: Pixels, apps: usize) -> Room {
    let (far, close) = match names {
        Names::None => ((36., 8.), (32., 6.)),
        Names::Under => ((36., 12.), (32., 6.)),
        Names::Beside => ((36., 2.), (36., 2.)),
    };
    let holds = |(tile, gap): (f32, f32)| {
        let mark = if names == Names::Under {
            tile + 20.
        } else {
            tile
        };
        // The settings and the person have no name under them.
        let foot = 9. + mark + gap + tile + gap + 36.;
        let rest = f32::from(window) - super::BAR - 4. - 8. - (8. + foot + 14.);
        ((rest + gap) / (mark + gap)).floor().max(1.) as usize
    };
    let (tile, gap) = if holds(far) < apps { close } else { far };
    Room {
        tile,
        gap,
        holds: holds((tile, gap)),
    }
}
/// The width it has in a window. Most of a small window stays the app's, and without names no room is given away.
pub(super) fn fitting(width: Pixels, window: Pixels) -> Pixels {
    let width = width.min(widest(window));
    match names(width) {
        Names::None => px(NARROW),
        _ => width,
    }
}
fn widest(window: Pixels) -> Pixels {
    px(WIDE).min(window * 0.22)
}
/// The width the person drew it to on this computer.
pub(super) fn kept(store: &Store) -> Pixels {
    px(store.choice::<f32>(KEPT).unwrap_or(WIDTH))
}
fn keep(width: Option<Pixels>, cx: &App) {
    let store = &Workspace::of(cx).store;
    store.choose(KEPT, &width.map(f32::from));
}

/// The apps the person put on the rail of this computer, in their order. None where they never chose.
pub(super) fn chosen(store: &Store) -> Option<Vec<String>> {
    store.choice(CHOSEN)
}
/// `app` before another one, or at the end.
fn moved(mut apps: Vec<String>, app: &str, before: Option<&str>) -> Vec<String> {
    if before == Some(app) {
        return apps;
    }
    apps.retain(|one| one != app);
    let at = before.and_then(|before| apps.iter().position(|one| one == before));
    apps.insert(at.unwrap_or(apps.len()), app.to_owned());
    apps
}

/// An app that is carried along the rail to another place on it.
#[derive(Clone)]
struct Carried(&'static str);
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_tile(self.0, 36., cx)
    }
}

/// What stands on the rail: an app, all of them, or the settings.
struct Mark {
    at: At,
    id: &'static str,
    icon: &'static str,
    /// The icon it has while its place is open, where it is another one.
    filled: &'static str,
    label: SharedString,
    waiting: usize,
}

impl Shell {
    /// The same order drives the rail, the Go menu, and the numbered shortcuts.
    fn arranged(&self, width: Pixels, window: Pixels) -> (Vec<usize>, Vec<usize>, f32, f32) {
        let entries = &self.entries;
        let of = |id: &str| {
            entries
                .iter()
                .position(|entry| entry.id == id && !among(id))
        };
        let mut stand: Vec<usize> = self.on_rail().iter().filter_map(|id| of(id)).collect();
        // The one that is open is there as long as it is.
        let open = self.app_of(&self.at).filter(|open| !self.is_setting(*open));
        let more = usize::from(open.is_some_and(|open| !stand.contains(&open)));
        let Room { tile, gap, holds } = room(names(width), window, stand.len() + more);
        let mut left = stand.split_off(holds.min(stand.len()));
        if let Some(open) = open.filter(|open| !stand.contains(open)) {
            if stand.len() == holds {
                left.extend(stand.pop());
            }
            left.retain(|one| *one != open);
            stand.push(open);
        }
        (stand, left, tile, gap)
    }

    pub(super) fn rail(
        &self,
        width: Pixels,
        window: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let entries = self.entries.clone();
        let (stand, left, tile, gap) = self.arranged(width, window);
        self.refresh_menu(&stand, &left, cx);
        let waiting = |at: &usize| self.waits(*at, cx);
        let marks = stand.into_iter().map(|at| Mark {
            at: At::App(at),
            id: entries[at].id,
            icon: app_shape(entries[at].id),
            filled: app_shape(entries[at].id),
            label: cx.text(entries[at].name),
            waiting: waiting(&at),
        });
        let marks: Vec<_> = marks.collect();
        // It stays in sight however many apps stand over it, and tells of what waits in those that have no room.
        let all = Mark {
            at: At::All,
            id: "all",
            icon: "apps",
            filled: "apps",
            label: cx.text("shell.all"),
            waiting: left.iter().map(waiting).sum(),
        };
        let settings = Mark {
            at: At::Settings,
            id: "settings",
            icon: "settings",
            filled: "settings-fill",
            label: cx.text("shell.settings"),
            waiting: 0,
        };
        let marks: Vec<_> = marks
            .into_iter()
            .map(|mark| self.mark(mark, width, tile, cx))
            .collect();
        let beside = names(width) == Names::Beside;
        column()
            .w(width)
            .flex_none()
            .h_full()
            .items_center()
            .gap(px(8.))
            .pt(px(4.))
            .pb(px(10.))
            .bg(paint.chrome)
            .text_color(paint.on_chrome)
            .child(
                column()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_center()
                    .gap(px(gap))
                    .py(px(4.))
                    .overflow_y_scrollbar()
                    .children(marks),
            )
            .child(
                column()
                    .flex_none()
                    .items_center()
                    .gap(px(gap))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(paint.on_chrome.opacity(0.14))
                    .child(self.mark(all, width, tile, cx))
                    .child(self.mark(settings, width, tile, cx))
                    .child(account_button(
                        &self.settings,
                        self.administers,
                        beside.then(|| width - px(16.)),
                        width,
                        cx,
                    )),
            )
    }

    /// The ids of the apps that stand on the rail.
    pub(super) fn on_rail(&self) -> Vec<String> {
        self.chosen.clone().unwrap_or_else(|| {
            let first = self.entries.iter().filter(|entry| entry.pinned);
            first.map(|entry| entry.id.to_owned()).collect()
        })
    }
    /// Puts an app on the rail, at the end of what is seen there, or takes it off.
    pub(super) fn put_on_rail(
        &mut self,
        app: &str,
        on: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mut apps = self.on_rail();
        if on {
            let whole = ows_ui::frame::inner(window).size;
            let names = names(fitting(self.rail, whole.width));
            let holds = room(names, whole.height, apps.len() + 1).holds;
            let before = apps.get(holds - 1).cloned();
            apps = moved(apps, app, before.as_deref());
        } else {
            apps.retain(|one| one != app);
        }
        self.choose_rail(Some(apps), cx);
    }
    fn choose_rail(&mut self, apps: Option<Vec<String>>, cx: &mut Context<Self>) {
        Workspace::of(cx).store.choose(CHOSEN, &apps);
        self.chosen = apps;
        cx.notify();
    }
    /// What a right click on an app offers, on the rail and among all apps.
    pub(super) fn menu_of_app(
        menu: PopupMenu,
        shell: &Entity<Self>,
        app: &'static str,
        cx: &App,
    ) -> PopupMenu {
        let (stands, own) = {
            let shell = shell.read(cx);
            (
                shell.on_rail().iter().any(|one| one == app),
                shell.chosen.is_some(),
            )
        };
        let (icon, label) = if stands {
            ("keep_off", "shell.rail.takeOff")
        } else {
            ("keep", "shell.rail.putOn")
        };
        let (puts, resets, opens) = (shell.clone(), shell.clone(), shell.clone());
        menu.item(
            menu_item(
                "rail-apart",
                "picture_in_picture_alt",
                cx.text("shell.rail.apart"),
            )
            .on_click(move |_, window, cx| {
                opens.update(cx, |shell, cx| shell.open_apart(app, window, cx));
            }),
        )
        .separator()
        .item(
            menu_item("rail-put", icon, cx.text(label)).on_click(move |_, window, cx| {
                puts.update(cx, |shell, cx| shell.put_on_rail(app, !stands, window, cx));
            }),
        )
        .when(own, |menu| {
            menu.item(
                menu_item("rail-reset", "restart_alt", cx.text("shell.rail.reset")).on_click(
                    move |_, _, cx| {
                        resets.update(cx, |shell, cx| shell.choose_rail(None, cx));
                    },
                ),
            )
        })
    }

    /// `large` is how large the ground of its icon is.
    fn mark(&self, mark: Mark, width: Pixels, large: f32, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let at = mark.at;
        let open = match self.app_of(&self.at) {
            Some(app) if self.is_setting(app) => at == At::Settings,
            Some(app) => at == At::App(app),
            None => self.at == at,
        };
        let (id, label) = (mark.id, mark.label);
        let icon = symbol(if open { mark.filled } else { mark.icon }).size(px(20.));
        let weight = if open {
            FontWeight::BOLD
        } else {
            ows_ui::MEDIUM
        };
        let button = row()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .relative()
            .flex_none()
            .pressed(paint.on_chrome)
            .group(id)
            .text_color(paint.on_chrome.opacity(if open { 1. } else { 0.86 }));
        // An element has one look under the pointer.
        let lit = move |mark: gpui::StyleRefinement| mark.text_color(paint.on_chrome);
        let over = |right: f32| {
            let count = self.badge(mark.waiting, cx);
            count.map(|count| count.absolute().top(px(-6.)).starts_at(px(right)))
        };
        let tile = |icon| {
            let tile = self.tile(id, large, open, cx).child(icon);
            tile.children(over(large - 16.))
        };
        // The settings stand at the foot, where a name under each would take the room of an app.
        let names = match names(width) {
            Names::Under if mark.id == "settings" => Names::None,
            names => names,
        };
        let tip = super::menu::tip(&at, &label, cx);
        let tip = tip.or_else(|| (names == Names::None).then(|| label.clone()));
        let button = button.when_some(tip, |button, tip| button.tip(tip));
        let button = match names {
            Names::None => button.rounded(px(8.)).hover(lit).child(tile(icon)),
            Names::Under => button
                .flex_col()
                .hover(lit)
                .w(width - px(4.))
                .py(px(1.))
                .gap(px(2.))
                .rounded(px(8.))
                .child(tile(icon))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .truncate()
                        // The longest name of one word still stands under its icon as a whole.
                        .text_size(px(if label.len() > LONG { 10. } else { 11. }))
                        .line_height(px(16.))
                        .font_weight(if label.len() > LONG {
                            ows_ui::MEDIUM
                        } else {
                            weight
                        })
                        .child(cut(label)),
                ),
            Names::Beside => button
                .w(width - px(16.))
                .h(px(36.))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .map(|button| match open {
                    true => button
                        .bg(paint.chrome_selected)
                        .text_color(paint.on_chrome_selected),
                    false => button.hover(|button| lit(button).bg(paint.on_chrome.opacity(0.14))),
                })
                .child(icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(weight)
                        .child(cut(label)),
                )
                .children(count(mark.waiting, cx)),
        };
        let is_app = matches!(at, At::App(_));
        let button = button.named(format!("app {id}")).on_click(cx.listener(
            move |this, click: &ClickEvent, window, cx| {
                if let At::App(entry) = at
                    && this.entries.get(entry).is_none_or(|one| one.id != id)
                {
                    return;
                }
                // The first click opens the app, and the second goes on to the next of what waits there.
                let again = click.click_count().is_multiple_of(2);
                let next = match &at {
                    At::App(entry) if again => {
                        let page = this.pages.get(entry);
                        page.and_then(|page| page.next_waiting(cx))
                    }
                    _ => None,
                };
                if !again || next.is_some() {
                    this.open(at.clone(), next, window, cx);
                }
            },
        ));
        if id == "settings" {
            return button.into_any_element();
        }
        // An app is carried to before another one, or to the end.
        let line = paint.on_chrome;
        let button = button
            .drag_over::<Carried>(move |mark, _, _, _| mark.border_t_2().border_color(line))
            .on_drop(cx.listener(move |this, carried: &Carried, _, cx| {
                let apps = moved(this.on_rail(), carried.0, is_app.then_some(id));
                this.choose_rail(Some(apps), cx);
            }));
        if !is_app {
            return button.into_any_element();
        }
        let shell = cx.entity();
        button
            .on_drag(Carried(id), |carried, _, _, cx| cx.new(|_| carried.clone()))
            .context_menu(move |menu, _, cx| Self::menu_of_app(menu, &shell, id, cx))
            .into_any_element()
    }

    /// The ground of an icon. `group` is what lights it up when the pointer is over any of it.
    fn tile(&self, group: &'static str, large: f32, open: bool, cx: &App) -> Div {
        let paint = cx.paint();
        row()
            .relative()
            .justify_center()
            .size(px(large))
            .rounded(px(8.))
            .map(|tile| {
                if open {
                    tile.bg(paint.chrome_selected)
                        .text_color(paint.on_chrome_selected)
                } else {
                    tile.group_hover(group, |tile| tile.bg(paint.on_chrome.opacity(0.14)))
                }
            })
    }

    /// The edge of the rail, which is drawn to where the person wants it, or moved with the arrows. Two clicks take it
    /// back to where it was at first.
    pub(super) fn rail_edge(
        &self,
        width: Pixels,
        window: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shell = cx.entity();
        let moved = move |moved, _: &mut Window, cx: &mut App| {
            shell.update(cx, |this, cx| {
                match moved {
                    Moved::To(wide) => {
                        this.rail = wide;
                        this.keep_rail(cx);
                    }
                    Moved::Back => {
                        this.rail = px(WIDTH);
                        keep(None, cx);
                    }
                }
                cx.notify();
            });
        };
        let label = cx.text("shell.rail.width");
        let drawn = (width, Limits::new(NARROW, widest(window)), Side::Before);
        let ink = cx.paint().on_chrome.opacity(0.7);
        edge("rail-edge", label, drawn, ink, Grip::Rail, moved, cx)
            .starts_at(width - px(GRIP / 2.))
            .named("rail-edge")
    }
    pub(super) fn draw_rail(&mut self, to: Pixels, window: Pixels, cx: &mut Context<Self>) {
        self.rail = fitting(to, window);
        cx.notify();
    }
    pub(super) fn keep_rail(&self, cx: &App) {
        keep(Some(self.rail), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_put_where_it_is_carried() {
        let apps = || ["chat", "drive", "mail"].map(str::to_owned).to_vec();
        assert_eq!(
            moved(apps(), "mail", Some("chat")),
            ["mail", "chat", "drive"]
        );
        assert_eq!(
            moved(apps(), "chat", Some("mail")),
            ["drive", "chat", "mail"]
        );
        assert_eq!(moved(apps(), "chat", None), ["drive", "mail", "chat"]);
        assert_eq!(moved(apps(), "drive", Some("drive")), apps());
        assert_eq!(
            moved(apps(), "forms", Some("gone")),
            ["chat", "drive", "mail", "forms"]
        );
    }
    #[test]
    fn what_has_no_room_is_left_out() {
        let at = |names, window: f32, apps| {
            let room = room(names, px(window), apps);
            (room.tile, room.gap, room.holds)
        };
        assert_eq!(at(Names::Under, 1000., 10), (36., 12., 11));
        // Closer first, and only then fewer.
        assert_eq!(at(Names::Under, 800., 10), (32., 6., 10));
        assert_eq!(at(Names::Under, 760., 10), (32., 6., 9));
        assert_eq!(at(Names::None, 760., 10), (36., 8., 12));
        assert_eq!(at(Names::Beside, 760., 10), (36., 2., 14));
        assert_eq!(at(Names::Under, 100., 10), (32., 6., 1));
    }
    #[test]
    fn the_names_stand_where_there_is_room() {
        let at = |width: f32, window: f32| {
            let width = fitting(px(width), px(window));
            (f32::from(width), names(width))
        };
        assert_eq!(at(70., 1400.), (70., Names::Under));
        assert_eq!(at(20., 1400.), (52., Names::None));
        assert_eq!(at(61., 1400.), (52., Names::None));
        assert_eq!(at(180., 1400.), (180., Names::Beside));
        assert_eq!(at(900., 1400.), (240., Names::Beside));
        // A small window gives the names less room, and the app keeps its own.
        assert_eq!(at(240., 800.), (176., Names::Beside));
        assert_eq!(at(240., 500.), (110., Names::Under));
        assert_eq!(at(70., 200.), (52., Names::None));
    }
}
