//! An MP4 file (ISO/IEC 14496-12) of our own, where the system writes none: VP9 pictures and one channel of Opus. What
//! was recorded goes to the file as it comes, and only where each piece stands is kept until the end.

mod read;
pub use read::{Contents, Line, Piece};

use std::io::{self, Seek, SeekFrom, Write};

/// Steps a second of the film as a whole.
const STEPS: u32 = 1000;

/// What the file says about its pictures.
#[derive(Clone, Copy, Debug)]
pub struct Pictures {
    pub size: (u32, u32),
    /// Steps a second their times have.
    pub ticks: u32,
}
/// What it says about its sound.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub rate: u32,
    /// How many values come before the first that was heard.
    pub ahead: u16,
}

/// The pieces of one line of the film, the pictures or the sound.
#[derive(Default)]
struct Pieces {
    sizes: Vec<u32>,
    /// How long each lasts.
    lengths: Vec<u32>,
    /// Those one can begin at, counted from 1. Empty where one can begin at each.
    wholes: Vec<u32>,
    /// Pieces that stand one after another in the file: where the first is, and how many there are.
    runs: Vec<(u64, u32)>,
    long: u64,
}
impl Pieces {
    fn add(&mut self, at: u64, size: usize, joins: bool) {
        match self.runs.last_mut().filter(|_| joins) {
            Some((_, count)) => *count += 1,
            None => self.runs.push((at, 1)),
        }
        self.sizes.push(size as u32);
    }
    fn lasts(&mut self, length: u64) {
        self.lengths.push(length as u32);
        self.long += length;
    }
}

pub struct Writer<W> {
    out: W,
    /// Where the pieces begin, and where the next one goes.
    first: u64,
    next: u64,
    pictures: (Pictures, Pieces),
    /// When the last picture came: how long it is seen is known when the next one comes.
    shown: Option<u64>,
    sound: Option<(Sound, Pieces)>,
    /// Whether the last piece was a sound.
    heard: bool,
}

impl<W: Write + Seek> Writer<W> {
    pub fn new(mut out: W, pictures: Pictures, sound: Option<Sound>) -> io::Result<Self> {
        let kind = block(b"ftyp", &[b"isom", &numbers(&[0x200]), b"isomiso2mp41"]);
        out.write_all(&kind)?;
        // The pieces, in a block whose length is written at the end. It has eight bytes for it.
        out.write_all(&numbers(&[1]))?;
        out.write_all(b"mdat")?;
        out.write_all(&[0; 8])?;
        let first = kind.len() as u64;
        Ok(Self {
            out,
            first,
            next: first + 16,
            pictures: (pictures, Pieces::default()),
            shown: None,
            sound: sound.map(|sound| (sound, Pieces::default())),
            heard: false,
        })
    }

    /// A picture that is seen from `at` on, later than the one before.
    pub fn picture(&mut self, data: &[u8], at: u64, whole: bool) -> io::Result<()> {
        let pieces = &mut self.pictures.1;
        if let Some(before) = self.shown.replace(at) {
            pieces.lasts(at.saturating_sub(before));
        }
        pieces.add(
            self.next,
            data.len(),
            !self.heard && self.next > self.first + 16,
        );
        if whole {
            pieces.wholes.push(pieces.sizes.len() as u32);
        }
        self.heard = false;
        self.piece(data)
    }

    /// The next piece of the sound, which lasts for so many values.
    pub fn sound(&mut self, data: &[u8], values: u32) -> io::Result<()> {
        let Some((_, pieces)) = &mut self.sound else {
            return Ok(());
        };
        pieces.add(self.next, data.len(), self.heard);
        pieces.lasts(values.into());
        self.heard = true;
        self.piece(data)
    }
    fn piece(&mut self, data: &[u8]) -> io::Result<()> {
        self.next += data.len() as u64;
        self.out.write_all(data)
    }

