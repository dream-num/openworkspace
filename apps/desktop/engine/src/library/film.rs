//! Making and reading a film without the system. Linux has no encoder and no decoder for H.264 and AAC that every
//! computer has and this client may bring (`without_ffmpeg`, `without_openh264`). VP9 and Opus are free, WebRTC's
//! library holds both for its calls, and every browser that opens the workspace's page plays them out of an MP4 file.
//!
//! The library has no way to them but its own C functions, libvpx's and libopus's, which are named here. Both change
//! only with the library, whose version is pinned, and libvpx refuses whoever was made for another one of it.

use libwebrtc::native::yuv_helper::{argb_to_i420, i420_to_argb};
use std::{
    ffi::{c_int, c_long, c_uint, c_ulong, c_void},
    mem::zeroed,
    ptr::{null, null_mut},
};

/// How many steps a second the times of pictures have.
pub const TICKS: u32 = 90_000;
/// The rate of the sound, and how much of it a piece holds: twenty milliseconds.
pub const RATE: u32 = 48_000;
pub const PIECE: usize = 960;

const ENCODER: c_int = 39;
const DECODER: c_int = 12;
const I420: c_int = 0x102;
const KEY: u32 = 1;
/// The fastest way to make a picture, for one that has to be there before the next.
const NOW: c_ulong = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Kept {
    from: *const c_void,
    long: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Share {
    of: c_int,
    all: c_int,
}
/// `vpx_codec_ctx_t`
#[repr(C)]
struct Coder {
    name: *const c_void,
    kind: *const c_void,
    problem: c_int,
    detail: *const c_void,
    flags: c_long,
    config: *const c_void,
    own: *mut c_void,
}
/// The beginning of `vpx_codec_enc_cfg_t`. What follows is for films in layers and keeps what the library writes there.
#[repr(C)]
struct Settings {
    usage: c_uint,
    threads: c_uint,
    profile: c_uint,
    width: c_uint,
    height: c_uint,
    depth: c_int,
    input_depth: c_uint,
    step: Share,
    resilient: u32,
    pass: c_int,
    lag: c_uint,
    drops: c_uint,
    resizes: c_uint,
    scaled: [c_uint; 2],
    resize_at: [c_uint; 2],
    even: c_int,
    first_pass: [Kept; 2],
    kilobits: c_uint,
    finest: c_uint,
    coarsest: c_uint,
    under: c_uint,
    over: c_uint,
    buffer: c_uint,
    buffer_first: c_uint,
    buffer_best: c_uint,
    two_passes: [c_uint; 4],
    keys: c_int,
    keys_least: c_uint,
    keys_most: c_uint,
    rest: [u64; 128],
}
/// `vpx_image_t`
#[repr(C)]
struct Image {
    format: c_int,
    space: c_int,
    range: c_int,
    stored: [c_uint; 2],
    depth: c_uint,
    shown: [c_uint; 2],
    drawn: [c_uint; 2],
    shifts: [c_uint; 2],
    planes: [*const u8; 4],
    strides: [c_int; 4],
    bits: c_int,
    own: *mut c_void,
    data: *const u8,
    owned: [c_int; 2],
    buffer: *mut c_void,
}
/// The beginning of `vpx_codec_cx_pkt_t`, for a picture.
#[repr(C)]
struct Packet {
    kind: c_int,
    from: *const u8,
    long: usize,
    at: i64,
    lasts: c_ulong,
    flags: u32,
}

unsafe extern "C" {
    fn vpx_codec_vp9_cx() -> *const c_void;
    fn vpx_codec_vp9_dx() -> *const c_void;
    fn vpx_codec_enc_config_default(kind: *const c_void, to: *mut Settings, usage: c_uint)
    -> c_int;
    fn vpx_codec_enc_init_ver(
        coder: *mut Coder,
        kind: *const c_void,
        settings: *const Settings,
        flags: c_long,
        version: c_int,
    ) -> c_int;
    fn vpx_codec_dec_init_ver(
        coder: *mut Coder,
        kind: *const c_void,
        settings: *const c_void,
        flags: c_long,
        version: c_int,
    ) -> c_int;
    fn vpx_codec_control_(coder: *mut Coder, what: c_int, ...) -> c_int;
    fn vpx_codec_encode(
        coder: *mut Coder,
        image: *const Image,
        at: i64,
        lasts: c_ulong,
        flags: c_long,
        until: c_ulong,
    ) -> c_int;
    fn vpx_codec_get_cx_data(coder: *mut Coder, next: *mut *const c_void) -> *const Packet;
    fn vpx_codec_decode(
        coder: *mut Coder,
        from: *const u8,
        long: c_uint,
        own: *mut c_void,
        until: c_long,
    ) -> c_int;
    fn vpx_codec_get_frame(coder: *mut Coder, next: *mut *const c_void) -> *const Image;
    fn vpx_codec_destroy(coder: *mut Coder) -> c_int;

    fn opus_encoder_create(
        rate: i32,
        channels: c_int,
        kind: c_int,
        problem: *mut c_int,
    ) -> *mut c_void;
    fn opus_encoder_ctl(coder: *mut c_void, what: c_int, ...) -> c_int;
    fn opus_encode(
        coder: *mut c_void,
        from: *const i16,
        count: c_int,
        to: *mut u8,
        most: i32,
    ) -> i32;
    fn opus_encoder_destroy(coder: *mut c_void);
    fn opus_decoder_create(rate: i32, channels: c_int, problem: *mut c_int) -> *mut c_void;
    fn opus_decode(
        coder: *mut c_void,
        from: *const u8,
        long: i32,
        to: *mut i16,
        most: c_int,
        repairs: c_int,
    ) -> c_int;
    fn opus_decoder_destroy(coder: *mut c_void);
}

fn done(what: &str, answer: c_int) -> Result<(), String> {
    (answer == 0)
        .then_some(())
        .ok_or_else(|| format!("libvpx: {what}: {answer}"))
}

/// One picture of a film, as it stands in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    pub data: Vec<u8>,
    pub at: i64,
    /// Whether it needs none of those before it.
    pub whole: bool,
}

