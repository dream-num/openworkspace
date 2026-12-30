//! Films where the system has no encoder: VP9 and Opus, which are free to use and in WebRTC's library anyway, in an MP4
//! file of our own. Every browser with the page plays them.

use super::{About, Plan, RATE, SOUND, Values};
use crate::mp4::{self, Contents, Line, Piece};
use ows_engine::film::{PIECE, PictureReader, Pictures, SoundReader, Sounds, TICKS};
use ows_ui::capture::{Picture, Trouble};
use std::{
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};

/// How far apart the pictures are at most that one can begin at.
const WHOLE: i64 = TICKS as i64 * 2;
/// A film with larger pictures is not one of ours.
const LARGEST: u32 = 4096;

fn failed(error: impl ToString) -> String {
    error.to_string()
}
fn ticks(at: Duration) -> i64 {
    (at.as_secs_f64() * f64::from(TICKS)).round() as i64
}
fn time(at: u64, ticks: u32) -> Duration {
    Duration::from_secs_f64(at as f64 / f64::from(ticks))
}

pub struct Writer {
    file: mp4::Writer<BufWriter<File>>,
    pictures: Pictures,
    /// When the last picture came that one can begin at.
    whole: Option<i64>,
    /// The encoder, and what is not enough for a piece yet.
    sound: Option<(Sounds, Vec<i16>)>,
}
impl Writer {
    pub fn new(path: &Path, plan: Plan) -> Result<Self, Trouble> {
        let made = || {
            let sound = plan.sound.then(|| Sounds::new(SOUND)).transpose()?;
            let said = sound.as_ref().map(|sound| mp4::Sound {
                rate: RATE,
                ahead: sound.ahead(),
            });
            let about = mp4::Pictures {
                size: plan.size,
                ticks: TICKS,
            };
            let file = BufWriter::new(File::create(path).map_err(failed)?);
            Ok(Self {
                file: mp4::Writer::new(file, about, said).map_err(failed)?,
                pictures: Pictures::new(plan.size, plan.bits, plan.screen)?,
                whole: None,
                sound: sound.map(|sound| (sound, vec![])),
            })
        };
        made().map_err(Trouble::Other)
    }
}
impl super::Write for Writer {
    fn picture(&mut self, picture: &Picture, at: Duration) -> Result<(), String> {
        let at = ticks(at);
        let whole = self.whole.is_none_or(|before| at >= before + WHOLE);
        for packed in self.pictures.make(&picture.points, at, whole)? {
            if packed.whole {
                self.whole = Some(packed.at);
            }
            let made = self
                .file
                .picture(&packed.data, packed.at as u64, packed.whole);
            made.map_err(failed)?;
        }
        Ok(())
    }
    fn sound(&mut self, values: &[i16]) -> Result<(), String> {
        let Some((sound, rest)) = &mut self.sound else {
            return Ok(());
        };
        rest.extend(values);
        let full = rest.len() / PIECE * PIECE;
        for piece in rest[..full].chunks(PIECE) {
            let made = sound.make(piece)?;
            self.file.sound(&made, PIECE as u32).map_err(failed)?;
        }
        rest.drain(..full);
        Ok(())
    }
    fn finish(mut self: Box<Self>, end: Duration) -> Result<(), String> {
        // Silence, until all that was heard came out of the encoder.
        let missing = self.sound.as_ref().map(|(sound, rest)| {
            let heard = rest.len() + usize::from(sound.ahead());
            heard.next_multiple_of(PIECE) - rest.len()
        });
        self.sound(&vec![0; missing.unwrap_or(0)])?;
        self.file
            .finish(ticks(end) as u64)
            .map(drop)
            .map_err(failed)
    }
}

