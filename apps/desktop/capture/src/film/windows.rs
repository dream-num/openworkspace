//! Films on Windows, by Media Foundation. It has the encoders for H.264 and AAC and writes and reads the file as well.
//! The editions of Windows without media (the ones with an N, and a server) have them only when somebody installed them.

use super::{About, Plan, RATE, SOUND, Values, seen};
use crate::picture::turned;
use ows_sound::rate::Flow;
use ows_ui::capture::{Picture, Trouble};
use std::{
    collections::VecDeque, os::windows::ffi::OsStrExt, path::Path, sync::OnceLock, time::Duration,
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::Com::{CoIncrementMTAUsage, StructuredStorage::PROPVARIANT},
    },
    core::{Error, GUID, Interface, PCWSTR, Result},
};

const PICTURES: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const HEARD: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
/// A film of ours has about so many pictures a second. Each says itself how long it is seen.
const USUAL: u32 = 30;

/// Begins with Media Foundation, once for the program. It ends with it.
fn begin() -> std::result::Result<(), Trouble> {
    static BEGUN: OnceLock<bool> = OnceLock::new();
    let begin = || {
        // SAFETY: both may be called on any thread. The first lets every thread use what another one made.
        unsafe { CoIncrementMTAUsage().is_ok() && MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok() }
    };
    BEGUN
        .get_or_init(begin)
        .then_some(())
        .ok_or(Trouble::Unsupported)
}
fn failed(error: Error) -> String {
    error.to_string()
}
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
/// Two numbers in one, as a size and a rate are written.
fn both(one: u32, two: u32) -> u64 {
    u64::from(one) << 32 | u64::from(two)
}
/// Its times count in steps of a hundred nanoseconds.
fn steps(at: Duration) -> i64 {
    (at.as_nanos() / 100) as i64
}
fn time(at: i64) -> Duration {
    Duration::from_nanos(at.max(0) as u64 * 100)
}

/// A description of pictures or of sound.
fn kind(
    major: GUID,
    minor: GUID,
    numbers: &[(GUID, u32)],
    pairs: &[(GUID, u64)],
) -> Result<IMFMediaType> {
    // SAFETY: each writes one value of a new description.
    unsafe {
        let kind = MFCreateMediaType()?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, &major)?;
        kind.SetGUID(&MF_MT_SUBTYPE, &minor)?;
        for (name, value) in numbers {
            kind.SetUINT32(name, *value)?;
        }
        for (name, value) in pairs {
            kind.SetUINT64(name, *value)?;
        }
        Ok(kind)
    }
}
/// Pictures with four bytes a point, blue first and the upper row first.
fn plain((width, height): (u32, u32)) -> Result<IMFMediaType> {
    let whole = [
        (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32),
        (MF_MT_DEFAULT_STRIDE, width * 4),
    ];
    kind(
        MFMediaType_Video,
        MFVideoFormat_RGB32,
        &whole,
        &[(MF_MT_FRAME_SIZE, both(width, height))],
    )
}

/// A piece of the film with these bytes.
fn sample(long: usize, fill: impl FnOnce(&mut [u8])) -> Result<IMFSample> {
    // SAFETY: the memory between the lock and its end has as many bytes as were asked for, and is nobody else's.
    unsafe {
        let buffer = MFCreateMemoryBuffer(long as u32)?;
        let mut to = std::ptr::null_mut();
        buffer.Lock(&mut to, None, None)?;
        fill(std::slice::from_raw_parts_mut(to, long));
        buffer.Unlock()?;
        buffer.SetCurrentLength(long as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        Ok(sample)
    }
}
/// The bytes of a piece.
fn bytes<T>(sample: &IMFSample, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
    // SAFETY: the memory between the lock and its end has as many bytes as the system says.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let (mut from, mut long) = (std::ptr::null_mut(), 0);
        buffer.Lock(&mut from, None, Some(&mut long))?;
        let answer = read(std::slice::from_raw_parts(from, long as usize));
        buffer.Unlock()?;
        Ok(answer)
    }
}

pub struct Writer {
    writer: IMFSinkWriter,
    pictures: u32,
    sound: Option<u32>,
    /// The last picture and when it came: how long it is seen is known when the next one comes.
    last: Option<(IMFSample, i64)>,
    /// How many values were heard.
    heard: i64,
}
// SAFETY: Media Foundation lets any thread use them, one at a time, which `&mut self` sees to.
unsafe impl Send for Writer {}

