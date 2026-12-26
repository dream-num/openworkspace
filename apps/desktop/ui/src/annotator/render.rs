//! How marks look. One way draws them on the screen and into the file: what is seen is what is sent. GPUI's own
//! renderer of SVG makes them into points, so that nothing else is needed for it. A mosaic is made in the points of the
//! picture themselves: the file holds the blocks and nothing of what was under them.

use super::model::{Area, Drawing, LINE, MARKER, Mark, Place, Shape, at, block, whole};
use crate::capture::Picture;
use gpui::{DevicePixels, RenderImage, SvgRenderer, SvgSize, SvgTextFont, size};
use std::{f32::consts::PI, fmt::Write, sync::Arc};

/// The letters of the client, and those of the three systems for what it has none of.
const LATIN: &str = "Roboto, 'Helvetica Neue', 'Segoe UI', 'Noto Sans', 'DejaVu Sans', sans-serif";
const CHINESE: &str = "'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei', 'Noto Sans CJK SC', 'Noto Sans SC', 'Droid Sans Fallback', sans-serif";
/// Where letters stand in their line, in parts of their size.
const FOOT: f32 = 0.975;
/// GPUI makes no picture larger than this at once.
const TILE: u32 = 4096;

/// Whether a letter is one of the Chinese font, with its marks and wide forms.
fn chinese(letter: char) -> bool {
    matches!(letter, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}
fn escaped(letter: char, to: &mut String) {
    match letter {
        '<' => to.push_str("&lt;"),
        '>' => to.push_str("&gt;"),
        '&' => to.push_str("&amp;"),
        letter if letter.is_control() => {}
        letter => to.push(letter),
    }
}
/// A line of letters in pieces, each in one font.
fn pieces(line: &str) -> Vec<(bool, String)> {
    let mut all: Vec<(bool, String)> = vec![];
    for letter in line.chars() {
        let own = chinese(letter);
        match all.last_mut() {
            // A space stays with what is before it.
            Some((kind, piece)) if *kind == own || letter == ' ' => piece.push(letter),
            _ => all.push((own, letter.into())),
        }
    }
    all
}
fn font(chinese: bool) -> &'static str {
    if chinese { CHINESE } else { LATIN }
}

/// How wide the longest line of a text is.
pub fn width_of(text: &str, letters: f32, renderer: &SvgRenderer) -> f32 {
    let wide = |(chinese, piece): (bool, String)| {
        let font = SvgTextFont {
            family: font(chinese),
            size: letters,
            weight: "500",
            style: "normal",
        };
        renderer.measure_text_width(&piece, &font).unwrap_or(0.)
    };
    let line = |line: &str| pieces(line).into_iter().map(wide).sum::<f32>();
    text.split('\n').map(line).fold(0., f32::max)
}

/// The tip and the two other corners of an arrow's head, whose length grows with the line.
fn head(from: Place, to: Place, width: f32) -> [Place; 3] {
    let (long, away) = (width * 4., (to.y - from.y).atan2(to.x - from.x));
    let corner = |turn: f32| {
        let turn = away + turn;
        at(to.x - long * turn.cos(), to.y - long * turn.sin())
    };
    [to, corner(PI / 7.), corner(-PI / 7.)]
}
/// White on a dark colour, and dark on a light one.
pub fn on(colour: u32) -> u32 {
    let [_, red, green, blue] = colour.to_be_bytes().map(f32::from);
    if red * 0.299 + green * 0.587 + blue * 0.114 > 165. {
        0x202124
    } else {
        0xffffff
    }
}

