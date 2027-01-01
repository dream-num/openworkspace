//! Draws the text of a message: paragraphs, lists, quotes and code. It can be selected across messages, and what it
//! links to can be clicked.

mod preview;
pub use preview::with_preview;

use crate::{
    moving::{Moving, WIDE, When},
    stickers::{self, Drawn},
    text::{self, Block, Color, EVERYONE, Inline, Mark},
    wire::Person,
};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, CursorStyle, DispatchPhase, Div, Edges, Element,
    ElementId, FontFeatures, FontStyle, FontWeight, GlobalElementId, HighlightStyle, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Role, SharedString,
    StrikethroughStyle, Styled, Subscription, TextAlign, UnderlineStyle, Window, div, fill, point,
    prelude::*, px,
};
use gpui_base::{
    TextSelectionHandle, TextSelectionRegistration, TextSelectionRun, TextView, TextViewStyle,
};
use gpui_component::ActiveTheme;
use ows_ui::{
    Named, Paints, Sides, Words as _, Workspace,
    flow::Rich,
    look::hsla,
    open_link,
    parts::{column, icon_button, row},
    people,
    places::Places,
    who::{self, Card},
};
use std::{cell::Cell, ops::Range, rc::Rc};

/// The author chose one of these: what is sent names the packs' `rich-text` colors. They are drawn in a tone of the same
/// hue that can be read on the look's own ground, and black is its text color.
pub fn shade(color: Color, cx: &App) -> Hsla {
    let paint = cx.paint();
    let tone = tone(color, paint.surface.l < 0.5);
    tone.map_or(paint.on_surface, hsla)
}
fn tone(color: Color, dark: bool) -> Option<u32> {
    let (light, on_dark) = match color {
        Color::Black => return None,
        Color::Red => (0xc628_28ff, 0xff6b_60ff),
        Color::Blue => (0x1565_c0ff, 0x4dab_f5ff),
        Color::Green => (0x2e75_32ff, 0x66bb_6aff),
        Color::Yellow => (0x8a5a_00ff, 0xffc1_07ff),
        Color::Grey => (0x6161_61ff, 0xa8a8_a8ff),
    };
    Some(if dark { on_dark } else { light })
}

