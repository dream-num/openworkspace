//! The emoji that the page draws itself and moves. `moving-emoji.json` holds its drawings and motions, which
//! `scripts/desktop-emoji.mjs` takes out of the page. One moves twice when it comes on the screen, and as long as the
//! mouse is on it. Then it stands still, and nothing is drawn again for it. None moves in a window that is not in
//! front, or where the system asks for less motion.

use gpui::{
    App, Bounds, DevicePixels, Element, ElementId, EntityId, Global, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, MouseMoveEvent, Pixels, RenderImage, Style,
    SvgSize, Window, point, px, size,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    ops::Range,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use usvg::Tree;

#[derive(Deserialize)]
struct Book {
    /// How long one round of every motion takes, in milliseconds, and how many are played.
    round: u64,
    rounds: u64,
    motions: HashMap<String, Motion>,
    /// The characters with their drawings, each in a square of 48.
    emoji: Vec<(String, String)>,
}
#[derive(Deserialize)]
struct Motion {
    /// The point that a part moves around, in parts of the box it fills.
    around: [f32; 2],
    /// The poses of one round: a matrix, whose last two numbers are in parts of the box, and what else a part has.
    poses: Vec<([f32; 6], String)>,
}
const SQUARE: f32 = 48.;
/// What is drawn beside the square as well, since parts leave it as they move.
const BESIDE: f32 = 8.;
/// How large a drawing is beside the letters.
pub const WIDE: f32 = 1.35;
/// The page draws no more of them in one text. The others are the system's.
const MOST: usize = 48;
/// The poses are thrown away once nothing was drawn in one for so long.
const KEPT: Duration = Duration::from_secs(10);

fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(|| {
        let file = include_str!("../moving-emoji.json");
        serde_json::from_str(file).expect("the page's drawings can be read")
    })
}
/// How long one pose is shown.
fn step() -> Duration {
    let poses = book().motions.values().map(|motion| motion.poses.len());
    Duration::from_millis(book().round / poses.max().unwrap_or(1) as u64)
}

/// The emoji as it stands in the book, if it has a drawing.
pub fn drawn(value: &str) -> Option<&'static str> {
    let mut all = book().emoji.iter().map(|(glyph, _)| glyph.as_str());
    all.find(|glyph| *glyph == value)
}

/// Where they stand in a text. One with a tone of the skin, or joined with another, is another emoji.
pub fn within(text: &str) -> Vec<(Range<usize>, &'static str)> {
    let joined = |letter: char| {
        matches!(
            u32::from(letter),
            0x200d | 0x20e3 | 0xfe0e | 0xfe0f | 0x1f3fb..=0x1f3ff
        )
    };
    let mut found = vec![];
    if text.is_ascii() {
        return found;
    }
    for (glyph, _) in &book().emoji {
        let places = text
            .match_indices(glyph.as_str())
            .map(|(at, _)| at..at + glyph.len());
        let alone = places.filter(|place| {
            !text[..place.start].ends_with('\u{200d}') && !text[place.end..].starts_with(joined)
        });
        found.extend(alone.map(|place| (place, glyph.as_str())));
    }
    found.sort_by_key(|(place, _)| place.start);
    found.truncate(MOST);
    found
}

/// A drawing whose moving parts, one after the other, have the attributes that `part` answers for their motion.
fn written(drawing: &str, mut part: impl FnMut(usize, &str) -> String) -> String {
    let whole = SQUARE + 2. * BESIDE;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{whole}" height="{whole}" viewBox="-{BESIDE} -{BESIDE} {whole} {whole}">"#
    );
    let mut pieces = drawing.split("<g class=\"");
    out.push_str(pieces.next().unwrap_or_default());
    for (at, piece) in pieces.enumerate() {
        let (motion, rest) = piece.split_once("\">").unwrap_or_default();
        out.push_str(&format!("<g{}>{rest}", part(at, motion)));
    }
    out + "</svg>"
}

