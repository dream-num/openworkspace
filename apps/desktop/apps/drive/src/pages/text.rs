//! The words of a page of a PDF: what is written on it, where each letter stands, and the links laid over it. A PDF
//! knows letters and places alone, so words and lines are read off how the letters stand to each other.

use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, SoftMask, TransformExt,
        font::{Glyph, GlyphRun},
        hayro_cmap::{BfString, WritingMode},
        interpret_page,
        kurbo::{Affine, BezPath, Point, Rect, Vec2},
    },
    hayro_syntax::{
        Pdf,
        object::{Array, Dict, MaybeRef, Name, Object, String as Bytes},
        page::Page,
    },
};
use std::{
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
};

/// How much of its size a letter stands over its line and under it.
const OVER: f64 = 900.;
const UNDER: f64 = -210.;
/// A gap wider than this part of the size stands between two words.
const APART: f64 = 0.18;
/// How deep the list of a file's named places is followed.
const DEPTH: usize = 12;

/// A place on a page, in points from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Spot {
    fn of(rect: Rect) -> Self {
        Self {
            left: rect.x0 as f32,
            top: rect.y0 as f32,
            right: rect.x1 as f32,
            bottom: rect.y1 as f32,
        }
    }
    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    /// How far a point is from it. The next letter of a line is nearer than the next line.
    fn far(&self, x: f32, y: f32) -> f32 {
        let beside = (self.left - x).max(x - self.right).max(0.);
        let above = (self.top - y).max(y - self.bottom).max(0.);
        beside + 4. * above
    }
}

/// A letter, or several that are drawn as one.
#[derive(Debug)]
struct Letter {
    spot: Spot,
    /// Where it stands in the text.
    said: Range<u32>,
    line: u32,
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Address(String),
    Page(usize),
    /// A place the file has a name for.
    Named(Vec<u8>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub spot: Spot,
    pub to: To,
    /// What is written under it.
    pub words: String,
}

#[derive(Debug, Default)]
pub struct Words {
    text: String,
    letters: Vec<Letter>,
    /// Which way each line runs: to the right in most.
    lines: Vec<Vec2>,
    pub links: Vec<Link>,
}

/// Reads one page after the other. What it learned of the file's fonts is kept from one to the next.
pub struct Reader<'a> {
    pdf: &'a Pdf,
    cache: InterpreterCache<'a>,
}
impl<'a> Reader<'a> {
    pub fn new(pdf: &'a Pdf) -> Self {
        Self {
            pdf,
            cache: InterpreterCache::new(),
        }
    }
    /// The words of a page. One that cannot be read has none.
    pub fn read(&self, page: usize) -> Words {
        let read = || {
            let page = &self.pdf.pages()[page];
            let turned = page.initial_transform(true).to_kurbo();
            let (width, height) = page.render_dimensions();
            let room = Rect::new(0., 0., width.into(), height.into());
            let settings = InterpreterSettings::default();
            let mut context = Context::new(turned, room, &self.cache, page.xref(), settings);
            let mut writer = Writer::default();
            interpret_page(page, &mut context, &mut writer);
            let mut links = links(self.pdf, page, turned);
            for link in &mut links {
                link.words = writer.words.within(link.spot).to_owned();
            }
            writer.words.links = links;
            writer.words
        };
        // A damaged file must not take the client with it.
        catch_unwind(AssertUnwindSafe(read)).unwrap_or_default()
    }
}