impl Writer {
    pub fn new(path: &Path, plan: Plan) -> std::result::Result<Self, Trouble> {
        begin()?;
        Self::open(path, plan).map_err(|error| match error.code() {
            // It has no encoder for it.
            MF_E_TOPO_CODEC_NOT_FOUND | MF_E_INVALIDMEDIATYPE => Trouble::Unsupported,
            _ => Trouble::Other(failed(error)),
        })
    }
    fn open(path: &Path, plan: Plan) -> Result<Self> {
        let path = wide(path);
        // SAFETY: the path ends with a zero and outlives the call. The others are plain calls.
        unsafe {
            let writer = MFCreateSinkWriterFromURL(PCWSTR(path.as_ptr()), None, None)?;
            let film = kind(
                MFMediaType_Video,
                MFVideoFormat_H264,
                &[
                    (MF_MT_AVG_BITRATE, plan.bits),
                    (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32),
                    (MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32),
                    // A film is entered at a whole picture.
                    (MF_MT_MAX_KEYFRAME_SPACING, USUAL * 4),
                ],
                &[
                    (MF_MT_FRAME_SIZE, both(plan.size.0, plan.size.1)),
                    (MF_MT_FRAME_RATE, both(USUAL, 1)),
                    (MF_MT_PIXEL_ASPECT_RATIO, both(1, 1)),
                ],
            )?;
            let pictures = writer.AddStream(&film)?;
            let given = plain(plan.size)?;
            given.SetUINT64(&MF_MT_FRAME_RATE, both(USUAL, 1))?;
            given.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, both(1, 1))?;
            writer.SetInputMediaType(pictures, &given, None)?;
            let sound = if plan.sound {
                let voice = [
                    (MF_MT_AUDIO_BITS_PER_SAMPLE, 16),
                    (MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE),
                    (MF_MT_AUDIO_NUM_CHANNELS, 1),
                ];
                let packed = kind(MFMediaType_Audio, MFAudioFormat_AAC, &voice, &[])?;
                packed.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, SOUND / 8)?;
                let sound = writer.AddStream(&packed)?;
                let given = kind(MFMediaType_Audio, MFAudioFormat_PCM, &voice, &[])?;
                given.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2)?;
                given.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 2)?;
                writer.SetInputMediaType(sound, &given, None)?;
                Some(sound)
            } else {
                None
            };
            writer.BeginWriting()?;
            Ok(Self {
                writer,
                pictures,
                sound,
                last: None,
                heard: 0,
            })
        }
    }

    /// Writes the last picture, which is seen until `end`.
    fn show(&mut self, end: i64) -> Result<()> {
        let Some((sample, at)) = self.last.take() else {
            return Ok(());
        };
        // SAFETY: plain calls.
        unsafe {
            sample.SetSampleTime(at)?;
            sample.SetSampleDuration((end - at).max(1))?;
            self.writer.WriteSample(self.pictures, &sample)
        }
    }
}

impl super::Write for Writer {
    fn picture(&mut self, picture: &Picture, at: Duration) -> std::result::Result<(), String> {
        let at = steps(at);
        self.show(at).map_err(failed)?;
        let next = sample(picture.points.len(), |to| {
            to.copy_from_slice(&picture.points)
        });
        self.last = Some((next.map_err(failed)?, at));
        Ok(())
    }

    fn sound(&mut self, values: &[i16]) -> std::result::Result<(), String> {
        let Some(sound) = self.sound.filter(|_| !values.is_empty()) else {
            return Ok(());
        };
        let step = |values: i64| values * 10_000_000 / i64::from(RATE);
        let (from, to) = (self.heard, self.heard + values.len() as i64);
        self.heard = to;
        let write = || {
            let sample = sample(values.len() * 2, |to| {
                for (to, value) in to.as_chunks_mut::<2>().0.iter_mut().zip(values) {
                    *to = value.to_le_bytes();
                }
            })?;
            // SAFETY: plain calls.
            unsafe {
                sample.SetSampleTime(step(from))?;
                sample.SetSampleDuration(step(to) - step(from))?;
                self.writer.WriteSample(sound, &sample)
            }
        };
        write().map_err(failed)
    }

