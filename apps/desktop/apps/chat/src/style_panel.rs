//! Where the person chooses how messages look: a picture of the style, the presets, and the five choices they are made
//! of. The same stands in Chat's settings and in the person's own. A choice holds at once.

use crate::{
    actions::pill,
    book::Book,
    message::{bubble, face, frame},
    settings::one_after_other,
    style::{Change, Fill, Layout, Menu, Names, Preset, Side, Style, View},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Hsla, IntoElement, ParentElement, Pixels,
    Render, Role, SharedString, Stateful, Styled, Subscription, Window, div, point, prelude::*, px,
};
use ows_ui::{
    MEDIUM, Named, Paints, SettingsPart, Sides, When, Words, Workspace,
    parts::{Pressed, card, column, measured, quiet, row, small_button, symbol},
    people::person,
    pieces,
};

/// The page of the client's settings, for the client to add when it starts.
pub fn part() -> SettingsPart {
    SettingsPart {
        id: "message-style",
        name: "chat.style.title",
        icon: "chat",
        module: "chat",
        view: |_, cx| cx.new(StylePage::new).into(),
    }
}

struct StylePage(Entity<StylePanel>);
impl StylePage {
    fn new(cx: &mut Context<Self>) -> Self {
        let book = Book::shared(cx);
        Self(cx.new(|cx| StylePanel::new(book, cx)))
    }
}
impl Render for StylePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = card(cx).p(px(16.)).child(self.0.clone());
        let page = pieces::page(720.)
            .child(quiet(cx.text("chat.style.help"), cx))
            .child(card);
        div()
            .id("message-style-page")
            .relative()
            .size_full()
            .overflow_y_scroll()
            .child(page)
            .named("message-style-page")
    }
}

pub struct StylePanel {
    book: Entity<Book>,
    wide: Pixels,
    /// The preset being inspected and whether it was chosen here. Opening Custom saves nothing.
    customizing: Option<(Preset, bool)>,
    _follows: Subscription,
}
/// Under this width the cards stand two by two, and a choice stands under its name.
const NARROW: Pixels = px(480.);

impl StylePanel {
    pub fn new(book: Entity<Book>, cx: &mut Context<Self>) -> Self {
        let follows = cx.observe(&book, |_, _, cx| cx.notify());
        Self {
            book,
            wide: px(0.),
            customizing: None,
            _follows: follows,
        }
    }
    fn choose(&self, change: Change, window: &Window, cx: &mut Context<Self>) {
        self.book
            .update(cx, |book, cx| book.restyle(change, window, cx));
    }

    fn current(&self, view: &View) -> Preset {
        if self.customizing.is_some() {
            Preset::Custom
        } else {
            view.preset
        }
    }