/// Makes pictures into VP9.
pub struct Pictures {
    coder: Box<Coder>,
    size: (u32, u32),
    planes: Vec<u8>,
}
// SAFETY: libvpx keeps nothing of the thread it was called on, and `&mut self` lets one call it at a time.
unsafe impl Send for Pictures {}

impl Pictures {
    /// For pictures of this size, whose sides are even, at about this many bits a second. A picture of a `screen` is
    /// mostly text, which is kept sharp.
    pub fn new((width, height): (u32, u32), bits: u32, screen: bool) -> Result<Self, String> {
        // SAFETY: both are plain numbers and pointers, for which nothing but zeros is a value.
        let (mut coder, mut settings) =
            unsafe { (Box::new(zeroed::<Coder>()), zeroed::<Settings>()) };
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get() as u32);
        // SAFETY: the library writes into `settings`, which is larger than what it has there, and keeps a pointer to
        // `coder` alone, which stays where it is until it is destroyed.
        unsafe {
            let kind = vpx_codec_vp9_cx();
            done(
                "settings",
                vpx_codec_enc_config_default(kind, &mut settings, 0),
            )?;
            settings.threads = threads.clamp(1, 4);
            (settings.width, settings.height) = (width, height);
            settings.step = Share {
                of: 1,
                all: TICKS as c_int,
            };
            // Each picture comes out as it goes in, and none is left out.
            (settings.lag, settings.drops, settings.resizes) = (0, 0, 0);
            settings.even = 1;
            settings.kilobits = bits / 1000;
            (settings.finest, settings.coarsest) = (2, if screen { 48 } else { 52 });
            (settings.under, settings.over) = (50, 50);
            (settings.buffer, settings.buffer_first, settings.buffer_best) = (1000, 500, 600);
            // The library places whole pictures itself, at least every ten seconds: a film is entered at one.
            (settings.keys, settings.keys_least, settings.keys_most) = (1, 0, 300);
            let made = vpx_codec_enc_init_ver(&mut *coder, kind, &settings, 0, ENCODER);
            done("encoder", made)?;
        }
        let mut made = Self {
            coder,
            size: (width, height),
            planes: vec![0; (width * height * 3 / 2) as usize],
        };
        // The numbers are those of `vp8cx.h`.
        for (what, how) in [
            (13, 7),                        // speed
            (33, (width >= 1280) as c_int), // columns that are made side by side, as a power of two
            (55, 1),                        // rows as well
            (36, 3),                        // more care where the picture is still
            (43, screen as c_int),          // a screen, not a camera
            (46, 1),                        // the colours of `argb_to_i420`
        ] {
            // SAFETY: each of these takes one number.
            let set = unsafe { vpx_codec_control_(&mut *made.coder, what, how) };
            done(&format!("control {what}"), set)?;
        }
        Ok(made)
    }

    /// The points of a picture, blue, green, red and one byte that says nothing, that is shown from `at` on.
    pub fn make(&mut self, points: &[u8], at: i64, whole: bool) -> Result<Vec<Packed>, String> {
        let (width, height) = self.size;
        assert_eq!(points.len(), (width * height * 4) as usize);
        let (light, colours) = self.planes.split_at_mut((width * height) as usize);
        let (blue, red) = colours.split_at_mut((width * height / 4) as usize);
        let half = width / 2;
        argb_to_i420(
            points,
            width * 4,
            light,
            width,
            blue,
            half,
            red,
            half,
            width as i32,
            height as i32,
        );
        let image = Image {
            format: I420,
            space: 1,
            range: 0,
            stored: [width, height],
            depth: 8,
            shown: [width, height],
            drawn: [0; 2],
            shifts: [1; 2],
            planes: [light.as_ptr(), blue.as_ptr(), red.as_ptr(), null()],
            strides: [width as c_int, half as c_int, half as c_int, 0],
            bits: 12,
            own: null_mut(),
            data: light.as_ptr(),
            owned: [0; 2],
            buffer: null_mut(),
        };
        let mut made = vec![];
        // SAFETY: the picture and its planes outlive the call, which copies them, and what the library answers stays
        // until the next call.
        unsafe {
            let flags = whole as c_long;
            let lasts = (TICKS / 30) as c_ulong;
            done(
                "picture",
                vpx_codec_encode(&mut *self.coder, &image, at, lasts, flags, NOW),
            )?;
            let mut next = null();
            while let Some(packet) = vpx_codec_get_cx_data(&mut *self.coder, &mut next).as_ref() {
                if packet.kind == 0 {
                    made.push(Packed {
                        data: std::slice::from_raw_parts(packet.from, packet.long).to_vec(),
                        at: packet.at,
                        whole: packet.flags & KEY != 0,
                    });
                }
            }
        }
        Ok(made)
    }
}
impl Drop for Pictures {
    fn drop(&mut self) {
        // SAFETY: it was made and is destroyed once.
        unsafe { vpx_codec_destroy(&mut *self.coder) };
    }
}

