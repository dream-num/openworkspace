//! Reading an MP4 file: what lines it has, and where each piece of them stands. A file somebody sent is not trusted:
//! whatever does not fit makes it unreadable.

use std::{
    io::{self, Read, Seek, SeekFrom},
    time::Duration,
};

/// No film of ours says more about itself than this.
const MOST: u64 = 64 << 20;

#[derive(Debug)]
pub struct Contents {
    pub length: Duration,
    pub lines: Vec<Line>,
}
/// The pictures, or a sound.
#[derive(Debug, Default)]
pub struct Line {
    /// The format's name in the file, such as `avc1`, `vp09`, `mp4a` or `Opus`.
    pub format: [u8; 4],
    pub size: (u32, u32),
    /// Steps a second its times have.
    pub ticks: u32,
    /// How much at its beginning is left out.
    pub ahead: u32,
    pub pieces: Vec<Piece>,
}
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub place: u64,
    pub size: u32,
    pub at: u64,
    /// Whether it needs none of those before it.
    pub whole: bool,
}

impl Contents {
    pub fn read(file: &mut (impl Read + Seek)) -> io::Result<Self> {
        let end = file.seek(SeekFrom::End(0))?;
        let mut at = 0;
        while at < end {
            file.seek(SeekFrom::Start(at))?;
            let mut head = [0; 16];
            file.read_exact(&mut head[..8])?;
            let mut long = u64::from(u32::from_be_bytes([head[0], head[1], head[2], head[3]]));
            let mut own = 8;
            if long == 1 {
                file.read_exact(&mut head[8..])?;
                long = u64::from_be_bytes(head[8..].try_into().unwrap_or_default());
                own = 16;
            }
            if long == 0 {
                long = end - at;
            }
            if long < own || long > end - at {
                return Err(broken());
            }
            if &head[4..8] == b"moov" {
                if long > MOST {
                    return Err(broken());
                }
                let mut about = vec![0; (long - own) as usize];
                file.read_exact(&mut about)?;
                return Self::understand(&about, end).ok_or_else(broken);
            }
            at += long;
        }
        Err(broken())
    }

    fn understand(about: &[u8], end: u64) -> Option<Self> {
        let head = find(about, b"mvhd")?;
        // The newer form has times of eight bytes.
        let (steps, long) = match head.first()? {
            0 => (number(head, 12)?, number(head, 16)?.into()),
            _ => (number(head, 20)?, long(head, 24)?),
        };
        let lines = blocks(about)?
            .into_iter()
            .filter(|(kind, _)| *kind == b"trak")
            .map(|(_, line)| Line::understand(line, end))
            .collect::<Option<_>>()?;
        Some(Self {
            length: Duration::try_from_secs_f64(long as f64 / f64::from(steps)).ok()?,
            lines,
        })
    }
}

fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "no film")
}

type Block<'a> = (&'a [u8], &'a [u8]);
fn blocks(mut of: &[u8]) -> Option<Vec<Block<'_>>> {
    let mut all = vec![];
    while !of.is_empty() {
        let long = number(of, 0)? as usize;
        let (this, rest) = of.split_at_checked(long).filter(|_| long >= 8)?;
        all.push((&this[4..8], &this[8..]));
        of = rest;
    }
    Some(all)
}
fn find<'a>(of: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    let mut all = blocks(of)?.into_iter();
    all.find_map(|(is, inner)| (is == kind).then_some(inner))
}
fn number(of: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*of.get(at..)?.first_chunk()?))
}
fn long(of: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(*of.get(at..)?.first_chunk()?))
}
/// The rows of a table, `wide` numbers each: its fourth to eighth byte say how many there are.
fn rows(table: &[u8], wide: usize) -> Option<Vec<Vec<u32>>> {
    let count = number(table, 4)? as usize;
    let rows = table.get(8..)?.chunks_exact(wide * 4).take(count);
    let rows: Vec<_> = rows
        .map(|row| {
            let numbers = row.as_chunks::<4>().0.iter();
            numbers.map(|one| u32::from_be_bytes(*one)).collect()
        })
        .collect();
    (rows.len() == count).then_some(rows)
}

impl Line {
    fn understand(line: &[u8], end: u64) -> Option<Self> {
        let media = find(line, b"mdia")?;
        let times = find(media, b"mdhd")?;
        let ticks = number(times, if times.first()? == &0 { 12 } else { 20 })?;
        let table = find(find(media, b"minf")?, b"stbl")?;
        let entry = find(table, b"stsd")?;
        let format = *entry.get(12..)?.first_chunk()?;
        let size = if find(media, b"hdlr")?.get(8..12)? == b"vide" {
            let size = number(entry, 40)?;
            (size >> 16, size & 0xffff)
        } else {
            (0, 0)
        };
        let ahead = find(line, b"edts").and_then(|cut| {
            let cut = find(cut, b"elst")?;
            number(cut, 12).filter(|_| cut.first() == Some(&0))
        });
        Some(Self {
            format,
            size,
            ticks: (ticks > 0).then_some(ticks)?,
            ahead: ahead.filter(|ahead| *ahead != u32::MAX).unwrap_or(0),
            pieces: pieces(table, end)?,
        })
    }
}

fn pieces(table: &[u8], end: u64) -> Option<Vec<Piece>> {
    let sizes = find(table, b"stsz")?;
    let (same, count) = (number(sizes, 4)?, number(sizes, 8)? as usize);
    // Each piece has at least one byte in the file, whatever the table says.
    if count as u64 > end {
        return None;
    }
    let size = |at: usize| match same {
        0 => number(sizes, 12 + at * 4),
        same => Some(same),
    };
    let places: Vec<u64> = match (find(table, b"stco"), find(table, b"co64")) {
        (Some(near), _) => rows(near, 1)?.iter().map(|row| row[0].into()).collect(),
        (None, far) => {
            let pairs = rows(far?, 2)?;
            let place = |row: &Vec<u32>| u64::from(row[0]) << 32 | u64::from(row[1]);
            pairs.iter().map(place).collect()
        }
    };
    let runs = rows(find(table, b"stsc")?, 3)?;
    let together = |run: usize| {
        let of = runs.iter().rev().find(|row| row[0] as usize <= run + 1);
        of.map(|row| row[1])
    };
    let mut all = Vec::with_capacity(count);
    for (run, place) in places.into_iter().enumerate() {
        let mut place = place;
        for _ in 0..together(run)? {
            if all.len() == count {
                return None;
            }
            let size = size(all.len())?;
            all.push(Piece {
                place,
                size,
                at: 0,
                whole: false,
            });
            place += u64::from(size);
            if place > end {
                return None;
            }
        }
    }
    if all.len() != count {
        return None;
    }
    let (mut at, mut left) = (0, all.iter_mut());
    for row in rows(find(table, b"stts")?, 2)? {
        for piece in left.by_ref().take(row[0] as usize) {
            piece.at = at;
            at += u64::from(row[1]);
        }
    }
    match find(table, b"stss") {
        None => all.iter_mut().for_each(|piece| piece.whole = true),
        Some(wholes) => {
            for row in rows(wholes, 1)? {
                all.get_mut((row[0] as usize).checked_sub(1)?)?.whole = true;
            }
        }
    }
    Some(all)
}
