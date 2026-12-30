//! What is heard while something is recorded: the person's microphone, and what the computer plays. Both come at a
//! film's rate and as one channel. And the speaker a film is heard by.
//!
//! What the computer plays is its speaker, listened to. Windows has always let a program do so, and a Mac since 14.6,
//! which asks the person first (`NSAudioCaptureUsageDescription` in the package). On Linux the sound server has it, whose
//! own small program `parec` gives it where it is installed.

use crate::film::{RATE, Values};
use cpal::{
    Device as Sounding, Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream,
    SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use ows_sound::{access, rate::Flow};
use ows_ui::{
    capture::{Device, Permission, Trouble},
    voice::Mute,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
};

/// No more than this waits to be written. What is older belongs to a recording that has not begun.
const KEPT: usize = RATE as usize / 2;

/// Something that is heard, until it is dropped.
pub struct Ear {
    heard: Arc<Mutex<VecDeque<i16>>>,
    _holds: mpsc::Sender<()>,
}
impl Ear {
    /// Hands a way to say what is heard to `open`, on a thread of its own, which keeps what it answers.
    pub fn new<H>(
        open: impl FnOnce(Say) -> Result<H, Trouble> + Send + 'static,
    ) -> Result<Self, Trouble> {
        let heard = Arc::<Mutex<VecDeque<i16>>>::default();
        let say = Say(heard.clone());
        let holds = held("capture-ear", move || open(say).map(|held| (held, ())))?.0;
        Ok(Self {
            heard,
            _holds: holds,
        })
    }
    /// What waits, at most this much.
    pub fn take(&self, most: usize) -> Vec<i16> {
        let mut heard = self.heard.lock().unwrap();
        let count = most.min(heard.len());
        heard.drain(..count).collect()
    }
    pub fn forget(&self) {
        self.heard.lock().unwrap().clear();
    }
}
pub struct Say(Arc<Mutex<VecDeque<i16>>>);
impl Say {
    pub fn say(&self, values: Vec<i16>) {
        let mut heard = self.0.lock().unwrap();
        heard.extend(values);
        let over = heard.len().saturating_sub(KEPT);
        heard.drain(..over);
    }
}

/// Opens a device on a thread of its own, and closes it there when what is answered is dropped: a system takes its time
/// for both.
fn held<H, T: Send + 'static>(
    name: &str,
    open: impl FnOnce() -> Result<(H, T), Trouble> + Send + 'static,
) -> Result<(mpsc::Sender<()>, T), Trouble> {
    let (answer, answered) = mpsc::channel();
    let (holds, ended) = mpsc::channel::<()>();
    let thread = std::thread::Builder::new().name(name.into());
    let spawned = thread.spawn(move || match open() {
        Ok((held, made)) => {
            let _ = answer.send(Ok(made));
            let _ = ended.recv();
            drop(held);
        }
        Err(trouble) => drop(answer.send(Err(trouble))),
    });
    spawned.map_err(|error| Trouble::Other(error.to_string()))?;
    let made = answered.recv();
    Ok((
        holds,
        made.map_err(|error| Trouble::Other(error.to_string()))??,
    ))
}

fn trouble(error: Error) -> Trouble {
    match error.kind() {
        ErrorKind::PermissionDenied => Trouble::Denied(Permission::Microphone),
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => Trouble::Missing,
        _ => {
            eprintln!("sound: {error}");
            Trouble::Other(error.to_string())
        }
    }
}

/// The microphones there are, the system's choice first.
pub fn microphones() -> Vec<Device> {
    let host = cpal::default_host();
    let named = |device: Sounding| {
        Some(Device {
            id: device.id().ok()?.to_string(),
            name: device.description().ok()?.name().to_owned(),
        })
    };
    let first = host.default_input_device().and_then(named);
    let others = host.input_devices().into_iter().flatten().filter_map(named);
    let others: Vec<_> = others.filter(|it| Some(it) != first.as_ref()).collect();
    first.into_iter().chain(others).collect()
}

