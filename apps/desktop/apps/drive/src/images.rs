//! An uploaded picture as it becomes a file of the Images app. It is looked at before the file is made, so that a
//! picture its editor refuses leaves no file behind that cannot be opened: the page's `modules/media/client/make.ts`
//! and `modules/media/contracts/pictures.ts`.

use crate::{content::path_of, convert::copy_as, file::File};
use gpui::SvgRenderer;
use ows_api::{Capability, media::ImageCreate, workspace::TaskGet};
use ows_client::Api;
use ows_ui::Answer;
use serde_json::{Value, json};
use std::{io::Cursor, thread, time::Duration};

/// The formats Images takes, in the names files have: `converts` of `modules/media/client/manifest.tsx`.
pub const TAKEN: [&str; 11] = [
    "png", "jpg", "jpeg", "webp", "bmp", "avif", "svg", "tif", "tiff", "heic", "heif",
];
/// What a canvas holds in every browser the editor may be opened in.
const LONGEST: u32 = 16_384;
const MOST: u64 = 16_384 * 8192;
/// Much more than such a picture takes.
const BYTES: u64 = 600 * 1024 * 1024;
const POLL: Duration = Duration::from_millis(500);

/// What came of it: the id of the new file, or the text that says why there is none.
pub type Made = Result<String, &'static str>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Png,
    Jpeg,
    Webp,
    Bmp,
    Tiff,
    Avif,
    Heic,
    Gif,
    Svg,
}

/// What the bytes are, by how they begin. The name of a file may say anything.
fn format_of(bytes: &[u8]) -> Option<Format> {
    if bytes.get(4..8) == Some(b"ftyp") {
        let end = bytes
            .first_chunk()
            .map_or(0, |all| u32::from_be_bytes(*all));
        let end = bytes.len().min(end as usize).min(256);
        // A picture may name a general brand first and what it is coded with after it.
        let others = bytes.get(16..end).unwrap_or_default().as_chunks::<4>().0;
        let mut brands = bytes[8..].first_chunk().into_iter().chain(others);
        if brands
            .clone()
            .any(|brand| brand == b"avif" || brand == b"avis")
        {
            return Some(Format::Avif);
        }
        let heic = |brand: &[u8; 4]| {
            (brand.starts_with(b"hei") || brand.starts_with(b"hev")) && b"cxms".contains(&brand[3])
        };
        return brands.any(heic).then_some(Format::Heic);
    }
    Some(match bytes {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] => Format::Png,
        [0xff, 0xd8, 0xff, ..] => Format::Jpeg,
        [b'B', b'M', ..] => Format::Bmp,
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => Format::Tiff,
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Format::Gif,
        _ if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") => Format::Webp,
        _ => {
            let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
            let start = start.trim_start_matches('\u{feff}').trim_start();
            let start = start.to_ascii_lowercase();
            let opens = ["<?xml", "<!--", "<!doctype svg"];
            let inside = opens.iter().any(|open| start.starts_with(open)) && start.contains("<svg");
            return (inside || start.starts_with("<svg")).then_some(Format::Svg);
        }
    })
}

/// Whether it moves. The editor shows one picture, and the rest would be lost.
fn moves(format: Format, bytes: &[u8]) -> bool {
    match format {
        Format::Png => {
            let mut rest = bytes.get(8..).unwrap_or_default();
            while let Some((length, after)) = rest.split_first_chunk() {
                match after.get(..4) {
                    Some(b"acTL") => return true,
                    Some(b"IDAT") | None => return false,
                    _ => {}
                }
                // The name before what is in the piece, and its sum after it.
                let whole = u32::from_be_bytes(*length) as usize + 8;
                rest = after.get(whole..).unwrap_or_default();
            }
            false
        }
        Format::Webp => {
            bytes.get(12..16) == Some(b"VP8X") && bytes.get(20).is_some_and(|flags| flags & 2 != 0)
        }
        Format::Avif => bytes.get(8..12) == Some(b"avis"),
        _ => false,
    }
}

/// Why the editor would not take it.
fn check(format: Format, bytes: &[u8], vectors: &SvgRenderer) -> Result<(), &'static str> {
    if format == Format::Gif {
        return Err("drive.images.type");
    }
    if moves(format, bytes) {
        return Err("drive.images.animated");
    }
    let unread = "drive.images.decode";
    match format {
        Format::Svg => vectors.parse_svg(bytes).map(drop).map_err(|_| unread),
        // Not every computer reads one. The editor says it itself where it cannot.
        Format::Avif => Ok(()),
        _ => {
            let reader = || image::ImageReader::new(Cursor::new(bytes)).with_guessed_format();
            let size = reader().ok().and_then(|it| it.into_dimensions().ok());
            let (wide, high) = size.ok_or(unread)?;
            if wide.max(high) > LONGEST || u64::from(wide) * u64::from(high) > MOST {
                return Err("drive.images.large");
            }
            let mut reader = reader().map_err(|_| unread)?;
            // The size is known to be one that is taken.
            reader.no_limits();
            reader.decode().map(drop).map_err(|_| unread)
        }
    }
}

