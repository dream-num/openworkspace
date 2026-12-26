//! What opens under the bell, whichever app is open: the newest of what the person was told, with what can be done with
//! each at once. The shell shows it. The page's is `modules/notifications/client/Bell.tsx`.

use crate::{
    ago::ago,
    card, notice,
    told::{STATES, Told, kinds},
    words::{safe, text, title, told_by, waits},
};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyDownEvent, Render,
    Role, ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_base::actions::Cancel;
use gpui_component::{Disableable, button::ButtonVariants, scroll::ScrollableElement};
use ows_api::notifications::attention_list::Item;
use ows_ui::{
    Loaded, Named, Page, Paints, Route, When, Words, open, open_link,
    parts::{
        HEAD, Worded, column, empty, failed, icon_button, quiet as small, resting, row,
        small_button, symbol, waiting, waiting_rows,
    },
    people::person,
    pick::choice_field,
    pieces,
    quiet::{self, Quiet},
};

/// How many it begins with, and reads at a time.
const FEW: i64 = 10;
/// How far from its end the list goes on by itself.
const NEAR: f32 = 120.;

pub struct Bell {
    told: Entity<Told>,
    quiet: Entity<Quiet>,
    /// Whether the list goes on by itself at its end. It does once the person asked for more.
    flows: bool,
    /// What the arrows stand on.
    at: Option<String>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    _changes: [Subscription; 2],
}

impl Page for Bell {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
    /// The bell was pressed: the list begins at its newest, by the filters it was left with.
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !shown {
            return;
        }
        (self.flows, self.at) = (false, None);
        self.scroll = ScrollHandle::new();
        self.told.update(cx, Told::read_anew);
        self.focus.focus(window, cx);
        cx.notify();
    }
}

/// Closes the popover this stands in, as Escape does.
fn leave(window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(Cancel), cx);
}

