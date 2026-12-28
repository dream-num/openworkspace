//! What the person was told: the list by what is to be done with it, and the details of what is to be decided beside
//! it. The page's is `modules/notifications/client/List.tsx`.

use crate::{
    ago::ago,
    card,
    detail::{Closed, Detail},
    followups::{self, FollowUps},
    notice, suggestion,
    told::{Counted, STATES, Told, kinds},
    words::{self, safe, title, waits},
};
use gpui::{
    Anchor, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, button::ButtonVariants, menu::DropdownMenu, scroll::ScrollableElement,
    spinner::Spinner,
};
use ows_api::notifications::{AttentionDigest, AttentionDigestInput, attention_list::Item};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, When, Words, Workspace, open, open_link,
    parts::{
        Worded, column, empty, failed, glyph, heading, icon_button, main_head, menu_words, quiet,
        resting, row, small_button, symbol, toast, toast_note, toast_problem, waiting_rows,
    },
    pick::small_choice_button,
};

/// How many come at a time.
const PAGE: i64 = 30;

pub struct Inbox {
    told: Entity<Told>,
    /// What the arrows stand on.
    at: Option<String>,
    detail: Option<(Entity<Detail>, Subscription)>,
    followed: FollowUps,
    focus: FocusHandle,
    _changes: [Subscription; 2],
}
impl EventEmitter<Counted> for Inbox {}
impl Focusable for Inbox {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Inbox {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let told = cx.new(|cx| Told::new(PAGE, false, cx));
        let changes = [
            cx.observe(&told, |_, _, cx| cx.notify()),
            cx.subscribe(&told, |_, _, _: &Counted, cx| cx.emit(Counted)),
        ];
        Self {
            told,
            at: None,
            detail: None,
            followed: FollowUps::new("list"),
            focus: cx.focus_handle(),
            _changes: changes,
        }
    }