    /// Ends the film at `end`, in steps of the pictures.
    pub fn finish(mut self, end: u64) -> io::Result<W> {
        let (pictures, mut pieces) = self.pictures;
        if let Some(before) = self.shown {
            pieces.lasts(end.saturating_sub(before).max(1));
        }
        let long = (pieces.long * u64::from(STEPS) / u64::from(pictures.ticks)) as u32;
        let mut parts = vec![head(long), pictures.line(&pieces, long)];
        parts.extend(self.sound.map(|(sound, pieces)| sound.line(&pieces, long)));
        self.out.write_all(&block(b"moov", &[&parts.concat()]))?;
        self.out.seek(SeekFrom::Start(self.first + 8))?;
        self.out
            .write_all(&(self.next - self.first).to_be_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// How numbers stand in the file: the large part first.
fn numbers(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|one| one.to_be_bytes()).collect()
}
fn shorts(all: &[u16]) -> Vec<u8> {
    all.iter().flat_map(|one| one.to_be_bytes()).collect()
}
/// A block: its length, its kind, and what is in it.
fn block(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let long: usize = 8 + parts.iter().map(|part| part.len()).sum::<usize>();
    let mut made = numbers(&[long as u32]);
    made.extend(kind);
    parts.iter().for_each(|part| made.extend(*part));
    made
}

/// How a picture is turned, enlarged and moved: not at all.
const AS_IT_IS: [u32; 9] = [1 << 16, 0, 0, 0, 1 << 16, 0, 0, 0, 1 << 30];

fn head(long: u32) -> Vec<u8> {
    let mut all = vec![0, 0, 0, STEPS, long, 1 << 16, 1 << 24, 0, 0];
    all.extend(AS_IT_IS);
    all.extend([0, 0, 0, 0, 0, 0, 3]);
    block(b"mvhd", &[&numbers(&all)])
}

/// What both lines have. `media` is what each of them has of its own: what it is, the head of its kind, and the
/// description of its pieces.
struct Common<'a> {
    id: u32,
    kind: &'a [u8; 4],
    loud: u16,
    size: (u32, u32),
    ticks: u32,
    /// How much at its beginning is left out.
    ahead: u16,
    head: Vec<u8>,
    entry: Vec<u8>,
}
impl Common<'_> {
    fn line(self, pieces: &Pieces, long: u32) -> Vec<u8> {
        let mut head = numbers(&[3, 0, 0, self.id, 0, long, 0, 0]);
        head.extend(shorts(&[0, 0, self.loud, 0]));
        head.extend(numbers(&AS_IT_IS));
        head.extend(numbers(&[self.size.0 << 16, self.size.1 << 16]));
        let cut = numbers(&[0, 1, long, self.ahead.into(), 1 << 16]);
        let cut = block(b"edts", &[&block(b"elst", &[&cut])]);
        // The language is "undetermined".
        let times = numbers(&[0, 0, 0, self.ticks, pieces.long as u32, 0x55c4_0000]);
        let what = [&numbers(&[0, 0])[..], self.kind, &[0; 13]].concat();
        let here = block(b"url ", &[&numbers(&[1])]);
        let here = block(b"dref", &[&numbers(&[0, 1]), &here]);
        let table = [
            block(b"stsd", &[&numbers(&[0, 1]), &self.entry]),
            lengths(&pieces.lengths),
            wholes(&pieces.wholes),
            runs(&pieces.runs),
            block(
                b"stsz",
                &[
                    &numbers(&[0, 0, pieces.sizes.len() as u32]),
                    &numbers(&pieces.sizes),
                ],
            ),
            places(&pieces.runs),
        ];
        let inner = [
            self.head,
            block(b"dinf", &[&here]),
            block(b"stbl", &[&table.concat()]),
        ];
        let media = [
            block(b"mdhd", &[&times]),
            block(b"hdlr", &[&what]),
            block(b"minf", &[&inner.concat()]),
        ];
        block(
            b"trak",
            &[
                &block(b"tkhd", &[&head]),
                &cut,
                &block(b"mdia", &[&media.concat()]),
            ],
        )
    }
}

/// How long the pieces last: so many of one length, then so many of another.
fn lengths(all: &[u32]) -> Vec<u8> {
    let same: Vec<_> = all.chunk_by(|one, next| one == next).collect();
    let mut table = vec![0, same.len() as u32];
    table.extend(same.iter().flat_map(|run| [run.len() as u32, run[0]]));
    block(b"stts", &[&numbers(&table)])
}
fn wholes(all: &[u32]) -> Vec<u8> {
    if all.is_empty() {
        return vec![];
    }
    block(b"stss", &[&numbers(&[0, all.len() as u32]), &numbers(all)])
}
/// How many pieces stand together, from which run on.
fn runs(all: &[(u64, u32)]) -> Vec<u8> {
    let mut table = vec![];
    let mut before = 0;
    for (at, (_, count)) in (1..).zip(all) {
        if *count != before {
            table.extend([at, *count, 1]);
            before = *count;
        }
    }
    block(
        b"stsc",
        &[&numbers(&[0, table.len() as u32 / 3]), &numbers(&table)],
    )
}
fn places(all: &[(u64, u32)]) -> Vec<u8> {
    let places: Vec<u8> = all.iter().flat_map(|(at, _)| at.to_be_bytes()).collect();
    block(b"co64", &[&numbers(&[0, all.len() as u32]), &places])
}

