//! What this computer shows and hears, for an app that takes pictures of the screen, records it or records the person
//! who sits before it, and plays such a recording. The devices are behind [`Capture`]: `ows-capture` has the real ones
//! and `app` hands them over. A tour hands over ones that are made up, so that it never sees or hears anybody.

pub mod film;
pub mod live;
pub mod region;
pub mod roll;
pub mod sources;

use futures_channel::oneshot;
use gpui::{App, Global, RenderImage, Window};
use image::{Frame, RgbaImage};
use std::{
    any::Any,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// What is answered later. An answer that never comes is a trouble too.
pub type Later<T> = oneshot::Receiver<Result<T, Trouble>>;
/// Told each time something comes, on a thread of the devices.
pub type Tell<T> = Box<dyn Fn(T) + Send + Sync>;
/// Ends what it stands for when it is dropped.
pub type Held = Box<dyn Any + Send + Sync>;

/// Why this computer did not do something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The system does not let the client use this.
    Denied(Permission),
    /// There is no such device.
    Missing,
    /// Another application has it.
    Busy,
    /// The person chose nothing.
    Dismissed,
    /// This computer, or this build of the client, cannot do it.
    Unsupported,
    /// Anything else, for the log.
    Other(String),
}

/// One picture: four bytes for each point, blue, green, red and opacity, row after row without a gap.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub points: Arc<Vec<u8>>,
}
impl fmt::Debug for Picture {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        write!(to, "Picture({} × {})", self.width, self.height)
    }
}

impl Picture {
    pub fn new(width: u32, height: u32, points: Vec<u8>) -> Self {
        assert_eq!(points.len(), width as usize * height as usize * 4);
        Self {
            width,
            height,
            points: Arc::new(points),
        }
    }

    /// Reads a file of a picture. A photograph is turned as its camera was held.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        use image::{DynamicImage, ImageDecoder, ImageReader};
        let reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format();
        let mut decoder = reader.ok()?.into_decoder().ok()?;
        let held = decoder.orientation().ok()?;
        let mut picture = DynamicImage::from_decoder(decoder).ok()?;
        picture.apply_orientation(held);
        let picture = picture.into_rgba8();
        let (width, height) = picture.dimensions();
        Some(Self::new(width, height, swapped(picture.into_raw())))
    }

    /// The same as a PNG file.
    pub fn png(&self) -> Option<Vec<u8>> {
        self.file(image::ImageFormat::Png)
    }
    /// The same as a BMP file, which is large and made at once.
    pub fn bmp(&self) -> Option<Vec<u8>> {
        self.file(image::ImageFormat::Bmp)
    }
    fn file(&self, format: image::ImageFormat) -> Option<Vec<u8>> {
        let points = swapped(self.points.to_vec());
        let picture = RgbaImage::from_raw(self.width, self.height, points)?;
        let mut file = std::io::Cursor::new(vec![]);
        picture.write_to(&mut file, format).ok()?;
        Some(file.into_inner())
    }

    /// The same no wider than this. It is never made larger.
    pub fn small(&self, width: u32) -> Self {
        if width >= self.width {
            return self.clone();
        }
        let high = (self.height as f32 * width as f32 / self.width as f32).round() as u32;
        let from = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(
            self.width,
            self.height,
            &self.points[..],
        );
        let from = from.expect("a picture has all its points");
        let small = image::imageops::thumbnail(&from, width, high.max(1));
        Self::new(small.width(), small.height(), small.into_raw())
    }

    /// A small one of it as a `data:` address, no wider than this: how the workspace keeps what a file looks like.
    pub fn address(&self, width: u32) -> Option<String> {
        use base64::Engine;
        use image::{DynamicImage, codecs::jpeg::JpegEncoder};
        let small = self.small(width);
        let points = swapped(small.points.to_vec());
        let picture = RgbaImage::from_raw(small.width, small.height, points)?;
        let mut file = vec![];
        let coder = JpegEncoder::new_with_quality(&mut file, 75);
        let picture = DynamicImage::from(picture).into_rgb8();
        picture.write_with_encoder(coder).ok()?;
        let words = base64::engine::general_purpose::STANDARD.encode(file);
        Some(format!("data:image/jpeg;base64,{words}"))
    }

    /// What GPUI draws. Both have their points in the same order.
    pub fn image(self) -> Arc<RenderImage> {
        let points = Arc::unwrap_or_clone(self.points);
        let page = RgbaImage::from_raw(self.width, self.height, points).unwrap_or_default();
        Arc::new(RenderImage::new(vec![Frame::new(page)]))
    }

    /// The part of it from `(x, y)` on, which lies within it.
    pub fn part(&self, (x, y): (u32, u32), (width, height): (u32, u32)) -> Self {
        let row = |row: u32| {
            let at = (row as usize * self.width as usize + x as usize) * 4;
            &self.points[at..at + width as usize * 4]
        };
        Self::new(
            width,
            height,
            (y..y + height).flat_map(row).copied().collect(),
        )
    }
}