/// Hears the person. The microphone is the system's choice where none is named, or where the named one is gone.
pub fn microphone(device: Option<String>) -> Result<Ear, Trouble> {
    Ear::new(move |say| {
        access::microphone().map_err(|mute| match mute {
            Mute::Denied => Trouble::Denied(Permission::Microphone),
            Mute::Missing => Trouble::Missing,
            Mute::Other(why) => Trouble::Other(why),
        })?;
        let host = cpal::default_host();
        let named = device.and_then(|id| host.device_by_id(&id.parse().ok()?));
        let device = named.or_else(|| host.default_input_device());
        let device = device.ok_or(Trouble::Missing)?;
        let config = device.default_input_config().map_err(trouble)?;
        listen(&device, &config, say)
    })
}

/// Whether what the computer plays can be heard.
pub fn hears_computer() -> bool {
    #[cfg(target_os = "macos")]
    return {
        use objc2_foundation::{NSBundle, NSProcessInfo, ns_string};
        // The system ends an application that wants to hear the computer and does not say what for.
        let reason = ns_string!("NSAudioCaptureUsageDescription");
        let says = NSBundle::mainBundle().objectForInfoDictionaryKey(reason);
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        says.is_some() && (version.majorVersion, version.minorVersion) >= (14, 6)
    };
    #[cfg(target_os = "linux")]
    return std::env::var_os("PATH").is_some_and(|all| {
        std::env::split_paths(&all).any(|folder| folder.join("parec").is_file())
    });
    #[cfg(windows)]
    true
}
#[cfg(not(target_os = "linux"))]
pub fn computer() -> Result<Ear, Trouble> {
    Ear::new(|say| {
        let device = cpal::default_host().default_output_device();
        let device = device.ok_or(Trouble::Missing)?;
        // A speaker that is asked for its sound gives what it plays.
        let config = device.default_output_config().map_err(trouble)?;
        listen(&device, &config, say)
    })
}
#[cfg(target_os = "linux")]
pub fn computer() -> Result<Ear, Trouble> {
    use std::{
        io::Read,
        process::{Child, Command, Stdio},
    };
    struct Heard(Child);
    impl Drop for Heard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    Ear::new(|say| {
        let mut said = Command::new("parec")
            .args([
                "--device=@DEFAULT_MONITOR@",
                "--format=s16le",
                "--channels=1",
            ])
            .args([format!("--rate={RATE}"), "--latency-msec=20".into()])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Trouble::Unsupported)?;
        let mut from = said.stdout.take().ok_or(Trouble::Unsupported)?;
        // It ends with the program.
        std::thread::spawn(move || {
            let mut piece = [0; 1920];
            while from.read_exact(&mut piece).is_ok() {
                let values = piece.as_chunks::<2>().0.iter();
                say.say(values.map(|value| i16::from_le_bytes(*value)).collect());
            }
        });
        Ok(Heard(said))
    })
}

/// Does `$open` with the type a device has its values in.
macro_rules! by_format {
    ($format:expr, $open:ident($($given:expr),*)) => {
        match $format {
            SampleFormat::F32 => $open::<f32>($($given),*),
            SampleFormat::I16 => $open::<i16>($($given),*),
            SampleFormat::I32 => $open::<i32>($($given),*),
            SampleFormat::U8 => $open::<u8>($($given),*),
            SampleFormat::U16 => $open::<u16>($($given),*),
            format => Err(Trouble::Other(format!("no sound in the format {format}"))),
        }
    };
}

fn listen(device: &Sounding, config: &SupportedStreamConfig, say: Say) -> Result<Stream, Trouble> {
    let stream = by_format!(config.sample_format(), hear(device, config, say))?;
    stream.play().map_err(trouble)?;
    Ok(stream)
}
fn hear<T: SizedSample>(
    device: &Sounding,
    config: &SupportedStreamConfig,
    say: Say,
) -> Result<Stream, Trouble>
where
    f32: FromSample<T>,
{
    let mut flow = Flow::new(config.sample_rate(), RATE);
    let channels = usize::from(config.channels().max(1));
    let stream = device.build_input_stream(
        config.config(),
        move |values: &[T], _: &_| {
            say.say(flow.take(values.chunks_exact(channels).map(one)));
        },
        |error| eprintln!("sound: {error}"),
        None,
    );
    stream.map_err(trouble)
}
/// One value for all channels. A device with many has something on the first two at most.
fn one<T: SizedSample>(channels: &[T]) -> f32
where
    f32: FromSample<T>,
{
    let used = &channels[..channels.len().min(2)];
    let sum: f32 = used.iter().map(|value| f32::from_sample_(*value)).sum();
    sum / used.len() as f32
}