impl Bell {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let told = cx.new(|cx| Told::new(FEW, true, cx));
        let quiet = Quiet::of(cx);
        let changes = [
            cx.observe(&told, |_, _, cx| cx.notify()),
            cx.observe(&quiet, |_, _, cx| cx.notify()),
        ];
        Self {
            told,
            quiet,
            flows: false,
            at: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _changes: changes,
        }
    }

    fn choose(&mut self, state: &str, kind: &str, cx: &mut Context<Self>) {
        if self
            .told
            .update(cx, |told, cx| told.choose(state, kind, "", cx))
        {
            (self.flows, self.at) = (false, None);
            self.scroll = ScrollHandle::new();
            cx.notify();
        }
    }

    /// What is to be decided opens over whatever the person looks at. Anything else was read by that, and leads to its
    /// place, or to the page of all of them where that is gone.
    fn enter(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        leave(window, cx);
        if item.decision {
            return card::open(item.id.clone(), window, cx);
        }
        if item.read_at.is_none() {
            let ids = Some(vec![item.id.clone()]);
            self.told
                .update(cx, |told, cx| told.mark(ids, true, window, cx));
        }
        match safe(item.link.as_deref()) {
            Some(link) => open_link(link, window, cx),
            None => open(Route::of(["notifications"]), window, cx),
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let told = self.told.read(cx);
        let list = told.list.ready().filter(|_| !told.changes()).cloned();
        let list = list.unwrap_or_default();
        let here = |item: &Item| Some(&item.id) == self.at.as_ref();
        let at = list.iter().position(here);
        let to = match event.keystroke.key.as_str() {
            _ if event.keystroke.modifiers.modified() => return,
            "down" => at.map_or(0, |at| at + 1),
            "up" => match at.and_then(|at| at.checked_sub(1)) {
                Some(to) => to,
                None => return,
            },
            "enter" if self.focus.is_focused(window) => {
                if let Some(at) = at {
                    self.enter(&list[at].clone(), window, cx);
                    cx.stop_propagation();
                }
                return;
            }
            _ => return,
        };
        if let Some(item) = list.get(to) {
            self.at = Some(item.id.clone());
            self.scroll.scroll_to_item(to);
            // Enter is the row's then, and not that of what was pressed before.
            self.focus.focus(window, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The next ones, as soon as the end of those that are there is near.
    fn flow(&mut self, window: &Window, cx: &mut Context<Self>) {
        let left = self.scroll.max_offset().y + self.scroll.offset().y;
        if self.flows && left < px(NEAR) && !self.told.read(cx).more {
            self.told.update(cx, |told, cx| told.read_on(window, cx));
        }
    }

    fn head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let told = self.told.read(cx);
        let unread = told.unread;
        let words = if unread > 0 {
            cx.text_with("notices.markAllReadCount", &[("count", unread.into())])
        } else {
            cx.text("notices.markAllRead")
        };
        let all = (told.state() != "dismissed").then(|| {
            small_button("read-all")
                .ghost()
                .px(px(8.))
                .worded(words)
                .when(unread > 0, |button| button.text_color(paint.primary))
                .disabled(unread == 0)
                .named("read-all")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.told
                        .update(cx, |told, cx| told.mark(None, true, window, cx));
                }))
        });
        let held = self.quiet.read(cx).until(cx.clock()).is_some();
        let held = if held { "ui.quiet.on" } else { "ui.quiet" };
        row()
            .flex_none()
            .h(px(HEAD))
            .pl(px(18.))
            .pr(px(12.))
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .child(cx.text("notices.title")),
            )
            .children(all)
            .child(
                icon_button("bell-quiet", "bedtime", cx.text(held))
                    .on_click(|_, window, cx| {
                        leave(window, cx);
                        quiet::ask(window, cx);
                    })
                    .named("bell-quiet"),
            )
            .child(
                icon_button("bell-settings", "settings", cx.text("notices.settings"))
                    .on_click(|_, window, cx| {
                        leave(window, cx);
                        open(Route::of(["settings", "attention"]), window, cx);
                    })
                    .named("bell-settings"),
            )
    }

    fn filters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let told = self.told.read(cx);
        let (state, kind) = (told.state(), told.kind().to_owned());
        let states = STATES.map(|(id, _, label)| {
            let open = id == state;
            pieces::tab(id, cx.text(label), open, cx)
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .when(open, |tab| tab.text_color(paint.on_surface))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let kind = this.told.read(cx).kind().to_owned();
                    this.choose(id, &kind, cx);
                }))
                .named(format!("bell {id}"))
        });
        let this = cx.entity().downgrade();
        let chosen = move |kind: String, _: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                let state = this.told.read(cx).state();
                this.choose(state, &kind, cx);
            });
        };
        column()
            .flex_none()
            .px(px(16.))
            .pb(px(10.))
            .gap(px(8.))
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(
                row()
                    .id("bell-states")
                    .role(Role::TabList)
                    .aria_label(cx.text("notices.title"))
                    .gap(px(14.))
                    .children(states),
            )
            .child(choice_field("bell-kind", &kind, kinds(cx), chosen).w(px(180.)))
    }

    /// What can be done with an item from its row. It stands at the row's foot, where it never covers the title.
    fn actions(&self, item: &Item, group: &SharedString, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let new = item.read_at.is_none();
        let (read, gone) = (item.id.clone(), item.id.clone());
        let (name, icon, label) = if new {
            ("read", "check", "notices.markRead")
        } else {
            ("unread", "mail", "notices.markUnread")
        };
        let mark = icon_button(name, icon, cx.text(label))
            .named(format!("{name} {}", item.id))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let ids = Some(vec![read.clone()]);
                this.told
                    .update(cx, |told, cx| told.mark(ids, new, window, cx));
            }));
        let dismiss = waits(&item.state).then(|| {
            icon_button("dismiss", "close", cx.text("notices.attention.dismiss"))
                .named(format!("dismiss {}", item.id))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.told
                        .update(cx, |told, cx| told.dismiss(gone.clone(), window, cx));
                }))
        });
        row()
            .absolute()
            .bottom(px(4.))
            .right(px(8.))
            .p(px(2.))
            .rounded(px(6.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .shadow(resting())
            .when(self.at.as_ref() != Some(&item.id), |actions| {
                actions
                    .invisible()
                    .group_hover(group.clone(), |actions| actions.visible())
            })
            .child(mark)
            .children(dismiss)
            .into_any_element()
    }

    /// Brings back what was put aside.
    fn restore(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let id = item.id.clone();
        div()
            .relative()
            .flex_none()
            .self_center()
            .child(
                small_button("restore")
                    .ghost()
                    .px(px(8.))
                    .text_color(cx.paint().primary)
                    .icon(ows_ui::parts::glyph("undo"))
                    .worded(cx.text("notices.restore"))
                    .named(format!("restore {}", item.id))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.told
                            .update(cx, |told, cx| told.restore(id.clone(), window, cx));
                    })),
            )
            .into_any_element()
    }

    fn entry(&self, item: &Item, first: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let language = cx.language();
        let new = item.read_at.is_none();
        let dismissed = item.state == "dismissed";
        let here = self.at.as_ref() == Some(&item.id);
        let group = SharedString::from(format!("notice {}", item.id));
        let from: SharedString = match &item.personal_agent {
            Some(agent) => agent.name.clone().into(),
            None => told_by(language, &item.app),
        };
        let now = cx.clock().now().timestamp().as_millisecond();
        let when = ago(language, item.at as i64, now);
        let ended = (!waits(&item.state) && !dismissed).then(|| {
            let state = cx.text(&format!("notices.attention.state.{}", item.state));
            pill(state, cx)
                .relative()
                .named(format!("state {}", item.state))
        });
        let behalf = item.on_behalf_of_user_name.as_deref().map(|name| {
            let given = [("name", name.into())];
            pill(cx.text_with("notices.attention.onBehalfOf", &given), cx)
        });
        let face = match (&item.personal_agent, &item.actor) {
            (None, Some(actor)) => {
                let picture = actor.picture.clone();
                person(&actor.id, actor.name.clone(), picture, 40., cx)
                    .square()
                    .into_any_element()
            }
            _ => notice::face(item, 40., cx),
        };
        let words = column()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .when(new, |title| title.font_weight(FontWeight::BOLD))
                    .child(title(language, item)),
            )
            .children(
                item.body
                    .as_ref()
                    .map(|body| small(text(language, item, body), cx).text_size(px(13.))),
            )
            .child(
                row()
                    .flex_wrap()
                    .mt(px(2.))
                    // The room of what the pointer brings.
                    .pr(px(48.))
                    .gap_x(px(6.))
                    .gap_y(px(2.))
                    .child(small(format!("{from} \u{b7} {when}"), cx).line_height(px(16.)))
                    .children(notice::level(item, cx))
                    .children(behalf)
                    .children(ended),
            );
        let dot = new.then(|| {
            div()
                .id("unread")
                .role(Role::Image)
                .aria_label(cx.text("notices.unread"))
                .flex_none()
                .mt(px(6.))
                .size(px(8.))
                .rounded_full()
                .bg(paint.primary)
        });
        let acts = if dismissed {
            self.restore(item, cx)
        } else {
            self.actions(item, &group, cx)
        };
        let opened = item.clone();
        row()
            .id(group.clone())
            .group(group.clone())
            .role(Role::Button)
            .aria_label(title(language, item))
            .relative()
            .flex_none()
            .w_full()
            .items_start()
            .gap(px(12.))
            .px(px(16.))
            .py(px(10.))
            .when(!first, |row| {
                row.border_t_1().border_color(paint.divider_soft)
            })
            .cursor_pointer()
            .when(here, |row| row.bg(paint.state_hover))
            .hover(|row| row.bg(paint.state_hover))
            .child(face)
            .child(words)
            .children(dot)
            .child(acts)
            .on_click(cx.listener(move |this, _, window, cx| this.enter(&opened, window, cx)))
            .named(group)
            .into_any_element()
    }

    /// The rows. While others are read in their place nothing can be done with them, since they are not what was
    /// chosen.
    fn list(&self, items: &[Item], cx: &mut Context<Self>) -> AnyElement {
        let changes = self.told.read(cx).changes();
        let rows: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(at, item)| self.entry(item, at == 0, cx))
            .collect();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_shrink_1()
            .min_h_0()
            .child(
                column()
                    .id("bell-items")
                    .role(Role::List)
                    .min_h_0()
                    .flex_shrink_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            .vertical_scrollbar(&self.scroll)
            .when(changes, |list| {
                list.child(div().absolute().inset_0().occlude().child(waiting(cx)))
            })
            .named("bell-items")
            .into_any_element()
    }

    /// What stands under the rows: the way to more of them, and later that more come by themselves.
    fn more(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let told = self.told.read(cx);
        if told.changes() || !(told.goes_on() || told.more) {
            return None;
        }
        if self.flows {
            let foot = row().flex_none().relative().justify_center().h(px(32.));
            let foot = if told.more {
                foot.child(waiting(cx))
            } else {
                foot.child(small(cx.text("notices.scrollMore"), cx))
            };
            return Some(foot.into_any_element());
        }
        let more = small_button("more")
            .rounded(px(14.))
            .px(px(14.))
            .text_color(cx.paint().primary)
            .worded(cx.text("notices.showMore"))
            .child(symbol("keyboard_arrow_down").size(px(16.)))
            .named("bell-more")
            .on_click(cx.listener(|this, _, window, cx| {
                this.flows = true;
                this.told.update(cx, |told, cx| told.read_on(window, cx));
                cx.notify();
            }));
        let place = row().flex_none().relative().justify_center();
        Some(place.py(px(8.)).child(more).into_any_element())
    }

    fn foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let told = self.told.read(cx);
        let all = Told::route(told.state(), told.kind(), "");
        row()
            .id("notices-page")
            .role(Role::Link)
            .aria_label(cx.text("notices.seeAll"))
            .relative()
            .tab_index(0)
            .flex_none()
            .justify_center()
            .h(px(48.))
            .gap(px(4.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .text_color(paint.primary)
            .font_weight(ows_ui::MEDIUM)
            .cursor_pointer()
            .hover(|foot| foot.bg(paint.state_hover))
            .focus_visible(|foot| foot.bg(paint.state_hover))
            .child(cx.text("notices.seeAll"))
            .child(symbol("chevron_right").size(px(18.)))
            .on_click(move |_, window, cx| {
                leave(window, cx);
                open(all.clone(), window, cx);
            })
            .named("notices-page")
    }
}