/// The line under what is underlined, and under a link.
pub fn line() -> UnderlineStyle {
    UnderlineStyle {
        thickness: px(1.),
        ..Default::default()
    }
}
/// What a mark makes of the letters in it: the same in a message and in the field that writes it.
pub fn dress(style: &mut HighlightStyle, mark: Mark, cx: &App) {
    match mark {
        Mark::Bold => style.font_weight = Some(FontWeight::BOLD),
        Mark::Italic => style.font_style = Some(FontStyle::Italic),
        Mark::Strike => {
            style.strikethrough = Some(StrikethroughStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        Mark::Underline => style.underline = Some(line()),
        Mark::Color(color) => style.color = Some(shade(color, cx)),
        Mark::Code => {}
    }
}

/// Where a part of a text leads.
#[derive(Clone)]
enum Leads {
    Link(SharedString),
    Person(Box<Card>),
}

/// A picture that stands in a line like a letter.
enum Picture {
    Emoji(Drawn),
    /// Whoever is named behind it.
    Face(Person),
}
/// Where a picture stands in a text, and the word that it stands for.
struct Placed {
    room: Range<usize>,
    word: String,
    picture: Picture,
}

/// A run of text laid out in one piece: what it says, how each part looks, and where it leads.
#[derive(Default)]
struct Laid<'a> {
    /// Whoever is known by an id: a name in a message is what they are called now, not what was typed.
    people: &'a [Person],
    text: String,
    styles: Vec<(Range<usize>, HighlightStyle)>,
    code: Vec<Range<usize>>,
    links: Vec<(Range<usize>, Leads)>,
    /// The parts that lie on a ground of their own, with its color and how far it reaches beside the letters.
    grounds: Vec<(Range<usize>, Hsla, f32)>,
    pictures: Vec<Placed>,
}
/// The room in a line that an emoji's picture is drawn over, 1.35 times as wide as the letters are high.
const ROOM: &str = "\u{2003}\u{2005}\u{200a}";
/// The room of a face before a name: 16 pixels where the letters have 14.
const FACE_ROOM: &str = "\u{2003}\u{2006}";
const FACE: f32 = 16.;

impl Laid<'_> {
    fn push(&mut self, words: &str, style: HighlightStyle) -> Range<usize> {
        let start = self.text.len();
        self.text.push_str(words);
        let place = start..self.text.len();
        if !words.is_empty() {
            self.styles.push((place.clone(), style));
        }
        place
    }

    fn add(&mut self, nodes: &[Inline], style: HighlightStyle, me: &str, cx: &App) {
        let paint = cx.paint();
        let named = HighlightStyle {
            color: Some(paint.primary),
            // Chinese letters have no weight of their own between the usual one and this.
            font_weight: Some(FontWeight::SEMIBOLD),
            ..style
        };
        for node in nodes {
            match node {
                Inline::Text(words) => {
                    let mut from = 0;
                    for (place, drawn) in stickers::all_within(words) {
                        self.push(&words[from..place.start], style);
                        let placed = Placed {
                            room: self.push(ROOM, style),
                            word: words[place.clone()].to_owned(),
                            picture: Picture::Emoji(drawn),
                        };
                        self.pictures.push(placed);
                        from = place.end;
                    }
                    self.push(&words[from..], style);
                }
                Inline::Code(words) => {
                    let place = self.push(words, style);
                    self.grounds
                        .push((place.clone(), paint.surface_container, 3.));
                    self.code.push(place);
                }
                Inline::Link { href, text } => {
                    let style = HighlightStyle {
                        color: Some(paint.primary),
                        underline: Some(line()),
                        ..style
                    };
                    let place = self.push(text, style);
                    self.links.push((place, Leads::Link(href.clone().into())));
                }
                Inline::Mention { kind, id, text } if kind == "person" => {
                    let known = self.people.iter().find(|person| person.id == *id);
                    let mut person = known.cloned().unwrap_or_else(|| Person {
                        id: id.clone(),
                        name: text.strip_prefix('@').unwrap_or(text).to_owned(),
                        ..Default::default()
                    });
                    if person.state.as_deref() == Some("erased") {
                        person.name = cx.text("chat.deletedUser").to_string();
                    }
                    let room = self.push(FACE_ROOM, named);
                    let name = self.push(&format!("@{}", person.name), named);
                    let place = room.start..name.end;
                    if id == me {
                        let ground = (place.clone(), paint.secondary_container, 2.);
                        self.grounds.push(ground);
                    }
                    let card = Card {
                        guest: person.external == Some(true),
                        state: person.state.clone(),
                        ..Card::person(id, &person.name).picture(person.picture.clone())
                    };
                    self.links.push((place, Leads::Person(Box::new(card))));
                    self.pictures.push(Placed {
                        room,
                        word: String::new(),
                        picture: Picture::Face(person),
                    });
                }
                Inline::Mention { text, .. } => _ = self.push(text, named),
                Inline::Everyone => _ = self.push(EVERYONE, named),
                Inline::Marked(mark, children) => {
                    let mut style = style;
                    dress(&mut style, *mark, cx);
                    self.add(children, style, me, cx);
                }
            }
        }
    }

    fn words(self, id: impl Into<SharedString>, cx: &App) -> Words {
        let id = ElementId::Name(id.into());
        let text = SharedString::from(self.text);
        let family = cx.theme().mono_font_family.clone();
        let code = self.code.into_iter().map(|place| (place, family.clone()));
        Words {
            id,
            styled: Rich::new(text.clone())
                .with_highlights(self.styles)
                .with_font_family_overrides(code.collect::<Vec<_>>()),
            text,
            links: self.links.into(),
            grounds: self.grounds,
            pictures: self.pictures,
            drawn: vec![],
        }
    }
}