/// Red and blue in each other's place: a file has red first, the screen blue.
fn swapped(mut points: Vec<u8>) -> Vec<u8> {
    let (dots, _) = points.as_chunks_mut::<4>();
    for dot in dots {
        dot.swap(0, 2);
    }
    points
}

/// One display as it was at a moment.
#[derive(Clone, Debug)]
pub struct Still {
    /// The id GPUI knows the display by.
    pub display: u64,
    pub picture: Picture,
    /// The windows on it, the one in front first.
    pub windows: Vec<Standing>,
}
/// Where a window stands on its display, in points of the picture. It may reach over the display's edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}
/// What there is to take a picture of.
#[derive(Clone, Debug)]
pub enum Stills {
    /// Every display. The person chooses a part of one here.
    Displays(Vec<Still>),
    /// What the person chose in the system's own window, where a system leaves it to nobody else.
    Chosen(Picture),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}
/// The devices there are, the system's choice first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub cameras: Vec<Device>,
    pub microphones: Vec<Device>,
}

/// A display or a window that can be recorded.
#[derive(Clone, Debug)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub window: bool,
    pub picture: Option<Picture>,
}

/// What a recording shows. A device that is not named is the system's choice, and a screen that is not named is what the
/// person chooses in the system's own window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Show {
    Camera(Option<String>),
    Screen(Option<String>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub show: Show,
    /// Whether the person is heard, and by which microphone.
    pub narrated: bool,
    pub microphone: Option<String>,
    /// Whether what the computer plays is heard.
    pub computer: bool,
    pub limit: Duration,
}

/// How a recording that runs is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rolling {
    /// Not begun yet, or begun and not over.
    On,
    /// The time that was given is over.
    Limit,
    /// What it shows is gone: a camera was unplugged, or the person ended the sharing in the system.
    Gone,
    Failed(String),
}

/// The devices of one recording, open. It shows what they see, and records it. All of them are closed when it is
/// dropped, and what was recorded and not finished is thrown away.
pub trait Stage: Send + Sync {
    /// Whether the person is heard. The system may have refused the microphone, which a recording of the screen goes on
    /// without.
    fn narrated(&self) -> bool;
    /// Shows its pictures, at most this wide, until what is answered is dropped.
    fn watch(&self, width: u32, sink: Tell<Picture>) -> Held;
    fn begin(&self) -> Result<(), Trouble>;
    fn pause(&self, paused: bool);
    /// How much is recorded.
    fn far(&self) -> Duration;
    fn state(&self) -> Rolling;
    /// Ends the recording and answers its file.
    fn finish(&self) -> Later<Made>;
}

