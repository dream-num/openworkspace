//! How the search looks: the field, the scopes with their filters, the lines, and the states in which there are none.

use super::{
    Act, Backward, CONTEXT, Down, FIELD, Leave, Left, Line, Onward, Right, Row, SCOPES, Search, Up,
    faces::face_of, rank::Of, scope::Scope, ways::ways,
};
use gpui::{
    AnyElement, App, Context, ElementId, FontWeight, IntoElement, Render, Role, SharedString,
    Window, div, list, prelude::*, px, relative,
};
use gpui_component::{
    button::ButtonVariants, input::Input, live_region::LiveRegion, menu::DropdownMenu,
    skeleton::Skeleton, spinner::Spinner,
};
use ows_client::CallError;
use ows_ui::{
    Named, Paints, Words, Workspace,
    cut::{Cut, cut_lit},
    parts::{
        Worded, column, empty, glyph, menu_item, quiet, row, small_button, symbol, tiny_button,
        tiny_icon_button,
    },
    passage::marks,
    pieces,
};

/// The size of what stands before a line, and the height of a line that says who and where under its title.
const FACE: f32 = 28.;
const HIGH: f32 = 46.;
/// The height of a line of one row, and of what stands before it.
const LOW: f32 = 36.;
const SMALL: f32 = 24.;
/// How many apps stand in one row.
const APPS: usize = 10;
/// As much of the window as it takes at most.
const TALL: f32 = 620.;

/// A text with the words that were typed set off in it.
fn lit(text: &SharedString, typed: &str, cx: &App) -> Cut {
    let ink = cx.paint().primary;
    cut_lit(text, marks(text, typed), move |found| {
        found.ink(ink).weight(FontWeight::BOLD)
    })
}