fn markdown(id: &str, source: &SharedString, cx: &App) -> TextView {
    let paint = cx.paint();
    let theme = cx.theme();
    let radius = theme.semantic_tokens().radius.md;
    // Actions float over the top-right corner. Reserve a line for them even in a
    // bubble as narrow as the first line of code.
    let mut code = gpui::StyleRefinement::default()
        .rounded(radius)
        .pt(px(40.))
        .whitespace_nowrap();
    code.overflow.x = Some(gpui::Overflow::Scroll);
    let mut table = gpui::StyleRefinement::default().rounded(radius);
    table.overflow.x = Some(gpui::Overflow::Scroll);
    let head = gpui::StyleRefinement::default()
        .bg(theme.table_head)
        .text_color(paint.on_surface)
        .font_weight(ows_ui::MEDIUM);
    // Match .ch-markdown. A heading in a bubble starts on the next line,
    // without the space a document reserves for a new section.
    let style = TextViewStyle::from_theme(&gpui_base::Theme::global(cx))
        .with_paragraph_gap(gpui::rems(0.25))
        .with_heading(|level| {
            let scale = match level {
                1 => 1.5,
                2 => 1.3,
                3 => 1.15,
                _ => 1.,
            };
            gpui::StyleRefinement::default()
                .pt(px(0.))
                .text_size(px(14. * scale))
                .line_height(gpui::relative(1.3))
                .font_weight(FontWeight::BOLD)
        })
        .with_link(theme.link)
        .with_link_hover(theme.link_hover)
        .with_code_background(theme.muted)
        .with_code_block(code)
        .with_table(table)
        .with_table_head(head)
        .with_table_row_hover(theme.table_hover)
        .with_list_style(gpui::StyleRefinement::default().text_color(paint.on_surface));
    ows_ui::markdown::styled(
        SharedString::from(format!("{id} markdown")),
        source.clone(),
        style,
    )
    .code_block_actions(|block, _, cx| {
        let text = block.code();
        let copy = icon_button("copy-code", "content_copy", cx.text("ui.copyCode")).on_click(
            move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()))
            },
        );
        row()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(cx.paint().on_surface_variant)
            .children(
                block
                    .lang()
                    .map(|lang| div().max_w(px(88.)).truncate().says(lang)),
            )
            .child(copy)
    })
}

/// The blocks of a message, one under the other, by the measures of the page (`modules/chat/client/chat.css`). `id`
/// tells one message's text from another's, and `people` are those whose names are known here.
pub fn blocks(id: &str, blocks: &[Block], people: &[Person], window: &Window, cx: &App) -> Div {
    let paint = cx.paint();
    let whole = column().min_w_0().line_height(px(20.));
    if let Some(rows) = text::table(blocks) {
        let height = ows_ui::frame::inner(window).size.height * 0.42;
        return whole.child(table(id, &rows, height, cx));
    }
    let me = &Workspace::of(cx).me.user.id;
    let line = |at: String, nodes: &[Inline]| {
        let mut laid = Laid {
            people,
            ..Default::default()
        };
        laid.add(nodes, HighlightStyle::default(), me, cx);
        laid.words(format!("{id} {at}"), cx)
    };
    let mut before = None;
    whole.children(blocks.iter().enumerate().map(|(at, block)| {
        let last = before.replace(block);
        let follows = matches!(last, Some(Block::Paragraph(_)));
        // What stands on a ground or behind a bar of its own keeps the same distance above and below.
        let set_off = |block: &Block| matches!(block, Block::Quote(_) | Block::Code(_));
        let both = matches!((last, block), (Some(Block::Quote(_)), Block::Quote(_)));
        let apart = last.is_some_and(|last| !both && (set_off(last) || set_off(block)));
        let drawn = match block {
            Block::Markdown(source) => div().min_w_0().max_w_full().child(markdown(id, source, cx)),
            Block::Paragraph(nodes) => div()
                .min_w_0()
                .when(follows, |words| words.mt(px(4.)))
                .child(line(at.to_string(), nodes)),
            // The lines of a quote have no space between them, so that their bars are one.
            Block::Quote(nodes) => div()
                .min_w_0()
                .ps(px(10.))
                .border_s(px(3.))
                .border_color(paint.outline)
                .child(line(at.to_string(), nodes)),
            Block::Code(code) => {
                let mut laid = Laid::default();
                let place = laid.push(code, HighlightStyle::default());
                laid.code.push(place);
                let words = laid.words(format!("{id} {at}"), cx);
                // A line of code is never broken: a long one is scrolled.
                let scrolled = div()
                    .id(SharedString::from(format!("{id} {at} code")))
                    .max_w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(paint.surface_container)
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .whitespace_nowrap()
                    .text_size(px(13.))
                    .text_left()
                    .child(div().flex().child(div().flex_none().child(words)));
                div().along().min_w_0().child(scrolled)
            }
            Block::List { ordered, items } => {
                let items = items.iter().enumerate().map(|(number, nodes)| {
                    let sign = if *ordered {
                        format!("{}.", number + 1)
                    } else {
                        "\u{2022}".to_owned()
                    };
                    let sign = div()
                        .w(px(24.))
                        .pe(px(6.))
                        .flex_none()
                        .text_end()
                        .whitespace_nowrap()
                        .says(sign);
                    row().items_start().child(sign).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(line(format!("{at}.{number}"), nodes)),
                    )
                });
                column().mt(px(4.)).children(items.collect::<Vec<_>>())
            }
        };
        drawn.when(apart, |block| block.mt(px(8.)))
    }))
}

