//! What the person answers for: the resources they own or manage in every app, and what waits for them there.

use crate::{
    desk::margin,
    held::{Duty, Held, Source, read},
    rows::{arrow, bar, card, colors, copy, line, note, role, sign, title, way, words},
};
use gpui::{
    App, AppContext, Context, Div, Entity, FocusHandle, FontWeight, KeyDownEvent, Role,
    ScrollHandle, SharedString, Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    input::{InputEvent, InputState},
    menu::DropdownMenu,
    scroll::ScrollableElement,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Words, Workspace,
    cut::cut,
    open, open_link,
    parts::{button, column, icon_button, large, menu_choice, row, symbol, waiting},
    pieces::finder,
    texts::grouped,
};

const PAGE: usize = 20;

pub struct Duties {
    focus: FocusHandle,
    scroll: ScrollHandle,
    held: [Loaded<Held>; Source::ALL.len()],
    chosen: Option<Source>,
    limit: usize,
    query: Entity<InputState>,
    turn: usize,
    reading: usize,
    _heard: Vec<Subscription>,
}

impl Duties {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("workbench.manage.search");
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = vec![
            cx.subscribe(&query, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.limit = PAGE;
                    cx.notify();
                }
            }),
            cx.follow(
                &[
                    "workspace.request.",
                    "admin.",
                    "organization.",
                    "identity.",
                    "chat.member.",
                ],
                Self::read,
            ),
        ];
        let mut this = Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            held: Default::default(),
            chosen: None,
            limit: PAGE,
            query,
            turn: 0,
            reading: 0,
            _heard: heard,
        };
        this.read(cx);
        this
    }

    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn sources(cx: &App) -> Vec<Source> {
        let mut sources = Source::ALL.to_vec();
        sources.retain(|source| Workspace::of(cx).has(source.module()));
        sources
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let me = Workspace::of(cx).me.user.id.clone();
        let sources = Self::sources(cx);
        self.reading = sources.len();
        for source in sources {
            let me = me.clone();
            cx.work(
                move |api| read(source, &me, &api),
                move |this, answer, _| {
                    if this.turn == turn {
                        this.reading -= 1;
                        this.held[source as usize].take(answer);
                    }
                },
            );
        }
        cx.notify();
    }

    fn of(&self, source: Source) -> Option<&Held> {
        self.held[source as usize].ready()
    }

    /// `beside` is for what waits, in the card beside the resources.
    fn draw_duty(
        source: Source,
        duty: &Duty,
        first: bool,
        beside: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let id = source.id();
        let app = cx.text(&format!("workbench.manage.{id}"));
        let under = match (source, duty.detail.is_empty()) {
            (Source::Requests, _) => duty.detail.clone(),
            (_, true) => app.to_string(),
            (_, false) => format!("{app} \u{b7} {}", duty.detail),
        };
        let what = cx.text_with(
            &format!("workbench.manage.{}", duty.role),
            &[("count", duty.count.into())],
        );
        let tone = if beside {
            (paint.primary_container, paint.primary)
        } else if duty.role == "owner" {
            (paint.primary_container, paint.on_primary_container)
        } else {
            (paint.surface_tonal, paint.on_surface_variant)
        };
        let title = if duty.title.is_empty() {
            cx.text("workbench.untitled")
        } else {
            duty.title.clone().into()
        };
        let link = SharedString::from(duty.link.clone());
        line(link, title.clone(), &duty.link, first, cx)
            .child(sign(source.sign(), colors(id, cx)))
            .child(copy(title.clone(), under, cx))
            .child(role(what, tone))
            .child(row().text_color(paint.on_surface_variant).child(arrow()))
            .named(format!("duty {title}"))
    }

    fn draw_filter(&self, shown: &[(Source, usize)], cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let chosen = self.chosen;
        let name = |source: Source, cx: &App| cx.text(&format!("workbench.manage.{}", source.id()));
        let label = match chosen {
            Some(source) => name(source, cx),
            None => cx.text("workbench.manage.all"),
        };
        let options: Vec<_> = std::iter::once((None, cx.text("workbench.manage.all")))
            .chain(shown.iter().map(|(source, count)| {
                let app = name(*source, cx);
                let given = [("app", app.to_string().into()), ("count", (*count).into())];
                let label = cx.text_with("workbench.manage.appCount", &given);
                (Some(*source), label)
            }))
            .collect();
        div().relative().named("duty-filter").child(
            button("duty-filter")
                .px(px(8.))
                .border_color(cx.paint().outline)
                .rounded(px(8.))
                .accessibility_label(cx.text("workbench.manage.filter"))
                .child(
                    row()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .child(label)
                        .child(symbol("keyboard_arrow_down").size(px(18.))),
                )
                .dropdown_menu(move |menu, _, _| {
                    options.iter().fold(menu, |menu, (source, label)| {
                        let (this, source) = (this.clone(), *source);
                        let name = format!("app {}", source.map_or("all", Source::id));
                        menu.item(menu_choice(name, label.clone(), source == chosen).on_click(
                            move |_, _, cx| {
                                this.update(cx, |this, cx| {
                                    this.chosen = source;
                                    this.limit = PAGE;
                                    cx.notify();
                                })
                            },
                        ))
                    })
                }),
        )
    }

    fn draw_resources(
        &self,
        sources: &[Source],
        close: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let shown: Vec<_> = sources
            .iter()
            .filter_map(|source| Some((*source, self.of(*source)?.rows.len())))
            .filter(|(_, count)| *count > 0)
            .collect();
        let chosen = self
            .chosen
            .filter(|chosen| shown.iter().any(|(source, _)| source == chosen));
        let asked = self.query.read(cx).value().trim().to_lowercase();
        let total: usize = shown.iter().map(|(_, count)| count).sum();
        let mut rows: Vec<(Source, &Duty)> = vec![];
        for (source, _) in &shown {
            if chosen.is_some_and(|chosen| chosen != *source) {
                continue;
            }
            let app = cx.text(&format!("workbench.manage.{}", source.id()));
            let held = self.of(*source).expect("it was counted");
            rows.extend(held.rows.iter().filter_map(|duty| {
                let has = |text: &str| text.to_lowercase().contains(&asked);
                let fits = has(&duty.title) || has(&duty.detail) || has(&app);
                fits.then_some((*source, duty))
            }));
        }
        let missing: Vec<_> = sources
            .iter()
            .filter(|source| matches!(self.held[**source as usize], Loaded::Failed(_)))
            .map(|source| {
                cx.text(&format!("workbench.manage.{}", source.id()))
                    .to_string()
            })
            .collect();
        let waits = self.reading > 0;
        let lines: Vec<_> = (rows.iter().take(self.limit).enumerate())
            .map(|(at, (source, duty))| Self::draw_duty(*source, duty, at == 0, false, cx))
            .collect();
        let nothing = rows.is_empty() && !waits && missing.is_empty();
        let left = rows.len() > self.limit;
        let more = self
            .of(Source::Projects)
            .is_some_and(|projects| projects.more);
        let count = (!waits && total > 0).then(|| grouped(total as i64));
        card("resources", close, cx)
            .child(
                title(cx.text("workbench.manage.resources"), count, cx)
                    .flex_none()
                    .w_full()
                    .min_h(px(51.))
                    .pb(px(14.))
                    .mb(px(6.))
                    .border_b_1()
                    .border_color(cx.paint().outline_variant)
                    .child(div().flex_1())
                    .children((shown.len() > 1).then(|| self.draw_filter(&shown, cx))),
            )
            .children(lines)
            .children(left.then(|| {
                row().child(
                    words("duties-more", cx)
                        .role(Role::Button)
                        .aria_label(cx.text("workbench.loadMore"))
                        .child(cx.text("workbench.loadMore"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.limit += PAGE;
                            cx.notify();
                        })),
                )
            }))
            .children(waits.then(|| div().w_full().h(px(3.)).child(waiting(cx))))
            .children(nothing.then(|| self.draw_nothing(sources, !asked.is_empty(), cx)))
            .children((!missing.is_empty()).then(|| {
                let apps = missing.join(" \u{b7} ");
                let said = cx.text_with("workbench.manage.failed", &[("apps", apps.into())]);
                note(said, cx)
                    .relative()
                    .pt(px(12.))
                    .pb(px(18.))
                    .text_color(cx.paint().error)
                    .named("missing")
            }))
            .children(more.then(|| {
                let label = cx.text("workbench.manage.moreProjects");
                row().child(way("all-projects", label.clone(), "#/projects", cx).child(label))
            }))
    }

    /// Nothing is held, or nothing is called what was asked for.
    fn draw_nothing(&self, sources: &[Source], asked: bool, cx: &mut Context<Self>) -> Div {
        let has = |source: Source| sources.contains(&source);
        let said = if asked { "noMatch" } else { "empty" };
        let said = cx.text(&format!("workbench.manage.{said}"));
        let none = column().w_full().items_center().px(px(16.)).py(px(28.));
        let none = none
            .child(
                row()
                    .justify_center()
                    .size(px(44.))
                    .child(large("assignment").size(px(24.))),
            )
            .child(
                note(said, cx)
                    .max_w(px(340.))
                    .pt(px(12.))
                    .pb(px(8.))
                    .text_center(),
            );
        if asked {
            return none.child(
                words("clear-filters", cx)
                    .role(Role::Button)
                    .aria_label(cx.text("workbench.manage.reset"))
                    .child(cx.text("workbench.manage.reset"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.chosen = None;
                        this.query
                            .update(cx, |query, cx| query.set_value("", window, cx));
                        cx.notify();
                    })),
            );
        }
        let to = |name: &'static str, text: &str, icon: &'static str, link: &str| {
            let words = cx.text(&format!("workbench.manage.{text}"));
            way(name, words.clone(), link, cx)
                .child(symbol(icon).size(px(16.)))
                .child(words)
        };
        none.child(
            row()
                .gap(px(8.))
                .children(
                    has(Source::Groups)
                        .then(|| to("browse-groups", "openGroups", "group", "#/groups")),
                )
                .children(has(Source::Projects).then(|| {
                    to(
                        "browse-projects",
                        "openProjects",
                        "folder_special",
                        "#/projects",
                    )
                })),
        )
    }

    /// What waits for the person, agents without an owner, and the way to Admin: one card, or none.
    fn draw_beside(
        &self,
        sources: &[Source],
        close: bool,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let paint = cx.paint();
        let waiting = |handover: bool| -> Vec<_> {
            let held = sources
                .iter()
                .filter_map(|source| Some((*source, self.of(*source)?)));
            held.flat_map(|(source, held)| held.waiting.iter().map(move |duty| (source, duty)))
                .filter(|(_, duty)| (duty.role == "handover") == handover)
                .enumerate()
                .map(|(at, (source, duty))| Self::draw_duty(source, duty, at == 0, true, cx))
                .collect()
        };
        let (asked, handovers) = (waiting(false), waiting(true));
        let has = |source: Source| sources.contains(&source);
        let is_out = |source: Source| matches!(self.held[source as usize], Loaded::Failed(_));
        let more = self.of(Source::Requests).is_some_and(|held| held.more);
        let clear = self.reading == 0
            && asked.is_empty()
            && !is_out(Source::Requests)
            && !is_out(Source::Groups)
            && !more;
        let decides = has(Source::Requests) || has(Source::Groups);
        let hands_over = self.of(Source::Agents).is_some_and(|held| held.hands_over);
        let admin = self.of(Source::Admin).and_then(|held| held.admin.clone());
        if !decides && !hands_over && admin.is_none() {
            return None;
        }
        let asks = decides.then(|| {
            column()
                .relative()
                .w_full()
                .pb(px(12.))
                .child(
                    title(cx.text("workbench.manage.pending"), None, cx)
                        .flex_none()
                        .w_full()
                        .when(has(Source::Requests), |head| head.min_h(px(38.)))
                        .mb(px(10.))
                        .child(div().flex_1())
                        .children(has(Source::Requests).then(|| {
                            let words = cx.text("workbench.manage.requests");
                            way("all-requests", words.clone(), "#/requests", cx)
                                .child(words)
                                .child(arrow())
                        })),
                )
                .children(asked)
                .children(clear.then(|| {
                    row()
                        .w_full()
                        .p(px(16.))
                        .gap(px(10.))
                        .rounded(px(8.))
                        .bg(paint.surface_tonal)
                        .text_color(paint.on_surface_variant)
                        .child(symbol("check_circle").size(px(18.)))
                        .child(note(cx.text("workbench.manage.clear"), cx))
                }))
                .children(more.then(|| {
                    let label = cx.text("workbench.manage.moreRequests");
                    row().child(way("more-requests", label.clone(), "#/requests", cx).child(label))
                }))
                .named("waiting-for-me")
        });
        let agents = hands_over.then(|| {
            let none = handovers.is_empty();
            column()
                .relative()
                .w_full()
                .pb(px(12.))
                .when(decides, |part| {
                    part.pt(px(20.))
                        .border_t_1()
                        .border_color(paint.outline_variant)
                })
                .child(title(cx.text("workbench.manage.transfer"), None, cx).min_h(px(23.)))
                .children(handovers)
                .children(none.then(|| {
                    note(cx.text("workbench.manage.noTransfer"), cx)
                        .pt(px(12.))
                        .pb(px(18.))
                }))
                .named("handovers")
        });
        let admin = admin.map(|admin| {
            row()
                .id("admin")
                .role(Role::Link)
                .aria_label(cx.text("workbench.manage.admin"))
                .relative()
                .w_full()
                .tab_index(0)
                .min_h(px(44.))
                .px(px(11.))
                .gap(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .bg(paint.surface_tonal)
                .text_color(paint.primary)
                .hover(|line| {
                    line.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                })
                .focus_visible(|line| line.border_color(paint.focus_ring))
                .on_click(move |_, window, cx| open_link(&admin, window, cx))
                .child(symbol("admin_panel_settings").size(px(20.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(cx.text("workbench.manage.admin")),
                )
                .child(arrow())
                .named("admin")
        });
        let card = card("beside", close, cx);
        Some(
            card.pb(px(20.))
                .children(asks)
                .children(agents)
                .children(admin),
        )
    }

    fn draw_head(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let reads = self.reading > 0;
        row()
            .w_full()
            .pt(px(if narrow { 14. } else { 20. }))
            .gap(px(if narrow { 8. } else { 14. }))
            .child(
                icon_button("back", "arrow_back", cx.text("workbench.desk.title"))
                    .size(px(40.))
                    .rounded_full()
                    .on_click(|_, window, cx| back(window, cx))
                    .named("back"),
            )
            .child(
                div()
                    .id("duties-title")
                    .role(Role::Heading)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(26.))
                    .line_height(px(38.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(cut(cx.text("workbench.manage.title"))),
            )
            .child(
                words("refresh", cx)
                    .role(Role::Button)
                    .aria_label(cx.text("workbench.refresh"))
                    .px(px(12.))
                    .when(reads, |words| words.opacity(0.6).cursor_default())
                    .when(!reads, |words| {
                        words.on_click(cx.listener(|this, _, _, cx| this.read(cx)))
                    })
                    .text_color(paint.primary)
                    .child(symbol("refresh").size(px(16.)))
                    .child(cx.text("workbench.refresh")),
            )
    }
}

/// Back to the desk.
fn back(window: &mut Window, cx: &mut App) {
    open(Route::of(["workbench"]), window, cx);
}

impl Render for Duties {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sources = Self::sources(cx);
        let wide = f32::from(ows_ui::frame::inner(window).size.width);
        let (close, narrow) = (wide <= 940., wide <= 740.);
        let top = bar(cx).child(
            div()
                .relative()
                .named("duty-search")
                .child(finder(&self.query, cx).cleanable(true)),
        );
        let resources = self.draw_resources(&sources, close, cx);
        let beside = self.draw_beside(&sources, close, cx);
        let gap = px((wide * 0.013).clamp(14., 24.));
        let cards = if narrow {
            column().children(beside).child(resources)
        } else {
            let (share, least) = if close { (1.6, 280.) } else { (1.9, 316.) };
            let first = div().flex_basis(px(0.)).min_w_0().child(resources);
            let beside = beside.map(|beside| {
                let part = div().flex_basis(px(0.)).min_w(px(least));
                part.flex_grow(1.).child(beside)
            });
            row()
                .items_start()
                .child(first.flex_grow(share))
                .children(beside)
        };
        let page = column()
            .w_full()
            .px(px(margin(wide)))
            .pb(px(32.))
            .gap(gap)
            .child(self.draw_head(narrow, cx))
            .child(cards.w_full().gap(gap));
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                cx.stop_propagation();
                if this.query.read(cx).value().is_empty() {
                    back(window, cx);
                } else {
                    this.query
                        .update(cx, |query, cx| query.set_value("", window, cx));
                    this.focus.focus(window, cx);
                }
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(top)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .bg(cx.paint().page)
                    .child(
                        div()
                            .id("duties-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(page),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .named("management")
    }
}