    pub fn state(&self, cx: &App) -> &'static str {
        self.told.read(cx).state()
    }
    pub fn unread(&self, cx: &App) -> usize {
        self.told.read(cx).unread
    }
    pub fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let [state, kind, app] =
            ["status", "kind", "app"].map(|name| route.get(name).unwrap_or_default());
        if self
            .told
            .update(cx, |told, cx| told.choose(state, kind, app, cx))
        {
            self.at = None;
        }
        self.focus.focus(window, cx);
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.told.update(cx, Told::read);
    }
    fn digest(&mut self, window: &Window, cx: &mut Context<Self>) {
        let input = AttentionDigestInput::default();
        cx.call_in::<AttentionDigest>(window, input, |this, answer, window, cx| {
            match answer {
                Ok(made) if made.item_count > 0 => {
                    let given = [("count", made.item_count.into())];
                    let text = cx.text_with("notices.attention.digestCreated", &given);
                    toast(text, window, cx);
                }
                Ok(_) => toast_note(cx.text("notices.attention.digestEmpty"), window, cx),
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
        });
    }

    /// What is to be decided opens beside the list, and a suggestion as the card it is everywhere. Anything else was
    /// read by that, and leads to its place.
    fn enter(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        self.at = Some(item.id.clone());
        if suggestion::is_private(item) {
            self.detail = None;
            card::open(item, window, cx);
            return cx.notify();
        }
        let link = safe(item.link.as_deref()).map(str::to_owned);
        if !item.decision
            && !suggestion::is_one(item)
            && let Some(link) = link
        {
            if item.read_at.is_none() {
                let ids = Some(vec![item.id.clone()]);
                self.told
                    .update(cx, |told, cx| told.mark(ids, true, window, cx));
            }
            return open_link(&link, window, cx);
        }
        self.show(item.id.clone(), window, cx);
    }
    fn show(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let detail = cx.new(|cx| Detail::new(id, false, window, cx));
        let closed = cx.subscribe_in(&detail, window, |this, _, _: &Closed, window, cx| {
            this.detail = None;
            this.focus.focus(window, cx);
            this.read(cx);
            cx.notify();
        });
        self.detail = Some((detail, closed));
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.told.read(cx).list.ready().cloned();
        let list = list.unwrap_or_default();
        let at = list
            .iter()
            .position(|item| Some(&item.id) == self.at.as_ref());
        let step = |at: Option<usize>| at.and_then(|at| list.get(at)).map(|item| item.id.clone());
        match event.keystroke.key.as_str() {
            "down" => self.at = step(Some(at.map_or(0, |at| at + 1))).or(self.at.take()),
            "up" => self.at = step(at.and_then(|at| at.checked_sub(1))).or(self.at.take()),
            "enter" => {
                if let Some(item) = at.and_then(|at| list.get(at)).cloned() {
                    self.enter(&item, window, cx);
                }
            }
            "escape" if self.detail.is_some() => self.detail = None,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What can be done with an item from its row, while the pointer is over it.
    fn actions(&self, item: &Item, group: &SharedString, cx: &mut Context<Self>) -> AnyElement {
        let new = item.read_at.is_none();
        let button = |icon: &'static str, label: &str, cx: &Context<Self>| {
            icon_button(icon, icon, cx.text(label))
        };
        let (read, gone) = (item.id.clone(), item.id.clone());
        let (icon, label) = if new {
            ("drafts", "notices.markRead")
        } else {
            ("mail", "notices.markUnread")
        };
        let mark = button(icon, label, cx)
            .named(format!(
                "{} {}",
                if new { "read" } else { "unread" },
                item.id
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let ids = Some(vec![read.clone()]);
                this.told
                    .update(cx, |told, cx| told.mark(ids, new, window, cx));
            }));
        let dismiss = waits(&item.state).then(|| {
            button("archive", "notices.attention.dismiss", cx)
                .named(format!("dismiss {}", item.id))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.told
                        .update(cx, |told, cx| told.dismiss(gone.clone(), window, cx));
                }))
        });
        let paint = cx.paint();
        row()
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .p(px(2.))
            .rounded(px(6.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .shadow(resting())
            .invisible()
            .group_hover(group.clone(), |actions| actions.visible())
            .child(mark)
            .children(dismiss)
            .into_any_element()
    }

    /// Brings back what was put aside.
    fn restore(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let id = item.id.clone();
        let restore = small_button("restore")
            .ghost()
            .text_color(cx.paint().primary)
            .icon(glyph("undo"))
            .worded(cx.text("notices.restore"))
            .named(format!("restore {}", item.id))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.told
                    .update(cx, |told, cx| told.restore(id.clone(), window, cx));
            }));
        div()
            .relative()
            .flex_none()
            .self_center()
            .child(restore)
            .into_any_element()
    }

    fn entry(&self, item: &Item, when: &str, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let here = self.at.as_ref() == Some(&item.id);
        let group = SharedString::from(format!("notice {}", item.id));
        if let Some(part) = self.followed.part(item) {
            let entry = followups::entry(item, when.to_owned(), part, &self.told, cx);
            return div()
                .relative()
                .border_b_1()
                .border_color(paint.divider_soft)
                .when(here, |row| row.bg(paint.item_highlight))
                .child(entry)
                .named(group)
                .into_any_element();
        }
        let opened = item.clone();
        let acts = if item.state == "dismissed" {
            self.restore(item, cx)
        } else {
            self.actions(item, &group, cx)
        };
        row()
            .id(group.clone())
            .group(group.clone())
            .role(Role::Button)
            .aria_label(title(cx.language(), item))
            .relative()
            .items_start()
            .gap(px(12.))
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .cursor_pointer()
            .when(here, |row| row.bg(paint.item_highlight))
            .hover(|row| row.bg(paint.state_hover))
            .child(notice::row_face(item, cx))
            .child(notice::words(item, when, cx))
            .children(notice::dot(item, cx).map(|dot| dot.self_center()))
            .child(acts)
            .on_click(cx.listener(move |this, _, window, cx| this.enter(&opened, window, cx)))
            .named(group)
            .into_any_element()
    }

    fn list(&self, items: &[Item], cx: &mut Context<Self>) -> AnyElement {
        // What is to be done stands in the order of its importance, where a day says nothing.
        let told = self.told.read(cx);
        let (dated, goes_on, more) = (told.state() != "todo", told.goes_on(), told.more);
        let clock = cx.clock().clone();
        let today = clock.now().date();
        let now = clock.now().timestamp().as_millisecond();
        let day = |item: &Item| {
            let days = (today - clock.at(item.at as i64).date()).get_days();
            match days {
                ..=0 => "notices.section.today",
                1 => "notices.section.yesterday",
                _ => "notices.section.earlier",
            }
        };
        let mut rows = vec![];
        let mut last = "";
        for item in items {
            let section = day(item);
            if dated && section != last {
                last = section;
                rows.push(
                    quiet(cx.text(section), cx)
                        .px(px(16.))
                        .pt(px(16.))
                        .pb(px(4.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .into_any_element(),
                );
            }
            // Under its day the hour says it, and long ago how long.
            let at = item.at as i64;
            let when = if dated && section != "notices.section.earlier" {
                clock.time(at)
            } else {
                ago(cx.language(), at, now).to_string()
            };
            rows.push(self.entry(item, &when, cx));
        }
        column()
            .id("items")
            .relative()
            .size_full()
            .overflow_y_scrollbar()
            .child(
                column()
                    .w_full()
                    // The last one ends above the window's edge, so that the end can be seen.
                    .pb(px(32.))
                    .children(rows)
                    .when(goes_on, |list| {
                        list.child(
                            row().justify_center().p(px(10.)).child(
                                small_button("more")
                                    .worded(cx.text("notices.showMore"))
                                    .named("more")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.told.update(cx, |told, cx| told.read_on(window, cx));
                                    })),
                            ),
                        )
                    })
                    .when(more, |list| {
                        list.child(row().justify_center().p(px(10.)).child(Spinner::new()))
                    }),
            )
            .named("items")
            .into_any_element()
    }

    /// The one app whose part is shown. A press shows all of them again.
    fn only(&self, app: &str, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let name = words::told_by(cx.language(), app);
        let label = cx.text_with("notices.showAllApps", &[("app", name.as_ref().into())]);
        let told = self.told.read(cx);
        let all = Told::route(told.state(), told.kind(), "");
        row()
            .id("app-filter")
            .role(Role::Link)
            .aria_label(label)
            .relative()
            .flex_none()
            .max_w(px(200.))
            .h(px(28.))
            .gap(px(6.))
            .pl(px(12.))
            .pr(px(8.))
            .rounded_full()
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .text_size(px(13.))
            .font_weight(ows_ui::MEDIUM)
            .cursor_pointer()
            .hover(|filter| filter.underline())
            .child(div().min_w_0().child(ows_ui::cut::cut(name)))
            .child(symbol("close").size(px(16.)))
            .on_click(move |_, window, cx| open(all.clone(), window, cx))
            .named("app-filter")
            .into_any_element()
    }

    fn head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let told = self.told.read(cx);
        let (state, kind, app, unread) = (
            told.state(),
            told.kind().to_owned(),
            told.app().to_owned(),
            told.unread,
        );
        let label = STATES.iter().find(|(id, ..)| *id == state);
        let label = label.map_or("", |(_, _, label)| label);
        let only = (!app.is_empty()).then(|| self.only(&app, cx));
        let read = if unread > 0 {
            cx.text_with("notices.markAllReadCount", &[("count", unread.into())])
        } else {
            cx.text("notices.markAllRead")
        };
        let this = cx.entity();
        main_head(cx)
            .child(heading(cx.text(label)))
            .child(div().flex_1())
            .child(small_choice_button(
                "kind",
                &kind,
                kinds(cx),
                move |kind: String, window, cx| {
                    open(Told::route(state, &kind, &app), window, cx);
                },
            ))
            .children(only)
            .when(state != "dismissed", |head| {
                head.child(
                    small_button("read-all")
                        .ghost()
                        .text_color(cx.paint().primary)
                        .worded(read)
                        .disabled(unread == 0)
                        .named("read-all")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.told
                                .update(cx, |told, cx| told.mark(None, true, window, cx));
                        })),
                )
                .child(
                    icon_button("more-actions", "more_vert", cx.text("notices.moreActions"))
                        .named("more-actions")
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                            let this = this.clone();
                            let label = cx.text("notices.attention.buildDigest");
                            menu.item(menu_words("digest", label).on_click(move |_, window, cx| {
                                this.update(cx, |this, cx| this.digest(window, cx));
                            }))
                        }),
                )
            })
    }
}

