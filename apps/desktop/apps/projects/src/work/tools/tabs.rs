//! The views of a project: the first of them as tabs, all of them in a menu, and how one is made, saved and shared.

use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, Entity, IntoElement, Render, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
};
use ows_ui::{
    Named, Paints, Words, Workspace,
    checkbox::Checkbox,
    cut::cut,
    fields::problem,
    parts::{
        Ask, Pressed, Worded, column, confirm, field, glyph, input, menu_item, menu_line, row,
        small_button, symbol,
    },
    pick::choice_field,
    tip::Tip,
};

use super::Tools;
use crate::{
    bits::{new_id, place},
    work::{
        Told, Work, key, label,
        model::{self, View},
        tone::{dot, layout_icon, layout_name},
    },
};

const LAYOUTS: [&str; 4] = ["list", "board", "gantt", "calendar"];
/// How many views stand beside each other before the menu has the rest.
const TABS: usize = 3;

/// What a view is saved as: the open one with its changes, another like it, or a new one of some layout.
#[derive(Clone, Copy, PartialEq)]
pub enum Intent {
    Edit,
    Copy,
    New(&'static str),
}

/// A view among the others: its layout, its name, whose it is and whether something in it is not saved.
struct Shown {
    view: Option<View>,
    is_team: bool,
    is_open: bool,
    is_changed: bool,
    layout: String,
    name: SharedString,
}
impl Shown {
    fn of(work: &Work, view: Option<&View>, is_team: bool, cx: &App) -> Self {
        let draft = work.draft(&key(view, is_team));
        let is_open = match (view, &work.saved) {
            (None, None) => true,
            (Some(view), Some(saved)) => view.id == saved.id && is_team == work.team,
            _ => false,
        };
        let layout = match is_open {
            true => work.view.layout.clone(),
            false => {
                let layout = draft.or(view).map(|view| view.layout.clone());
                layout.unwrap_or_else(|| "list".into())
            }
        };
        let name = view
            .map(|view| view.name.clone())
            .filter(|name| !name.is_empty());
        let name = name.map_or_else(|| layout_name(&layout, cx), SharedString::from);
        Self {
            view: view.cloned(),
            is_team,
            is_open,
            is_changed: draft.is_some(),
            layout,
            name,
        }
    }
    fn called(&self, cx: &App) -> SharedString {
        let Some(_) = self.view else {
            return self.name.clone();
        };
        let whose = if self.is_team { "team" } else { "personal" };
        format!("{} \u{b7} {}", self.name, label(whose, cx)).into()
    }
    /// What tours find it by.
    fn id(&self) -> String {
        let id = self.view.as_ref().map(|view| view.name.as_str());
        id.unwrap_or("plain").to_owned()
    }
    /// The lock of one's own, and the dot of what is not saved.
    fn marks(&self, cx: &App) -> Vec<AnyElement> {
        let is_own = self.view.is_some() && !self.is_team;
        let lock = is_own.then(|| symbol("lock").size(px(14.)).flex_none().into_any_element());
        let changed = self.is_changed.then(|| dot("blue", cx).into_any_element());
        lock.into_iter().chain(changed).collect()
    }
}

/// All views of a project, one's own first.
fn all(work: &Work, cx: &App) -> Vec<(View, bool)> {
    let own = work.own(cx).0.into_iter().map(|view| (view, false));
    let team = work.table.views.iter().cloned().map(|view| (view, true));
    own.chain(team).collect()
}

impl Tools {
    pub(super) fn draw_views(&self, room: f32, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let views = all(work, cx);
        let mut shown = views.iter().take(TABS);
        let shown = shown.by_ref().map(|(view, team)| (view.clone(), *team));
        let mut shown = shown.collect::<Vec<_>>();
        if let Some(open) = &work.saved {
            let is_open = |(view, team): &(View, bool)| view.id == open.id && *team == work.team;
            if !shown.iter().any(is_open) {
                shown.truncate(TABS - 1);
                shown.push((open.clone(), work.team));
            }
        }
        let is_dirty = work.is_dirty();
        let plain = work
            .saved
            .is_none()
            .then(|| Shown::of(work, None, false, cx));
        let tabs = plain
            .into_iter()
            .chain(
                shown
                    .iter()
                    .map(|(view, team)| Shown::of(work, Some(view), *team, cx)),
            )
            // Narrow, only the open one stands there.
            .filter(|tab| tab.is_open || room > 860.);
        let tabs = tabs.collect::<Vec<_>>();
        let tabs = tabs.into_iter().map(|tab| match tab.is_open {
            true => self.draw_open(&tab, room, cx).into_any_element(),
            false => self.draw_tab(tab, room, cx).into_any_element(),
        });
        let tabs = tabs.collect::<Vec<_>>();
        let more = (!views.is_empty()).then(|| {
            let work = self.work.clone();
            let button = tool("all-views")
                .px(px(9.))
                .accessibility_label(label("views", cx))
                .child(symbol("bookmark").size(px(16.)).flex_none())
                .dropdown_menu(move |menu, _, cx| view_menu(&work, menu, cx));
            div()
                .relative()
                .flex_none()
                .id("views")
                .tip(label("views", cx))
                .child(button)
                .named("all-views")
        });
        let is_short = room <= 820. && (room > 710. || is_dirty);
        let add = {
            let work = self.work.clone();
            let words = label("newView", cx);
            let button = tool("new-view")
                .icon(symbol("add").size(px(16.)).min_size(px(16.)))
                .map(|button| match is_short {
                    true => button.accessibility_label(words.clone()),
                    false => button.worded(words.clone()),
                })
                .dropdown_menu(move |menu, _, cx| {
                    let menu = menu.label(label("newView", cx));
                    let menu = layouts(None, menu, cx, {
                        let work = work.clone();
                        move |layout, window, cx| save(&work, Intent::New(layout), window, cx)
                    });
                    let work = work.clone();
                    menu.separator().item(
                        menu_item("copy-view", "content_copy", label("duplicateView", cx))
                            .on_click(move |_, window, cx| save(&work, Intent::Copy, window, cx)),
                    )
                });
            div().relative().flex_none().child(button).named("new-view")
        };
        let kept = is_dirty.then(|| {
            let work = self.work.clone();
            tool("save-view")
                .text_color(paint.primary)
                .icon(symbol("bookmark").size(px(16.)).min_size(px(16.)))
                .map(|button| match room <= 820. {
                    true => button.accessibility_label(label("saveView", cx)),
                    false => button.worded(label("save", cx)),
                })
                .on_click(move |_, window, cx| save(&work, Intent::Edit, window, cx))
                .named("save-view")
        });
        row()
            .min_w_0()
            .gap(px(3.))
            .child(
                row()
                    .min_w_0()
                    .gap(px(3.))
                    .when(room <= 710., Styled::flex_1)
                    .children(tabs),
            )
            .children(more)
            .child(add)
            .children(kept)
            .into_any_element()
    }
    fn draw_tab(&self, tab: Shown, room: f32, cx: &App) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let (called, id) = (tab.called(cx), tab.id());
        let marks = tab.marks(cx);
        let work = self.work.clone();
        row()
            .id(SharedString::from(format!("view {id}")))
            .relative()
            .h(px(34.))
            .min_w_0()
            .px(px(9.))
            .gap(px(6.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(paint.on_surface_variant)
            .role(gpui::Role::Button)
            .aria_label(called.clone())
            .pressed(paint.focus_ring)
            .hover(|tab| tab.bg(paint.state_hover))
            .tip(called)
            .child(symbol(layout_icon(&tab.layout)).size(px(16.)).flex_none())
            .child(
                div()
                    .min_w_0()
                    .max_w(px((room * 0.15).min(188.)))
                    .truncate()
                    .child(cut(tab.name.clone())),
            )
            .children(marks)
            .on_click(move |_, _, cx| {
                work.update(cx, |work, cx| work.open(tab.view.as_ref(), tab.is_team, cx));
            })
            .named(format!("view {id}"))
    }
    /// The open view, whose menu says how it is laid out and what becomes of it.
    fn draw_open(&self, tab: &Shown, room: f32, cx: &App) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let mut called = tab.called(cx).to_string();
        if tab.is_changed {
            called = format!("{called} \u{b7} {}", label("draftView", cx));
        }
        let most = match room {
            room if room <= 710. => room * 0.45,
            room if room <= 860. => room * 0.25,
            room => (room * 0.21).min(224.),
        };
        let work = self.work.clone();
        let button = tool("open-view")
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .accessibility_label(called)
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .child(symbol(layout_icon(&tab.layout)).size(px(16.)).flex_none())
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(most))
                            .truncate()
                            .child(cut(tab.name.clone())),
                    )
                    .children(tab.marks(cx))
                    .child(symbol("keyboard_arrow_down").size(px(16.)).flex_none()),
            )
            .dropdown_menu(move |menu, _, cx| open_menu(&work, menu, cx));
        div()
            .relative()
            .flex_none()
            .child(button)
            .named("open-view")
    }
}
/// A button above the tasks: 34 high, its words quiet until it does something.
pub fn tool(id: impl Into<SharedString>) -> gpui_component::button::Button {
    small_button(id.into())
        .ghost()
        .h(px(34.))
        .px(px(9.))
        .rounded(px(8.))
}

