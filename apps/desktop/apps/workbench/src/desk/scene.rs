//! What a desk can stand on: the page's pictures, which are part of the program, and one of the person's own. A veil
//! keeps the words on it readable, and a card can let a little of it through. The page's side is
//! `modules/workbench/client/desk/{Backdrop.tsx,own.ts,useOwn.ts}` and `desk.css`.

use super::state::Own;
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{
    AnyElement, App, Bounds, Context, Corners, Hsla, Image, ImageFormat, Pixels, RenderImage, Size,
    canvas, div, img, linear_color_stop, linear_gradient, point, prelude::*, px, size,
};
use image::{
    DynamicImage, Frame, ImageDecoder, ImageFormat as Format, ImageReader, Rgb, RgbImage,
    codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use ows_client::{CallError, api::Answer, api::Api, transfer};
use ows_ui::{Calls, Loaded, Look, Paints, Workspace, desk::u, look::over, work::aside};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::HashMap,
    io::Cursor,
    rc::Rc,
    sync::{Arc, OnceLock},
};

/// Wide enough for a large screen; a photograph has several times as many points.
const WIDEST: u32 = 2560;
const SMALL: u32 = 160;
/// How wide the blurred one is when it is painted. A card shows a part of it, which begins at a whole point of it: they
/// are small enough for a card to move over it without a jerk.
const SOFT: u32 = 960;
pub const LARGEST: u64 = 16 * 1024 * 1024;

/// A picture of the page's.
pub struct Built {
    pub id: &'static str,
    whole: &'static [u8],
    soft: &'static [u8],
    small: &'static [u8],
    drawn: OnceLock<Arc<Image>>,
}
macro_rules! built {
    ($id:literal) => {
        Built {
            id: $id,
            whole: built!($id, ""),
            soft: built!($id, "-blur"),
            small: built!($id, "-thumb"),
            drawn: OnceLock::new(),
        }
    };
    ($id:literal, $kind:literal) => {
        include_bytes!(concat!(
            "../../../../../../modules/workbench/client/desk/backdrops/",
            $id,
            $kind,
            ".webp"
        ))
    };
}
/// In the order they are offered.
pub static BUILT: [Built; 7] = [
    built!("alps"),
    built!("dusk"),
    built!("fjord"),
    built!("lake"),
    built!("peak"),
    built!("sea"),
    built!("dunes"),
];
impl Built {
    pub fn small(&self) -> Arc<Image> {
        let make = || Arc::new(Image::from_bytes(ImageFormat::Webp, self.small.to_vec()));
        self.drawn.get_or_init(make).clone()
    }
    fn read(&self) -> Option<Scene> {
        let read = |bytes| image::load_from_memory_with_format(bytes, Format::WebP).ok();
        let soft = read(self.soft)?.into_rgb8();
        Some(Scene::of(&read(self.whole)?, soft, Tones::BUILT))
    }
}

/// Which picture.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Picture {
    Built(&'static str),
    Own(Own),
}
impl Picture {
    /// What a desk stands on. None is the clean ground, also for a picture this client does not have.
    pub fn of(backdrop: &str, own: Option<&Own>) -> Option<Self> {
        if backdrop == super::state::OWN {
            return own.cloned().map(Self::Own);
        }
        let built = BUILT.iter().find(|built| built.id == backdrop)?;
        Some(Self::Built(built.id))
    }
}

/// What a picture's own brightness asks for, each a share from 0 to 1. The page's own were made pale by hand. One of the
/// person's is whatever they have, a night sky or a snowfield, so how much it is covered comes from how bright it is:
/// the words on it stay readable, and it does not glare in the dark.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Tones {
    /// How much of the ground lies over the picture in the dark. In the light one share suits every picture.
    dark: f32,
    /// How much of a glass card is the card in the light. In the dark one share suits every picture.
    card: f32,
}
impl Tones {
    const BUILT: Self = Self {
        dark: 0.72,
        card: 0.62,
    };
    fn of(picture: &RgbImage) -> Self {
        let luma = |Rgb([red, green, blue]): &Rgb<u8>| {
            (0.2126 * f32::from(*red) + 0.7152 * f32::from(*green) + 0.0722 * f32::from(*blue))
                / 255.
        };
        let mut lumas: Vec<f32> = picture.pixels().map(luma).collect();
        lumas.sort_by(f32::total_cmp);
        let count = lumas.len().max(1) as f32;
        let mean = lumas.iter().sum::<f32>() / count;
        let darkest = lumas.get((count * 0.02) as usize).copied().unwrap_or(mean);
        Self {
            // Brings the middle of the picture to where the page's own have theirs.
            dark: ((mean - 0.245) / (mean - 0.03)).clamp(0.35, 0.78),
            // A card at least this bright looks clean over a dark picture, and the faintest words on it keep 4.5:1.
            card: ((0.885 - lifted(darkest)) / (1. - lifted(darkest))).clamp(0.62, 0.82),
        }
    }
}
/// How bright a share of the picture is once the glass has lifted it, as [`glazed`] does.
fn lifted(luma: f32) -> f32 {
    ((luma - 0.5) * 0.4 + 0.5) * 1.4
}

