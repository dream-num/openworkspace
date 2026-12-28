//! Films on a Mac, by AVFoundation. It has the encoders for H.264, which the computer's own chip does, and for AAC, and
//! writes and reads the file as well.

use super::{About, Plan, RATE, SOUND, Values, seen};
use crate::picture::turned;
use block2::RcBlock;
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_av_foundation::*;
use objc2_avf_audio::{
    AVEncoderBitRateKey, AVFormatIDKey, AVLinearPCMBitDepthKey, AVLinearPCMIsBigEndianKey,
    AVLinearPCMIsFloatKey, AVLinearPCMIsNonInterleaved, AVNumberOfChannelsKey, AVSampleRateKey,
};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger,
    kAudioFormatLinearPCM, kAudioFormatMPEG4AAC,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_media::{
    CMAudioFormatDescriptionCreate, CMAudioSampleBufferCreateReadyWithPacketDescriptions,
    CMBlockBuffer, CMFormatDescription, CMSampleBuffer, CMTime, CMTimeFlags, CMTimeRange,
    kCMBlockBufferAssureMemoryNowFlag, kCMTimePositiveInfinity,
};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSString, NSURL};
use ows_ui::capture::{Picture, Trouble};
use std::{
    path::Path,
    ptr::{NonNull, null, null_mut},
    time::{Duration, Instant},
};

/// Steps a second the times of pictures have: a multiple of every usual number of pictures a second.
const STEPS: i32 = 90_000;
/// How long the system may take before it wants the next piece.
const PATIENCE: Duration = Duration::from_secs(5);

type Settings = NSDictionary<NSString, AnyObject>;

/// Settings by their names, each of which is a constant of the system.
fn settings(all: &[(Option<&NSString>, &AnyObject)]) -> Result<Retained<Settings>, String> {
    let names: Option<Vec<_>> = all.iter().map(|(name, _)| *name).collect();
    let names = names.ok_or("a setting is missing")?;
    let values: Vec<_> = all.iter().map(|(_, value)| *value).collect();
    Ok(NSDictionary::from_slices(&names, &values))
}
/// The names of a picture's settings, which another part of the system has as strings of its own kind.
fn name(of: &CFString) -> Option<&NSString> {
    // SAFETY: the system has one kind of string under both names.
    Some(unsafe { &*(of as *const CFString).cast::<NSString>() })
}
fn problem(error: Option<Retained<NSError>>) -> String {
    let said = error.map(|error| {
        let within = error.underlyingErrors().firstObject();
        let within = within.map(|within| format!(", {}", within.code()));
        let (words, code) = (error.localizedDescription(), error.code());
        format!("{words} ({code}{})", within.unwrap_or_default())
    });
    said.unwrap_or_else(|| "it gave no reason".into())
}
fn time(at: Duration) -> CMTime {
    // SAFETY: it only computes.
    unsafe { CMTime::new((at.as_secs_f64() * f64::from(STEPS)).round() as i64, STEPS) }
}
fn address(path: &Path) -> Result<Retained<NSURL>, String> {
    let path = path.to_str().ok_or("a path that is no text")?;
    Ok(NSURL::fileURLWithPath(&NSString::from_str(path)))
}

pub struct Writer {
    writer: Retained<AVAssetWriter>,
    pictures: Retained<AVAssetWriterInput>,
    adaptor: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    sound: Option<(
        Retained<AVAssetWriterInput>,
        CFRetained<CMFormatDescription>,
    )>,
    /// How many values were heard.
    heard: i64,
    done: bool,
}
// SAFETY: the system lets any thread use them, one at a time, which `&mut self` sees to.
unsafe impl Send for Writer {}

impl Writer {
    pub fn new(path: &Path, plan: Plan) -> Result<Self, Trouble> {
        autoreleasepool(|_| Self::open(path, plan)).map_err(Trouble::Other)
    }

