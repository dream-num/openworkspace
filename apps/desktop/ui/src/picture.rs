//! Pictures of the workspace: avatars, covers and images in messages. They are fetched as the person, once, and a
//! picture that cannot be had leaves its place to what stands in for it.

use crate::{
    Workspace,
    capture::{Capture, capture},
    work,
};
use base64::Engine;
use gpui::{
    App, Asset, ClipboardEntry, ClipboardItem, Image, ImageFormat, ImageSource, Img, SharedString,
    Window, img,
};
use image::{
    DynamicImage, ImageDecoder, ImageReader,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use std::{fs, future::Future, io::Cursor, path::Path, sync::Arc};

/// The most bytes the client downloads for one picture, including the system tray's mark.
pub const MOST: u64 = 32 * 1024 * 1024;
/// The largest file a picture is made from, as on the page.
const LARGEST: u64 = 5 * 1024 * 1024;

pub enum Pictures {}

/// A picture's path, whose it is, and after which return of the connection it is asked for again.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place {
    account: String,
    path: SharedString,
    turn: usize,
    /// It is an address outside of the workspace.
    outside: bool,
}

impl Asset for Pictures {
    type Source = Place;
    type Output = Option<Arc<Image>>;

    fn load(place: Place, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let api = Workspace::try_of(cx).map(|workspace| workspace.api.clone());
        let system = capture(cx);
        let answer = work::aside(move || {
            let (kind, bytes) = match place.path.strip_prefix("data:") {
                _ if place.outside => api?.outside(&place.path, MOST).ok()?,
                Some(carried) => carried_bytes(carried)?,
                None => api?.small_file(&place.path, MOST).ok()?,
            };
            drawn(&kind, bytes, system.as_deref()).map(Arc::new)
        });
        async move { answer.await.ok().flatten() }
    }
}

/// The bytes a record carries itself, such as a contact's picture: `image/png;base64,…`.
fn carried_bytes(carried: &str) -> Option<(String, Vec<u8>)> {
    let (kind, bytes) = carried.split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bytes.trim())
        .ok()?;
    Some((kind.to_owned(), bytes))
}

/// What the bytes are. They say it better than a header does.
pub fn format(kind: &str, bytes: &[u8]) -> Option<ImageFormat> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', ..] => ImageFormat::Gif,
        [b'B', b'M', ..] => ImageFormat::Bmp,
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => ImageFormat::Tiff,
        [0, 0, 1, 0, ..] => ImageFormat::Ico,
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => ImageFormat::Webp,
        _ if kind.contains("svg") => ImageFormat::Svg,
        _ => return None,
    })
}

/// The bytes as GPUI draws them. What it does not read itself, such as AVIF and HEIC, the system may read. It takes its
/// time.
pub fn drawn(kind: &str, bytes: Vec<u8>, system: Option<&dyn Capture>) -> Option<Image> {
    if let Some(format) = format(kind, &bytes) {
        return Some(Image::from_bytes(format, bytes));
    }
    let file = system?.decode(&bytes)?.bmp()?;
    Some(Image::from_bytes(ImageFormat::Bmp, file))
}

/// The pictures of what was copied, as they are sent. Windows keeps a copied picture as it stands on the screen, so
/// that one of the whole screen has 30 MB: it becomes a PNG, as a browser makes it.
pub fn pasted(item: &ClipboardItem) -> Vec<Image> {
    let pictures = item.entries.iter().filter_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(packed(image).unwrap_or_else(|| image.clone())),
        _ => None,
    });
    pictures.collect()
}
fn packed(image: &Image) -> Option<Image> {
    if image.format() != ImageFormat::Bmp {
        return None;
    }
    let kind = image::ImageFormat::Bmp;
    let mut picture = image::load_from_memory_with_format(image.bytes(), kind).ok()?;
    // Some programs leave the fourth byte of a pixel empty, which would say that nothing is to be seen.
    if picture.color().has_alpha() && picture.to_rgba8().pixels().all(|one| one[3] == 0) {
        picture = picture.to_rgb8().into();
    }
    let mut content = vec![];
    let to =
        PngEncoder::new_with_quality(&mut content, CompressionType::Fast, FilterType::Adaptive);
    picture.write_with_encoder(to).ok()?;
    Some(Image::from_bytes(ImageFormat::Png, content))
}

/// A picture that is there, or none while it is fetched and where it cannot be had. `path` is a path of the workspace,
/// or a `data:` address that carries the picture.
pub fn picture(path: &str, window: &mut Window, cx: &mut App) -> Option<Img> {
    let image = at(path, false, window, cx)?;
    Some(img(ImageSource::Image(image)))
}
/// The same as what is drawn, for whoever has to know how large it is.
pub fn image(path: &str, window: &mut Window, cx: &mut App) -> Option<Arc<Image>> {
    at(path, false, window, cx)
}
/// A picture from an address outside of the workspace. Asking for it tells that place where the person is, as in a
/// browser: this is for pictures that the page shows by themselves too, such as those of a form.
pub fn outside(address: &str, window: &mut Window, cx: &mut App) -> Option<Arc<Image>> {
    at(address, true, window, cx)
}

fn at(path: &str, outside: bool, window: &mut Window, cx: &mut App) -> Option<Arc<Image>> {
    asked(path, outside, window, cx).flatten()
}

/// A picture of the workspace once it is known whether it can be had. None as long as it is on its way.
pub fn known(path: &str, window: &mut Window, cx: &mut App) -> Option<Option<Arc<Image>>> {
    asked(path, false, window, cx)
}