fn layouts(
    now: Option<&str>,
    menu: PopupMenu,
    cx: &App,
    then: impl Fn(&'static str, &mut Window, &mut App) + Clone + 'static,
) -> PopupMenu {
    LAYOUTS.into_iter().fold(menu, |menu, layout| {
        let then = then.clone();
        let entry = menu_item(
            format!("layout {layout}"),
            layout_icon(layout),
            layout_name(layout, cx),
        );
        menu.item(
            entry
                .checked(now == Some(layout))
                .on_click(move |_, window, cx| then(layout, window, cx)),
        )
    })
}
fn open_menu(work: &Entity<Work>, menu: PopupMenu, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let state = work.read(cx);
    let act = |then: fn(&Entity<Work>, &mut Window, &mut App)| {
        let work = work.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| then(&work, window, cx)
    };
    let (is_dirty, is_team) = (state.is_dirty(), state.team && state.saved.is_some());
    let menu = menu
        .check_side(gpui_component::Side::Right)
        .label(label("layout", cx));
    let menu = layouts(Some(&state.view.layout), menu, cx, {
        let work = work.clone();
        move |layout, _, cx| {
            work.update(cx, |work, cx| {
                work.update(|view| view.layout = layout.into(), cx);
            });
        }
    });
    menu.separator()
        .item(
            menu_item("keep-view", "bookmark", label("saveView", cx))
                .on_click(act(|work, window, cx| save(work, Intent::Edit, window, cx))),
        )
        .item(
            menu_item("copy-view", "content_copy", label("duplicateView", cx))
                .on_click(act(|work, window, cx| save(work, Intent::Copy, window, cx))),
        )
        .when(is_team, |menu| {
            let words = if is_dirty { "copySaved" } else { "copyView" };
            menu.item(
                menu_item("link-view", "link", label(words, cx))
                    .on_click(act(|work, _, cx| copy_link(work, cx))),
            )
        })
        .when(is_dirty, |menu| {
            menu.item(
                menu_item("restore-view", "undo", label("restoreView", cx))
                    .on_click(act(|work, _, cx| work.update(cx, Work::discard))),
            )
        })
        .item(
            menu_item("refresh", "refresh", cx.text("projects.panel.refresh"))
                .on_click(act(|work, _, cx| work.update(cx, Work::reload))),
        )
}
/// The address of a view of the team, for whoever may open the project.
fn copy_link(work: &Entity<Work>, cx: &mut App) {
    let state = work.read(cx);
    let Some(view) = &state.saved else { return };
    let route = place(&state.current.id, "progress").with("view", view.id.clone());
    let link = format!("{}/{route}", Workspace::of(cx).api.address());
    cx.write_to_clipboard(ClipboardItem::new_string(link));
    let text = cx.text("projects.pulse.copied");
    work.update(cx, |work, cx| {
        work.tell(Some(Told { text, task: None }), cx);
    });
}
fn view_menu(work: &Entity<Work>, menu: PopupMenu, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let state = work.read(cx);
    let entry = |tab: Shown, cx: &App| {
        let work = work.clone();
        let (icon, name, id) = (layout_icon(&tab.layout), tab.name.clone(), tab.id());
        let (is_team, is_changed) = (tab.view.is_some() && tab.is_team, tab.is_changed);
        let is_own = tab.view.is_some() && !is_team;
        let called = tab.called(cx);
        PopupMenuItem::element(move |_, cx| {
            menu_line()
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(240.))
                        .truncate()
                        .child(cut(name.clone())),
                )
                .children(is_own.then(|| symbol("lock").size(px(14.)).flex_none()))
                .children(is_changed.then(|| dot("blue", cx)))
                .named(format!("choose-view {id}"))
        })
        .accessibility_label(called)
        .icon(symbol(icon).size(px(18.)))
        .checked(tab.is_open)
        .on_click(move |_, _, cx| {
            work.update(cx, |work, cx| work.open(tab.view.as_ref(), tab.is_team, cx));
        })
    };
    let menu = menu
        .check_side(gpui_component::Side::Right)
        .item(entry(Shown::of(state, None, false, cx), cx));
    let views = all(state, cx);
    [("personal", false), ("team", true)]
        .into_iter()
        .fold(menu, |menu, (name, team)| {
            let some = views.iter().filter(|(_, one)| *one == team);
            let some = some.map(|(view, team)| Shown::of(state, Some(view), *team, cx));
            let mut some = some.peekable();
            if some.peek().is_none() {
                return menu;
            }
            let menu = menu.separator().label(label(name, cx));
            some.fold(menu, |menu, tab| menu.item(entry(tab, cx)))
        })
}