    fn open(path: &Path, plan: Plan) -> Result<Self, String> {
        // SAFETY: the settings are of the kinds the system documents for these names, or it raises an exception. The
        // statics are constants of the system.
        unsafe {
            let kind = AVFileTypeMPEG4.ok_or("no MP4")?;
            let writer = AVAssetWriter::assetWriterWithURL_fileType_error(&*address(path)?, kind);
            let writer = writer.map_err(|error| problem(Some(error)))?;
            // What the file has goes to its beginning, so that a page can play it while it loads.
            writer.setShouldOptimizeForNetworkUse(true);

            let number = |value: u32| NSNumber::new_u32(value);
            let colours = settings(&[
                (
                    AVVideoColorPrimariesKey,
                    AVVideoColorPrimaries_ITU_R_709_2.ok_or("no colour")?,
                ),
                (
                    AVVideoTransferFunctionKey,
                    AVVideoTransferFunction_ITU_R_709_2.ok_or("no colour")?,
                ),
                (
                    AVVideoYCbCrMatrixKey,
                    AVVideoYCbCrMatrix_ITU_R_709_2.ok_or("no colour")?,
                ),
            ])?;
            let packed = settings(&[
                (AVVideoAverageBitRateKey, &number(plan.bits)),
                (AVVideoExpectedSourceFrameRateKey, &number(30)),
                // A film is entered at a whole picture.
                (AVVideoMaxKeyFrameIntervalDurationKey, &number(4)),
                (AVVideoAllowFrameReorderingKey, &NSNumber::new_bool(false)),
                (
                    AVVideoProfileLevelKey,
                    AVVideoProfileLevelH264MainAutoLevel.ok_or("no H.264")?,
                ),
            ])?;
            let shown = settings(&[
                (AVVideoCodecKey, AVVideoCodecTypeH264.ok_or("no H.264")?),
                (AVVideoWidthKey, &number(plan.size.0)),
                (AVVideoHeightKey, &number(plan.size.1)),
                (AVVideoCompressionPropertiesKey, &packed),
                (AVVideoColorPropertiesKey, &colours),
            ])?;
            let input = |kind: Option<&'static AVMediaType>, settings: &Settings| {
                let kind = kind.ok_or("no such media")?;
                let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(
                    kind,
                    Some(settings),
                );
                input.setExpectsMediaDataInRealTime(true);
                if !writer.canAddInput(&input) {
                    return Err("the system takes no such film".to_owned());
                }
                writer.addInput(&input);
                Ok(input)
            };
            let pictures = input(AVMediaTypeVideo, &shown)?;
            let given = settings(&[
                (
                    name(kCVPixelBufferPixelFormatTypeKey),
                    &number(kCVPixelFormatType_32BGRA),
                ),
                (name(kCVPixelBufferWidthKey), &number(plan.size.0)),
                (name(kCVPixelBufferHeightKey), &number(plan.size.1)),
            ])?;
            let adaptor = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(&pictures, Some(&given));
            let sound = if plan.sound {
                let heard = settings(&[
                    (AVFormatIDKey, &number(kAudioFormatMPEG4AAC)),
                    (AVSampleRateKey, &number(RATE)),
                    (AVNumberOfChannelsKey, &number(1)),
                    (AVEncoderBitRateKey, &number(SOUND)),
                ])?;
                Some((input(AVMediaTypeAudio, &heard)?, one_channel()?))
            } else {
                None
            };
            if !writer.startWriting() {
                return Err(problem(writer.error()));
            }
            writer.startSessionAtSourceTime(time(Duration::ZERO));
            Ok(Self {
                writer,
                pictures,
                adaptor,
                sound,
                heard: 0,
                done: false,
            })
        }
    }

    /// Waits until the system takes the next piece. It writes both lines side by side, and may first want the other.
    fn ready(&self, input: &AVAssetWriterInput) -> Result<(), String> {
        let began = Instant::now();
        // SAFETY: plain questions.
        unsafe {
            while !input.isReadyForMoreMediaData() {
                if self.writer.status() != AVAssetWriterStatus::Writing {
                    return Err(problem(self.writer.error()));
                }
                if began.elapsed() > PATIENCE {
                    return Err("the system takes no more".into());
                }
                std::thread::sleep(Duration::from_millis(3));
            }
        }
        Ok(())
    }
}

/// Values of sixteen bits, one after the other.
fn one_channel() -> Result<CFRetained<CMFormatDescription>, String> {
    let mut about = AudioStreamBasicDescription {
        mSampleRate: RATE.into(),
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        mBytesPerPacket: 2,
        mFramesPerPacket: 1,
        mBytesPerFrame: 2,
        mChannelsPerFrame: 1,
        mBitsPerChannel: 16,
        mReserved: 0,
    };
    let mut made = null();
    // SAFETY: it reads the description and writes one pointer, which is then ours.
    unsafe {
        let said = CMAudioFormatDescriptionCreate(
            None,
            NonNull::from(&mut about),
            0,
            null(),
            0,
            null(),
            None,
            NonNull::from(&mut made),
        );
        let made = NonNull::new(made.cast_mut()).ok_or_else(|| format!("no sound: {said}"))?;
        Ok(CFRetained::from_raw(made))
    }
}