/// A picture ready to stand under a desk.
pub struct Scene {
    whole: Arc<RenderImage>,
    soft: RgbImage,
    tones: Tones,
    wide: f32,
    high: f32,
}
fn drawn(picture: impl Into<DynamicImage>) -> Arc<RenderImage> {
    let mut picture = picture.into().into_rgba8();
    // The window takes blue first.
    for point in picture.pixels_mut() {
        point.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}
impl Scene {
    fn of(whole: &DynamicImage, soft: RgbImage, tones: Tones) -> Self {
        let high = SOFT * soft.height() / soft.width().max(1);
        Self {
            wide: whole.width() as f32,
            high: whole.height() as f32,
            soft: image::imageops::resize(&soft, SOFT, high.max(1), FilterType::Triangle),
            whole: drawn(whole.clone()),
            tones,
        }
    }
    pub fn whole(&self) -> Arc<RenderImage> {
        self.whole.clone()
    }
    /// Where the whole picture is when it fills `room` and nothing of it is stretched.
    fn covers(&self, room: Bounds<Pixels>) -> Bounds<Pixels> {
        let (wide, high) = (f32::from(room.size.width), f32::from(room.size.height));
        let scale = (wide / self.wide).max(high / self.high);
        let filled: Size<Pixels> = size(px(self.wide * scale), px(self.high * scale));
        let start = point(
            room.origin.x + (room.size.width - filled.width) / 2.,
            room.origin.y + (room.size.height - filled.height) / 2.,
        );
        Bounds::new(start, filled)
    }
}

/// The blurred picture under most of the card's own surface. It is brought near the card's own brightness and its colors
/// up, so that a card lets light and color through rather than gray.
fn glazed(soft: &RgbImage, tones: Tones, card: Hsla, dark: bool) -> RgbImage {
    let (saturation, contrast, brightness, share) = if dark {
        (1.4, 1., 0.55, 0.7)
    } else {
        (1.6, 0.4, 1.4, tones.card)
    };
    let card = card.to_rgb();
    let card = [card.r, card.g, card.b];
    let mut glass = soft.clone();
    for Rgb(point) in glass.pixels_mut() {
        let [red, green, blue] = point.map(|part| f32::from(part) / 255.);
        let gray = 0.213 * red + 0.715 * green + 0.072 * blue;
        for ((part, was), card) in point.iter_mut().zip([red, green, blue]).zip(card) {
            let part_of = (gray + (was - gray) * saturation).clamp(0., 1.);
            let part_of = ((part_of - 0.5) * contrast + 0.5).clamp(0., 1.);
            let part_of = (part_of * brightness).clamp(0., 1.);
            *part = ((card * share + part_of * (1. - share)) * 255.).round() as u8;
        }
    }
    glass
}

/// Blurs small points in place, along the rows and then along the columns, twice.
fn soften(picture: &mut RgbImage) {
    const RADIUS: i64 = 4;
    let (width, height) = (i64::from(picture.width()), i64::from(picture.height()));
    let mut line = vec![[0f32; 3]; width.max(height) as usize];
    let mut run = |count: i64, place: &dyn Fn(i64) -> (u32, u32)| {
        for (at, blurred) in line.iter_mut().enumerate().take(count as usize) {
            let mut sum = [0f32; 3];
            for near in at as i64 - RADIUS..=at as i64 + RADIUS {
                let (x, y) = place(near.clamp(0, count - 1));
                for (sum, part) in sum.iter_mut().zip(picture.get_pixel(x, y).0) {
                    *sum += f32::from(part);
                }
            }
            *blurred = sum.map(|sum| sum / (2 * RADIUS + 1) as f32);
        }
        for (at, blurred) in line.iter().enumerate().take(count as usize) {
            let (x, y) = place(at as i64);
            picture.put_pixel(x, y, Rgb(blurred.map(|part| part.round() as u8)));
        }
    };
    for _ in 0..2 {
        for y in 0..height {
            run(width, &|x| (x as u32, y as u32));
        }
        for x in 0..width {
            run(height, &|y| (x as u32, y as u32));
        }
    }
}

/// The person's own picture, made smaller, as this computer keeps it. Drive records every reading of a file's bytes as a
/// download, so a desk that read the picture each time it opens would move megabytes and fill the record. One is kept,
/// for one person in one organization. It goes when they sign out, when the desk no longer has it, and when Drive no
/// longer lets them read it.
#[derive(Clone, Deserialize, Serialize)]
struct Kept {
    file: String,
    version: i64,
    whole: String,
    soft: String,
    tones: Tones,
}
const KEPT: &str = "workbench picture";

fn jpeg(picture: &RgbImage, quality: u8) -> Option<String> {
    let mut bytes = vec![];
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(picture)
        .ok()?;
    Some(STANDARD.encode(bytes))
}
impl Kept {
    fn scene(&self) -> Option<Scene> {
        let read = |text: &str| image::load_from_memory(&STANDARD.decode(text).ok()?).ok();
        let soft = read(&self.soft)?.into_rgb8();
        Some(Scene::of(&read(&self.whole)?, soft, self.tones))
    }
    fn of(own: &Own, bytes: &[u8]) -> Option<Self> {
        let reader = ImageReader::new(Cursor::new(bytes));
        let reader = reader.with_guessed_format().ok()?;
        // By what is in it, and not by its name.
        if !matches!(reader.format()?, Format::Jpeg | Format::Png | Format::WebP) {
            return None;
        }
        let mut decoder = reader.into_decoder().ok()?;
        // Telephones write a picture as it was held, and say how it is to be turned.
        let turned = decoder.orientation().ok()?;
        let mut picture = DynamicImage::from_decoder(decoder).ok()?;
        picture.apply_orientation(turned);
        let whole = on_white(&within(picture, WIDEST));
        let whole = DynamicImage::from(whole);
        let mut soft = within(whole.clone(), SMALL).into_rgb8();
        soften(&mut soft);
        Some(Self {
            file: own.file.clone(),
            version: own.version,
            whole: jpeg(&whole.into_rgb8(), 86)?,
            soft: jpeg(&soft, 70)?,
            tones: Tones::of(&soft),
        })
    }
}
/// No longer than this at its longer side.
fn within(picture: DynamicImage, longest: u32) -> DynamicImage {
    if picture.width().max(picture.height()) <= longest {
        return picture;
    }
    picture.resize(longest, longest, FilterType::Triangle)
}
/// What is transparent in the file is white, as it is on paper.
fn on_white(picture: &DynamicImage) -> RgbImage {
    let picture = picture.to_rgba8();
    RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [red, green, blue, alpha] = picture.get_pixel(x, y).0;
        let share = f32::from(alpha) / 255.;
        let on = |part: u8| (f32::from(part) * share + 255. * (1. - share)).round() as u8;
        Rgb([on(red), on(green), on(blue)])
    })
}