/// A picture that was read: its size and its points, as they went into `Pictures::make`.
pub struct Shown {
    pub width: u32,
    pub height: u32,
    pub points: Vec<u8>,
}

/// Reads pictures in VP9.
pub struct PictureReader(Box<Coder>);
// SAFETY: as for `Pictures`.
unsafe impl Send for PictureReader {}
impl PictureReader {
    pub fn new() -> Result<Self, String> {
        // SAFETY: as in `Pictures::new`.
        unsafe {
            let mut coder = Box::new(zeroed::<Coder>());
            let made = vpx_codec_dec_init_ver(&mut *coder, vpx_codec_vp9_dx(), null(), 0, DECODER);
            done("decoder", made)?;
            Ok(Self(coder))
        }
    }

    /// Reads the next one. Only a picture that is `wanted` is made into points: on the way to a place in a film the
    /// others are only needed for those after them.
    pub fn read(&mut self, data: &[u8], wanted: bool) -> Result<Option<Shown>, String> {
        // SAFETY: the library reads `data` during the call, and its picture stays until the next one.
        unsafe {
            let long = c_uint::try_from(data.len()).map_err(|error| error.to_string())?;
            let read = vpx_codec_decode(&mut *self.0, data.as_ptr(), long, null_mut(), 0);
            done("picture", read)?;
            let mut next = null();
            let Some(image) = vpx_codec_get_frame(&mut *self.0, &mut next).as_ref() else {
                return Ok(None);
            };
            if image.format != I420 {
                return Err(format!("a picture in the format {}", image.format));
            }
            let [width, height] = image.shown;
            if !wanted || width == 0 || height == 0 {
                return Ok(None);
            }
            let plane = |at: usize, rows: u32| {
                let stride = image.strides[at] as u32;
                let long = (stride * rows) as usize;
                (std::slice::from_raw_parts(image.planes[at], long), stride)
            };
            let half = height.div_ceil(2);
            let (light, blue, red) = (plane(0, height), plane(1, half), plane(2, half));
            let mut points = vec![0; (width * height * 4) as usize];
            i420_to_argb(
                light.0,
                light.1,
                blue.0,
                blue.1,
                red.0,
                red.1,
                &mut points,
                width * 4,
                width as i32,
                height as i32,
            );
            Ok(Some(Shown {
                width,
                height,
                points,
            }))
        }
    }
}
impl Drop for PictureReader {
    fn drop(&mut self) {
        // SAFETY: as for `Pictures`.
        unsafe { vpx_codec_destroy(&mut *self.0) };
    }
}

