//! The drawing of the connections. A few things are cards around the project; more of them are points on arms, each
//! kind on its own. Two projects that are compared stand left and right of what they have.

mod radial;

use std::collections::HashSet;

use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, EventEmitter, FontWeight, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Render,
    ScrollEvent, SharedString, Window, canvas, div, fill, point, prelude::*, px, relative, rgb,
    size,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::{cut, cut_in},
    parts::{Pressed, column, icon_button, row, sized},
    sides,
};
use radial::{Arm, Spot, radial};

use crate::{
    bits::face_of,
    relations::{CATEGORIES, Group},
};

/// Up to this many things are cards.
pub const FEW: usize = 6;
/// The same where two projects are compared.
pub const FEW_OF_TWO: usize = 4;
/// Under this width the cards stand in one column, and so little room has names for few points.
pub const COLUMN: f32 = 600.;
const LITTLE: f32 = 480.;
/// What stays free around the points.
const EDGE: f32 = 52.;
/// From this size on a point has its name beside it.
const NAMED: f32 = 10.;

/// The color of a kind of thing, the same in light and dark.
pub fn color(category: &str) -> Hsla {
    rgb(hex(category)).into()
}
fn hex(category: &str) -> u32 {
    let known = CATEGORIES.iter().find(|one| one.0 == category);
    known.map_or(0x627595, |one| one.2)
}
pub fn icon(category: &str) -> &'static str {
    let known = CATEGORIES.iter().find(|one| one.0 == category);
    known.map_or("link", |one| one.1)
}
/// So much of one color in another.
fn mixed(color: u32, ground: f32, part: f32) -> Hsla {
    rgb(blend(color, ground, part)).into()
}
fn blend(color: u32, ground: f32, part: f32) -> u32 {
    let channel = |shift: u32| {
        let own = ((color >> shift) & 0xff) as f32;
        ((ground * (1. - part) + own * part).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Overview,
    Focus,
    Every,
}
/// One line between two things, by their places in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    pub kind: &'static str,
}
impl Line {
    /// Drawn from what only looks alike, and not from a record.
    fn is_guessed(self) -> bool {
        self.kind == "mentions"
    }
    fn touches(self, at: Option<usize>) -> bool {
        at.is_some_and(|at| self.from == at || self.to == at)
    }
}
/// How many lines of one sort there are between two kinds of things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bundle {
    pub from: &'static str,
    pub kind: &'static str,
    pub to: &'static str,
    pub count: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    /// The projects by id and title.
    pub projects: Vec<(String, String)>,
    pub groups: Vec<Group>,
    pub lines: Vec<Line>,
    /// What stands for the lines, where there are too many to see one.
    pub bundles: Vec<Bundle>,
    pub chosen: Option<String>,
    pub mode: Mode,
}
impl Drawn {
    /// Whether there are more things than there is room for cards.
    pub fn is_dense(&self) -> bool {
        let most = if self.projects.len() > 1 {
            FEW_OF_TWO
        } else {
            FEW
        };
        self.groups.len() > most
    }
}
pub enum Said {
    Choose(String),
    /// Only this kind of thing is wanted.
    Only(&'static str),
    /// The map wants the window to itself, or gives it back.
    Widen,
}

/// A line as it is painted: from where to where, over which point it bends, in which color, how wide, and whether it
/// is a guess.
struct Stroke {
    from: (f32, f32),
    to: (f32, f32),
    bend: Option<(f32, f32)>,
    ink: Hsla,
    wide: f32,
    dashed: bool,
}
impl Stroke {
    fn new(from: (f32, f32), to: (f32, f32), ink: Hsla, wide: f32) -> Self {
        Self {
            from,
            to,
            bend: None,
            ink,
            wide,
            dashed: false,
        }
    }
}
/// What a name on the map belongs to.
enum Of {
    Arm,
    Root,
    Thing,
}

pub struct Map {
    drawn: Drawn,
    spots: Vec<Spot>,
    arms: Vec<Arm>,
    /// The middle of all points and how much room they take, in their own measure.
    span: ((f32, f32), (f32, f32)),
    zoom: f32,
    pan: Point<Pixels>,
    hold: Option<Point<Pixels>>,
    shown: Bounds<Pixels>,
    /// It has the window to itself.
    pub wide: bool,
    over: Option<usize>,
}
impl EventEmitter<Said> for Map {}
impl Map {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self {
            drawn: Drawn::default(),
            spots: vec![],
            arms: vec![],
            span: ((0., 0.), (1., 1.)),
            zoom: 1.,
            pan: Point::default(),
            hold: None,
            shown: Bounds::default(),
            wide: false,
            over: None,
        }
    }
    pub fn show(&mut self, drawn: Drawn, cx: &mut Context<Self>) {
        let same = |a: &Group, b: &Group| a.item().key == b.item().key;
        let before = &self.drawn.groups;
        let is_known = before.len() == drawn.groups.len()
            && before.iter().zip(&drawn.groups).all(|(a, b)| same(a, b))
            && self.drawn.projects == drawn.projects;
        self.drawn = drawn;
        if !is_known {
            let kinds = self.drawn.groups.iter().map(|group| group.item().category);
            let (spots, arms) = radial(&kinds.collect::<Vec<_>>());
            // Two projects have no arms: each is tied to what it has.
            self.arms = if self.is_two() { vec![] } else { arms };
            self.spots = spots;
            self.over = None;
            self.span = self.measure();
            (self.zoom, self.pan) = (1., Point::default());
        }
        cx.notify();
    }
    fn is_two(&self) -> bool {
        self.drawn.projects.len() > 1
    }
    fn roots(&self) -> Vec<(f32, f32)> {
        if self.is_two() {
            vec![(-0.24, 0.), (0.24, 0.)]
        } else {
            vec![(0., 0.)]
        }
    }
    fn measure(&self) -> ((f32, f32), (f32, f32)) {
        let points = self.spots.iter().map(|spot| spot.at);
        let points = points.chain(self.arms.iter().map(|arm| arm.at));
        let (mut low, mut high) = ((0_f32, 0_f32), (0_f32, 0_f32));
        for (x, y) in points.chain(self.roots()) {
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let middle = ((low.0 + high.0) / 2., (low.1 + high.1) / 2.);
        (
            middle,
            ((high.0 - low.0).max(0.1), (high.1 - low.1).max(0.1)),
        )
    }
    fn room(&self) -> (f32, f32) {
        let size = self.shown.size;
        (f32::from(size.width), f32::from(size.height))
    }
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let ((width, height), (middle, span)) = (self.room(), self.span);
        let fits = |room: f32, span: f32| (room - 2. * EDGE).max(40.) / span;
        let scale = fits(width, span.0).min(fits(height, span.1)) * self.zoom;
        (
            width / 2. + (x - middle.0) * scale + f32::from(self.pan.x),
            height / 2. - (y - middle.1) * scale + f32::from(self.pan.y),
        )
    }
    /// How large a point is that is so large where all of it is in sight.
    fn sized(&self, radius: f32) -> f32 {
        radius * self.zoom.sqrt()
    }
    fn radius(&self) -> f32 {
        (70. / (self.spots.len().max(1) as f32).sqrt()).clamp(1.3, 7.)
    }
    fn zoom(&mut self, by: f32, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let zoom = (self.zoom * by).clamp(1. / 3., 50.);
        // What is under the pointer, or in the middle, stays there.
        let middle = self.shown.center();
        let away = at.map_or(Point::default(), |at| at - middle);
        self.pan = away - (away - self.pan) * (zoom / self.zoom);
        self.zoom = zoom;
        cx.notify();
    }
    fn chosen(&self) -> Option<usize> {
        let chosen = self.drawn.chosen.as_ref()?;
        let mut all = self.drawn.groups.iter();
        all.position(|group| group.item().key == *chosen)
    }
    /// What the chosen thing has to do with.
    fn near(&self) -> HashSet<usize> {
        let chosen = self.chosen();
        let lines = self.drawn.lines.iter().filter(|line| line.touches(chosen));
        lines
            .map(|line| {
                if Some(line.from) == chosen {
                    line.to
                } else {
                    line.from
                }
            })
            .collect()
    }