/// Cells that were copied from a sheet. They are laid out by columns, each as wide as its widest cell, and all rows
/// have one height, so that they stand in line without being measured.
fn table(id: &str, rows: &[Vec<&str>], height: Pixels, cx: &App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let columns = rows.first().map_or(0, Vec::len);
    let columns = (0..columns).map(|column_at| {
        let cells = rows.iter().enumerate().map(|(at, row)| {
            let mut laid = Laid::default();
            laid.push(row[column_at], HighlightStyle::default());
            div()
                .h(px(33.))
                .px(px(10.))
                .py(px(6.))
                .border_t_1()
                .border_color(paint.outline_variant)
                .when(at % 2 == 1, |cell| cell.bg(paint.state_hover))
                .child(laid.words(format!("{id} {at}:{column_at}"), cx))
        });
        column()
            .flex_none()
            .border_s_1()
            .border_color(paint.outline_variant)
            .children(cells)
    });
    // Digits of one width stand under each other.
    let digits = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    let cells = row()
        .flex_none()
        .border_e_1()
        .border_b_1()
        .border_color(paint.outline_variant)
        .font_features(digits)
        .whitespace_nowrap()
        .children(columns.collect::<Vec<_>>());
    div()
        .id(SharedString::from(format!("{id} table")))
        .relative()
        .max_w_full()
        .max_h(height)
        .overflow_scroll()
        .restrict_scroll_to_axis()
        .child(div().along().child(cells))
        .named("table")
}

/// Text that is selected with what stands around it, and whose links open.
pub struct Words {
    id: ElementId,
    text: SharedString,
    styled: Rich,
    links: Rc<[(Range<usize>, Leads)]>,
    grounds: Vec<(Range<usize>, Hsla, f32)>,
    pictures: Vec<Placed>,
    drawn: Vec<AnyElement>,
}

/// What stays between two frames.
#[derive(Clone)]
pub struct Kept {
    selection: TextSelectionHandle,
    /// The link the mouse went down on, and whether it is over one.
    pressed: Rc<Cell<Option<usize>>>,
    over: Rc<Cell<bool>>,
    _refresh: Rc<Subscription>,
}

impl Words {
    /// What a part of the text says, with the words that pictures stand for.
    fn said(&self, part: Range<usize>) -> String {
        let mut said = String::new();
        let mut from = part.start;
        for Placed { room, word, .. } in &self.pictures {
            if room.start < part.end && from < room.end {
                said.push_str(&self.text[from..room.start.max(from)]);
                said.push_str(word);
                from = room.end;
            }
        }
        said + &self.text[from..part.end.max(from)]
    }
}

