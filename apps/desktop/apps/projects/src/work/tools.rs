//! What stands above the tasks of a project, whatever they are drawn as: the views, the search, the conditions, the
//! order, the groups, the fields, and what was just done. The page's side is `WorkViews.tsx`.

pub mod batch;
pub mod criteria;
pub mod options;
pub mod search;
pub mod tabs;

use gpui::{
    Anchor, AnyElement, App, Context, DismissEvent, Entity, Focusable, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, menu::DropdownMenu};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    parts::{
        Worded, column, icon_button, measured, menu_choice, row, small_button, symbol,
        tiny_icon_button,
    },
    tip::Tip,
};

use super::{Filters, Opens, Work, is_grid, label, popup::popup};
use crate::sources::{Item, Kind};
use criteria::{Criteria, is_unary};
use options::Options;
use search::Search;
use tabs::tool;

/// The panel that is open under a tool.
enum Panel {
    Filters(Entity<Criteria>),
    Sorts(Entity<Criteria>),
    Options(Entity<Options>),
}
pub struct Tools {
    work: Entity<Work>,
    opens: Opens,
    search: Option<(Entity<Search>, Subscription)>,
    panel: Option<(Panel, Subscription)>,
    /// How wide it is. What fits into one line depends on it.
    room: f32,
    _heard: [Subscription; 2],
}