impl Pictures {
    fn line(&self, pieces: &Pieces, long: u32) -> Vec<u8> {
        let (width, height) = self.size;
        // How much a reader has to be able to do: level 3.1 up to 1280 × 720, 4 above.
        let level = if width * height > 1280 * 720 { 40 } else { 31 };
        // Eight bits, a colour for four points, and the colours `argb_to_i420` makes: BT.601's from sRGB.
        let kind = [
            &numbers(&[1 << 24])[..],
            &[0, level, 8 << 4 | 1 << 1, 1, 13, 6, 0, 0],
        ]
        .concat();
        let entry = [
            &numbers(&[0, 1, 0, 0, 0, 0])[..],
            &shorts(&[width as u16, height as u16]),
            // 72 points to an inch, nothing, one picture at a time, no name, 24 bits.
            &numbers(&[72 << 16, 72 << 16, 0]),
            &shorts(&[1]),
            &[0; 32],
            &shorts(&[24, 0xffff]),
            &block(b"vpcC", &[&kind]),
        ];
        let common = Common {
            id: 1,
            kind: b"vide",
            loud: 0,
            size: self.size,
            ticks: self.ticks,
            ahead: 0,
            head: block(b"vmhd", &[&numbers(&[1, 0, 0])]),
            entry: block(b"vp09", &[&entry.concat()]),
        };
        common.line(pieces, long)
    }
}
impl Sound {
    fn line(&self, pieces: &Pieces, long: u32) -> Vec<u8> {
        let kind = [
            &[0, 1][..],
            &shorts(&[self.ahead]),
            &numbers(&[self.rate]),
            &[0; 3],
        ]
        .concat();
        let entry = [
            &numbers(&[0, 1, 0, 0])[..],
            // One channel of sixteen bits.
            &shorts(&[1, 16, 0, 0]),
            &numbers(&[self.rate << 16]),
            &block(b"dOps", &[&kind]),
        ];
        let common = Common {
            id: 2,
            kind: b"soun",
            loud: 0x100,
            size: (0, 0),
            ticks: self.rate,
            ahead: self.ahead,
            head: block(b"smhd", &[&numbers(&[0, 0])]),
            entry: block(b"Opus", &[&entry.concat()]),
        };
        common.line(pieces, long)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const PICTURES: Pictures = Pictures {
        size: (1280, 720),
        ticks: 90_000,
    };
    const SOUND: Sound = Sound {
        rate: 48_000,
        ahead: 312,
    };

    #[test]
    fn what_was_written_is_read() {
        let mut film = Writer::new(Cursor::new(vec![]), PICTURES, Some(SOUND)).unwrap();
        // Two pictures one after the other, sounds between them, and a gap before the last picture.
        film.picture(b"first", 0, true).unwrap();
        film.picture(b"2nd", 3_000, false).unwrap();
        for _ in 0..3 {
            film.sound(b"tone", 960).unwrap();
        }
        film.picture(b"third one", 6_000, false).unwrap();
        film.sound(b"end", 960).unwrap();
        film.picture(b"4", 90_000, true).unwrap();
        let file = film.finish(180_000).unwrap().into_inner();

        let read = Contents::read(&mut Cursor::new(&file)).unwrap();
        assert_eq!(read.length.as_millis(), 2000);
        let [pictures, sound] = &read.lines[..] else {
            panic!("{} lines", read.lines.len());
        };
        assert_eq!((pictures.format, pictures.size), (*b"vp09", (1280, 720)));
        assert_eq!((sound.format, sound.ticks), (*b"Opus", 48_000));
        assert_eq!(sound.ahead, 312);
        let of = |line: &Line| -> Vec<_> {
            let piece = |piece: &Piece| {
                let data = &file[piece.place as usize..][..piece.size as usize];
                (std::str::from_utf8(data).unwrap(), piece.at, piece.whole)
            };
            line.pieces.iter().map(piece).collect()
        };
        assert_eq!(
            of(pictures),
            [
                ("first", 0, true),
                ("2nd", 3_000, false),
                ("third one", 6_000, false),
                ("4", 90_000, true)
            ]
        );
        assert_eq!(
            of(sound),
            [
                ("tone", 0, true),
                ("tone", 960, true),
                ("tone", 1920, true),
                ("end", 2880, true)
            ]
        );
    }

    #[test]
    fn a_film_without_sound_has_one_line() {
        let mut film = Writer::new(Cursor::new(vec![]), PICTURES, None).unwrap();
        film.picture(b"one", 0, true).unwrap();
        film.sound(b"nobody hears this", 960).unwrap();
        let mut file = film.finish(45_000).unwrap();
        let read = Contents::read(&mut file).unwrap();
        assert_eq!((read.lines.len(), read.length.as_millis()), (1, 500));
    }

    #[test]
    fn what_is_no_film_is_refused() {
        for file in [
            &b""[..],
            b"no film at all",
            &[0; 64],
            b"\0\0\0\x10moov\0\0\0\xfftrak",
        ] {
            assert!(Contents::read(&mut Cursor::new(file)).is_err(), "{file:?}");
        }
        // Every way a file can be cut short, and one that names more pieces than it has.
        let mut film = Writer::new(Cursor::new(vec![]), PICTURES, Some(SOUND)).unwrap();
        film.picture(b"one", 0, true).unwrap();
        let file = film.finish(45_000).unwrap().into_inner();
        for end in 0..file.len() {
            assert!(
                Contents::read(&mut Cursor::new(&file[..end])).is_err(),
                "{end}"
            );
        }
        let at = file.windows(4).position(|at| at == b"stsz").unwrap();
        let mut more = file.clone();
        more[at + 12..at + 16].fill(0xff);
        assert!(Contents::read(&mut Cursor::new(more)).is_err());
    }
}