impl Render for Inbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if !Workspace::of(cx).has("notifications") {
            empty("notifications_off", cx.text("notices.off"), None, cx).into_any_element()
        } else {
            let told = self.told.read(cx);
            let (state, goes_on) = (told.state(), told.goes_on());
            match &told.list.clone() {
                Loaded::Waiting => waiting_rows(8).into_any_element(),
                Loaded::Failed(error) => {
                    failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx)
                        .into_any_element()
                }
                Loaded::Ready(items) if items.is_empty() && !goes_on => {
                    let text = match state {
                        "unread" => "notices.noneUnread",
                        "todo" => "notices.noTasks",
                        "done" => "notices.noneDone",
                        "dismissed" => "notices.noneDismissed",
                        _ => "notices.none",
                    };
                    empty("notifications", cx.text(text), None, cx)
                        .relative()
                        .named("nothing")
                        .into_any_element()
                }
                Loaded::Ready(items) => {
                    self.followed.keep(items, window, cx);
                    self.list(items, cx)
                }
            }
        };
        // On a narrow window the details take the list's place.
        let narrow = ows_ui::frame::inner(window).size.width < px(1120.);
        let detail = self.detail.as_ref().map(|(detail, _)| detail.clone());
        div()
            .flex()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .when(detail.is_none() || !narrow, |page| {
                page.child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.head(cx))
                        .child(div().flex_1().min_h_0().child(content)),
                )
            })
            .children(detail.map(|detail| {
                div()
                    .h_full()
                    .map(|pane| {
                        if narrow {
                            pane.flex_1().min_w_0()
                        } else {
                            pane.flex_none()
                                .w(px(440.))
                                .border_l_1()
                                .border_color(cx.paint().outline_variant)
                        }
                    })
                    .child(detail)
            }))
    }
}