impl Tools {
    pub fn new(
        work: Entity<Work>,
        opens: Opens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let heard = [
            cx.observe_in(&work, window, |this, work, window, cx| {
                if this.search.is_none() && !work.read(cx).view.query.is_empty() {
                    this.look(window, cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(&work, window, |this, _, Filters(field), window, cx| {
                this.filter(field, window, cx);
            }),
        ];
        Self {
            work,
            opens,
            search: None,
            panel: None,
            room: 0.,
            _heard: heard,
        }
    }
    fn filter(&mut self, field: &str, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.clone();
        let panel = cx.new(|cx| Criteria::filters(work, field, window, cx));
        self.show(Panel::Filters(panel.clone()), &panel, window, cx);
    }
    fn sort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.clone();
        let panel = cx.new(|cx| Criteria::sorts(work, cx));
        self.show(Panel::Sorts(panel.clone()), &panel, window, cx);
    }
    fn show<V: Focusable + gpui::EventEmitter<DismissEvent> + 'static>(
        &mut self,
        panel: Panel,
        view: &Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.work.update(cx, |work, cx| work.fail(None, cx));
        let heard = cx.subscribe(view, |this, _, _: &DismissEvent, cx| this.close(cx));
        window.focus(&view.focus_handle(cx), cx);
        self.panel = Some((panel, heard));
        cx.notify();
    }
    fn close(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        cx.notify();
    }
    /// Opens the search, or takes it away with what was looked for.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.clone();
        let search = cx.new(|cx| Search::new(work, window, cx));
        let heard = cx.subscribe(&search, |this, _, _: &DismissEvent, cx| this.look_away(cx));
        window.focus(&search.focus_handle(cx), cx);
        self.search = Some((search, heard));
        cx.notify();
    }
    fn look_away(&mut self, cx: &mut Context<Self>) {
        self.search = None;
        self.work.update(cx, |work, cx| {
            if !work.view.query.is_empty() {
                work.update(|view| view.query.clear(), cx);
            }
        });
        cx.notify();
    }

    /// A tool with its words, and how much of it is in use.
    fn draw_tool(
        &self,
        id: &'static str,
        icon: &'static str,
        words: SharedString,
        count: usize,
        cx: &App,
    ) -> gpui_component::button::Button {
        let paint = cx.paint();
        let is_on = count > 0;
        tool(id)
            .when(self.room <= 710., |tool| tool.h(px(40.)).px(px(5.)))
            .when(is_on, |tool| {
                tool.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .when(!is_on, |tool| tool.text_color(paint.on_surface_variant))
            .accessibility_label(words.clone())
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .when(self.room > 440., |line| {
                        line.child(symbol(icon).size(px(16.)).flex_none())
                    })
                    .says(words)
                    .children((count > 0).then(|| {
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .says(count.to_string())
                    })),
            )
    }
    fn draw_commands(&self, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let view = &work.view;
        let grid = is_grid(view);
        let this = cx.entity().downgrade();
        let closed = move |_: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| this.close(cx));
        };
        let words = cx.text("projects.plan.search");
        let is_looking = self.search.is_some();
        let search = icon_button("search-work", "search", words)
            .size(px(34.))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(move |this, _, window, cx| match is_looking {
                true => this.look_away(cx),
                false => this.look(window, cx),
            }))
            .named("search-work");
        let filters = view.filters.len() + usize::from(!view.scope.is_empty());
        let words = label("filterTool", cx);
        let filter = self
            .draw_tool("filter-work", "filter_list", words, filters, cx)
            .on_click(cx.listener(|this, _, window, cx| this.filter("", window, cx)))
            .named("filter-work");
        let shown = match &self.panel {
            Some((Panel::Filters(shown), _)) => Some(shown),
            _ => None,
        };
        let wide = (Anchor::TopRight, 512_f32.min(self.room.max(300.)));
        let filter = popup("filters", filter, shown, wide, closed.clone(), cx);
        // On a line of their own the tools with words share what is left.
        let is_small = self.room <= 710.;
        let share = |tool: AnyElement| match is_small {
            true => column().flex_grow_1().child(tool).into_any_element(),
            false => tool,
        };
        let line = row()
            .flex_none()
            .gap(px(if is_small { 2. } else { 3. }))
            .when(is_small, Styled::w_full);
        let mut tools = vec![search.into_any_element(), share(filter)];
        if !grid {
            return line.children(tools).into_any_element();
        }
        let words = label("sortTool", cx);
        let sort = self
            .draw_tool("sort-work", "swap_vert", words, view.sorts.len(), cx)
            .on_click(cx.listener(|this, _, window, cx| this.sort(window, cx)))
            .named("sort-work");
        let shown = match &self.panel {
            Some((Panel::Sorts(shown), _)) => Some(shown),
            _ => None,
        };
        let sort = popup("sorts", sort, shown, wide, closed.clone(), cx);
        tools.push(share(sort));
        tools.push(share(self.draw_group(cx)));
        let fields = {
            let work = self.work.clone();
            self.draw_tool("fields", "tune", label("fields", cx), 0, cx)
                .on_click(move |_, window, cx| {
                    super::fields::open(&work, false, None, window, cx);
                })
                .named("fields")
        };
        tools.push(share(fields.into_any_element()));
        let more = icon_button("view-options", "more_horiz", label("viewOptions", cx))
            .size(px(34.))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(|this, _, window, cx| {
                let work = this.work.clone();
                let panel = cx.new(|cx| Options::new(work, window, cx));
                this.show(Panel::Options(panel.clone()), &panel, window, cx);
            }))
            .named("view-options-button");
        let shown = match &self.panel {
            Some((Panel::Options(shown), _)) => Some(shown),
            _ => None,
        };
        let wide = (Anchor::TopRight, 340_f32.min(self.room.max(280.)));
        tools.push(popup("options", more, shown, wide, closed, cx));
        line.children(tools).into_any_element()
    }
    fn draw_group(&self, cx: &App) -> AnyElement {
        let work = self.work.read(cx);
        let group = work.group().to_owned();
        let name = match group.is_empty() {
            true => label("group", cx),
            false => work.model.name(&group),
        };
        let is_on = usize::from(!group.is_empty());
        let paint = cx.paint();
        let state = self.work.clone();
        let button = self
            .draw_tool("group-work", "flip_to_front", label("groupTool", cx), 0, cx)
            .when(is_on > 0, |tool| {
                tool.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .dropdown_menu(move |menu, _, cx| {
                let work = state.read(cx);
                let none = (work.view.layout == "list").then(|| (String::new(), label("none", cx)));
                let fields = work.model.grouped.iter();
                let fields = fields.map(|id| (id.clone(), work.model.name(id)));
                let all = none.into_iter().chain(fields).collect::<Vec<_>>();
                all.into_iter().fold(
                    menu.label(label("group", cx))
                        .scrollable(true)
                        .max_h(px(420.)),
                    |menu, (id, name)| {
                        let state = state.clone();
                        let is_on = id == group;
                        menu.item(menu_choice(format!("group {id}"), name, is_on).on_click(
                            move |_, _, cx| {
                                state.update(cx, |work, cx| {
                                    work.update(
                                        |view| {
                                            view.group = id.clone();
                                            view.hidden.clear();
                                        },
                                        cx,
                                    );
                                });
                            },
                        ))
                    },
                )
            });
        column()
            .id("group")
            .relative()
            .flex_none()
            .tip(name)
            .child(button)
            .named("group-work")
            .into_any_element()
    }

    /// What is looked for, and each condition and sort with a way to take it away.
    fn draw_rules(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let work = self.work.read(cx);
        let view = &work.view;
        let mut rules = vec![];
        rules.extend(
            self.search
                .as_ref()
                .map(|(search, _)| search.clone().into_any_element()),
        );
        if !view.scope.is_empty() {
            let words = cx.text(match view.scope.as_str() {
                "open" => "projects.plan.focus",
                "event" => "projects.panel.kind.event",
                _ => "projects.panel.kind.task",
            });
            rules.push(self.draw_rule("scope".into(), words, Of::Scope, cx));
        }
        for (at, filter) in view.filters.iter().enumerate() {
            let near = ["@previous", "@current", "@next"].contains(&filter.value.as_str());
            let value = if filter.field == "owner" && filter.value == "@me" {
                label("mine", cx)
            } else if near && work.model.relative.contains_key(&filter.field) {
                label(&filter.value[1..], cx)
            } else {
                let option = work.model.option(&filter.field, &filter.value);
                let name = option.map_or(&filter.value, |option| &option.name);
                name.clone().into()
            };
            let mut words = format!(
                "{} \u{b7} {}",
                work.model.name(&filter.field),
                label(&filter.op, cx)
            );
            if !is_unary(&filter.op) {
                words = format!("{words} {value}");
            }
            let named = format!("rule {}", filter.field);
            let of = Of::Filter(at, filter.field.clone());
            rules.push(self.draw_rule(named, words.into(), of, cx));
        }
        let sorts = view.sorts.iter().enumerate().filter(|_| is_grid(view));
        for (at, sort) in sorts {
            let way = label(if sort.desc { "desc" } else { "asc" }, cx);
            let words = format!("{} \u{b7} {way}", work.model.name(&sort.field));
            let named = format!("sorted {}", sort.field);
            rules.push(self.draw_rule(named, words.into(), Of::Sort(at), cx));
        }
        rules
    }
    fn draw_rule(
        &self,
        named: String,
        words: SharedString,
        of: Of,
        cx: &Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let gone = format!("{} \u{b7} {words}", label("removeRule", cx));
        let taken = of.clone();
        row()
            .flex_none()
            .h(px(28.))
            .pe(px(3.))
            .rounded(px(8.))
            .bg(paint.surface_container_low)
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .child(
                div()
                    .id(SharedString::from(named.clone()))
                    .relative()
                    .max_w(px(248.))
                    .truncate()
                    .ps(px(8.))
                    .pe(px(4.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|rule| rule.bg(paint.state_hover))
                    .role(gpui::Role::Button)
                    .aria_label(words.clone())
                    .child(cut(words))
                    .on_click(cx.listener(move |this, _, window, cx| match &of {
                        Of::Scope => this.filter("", window, cx),
                        Of::Filter(_, field) => this.filter(field, window, cx),
                        Of::Sort(_) => this.sort(window, cx),
                    }))
                    .named(named.clone()),
            )
            .child(
                tiny_icon_button(SharedString::from(format!("no {named}")), "close", gone)
                    .size(px(20.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.work.update(cx, |work, cx| {
                            work.update(
                                |view| match taken {
                                    Of::Scope => view.scope.clear(),
                                    Of::Filter(at, _) if at < view.filters.len() => {
                                        view.filters.remove(at);
                                    }
                                    Of::Sort(at) if at < view.sorts.len() => {
                                        view.sorts.remove(at);
                                    }
                                    _ => {}
                                },
                                cx,
                            );
                        });
                    }))
                    .named(format!("no {named}")),
            )
            .into_any_element()
    }

    /// What was done and can be taken back, and what can be done with the chosen tasks.
    fn draw_response(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let work = self.work.read(cx);
        let grid = is_grid(&work.view);
        let is_chosen = |item: &&Item| item.kind == Kind::Task && work.selected.contains(&item.id);
        let chosen = work.items.iter().filter(is_chosen).filter(|_| grid);
        let chosen = chosen.map(|item| item.id.clone()).collect::<Vec<_>>();
        let hides = grid && !work.view.hidden.is_empty();
        let (undo, redo, busy) = (work.can_undo(), work.can_redo(), work.is_busy(cx));
        if !undo && !redo && work.told.is_none() && chosen.is_empty() && !hides {
            return None;
        }
        let quiet_tool = |id: &'static str| tool(id).text_color(paint.on_surface_variant);
        let state = &self.work;
        let batch = (!chosen.is_empty()).then(|| {
            let (work, tasks) = (state.clone(), chosen.clone());
            let words = format!("{} \u{b7} {}", label("batch", cx), chosen.len());
            let batch = small_button("batch")
                .primary()
                .h(px(34.))
                .worded(words)
                .on_click(move |_, window, cx| batch::open(&work, tasks.clone(), window, cx))
                .named("batch-button");
            let work = state.clone();
            let clear = icon_button("clear-chosen", "close", label("clear", cx))
                .on_click(move |_, _, cx| work.update(cx, |work, cx| work.select(vec![], cx)))
                .named("clear-chosen");
            row().gap(px(4.)).child(batch).child(clear)
        });
        let show = hides.then(|| {
            let work = state.clone();
            quiet_tool("show-hidden")
                .worded(label("showAll", cx))
                .on_click(move |_, _, cx| {
                    work.update(cx, |work, cx| {
                        work.update(|view| view.hidden.clear(), cx);
                    });
                })
                .named("show-hidden")
        });
        let told = work.told.clone();
        let made = told.as_ref().and_then(|told| told.task.as_ref());
        let made = made.and_then(|id| work.task(id)).cloned();
        let is_out = made
            .as_ref()
            .is_some_and(|made| !work.items.iter().any(|item| item.id == made.id));
        let is_told = told.is_some();
        let said = told.map(|told| {
            let words = match is_out {
                true => format!("{} {}", told.text, label("outsideView", cx)),
                false => told.text.to_string(),
            };
            div()
                .relative()
                .id("told")
                .role(gpui::Role::Status)
                .flex_1()
                .min_w(px(140.))
                .text_color(paint.on_surface_variant)
                .says(words)
                .named("told")
        });
        let open = made.map(|made| {
            let opens = self.opens.clone();
            quiet_tool("open-made")
                .worded(label("openCreated", cx))
                .on_click(move |_, window, cx| opens(&made, window, cx))
                .named("open-made")
        });
        let back = |id: &'static str, icon: &'static str, is_back: bool| {
            let work = state.clone();
            quiet_tool(id)
                .icon(symbol(icon).size(px(16.)).min_size(px(16.)))
                .disabled(busy)
                .accessibility_label(label(id, cx))
                .when(is_back, |button| button.worded(label(id, cx)))
                .on_click(move |_, window, cx| {
                    work.update(cx, |work, cx| work.restore(is_back, window, cx));
                })
                .named(id)
        };
        let dismiss = is_told.then(|| {
            let work = state.clone();
            icon_button("dismiss-told", "close", cx.text("projects.head.dismiss"))
                .on_click(move |_, _, cx| work.update(cx, |work, cx| work.tell(None, cx)))
                .named("dismiss-told")
        });
        Some(
            row()
                .flex_wrap()
                .gap(px(4.))
                .text_size(px(13.))
                .rounded(px(8.))
                .when(is_told, |line| {
                    line.ps(px(10.)).pe(px(4.)).bg(paint.surface_container_low)
                })
                .children(batch)
                .children(show)
                .children(said)
                .children(open)
                .children(undo.then(|| back("undo", "undo", true)))
                .children(redo.then(|| back("redo", "redo", false)))
                .children(dismiss)
                .into_any_element(),
        )
    }
}
/// What a chip of the rules stands for.
#[derive(Clone)]
enum Of {
    Scope,
    Filter(usize, String),
    Sort(usize),
}

impl Render for Tools {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let room = self.room;
        let views = self.draw_views(room, cx);
        let commands = self.draw_commands(cx);
        let rules = self.draw_rules(cx);
        let in_line = room >= 1150. && self.search.is_none();
        let (middle, below) = match rules.is_empty() {
            true => (None, None),
            false if in_line => (Some(rules), None),
            false => (None, Some(rules)),
        };
        let line = |rules: Vec<AnyElement>, id: &'static str| {
            row()
                .id(id)
                .gap(px(4.))
                .in_order()
                .overflow_x_scroll()
                .children(rules)
        };
        let first = match room <= 710. {
            true => column().gap(px(5.)).child(views).child(commands),
            false => row()
                .gap(px(12.))
                .child(
                    div()
                        .min_w_0()
                        .map(|place| match middle.is_some() {
                            true => place.flex_none().max_w(gpui::relative(0.49)),
                            false => place.flex_1(),
                        })
                        .child(views),
                )
                .children(middle.map(|rules| line(rules, "rules").flex_1().min_w_0()))
                .child(commands),
        };
        let response = self.draw_response(cx);
        let work = self.work.read(cx);
        let failed = work.problem(cx).map(|words| {
            let work = self.work.clone();
            row()
                .relative()
                .id("work-problem")
                .role(gpui::Role::Alert)
                .gap(px(4.))
                .my(px(2.))
                .text_size(px(13.))
                .text_color(paint.error)
                .child(div().min_w_0().says(words))
                .child(
                    icon_button("dismiss-problem", "close", cx.text("ui.close"))
                        .on_click(move |_, _, cx| {
                            work.update(cx, |work, cx| work.fail(None, cx));
                        })
                        .named("dismiss-problem"),
                )
                .named("work-problem")
        });
        // The search stands with what it finds over all below it.
        let below = below.map(|rules| {
            if self.search.is_some() {
                row()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(rules)
                    .into_any_element()
            } else {
                line(rules, "rules").into_any_element()
            }
        });
        column()
            .relative()
            .gap(px(5.))
            .font_weight(MEDIUM)
            .child(measured(
                |this: &mut Self, size, cx| {
                    let room = f32::from(size.width);
                    if (this.room - room).abs() > 0.5 {
                        this.room = room;
                        cx.notify();
                    }
                },
                cx,
            ))
            .child(first)
            .children(below)
            .children(response)
            .children(failed)
            .named("work-tools")
    }
}