/// The pictures of this visit, for the desk and for the dialog that offers them.
#[derive(Default)]
pub struct Scenes {
    all: HashMap<Picture, Loaded<Rc<Scene>>>,
    /// Those of the person's that were only looked at so far.
    seen: HashMap<Own, Kept>,
}
impl Scenes {
    pub fn get(&self, picture: &Picture) -> Option<&Loaded<Rc<Scene>>> {
        self.all.get(picture)
    }
    pub fn ready(&self, picture: &Picture) -> Option<Rc<Scene>> {
        self.all.get(picture)?.ready().cloned()
    }
    /// The desk stands on one that was read for the dialog: from now on this computer has it.
    pub fn keep(&mut self, picture: &Picture, cx: &App) {
        let Picture::Own(own) = picture else {
            return;
        };
        if let Some(kept) = self.seen.remove(own) {
            let workspace = Workspace::of(cx);
            let (store, account) = (workspace.store.clone(), workspace.account());
            drop(aside(move || store.keep(&account, KEPT, &Some(kept))));
        }
    }
    /// Reads it, unless it is there or on its way. One that failed is tried again. `keep` is the desk's own use of a
    /// picture of the person's: this computer then has it the next time.
    pub fn load(&mut self, picture: &Picture, keep: bool, cx: &mut Context<Self>) {
        if matches!(
            self.all.get(picture),
            Some(Loaded::Waiting | Loaded::Ready(_))
        ) {
            return;
        }
        self.all.insert(picture.clone(), Loaded::Waiting);
        cx.notify();
        let of = picture.clone();
        match picture.clone() {
            Picture::Built(id) => {
                let read = aside(move || BUILT.iter().find(|one| one.id == id)?.read());
                cx.spawn(async move |this, cx| {
                    let scene = read.await.ok().flatten();
                    let scene = scene.ok_or(CallError::Unreadable(id.into()));
                    let _ = this.update(cx, |this, cx| this.take(of, scene, cx));
                })
                .detach();
            }
            Picture::Own(own) => {
                let workspace = Workspace::of(cx);
                let (store, account) = (workspace.store.clone(), workspace.account());
                cx.work(
                    move |api| {
                        let kept = store.answer::<Option<Kept>>(&account, KEPT).flatten();
                        let kept =
                            kept.filter(|it| it.file == own.file && it.version == own.version);
                        let there = kept.is_some();
                        let read = kept.map_or_else(|| fetched(&own, &api), Ok);
                        if keep {
                            match &read {
                                Ok(kept) if !there => store.keep(&account, KEPT, &Some(kept)),
                                Err(CallError::Refused(_)) => {
                                    store.keep(&account, KEPT, &None::<Kept>);
                                }
                                _ => {}
                            }
                        }
                        let read = read?;
                        let scene = read
                            .scene()
                            .ok_or(CallError::Unreadable(own.file.clone()))?;
                        Ok((scene, (!there && !keep).then_some((own, read))))
                    },
                    move |this, read: Answer<(Scene, Option<(Own, Kept)>)>, cx| {
                        let scene = read.map(|(scene, seen)| {
                            this.seen.extend(seen);
                            scene
                        });
                        this.take(of, scene, cx);
                    },
                );
            }
        }
    }
    fn take(&mut self, picture: Picture, scene: Answer<Scene>, cx: &mut Context<Self>) {
        self.all
            .entry(picture)
            .or_default()
            .take(scene.map(Rc::new));
        cx.notify();
    }
    /// The dialog is closed: only the one the desk stands on is still needed.
    pub fn only(&mut self, picture: Option<&Picture>) {
        self.all.retain(|known, _| Some(known) == picture);
        self.seen.clear();
    }
}
/// This computer keeps no picture that the desk has given up.
pub fn forget(cx: &App) {
    let workspace = Workspace::of(cx);
    let (store, account) = (workspace.store.clone(), workspace.account());
    drop(aside(move || {
        if store
            .answer::<Option<Kept>>(&account, KEPT)
            .flatten()
            .is_some()
        {
            store.keep(&account, KEPT, &None::<Kept>);
        }
    }));
}
fn fetched(own: &Own, api: &Api) -> Answer<Kept> {
    let (_, bytes) = api.bytes(&transfer::content_of(&own.file), LARGEST)?;
    Kept::of(own, &bytes).ok_or_else(|| CallError::Unreadable(own.file.clone()))
}