impl Search {
    fn draw_scopes(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let all = Scope::there(cx);
        let (first, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|it| it.is_first());
        let tab = |id: &'static str, text: SharedString, open: bool, cx: &App| {
            pieces::tab(id, text, open, cx)
                .h(px(36.))
                .text_size(px(13.))
        };
        let tabs = first.into_iter().map(|scope| {
            tab(scope.id(), cx.text(scope.name()), self.scope == scope, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.go_to(scope, window, cx)))
                .named(format!("scope {}", scope.id()))
                .into_any_element()
        });
        let mut tabs: Vec<_> = tabs.collect();
        if !others.is_empty() {
            let shown = others.iter().copied().find(|scope| *scope == self.scope);
            let label = cx.text(shown.map_or("shell.find.scope.more", Scope::name));
            let (view, paint) = (cx.entity(), cx.paint());
            // A tab that opens a menu, and is the open one while one of its scopes is shown.
            let more = small_button("scope-more")
                .ghost()
                // The ground under the pointer is wider than the words, which stand as far apart as the others.
                .px(px(8.))
                .mx(px(-8.))
                .text_color(if shown.is_some() {
                    paint.primary
                } else {
                    paint.on_surface_variant
                })
                .accessibility_label(label.clone())
                // The label of a button has a size of its own.
                .child(div().text_size(px(13.)).child(label))
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, cx| {
                    others.iter().fold(menu, |menu, scope| {
                        let (view, scope) = (view.clone(), *scope);
                        let name = format!("scope {}", scope.id());
                        let item = menu_item(name, scope.sign(), cx.text(scope.name()));
                        menu.item(item.on_click(move |_, window, cx| {
                            view.update(cx, |this, cx| this.go_to(scope, window, cx));
                        }))
                    })
                });
            let line = if shown.is_some() {
                paint.primary
            } else {
                gpui::transparent_black()
            };
            let place = row().relative().h(px(36.)).border_b_2().border_color(line);
            tabs.push(place.child(more).named("scope more").into_any_element());
        }
        pieces::tabs(cx)
            .key_context(SCOPES)
            .aria_label(cx.text("shell.find.scopes"))
            .h(px(36.))
            .gap(px(16.))
            .children(tabs)
    }

    /// A row as wide as the list, which gives it no more than it asks for.
    fn draw_row(&mut self, at: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = self.draw_inside(at, cx);
        column().w_full().child(row).into_any_element()
    }
    fn draw_inside(&mut self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(at).cloned() else {
            return div().into_any_element();
        };
        match row {
            Row::Offline => self.draw_offline(cx),
            Row::Head(group) => self.draw_head(group, cx),
            Row::Line(group, line) => match self.shown.get(group) {
                Some(shown) => {
                    let short = matches!(shown.of, Of::Words | Of::Places | Of::Own);
                    self.draw_line(&shown.lines[line], short, cx)
                }
                None => div().into_any_element(),
            },
            Row::Problem(group) => {
                let shown = self.shown.get(group);
                let problem = shown.and_then(|shown| Some((shown.of, shown.problem.clone()?)));
                match problem {
                    Some((Of::Kind(scope), error)) => self.draw_problem(scope, &error, cx),
                    _ => div().into_any_element(),
                }
            }
            Row::Waiting => draw_waiting(at),
            Row::Apps => self.draw_apps(cx),
            Row::Hint(text) => empty(self.scope.sign(), cx.text(text), None, cx)
                .h(px(280.))
                .named("hint")
                .into_any_element(),
            Row::Nothing => self.draw_nothing(cx),
            Row::Further => match &self.stuck {
                Some(error) => self.draw_problem(self.scope, error, cx),
                None => draw_waiting(at),
            },
        }
    }

    fn draw_head(&self, group: usize, cx: &mut Context<Self>) -> AnyElement {
        let of = self.shown[group].of;
        let name = match of {
            Of::Words => "shell.find.recent",
            Of::Places => "shell.find.places",
            Of::Best => "shell.find.best",
            Of::Kind(scope) => scope.name(),
            Of::Own => "shell.find.own",
        };
        let action = match of {
            Of::Words => Some(("clear searches".to_owned(), "shell.find.recent.clear")),
            // There is nothing more of what did not answer.
            Of::Kind(scope) if self.shown[group].problem.is_none() => {
                Some((format!("all {}", scope.id()), "shell.find.all"))
            }
            _ => None,
        };
        let action = action.map(|(id, text)| {
            tiny_button(SharedString::from(id.clone()))
                .ghost()
                // Its words end where the lines end.
                .mr(px(-8.))
                .text_color(cx.paint().on_surface_variant)
                .label(cx.text(text))
                .on_click(cx.listener(move |this, _, window, cx| match of {
                    Of::Kind(scope) => {
                        this.remember(cx);
                        this.go_to(scope, window, cx);
                    }
                    _ => {
                        this.recent.forget_all(cx);
                        this.arrange(cx);
                    }
                }))
                .named(id)
        });
        row()
            .h(px(32.))
            .pt(px(8.))
            .px(px(16.))
            .child(
                quiet(cx.text(name), cx)
                    .flex_1()
                    .font_weight(ows_ui::MEDIUM),
            )
            .children(action)
            .into_any_element()
    }

    /// A line says who and where under its title, or beside it where it is `short`.
    fn draw_line(&self, line: &Line, short: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        // What was searched for before has no words in it that were typed now.
        let typed = self.typed(cx);
        let chosen = self.chosen.as_ref() == Some(&line.key);
        let (key, clicked) = (line.key.clone(), line.clone());
        let short = short || (line.lead.is_empty() && line.snippet.is_empty());
        let high = match (short, line.lead.is_empty() || line.snippet.is_empty()) {
            (true, _) => LOW,
            (false, true) => HIGH,
            (false, false) => HIGH + 18.,
        };
        let title = if line.is_ask() {
            cut_lit(&line.title, [], |found| found)
        } else {
            lit(&line.title, &typed, cx)
        };
        let title = div().min_w_0().line_height(px(20.)).child(title);
        let small = |text: &SharedString, cx: &App| {
            div()
                .min_w_0()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(cx.paint().on_surface_variant)
                .child(lit(text, &typed, cx))
        };
        let lead = (!line.lead.is_empty()).then(|| small(&line.lead, cx));
        let snippet = (!line.snippet.is_empty() && !short).then(|| small(&line.snippet, cx));
        let said = if short {
            let title = title.flex_shrink_0().max_w(relative(0.7));
            row().gap(px(8.)).child(title).children(lead)
        } else {
            column().child(title).children(lead).children(snippet)
        };
        let said = said.flex_1().min_w_0();
        let face = row()
            .flex_none()
            .w(px(FACE))
            .justify_center()
            .child(face_of(&line.face, if short { SMALL } else { FACE }, cx));
        let sign = match &line.act {
            Act::Browse(_) => Some("open_in_new"),
            _ if chosen => Some("keyboard_return"),
            _ => None,
        };
        let ways = if chosen {
            self.draw_ways(line, cx)
        } else {
            vec![]
        };
        let end = row()
            .flex_none()
            .gap(px(8.))
            .when(!line.when.is_empty() && ways.is_empty(), |end| {
                end.child(quiet(line.when.clone(), cx).whitespace_nowrap())
            })
            .children(ways)
            .children(sign.map(|sign| {
                let sign = symbol(sign).size(px(16.));
                sign.text_color(paint.on_surface_variant)
            }));
        let body = row()
            .id(ElementId::Name(line.key.clone().into()))
            .role(Role::ListBoxOption)
            .aria_label(line.title.clone())
            .aria_selected(chosen)
            .relative()
            .mx(px(8.))
            .px(px(8.))
            .h(px(high))
            .gap(px(12.))
            .rounded(px(6.))
            .cursor_pointer()
            .when(chosen, |row| row.bg(paint.state_hover))
            .child(face)
            .child(said)
            .child(end)
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.point_at(&key, cx)))
            .on_click(cx.listener(move |this, _, window, cx| this.choose(&clicked, window, cx)))
            .named(match line.is_ask() {
                true => "found ask".to_owned(),
                false => format!("found {}", line.title),
            });
        let Act::Words(words) = &line.act else {
            return body.into_any_element();
        };
        // One that is remembered can be taken out by itself.
        let words = words.clone();
        let label = cx.text_with(
            "shell.find.recent.remove",
            &[("words", words.as_str().into())],
        );
        let forget = tiny_icon_button(
            SharedString::from(format!("forget {words}")),
            "close",
            label,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.recent.forget(&words, cx);
            this.arrange(cx);
        }))
        .named(format!("forget {}", line.title));
        body.child(forget).into_any_element()
    }

    /// The ways to whoever the chosen line is about.
    fn draw_ways(&self, line: &Line, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ways = ways(line, cx).into_iter().enumerate();
        let ways = ways.map(|(at, way)| {
            let clicked = line.clone();
            let id = SharedString::from(format!("way {at}"));
            tiny_icon_button(id, way.icon(), cx.text(way.name()))
                .when(self.way == Some(at), |button| {
                    let paint = cx.paint();
                    button
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.take(&clicked, at, window, cx);
                }))
                .named(format!("way {}", way.icon()))
                .into_any_element()
        });
        ways.collect()
    }

    fn draw_apps(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let apps = self.own.iter().filter(|line| line.key.starts_with("app "));
        // One row of them. The others are found by their names, and all of them stand on the rail or behind it.
        let apps = apps.take(APPS);
        let apps = apps.map(|line| {
            let clicked = line.clone();
            column()
                .id(ElementId::Name(line.key.clone().into()))
                .role(Role::Button)
                .aria_label(line.title.clone())
                .relative()
                .flex_1()
                .min_w_0()
                .py(px(8.))
                .gap(px(6.))
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|app| app.bg(paint.state_hover))
                .child(face_of(&line.face, 32., cx))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .child(line.title.clone()),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.choose(&clicked, window, cx)))
                .named(format!("found {}", line.title))
        });
        let apps: Vec<_> = apps.collect();
        column()
            .child(
                row()
                    .h(px(32.))
                    .pt(px(8.))
                    .px(px(16.))
                    .child(quiet(cx.text("shell.find.apps"), cx).font_weight(ows_ui::MEDIUM)),
            )
            .child(row().px(px(8.)).pb(px(4.)).children(apps))
            .into_any_element()
    }

    fn draw_offline(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        row()
            .relative()
            .mx(px(16.))
            .my(px(8.))
            .px(px(12.))
            .py(px(6.))
            .gap(px(10.))
            .rounded(px(6.))
            .bg(paint.warning_container)
            .text_color(paint.on_warning_container)
            .child(symbol("cloud_off").size(px(18.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(cx.text("shell.find.offline")),
            )
            .child(
                tiny_button("again")
                    .label(cx.text("ui.retry"))
                    .on_click(cx.listener(|this, _, _, cx| this.again(cx)))
                    .named("again"),
            )
            .named("search offline")
            .into_any_element()
    }
    /// One part that did not answer, while the others stand as they are.
    fn draw_problem(&self, scope: Scope, error: &CallError, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        row()
            .relative()
            .px(px(16.))
            .h(px(HIGH))
            .gap(px(12.))
            .child(
                row()
                    .flex_none()
                    .size(px(FACE))
                    .justify_center()
                    .child(symbol("error").size(px(20.)).text_color(paint.error)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_color(paint.on_surface_variant)
                    .child(cx.problem(error)),
            )
            .child(
                tiny_button(SharedString::from(format!("retry {}", scope.id())))
                    .label(cx.text("ui.retry"))
                    .on_click(cx.listener(move |this, _, _, cx| this.retry(scope, cx)))
                    .named(format!("retry {}", scope.id())),
            )
            .named(format!("problem {}", scope.id()))
            .into_any_element()
    }

    /// Nothing was found: what one can try is what may have kept it from being found.
    fn draw_nothing(&self, cx: &mut Context<Self>) -> AnyElement {
        let filtered = self.filters().are_set();
        let has = |scope: Scope, cx: &App| Scope::there(cx).contains(&scope);
        let clear = filtered.then(|| {
            small_button("without-filters")
                .worded(cx.text("shell.find.clearFilters"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.fill(|filters| *filters = Default::default(), window, cx);
                }))
                .named("without filters")
        });
        let typed = !self.typed(cx).is_empty();
        let wider = (typed && self.scope != Scope::All).then(|| {
            small_button("everywhere")
                .worded(cx.text("shell.find.everywhere"))
                .on_click(cx.listener(|this, _, window, cx| this.go_to(Scope::All, window, cx)))
                .named("everywhere")
        });
        let inside = typed && self.scope == Scope::All && has(Scope::Contents, cx);
        let inside = inside.then(|| {
            small_button("inside")
                .worded(cx.text("shell.find.inside"))
                .on_click(
                    cx.listener(|this, _, window, cx| this.go_to(Scope::Contents, window, cx)),
                )
                .named("inside")
        });
        let try_this = if filtered {
            "shell.find.none.filtered"
        } else if typed {
            "shell.find.none.words"
        } else {
            "shell.find.none.yet"
        };
        let what = if typed {
            "shell.find.none"
        } else {
            "shell.find.empty"
        };
        let lead = Some(cx.text(try_this));
        empty("search", cx.text(what), lead, cx)
            .h(px(320.))
            .child(
                row()
                    .gap(px(8.))
                    .children(clear)
                    .children(wider)
                    .children(inside),
            )
            .named("nothing found")
            .into_any_element()
    }

    /// The keys, and the way to the page that searches everything.
    fn draw_foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let key = |sign: &'static str, does: &str| {
            row()
                .flex_none()
                .gap(px(5.))
                .child(
                    row()
                        .justify_center()
                        .min_w(px(20.))
                        .h(px(18.))
                        .px(px(4.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(paint.outline_variant)
                        .bg(paint.surface)
                        .child(sign),
                )
                .child(cx.text(does))
        };
        let reaches = self.line().is_some_and(|line| !ways(line, cx).is_empty());
        // The search with answers is the assistant's, for who has it.
        let typed = !self.input.read(cx).value().is_empty();
        let leaves = if typed {
            "shell.find.clear"
        } else {
            "shell.find.close"
        };
        let searches = Workspace::of(cx).has("knowledge") && !self.is_offline(cx);
        let page = searches && !self.typed(cx).is_empty();
        let page = page.then(|| {
            small_button("everything")
                .ghost()
                .mr(px(-10.))
                .text_color(paint.primary)
                .icon(glyph("open_in_full"))
                .worded(cx.text("shell.find.everything"))
                .on_click(cx.listener(|this, _, window, cx| this.everything(window, cx)))
                .named("find everything")
        });
        row()
            .h(px(40.))
            .flex_none()
            .px(px(16.))
            .gap(px(14.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .bg(paint.content)
            .rounded_b(px(9.))
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .child(key("\u{2191}\u{2193}", "shell.find.move"))
            .child(key("\u{21b5}", "shell.find.open"))
            .when(reaches, |foot| {
                foot.child(key("\u{2192}", "shell.find.reach"))
            })
            .child(key("tab", "shell.find.scopes"))
            .child(key("esc", leaves))
            .child(div().flex_1())
            .children(page)
    }

    /// What a screen reader says: the line that was gone to, or else where one looks and how much is there.
    fn said(&self, cx: &App) -> SharedString {
        let line = self.line().filter(|_| self.moved);
        if let Some(line) = line {
            let way = self.way.and_then(|way| ways(line, cx).get(way).copied());
            if let Some(way) = way {
                return cx.text(way.name());
            }
            return format!("{}, {}", line.title, line.lead).into();
        }
        let scope = cx.text(self.scope.name());
        if !self.settled {
            return cx.text_with(
                "shell.find.said.waiting",
                &[("scope", scope.as_ref().into())],
            );
        }
        let count = self.lines().filter(|(_, line)| !line.is_ask()).count();
        let told = [("scope", scope.as_ref().into()), ("count", (count).into())];
        cx.text_with("shell.find.said", &told)
    }

    fn at_the_end(&self, cx: &App) -> bool {
        let input = self.input.read(cx);
        input.selected_range().is_empty() && input.cursor() == input.value().len()
    }
    /// The arrow to the right leaves the words at their end, and goes over the ways to the chosen person.
    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.line().map_or(0, |line| ways(line, cx).len());
        if count == 0 || !self.at_the_end(cx) || self.input.read(cx).is_composing() {
            return cx.propagate();
        }
        let next = self.way.map_or(0, |way| way + 1).min(count - 1);
        (self.way, self.moved) = (Some(next), true);
        cx.notify();
    }
    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let Some(way) = self.way else {
            return cx.propagate();
        };
        self.way = way.checked_sub(1);
        cx.notify();
    }
}

/// Rows of the size of what they stand for, so that nothing jumps once it is there.
fn draw_waiting(at: usize) -> AnyElement {
    let wide = [220., 160., 260., 190.][at % 4];
    row()
        .relative()
        .px(px(16.))
        .h(px(HIGH))
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .child(Skeleton::new().size(px(FACE)).rounded(px(6.))),
        )
        .child(
            column()
                .gap(px(7.))
                .child(Skeleton::new().h(px(11.)).w(px(wide)).rounded(px(3.)))
                .child(Skeleton::new().h(px(9.)).w(px(wide * 0.6)).rounded(px(3.))),
        )
        .named("waiting")
        .into_any_element()
}

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let tall = (ows_ui::frame::inner(window).size.height - px(72.)).min(px(TALL));
        let waiting = !self.settled || self.is_waiting(cx);
        let field = row()
            .key_context(FIELD)
            .h(px(44.))
            .flex_none()
            .px(px(16.))
            .gap(px(12.))
            .on_action(cx.listener(|this, _: &Up, window, cx| this.walk(-1, window, cx)))
            .on_action(cx.listener(|this, _: &Down, window, cx| this.walk(1, window, cx)))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::left))
            // Over the pictures and the titles of what is found. What says that more is coming moves nothing.
            .child(
                row()
                    .flex_none()
                    .size(px(FACE))
                    .justify_center()
                    .child(if waiting {
                        Spinner::new().into_any_element()
                    } else {
                        symbol("search").size(px(20.)).into_any_element()
                    }),
            )
            .child(
                div().flex_1().ml(px(-12.)).child(
                    Input::new(&self.input)
                        .appearance(false)
                        .cleanable(true)
                        .aria_label(cx.text("shell.find")),
                ),
            );
        let row = cx.processor(|this: &mut Self, at, window, cx| this.draw_row(at, window, cx));
        column()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Leave, window, cx| this.leave(window, cx)))
            .on_action(cx.listener(|this, _: &Onward, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &Backward, window, cx| this.step(-1, window, cx)))
            .h(tall)
            .text_size(px(14.))
            .text_color(paint.on_surface)
            .child(field)
            .child(self.draw_scopes(cx))
            .children(self.draw_chips(cx))
            .children(self.draw_filling(cx))
            .child(
                div()
                    .id("results")
                    .role(Role::ListBox)
                    .aria_label(cx.text("shell.find.results"))
                    .flex_1()
                    .min_h_0()
                    .child(list(self.list.clone(), row).size_full().py(px(4.))),
            )
            .child(self.draw_foot(cx))
            .child(
                div()
                    .absolute()
                    .size_0()
                    .overflow_hidden()
                    .child(LiveRegion::new("search-said", self.said(cx))),
            )
            .named("search-all")
    }
}