/// Makes sound into Opus, one channel of it, [`PIECE`] values at a time.
pub struct Sounds(*mut c_void);
// SAFETY: libopus keeps nothing of the thread it was called on.
unsafe impl Send for Sounds {}
impl Sounds {
    pub fn new(bits: u32) -> Result<Self, String> {
        let mut problem = 0;
        // SAFETY: 2049 is sound of any kind, 4002 the bits a second, and a coder that was not made is not used.
        unsafe {
            let coder = opus_encoder_create(RATE as i32, 1, 2049, &mut problem);
            if coder.is_null() || problem != 0 {
                return Err(format!("libopus: {problem}"));
            }
            opus_encoder_ctl(coder, 4002, bits as c_int);
            Ok(Self(coder))
        }
    }
    /// How many values come out before the first that went in.
    pub fn ahead(&self) -> u16 {
        let mut ahead: i32 = 0;
        // SAFETY: 4027 writes one number.
        unsafe { opus_encoder_ctl(self.0, 4027, &mut ahead as *mut i32) };
        ahead as u16
    }
    pub fn make(&mut self, values: &[i16]) -> Result<Vec<u8>, String> {
        assert_eq!(values.len(), PIECE);
        // The library's own advice for what a piece needs at most.
        let mut data = vec![0; 4000];
        // SAFETY: it reads as many values as there are, and writes no more than there is place for.
        let long = unsafe {
            let most = data.len() as i32;
            opus_encode(
                self.0,
                values.as_ptr(),
                PIECE as c_int,
                data.as_mut_ptr(),
                most,
            )
        };
        data.truncate(usize::try_from(long).map_err(|_| format!("libopus: {long}"))?);
        Ok(data)
    }
}
impl Drop for Sounds {
    fn drop(&mut self) {
        // SAFETY: it was made and is destroyed once.
        unsafe { opus_encoder_destroy(self.0) };
    }
}

/// Reads Opus as one channel.
pub struct SoundReader(*mut c_void);
// SAFETY: as for `Sounds`.
unsafe impl Send for SoundReader {}
impl SoundReader {
    pub fn new() -> Result<Self, String> {
        let mut problem = 0;
        // SAFETY: a coder that was not made is not used.
        let coder = unsafe { opus_decoder_create(RATE as i32, 1, &mut problem) };
        if coder.is_null() || problem != 0 {
            return Err(format!("libopus: {problem}"));
        }
        Ok(Self(coder))
    }
    pub fn read(&mut self, data: &[u8]) -> Result<Vec<i16>, String> {
        // A piece is at most 120 milliseconds.
        let mut values = vec![0; RATE as usize / 25 * 3];
        // SAFETY: it reads `data` and writes no more values than there is place for.
        let count = unsafe {
            let (long, most) = (data.len() as i32, values.len() as c_int);
            opus_decode(self.0, data.as_ptr(), long, values.as_mut_ptr(), most, 0)
        };
        values.truncate(usize::try_from(count).map_err(|_| format!("libopus: {count}"))?);
        Ok(values)
    }
}
impl Drop for SoundReader {
    fn drop(&mut self) {
        // SAFETY: as for `Sounds`.
        unsafe { opus_decoder_destroy(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// A wall in one colour with a white bar that moves on.
    fn picture(step: u32) -> Vec<u8> {
        let point = |at: u32| {
            let white = (at % 320).abs_diff(step * 4) < 8;
            if white { [255; 4] } else { [200, 80, 40, 255] }
        };
        (0..320 * 180).flat_map(point).collect()
    }

    #[test]
    fn pictures_come_back_as_they_were() {
        let mut maker = Pictures::new((320, 180), 1_000_000, false).unwrap();
        let mut reader = PictureReader::new().unwrap();
        for step in 0..45 {
            let at = i64::from(step * TICKS / 30);
            let made = maker.make(&picture(step), at, step == 30).unwrap();
            let [packed] = &made[..] else {
                panic!("{} pieces for one picture", made.len());
            };
            assert_eq!(packed.at, at);
            if step == 0 || step == 30 {
                assert!(packed.whole, "one can begin at {step}");
            }
            let shown = reader.read(&packed.data, true).unwrap().unwrap();
            assert_eq!((shown.width, shown.height), (320, 180));
            let away = |(one, two): (&u8, &u8)| u64::from(one.abs_diff(*two));
            let away: u64 = shown.points.iter().zip(&picture(step)).map(away).sum();
            assert!(away / (320 * 180 * 4) < 6, "{step}: {away}");
        }
        assert!(reader.read(b"no picture", true).is_err());
    }

    #[test]
    fn a_tone_comes_back_as_it_was() {
        let (mut maker, mut reader) = (Sounds::new(96_000).unwrap(), SoundReader::new().unwrap());
        let ahead = usize::from(maker.ahead());
        assert!((100..960).contains(&ahead), "{ahead}");
        let value = |at: usize| ((at as f32 * 440. / 48_000. * TAU).sin() * 12_000.) as i16;
        let said: Vec<i16> = (0..PIECE * 25).map(value).collect();
        let mut heard = vec![];
        for piece in said.chunks(PIECE) {
            heard.extend(reader.read(&maker.make(piece).unwrap()).unwrap());
        }
        assert_eq!(heard.len(), said.len());
        let away = heard[ahead + 4800..].iter().zip(&said[4800..]);
        let most = away.map(|(one, two)| one.abs_diff(*two)).max().unwrap();
        assert!(most < 1200, "{most}");
    }
}