    /// The lines between the points, the last ones over the others.
    fn strokes(&self) -> Vec<Stroke> {
        let (drawn, chosen) = (&self.drawn, self.chosen());
        let is_focused = drawn.mode == Mode::Focus;
        let faint: Hsla = rgb(0xe2e9ef).into();
        let at = |index: usize| self.at(self.spots[index].at);
        let (mut under, mut over) = (vec![], vec![]);
        for (index, root) in self.roots().into_iter().enumerate() {
            let root = self.at(root);
            for arm in &self.arms {
                let (ink, wide) = if is_focused {
                    (faint, 1.)
                } else {
                    (color(arm.category), 1.)
                };
                under.push(Stroke::new(root, self.at(arm.at), ink, wide));
            }
            let Some(project) = drawn.projects.get(index).filter(|_| self.is_two()) else {
                continue;
            };
            let ink = rgb(if index == 0 { 0xceddf0 } else { 0xc5dcd9 }).into();
            for (index, group) in drawn.groups.iter().enumerate() {
                if group.of(&project.0) {
                    let is_chosen = chosen == Some(index) && !is_focused;
                    let line = match (is_focused, is_chosen) {
                        (true, _) => Stroke::new(root, at(index), faint, 1.),
                        (_, true) => Stroke::new(root, at(index), rgb(0x3578dc).into(), 2.),
                        _ => Stroke::new(root, at(index), ink, 1.),
                    };
                    let layer = if is_chosen { &mut over } else { &mut under };
                    layer.push(line);
                }
            }
        }
        // Thousands of lines to one point would fill the ground around it.
        let part = if self.spots.len() > 500 { 0.12 } else { 0.32 };
        for (index, spot) in self.spots.iter().enumerate() {
            let Some(arm) = self.arms.get(spot.arm) else {
                break;
            };
            let from = self.at(arm.at);
            if is_focused {
                under.push(Stroke::new(from, at(index), faint, 1.));
            } else if chosen == Some(index) {
                over.push(Stroke::new(from, at(index), rgb(0x3578dc).into(), 2.));
            } else {
                let ink = mixed(hex(arm.category), 245., part);
                under.push(Stroke::new(from, at(index), ink, 1.));
            }
        }
        let clear = (240. / drawn.lines.len().max(1) as f32).clamp(0.04, 1.);
        for line in drawn.lines.iter().filter(|line| !line.is_guessed()) {
            let (from, to) = (at(line.from), at(line.to));
            if line.touches(chosen) {
                over.push(Stroke::new(from, to, rgb(0x1d65cc).into(), 2.3));
            } else if !is_focused && drawn.bundles.is_empty() {
                let ink = if drawn.mode == Mode::Every {
                    let kind = drawn.groups[line.from].item().category;
                    mixed(hex(kind), 255., 0.36).opacity(clear)
                } else {
                    rgb(0xbacbd9).into()
                };
                under.push(Stroke::new(from, to, ink, 1.));
            }
        }
        under.extend(over);
        under.extend(self.arcs());
        for line in drawn.lines.iter().filter(|line| line.is_guessed()) {
            let is_near = line.touches(chosen);
            if is_near || drawn.mode == Mode::Every {
                let wide = if is_near { 2. } else { 1. };
                let ink = rgb(0xb16c1b).into();
                under.push(Stroke {
                    dashed: true,
                    ..Stroke::new(at(line.from), at(line.to), ink, wide)
                });
            }
        }
        under
    }
    /// What stands for many lines between two kinds, bent away from the project in the middle.
    fn arcs(&self) -> Vec<Stroke> {
        let arm = |kind: &str| self.arms.iter().position(|arm| arm.category == kind);
        let mut sums: Vec<((usize, usize), usize)> = vec![];
        for bundle in &self.drawn.bundles {
            let (Some(from), Some(to)) = (arm(bundle.from), arm(bundle.to)) else {
                continue;
            };
            if from == to {
                continue;
            }
            let pair = |known: &(usize, usize)| *known == (from, to) || *known == (to, from);
            match sums.iter_mut().find(|(known, _)| pair(known)) {
                Some((_, count)) => *count += bundle.count,
                None => sums.push(((from, to), bundle.count)),
            }
        }
        let (width, height) = self.room();
        let arcs = sums.into_iter().filter_map(|((from, to), count)| {
            let (a, b) = (self.at(self.arms[from].at), self.at(self.arms[to].at));
            let length = (a.0 - b.0).hypot(a.1 - b.1);
            if length < 36. {
                return None;
            }
            let middle = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
            let bend = (length * 1.42).min(150.);
            let side = (a.0 - middle.0) * (middle.1 - height / 2.)
                - (a.1 - middle.1) * (middle.0 - width / 2.);
            let off = if side > 0. { -bend } else { bend } / length;
            let over = (middle.0 + (a.1 - b.1) * off, middle.1 + (b.0 - a.0) * off);
            let wide = (1. + (count as f32).log10()).min(4.);
            Some(Stroke {
                bend: Some(over),
                ..Stroke::new(a, b, rgb(0x4175ad).into(), wide)
            })
        });
        arcs.collect()
    }
    /// Learns its room, and paints what lies under the points.
    fn draw_ground(
        &self,
        strokes: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let view = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let before = view.update(cx, |this, _| {
                    std::mem::replace(&mut this.shown, bounds).size
                });
                if before.is_ok_and(|before| before != bounds.size) {
                    let view = view.clone();
                    // A view cannot ask to be drawn again while it is drawn.
                    cx.defer(move |cx| {
                        let _ = view.update(cx, |_, cx| cx.notify());
                    });
                }
                strokes(bounds, window);
            },
        )
        .absolute()
        .top_0()
        .at_start()
        .size_full()
        .into_any_element()
    }

    /// A name beside its point, on ground of its own. It says also how far it reaches, so that others keep away.
    fn draw_name(
        &self,
        of: &Of,
        words: &str,
        (x, y): (f32, f32),
        radius: f32,
        ink: Hsla,
        window: &Window,
    ) -> (AnyElement, (f32, f32)) {
        let room = self.room().0;
        let letters = words.chars().collect::<Vec<_>>();
        let most = if room < LITTLE { 10 } else { 24 };
        let short = match letters.len() > most {
            true => format!("{}\u{2026}", letters[..most].iter().collect::<String>()),
            false => words.to_owned(),
        };
        let mut look = window.text_style();
        look.font_weight = MEDIUM;
        let run = look.to_run(short.len());
        let system = window.text_system();
        let line = system.shape_line(short.clone().into(), px(13.), &[run], None);
        let wide = (f32::from(line.width()) + 16.).min((room - 8.).max(24.));
        let is_outward = matches!(of, Of::Thing) && x < room / 2. && x > wide + radius + 5.;
        let left = match of {
            Of::Arm => x - wide / 2.,
            _ if is_outward => x - wide - radius - 5.,
            _ => x + radius + 5.,
        };
        let left = if left + wide > room {
            x - radius - wide - 5.
        } else {
            left
        };
        let left = left.min(room - wide - 4.).max(4.);
        let name = div()
            .absolute()
            .left(px(left))
            .top(px(y - 12.))
            .w(px(wide))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(gpui::white().opacity(0.96))
            .text_color(ink)
            .text_size(px(13.))
            .font_weight(MEDIUM)
            .whitespace_nowrap()
            .overflow_hidden()
            .child(short);
        (name.into_any_element(), (left, left + wide))
    }

    fn draw_points(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (width, height) = self.room();
        let (drawn, chosen, near) = (&self.drawn, self.chosen(), self.near());
        let is_focused = drawn.mode == Mode::Focus;
        let ink: Hsla = rgb(0x203654).into();
        let in_sight =
            |(x, y): (f32, f32)| x > -20. && y > -20. && x < width + 20. && y < height + 20.;
        let (mut points, mut names) = (vec![], vec![]);
        let mut taken: Vec<((f32, f32), f32)> = vec![];
        let mut said = HashSet::new();
        for (index, arm) in self.arms.iter().enumerate() {
            let at = self.at(arm.at);
            let radius = self.sized((4. + (arm.count as f32).log2()).min(9.));
            let kind = arm.category;
            // The names under a small map say the kinds already.
            if said.insert(kind) && width >= LITTLE && in_sight(at) {
                let words = cx.text(&format!("projects.graph.{kind}"));
                let (name, reach) =
                    self.draw_name(&Of::Arm, &words, at, radius, color(kind), window);
                taken.push((reach, at.1));
                names.push(name);
            }
            points.push(
                dot(("arm", index), at, radius, color(kind))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Only(kind))))
                    .named(format!("arm {index} {kind}"))
                    .into_any_element(),
            );
        }
        for (index, (root, project)) in self.roots().iter().zip(&drawn.projects).enumerate() {
            let (at, radius) = (self.at(*root), self.sized(15.));
            let own = rgb(if index == 0 { 0x0b4dba } else { 0x075f5a }).into();
            points.push(dot(("root", index), at, radius, own).into_any_element());
            let (name, reach) = self.draw_name(&Of::Root, &project.1, at, radius, ink, window);
            taken.push((reach, at.1));
            names.push(name);
        }
        // What matters now is drawn last, so that nothing lies above it, and is named first.
        let mut order = (0..drawn.groups.len()).collect::<Vec<_>>();
        order.sort_by_key(|at| {
            (
                chosen == Some(*at) || self.over == Some(*at),
                near.contains(at),
            )
        });
        let mut wanted = vec![];
        for index in order {
            let item = drawn.groups[index].item();
            let at = self.at(self.spots[index].at);
            if !in_sight(at) {
                continue;
            }
            let radius = self.radius();
            let (is_chosen, is_near) = (chosen == Some(index), near.contains(&index));
            let (own, radius, is_named) = match (is_chosen, is_focused, is_near) {
                (true, ..) => (color(item.category), (radius + 2.).max(8.), true),
                (_, true, true) => (color(item.category), radius.max(6.), near.len() <= 10),
                (_, true, false) => (rgb(0xd6e0eb).into(), radius.min(4.), false),
                _ => (color(item.category), radius, false),
            };
            let radius = self.sized(radius);
            let is_fading = is_focused && !is_chosen && !is_near;
            let is_named = is_named || self.over == Some(index);
            if is_named || radius >= NAMED && !is_fading {
                wanted.push((is_named, index, at, radius));
            }
            let key = item.key.clone();
            let over = cx.listener(move |this, over: &bool, _, cx| {
                this.over = over.then_some(index);
                cx.notify();
            });
            let choose = cx.listener(move |_, _, _, cx| cx.emit(Said::Choose(key.clone())));
            points.push(
                dot(("node", index), at, radius, own)
                    .on_hover(over)
                    .on_click(choose)
                    .named(format!("node {}", item.title))
                    .into_any_element(),
            );
        }
        for (is_named, index, at, radius) in wanted.into_iter().rev() {
            let words = &drawn.groups[index].item().title;
            let (name, reach) = self.draw_name(&Of::Thing, words, at, radius, ink, window);
            let meets = |other: &((f32, f32), f32)| {
                (other.1 - at.1).abs() < 26. && other.0.0 < reach.1 && other.0.1 > reach.0
            };
            if is_named || !taken.iter().any(meets) {
                taken.push((reach, at.1));
                names.push(name);
            }
        }
        // With few lines around the chosen thing, each says what it is.
        let lines = drawn.lines.iter().filter(|line| line.touches(chosen));
        let lines = lines.filter(|_| is_focused && near.len() <= 6);
        for line in lines {
            let (a, b) = (self.spots[line.from].at, self.spots[line.to].at);
            let (a, b) = (self.at(a), self.at(b));
            if (a.0 - b.0).hypot(a.1 - b.1) > 110. {
                let words = cx.text(&format!("projects.graph.{}", line.kind));
                names.push(
                    div()
                        .absolute()
                        .left(px((a.0 + b.0) / 2. - 100.))
                        .top(px((a.1 + b.1) / 2. - 11.))
                        .w(px(200.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(22.))
                                .px(px(8.))
                                .rounded(px(7.))
                                .bg(gpui::white())
                                .text_color(rgb(0x244679))
                                .text_size(px(12.))
                                .line_height(px(22.))
                                .font_weight(MEDIUM)
                                .says(words),
                        )
                        .into_any_element(),
                );
            }
        }
        points.extend(names);
        points
    }
    /// What the colors stand for. One of them leaves only its kind.
    fn draw_legend(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let mut kinds: Vec<(&'static str, usize)> = vec![];
        for group in &self.drawn.groups {
            let kind = group.item().category;
            match kinds.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, count)) => *count += 1,
                None => kinds.push((kind, 1)),
            }
        }
        let is_one = kinds.len() == 1;
        let kinds = kinds.into_iter().map(|(kind, count)| {
            let wanted = if is_one { "" } else { kind };
            let words = cx.text(&format!("projects.graph.{kind}"));
            row()
                .id(kind)
                .aria_label(format!("{words} {count}"))
                .relative()
                .gap(px(5.))
                .px(px(9.))
                .py(px(4.))
                .rounded_full()
                .bg(paint.surface)
                .text_color(paint.on_surface_variant)
                .text_size(px(12.))
                .line_height(px(18.))
                .font_weight(MEDIUM)
                .pressed(paint.focus_ring)
                .hover(|one| {
                    one.bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Only(wanted))))
                .child(div().size(px(9.)).rounded_full().bg(color(kind)))
                .says(words)
                .child(div().text_color(paint.on_surface).says(count.to_string()))
                .named(format!("only {kind}"))
        });
        let kinds = kinds.collect::<Vec<_>>();
        // One line of it lies in the margin of the map. Any more take their room from the map, so that they hide nothing.
        row()
            .relative()
            .flex_none()
            .mt(px(-36.))
            .mx(px(14.))
            .mb(px(10.))
            .flex_wrap()
            .gap_x(px(15.))
            .gap_y(px(8.))
            .children(kinds)
    }
    fn draw_camera(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let whole = if self.wide {
            ("fullscreen_exit", "projects.graph.collapse")
        } else {
            ("fullscreen", "projects.graph.expand")
        };
        let acts = [
            ("map-in", "zoom_in", "projects.graph.zoomIn", 1.5_f32),
            ("map-out", "zoom_out", "projects.graph.zoomOut", 1. / 1.5),
            ("map-fit", "filter_center_focus", "projects.graph.reset", 0.),
            ("wide", whole.0, whole.1, -1.),
        ];
        let acts = acts.map(|(id, icon, label, by)| {
            icon_button(id, icon, cx.text(label))
                .text_color(paint.primary)
                .on_click(cx.listener(move |this, _, _, cx| match by {
                    by if by > 0. => this.zoom(by, None, cx),
                    0. => {
                        (this.zoom, this.pan) = (1., Point::default());
                        cx.notify();
                    }
                    _ => cx.emit(Said::Widen),
                }))
                .named(id)
        });
        row()
            .absolute()
            .top(px(16.))
            .ends_at(px(16.))
            .p(px(4.))
            .rounded(px(22.))
            .bg(paint.surface)
            .shadow_md()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(acts)
    }
    fn draw_dense(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let is_laid = self.shown.size.width > px(0.);
        let strokes = if is_laid { self.strokes() } else { vec![] };
        let points = if is_laid {
            self.draw_points(window, cx)
        } else {
            vec![]
        };
        let ground = self.draw_ground(
            move |bounds, window| {
                for stroke in &strokes {
                    painted(stroke, bounds, window);
                }
            },
            cx,
        );
        let cursor = if self.hold.is_some() {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        };
        column()
            .id("connections")
            .relative()
            .size_full()
            .overflow_hidden()
            .cursor(cursor)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        this.zoom(2.2, Some(event.position), cx);
                    }
                    this.hold = Some(event.position);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some(from) = this.hold {
                    if event.pressed_button.is_none() {
                        this.hold = None;
                    } else {
                        this.pan += event.position - from;
                        this.hold = Some(event.position);
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.hold = None;
                    cx.notify();
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let by = f32::from(event.delta.pixel_delta(px(20.)).y);
                this.zoom((by / 300.).exp(), Some(event.position), cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(ground)
                    .children(points),
            )
            .child(self.draw_legend(cx))
            .child(self.draw_camera(cx))
            .named("map")
            .into_any_element()
    }

    /// The things as cards around the project, where there are few of them.
    fn draw_cards(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (drawn, chosen, near) = (&self.drawn, self.chosen(), self.near());
        let is_two = self.is_two();
        let is_column = self.shown.size.width > px(0.) && self.room().0 <= COLUMN;
        let places = circle(drawn.groups.len(), is_two);
        let root = |at: usize| match (is_two, at) {
            (false, _) => 50.,
            (_, 0) => 15.,
            _ => 85.,
        };
        // Each line is a real way from a project to what it has.
        let mut lines = vec![];
        for (index, project) in drawn.projects.iter().enumerate() {
            for (at, group) in drawn.groups.iter().enumerate() {
                if group.of(&project.0) {
                    let is_chosen = chosen == Some(at);
                    let ink = if is_chosen {
                        paint.primary
                    } else {
                        paint.outline
                    };
                    let wide = if is_chosen { 2.5 } else { 1.5 };
                    lines.push(((root(index), 50.), places[at], None, ink, wide, false));
                }
            }
        }
        for line in &drawn.lines {
            let is_near = line.touches(chosen);
            if is_near || drawn.mode != Mode::Focus {
                let ink = paint.primary.opacity(0.66);
                let wide = if is_near { 2.5 } else { 1.5 };
                let over = Some((50., 28.));
                let (from, to) = (places[line.from], places[line.to]);
                lines.push((from, to, over, ink, wide, line.is_guessed()));
            }
        }
        let dots = paint.outline.opacity(0.23);
        let ground = self.draw_ground(
            move |bounds, window| {
                let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                for x in 0..(width / 18.).ceil() as usize {
                    for y in 0..(height / 18.).ceil() as usize {
                        let at = point(px(x as f32 * 18. + 8.), px(y as f32 * 18. + 8.));
                        let dot = Bounds::new(bounds.origin + at, size(px(2.), px(2.)));
                        window.paint_quad(fill(dot, dots).corner_radii(px(1.)));
                    }
                }
                if is_column {
                    return;
                }
                let at = |(x, y): (f32, f32)| {
                    bounds.origin + point(px(x / 100. * width), px(y / 100. * height))
                };
                for (from, to, over, ink, wide, dashed) in lines {
                    let mut path = PathBuilder::stroke(px(wide));
                    if dashed {
                        path = path.dash_array(&[px(5.), px(5.)]);
                    }
                    path.move_to(at(from));
                    match over {
                        Some(over) => path.curve_to(at(to), at(over)),
                        None => {
                            let middle = (from.0 + to.0) / 2.;
                            path.cubic_bezier_to(at(to), at((middle, from.1)), at((middle, to.1)));
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                }
            },
            cx,
        );
        // Stands with its middle at a place, however high it gets.
        let placed = |(x, y): (f32, f32), wide: f32, card: AnyElement| {
            if is_column {
                return div().w_full().child(card);
            }
            div()
                .absolute()
                .left(relative((x - wide / 2.) / 100.))
                .top(relative(y / 100.))
                .w(relative(wide / 100.))
                .h(px(0.))
                .along()
                .items_center()
                .child(card)
        };
        let roots = drawn.projects.iter().enumerate().map(|(index, project)| {
            let words = ["projects.graph.current", "projects.graph.compare"][index.min(1)];
            let (ground, ink) = if index == 0 {
                (paint.primary, paint.on_primary)
            } else {
                (paint.secondary_container, paint.on_surface)
            };
            let card = column()
                .w_full()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(16.))
                .rounded(px(18.))
                .bg(ground)
                .text_color(ink)
                .text_size(px(15.))
                .shadow_md()
                .child(sized("folder_special", 24.))
                .child(
                    div()
                        .max_w_full()
                        .text_center()
                        .font_weight(FontWeight::BOLD)
                        .child(cut_in(project.1.clone(), 2)),
                )
                .children(is_two.then(|| div().text_size(px(12.)).says(cx.text(words))));
            placed((root(index), 50.), 24., card.into_any_element())
        });
        let roots = roots.collect::<Vec<_>>();
        let nodes = drawn.groups.iter().enumerate().map(|(at, group)| {
            let is_muted = drawn.mode == Mode::Focus
                && !drawn.lines.is_empty()
                && chosen != Some(at)
                && !near.contains(&at);
            let card = draw_card(group, chosen == Some(at), is_two, cx)
                .rounded(px(14.))
                .py(px(14.))
                .border_1()
                .border_color(if chosen == Some(at) {
                    paint.primary
                } else {
                    paint.outline_variant
                })
                .bg(if is_muted {
                    paint.surface_container_low
                } else {
                    paint.surface
                })
                .when(is_muted, |card| card.text_color(paint.on_surface_variant))
                .when(!is_muted, |card| card.shadow_sm())
                .hover(|card| card.border_color(paint.primary));
            let key = group.item().key.clone();
            let choose = cx.listener(move |_, _, _, cx| cx.emit(Said::Choose(key.clone())));
            let card = card
                .on_click(choose)
                .named(format!("node {}", group.item().title));
            placed(places[at], 27., card.into_any_element())
        });
        let nodes = nodes.collect::<Vec<_>>();
        let map = div().relative().size_full();
        let map = if is_column {
            map.h_auto()
                .flex()
                .flex_col()
                .gap(px(12.))
                .px(relative(0.03))
                .py(px(20.))
        } else {
            map
        };
        map.child(ground)
            .children(roots)
            .children(nodes)
            .named("map")
            .into_any_element()
    }
}
impl Render for Map {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _fixed = sides::fixed();
        if self.drawn.is_dense() {
            self.draw_dense(window, cx)
        } else {
            self.draw_cards(cx)
        }
    }
}

