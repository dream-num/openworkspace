//! Prepare each sync state once per mark. Progress and tooltip changes need no image work.

use super::{Shown, Sign};
use image::{DynamicImage, ImageReader, Limits, Pixel, Rgba, RgbaImage, imageops};
use std::{
    io::Cursor,
    sync::{Arc, LazyLock},
};

// Twice the displayed size. macOS draws an 18 point template, the other systems use 16.
const SIDE: u32 = if cfg!(target_os = "macos") { 36 } else { 32 };
const BADGE: u32 = 16;
const RIM: u32 = 1;
const CORNER: u32 = SIDE - BADGE - 2 * RIM;
const PRODUCT: &[u8] = include_bytes!("../../../app/icons/mark.png");
static BUILT_IN: LazyLock<Mark> = LazyLock::new(|| {
    Mark::prepare(PRODUCT, cfg!(target_os = "macos")).expect("the packaged Open Workspace mark")
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark(Arc<Pictures>);

#[derive(Debug, PartialEq, Eq)]
struct Pictures {
    plain: Vec<u8>,
    even: Vec<u8>,
    works: Vec<u8>,
    paused: Vec<u8>,
    troubled: Vec<u8>,
}

impl Mark {
    /// Decode away from the main thread. An opaque organization logo must keep its colors even on
    /// macOS, where treating it as a template would draw a solid square.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Self::prepare(bytes, false)
    }

    fn prepare(bytes: &[u8], template: bool) -> Option<Self> {
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        // Bound decoding even if a server sends more than the brand settings allow.
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        reader.limits(limits);
        let scaled = scale(reader.decode().ok()?);
        if scaled.pixels().all(|point| point[3] == 0) {
            return None;
        }
        let mut base = RgbaImage::from_pixel(SIDE, SIDE, Rgba([0; 4]));
        let x = (SIDE - scaled.width()) / 2;
        let y = (SIDE - scaled.height()) / 2;
        imageops::replace(&mut base, &scaled, x.into(), y.into());
        let plain = native(&base)?;

        // Fit the whole rim inside the icon. Fade over one pixel at its outer edge, including
        // where the template cuts the badge out of the mark instead of painting it white.
        let radius = (BADGE / 2 + RIM) as f32;
        let center = CORNER as f32 + radius;
        for y in CORNER..SIDE {
            for x in CORNER..SIDE {
                let distance = (x as f32 + 0.5 - center).hypot(y as f32 + 0.5 - center);
                let coverage = (radius + 0.5 - distance).clamp(0., 1.);
                let point = base.get_pixel_mut(x, y);
                if template {
                    point[3] = (point[3] as f32 * (1. - coverage)).round() as u8;
                } else {
                    point.blend(&Rgba([255, 255, 255, (255. * coverage).round() as u8]));
                }
            }
        }
        let badged = |bytes: &[u8]| {
            let badge = image::load_from_memory(bytes).ok()?.into_rgba8();
            let mut icon = base.clone();
            let at = i64::from(CORNER + RIM);
            imageops::overlay(&mut icon, &badge, at, at);
            native(&icon)
        };
        Some(Self(Arc::new(Pictures {
            plain,
            even: badged(include_bytes!("../../tray/even-color.png"))?,
            works: badged(include_bytes!("../../tray/works-color.png"))?,
            paused: badged(include_bytes!("../../tray/paused-color.png"))?,
            troubled: badged(include_bytes!("../../tray/troubled-color.png"))?,
        })))
    }
}

/// Resize with premultiplied alpha so transparent pixels can't tint the edges of the mark.
fn scale(picture: DynamicImage) -> RgbaImage {
    let filter = imageops::FilterType::CatmullRom;
    if !picture.color().has_alpha() {
        return picture.resize(SIDE, SIDE, filter).into_rgba8();
    }
    let mut pixels = picture.into_rgba8();
    for point in pixels.pixels_mut() {
        let alpha = u16::from(point[3]);
        if alpha < 255 {
            point.apply_without_alpha(|c| ((u16::from(c) * alpha + 127) / 255) as u8);
        }
    }
    let mut scaled = DynamicImage::ImageRgba8(pixels)
        .resize(SIDE, SIDE, filter)
        .into_rgba8();
    for point in scaled.pixels_mut() {
        let alpha = u16::from(point[3]);
        if alpha > 0 && alpha < 255 {
            point
                .apply_without_alpha(|c| ((u16::from(c) * 255 + alpha / 2) / alpha).min(255) as u8);
        }
    }
    scaled
}

impl Shown {
    pub(super) fn picture(&self) -> &[u8] {
        let mark = self.mark.as_ref().unwrap_or_else(|| &BUILT_IN);
        match self.sign {
            Sign::Chat => &mark.0.plain,
            Sign::Even => &mark.0.even,
            Sign::Works => &mark.0.works,
            Sign::Paused => &mark.0.paused,
            Sign::Troubled => &mark.0.troubled,
        }
    }
}

#[cfg(target_os = "linux")]
fn native(picture: &RgbaImage) -> Option<Vec<u8>> {
    Some(
        picture
            .pixels()
            .flat_map(|&Rgba([r, g, b, a])| [a, r, g, b])
            .collect(),
    )
}

#[cfg(not(target_os = "linux"))]
fn native(picture: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(bytes: &[u8]) -> RgbaImage {
        #[cfg(target_os = "linux")]
        {
            assert_eq!(bytes.len(), (SIDE * SIDE * 4) as usize);
            RgbaImage::from_fn(SIDE, SIDE, |x, y| {
                let at = ((y * SIDE + x) * 4) as usize;
                Rgba([bytes[at + 1], bytes[at + 2], bytes[at + 3], bytes[at]])
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            image::load_from_memory(bytes).unwrap().into_rgba8()
        }
    }

    #[test]
    fn transparent_pixels_do_not_darken_a_scaled_edge() {
        let picture = RgbaImage::from_fn(2 * SIDE, 2 * SIDE, |x, _| {
            if x <= SIDE {
                Rgba([255; 4])
            } else {
                Rgba([0; 4])
            }
        });
        let scaled = scale(DynamicImage::ImageRgba8(picture));
        let Rgba([r, g, b, a]) = *scaled.get_pixel(SIDE / 2, SIDE / 2);
        assert!(a > 0 && a < 255);
        assert_eq!([r, g, b], [255; 3]);
    }

    #[test]
    fn the_whole_badge_has_a_smooth_rim_inside_the_icon() {
        // A solid dark mark makes the white rim and the template's cutout easy to measure.
        let picture = RgbaImage::from_pixel(SIDE, SIDE, Rgba([0, 0, 0, 255]));
        let mut png = Cursor::<Vec<u8>>::default();
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let color = pixels(&Mark::from_bytes(png.get_ref()).unwrap().0.even);
        let template = pixels(&Mark::prepare(png.get_ref(), true).unwrap().0.even);
        let center = (CORNER + SIDE) / 2;
        for side in [CORNER, SIDE - 1] {
            for (x, y) in [(center, side), (side, center)] {
                assert!(color.get_pixel(x, y)[0] > 240);
                assert!(template.get_pixel(x, y)[3] < 15);
            }
            for (x, y) in [(center + 2, side), (side, center + 2)] {
                assert!((1..240).contains(&color.get_pixel(x, y)[0]));
                assert!((1..240).contains(&template.get_pixel(x, y)[3]));
            }
        }
    }

    #[test]
    fn every_sync_state_keeps_the_mark_and_has_its_own_badge() {
        let custom = Mark::from_bytes(include_bytes!("../../../app/icons/48.png")).unwrap();
        for mark in [None, Some(custom)] {
            let mut shown = Shown {
                sign: Sign::Chat,
                mark,
                words: String::default(),
                lines: vec![],
                preview: false,
            };
            let plain = pixels(shown.picture());
            assert_eq!(plain.dimensions(), (SIDE, SIDE));
            let mut seen = vec![plain.clone()];
            for sign in [Sign::Even, Sign::Works, Sign::Paused, Sign::Troubled] {
                shown.sign = sign;
                let icon = pixels(shown.picture());
                assert!(!seen.contains(&icon));
                for (x, y, pixel) in plain.enumerate_pixels() {
                    if x < CORNER || y < CORNER {
                        assert_eq!(icon.get_pixel(x, y), pixel);
                    }
                }
                seen.push(icon);
            }
        }
    }

    #[test]
    fn a_wide_mark_is_centered_and_an_unusable_one_leaves_the_product_mark() {
        let encode = |width, point| {
            let picture = RgbaImage::from_pixel(width, 16, Rgba(point));
            let mut png = Cursor::<Vec<u8>>::default();
            picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
            png.into_inner()
        };
        let color = [26, 89, 193, 255];
        let mark = Mark::from_bytes(&encode(32, color)).unwrap();
        let plain = pixels(&mark.0.plain);
        assert_eq!(plain.get_pixel(0, SIDE / 2).0, color);
        assert_eq!(plain.get_pixel(SIDE / 2, 0)[3], 0);
        assert_eq!(plain.get_pixel(SIDE / 2, SIDE - 1)[3], 0);
        assert!(Mark::from_bytes(&encode(32, [0; 4])).is_none());
        assert!(Mark::from_bytes(&encode(4097, color)).is_none());
        assert!(Mark::from_bytes(b"broken image").is_none());
    }
}