/// A recording: an MP4 file with H.264 and AAC, or with VP9 and Opus where the system has no encoder. Its file goes when
/// nobody holds it any more.
#[derive(Clone)]
pub struct Made {
    pub file: Arc<Scrap>,
    pub length: Duration,
    pub size: (u32, u32),
    /// What it shows near its beginning, for wherever it does not play yet.
    pub poster: Picture,
}
/// A file that is only needed for a while, alone in a folder nobody else can look into.
#[derive(Debug)]
pub struct Scrap {
    path: PathBuf,
    _folder: tempfile::TempDir,
}
impl Scrap {
    /// A place for a file of this ending. There is no file yet.
    pub fn new(ending: &str) -> std::io::Result<Self> {
        let mut folder = tempfile::Builder::new();
        folder.prefix("open-workspace-");
        #[cfg(unix)]
        folder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let folder = folder.tempdir()?;
        Ok(Self {
            path: folder.path().join(format!("recording.{ending}")),
            _folder: folder,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A recording that is played. It is silent and stands still once it is dropped.
pub trait Film: Send + Sync {
    fn length(&self) -> Duration;
    fn size(&self) -> (u32, u32);
    fn at(&self) -> Duration;
    fn plays(&self) -> bool;
    /// From its beginning, if it is at its end.
    fn play(&self);
    fn pause(&self);
    fn seek(&self, to: Duration);
}

/// A window of the client's that stands over everything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// It covers a display, with whatever the system shows at its edges.
    Display,
    /// The small one one records by. No recording shows it, where the system can leave a window out.
    Recording,
}

/// The settings of the system that let the client use something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Camera,
    Microphone,
    Screen,
}

/// What this computer has for pictures and recordings.
pub trait Capture: Send + Sync {
    /// The displays as they are now, with the client's own windows left out if that is wished.
    fn stills(&self, without_us: bool) -> Later<Stills>;
    /// Whether it can leave them out. Elsewhere the window has to go before.
    fn leaves_us_out(&self) -> bool;
    fn devices(&self) -> Later<Devices>;
    /// The displays and windows that can be recorded, or none where the system shows them itself.
    fn sources(&self) -> Later<Vec<Source>>;
    /// Whether the sound of the computer can be recorded.
    fn hears_computer(&self) -> bool;
    /// Opens the devices for a recording. Asks the person where the system wants that.
    fn open(&self, wish: Wish) -> Later<Arc<dyn Stage>>;
    /// Opens a recording. It stands still at its beginning, and `sink` is told its pictures.
    fn film(&self, path: PathBuf, sink: Tell<Picture>) -> Later<Arc<dyn Film>>;
    /// What a film shows near its beginning, or none where it cannot be read. It takes its time.
    fn poster(&self, _: &Path) -> Option<Picture> {
        None
    }
    /// A picture in a format that only the system reads, such as HEIC and AVIF. It takes its time.
    fn decode(&self, _: &[u8]) -> Option<Picture> {
        None
    }
    /// Puts a window where it belongs, once it is there.
    fn place(&self, _: Over, _: &Window) {}
    /// The address of the system's settings for this, where they have one.
    fn settings(&self, _: Permission) -> Option<&'static str> {
        None
    }
}

struct Used(Arc<dyn Capture>);
impl Global for Used {}
/// The client takes pictures and recordings with this from now on.
pub fn use_capture(capture: Arc<dyn Capture>, cx: &mut App) {
    cx.set_global(Used(capture));
}
/// What takes them, or nothing in a client without.
pub fn capture(cx: &App) -> Option<Arc<dyn Capture>> {
    cx.try_global::<Used>().map(|used| used.0.clone())
}

struct Asked(fn(&mut App) -> bool);
impl Global for Asked {}
/// Says how to find out whether the person is in a call, which only the app for calls knows.
pub fn use_calls(goes_on: fn(&mut App) -> bool, cx: &mut App) {
    cx.set_global(Asked(goes_on));
}
/// Whether the person is in a call. A call has its own recording, which tells everybody.
pub fn in_call(cx: &mut App) -> bool {
    let asked = cx.try_global::<Asked>().map(|asked| asked.0);
    asked.is_some_and(|asked| asked(cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_goes_into_an_address() {
        use base64::Engine;
        let blue = Picture::new(40, 20, [255, 0, 0, 255].repeat(800));
        let read = |address: String| {
            let words = address.strip_prefix("data:image/jpeg;base64,").unwrap();
            let file = base64::engine::general_purpose::STANDARD.decode(words);
            Picture::read(&file.unwrap()).unwrap()
        };
        let small = read(blue.address(10).unwrap());
        assert_eq!((small.width, small.height), (10, 5));
        assert!(small.points[0] > 200 && small.points[2] < 40);
        let large = Picture::new(40, 20, [1, 2, 3, 255].repeat(800));
        assert_eq!(
            large.small(10),
            Picture::new(10, 5, [1, 2, 3, 255].repeat(50))
        );
        // It is never made larger than it is.
        assert_eq!(read(blue.address(400).unwrap()).width, 40);
    }

    #[test]
    fn a_picture_goes_into_a_file_and_comes_back() {
        // Blue, green, red and white.
        let points = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255; 4],
        ];
        let picture = Picture::new(2, 2, points.concat());
        let file = picture.png().unwrap();
        assert_eq!(
            image::load_from_memory(&file).unwrap().to_rgba8()[(0, 0)].0,
            [0, 0, 255, 255]
        );
        assert_eq!(Picture::read(&file).unwrap(), picture);
        assert_eq!(
            *picture.part((1, 0), (1, 2)).points,
            [points[1], points[3]].concat()
        );
        assert_eq!(Picture::read(b"no picture"), None);
    }

    #[test]
    fn a_scrap_goes_with_whoever_held_it() {
        let scrap = Scrap::new("mp4").unwrap();
        std::fs::write(scrap.path(), b"film").unwrap();
        let folder = scrap.path().parent().unwrap().to_owned();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        drop(scrap);
        assert!(!folder.exists());
    }
}