fn asked(
    path: &str,
    outside: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Option<Arc<Image>>> {
    let workspace = Workspace::try_of(cx)?;
    let path = SharedString::from(path.to_owned());
    let place = Place {
        account: workspace.account(),
        turn: workspace.missing.get(&path).copied().unwrap_or(0),
        path,
        outside,
    };
    let Some(image) = window.use_asset::<Pictures>(&place, cx)? else {
        let returns = Workspace::hub(cx).read(cx).returns;
        if place.turn != returns {
            let missing = &mut cx.global_mut::<Workspace>().missing;
            missing.insert(place.path, returns);
            window.request_animation_frame();
        }
        return Some(None);
    };
    Some(Some(image))
}

/// A picture from a file, cut to a square of `side` points around its middle, as a PNG in base64: how the workspace
/// keeps the pictures of groups and of the organization. None where the file is no picture, or a very large one.
pub fn square(path: &Path, side: u32) -> Option<String> {
    if fs::metadata(path).ok()?.len() > LARGEST {
        return None;
    }
    let picture = image::load_from_memory(&fs::read(path).ok()?).ok()?;
    let picture = picture.resize_to_fill(side, side, image::imageops::FilterType::CatmullRom);
    let mut content = Cursor::new(vec![]);
    picture
        .write_to(&mut content, image::ImageFormat::Png)
        .ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(content.into_inner()))
}

/// The longest side of a picture that something carries in itself, and the most letters of it, as on the page.
const SIDE: f32 = 1440.;
const LETTERS: usize = 512 * 1024;

/// A copy of a picture that what shows it carries in itself, such as a form: whoever sees that needs no right to the
/// file it was made from. It is made smaller until it fits. None where the bytes are no picture.
pub fn carry(bytes: &[u8]) -> Option<String> {
    let reader = ImageReader::new(Cursor::new(bytes));
    let mut decoder = reader.with_guessed_format().ok()?.into_decoder().ok()?;
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turned) = turned {
        picture.apply_orientation(turned);
    }
    let longest = picture.width().max(picture.height()) as f32;
    let scale = (SIDE / longest).min(1.);
    let clear = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|one| one[3] < 255);
    [1., 0.75, 0.5, 0.25].into_iter().find_map(|factor| {
        let long = |side: u32| ((side as f32 * scale * factor).round() as u32).max(1);
        let (wide, high) = (long(picture.width()), long(picture.height()));
        let filter = image::imageops::FilterType::CatmullRom;
        let copy = picture.resize_exact(wide, high, filter);
        let mut content = Cursor::new(vec![]);
        let kind = if clear {
            copy.write_to(&mut content, image::ImageFormat::Png).ok()?;
            "png"
        } else {
            let to = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut content, 86);
            copy.to_rgb8().write_with_encoder(to).ok()?;
            "jpeg"
        };
        let content = base64::engine::general_purpose::STANDARD.encode(content.into_inner());
        let copy = format!("data:image/{kind};base64,{content}");
        (copy.len() <= LETTERS).then_some(copy)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carried_picture_fits_and_keeps_what_is_clear() {
        let draw = |letter: u8, alpha: u8| {
            let picture = image::RgbaImage::from_fn(2000, 1000, |x, y| {
                let mix = |by: u32| (x.wrapping_mul(by) ^ y.wrapping_mul(31)) as u8 ^ letter;
                image::Rgba([mix(7), mix(13), mix(17), if x < 9 { alpha } else { 255 }])
            });
            let mut content = Cursor::new(vec![]);
            let format = image::ImageFormat::Png;
            picture.write_to(&mut content, format).unwrap();
            content.into_inner()
        };
        let copy = carry(&draw(1, 255)).unwrap();
        assert!(copy.starts_with("data:image/jpeg;base64,") && copy.len() <= LETTERS);
        let copy = carry(&draw(2, 0)).unwrap();
        assert!(copy.starts_with("data:image/png;base64,") && copy.len() <= LETTERS);
        let (_, bytes) = carried_bytes(copy.strip_prefix("data:").unwrap()).unwrap();
        let picture = image::load_from_memory(&bytes).unwrap();
        assert_eq!(picture.width(), picture.height() * 2);
        assert_eq!(carry(b"no picture"), None);
    }
    #[test]
    fn a_picture_from_the_clipboard_of_windows_is_packed() {
        let copied = |alpha: u8, kind: ImageFormat| {
            let one = |x: u32, _| image::Rgba([(x / 40) as u8, 90, 200, alpha]);
            let mut content = Cursor::new(vec![]);
            let to = match kind {
                ImageFormat::Bmp => image::ImageFormat::Bmp,
                _ => image::ImageFormat::Png,
            };
            let picture = image::RgbaImage::from_fn(1200, 700, one);
            picture.write_to(&mut content, to).unwrap();
            Image::from_bytes(kind, content.into_inner())
        };
        for alpha in [0, 255] {
            let screen = copied(alpha, ImageFormat::Bmp);
            let sent = pasted(&ClipboardItem::new_image(&screen));
            assert_eq!(sent[0].format(), ImageFormat::Png);
            assert!(sent[0].bytes().len() * 20 < screen.bytes().len());
            let sent = image::load_from_memory(sent[0].bytes()).unwrap().to_rgba8();
            assert_eq!(*sent.get_pixel(1199, 0), image::Rgba([29, 90, 200, 255]));
        }
        // What is packed already goes as it is.
        let packed = copied(255, ImageFormat::Png);
        let sent = pasted(&ClipboardItem::new_image(&packed));
        assert_eq!(sent[0].bytes(), packed.bytes());
    }
}