/// Listens to what is drawn, and keeps the letters.
#[derive(Default)]
struct Writer {
    words: Words,
    /// Where the last letter ends on its line, and how large it is.
    last: Option<(Point, f64)>,
    /// The first letter of the last piece: what is filled and outlined is drawn twice.
    begun: Option<(Point, usize)>,
}
impl Writer {
    fn letter(&mut self, glyph: &Glyph<'_>, stands: Affine, along: WritingMode) {
        let said = match glyph.as_unicode() {
            Some(BfString::Char(letter)) => plain(letter),
            Some(BfString::String(letters)) => letters.chars().map(plain).collect(),
            // Nobody can say which letter it is.
            None => return,
        };
        let wide = match glyph {
            Glyph::Outline(glyph) => glyph.advance_width(),
            Glyph::Type3(glyph) => glyph.advance_width(),
        };
        let wide = f64::from(wide.filter(|wide| *wide > 0.).unwrap_or(500.));
        let (from, step) = match along {
            WritingMode::Horizontal => (Point::ZERO, Vec2::new(wide, 0.)),
            WritingMode::Vertical => (Point::new(wide / 2., OVER), Vec2::new(0., -1000.)),
        };
        let (begins, ends) = (stands * from, stands * (from + step));
        // How large a letter of this size is, across its line.
        let size = (stands * Point::new(0., 1000.) - stands * Point::ZERO).hypot();
        let way = ends - begins;
        if !size.is_normal() || !way.hypot().is_normal() || said.is_empty() {
            return;
        }
        let way = way.normalize();
        let words = &mut self.words;
        let is_space = said.chars().all(char::is_whitespace);
        let begins_line = self.last.is_none_or(|(last, before)| {
            let gap = begins - last;
            let size = size.max(before);
            way.cross(gap).abs() > size / 2. || way.dot(gap) < -size / 2.
        });
        if begins_line {
            if is_space {
                return;
            }
            if !words.text.is_empty() {
                words.text.push('\n');
            }
            words.lines.push(way);
        } else if let Some((last, before)) = self.last {
            let gap = way.dot(begins - last);
            let before_it = words.text.chars().next_back();
            let after = said.chars().next();
            let joined = [before_it, after].iter().flatten().all(|it| is_joined(*it));
            let has_space = is_space || before_it.is_some_and(char::is_whitespace);
            if gap > APART * size.max(before) && !has_space && !joined {
                words.text.push(' ');
            }
        }
        let corners = Rect::new(0., UNDER, wide, OVER);
        let start = words.text.len() as u32;
        words.text.push_str(&said);
        words.letters.push(Letter {
            spot: Spot::of(stands.transform_rect_bbox(corners)),
            said: start..words.text.len() as u32,
            line: words.lines.len() as u32 - 1,
        });
        self.last = Some((ends, size));
    }
}
impl<'a> Device<'a> for Writer {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        let glyphs = run.glyphs();
        let Some(first) = glyphs.first() else {
            return;
        };
        let begun = Some((
            props.transform * first.transform() * Point::ZERO,
            glyphs.len(),
        ));
        if self.begun == begun {
            return;
        }
        self.begun = begun;
        for glyph in glyphs {
            self.letter(
                glyph,
                props.transform * glyph.transform(),
                run.writing_mode(),
            );
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// The letters a sign stands for: books draw "fi" as one.
fn plain(letter: char) -> String {
    match letter {
        '\u{fb00}' => "ff".into(),
        '\u{fb01}' => "fi".into(),
        '\u{fb02}' => "fl".into(),
        '\u{fb03}' => "ffi".into(),
        '\u{fb04}' => "ffl".into(),
        '\u{fb05}' | '\u{fb06}' => "st".into(),
        // A control sign is no text, and most of them stand for a gap.
        letter if letter.is_control() || letter == '\u{a0}' => " ".into(),
        letter => letter.into(),
    }
}
/// Whether a script writes without spaces between its words, as Chinese and Japanese do.
fn is_joined(letter: char) -> bool {
    matches!(letter, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

impl Words {
    /// How many letters there are, or signs that stand for some.
    pub fn len(&self) -> usize {
        self.letters.len()
    }
    pub fn said(&self, letters: Range<usize>) -> &str {
        let Some(of) = self.letters.get(letters).filter(|of| !of.is_empty()) else {
            return "";
        };
        let (first, last) = (&of[0], &of[of.len() - 1]);
        &self.text[first.said.start as usize..last.said.end as usize]
    }

    /// What is written in a place.
    fn within(&self, place: Spot) -> &str {
        let is_in = |letter: &Letter| {
            let of = letter.spot;
            let (x, y) = ((of.left + of.right) / 2., (of.top + of.bottom) / 2.);
            (place.left..=place.right).contains(&x) && (place.top..=place.bottom).contains(&y)
        };
        let first = self.letters.iter().position(is_in);
        let last = self.letters.iter().rposition(is_in);
        let all = first.zip(last).map(|(first, last)| first..last + 1);
        all.map_or("", |all| self.said(all))
    }

    /// The place between two letters that is nearest to a point.
    pub fn caret(&self, x: f32, y: f32) -> usize {
        let Some((at, letter)) = self.nearest(x, y) else {
            return 0;
        };
        let middle = (
            f64::from(x - (letter.spot.left + letter.spot.right) / 2.),
            f64::from(y - (letter.spot.top + letter.spot.bottom) / 2.),
        );
        let is_past = self.lines[letter.line as usize].dot(middle.into()) > 0.;
        at + usize::from(is_past)
    }
    fn nearest(&self, x: f32, y: f32) -> Option<(usize, &Letter)> {
        let far = |letter: &Letter| letter.spot.far(x, y);
        let letters = self.letters.iter().enumerate();
        letters.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
    }

    /// The word at a point, or its whole line.
    pub fn around(&self, x: f32, y: f32, whole: bool) -> Range<usize> {
        let Some((at, letter)) = self.nearest(x, y) else {
            return 0..0;
        };
        let is_word = |one: &Letter| {
            let said = &self.text[one.said.start as usize..one.said.end as usize];
            said.contains(|letter: char| letter.is_alphanumeric() || letter == '_')
        };
        let belongs = |one: &Letter, next: &Letter| {
            let joined = one.said.end == next.said.start && is_word(one) && is_word(next);
            one.line == next.line && (whole || joined)
        };
        let pairs = self.letters.windows(2);
        let first = pairs
            .clone()
            .take(at)
            .rposition(|pair| !belongs(&pair[0], &pair[1]));
        let last = pairs
            .clone()
            .skip(at)
            .position(|pair| !belongs(&pair[0], &pair[1]));
        debug_assert!(letter.line < self.lines.len() as u32);
        first.map_or(0, |first| first + 1)..last.map_or(self.letters.len(), |last| at + last + 1)
    }

    /// What is covered by these letters: one place for each line, and one for each letter of a line that runs askew.
    pub fn spots(&self, letters: Range<usize>) -> Vec<Spot> {
        let mut out: Vec<(u32, Spot)> = vec![];
        for letter in self.letters.get(letters).unwrap_or_default() {
            let way = self.lines[letter.line as usize];
            let is_straight = way.x.abs() < 0.02 || way.y.abs() < 0.02;
            match out.last_mut() {
                Some((line, spot)) if *line == letter.line && is_straight => {
                    *spot = spot.with(letter.spot);
                }
                _ => out.push((letter.line, letter.spot)),
            }
        }
        out.into_iter().map(|(_, spot)| spot).collect()
    }

    /// Where the page says this, whatever the case and however its lines are broken.
    pub fn find(&self, asked: &str) -> Vec<Range<usize>> {
        let (asked, _) = folded(asked.trim());
        if asked.is_empty() {
            return vec![];
        }
        let (text, places) = folded(&self.text);
        let found = text.match_indices(&asked).map(|(at, asked)| {
            let (first, last) = (places[at], places[at + asked.len() - 1]);
            let start = self.letters.partition_point(|one| one.said.end <= first);
            let end = self.letters.partition_point(|one| one.said.start <= last);
            start..end
        });
        found.collect()
    }
}

/// A text as it is looked through, and for each of its bytes where it comes from.
fn folded(text: &str) -> (String, Vec<u32>) {
    let (mut out, mut places) = (String::with_capacity(text.len()), vec![]);
    for (at, letter) in text.char_indices() {
        if letter.is_whitespace() {
            let next = text[at..].chars().find(|letter| !letter.is_whitespace());
            let before = out.chars().next_back();
            // A line that ends within a Chinese sentence says nothing.
            let joined = before.is_some_and(is_joined) && next.is_some_and(is_joined);
            if !joined && before != Some(' ') {
                out.push(' ');
            }
        } else {
            out.extend(letter.to_lowercase());
        }
        places.resize(out.len(), at as u32);
    }
    (out, places)
}

/// The links that lie over a page.
fn links(pdf: &Pdf, page: &Page<'_>, turned: Affine) -> Vec<Link> {
    let Some(notes) = page.raw().get::<Array<'_>>("Annots") else {
        return vec![];
    };
    let read = |note: Dict<'_>| {
        if note.get::<Name<'_>>("Subtype")?.as_str() != "Link" {
            return None;
        }
        let place = note.get::<hayro::hayro_syntax::object::Rect>("Rect")?;
        let place = Rect::new(place.x0, place.y0, place.x1, place.y1).abs();
        let to = match note.get::<Dict<'_>>("A") {
            Some(act) => match act.get::<Name<'_>>("S")?.as_str() {
                "URI" => {
                    let address = act.get::<Bytes<'_>>("URI")?;
                    To::Address(
                        String::from_utf8_lossy(address.as_bytes())
                            .trim()
                            .to_owned(),
                    )
                }
                "GoTo" => place_of(pdf, &act.get::<Object<'_>>("D")?)?,
                _ => return None,
            },
            None => place_of(pdf, &note.get::<Object<'_>>("Dest")?)?,
        };
        Some(Link {
            spot: Spot::of(turned.transform_rect_bbox(place)),
            to,
            words: String::new(),
        })
    };
    notes.filter_iter::<Dict<'_>>().filter_map(read).collect()
}

/// Where a link within the file leads.
fn place_of(pdf: &Pdf, to: &Object<'_>) -> Option<To> {
    match to {
        Object::Name(name) => Some(To::Named(name.as_ref().to_vec())),
        Object::String(name) => Some(To::Named(name.as_bytes().to_vec())),
        Object::Array(place) => page_of(pdf, place).map(To::Page),
        Object::Dict(place) => page_of(pdf, &place.get("D")?).map(To::Page),
        _ => None,
    }
}
fn page_of(pdf: &Pdf, place: &Array<'_>) -> Option<usize> {
    let MaybeRef::Ref(page) = place.raw_iter().next()? else {
        return None;
    };
    let mut pages = pdf.pages().iter();
    pages.position(|one| one.raw().obj_id() == Some(page.into()))
}

/// The page a name of the file stands for.
pub fn named(pdf: &Pdf, name: &[u8]) -> Option<usize> {
    fn look<'a>(node: &Dict<'a>, name: &[u8], deep: usize) -> Option<Object<'a>> {
        if let Some(names) = node.get::<Array<'_>>("Names") {
            let all: Vec<Object<'a>> = names.iter::<Object<'_>>().collect();
            let pair = all.as_chunks::<2>().0.iter().find(|pair| match &pair[0] {
                Object::String(one) => one.as_bytes() == name,
                _ => false,
            });
            return pair.map(|pair| pair[1].clone());
        }
        let below = node.get::<Array<'_>>("Kids").filter(|_| deep > 0)?;
        below
            .filter_iter::<Dict<'_>>()
            .find_map(|node| look(&node, name, deep - 1))
    }
    let find = || {
        let xref = pdf.xref();
        let root = xref.get::<Dict<'_>>(xref.root_id())?;
        let old = root
            .get::<Dict<'_>>("Dests")
            .and_then(|all| all.get::<Object<'_>>(name));
        let place = old.or_else(|| {
            let names = root.get::<Dict<'_>>("Names")?;
            look(&names.get::<Dict<'_>>("Dests")?, name, DEPTH)
        })?;
        match place_of(pdf, &place)? {
            To::Page(page) => Some(page),
            _ => None,
        }
    };
    catch_unwind(AssertUnwindSafe(find)).ok().flatten()
}