/// A picture of the system's with these points.
fn pixels(picture: &Picture) -> Result<CFRetained<CVPixelBuffer>, String> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let mut made = null_mut();
    // SAFETY: it writes one pointer, which is then ours. Between the lock and its end the memory holds `row` bytes for
    // each row, and nobody else has it yet.
    unsafe {
        let kind = kCVPixelFormatType_32BGRA;
        let said = CVPixelBufferCreate(None, width, height, kind, None, NonNull::from(&mut made));
        let made = NonNull::new(made).ok_or_else(|| format!("no picture: {said}"))?;
        let made = CFRetained::from_raw(made);
        CVPixelBufferLockBaseAddress(&made, CVPixelBufferLockFlags(0));
        let (to, row) = (
            CVPixelBufferGetBaseAddress(&made),
            CVPixelBufferGetBytesPerRow(&made),
        );
        for (at, from) in picture.points.chunks_exact(width * 4).enumerate() {
            to.cast::<u8>()
                .add(at * row)
                .copy_from_nonoverlapping(from.as_ptr(), from.len());
        }
        CVPixelBufferUnlockBaseAddress(&made, CVPixelBufferLockFlags(0));
        Ok(made)
    }
}
/// The points of one of the system's, and how large it is.
fn points(buffer: &CVPixelBuffer) -> Option<Picture> {
    let (width, height) = (
        CVPixelBufferGetWidth(buffer),
        CVPixelBufferGetHeight(buffer),
    );
    // SAFETY: between the lock and its end the memory holds `row` bytes for each row.
    unsafe {
        CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly);
        let (from, row) = (
            CVPixelBufferGetBaseAddress(buffer),
            CVPixelBufferGetBytesPerRow(buffer),
        );
        let mut points = Vec::with_capacity(width * height * 4);
        if !from.is_null() {
            for at in 0..height {
                let from = from.cast::<u8>().add(at * row);
                points.extend_from_slice(std::slice::from_raw_parts(from, width * 4));
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly);
        (!points.is_empty()).then(|| Picture::new(width as u32, height as u32, points))
    }
}

impl super::Write for Writer {
    fn picture(&mut self, picture: &Picture, at: Duration) -> Result<(), String> {
        autoreleasepool(|_| {
            self.ready(&self.pictures)?;
            let pixels = pixels(picture)?;
            // SAFETY: the picture has the format and the size that were named at the beginning.
            let taken = unsafe {
                self.adaptor
                    .appendPixelBuffer_withPresentationTime(&pixels, time(at))
            };
            // SAFETY: a plain question.
            taken
                .then_some(())
                .ok_or_else(|| problem(unsafe { self.writer.error() }))
        })
    }

    fn sound(&mut self, values: &[i16]) -> Result<(), String> {
        let Some((input, kind)) = self.sound.clone().filter(|_| !values.is_empty()) else {
            return Ok(());
        };
        autoreleasepool(|_| {
            self.ready(&input)?;
            let long = size_of_val(values);
            let (mut block, mut sample) = (null_mut(), null_mut());
            // SAFETY: the block has memory of its own for as many bytes as are copied into it, both answers are ours,
            // and `kind` describes these values.
            unsafe {
                CMBlockBuffer::create_with_memory_block(
                    None,
                    null_mut(),
                    long,
                    None,
                    null(),
                    0,
                    long,
                    kCMBlockBufferAssureMemoryNowFlag,
                    NonNull::from(&mut block),
                );
                let block = NonNull::new(block).ok_or("no memory for the sound")?;
                let block = CFRetained::from_raw(block);
                let from = NonNull::from(values).cast();
                CMBlockBuffer::replace_data_bytes(from, &block, 0, long);
                CMAudioSampleBufferCreateReadyWithPacketDescriptions(
                    None,
                    &block,
                    &kind,
                    values.len() as isize,
                    CMTime::new(self.heard, RATE as i32),
                    null(),
                    NonNull::from(&mut sample),
                );
                let sample = NonNull::new(sample).ok_or("no sound")?;
                if !input.appendSampleBuffer(&CFRetained::<CMSampleBuffer>::from_raw(sample)) {
                    return Err(problem(self.writer.error()));
                }
            }
            self.heard += values.len() as i64;
            Ok(())
        })
    }

