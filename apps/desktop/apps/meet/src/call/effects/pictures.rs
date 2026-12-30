//! What can stand behind a person: the page's photos and colours (`modules/meet/client/call/background.ts`), and a
//! picture of their own.

use gpui::{Image, ImageFormat, RenderImage};
use image::{
    DynamicImage, Frame, ImageDecoder, ImageFormat as Format, ImageReader, imageops::FilterType,
};
use ows_backdrop::Picture;
use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::{Arc, OnceLock},
};

/// From the lower left to the upper right.
pub const COLOURS: [(&str, [[u8; 3]; 3]); 4] = [
    ("sky", [[177, 240, 239], [105, 156, 200], [32, 61, 122]]),
    ("sunrise", [[255, 219, 158], [240, 147, 128], [150, 55, 96]]),
    ("forest", [[208, 227, 186], [96, 152, 129], [21, 62, 66]]),
    ("violet", [[243, 220, 253], [179, 160, 231], [80, 72, 136]]),
];

pub struct Photo {
    pub id: &'static str,
    whole: &'static [u8],
    small: &'static [u8],
    /// The small one, as the window draws it.
    drawn: OnceLock<Arc<Image>>,
}
macro_rules! photo {
    ($id:literal) => {
        Photo {
            id: $id,
            whole: include_bytes!(concat!(
                "../../../../../../../modules/meet/client/backgrounds/meet-",
                $id,
                ".webp"
            )),
            small: include_bytes!(concat!(
                "../../../../../../../modules/meet/client/backgrounds/meet-",
                $id,
                "-thumb.webp"
            )),
            drawn: OnceLock::new(),
        }
    };
}
/// By where they were taken.
pub static PLACES: [(&str, [Photo; 4]); 3] = [
    (
        "home",
        [
            photo!("lounge"),
            photo!("sofa"),
            photo!("books"),
            photo!("vintage"),
        ],
    ),
    (
        "business",
        [
            photo!("room"),
            photo!("desk"),
            photo!("office"),
            photo!("atrium"),
        ],
    ),
    (
        "scenery",
        [
            photo!("lake"),
            photo!("coast"),
            photo!("mist"),
            photo!("dawn"),
        ],
    ),
];

impl Photo {
    pub fn of(id: &str) -> Option<&'static Self> {
        PLACES
            .iter()
            .flat_map(|(_, all)| all)
            .find(|it| it.id == id)
    }
    pub fn small(&self) -> Arc<Image> {
        let make = || Arc::new(Image::from_bytes(ImageFormat::Webp, self.small.to_vec()));
        self.drawn.get_or_init(make).clone()
    }
    /// Reads all of it, which takes a moment.
    pub fn whole(&self) -> Option<Arc<Picture>> {
        let read = image::load_from_memory_with_format(self.whole, Format::WebP);
        behind(&read.ok()?)
    }
}

fn behind(picture: &DynamicImage) -> Option<Arc<Picture>> {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    Picture::of(width, height, &picture.to_rgb8()).map(Arc::new)
}

/// A picture of the person's own. It is in the memory alone, until the client ends.
#[derive(Clone)]
pub struct Own {
    pub whole: Arc<Picture>,
    pub small: Arc<RenderImage>,
}

/// How large a file may be, and how long its longer side is at most when it is used.
const LARGEST: u64 = 10 * 1024 * 1024;
const LONGEST: u32 = 1920;
/// The size of the small one: two dots for each point of the panel.
const SMALL: (u32, u32) = (160, 120);

impl Own {
    /// Reads a file, or answers nothing where it is no picture that can be used.
    pub fn read(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        if file.metadata().ok()?.len() > LARGEST {
            return None;
        }
        let reader = ImageReader::new(BufReader::new(file));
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
        if picture.width().max(picture.height()) > LONGEST {
            picture = picture.resize(LONGEST, LONGEST, FilterType::Triangle);
        }
        let mut small = picture
            .resize_to_fill(SMALL.0, SMALL.1, FilterType::Triangle)
            .to_rgba8();
        // The window takes blue first.
        for point in small.pixels_mut() {
            point.0.swap(0, 2);
        }
        Some(Self {
            whole: behind(&picture)?,
            small: Arc::new(RenderImage::new(vec![Frame::new(small)])),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn every_photo_can_be_read() {
        for (_, photos) in &PLACES {
            for photo in photos {
                let whole = photo.whole().expect(photo.id);
                assert_eq!(whole.size(), (1280, 720), "{}", photo.id);
                let small = image::load_from_memory_with_format(photo.small, Format::WebP);
                assert_eq!(small.expect(photo.id).width(), 256, "{}", photo.id);
            }
        }
    }

    /// The colours of the page, so that a change there is noticed here.
    #[test]
    fn the_colours_and_places_are_those_of_the_page() {
        let page = ows_page::flat(include_str!(
            "../../../../../../../modules/meet/client/call/background.ts"
        ));
        for (id, colours) in COLOURS {
            let colours =
                colours.map(|[red, green, blue]| format!("\"#{red:02x}{green:02x}{blue:02x}\""));
            assert!(
                page.contains(&format!("{id}: [{}]", colours.join(", "))),
                "{id}"
            );
        }
        for (group, photos) in &PLACES {
            let photos = photos.each_ref().map(|photo| format!("\"{}\"", photo.id));
            assert!(
                page.contains(&format!("{group}: [{}]", photos.join(", "))),
                "{group}"
            );
        }
    }

    #[test]
    fn a_picture_of_ones_own_is_made_smaller_and_other_files_are_refused() {
        let folder = std::env::temp_dir().join(format!("ows-own-picture-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let place = folder.join("wide.png");
        let wide = DynamicImage::new_rgb8(3000, 300);
        let mut bytes = Cursor::new(vec![]);
        wide.write_to(&mut bytes, Format::Png).unwrap();
        std::fs::write(&place, bytes.into_inner()).unwrap();
        assert_eq!(Own::read(&place).unwrap().whole.size(), (1920, 192));

        let other = folder.join("words.png");
        std::fs::write(&other, "no picture").unwrap();
        assert!(Own::read(&other).is_none());
        std::fs::File::create(&other)
            .unwrap()
            .set_len(LARGEST + 1)
            .unwrap();
        assert!(Own::read(&other).is_none());
        assert!(Own::read(&folder.join("nowhere.png")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