/// An emoji's drawing, with the box that each of its moving parts fills.
struct Drawing {
    svg: &'static str,
    boxes: Vec<usvg::Rect>,
}
impl Drawing {
    fn of(glyph: &str) -> Option<Self> {
        let (_, svg) = book().emoji.iter().find(|(known, _)| known == glyph)?;
        let mut parts = 0;
        let named = written(svg, |at, _| {
            parts = at + 1;
            format!(r#" id="{at}""#)
        });
        let tree = Tree::from_str(&named, &usvg::Options::default()).ok()?;
        let boxes = (0..parts).map(|at| Some(tree.node_by_id(&at.to_string())?.bounding_box()));
        let boxes = boxes.collect::<Option<_>>()?;
        Some(Self { svg, boxes })
    }
    /// How it looks in one of its poses, or at rest.
    fn posed(&self, pose: Option<usize>) -> String {
        written(self.svg, |at, motion| {
            let Some((motion, pose)) = book().motions.get(motion).zip(pose) else {
                return String::new();
            };
            let ([a, b, c, d, right, down], more) = &motion.poses[pose];
            let part = self.boxes[at];
            let x = part.x() + part.width() * motion.around[0];
            let y = part.y() + part.height() * motion.around[1];
            let e = x - a * x - c * y + right * part.width();
            let f = y - b * x - d * y + down * part.height();
            format!(r#" transform="matrix({a} {b} {c} {d} {e} {f})"{more}"#)
        })
    }
}

/// The pictures of one emoji in one size.
struct Sheet {
    drawing: Drawing,
    still: Option<Arc<RenderImage>>,
    poses: HashMap<usize, Arc<RenderImage>>,
    used: Instant,
}
#[derive(Default)]
struct Sheets {
    sheets: HashMap<(&'static str, i32), Sheet>,
    /// The views that are drawn again for the next pose.
    awake: HashSet<EntityId>,
    /// Whether poses that are not used are looked for.
    tidied: bool,
}
impl Global for Sheets {}

/// The picture of a pose, or of the emoji at rest, `side` pixels of the screen wide and high.
fn picture(
    glyph: &'static str,
    side: i32,
    pose: Option<usize>,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let now = cx.background_executor().now();
    let renderer = cx.svg_renderer();
    let kept = cx.default_global::<Sheets>();
    let sheet = match kept.sheets.entry((glyph, side)) {
        Entry::Occupied(sheet) => sheet.into_mut(),
        Entry::Vacant(place) => place.insert(Sheet {
            drawing: Drawing::of(glyph)?,
            still: None,
            poses: HashMap::new(),
            used: now,
        }),
    };
    let known = match pose {
        Some(pose) => sheet.poses.get(&pose),
        None => sheet.still.as_ref(),
    };
    if pose.is_some() {
        sheet.used = now;
    }
    if let Some(known) = known {
        return Some(known.clone());
    }
    let svg = renderer
        .parse_svg(sheet.drawing.posed(pose).as_bytes())
        .ok()?;
    let side = size(DevicePixels(side), DevicePixels(side));
    let made = renderer
        .render_parsed(&svg, SvgSize::ExactSize(side))
        .ok()?;
    match pose {
        Some(pose) => _ = sheet.poses.insert(pose, made.clone()),
        None => sheet.still = Some(made.clone()),
    }
    if pose.is_some() && !std::mem::replace(&mut kept.tidied, true) {
        tidy(cx);
    }
    Some(made)
}

/// Throws the poses away that nothing was drawn in for a while.
fn tidy(cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut left = true;
        while left {
            cx.background_executor().timer(KEPT).await;
            left = cx.update(|cx| {
                let now = cx.background_executor().now();
                let kept = cx.default_global::<Sheets>();
                let mut gone = vec![];
                for sheet in kept.sheets.values_mut() {
                    if now.saturating_duration_since(sheet.used) >= KEPT {
                        gone.extend(sheet.poses.drain().map(|(_, picture)| picture));
                    }
                }
                kept.tidied = kept.sheets.values().any(|sheet| !sheet.poses.is_empty());
                let left = kept.tidied;
                for picture in gone {
                    cx.drop_image(picture, None);
                }
                left
            });
        }
    })
    .detach();
}

/// Has the view that is being drawn drawn again when the next pose is due.
fn wake(window: &Window, cx: &mut App) {
    let view = window.current_view();
    if !cx.default_global::<Sheets>().awake.insert(view) {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(step()).await;
        cx.update(|cx| {
            cx.default_global::<Sheets>().awake.remove(&view);
            cx.notify(view);
        });
    })
    .detach();
}

/// When an emoji moves.
#[derive(Clone, Copy, PartialEq)]
pub enum When {
    /// Twice when it is first seen, and as long as the mouse is on it.
    Seen,
    /// As `Seen`, with the mouse on the button that it stands on.
    SeenOn { over: bool },
    /// Only as long as the mouse is on its button.
    Over { over: bool },
}