/// The form a view is saved with.
struct Saving {
    work: Entity<Work>,
    intent: Intent,
    /// The view that is changed, where one is.
    before: Option<View>,
    name: Entity<InputState>,
    is_team: bool,
    is_first: bool,
}
impl Saving {
    fn is_repeated(&self, cx: &App) -> bool {
        let work = self.work.read(cx);
        let wanted = self.name.read(cx).value().trim().to_lowercase();
        let but = self.replaced(cx).map(|view| view.id.clone());
        all(work, cx).iter().any(|(view, team)| {
            *team == self.is_team
                && Some(&view.id) != but.as_ref()
                && view.name.to_lowercase() == wanted
        })
    }
    /// The view itself, as long as it stays with those it belongs to.
    fn replaced(&self, cx: &App) -> Option<&View> {
        let is_team = self.work.read(cx).team;
        self.before.as_ref().filter(|_| self.is_team == is_team)
    }
    fn is_ready(&self, cx: &App) -> bool {
        let work = self.work.read(cx);
        !work.is_busy(cx)
            && !self.name.read(cx).value().trim().is_empty()
            && !self.is_repeated(cx)
            && (!self.is_team || work.can_edit())
    }
    fn commit(&self, removes: bool, window: &mut Window, cx: &mut App) {
        let replaced = self.replaced(cx).cloned();
        let work = self.work.read(cx);
        let mut entry = match self.intent {
            Intent::New(layout) => model::empty_view(layout),
            _ => work.view.clone(),
        };
        entry.id = replaced
            .as_ref()
            .map_or_else(new_id, |view| view.id.clone());
        entry.name = self.name.read(cx).value().trim().to_owned();
        let (mut views, before) = match self.is_team {
            true => (work.table.views.clone(), work.table.default_view.clone()),
            false => work.own(cx),
        };
        let at = views.iter().position(|view| view.id == entry.id);
        match at {
            Some(at) if removes => {
                views.remove(at);
            }
            Some(at) => views[at] = entry.clone(),
            None if removes => return,
            None => views.push(entry.clone()),
        }
        let first = match self.is_first && !removes {
            true => Some(entry.id.clone()),
            false => before.filter(|id| *id != entry.id),
        };
        let (is_team, table) = (self.is_team, work.table.clone());
        // What was changed is in the view now, or in the one made of it.
        let settles = replaced.is_some() || (work.saved.is_none() && self.intent == Intent::Edit);
        let done = move |work: &mut Work, cx: &mut Context<Work>| {
            if settles {
                work.discard(cx);
            }
            work.open((!removes).then_some(&entry), is_team, cx);
        };
        let work = self.work.clone();
        self.work.update(cx, |state, cx| {
            if is_team {
                let mut table = (*table).clone();
                (table.views, table.default_view) = (views, first);
                state.save_team(table, window, cx, move |work, window, cx| {
                    done(work, cx);
                    window.defer(cx, |window, cx| window.close_dialog(cx));
                });
            } else {
                state.keep_own(views, first, window, cx, move |saved, window, cx| {
                    if saved {
                        work.update(cx, |work, cx| done(work, cx));
                        window.close_dialog(cx);
                    }
                });
            }
        });
    }
}
impl Render for Saving {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let this = cx.entity();
        let whose = [(false, "personal"), (true, "team")];
        let can_share = work.can_edit();
        let whose = whose.into_iter().filter(|(team, _)| !team || can_share);
        let whose = whose.map(|(team, name)| (team, label(name, cx)));
        let choice = choice_field(
            "view-visibility",
            &self.is_team,
            whose.collect(),
            move |team, _, cx| {
                this.update(cx, |this, cx| {
                    (this.is_team, this.is_first) = (team, false);
                    cx.notify();
                });
            },
        );
        let small = |id: &str, cx: &App| {
            div()
                .text_size(px(12.))
                .text_color(paint.on_surface_variant)
                .child(label(id, cx))
        };
        let is_repeated = self.is_repeated(cx);
        let removes = self.replaced(cx).is_some().then(|| {
            row().child(
                small_button("remove-view")
                    .ghost()
                    .text_color(paint.error)
                    .icon(glyph("delete").size(px(16.)))
                    .worded(label("delete", cx))
                    .on_click(cx.listener(|_, _, window, cx| {
                        let this = cx.entity();
                        confirm(
                            label("delete", cx),
                            label("confirmRemoveView", cx),
                            label("confirm", cx),
                            true,
                            move |window, cx| {
                                this.update(cx, |this, cx| this.commit(true, window, cx));
                            },
                            window,
                            cx,
                        );
                    }))
                    .named("remove-view"),
            )
        });
        let failed = work.problem(cx).map(|words| problem(words, cx));
        let is_stale = work.is_stale() && self.intent == Intent::Edit;
        let name = label("viewName", cx);
        column()
            .gap(px(12.))
            .child(field(
                name.clone(),
                div()
                    .relative()
                    .child(ows_ui::parts::validated_input(
                        &self.name,
                        input(&self.name, cx).aria_label(name),
                        is_repeated.then(|| label("duplicate", cx)),
                        cx,
                    ))
                    .named("view-name"),
                cx,
            ))
            .child(field(label("visibility", cx), choice, cx))
            .child(
                Checkbox::new("view-first")
                    .label(label("defaultView", cx))
                    .checked(self.is_first)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.is_first = *on;
                        cx.notify();
                    }))
                    .named("view-first"),
            )
            .children(self.is_team.then(|| small("sharedHint", cx)))
            .children(is_stale.then(|| problem(label("viewConflict", cx), cx)))
            .children(failed)
            .children(removes)
    }
}
/// Asks for the name of a view and whose it is, and saves it.
pub fn save(work: &Entity<Work>, intent: Intent, window: &mut Window, cx: &mut App) {
    work.update(cx, |work, cx| work.fail(None, cx));
    let state = work.read(cx);
    let (view, is_team) = (state.view.clone(), state.team);
    let can = !state.is_stale() && (!is_team || state.can_edit());
    let before = state.saved.clone();
    let before = before.filter(|_| intent == Intent::Edit && can);
    let first = match is_team {
        true => state.table.default_view.clone(),
        false => state.own(cx).1,
    };
    let is_first = before.is_some() && first.as_ref() == Some(&view.id);
    let name = match intent {
        Intent::Copy if !view.name.is_empty() => {
            let name = view.name.chars().take(80).collect::<String>();
            let name = format!("{name} {}", label("copy", cx));
            name.chars().take(100).collect()
        }
        Intent::Edit => view.name.clone(),
        _ => String::new(),
    };
    let (title, team) = match intent {
        Intent::Copy => ("duplicateView", false),
        Intent::Edit => ("saveView", before.is_some() && is_team),
        Intent::New(_) => ("newView", false),
    };
    let line = cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(name)
            .validate(|text, _| text.chars().count() <= 100)
    });
    let focus = gpui::Focusable::focus_handle(line.read(cx), cx);
    let form = cx.new(|cx| {
        cx.observe(work, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&line, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        Saving {
            work: work.clone(),
            intent,
            before,
            name: line,
            is_team: team,
            is_first,
        }
    });
    let (shown, asked) = (form.clone(), form.clone());
    Ask::new(label(title, cx), label("save", cx))
        .width(440.)
        .ready(move |cx| asked.read(cx).is_ready(cx))
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                let saving = form.read(cx);
                if !saving.is_ready(cx) {
                    return false;
                }
                if !saving.is_team {
                    form.update(cx, |form, cx| form.commit(false, window, cx));
                    return false;
                }
                // What the team sees is agreed to first.
                let lead = match saving.is_first {
                    true => "confirmDefault",
                    false => "confirmTeam",
                };
                let form = form.clone();
                confirm(
                    label("saveForTeam", cx),
                    label(lead, cx),
                    label("saveForTeam", cx),
                    false,
                    move |window, cx| {
                        form.update(cx, |form, cx| form.commit(false, window, cx));
                    },
                    window,
                    cx,
                );
                false
            },
            window,
            cx,
        );
    window.focus(&focus, cx);
}