    fn cards(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let presets = [Preset::Google, Preset::Slack, Preset::Lark, Preset::Custom];
        let cards = presets.map(|preset| self.card(preset, view, cx));
        let narrow = self.wide > px(0.) && self.wide < NARROW;
        div().tiles(if narrow { 2 } else { 4 }, cards).gap(px(8.))
    }
    fn card(&self, preset: Preset, view: &View, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let chosen = self.current(view) == preset;
        let (active, personal) = (view.preset, view.chosen);
        let (id, name, hint) = match preset {
            Preset::Google => ("google", "chat.style.google", "chat.style.googleHint"),
            Preset::Slack => ("slack", "chat.style.slack", "chat.style.slackHint"),
            Preset::Lark => ("lark", "chat.style.lark", "chat.style.larkHint"),
            Preset::Custom => ("custom", "chat.style.custom", "chat.style.customHint"),
        };
        // One's own mix is made by the choices below. Until then its card shows some mix that is no preset.
        let shown = Style::of(preset).unwrap_or(if chosen { view.style } else { MIX });
        let open = view.personal && !chosen;
        let check = chosen.then(|| symbol("check").size(px(18.)).text_color(paint.primary));
        column()
            .id(id)
            .relative()
            .min_w_0()
            .px(px(if chosen { 9. } else { 10. }))
            .pt(px(if chosen { 7. } else { 8. }))
            .pb(px(if chosen { 9. } else { 10. }))
            .rounded(px(12.))
            .role(Role::RadioButton)
            .when(open, |card| card.pressed(paint.focus_ring))
            .aria_label(cx.text(name))
            .aria_selected(chosen)
            .map(|card| match chosen {
                true => card.border_2().border_color(paint.primary),
                false => card.border_1().border_color(paint.outline_variant),
            })
            .when(!chosen && !open, |card| card.opacity(0.6))
            .when(open, |card| {
                card.hover(|card| card.bg(paint.state_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if preset == Preset::Custom {
                            this.customizing = Some((active, personal));
                        } else {
                            this.customizing = None;
                            if preset != active {
                                this.choose(Change::Preset(preset), window, cx);
                            }
                        }
                        cx.notify();
                    }))
            })
            .child(drawing(shown, cx))
            .child(
                row()
                    .mt(px(8.))
                    .min_h(px(20.))
                    .justify_between()
                    .font_weight(MEDIUM)
                    .says(cx.text(name))
                    .children(check),
            )
            .child(quiet(cx.text(hint), cx).line_height(px(16.)))
            .named(format!("style {id}"))
    }

    /// One of the five choices: what it is about, and every value written out.
    fn choice(
        &self,
        name: SharedString,
        hint: Option<SharedString>,
        values: Vec<Stateful<Div>>,
        cx: &App,
    ) -> Div {
        let narrow = self.wide > px(0.) && self.wide < NARROW;
        let head = column()
            .min_w_0()
            .flex_1()
            .child(div().font_weight(MEDIUM).says(name))
            .children(hint.map(|hint| quiet(hint, cx).line_height(px(16.))));
        let control = pieces::segments(cx).children(values);
        div()
            .along()
            .min_h(px(54.))
            .py(px(7.))
            .gap_x(px(16.))
            .gap_y(px(6.))
            .border_t_1()
            .border_color(cx.paint().divider_soft)
            .map(|line| match narrow {
                true => line.flex_col().items_to_start(),
                false => line.items_center(),
            })
            .child(head)
            .child(control)
    }
    fn value(
        &self,
        label: &'static str,
        change: Change,
        view: &View,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let paint = cx.paint();
        let style = view.style;
        let (chosen, swatch) = match change {
            Change::Others(fill) => (style.others == fill, Some(fill)),
            Change::Own(fill) => (style.own == fill, Some(fill)),
            Change::Side(side) => (style.side == side, None),
            Change::Menu(menu) => (style.menu == menu, None),
            Change::Names(names) => (style.names == names, None),
            Change::Preset(preset) => (view.preset == preset, None),
        };
        // Behind a bubble at the end of the line there is no room for a menu.
        let fits = change != Change::Menu(Menu::Beside) || style.side == Side::Start;
        let open = view.personal && fits && !chosen;
        let words = cx.text(label);
        let about = match change {
            Change::Others(_) => "others",
            Change::Own(_) => "own",
            _ => "is",
        };
        let name = format!("{about} {}", label.trim_start_matches("chat.style."));
        pieces::segment_of(SharedString::from(name.clone()), chosen, cx)
            .role(Role::RadioButton)
            .aria_label(words.clone())
            .when(!view.personal || !fits, |value| {
                value.opacity(0.5).cursor_default()
            })
            .children(swatch.map(|fill| swatch_of(fill, cx)))
            .says(words)
            .when(open, |value| {
                value.on_click(cx.listener(move |this, _, window, cx| {
                    this.choose(change, window, cx);
                }))
            })
            .when(!open && !chosen, |value| {
                value.text_color(paint.on_surface_variant)
            })
            .named(name)
    }
    fn choices(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let style = view.style;
        let fill = |fill| match fill {
            Fill::Accent => "chat.style.accent",
            Fill::Neutral => "chat.style.neutral",
            Fill::None => "chat.style.none",
        };
        let others = [Fill::Neutral, Fill::None]
            .map(|to| self.value(fill(to), Change::Others(to), view, cx));
        let own = [Fill::Accent, Fill::Neutral, Fill::None]
            .map(|to| self.value(fill(to), Change::Own(to), view, cx));
        // The side at the start of the line stands first, as on the screen.
        let side = [
            ("chat.style.start", Side::Start),
            ("chat.style.end", Side::End),
        ]
        .map(|(label, to)| self.value(label, Change::Side(to), view, cx));
        let menu = [
            ("chat.style.above", Menu::Above),
            ("chat.style.row", Menu::Row),
            ("chat.style.beside", Menu::Beside),
        ]
        .map(|(label, to)| self.value(label, Change::Menu(to), view, cx));
        let names = [
            ("chat.style.full", Names::Full),
            ("chat.style.compact", Names::Compact),
        ]
        .map(|(label, to)| self.value(label, Change::Names(to), view, cx));
        let menu_hint = cx.text(match style.side {
            Side::End => "chat.style.besideNeeds",
            Side::Start => "chat.style.menuHint",
        });
        let names_hint = cx.text(match style.names {
            Names::Full => "chat.style.fullHint",
            Names::Compact => "chat.style.compactHint",
        });
        column()
            .child(self.choice(cx.text("chat.style.others"), None, others.into(), cx))
            .child(self.choice(cx.text("chat.style.own"), None, own.into(), cx))
            .child(self.choice(cx.text("chat.style.side"), None, side.into(), cx))
            .child(self.choice(cx.text("chat.style.menu"), Some(menu_hint), menu.into(), cx))
            .child(self.choice(
                cx.text("chat.style.names"),
                Some(names_hint),
                names.into(),
                cx,
            ))
    }
    /// Whose choice it is, with the way to drop one's own.
    fn source(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let words = cx.text_with("chat.style.from", &[("level", (&view.level).into())]);
        let back = (view.personal && view.chosen).then(|| {
            small_button("reset-style")
                .label(cx.text("chat.style.reset"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.book.update(cx, |book, cx| book.unstyle(window, cx));
                }))
                .named("reset-style")
        });
        row()
            .min_h(px(32.))
            .justify_between()
            .gap(px(12.))
            .child(
                quiet(words, cx)
                    .relative()
                    .named(format!("from {}", view.level)),
            )
            .children(back)
    }
}