    fn finish(mut self: Box<Self>, end: Duration) -> std::result::Result<(), String> {
        self.show(steps(end)).map_err(failed)?;
        // SAFETY: a plain call.
        unsafe { self.writer.Finalize() }.map_err(failed)
    }
}

pub struct Reader {
    reader: IMFSourceReader,
    about: About,
    /// As the pictures come, and by how many quarters they are turned to the right to stand upright.
    size: (u32, u32),
    turns: u32,
    /// Bytes from one row to the next. Below nothing where the lowest row comes first.
    stride: i32,
    /// What was read on the way to a place.
    next: VecDeque<(Duration, Picture)>,
    sound: Option<Voice>,
}
/// The sound as the file has it, made into left and right at a film's rate.
struct Voice {
    rate: u32,
    channels: usize,
    flows: [Flow; 2],
    /// What comes before this is not heard.
    from: Duration,
}
// SAFETY: as for `Writer`.
unsafe impl Send for Reader {}

impl Reader {
    pub fn new(path: &Path) -> std::result::Result<Self, Trouble> {
        begin()?;
        // What cannot be opened is left to the browser, whatever the reason.
        Self::open(path).map_err(|error| {
            eprintln!("no film: {error}");
            Trouble::Unsupported
        })
    }

    fn open(path: &Path) -> Result<Self> {
        let path = wide(path);
        // SAFETY: the path ends with a zero and outlives the call. The others are plain questions and settings.
        unsafe {
            let mut wish = None;
            MFCreateAttributes(&mut wish, 1)?;
            let wish: IMFAttributes = wish.ok_or_else(Error::empty)?;
            // It makes the colours a screen has, in the size that is asked for.
            wish.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &wish)?;
            let film = reader.GetNativeMediaType(PICTURES, 0)?;
            let size = film.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let turn =
                |kind: &IMFMediaType| kind.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0) / 90 % 4;
            let turned = turn(&film);
            let film = plain(seen(((size >> 32) as u32, size as u32)))?;
            reader.SetCurrentMediaType(PICTURES, None, &film)?;
            Self::as_they_were(&reader);
            // What it really gives: the system may have turned the pictures itself.
            let given = reader.GetCurrentMediaType(PICTURES)?;
            let turns = if turned == 0 { 0 } else { turn(&given) };
            let size = given.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let size = ((size >> 32) as u32, size as u32);
            let stride = given
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map(|stride| stride as i32);
            let length = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?;
            let sound = Self::voice(&reader).ok();
            Ok(Self {
                about: About {
                    length: time(u64::try_from(&length)? as i64),
                    size: if turns % 2 == 0 {
                        size
                    } else {
                        (size.1, size.0)
                    },
                    sound: sound.is_some(),
                },
                size,
                turns,
                stride: stride.unwrap_or(size.0 as i32 * 4),
                next: VecDeque::new(),
                sound,
                reader,
            })
        }
    }

    /// What makes the colours of a screen also makes as many pictures a second as it finds usual: some twice, some not
    /// at all, each at another time. A film is shown as it was taken.
    fn as_they_were(reader: &IMFSourceReader) {
        let Ok(reader) = reader.cast::<IMFSourceReaderEx>() else {
            return;
        };
        for at in 0.. {
            let (mut kind, mut step) = (GUID::zeroed(), None);
            // SAFETY: it writes these two values, and fails after the last step.
            let asked =
                unsafe { reader.GetTransformForStream(PICTURES, at, Some(&mut kind), &mut step) };
            let (Ok(()), Some(step)) = (asked, step) else {
                break;
            };
            if kind == MFT_CATEGORY_VIDEO_PROCESSOR {
                // SAFETY: a plain setting, before the first picture is asked for.
                let set = unsafe {
                    step.GetAttributes()
                        .and_then(|all| all.SetUINT32(&MF_XVP_DISABLE_FRC, 1))
                };
                if let Err(error) = set {
                    eprintln!("the times of a film may differ: {error}");
                }
            }
        }
    }

    unsafe fn voice(reader: &IMFSourceReader) -> Result<Voice> {
        // SAFETY: plain questions and settings.
        unsafe {
            let bits = [(MF_MT_AUDIO_BITS_PER_SAMPLE, 16)];
            let wish = kind(MFMediaType_Audio, MFAudioFormat_PCM, &bits, &[])?;
            reader.SetCurrentMediaType(HEARD, None, &wish)?;
            let given = reader.GetCurrentMediaType(HEARD)?;
            let rate = given.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
            Ok(Voice {
                rate,
                channels: given.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize,
                flows: [0; 2].map(|_| Flow::new(rate, RATE)),
                from: Duration::ZERO,
            })
        }
    }

    /// The next piece of a line, or nothing at its end.
    fn read(&self, line: u32) -> Result<Option<(Duration, IMFSample)>> {
        loop {
            let (mut flags, mut at, mut sample) = (0, 0, None);
            // SAFETY: it writes these three values.
            unsafe {
                self.reader.ReadSample(
                    line,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut at),
                    Some(&mut sample),
                )?;
            }
            if let Some(sample) = sample {
                return Ok(Some((time(at), sample)));
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }

    fn show(&self) -> Result<Option<(Duration, Picture)>> {
        let Some((at, sample)) = self.read(PICTURES)? else {
            return Ok(None);
        };
        let ((width, height), row) = (self.size, self.stride.unsigned_abs() as usize);
        let picture = bytes(&sample, |from| {
            let mut points = Vec::with_capacity((width * height * 4) as usize);
            let mut take = |row: &[u8]| points.extend_from_slice(&row[..width as usize * 4]);
            let rows = from.chunks(row.max(1)).take(height as usize);
            let rows = rows.filter(|row| row.len() >= width as usize * 4);
            if self.stride < 0 {
                rows.rev().for_each(&mut take);
            } else {
                rows.for_each(&mut take);
            }
            // It says nothing about opacity.
            let all = points.as_chunks_mut::<4>().0;
            all.iter_mut().for_each(|point| point[3] = 255);
            points
        })?;
        if picture.len() != (width * height * 4) as usize {
            return Err(MF_E_INVALIDMEDIATYPE.into());
        }
        let shown = Picture::new(width, height, picture);
        Ok(Some((
            at,
            (0..self.turns).fold(shown, |shown, _| turned(&shown)),
        )))
    }
}