/// One thing with its sign, its kind and its name, as a card and in the list.
pub fn draw_card(group: &Group, is_on: bool, is_two: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    let paint = cx.paint();
    let item = group.item();
    let kind = cx.text(&format!("projects.graph.{}", item.category));
    let kind = match (is_two, group.shared) {
        (true, true) => format!("{kind} \u{b7} {}", cx.text("projects.graph.both")).into(),
        (true, _) => format!("{kind} \u{b7} {}", item.project.title).into(),
        _ => kind,
    };
    let (ground, ink) = match item.category {
        "task" | "approval" => (paint.success_container, paint.on_success_container),
        "chat" => (paint.secondary_container, paint.on_surface_variant),
        _ => (paint.primary_container, paint.primary),
    };
    let sign = item.person.is_none().then(|| {
        row()
            .flex_none()
            .size(px(34.))
            .justify_center()
            .rounded(px(11.))
            .bg(ground)
            .text_color(ink)
            .child(sized(icon(item.category), 20.))
    });
    let title = div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::BOLD)
        .child(cut(item.title.clone()));
    let title = match &item.person {
        Some(id) => row()
            .min_w_0()
            .gap(px(6.))
            .child(face_of("face", (id, &item.title), None, 24., cx))
            .child(title.font_weight(MEDIUM)),
        None => row().min_w_0().child(title),
    };
    let quiet = if is_on {
        paint.on_primary_container
    } else {
        paint.on_surface_variant
    };
    row()
        .id(SharedString::from(item.key.clone()))
        .aria_label(format!("{kind} {}", item.title))
        .relative()
        .w_full()
        .min_w_0()
        .gap(px(10.))
        .px(px(12.))
        .pressed(paint.focus_ring)
        .children(sign)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(quiet)
                        .child(cut(kind)),
                )
                .child(title),
        )
}