impl Element for Words {
    type RequestLayoutState = Kept;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Label)
    }
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        node.set_value(stickers::in_letters(&self.said(0..self.text.len())));
    }

    fn request_layout(
        &mut self,
        global: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Kept) {
        let global = global.expect("an element with an id has a global one");
        let kept = window.with_element_state(global, |kept: Option<Kept>, window| {
            let kept = kept.unwrap_or_else(|| {
                let selection = TextSelectionHandle::new(self.text.clone(), cx);
                let refresh = selection.refresh_window_on_change(window, cx);
                Kept {
                    selection,
                    pressed: Rc::default(),
                    over: Rc::default(),
                    _refresh: Rc::new(refresh),
                }
            });
            (kept.clone(), kept)
        });
        let (layout, ()) = self.styled.request_layout(None, inspector, window, cx);
        (layout, kept)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Kept,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.styled
            .prepaint(None, inspector, bounds, &mut (), window, cx);
        let places = (!self.pictures.is_empty()).then(|| Places::of(&self.styled, window));
        let style = window.text_style();
        let emoji = f32::from(style.font_size.to_pixels(window.rem_size())) * WIDE;
        for placed in &self.pictures {
            let at = placed.room.start;
            let (picture, size) = match &placed.picture {
                Picture::Emoji(Drawn::Picture(path)) => {
                    let picture = stickers::drawn(path, emoji, window, cx);
                    (picture.map(IntoElement::into_any_element), emoji)
                }
                Picture::Emoji(Drawn::Moving(glyph)) => {
                    let letters = px(emoji / WIDE);
                    let moving = Moving::new(("emoji", at), glyph, letters, When::Seen);
                    (Some(moving.into_any_element()), emoji)
                }
                Picture::Face(person) => {
                    let (name, picture) = (person.name.clone(), person.picture.clone());
                    let face = people::person(&person.id, name, picture, FACE, cx);
                    // The name behind it has the card, and is the face's as well.
                    let face = face.plain().square();
                    (Some(face.into_any_element()), FACE)
                }
            };
            let place = places.as_ref().and_then(|places| {
                let place = places.corner(placed.room.clone())?;
                Some(place + point(px(0.), (places.high() - px(size)) / 2.))
            });
            if let (Some(place), Some(mut picture)) = (place, picture) {
                picture.prepaint_as_root(place, AvailableSpace::min_size(), window, cx);
                self.drawn.push(picture);
            }
        }
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        kept: &mut Kept,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let registration = TextSelectionRegistration::new(hitbox.clone(), bounds)
            .with_text_bounds(vec![bounds])
            .with_rendered_element(&kept.selection, window, cx)
            .in_paint_order();
        kept.selection.register(registration, window, cx);
        let layout = self.styled.layout().clone();
        let run = TextSelectionRun::new(self.text.clone(), layout.clone(), bounds);
        let selected = kept.selection.update_runs(&[run], cx);
        if !self.pictures.is_empty() {
            let parts = selected.ranges().iter().flatten();
            let copied: String = parts.map(|part| self.said(part.clone())).collect();
            kept.selection.set_fallback_copy_text(copied, cx);
        }
        let places = Places::of(&self.styled, window);
        for (place, color, beside) in &self.grounds {
            for ground in places.rows(&self.text, place.clone()) {
                let ground = ground.extend(Edges {
                    left: px(*beside),
                    right: px(*beside),
                    top: px(-1.),
                    bottom: px(-1.),
                });
                window.paint_quad(fill(ground, *color).corner_radii(px(4.)));
            }
        }
        let color = cx.paint().primary.opacity(0.22);
        let begins_left = window.text_style().text_align == TextAlign::Left;
        for place in selected.ranges().iter().flatten() {
            if !begins_left {
                for lit in places.rows(&self.text, place.clone()) {
                    window.paint_quad(fill(lit, color));
                }
                continue;
            }
            let ends = (
                layout.position_for_index(place.start),
                layout.position_for_index(place.end),
            );
            if let (Some(start), Some(end)) = ends {
                for lit in lines(start, end, bounds, layout.line_height()) {
                    window.paint_quad(fill(lit, color));
                }
            }
        }
        self.styled
            .paint(None, inspector, bounds, &mut (), &mut (), window, cx);
        for picture in &mut self.drawn {
            picture.paint(window, cx);
        }
        if self.links.is_empty() {
            return;
        }

        // A name may be broken over two lines: its card stands under the one the pointer is on.
        let links = self.links.iter();
        let rows = links.map(|(place, _)| places.rows(&self.text, place.clone()));
        let rows: Rc<[_]> = rows.collect();
        let place_of = {
            let rows = rows.clone();
            Rc::new(move |link: usize, at: Point<Pixels>| {
                let on = rows[link].iter().find(|row| row.contains(&at)).copied();
                on.or(rows[link].first().copied()).unwrap_or(bounds)
            })
        };
        let area = hitbox.clone();
        let link_at = Rc::new(move |position: Point<Pixels>, window: &Window| {
            let is_on = |rows: &Vec<Bounds<Pixels>>| rows.iter().any(|row| row.contains(&position));
            let found = rows.iter().position(is_on);
            found.filter(|_| area.is_hovered(window))
        });
        if link_at(window.mouse_position(), window).is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        window.on_mouse_event({
            let (link_at, over) = (link_at.clone(), kept.over.clone());
            let (links, place_of) = (self.links.clone(), place_of.clone());
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let now = link_at(event.position, window);
                if over.replace(now.is_some()) != now.is_some() {
                    window.refresh();
                }
                if let Some(at) = now.filter(|_| event.pressed_button.is_none())
                    && let Leads::Person(card) = &links[at].1
                {
                    who::over(card, place_of(at, event.position), window, cx);
                }
            }
        });
        window.on_mouse_event({
            let (link_at, pressed) = (link_at.clone(), kept.pressed.clone());
            move |event: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble {
                    pressed.set(link_at(event.position, window));
                }
            }
        });
        window.on_mouse_event({
            let (links, pressed) = (self.links.clone(), kept.pressed.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // Let go somewhere else, it was a selection.
                let link = pressed
                    .take()
                    .filter(|at| link_at(event.position, window) == Some(*at));
                match link.map(|at| (at, &links[at].1)) {
                    Some((at, Leads::Person(card))) => {
                        who::press(card, place_of(at, event.position), false, window, cx);
                    }
                    Some((_, Leads::Link(address))) => open_link(address, window, cx),
                    None => {}
                }
            }
        });
    }
}