/// Makes the file. It takes its time.
pub fn make(api: &Api, file: &File, name: &str, vectors: &SvgRenderer) -> Answer<Made> {
    let (_, bytes) = api.small_file(&path_of(file, None), BYTES)?;
    let Some(format) = format_of(&bytes) else {
        return Ok(Err("drive.images.type"));
    };
    // Only the server reads these two, or knows that it cannot.
    if matches!(format, Format::Tiff | Format::Heic) {
        return on_the_server(api, file, name);
    }
    if let Err(why) = check(format, &bytes, vectors) {
        return Ok(Err(why));
    }
    let mut wish = json!({ "kind": "image" });
    // What is drawn from a vector is a part of a size nobody knows yet.
    if format != Format::Svg {
        wish["asPart"] = true.into();
    }
    copy_as(api, file, &wish, name).map(Ok)
}

fn on_the_server(api: &Api, file: &File, name: &str) -> Answer<Made> {
    let input = json!({ "file": file.id, "name": name });
    let mut task = match api.call_value(ImageCreate::ID, &input) {
        Err(error) if error.code() == "not_configured" => return Ok(Err("drive.images.renderer")),
        task => task?,
    };
    while !["done", "failed", "cancelled"].contains(&task["state"].as_str().unwrap_or("failed")) {
        thread::sleep(POLL);
        task = api.call_value(TaskGet::ID, &json!({ "id": task["id"] }))?;
    }
    if let (Some("done"), Some(id)) = (task["state"].as_str(), task["output"]["id"].as_str()) {
        return Ok(Ok(id.to_owned()));
    }
    Ok(Err(refusal(&task["error"])))
}

/// The reason of a task that failed. The server names the same ones as the page.
fn refusal(error: &Value) -> &'static str {
    match error["detail"]["picture"].as_str() {
        Some("type") => "drive.images.type",
        Some("heic") => "drive.images.heic",
        Some("animated") => "drive.images.animated",
        Some("pages") => "drive.images.pages",
        Some("large" | "bytes") => "drive.images.large",
        Some("time" | "memory") => "drive.images.time",
        _ if error["code"] == "not_configured" => "drive.images.renderer",
        _ => "drive.images.decode",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn file(format: image::ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(vec![]);
        let picture = image::RgbImage::new(8, 4);
        picture.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_picture_is_known_by_its_bytes() {
        let png = file(image::ImageFormat::Png);
        assert_eq!(format_of(&png), Some(Format::Png));
        let boxed = |brands: &[u8]| {
            let length = (brands.len() + 8) as u32;
            [&length.to_be_bytes()[..], b"ftyp", brands].concat()
        };
        assert_eq!(
            format_of(&boxed(b"mif1\0\0\0\0mif1heic")),
            Some(Format::Heic)
        );
        assert_eq!(
            format_of(&boxed(b"avif\0\0\0\0avifmif1")),
            Some(Format::Avif)
        );
        assert_eq!(format_of(&boxed(b"isom\0\0\0\0mp42")), None);
        assert_eq!(
            format_of(b"<?xml version=\"1.0\"?><svg/>"),
            Some(Format::Svg)
        );
        assert_eq!(format_of(b"words"), None);
        assert_eq!(format_of(b""), None);
    }

    #[test]
    fn what_the_editor_refuses_is_said_before_there_is_a_file() {
        let vectors = SvgRenderer::new(Arc::new(()));
        let check = |bytes: &[u8]| check(format_of(bytes).unwrap(), bytes, &vectors);
        let png = file(image::ImageFormat::Png);
        assert_eq!(check(&png), Ok(()));
        assert_eq!(check(&png[..40]), Err("drive.images.decode"));
        assert_eq!(check(b"GIF89a....."), Err("drive.images.type"));
        // The piece that says a PNG moves stands before its pictures.
        let mut moving = png.clone();
        moving.splice(33..33, *b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0....");
        assert_eq!(check(&moving), Err("drive.images.animated"));
        let mut large = png.clone();
        large[16..20].copy_from_slice(&20_000_u32.to_be_bytes());
        // Its sum no longer fits, which is found first by some readers.
        assert!(check(&large).is_err());
        assert_eq!(
            check(b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>"),
            Ok(())
        );
        assert_eq!(check(b"<svg"), Err("drive.images.decode"));
    }

    #[test]
    fn a_task_that_failed_says_why() {
        let said = |error: Value| refusal(&error);
        assert_eq!(
            said(json!({ "detail": { "picture": "pages" } })),
            "drive.images.pages"
        );
        assert_eq!(
            said(json!({ "code": "not_configured" })),
            "drive.images.renderer"
        );
        assert_eq!(said(Value::Null), "drive.images.decode");
    }
}