pub struct Reader {
    file: File,
    about: About,
    pictures: (Line, PictureReader),
    sound: Option<(Line, SoundReader)>,
    /// The next picture and the next piece of sound.
    next: (usize, usize),
    /// How much of the next piece of sound comes before where one goes on.
    skip: usize,
}
impl Reader {
    pub fn new(path: &Path) -> Result<Self, Trouble> {
        let mut file = File::open(path).map_err(|error| Trouble::Other(failed(error)))?;
        let mut contents = Contents::read(&mut file).map_err(|_| Trouble::Unsupported)?;
        let mut line = |format: &[u8; 4]| {
            let at = contents
                .lines
                .iter()
                .position(|line| line.format == *format)?;
            Some(contents.lines.swap_remove(at))
        };
        let pictures = line(b"vp09").filter(|line| {
            let (width, height) = line.size;
            (1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height)
        });
        let pictures = pictures.filter(|line| line.pieces.first().is_some_and(|it| it.whole));
        let pictures = pictures.ok_or(Trouble::Unsupported)?;
        let sound = line(b"Opus").map(|line| Ok((line, SoundReader::new()?)));
        let sound = sound.transpose().map_err(Trouble::Other)?;
        Ok(Self {
            about: About {
                length: contents.length,
                size: pictures.size,
                sound: sound.is_some(),
            },
            skip: sound.as_ref().map_or(0, |(line, _)| line.ahead as usize),
            pictures: (pictures, PictureReader::new().map_err(Trouble::Other)?),
            sound,
            file,
            next: (0, 0),
        })
    }

    /// Reads the picture at a place in the line, whose points are only made if it is wanted.
    fn read(&mut self, at: usize, wanted: bool) -> Result<Option<Picture>, String> {
        let data = data(&mut self.file, self.pictures.0.pieces[at])?;
        let shown = self.pictures.1.read(&data, wanted)?;
        Ok(shown.map(|shown| Picture::new(shown.width, shown.height, shown.points)))
    }
}
fn data(file: &mut File, piece: Piece) -> Result<Vec<u8>, String> {
    let mut data = vec![0; piece.size as usize];
    file.seek(SeekFrom::Start(piece.place)).map_err(failed)?;
    file.read_exact(&mut data).map_err(failed)?;
    Ok(data)
}

impl super::Read for Reader {
    fn about(&self) -> About {
        self.about
    }
    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String> {
        while let Some(piece) = self.pictures.0.pieces.get(self.next.0).copied() {
            let at = self.next.0;
            self.next.0 += 1;
            // Some are never shown and only help those after them.
            if let Some(picture) = self.read(at, true)? {
                return Ok(Some((time(piece.at, self.pictures.0.ticks), picture)));
            }
        }
        Ok(None)
    }
    fn sound(&mut self) -> Result<Option<(Duration, Values)>, String> {
        let Some((line, reader)) = &mut self.sound else {
            return Ok(None);
        };
        while let Some(piece) = line.pieces.get(self.next.1).copied() {
            self.next.1 += 1;
            let mut values = reader.read(&data(&mut self.file, piece)?)?;
            let skipped = self.skip.min(values.len());
            self.skip -= skipped;
            values.drain(..skipped);
            if !values.is_empty() {
                let at = (piece.at + skipped as u64).saturating_sub(line.ahead.into());
                let both = values.into_iter().map(|value| [value; 2]).collect();
                return Ok(Some((time(at, line.ticks), both)));
            }
        }
        Ok(None)
    }
    fn seek(&mut self, to: Duration) -> Result<(), String> {
        let line = &self.pictures.0;
        let wanted = (to.as_secs_f64() * f64::from(line.ticks)) as u64;
        let shown = line
            .pieces
            .partition_point(|piece| piece.at <= wanted)
            .max(1)
            - 1;
        let whole = line.pieces[..=shown].iter().rposition(|piece| piece.whole);
        for at in whole.unwrap_or(0)..shown {
            self.read(at, false)?;
        }
        self.next.0 = shown;
        if let Some((line, reader)) = &mut self.sound {
            // Opus finds its way within 80 milliseconds, which are read and not heard.
            let wanted = (to.as_secs_f64() * f64::from(line.ticks)) as u64 + u64::from(line.ahead);
            let early = wanted.saturating_sub(u64::from(line.ticks) * 80 / 1000);
            let first = line
                .pieces
                .partition_point(|piece| piece.at <= early)
                .max(1)
                - 1;
            self.next.1 = first;
            let begins = line.pieces.get(first).map_or(0, |piece| piece.at);
            self.skip = wanted.saturating_sub(begins) as usize;
            *reader = SoundReader::new()?;
        }
        Ok(())
    }
}