    fn finish(mut self: Box<Self>, end: Duration) -> Result<(), String> {
        self.done = true;
        autoreleasepool(|_| {
            let (told, over) = std::sync::mpsc::channel();
            let handler = RcBlock::new(move || _ = told.send(()));
            // SAFETY: the block may be called on any thread, and the system keeps it as long as it needs it.
            unsafe {
                self.pictures.markAsFinished();
                if let Some((input, _)) = &self.sound {
                    input.markAsFinished();
                }
                self.writer.endSessionAtSourceTime(time(end));
                self.writer.finishWritingWithCompletionHandler(&handler);
                let _ = over.recv();
                if self.writer.status() == AVAssetWriterStatus::Completed {
                    Ok(())
                } else {
                    Err(problem(self.writer.error()))
                }
            }
        })
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        if !self.done {
            // SAFETY: it was started and not finished.
            unsafe { self.writer.cancelWriting() };
        }
    }
}

pub struct Reader {
    asset: Retained<AVURLAsset>,
    about: About,
    /// By how many quarters a picture is turned to the right to stand upright.
    turns: u32,
    reading: Reading,
}
struct Reading {
    reader: Retained<AVAssetReader>,
    /// None in a sound alone.
    pictures: Option<Retained<AVAssetReaderTrackOutput>>,
    sound: Option<Retained<AVAssetReaderTrackOutput>>,
}
// SAFETY: as for `Writer`.
unsafe impl Send for Reader {}

impl Reader {
    pub fn new(path: &Path) -> Result<Self, Trouble> {
        autoreleasepool(|_| Self::open(path))
    }

    #[expect(
        deprecated,
        reason = "it waits for the file, on a thread that has nothing else to do"
    )]
    fn open(path: &Path) -> Result<Self, Trouble> {
        let address = address(path).map_err(Trouble::Other)?;
        // SAFETY: plain questions about a file, on a thread of our own.
        unsafe {
            let asset = AVURLAsset::URLAssetWithURL_options(&address, None);
            let first = |kind: Option<&'static AVMediaType>| {
                kind.and_then(|kind| asset.tracksWithMediaType(kind).firstObject())
            };
            let (shown, heard) = (first(AVMediaTypeVideo), first(AVMediaTypeAudio));
            let track = shown.as_ref().or(heard.as_ref());
            let track = track.ok_or(Trouble::Unsupported)?;
            let size = track.naturalSize();
            let turn = track.preferredTransform();
            let turns = match (turn.a.round() as i32, turn.b.round() as i32) {
                (0, 1) => 1,
                (-1, 0) => 2,
                (0, -1) => 3,
                _ => 0,
            };
            let length = asset.duration();
            let seconds = length.seconds();
            let (width, height) = (size.width as u32, size.height as u32);
            let flat = shown.is_some() && (width == 0 || height == 0);
            if flat || !seconds.is_finite() || !track.isPlayable() {
                return Err(Trouble::Unsupported);
            }
            let about = About {
                length: Duration::from_secs_f64(seconds.max(0.)),
                size: if turns % 2 == 0 {
                    (width, height)
                } else {
                    (height, width)
                },
                sound: heard.is_some(),
            };
            let reading = Self::from(&asset, Duration::ZERO, (width, height));
            Ok(Self {
                reading: reading.map_err(Trouble::Other)?,
                asset,
                about,
                turns,
            })
        }
    }

    /// Begins to read there. The system's reader goes only on: another place needs another one.
    #[expect(deprecated, reason = "the lines are known by now")]
    fn from(asset: &AVURLAsset, at: Duration, size: (u32, u32)) -> Result<Reading, String> {
        // SAFETY: the settings are of the kinds the system documents for these names, or it raises an exception.
        unsafe {
            let reader = AVAssetReader::assetReaderWithAsset_error(asset);
            let reader = reader.map_err(|error| problem(Some(error)))?;
            reader.setTimeRange(CMTimeRange {
                start: time(at),
                duration: kCMTimePositiveInfinity,
            });
            let output = |kind: Option<&'static AVMediaType>, settings: &Settings| {
                let track = asset.tracksWithMediaType(kind?).firstObject()?;
                let output =
                    AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                        &track,
                        Some(settings),
                    );
                output.setAlwaysCopiesSampleData(false);
                reader.canAddOutput(&output).then(|| {
                    reader.addOutput(&output);
                    output
                })
            };
            let number = |value: u32| NSNumber::new_u32(value);
            let (width, height) = seen(size);
            let shown = settings(&[
                (
                    name(kCVPixelBufferPixelFormatTypeKey),
                    &number(kCVPixelFormatType_32BGRA),
                ),
                (name(kCVPixelBufferWidthKey), &number(width)),
                (name(kCVPixelBufferHeightKey), &number(height)),
            ])?;
            let no = NSNumber::new_bool(false);
            let heard = settings(&[
                (AVFormatIDKey, &number(kAudioFormatLinearPCM)),
                (AVSampleRateKey, &number(RATE)),
                (AVNumberOfChannelsKey, &number(2)),
                (AVLinearPCMBitDepthKey, &number(16)),
                (AVLinearPCMIsFloatKey, &no),
                (AVLinearPCMIsBigEndianKey, &no),
                (AVLinearPCMIsNonInterleaved, &no),
            ])?;
            let pictures = output(AVMediaTypeVideo, &shown);
            let sound = output(AVMediaTypeAudio, &heard);
            if pictures.is_none() && (size.0 > 0 || sound.is_none()) {
                return Err("it cannot be read".to_owned());
            }
            if !reader.startReading() {
                return Err(problem(reader.error()));
            }
            Ok(Reading {
                reader,
                pictures,
                sound,
            })
        }
    }

    /// The next piece of a line, or nothing at its end.
    fn next(
        &self,
        of: &AVAssetReaderTrackOutput,
    ) -> Result<Option<(Duration, Retained<CMSampleBuffer>)>, String> {
        // SAFETY: plain questions, of a reader that was started.
        unsafe {
            let Some(sample) = of.copyNextSampleBuffer() else {
                let failed = self.reading.reader.status() == AVAssetReaderStatus::Failed;
                return match failed {
                    true => Err(problem(self.reading.reader.error())),
                    false => Ok(None),
                };
            };
            let at = sample.presentation_time_stamp();
            let at = if at.flags.contains(CMTimeFlags::Valid) {
                at.seconds()
            } else {
                0.
            };
            Ok(Some((Duration::from_secs_f64(at.max(0.)), sample)))
        }
    }
}