/// What a speaker takes: left and right at its own rate, and how much of it was heard.
#[derive(Default)]
pub struct Line {
    pub waits: Mutex<VecDeque<[i16; 2]>>,
    /// How many were given to it, and how long the last of them takes to be heard, in microseconds.
    pub given: AtomicU64,
    late: AtomicU64,
    gone: AtomicBool,
}
/// A speaker that plays what is said to it, until it is dropped.
pub struct Speaker {
    pub line: Arc<Line>,
    rate: u32,
    flows: [Flow; 2],
    _holds: mpsc::Sender<()>,
}
impl Speaker {
    /// The system's choice.
    pub fn open() -> Result<Self, Trouble> {
        Self::new(|line| {
            let device = cpal::default_host().default_output_device();
            let device = device.ok_or(Trouble::Missing)?;
            let config = device.default_output_config().map_err(trouble)?;
            let stream = by_format!(config.sample_format(), speak(&device, &config, line))?;
            stream.play().map_err(trouble)?;
            Ok((stream, config.sample_rate()))
        })
    }
    /// One that `open` makes. It answers what holds it, and its rate.
    pub fn new<H>(
        open: impl FnOnce(Arc<Line>) -> Result<(H, u32), Trouble> + Send + 'static,
    ) -> Result<Self, Trouble> {
        let line = Arc::<Line>::default();
        let given = line.clone();
        let (holds, rate) = held("capture-speaker", move || open(given))?;
        Ok(Self {
            line,
            rate,
            flows: [0; 2].map(|_| Flow::new(RATE, rate)),
            _holds: holds,
        })
    }

    pub fn say(&mut self, values: &Values) {
        let mut side = |side: usize| {
            let values = values.iter().map(|both| f32::from(both[side]) / 32_768.);
            self.flows[side].take(values)
        };
        let (left, right) = (side(0), side(1));
        let both = left
            .into_iter()
            .zip(right)
            .map(|(left, right)| [left, right]);
        self.line.waits.lock().unwrap().extend(both);
    }
    /// How many seconds wait to be played.
    pub fn waits(&self) -> f64 {
        self.line.waits.lock().unwrap().len() as f64 / f64::from(self.rate)
    }
    /// How many seconds were heard, or nothing where the speaker went away.
    pub fn heard(&self) -> Option<f64> {
        let given = self.line.given.load(Relaxed) as f64 / f64::from(self.rate);
        let late = self.line.late.load(Relaxed) as f64 / 1e6;
        (!self.line.gone.load(Relaxed)).then_some((given - late).max(0.))
    }
}

fn speak<T: SizedSample + FromSample<i16>>(
    device: &Sounding,
    config: &SupportedStreamConfig,
    line: Arc<Line>,
) -> Result<Stream, Trouble> {
    let channels = usize::from(config.channels().max(1));
    let gone = line.clone();
    let stream = device.build_output_stream(
        config.config(),
        move |values: &mut [T], info: &cpal::OutputCallbackInfo| {
            let time = info.timestamp();
            let late = time.playback.checked_duration_since(time.callback);
            let mut waits = line.waits.lock().unwrap();
            let mut given = 0;
            for place in values.chunks_exact_mut(channels) {
                let both = waits
                    .pop_front()
                    .inspect(|_| given += 1)
                    .unwrap_or_default();
                // One channel hears both sides, and what is beyond two is silent.
                let one = both[0].midpoint(both[1]);
                for (at, value) in place.iter_mut().enumerate() {
                    let said = if channels == 1 {
                        one
                    } else {
                        both.get(at).copied().unwrap_or(0)
                    };
                    *value = T::from_sample_(said);
                }
            }
            line.given.fetch_add(given, Relaxed);
            let late = late.unwrap_or_default().as_micros() as u64;
            line.late.store(late, Relaxed);
        },
        move |error| {
            use ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                eprintln!("the speaker ended: {error}");
                gone.gone.store(true, Relaxed);
            }
        },
        None,
    );
    stream.map_err(trouble)
}
