//! The small picture a file is sent with, which stands for it wherever files are listed: the page draws the same as it
//! uploads (`platform/client-core/src/thumbnails.ts`). The workspace makes none by itself.

use crate::capture::{Capture, Picture, capture};
use base64::Engine;
use gpui::{App, SvgRenderer, SvgSize, size};
use image::{ExtendedColorType, ImageEncoder, codecs::webp::WebPEncoder};
use ows_client::transfer::media_type;
use std::{fs, path::Path, sync::Arc};

/// How wide it is at most, as on the page.
const WIDE: u32 = 416;
/// A picture beyond this is not read for it.
const MOST: u64 = 200 * 1024 * 1024;

/// Makes them. It is asked for on the main thread, and does its work off it.
#[derive(Clone)]
pub struct Maker {
    system: Option<Arc<dyn Capture>>,
    vectors: SvgRenderer,
}

impl Maker {
    pub fn of(cx: &App) -> Self {
        Self {
            system: capture(cx),
            vectors: cx.svg_renderer(),
        }
    }

    /// The small picture of a file as a `data:` address. None for what is neither a picture nor a film, and for one
    /// that this computer cannot read: it is sent without.
    pub fn picture(&self, path: &Path) -> Option<String> {
        let kind = media_type(&path.file_name()?.to_string_lossy())?;
        let picture = if kind.starts_with("video/") {
            self.system.as_ref()?.poster(path)?
        } else if kind.starts_with("image/") {
            (fs::metadata(path).ok()?.len() <= MOST).then_some(())?;
            self.read(kind, &fs::read(path).ok()?)?
        } else {
            return None;
        };
        address(&picture.small(WIDE))
    }

    fn read(&self, kind: &str, bytes: &[u8]) -> Option<Picture> {
        if kind != "image/svg+xml" {
            return Picture::read(bytes).or_else(|| self.system.as_ref()?.decode(bytes));
        }
        // A drawing has no size of its own: it is made as wide as the small picture, and a tall one within reason.
        let drawing = self.vectors.parse_svg(bytes).ok()?;
        let whole = self.vectors.render_parsed(&drawing, 1.).ok()?.size(0);
        let (wide, high) = (whole.width.0 as f32, whole.height.0 as f32);
        let share = (WIDE as f32 / wide).min(4. * WIDE as f32 / high);
        let side = |side: f32| ((side * share).round() as i32).max(1).into();
        let made = size(side(wide), side(high));
        let made = self
            .vectors
            .render_parsed(&drawing, SvgSize::ExactSize(made));
        let made = made.ok()?;
        let size = made.size(0);
        let points = made.as_bytes(0)?.to_vec();
        Some(Picture::new(
            size.width.0 as u32,
            size.height.0 as u32,
            points,
        ))
    }
}

/// A photograph is kept as a JPEG. What one can see through stays so, which takes a WebP.
fn address(picture: &Picture) -> Option<String> {
    let (points, _) = picture.points.as_chunks::<4>();
    if points.iter().all(|[.., opaque]| *opaque == 255) {
        return picture.address(picture.width);
    }
    let points: Vec<u8> = points
        .iter()
        .flat_map(|[blue, green, red, opaque]| [*red, *green, *blue, *opaque])
        .collect();
    let (mut file, colors) = (vec![], ExtendedColorType::Rgba8);
    WebPEncoder::new_lossless(&mut file)
        .write_image(&points, picture.width, picture.height, colors)
        .ok()?;
    let words = base64::engine::general_purpose::STANDARD.encode(file);
    Some(format!("data:image/webp;base64,{words}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{Devices, Film, Later, Source, Stage, Stills, Tell, Wish};
    use std::path::PathBuf;

    /// A computer that reads what this client cannot.
    struct Knows;
    impl Capture for Knows {
        fn stills(&self, _: bool) -> Later<Stills> {
            unreachable!()
        }
        fn leaves_us_out(&self) -> bool {
            true
        }
        fn devices(&self) -> Later<Devices> {
            unreachable!()
        }
        fn sources(&self) -> Later<Vec<Source>> {
            unreachable!()
        }
        fn hears_computer(&self) -> bool {
            false
        }
        fn open(&self, _: Wish) -> Later<Arc<dyn Stage>> {
            unreachable!()
        }
        fn film(&self, _: PathBuf, _: Tell<Picture>) -> Later<Arc<dyn Film>> {
            unreachable!()
        }
        fn poster(&self, _: &Path) -> Option<Picture> {
            Some(Picture::new(832, 468, [9, 9, 200, 255].repeat(832 * 468)))
        }
        fn decode(&self, bytes: &[u8]) -> Option<Picture> {
            bytes
                .starts_with(b"....ftypavif")
                .then(|| Picture::new(2, 2, vec![255; 16]))
        }
    }

    fn sizes(address: Option<String>, kind: &str) -> (u32, u32) {
        let address = address.expect("a small picture");
        let start = format!("data:image/{kind};base64,");
        let words = address.strip_prefix(&start).expect("its kind");
        let bytes = base64::engine::general_purpose::STANDARD.decode(words);
        let picture = Picture::read(&bytes.unwrap()).unwrap();
        (picture.width, picture.height)
    }

    #[test]
    fn a_file_gets_the_small_picture_the_page_would_draw() {
        let maker = Maker {
            system: Some(Arc::new(Knows)),
            vectors: SvgRenderer::new(Arc::new(())),
        };
        let folder = tempfile::tempdir().unwrap();
        let made = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            fs::write(&path, bytes).unwrap();
            maker.picture(&path)
        };
        let photo = Picture::new(1200, 600, [1, 2, 3, 255].repeat(720_000));
        assert_eq!(
            sizes(made("photo.png", &photo.png().unwrap()), "jpeg"),
            (416, 208)
        );
        let clear = Picture::new(100, 50, [1, 2, 3, 40].repeat(5000));
        // It is not made larger, and one still sees through it.
        assert_eq!(
            sizes(made("clear.png", &clear.png().unwrap()), "webp"),
            (100, 50)
        );
        let icon = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="12"><path d="M0 0h9v9z"/></svg>"#;
        assert_eq!(sizes(made("icon.svg", icon), "webp"), (416, 208));
        assert_eq!(sizes(made("clip.mp4", b"a film"), "jpeg"), (416, 234));
        assert_eq!(sizes(made("new.avif", b"....ftypavif"), "jpeg"), (2, 2));
        assert_eq!(made("notes.txt", b"words"), None);
        assert_eq!(made("broken.png", b"words"), None);
    }
}