impl super::Read for Reader {
    fn about(&self) -> About {
        self.about
    }

    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String> {
        let Some(pictures) = &self.reading.pictures else {
            return Ok(None);
        };
        autoreleasepool(|_| {
            // The system marks a place in the film with a piece that has nothing in it.
            while let Some((at, sample)) = self.next(pictures)? {
                // SAFETY: the sample is ours, and what it holds goes with it.
                let shown = unsafe { sample.image_buffer() }.and_then(|image| points(&image));
                if let Some(shown) = shown {
                    let upright = (0..self.turns).fold(shown, |shown, _| turned(&shown));
                    return Ok(Some((at, upright)));
                }
            }
            Ok(None)
        })
    }

    fn sound(&mut self) -> Result<Option<(Duration, Values)>, String> {
        let Some(sound) = &self.reading.sound else {
            return Ok(None);
        };
        autoreleasepool(|_| {
            while let Some((at, sample)) = self.next(sound)? {
                // SAFETY: the sample is ours, and `values` has place for as many bytes as are copied.
                unsafe {
                    let Some(data) = sample.data_buffer() else {
                        continue;
                    };
                    let mut values: Values = vec![[0; 2]; data.data_length() / 4];
                    let to = NonNull::from(&mut values[..]).cast();
                    let said = data.copy_data_bytes(0, values.len() * 4, to);
                    if said != 0 {
                        return Err(format!("the sound cannot be read: {said}"));
                    }
                    return Ok(Some((at, values)));
                }
            }
            Ok(None)
        })
    }

    fn seek(&mut self, to: Duration) -> Result<(), String> {
        autoreleasepool(|_| {
            let size = if self.turns.is_multiple_of(2) {
                self.about.size
            } else {
                (self.about.size.1, self.about.size.0)
            };
            let reading = Self::from(&self.asset, to, size)?;
            let before = std::mem::replace(&mut self.reading, reading);
            // SAFETY: nobody reads from it any more.
            unsafe { before.reader.cancelReading() };
            Ok(())
        })
    }
}