/// A quiet word at the foot of a row, such as what became of it.
fn pill(text: impl Into<SharedString>, cx: &App) -> gpui::Div {
    let words = notice::note(text, cx);
    words
        .h(px(18.))
        .px(px(6.))
        .rounded_full()
        .text_size(px(11.))
        .font_weight(FontWeight::NORMAL)
}

impl Render for Bell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (list, state, goes_on) = {
            let told = self.told.read(cx);
            (told.list.clone(), told.shown(), told.goes_on())
        };
        if self.flows && goes_on {
            // How long the list is now is known only once it was drawn.
            cx.defer_in(window, |this, window, cx| this.flow(window, cx));
        }
        let still = |place: AnyElement| div().h(px(280.)).flex_none().child(place);
        let content = match &list {
            Loaded::Waiting => still(waiting_rows(4).into_any_element()).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.told.update(cx, Told::read));
                still(failed(error, again, cx).into_any_element()).into_any_element()
            }
            Loaded::Ready(items) if items.is_empty() => {
                let text = match state {
                    "unread" => "notices.noneUnread",
                    "todo" => "notices.noTasks",
                    "done" => "notices.noneDone",
                    "dismissed" => "notices.noneDismissed",
                    _ => "notices.none",
                };
                let nothing = empty("notifications", cx.text(text), None, cx);
                still(nothing.relative().named("bell-nothing").into_any_element())
                    .into_any_element()
            }
            Loaded::Ready(items) => self.list(items, cx),
        };
        // It is as high as what it holds, up to a height at which it is a list beside the page and no page of its own.
        let most = ows_ui::frame::inner(window).size.height - px(88.);
        column()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .w(px(420.))
            .max_h(most.min(px(560.)))
            .rounded(px(8.))
            .overflow_hidden()
            .text_color(cx.paint().on_surface)
            .child(self.head(cx))
            .child(self.filters(cx))
            .child(content)
            .children(self.more(cx))
            .child(self.foot(cx))
    }
}