/// The ground of a selection from one place to another, line by line.
fn lines(
    start: Point<Pixels>,
    end: Point<Pixels>,
    bounds: Bounds<Pixels>,
    line: Pixels,
) -> Vec<Bounds<Pixels>> {
    let corner = |x, y| Point::new(x, y);
    if start.y == end.y {
        return vec![Bounds::from_corners(start, corner(end.x, end.y + line))];
    }
    let mut out = vec![Bounds::from_corners(
        start,
        corner(bounds.right(), start.y + line),
    )];
    if end.y > start.y + line {
        out.push(Bounds::from_corners(
            corner(bounds.left(), start.y + line),
            corner(bounds.right(), end.y),
        ));
    }
    out.push(Bounds::from_corners(
        corner(bounds.left(), end.y),
        corner(end.x, end.y + line),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::{Color, tone};
    use ows_ui::look::hsla;

    /// What WCAG calls the contrast of two colors.
    fn contrast(one: u32, other: u32) -> f32 {
        let light = |color: u32| {
            let color = hsla(color).to_rgb();
            let part = |part: f32| {
                if part <= 0.04045 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
        };
        let (one, other) = (light(one), light(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn colored_words_can_be_read_on_every_ground() {
        // The content's ground, and the darkest or lightest band under the mouse.
        let grounds = [
            (false, [0xffff_ffff, 0xf0f0_f0ff]),
            (true, [0x1a1d_21ff, 0x2b2d_31ff]),
        ];
        for color in [
            Color::Red,
            Color::Blue,
            Color::Green,
            Color::Yellow,
            Color::Grey,
        ] {
            for (dark, grounds) in grounds {
                for ground in grounds {
                    let seen = contrast(tone(color, dark).unwrap(), ground);
                    assert!(seen >= 4.5, "{color:?} on {ground:08x} has {seen:.2}");
                }
            }
        }
    }
}