/// The mark as SVG, in points of the picture. A mosaic has none.
fn drawn(mark: &Mark, to: &mut String) -> std::fmt::Result {
    let Mark { colour, width, .. } = mark;
    let line = format!(
        r##"fill="none" stroke="#{colour:06x}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round""##
    );
    let path = |all: &[Place]| {
        let mut path = String::new();
        for (at, place) in all.iter().enumerate() {
            let _ = write!(
                path,
                "{}{} {}",
                if at == 0 { 'M' } else { 'L' },
                place.x,
                place.y
            );
        }
        // A dot is a line that goes nowhere.
        if let [only] = all {
            let _ = write!(path, "L{} {}", only.x + 0.01, only.y);
        }
        path
    };
    match &mark.shape {
        Shape::Rectangle(area) => write!(
            to,
            r#"<rect x="{}" y="{}" width="{}" height="{}" {line}/>"#,
            area.near.x,
            area.near.y,
            area.wide(),
            area.high(),
        ),
        Shape::Ellipse(area) => write!(
            to,
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {line}/>"#,
            (area.near.x + area.far.x) / 2.,
            (area.near.y + area.far.y) / 2.,
            area.wide() / 2.,
            area.high() / 2.,
        ),
        Shape::Line(from, end) => write!(to, r#"<path d="{}" {line}/>"#, path(&[*from, *end])),
        Shape::Arrow(from, end) => {
            let [tip, left, right] = head(*from, *end, *width);
            // The line stops inside the head, so that a wide line does not blunt the tip.
            let neck = at((left.x + right.x) / 2., (left.y + right.y) / 2.);
            write!(to, r#"<path d="{}" {line}/>"#, path(&[*from, neck]))?;
            let head = path(&[tip, left, right]);
            write!(to, r##"<path d="{head}Z" fill="#{colour:06x}"/>"##)
        }
        Shape::Pen(all) => write!(to, r#"<path d="{}" {line}/>"#, path(all)),
        Shape::Marker(all) => {
            // What is under it is read through it.
            let wide = width * MARKER;
            let line = format!(
                r##"fill="none" stroke="#{colour:06x}" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="0.4""##
            );
            write!(to, r#"<path d="{}" {line}/>"#, path(all))
        }
        Shape::Number(middle, number) => {
            let disc = mark.disc();
            let high = disc
                * if *number < 10 {
                    1.25
                } else if *number < 100 {
                    1.
                } else {
                    0.75
                };
            write!(
                to,
                r##"<circle cx="{}" cy="{}" r="{disc}" fill="#{colour:06x}"/><text x="{}" y="{}" text-anchor="middle" font-family="{LATIN}" font-weight="500" font-size="{high}" fill="#{:06x}">{number}</text>"##,
                middle.x,
                middle.y,
                middle.x,
                middle.y + high * 0.355,
                on(*colour),
            )
        }
        Shape::Text(from, text, _) => {
            let high = mark.letters();
            for (row, line) in text.split('\n').enumerate() {
                let foot = from.y + (row as f32 * LINE + FOOT) * high;
                write!(
                    to,
                    r##"<text x="{}" y="{foot}" xml:space="preserve" font-weight="500" font-size="{high}" fill="#{colour:06x}">"##,
                    from.x,
                )?;
                for (chinese, piece) in pieces(line) {
                    write!(to, r#"<tspan font-family="{}">"#, font(chinese))?;
                    piece.chars().for_each(|letter| escaped(letter, to));
                    to.push_str("</tspan>");
                }
                to.push_str("</text>");
            }
            Ok(())
        }
        Shape::Mosaic(_) => Ok(()),
    }
}

/// The part of a mark that lies in `area`, made as large as `size` points of the screen.
pub fn sprite(
    mark: &Mark,
    area: Area,
    (width, height): (u32, u32),
    renderer: &SvgRenderer,
) -> Option<Arc<RenderImage>> {
    let mut all = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{} {} {} {}" preserveAspectRatio="none">"#,
        area.near.x,
        area.near.y,
        area.wide(),
        area.high(),
    );
    drawn(mark, &mut all).ok()?;
    all.push_str("</svg>");
    let parsed = renderer.parse_svg(all.as_bytes()).ok()?;
    let to = size(DevicePixels(width as i32), DevicePixels(height as i32));
    renderer.render_parsed(&parsed, SvgSize::ExactSize(to)).ok()
}

/// The same with one more point on each side, equal to the one beside it. A picture that is not drawn point for point is
/// mixed at its edges with whatever stands next to it in the memory of the screen.
pub fn edged(image: &RenderImage) -> Option<Arc<RenderImage>> {
    let (from, size) = (image.as_bytes(0)?, image.size(0));
    let (width, height) = (size.width.0 as usize, size.height.0 as usize);
    let mut points = Vec::with_capacity((width + 2) * (height + 2) * 4);
    for y in 0..height + 2 {
        let row = &from[(y.clamp(1, height) - 1) * width * 4..][..width * 4];
        points.extend_from_slice(&row[..4]);
        points.extend_from_slice(row);
        points.extend_from_slice(&row[width * 4 - 4..]);
    }
    Some(Picture::new(width as u32 + 2, height as u32 + 2, points).image())
}

/// A part of the picture in whole points.
type Part = ((u32, u32), (u32, u32));

/// A part of the picture with what was drawn on it.
pub fn under(picture: &Picture, marks: &[Mark], part: Part, renderer: &SvgRenderer) -> Picture {
    let ((left, top), (width, height)) = part;
    let mut points = picture.part((left, top), (width, height)).points.to_vec();
    let own = Area::between(
        at(left as f32, top as f32),
        at((left + width) as f32, (top + height) as f32),
    );
    for (before, mark) in marks.iter().enumerate() {
        let Some(area) = mark.covers().shared(&own) else {
            continue;
        };
        if let Shape::Mosaic(area) = mark.shape {
            let hidden = mosaic(picture, &marks[..before], area, renderer);
            let ((x, y), _) = whole(area, (picture.width, picture.height));
            put(&mut points, part, &hidden, (x, y));
        } else {
            let ((x, y), (wide, high)) = whole(
                Area {
                    near: at(area.near.x.floor(), area.near.y.floor()),
                    far: at(area.far.x.ceil(), area.far.y.ceil()),
                },
                (picture.width, picture.height),
            );
            for (x, wide) in tiles(x, wide) {
                for (y, high) in tiles(y, high) {
                    let area = Area::between(
                        at(x as f32, y as f32),
                        at((x + wide) as f32, (y + high) as f32),
                    );
                    if let Some(sprite) = sprite(mark, area, (wide, high), renderer) {
                        blend(&mut points, part, &sprite, (x, y));
                    }
                }
            }
        }
    }
    Picture::new(width, height, points)
}
fn tiles(from: u32, long: u32) -> impl Iterator<Item = (u32, u32)> + Clone {
    (0..long)
        .step_by(TILE as usize)
        .map(move |at| (from + at, (long - at).min(TILE)))
}

/// What a mosaic shows: its part of the picture, with what was drawn there before, in blocks of one colour each.
pub fn mosaic(picture: &Picture, before: &[Mark], area: Area, renderer: &SvgRenderer) -> Picture {
    let part = whole(area, (picture.width, picture.height));
    let seen = under(picture, before, part, renderer);
    let block = block(picture.width, picture.height) as usize;
    let (width, height) = (seen.width as usize, seen.height as usize);
    let mut points = Arc::unwrap_or_clone(seen.points);
    for top in (0..height).step_by(block) {
        for left in (0..width).step_by(block) {
            let (rows, columns) = (
                top..(top + block).min(height),
                left..(left + block).min(width),
            );
            let mut sum = [0_u32; 4];
            for y in rows.clone() {
                for point in points[(y * width + columns.start) * 4..(y * width + columns.end) * 4]
                    .as_chunks::<4>()
                    .0
                {
                    sum.iter_mut()
                        .zip(point)
                        .for_each(|(sum, value)| *sum += u32::from(*value));
                }
            }
            let count = (rows.len() * columns.len()) as u32;
            let mean = sum.map(|sum| (sum / count) as u8);
            for y in rows {
                for point in points[(y * width + columns.start) * 4..(y * width + columns.end) * 4]
                    .as_chunks_mut::<4>()
                    .0
                {
                    *point = mean;
                }
            }
        }
    }
    Picture::new(width as u32, height as u32, points)
}

/// Goes over the rows that a picture put at `(x, y)` has in common with `part`: the points there, and its own.
fn rows<'a>(
    points: &'a mut [u8],
    ((left, top), (width, height)): Part,
    (x, y): (u32, u32),
    from: &'a [u8],
    (wide, high): (u32, u32),
    mut row: impl FnMut(&mut [u8], &[u8]),
) {
    let (first, last) = (x.max(left), (x + wide).min(left + width));
    if first >= last {
        return;
    }
    let long = (last - first) as usize * 4;
    for line in y.max(top)..(y + high).min(top + height) {
        let to = ((line - top) * width + first - left) as usize * 4;
        let own = ((line - y) * wide + first - x) as usize * 4;
        row(&mut points[to..to + long], &from[own..own + long]);
    }
}
fn put(points: &mut [u8], part: Part, picture: &Picture, to: (u32, u32)) {
    let size = (picture.width, picture.height);
    rows(points, part, to, &picture.points, size, |to, from| {
        to.copy_from_slice(from)
    });
}
/// Lays a sprite over the points. Both may be seen through.
fn blend(points: &mut [u8], part: Part, sprite: &RenderImage, to: (u32, u32)) {
    let Some(from) = sprite.as_bytes(0) else {
        return;
    };
    let size = sprite.size(0);
    let size = (size.width.0 as u32, size.height.0 as u32);
    rows(points, part, to, from, size, |to, from| {
        for (to, from) in to
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(from.as_chunks::<4>().0)
        {
            let (over, under) = (u32::from(from[3]), u32::from(to[3]));
            if over == 0 {
                continue;
            }
            // Of what is below, so much is still seen.
            let left = under * (255 - over) / 255;
            let all = over + left;
            for (to, from) in to[..3].iter_mut().zip(from) {
                *to = ((u32::from(*from) * over + u32::from(*to) * left + all / 2) / all) as u8;
            }
            to[3] = all as u8;
        }
    });
}

/// The finished picture, in its own points: everything that was drawn, cut to what is kept.
pub fn finished(picture: &Picture, drawing: &Drawing, renderer: &SvgRenderer) -> Picture {
    let size = (picture.width, picture.height);
    let part = drawing
        .crop
        .map_or(((0, 0), size), |crop| whole(crop, size));
    under(picture, &drawing.marks, part, renderer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> SvgRenderer {
        SvgRenderer::new(Arc::new(()))
    }
    /// Stripes, each two points wide, dark and light.
    fn stripes() -> Picture {
        let row = (0..200_u32).flat_map(|x| {
            if x / 2 % 2 == 0 {
                [40, 40, 40, 255]
            } else {
                [220, 220, 220, 255]
            }
        });
        let row: Vec<u8> = row.collect();
        Picture::new(200, 100, row.repeat(100))
    }
    fn point(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * picture.width + x) * 4) as usize;
        picture.points[at..at + 4].try_into().unwrap()
    }
    fn mark(shape: Shape) -> Mark {
        Mark {
            shape,
            colour: 0xd93025,
            width: 6.,
        }
    }
    fn area(x: f32, y: f32, far_x: f32, far_y: f32) -> Area {
        Area::between(at(x, y), at(far_x, far_y))
    }
    const RED: [u8; 4] = [0x25, 0x30, 0xd9, 255];

    #[test]
    fn a_picture_without_marks_is_the_picture() {
        let picture = stripes();
        assert_eq!(
            finished(&picture, &Drawing::default(), &renderer()),
            picture
        );
    }

    #[test]
    fn marks_are_where_they_were_drawn_and_nowhere_else() {
        let picture = stripes();
        let drawing = Drawing {
            marks: vec![
                mark(Shape::Rectangle(area(20., 20., 80., 60.))),
                mark(Shape::Line(at(100., 80.), at(180., 80.))),
                mark(Shape::Number(at(150., 40.), 1)),
            ],
            crop: None,
        };
        let done = finished(&picture, &drawing, &renderer());
        assert_eq!((done.width, done.height), (200, 100));
        for (x, y) in [(20, 40), (50, 20), (80, 59), (140, 80), (134, 30)] {
            assert_eq!(point(&done, x, y), RED, "{x} {y}");
        }
        for (x, y) in [(50, 40), (5, 5), (100, 50), (190, 90)] {
            assert_eq!(point(&done, x, y), point(&picture, x, y), "{x} {y}");
        }
        // The digit is white on the red disc.
        let white = (140..160).any(|x| point(&done, x, 40)[1] > 240);
        assert!(white, "no digit is seen");
    }

    #[test]
    fn a_marker_is_seen_through() {
        let picture = stripes();
        let line = Mark {
            shape: Shape::Marker(vec![at(20., 50.), at(180., 50.)]),
            colour: 0xf9ab00,
            width: 6.,
        };
        let drawing = Drawing {
            marks: vec![line],
            crop: None,
        };
        let done = finished(&picture, &drawing, &renderer());
        let (dark, light) = (point(&done, 100, 50), point(&done, 102, 50));
        assert!(dark[2] > 100 && dark[2] < 150, "{dark:?}");
        assert!(
            light[2] > dark[2] + 60,
            "what is under it is still told apart: {light:?}"
        );
        assert_eq!(point(&done, 100, 70), point(&picture, 100, 70));
    }

    #[test]
    fn a_mosaic_leaves_nothing_of_what_was_under_it() {
        let picture = stripes();
        let text = mark(Shape::Line(at(0., 50.), at(200., 50.)));
        let hidden = mark(Shape::Mosaic(area(24., 26., 124., 86.)));
        let drawing = Drawing {
            marks: vec![text, hidden],
            crop: None,
        };
        let renderer = renderer();
        let done = finished(&picture, &drawing, &renderer);
        // Every point of a block has one colour, the stripes are gone, and so is the line.
        let first = point(&done, 24, 26);
        for (x, y) in [(25, 26), (26, 27), (35, 37)] {
            assert_eq!(point(&done, x, y), first);
        }
        assert!((100..160).contains(&first[0]), "{first:?}");
        assert_ne!(point(&done, 60, 50), RED);
        assert_eq!(point(&done, 10, 50), RED);
        assert_eq!(point(&done, 130, 90), point(&picture, 130, 90));

        // A part of it is the same part of the whole.
        let part = under(&picture, &drawing.marks, ((50, 40), (30, 20)), &renderer);
        assert_eq!(part, done.part((50, 40), (30, 20)));
        let cut = Drawing {
            crop: Some(area(50., 40., 80., 60.)),
            ..drawing
        };
        assert_eq!(finished(&picture, &cut, &renderer), part);
    }

    #[test]
    fn letters_are_written_in_both_scripts() {
        let renderer = renderer();
        let (short, long) = (
            width_of("Hi", 20., &renderer),
            width_of("Hi there", 20., &renderer),
        );
        assert!(short > 5. && long > short * 2., "{short} {long}");
        let chinese = "\u{4f60}\u{597d}";
        assert_eq!(
            pieces(&format!("Hi {chinese}!")),
            [
                (false, "Hi ".into()),
                (true, chinese.into()),
                (false, "!".into())
            ]
        );
        let text = mark(Shape::Text(at(10., 10.), "Hi <&> x\nyou".into(), 100.));
        let drawing = Drawing {
            marks: vec![text],
            crop: None,
        };
        let done = finished(&stripes(), &drawing, &renderer);
        let red = |rows: std::ops::Range<u32>| {
            rows.flat_map(|y| (0..200).map(move |x| (x, y)))
                .filter(|(x, y)| point(&done, *x, *y) == RED)
                .count()
        };
        assert!(red(10..55) > 100, "the first line is there");
        assert!(red(55..100) > 100, "and the second");
    }

    #[test]
    fn an_edge_is_as_what_it_ends() {
        let points: Vec<u8> = (0..6).flat_map(|point| [point; 4]).collect();
        let image = edged(&Picture::new(3, 2, points).image()).unwrap();
        let of = image.as_bytes(0).unwrap().iter().step_by(4).copied();
        #[rustfmt::skip]
        assert_eq!(of.collect::<Vec<_>>(), [
            0, 0, 1, 2, 2,
            0, 0, 1, 2, 2,
            3, 3, 4, 5, 5,
            3, 3, 4, 5, 5,
        ]);
    }
}