/// Where the backdrop is in the window, for the cards that let it through: it does not scroll, and they do.
pub type Under = Rc<Cell<Bounds<Pixels>>>;

/// The picture and its veil, as large as the place it is in. `head`: the words of the desk's head stand on it.
/// `round` are its corners.
pub fn backdrop(scene: &Scene, under: &Under, head: bool, round: f32, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let dark = cx.global::<Look>().dark;
    let veil = if dark {
        over(gpui::black(), 0.62, paint.surface)
    } else {
        paint.surface
    };
    let (above, below) = if dark {
        (0.86, scene.tones.dark)
    } else {
        (0.72, 0.22)
    };
    let (above, below) = (veil.opacity(above), veil.opacity(below));
    let under = under.clone();
    let place = canvas(move |bounds, _, _| under.set(bounds), |_, (), _, _| {});
    let falls = linear_gradient(
        180.,
        linear_color_stop(above, 0.),
        linear_color_stop(below, 1.),
    );
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(
            img(scene.whole.clone())
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(round))
                .object_fit(gpui::ObjectFit::Cover),
        )
        .map(|picture| {
            if !head {
                return picture.child(div().absolute().inset_0().rounded(px(round)).bg(below));
            }
            picture
                .child(div().absolute().top_0().w_full().h(px(72.)).bg(above))
                .child(div().absolute().top(px(72.)).w_full().h(px(168.)).bg(falls))
                .child(div().absolute().top(px(240.)).bottom_0().w_full().bg(below))
        })
        .child(place.absolute().inset_0().size_full())
        .into_any_element()
}