fn dot(
    id: (&'static str, usize),
    (x, y): (f32, f32),
    radius: f32,
    ink: Hsla,
) -> gpui::Stateful<gpui::Div> {
    // A small point is still easy to meet.
    let reach = radius.max(8.);
    div()
        .id(id)
        .absolute()
        .left(px(x - reach))
        .top(px(y - reach))
        .size(px(reach * 2.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .size(px(radius * 2.))
                .flex_none()
                .rounded_full()
                .bg(ink),
        )
}
fn painted(stroke: &Stroke, bounds: Bounds<Pixels>, window: &mut Window) {
    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
    let mut path = PathBuilder::stroke(px(stroke.wide));
    if stroke.dashed {
        path = path.dash_array(&[px(5.), px(4.)]);
    }
    path.move_to(at(stroke.from));
    match stroke.bend {
        Some(over) => path.curve_to(at(stroke.to), at(over)),
        None => path.line_to(at(stroke.to)),
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, stroke.ink);
    }
}
/// Where the cards stand, in hundredths of the map: around the project, or in a column between two.
fn circle(count: usize, is_two: bool) -> Vec<(f32, f32)> {
    let places = (0..count).map(|at| {
        if is_two {
            let step = if count > 3 { 24. } else { 30. };
            return (50., 50. + (at as f32 - (count as f32 - 1.) / 2.) * step);
        }
        let turned = if count >= 3 && count != 4 { 0.25 } else { 0. };
        let angle = std::f32::consts::TAU * (at as f32 / count as f32 - turned);
        (50. + 34. * angle.cos(), 50. + 35. * angle.sin())
    });
    places.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_stand_around_the_project_and_between_two() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 0.01;
        assert!(near(circle(1, false)[0], (84., 50.)));
        assert!(near(circle(3, false)[0], (50., 15.)));
        assert!(near(circle(4, false)[1], (50., 85.)));
        let between = circle(3, true);
        assert!(near(between[0], (50., 20.)) && near(between[2], (50., 80.)));
    }

    #[test]
    fn a_color_is_mixed_into_the_ground() {
        assert_eq!(blend(0x000000, 245., 0.), 0xf5f5f5);
        assert_eq!(blend(0x123456, 245., 1.), 0x123456);
        assert_eq!(blend(0x000000, 200., 0.5), 0x646464);
    }
}