impl Render for StylePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.book.read(cx).style.clone();
        if !view.personal || self.customizing != Some((view.preset, view.chosen)) {
            self.customizing = None;
        }
        let quick = self.book.read(cx).quick_reactions(cx.language());
        let paint = cx.paint();
        let locked = (!view.personal).then(|| {
            let locked = cx.text("chat.style.locked");
            let words = if view.chosen {
                one_after_other(&locked, &cx.text("chat.style.kept"))
            } else {
                locked
            };
            div()
                .relative()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(paint.surface_tonal)
                .text_color(paint.on_surface_variant)
                .says(words)
                .named("style-locked")
        });
        let measure = measured(
            |this: &mut Self, size, cx| {
                if this.wide != size.width {
                    this.wide = size.width;
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .w_full()
            .gap(px(16.))
            .child(measure.absolute().size_full())
            .children(locked)
            .child(picture(view.style, self.wide, &quick, cx))
            .child(self.cards(&view, cx))
            .when(self.current(&view) == Preset::Custom, |panel| {
                panel.child(self.choices(&view, cx))
            })
            .child(self.source(&view, cx))
            .named("style-panel")
    }
}

/// A mix that is no preset.
const MIX: Style = Style {
    others: Fill::Neutral,
    own: Fill::None,
    side: Side::End,
    menu: Menu::Above,
    names: Names::Full,
};

/// The color of a bubble in small. No fill is a stroke through an empty square, so that it is not taken for white.
fn swatch_of(fill: Fill, cx: &App) -> impl IntoElement {
    let paint = cx.paint();
    let ground = match fill {
        Fill::Accent => paint.primary_container,
        Fill::Neutral => paint.surface_container_highest,
        Fill::None => gpui::transparent_black(),
    };
    let stroke = (fill == Fill::None).then(|| {
        gpui::canvas(
            |_, _, _| {},
            move |place, (), window, _| {
                let mut line = gpui::PathBuilder::stroke(px(1.));
                line.move_to(point(place.left() + px(1.), place.bottom() - px(1.)));
                line.line_to(point(place.right() - px(1.), place.top() + px(1.)));
                if let Ok(line) = line.build() {
                    window.paint_path(line, paint.outline);
                }
            },
        )
        .size_full()
    });
    div()
        .flex_none()
        .size(px(14.))
        .rounded(px(4.))
        .border_1()
        .border_color(paint.outline)
        .bg(ground)
        .children(stroke)
}

/// What a style looks like, in plain shapes: two messages of someone, one of one's own, and the menu's place.
fn drawing(style: Style, cx: &App) -> Div {
    let paint = cx.paint();
    let shape = |x: f32, y: f32, wide: f32, high: f32, round: f32, ground: Hsla| {
        div()
            .absolute()
            .starts_at(px(x))
            .top(px(y))
            .w(px(wide))
            .h(px(high))
            .rounded(px(round))
            .bg(ground)
    };
    let corner = if style.flat() { 2.5 } else { 5. };
    let face = |y: f32| shape(0., y, 10., 10., corner, paint.outline_variant);
    let message = |fill: Fill, x: f32, y: f32, wide: f32| -> Vec<Div> {
        let ground = match fill {
            Fill::Accent => paint.primary_container,
            Fill::Neutral => paint.surface_container_highest,
            Fill::None => {
                return vec![
                    shape(x, y + 1.5, wide, 3., 1.5, paint.outline),
                    shape(x, y + 7.5, wide * 0.6, 3., 1.5, paint.outline),
                ];
            }
        };
        vec![shape(x, y, wide, 12., 5., ground)]
    };
    let (x, y) = match style.menu {
        Menu::Row => (76., 13.),
        Menu::Beside => (54., 21.5),
        Menu::Above => (30., 12.5),
    };
    let menu = shape(x, y, 20., 7., 3.5, paint.surface)
        .border_1()
        .border_color(paint.outline);
    let own = match style.side {
        Side::Start => 15.,
        Side::End => 56.,
    };
    let shapes = div()
        .relative()
        .w(px(96.))
        .h(px(48.))
        .child(face(1.))
        .children(message(style.others, 15., 0., 48.))
        .children(message(style.others, 15., 17., 34.))
        .when(style.side == Side::Start, |shapes| shapes.child(face(35.)))
        .children(message(style.own, own, 34., 40.))
        .child(menu);
    row().h(px(56.)).justify_center().child(shapes)
}

/// A short conversation of a group in the style, with the menu open on its second message, in the measures of a real
/// one. It is a picture: nothing in it is pressed, and whoever listens to the screen hears one name.
fn picture(style: Style, wide: Pixels, quick: &[String], cx: &App) -> impl IntoElement {
    let paint = cx.paint();
    // Narrower than any conversation, and still what was chosen is what shows.
    let layout = Layout {
        edge: 16.,
        margin: px(0.),
        menu: style.menu,
        ..Layout::new(style, wide)
    };
    let brief = style.names == Names::Compact;
    let time = |hour: i8, minute: i8| {
        let now = cx.clock().now();
        let at = now.with().hour(hour).minute(minute).build();
        cx.clock().time_of(&at.unwrap_or(now))
    };
    let other = cx.text("chat.style.sampleName");
    let me = Workspace::of(cx).me.user.clone();
    let head = |name: SharedString, time: String, told: bool, end: bool| {
        let time = told.then(|| quiet(time, cx));
        let mut time = time;
        row()
            .h(px(20.))
            .gap(px(8.))
            .when(end && brief, |head| head.children(time.take()))
            .child(div().font_weight(MEDIUM).says(name))
            .children(time)
    };
    let said = |words: &str, mine: bool, behind: Option<Div>| {
        let end = layout.at_end(mine);
        let place = behind.map(|menu| div().relative().flex_none().size_0().child(menu));
        // What the bubble leaves free is for the menu behind it.
        let most =
            wide - px(layout.words() + layout.edge + if place.is_some() { MENU } else { 0. });
        let bubble = bubble(style.fill(mine).ground(cx), end);
        row()
            .max_w_full()
            .items_end()
            .gap(px(2.))
            .child(
                bubble
                    .when(most > px(0.), |it| it.max_w(most))
                    .says(cx.text(words)),
            )
            .children(place)
    };
    let line = |headed: bool, mine: bool, body: Div, face_of: AnyElement| {
        let end = layout.at_end(mine);
        frame(&layout, headed, mine, face_of).child(
            div()
                .along()
                .flex_1()
                .min_w_0()
                .when(end, Sides::justify_to_end)
                .child(
                    body.when(end, Sides::items_to_end)
                        .when(!end, Sides::items_to_start),
                ),
        )
    };
    let theirs = person(
        "message-style-preview",
        other.clone(),
        None::<String>,
        layout.face,
        cx,
    )
    .plain();
    let own = person(&me.id, me.name.clone(), me.picture.clone(), layout.face, cx).plain();
    let first = column()
        // Where times show on hover, it is the time of the message whose menu is open.
        .child(head(
            other,
            time(10, if brief { 25 } else { 24 }),
            true,
            false,
        ))
        .child(said("chat.style.sampleOne", false, None));
    let menu = menu(quick, cx).absolute();
    let (behind, over) = match layout.menu {
        Menu::Beside => (Some(menu.bottom_0().starts_at(px(6.))), None),
        Menu::Row => (None, Some(menu.top(px(-24.)).ends_at(px(12.)))),
        Menu::Above => (None, Some(menu.top(px(-24.)).starts_at(px(layout.words())))),
    };
    let second = column().child(said("chat.style.sampleTwo", false, behind));
    let filled = layout.menu == Menu::Row;
    let third = column()
        .child(head(
            me.name.into(),
            time(10, 27),
            !brief,
            layout.at_end(true),
        ))
        .child(said("chat.style.sampleOwn", true, None));
    let ground = filled.then(|| {
        div()
            .absolute()
            .starts_at(px(8.))
            .ends_at(px(8.))
            .top(px(if style.flat() { 0. } else { -3. }))
            .bottom(px(if style.flat() { 0. } else { 3. }))
            .rounded(px(12.))
            .bg(paint.state_hover)
    });
    let time_of_second = (!brief).then(|| {
        let level = if style.others == Fill::None { 0. } else { 8. };
        quiet(time(10, 25), cx)
            .text_size(px(11.))
            .line_height(px(20.))
            .mt(px(level))
            .whitespace_nowrap()
    });
    div()
        .id("style-preview")
        .relative()
        .w_full()
        .py(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .bg(paint.surface)
        .overflow_hidden()
        .role(Role::Image)
        .aria_label(cx.text("chat.style.preview"))
        .child(
            line(
                true,
                false,
                first,
                face(&layout, theirs, None).into_any_element(),
            )
            .pt(px(0.)),
        )
        .child(
            div().relative().children(ground).child(
                line(
                    false,
                    false,
                    second,
                    div().children(time_of_second).into_any_element(),
                )
                .children(over),
            ),
        )
        .child(line(
            true,
            true,
            third,
            face(&layout, own, None).into_any_element(),
        ))
        .named("style-preview")
}
/// How wide [`menu`] is with the gap before it.
const MENU: f32 = 210.;
/// The buttons of a message as they show, without what they do.
fn menu(quick: &[String], cx: &App) -> Div {
    let paint = cx.paint();
    let place = || row().size(px(28.)).justify_center();
    // A picture of the workspace's own is known by its name alone here.
    let quick = quick.iter().filter(|emoji| !emoji.is_ascii()).take(3);
    let quick = quick.map(|emoji| place().text_size(px(14.)).says(emoji.clone()));
    let quick: Vec<_> = quick.collect();
    let quick = (!quick.is_empty()).then(|| pill(cx).children(quick));
    let tools = ["add_reaction", "forum", "more_vert"].map(|icon| {
        let icon = symbol(icon).size(px(18.));
        place().child(icon.text_color(paint.on_surface_variant))
    });
    row()
        .gap(px(6.))
        .children(quick)
        .child(pill(cx).children(tools))
}