impl super::Read for Reader {
    fn about(&self) -> About {
        self.about
    }

    fn picture(&mut self) -> std::result::Result<Option<(Duration, Picture)>, String> {
        match self.next.pop_front() {
            Some(next) => Ok(Some(next)),
            None => self.show().map_err(failed),
        }
    }

    fn sound(&mut self) -> std::result::Result<Option<(Duration, Values)>, String> {
        while self.sound.is_some() {
            let Some((at, sample)) = self.read(HEARD).map_err(failed)? else {
                return Ok(None);
            };
            let Some(voice) = &mut self.sound else { break };
            let early = voice.from.saturating_sub(at).as_secs_f64() * f64::from(voice.rate);
            let (skipped, channels) = (early as usize, voice.channels);
            let read = bytes(&sample, |from| {
                let mut side = |side: usize| {
                    let values = from.chunks_exact(channels * 2).skip(skipped).map(|all| {
                        let at = side.min(channels - 1) * 2;
                        f32::from(i16::from_le_bytes([all[at], all[at + 1]])) / 32_768.
                    });
                    voice.flows[side].take(values)
                };
                let (left, right) = (side(0), side(1));
                left.into_iter()
                    .zip(right)
                    .map(|(left, right)| [left, right])
                    .collect()
            });
            let values: Values = read.map_err(failed)?;
            if !values.is_empty() {
                return Ok(Some((at.max(voice.from), values)));
            }
        }
        Ok(None)
    }

    fn seek(&mut self, to: Duration) -> std::result::Result<(), String> {
        self.next.clear();
        // SAFETY: a plain call. Nothing else names the kind of its times.
        let went = unsafe {
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(steps(to)))
        };
        went.map_err(failed)?;
        if let Some(voice) = &mut self.sound {
            (voice.from, voice.flows) = (to, [0; 2].map(|_| Flow::new(voice.rate, RATE)));
        }
        // It goes to a whole picture before the place. The one that is seen there may be many later.
        while let Some(next) = self.show().map_err(failed)? {
            let over = next.0 > to;
            if !over {
                self.next.clear();
            }
            self.next.push_back(next);
            if over {
                break;
            }
        }
        Ok(())
    }
}