/// The glass of a scene in the colors in use, made once for all of its cards.
#[derive(Clone)]
pub struct Glass {
    scene: Rc<Scene>,
    image: Arc<RenderImage>,
    look: (&'static str, bool),
}
impl Glass {
    pub fn of(scene: &Rc<Scene>, card: Hsla, cx: &App) -> Self {
        let look = cx.global::<Look>();
        Self {
            image: drawn(glazed(&scene.soft, scene.tones, card, look.dark)),
            scene: scene.clone(),
            look: (look.palette.id, look.dark),
        }
    }
    /// Whether it is still the one of this scene in these colors.
    pub fn fits(&self, scene: &Rc<Scene>, cx: &App) -> bool {
        let look = cx.global::<Look>();
        Rc::ptr_eq(&self.scene, scene) && self.look == (look.palette.id, look.dark)
    }
    /// A card's own share of the backdrop. The blur is in the picture, so that a card is moved over the desk without
    /// anything being blurred again: the picture only stands still under it.
    pub fn draw(&self, under: &Under, round: f32) -> impl IntoElement + use<> {
        let (glass, under) = (self.clone(), under.clone());
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let whole = glass.scene.covers(under.get());
                let corners = Corners::all(u(round).to_pixels(window.rem_size()));
                let _ = window.paint_image(bounds, whole, corners, glass.image, 0, false);
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(shade: u8) -> RgbImage {
        RgbImage::from_pixel(20, 10, Rgb([shade; 3]))
    }

    #[test]
    fn every_backdrop_of_the_page_can_be_read() {
        for built in &BUILT {
            let scene = built.read().expect(built.id);
            assert_eq!((scene.wide, scene.high), (1920., 1200.), "{}", built.id);
            assert_eq!(scene.soft.dimensions(), (960, 600), "{}", built.id);
        }
        let page = include_str!("../../../../../../platform/core/src/desk.ts");
        let list = page.split("deskBackdrops = [").nth(1).unwrap();
        let list = list.split(']').next().unwrap();
        let ids: Vec<_> = list.split('"').skip(1).step_by(2).collect();
        let ours = BUILT.iter().map(|built| built.id);
        let theirs = ids.into_iter().filter(|id| !["calm", "own"].contains(id));
        assert!(ours.eq(theirs), "the page offers others");
    }

    #[test]
    fn a_bright_picture_is_covered_more_in_the_dark_and_a_dark_one_more_by_a_card() {
        let (night, snow) = (Tones::of(&plain(40)), Tones::of(&plain(250)));
        assert!(snow.dark > 0.75, "{snow:?}");
        assert_eq!(snow.card, 0.62);
        assert_eq!(night.dark, 0.35, "the picture is still seen");
        assert!((0.75..=0.82).contains(&night.card), "{night:?}");
    }

    #[test]
    fn a_blur_keeps_an_even_ground_and_spreads_a_point() {
        let mut even = plain(90);
        soften(&mut even);
        assert_eq!(even, plain(90));
        let mut one = plain(0);
        one.put_pixel(10, 5, Rgb([255; 3]));
        soften(&mut one);
        let (at, near) = (one.get_pixel(10, 5).0[0], one.get_pixel(13, 5).0[0]);
        assert!(at < 30 && near > 0 && near <= at, "{at} {near}");
    }

    #[test]
    fn a_picture_covers_its_place_from_the_middle() {
        let scene = Scene::of(&DynamicImage::new_rgb8(200, 100), plain(0), Tones::BUILT);
        let room = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(100.)));
        let whole = scene.covers(room);
        assert_eq!(whole.size, size(px(200.), px(100.)));
        assert_eq!(whole.origin, point(px(-40.), px(20.)));
    }
}