pub struct Moving {
    id: ElementId,
    glyph: &'static str,
    side: Pixels,
    when: When,
}
impl Moving {
    /// One beside letters of `size`. `id` tells it from the others that stand with it.
    pub fn new(id: impl Into<ElementId>, glyph: &'static str, size: Pixels, when: When) -> Self {
        Self {
            id: id.into(),
            glyph,
            side: size * WIDE,
            when,
        }
    }
}

/// What stays between two frames.
#[derive(Clone, Copy, Default)]
pub struct Play {
    /// It was on the screen.
    seen: bool,
    /// Since when it moves.
    since: Option<Instant>,
}
impl Play {
    /// The pose of this moment. There is none while it stands still.
    fn pose(&mut self, now: Instant, when: When, over: bool) -> Option<usize> {
        let first = !std::mem::replace(&mut self.seen, true);
        let waits = matches!(when, When::Over { .. });
        if self.since.is_none() && (over || first && !waits) {
            self.since = Some(now);
        }
        let since = now.saturating_duration_since(self.since?).as_millis() as u64;
        let round = book().round;
        if !over && (waits || since >= round * book().rounds) {
            self.since = None;
            return None;
        }
        Some((since % round / step().as_millis() as u64) as usize)
    }
}

impl Element for Moving {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(self.side.into(), self.side.into()),
            flex_shrink: 0.,
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        _: &mut App,
    ) -> Option<Hitbox> {
        let own = self.when == When::Seen;
        own.then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal))
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !window.content_mask().bounds.intersects(&bounds) {
            return;
        }
        let over = match self.when {
            When::Seen => hitbox.as_ref().is_some_and(|area| area.is_hovered(window)),
            When::SeenOn { over } | When::Over { over } => over,
        };
        let moves = window.is_window_active() && !cx.reduce_motion();
        let now = cx.background_executor().now();
        let id = id.expect("an element with an id has a global one");
        let pose = window.with_element_state(id, |play: Option<Play>, _| {
            let mut play = play.unwrap_or_default();
            let pose = moves.then(|| play.pose(now, self.when, over)).flatten();
            (pose, play)
        });
        if pose.is_some() {
            wake(window, cx);
        }
        if let Some(area) = hitbox.take() {
            let view = window.current_view();
            window.on_mouse_event(move |_: &MouseMoveEvent, _, window, cx| {
                if area.is_hovered(window) != over {
                    cx.notify(view);
                }
            });
        }
        // The picture has the pixels of the screen, so that it is drawn as sharp as it was made.
        let scale = window.scale_factor();
        let whole = f32::from(self.side) * (SQUARE + 2. * BESIDE) / SQUARE;
        let side = (whole * scale).round();
        let Some(picture) = picture(self.glyph, side as i32, pose, cx) else {
            return;
        };
        let place = |middle: Pixels| px((f32::from(middle) * scale - side / 2.).round() / scale);
        let middle = bounds.center();
        let area = Bounds::new(
            point(place(middle.x), place(middle.y)),
            size(px(side / scale), px(side / scale)),
        );
        _ = window.paint_image(area, area, Default::default(), picture, 0, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, div};
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn every_emoji_has_its_drawing_and_moves() {
        let book = book();
        assert_eq!(book.emoji.len(), 24);
        let steps = book.motions.values().map(|motion| motion.poses.len());
        assert!(
            steps
                .clone()
                .all(|poses| Some(poses) == steps.clone().max())
        );
        for (glyph, _) in &book.emoji {
            let drawing = Drawing::of(glyph).unwrap();
            assert!(!drawing.boxes.is_empty(), "{glyph}");
            let still = drawing.posed(None);
            for pose in 0..steps.clone().max().unwrap() {
                let posed = drawing.posed(Some(pose));
                assert_ne!(posed, still);
                // Nothing leaves what is drawn.
                let tree = Tree::from_str(&posed, &usvg::Options::default()).unwrap();
                let (all, side) = (tree.root().abs_stroke_bounding_box(), SQUARE + 2. * BESIDE);
                let inside = all.left() >= 0. && all.top() >= 0.;
                assert!(
                    inside && all.right() <= side && all.bottom() <= side,
                    "{glyph} {pose}: {all:?}"
                );
            }
        }
    }

    #[test]
    fn they_are_found_where_they_stand_alone() {
        let found = |text: &'static str| -> Vec<&str> {
            let found = within(text).into_iter();
            found
                .map(|(place, glyph)| {
                    assert_eq!(&text[place], glyph);
                    glyph
                })
                .collect()
        };
        assert_eq!(
            found("go \u{1f680}\u{1f44b}, \u{2764}\u{fe0f}"),
            ["\u{1f680}", "\u{1f44b}", "\u{2764}\u{fe0f}"]
        );
        // With a tone of the skin, on fire, and with no color.
        assert!(found("\u{1f44b}\u{1f3fd} \u{2764}\u{fe0f}\u{200d}\u{1f525} \u{2764}").is_empty());
        assert_eq!(within(&"\u{2b50}".repeat(60)).len(), MOST);
        assert_eq!(drawn("\u{1f680}"), Some("\u{1f680}"));
        assert_eq!(drawn("\u{1f4aa}"), None);
    }

    /// Ten of them, and how often they were drawn.
    struct Room(Rc<Cell<usize>>);
    impl Render for Room {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            let some = book().emoji.iter().take(10).enumerate();
            // The mouse of a test is in the corner, and would keep the one below it moving.
            div().flex().p(px(20.)).children(
                some.map(|(at, (glyph, _))| Moving::new(("one", at), glyph, px(14.), When::Seen)),
            )
        }
    }

    #[test]
    fn a_room_is_drawn_only_while_they_move() {
        let mut cx = TestAppContext::single();
        let drawn = Rc::new(Cell::new(0));
        // How often it is drawn in so many seconds.
        let during = |cx: &mut TestAppContext, seconds: u64| {
            let before = drawn.get();
            for _ in 0..seconds * 100 {
                cx.executor().advance_clock(Duration::from_millis(10));
                cx.run_until_parked();
            }
            drawn.get() - before
        };
        let room = cx.add_window(|_, _| Room(drawn.clone()));
        // A window that is not in front.
        assert_eq!(during(&mut cx, 5), 0);
        let begin = |cx: &mut TestAppContext| {
            room.update(cx, |_, window, _| window.activate_window())
                .unwrap();
        };
        begin(&mut cx);
        let steps = 2700 / step().as_millis() as usize;
        let seen = during(&mut cx, 5);
        assert!((steps / 2..=steps + 2).contains(&seen), "{seen} of {steps}");
        assert_eq!(during(&mut cx, 60), 0);
        // The poses are gone by then, and what stands still is not.
        cx.update(|cx| {
            let kept = cx.default_global::<Sheets>();
            assert_eq!(kept.sheets.len(), 10);
            assert!(kept.sheets.values().all(|sheet| sheet.poses.is_empty()));
            assert!(kept.sheets.values().all(|sheet| sheet.still.is_some()));
        });

        // Nothing moves where the system asks for less motion.
        let mut cx = TestAppContext::single();
        cx.update(|cx| cx.set_reduce_motion(true));
        let calm = Rc::new(Cell::new(0));
        let room = cx.add_window(|_, _| Room(calm.clone()));
        room.update(&mut cx, |_, window, _| window.activate_window())
            .unwrap();
        cx.run_until_parked();
        let before = calm.get();
        for _ in 0..500 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
        }
        assert_eq!(calm.get(), before);
    }

    #[test]
    fn one_moves_twice_and_as_long_as_the_mouse_is_on_it() {
        let begin = Instant::now();
        let at = |ms| begin + Duration::from_millis(ms);
        let mut play = Play::default();
        assert_eq!(play.pose(at(0), When::Seen, false), Some(0));
        assert_eq!(play.pose(at(100), When::Seen, false), Some(2));
        assert_eq!(play.pose(at(1360), When::Seen, false), Some(0));
        assert_eq!(play.pose(at(2700), When::Seen, false), None);
        assert_eq!(play.pose(at(2800), When::Seen, false), None);
        assert_eq!(play.pose(at(3000), When::Seen, true), Some(0));
        assert_eq!(play.pose(at(9000), When::Seen, true), Some(13));
        assert_eq!(play.pose(at(9040), When::Seen, false), None);
        let mut play = Play::default();
        let on = |over| When::Over { over };
        assert_eq!(play.pose(at(0), on(false), false), None);
        assert_eq!(play.pose(at(50), on(true), true), Some(0));
        assert_eq!(play.pose(at(100), on(false), false), None);
    }
}
