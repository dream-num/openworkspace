//! The hash of a file and of its blocks. With the blocks of the version that Drive has, a changed file sends only the
//! blocks that are new, and Drive takes the others from what it has. The same the other way: only they come down, and
//! the others are taken from the file that is here. The hash of the whole is still compared at the end, so a block that
//! is taken for another one can never make a file.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, io, ops::Range};

/// The hashes of a file's blocks, one after the other, each of `block` bytes but the last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocks {
    /// Which bytes these are the blocks of.
    pub sha256: String,
    pub size: u64,
    pub block: u64,
    pub hashes: Vec<String>,
}

/// Where the bytes of a part of a file come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub at: Range<u64>,
    /// Where the same bytes begin in the version that Drive has. None where they have to be sent.
    pub same: Option<u64>,
}

impl Blocks {
    /// A file as one block, for one too small to have several.
    pub fn one(sha256: &str, size: u64) -> Self {
        Self {
            sha256: sha256.to_owned(),
            size,
            block: size,
            hashes: vec![sha256.chars().take(DIGITS).collect()],
        }
    }
    /// Whether these bytes are a block of the file, from its beginning to its end.
    pub fn has(&self, number: usize, bytes: &[u8]) -> bool {
        let from = number as u64 * self.block;
        if bytes.len() as u64 != self.block.min(self.size.saturating_sub(from)) {
            return false;
        }
        let mut hash = Sha256::new();
        hash.update(bytes);
        if self.block >= self.size {
            return hex(hash) == self.sha256;
        }
        self.hashes.get(number) == Some(&short(hash))
    }
    /// Where the bytes of Drive's version are here already, and which of them have to come.
    pub fn down(&self, here: &Self) -> Vec<Piece> {
        let mut pieces = self.from(here, self.block, self.size);
        // The last block is shorter, and `from` leaves it out: it would send it in any case.
        let rest = |of: &Self| of.size - of.size % of.block.max(1);
        let (start, before) = (rest(self), rest(here));
        let is_same = self.block == here.block
            && self.size > start
            && self.size - start == here.size - before
            && self.hashes.last() == here.hashes.last();
        if is_same && let Some(last) = pieces.last_mut() {
            last.at.end = start;
            if last.at.is_empty() {
                pieces.pop();
            }
            pieces.push(Piece {
                at: start..self.size,
                same: Some(before),
            });
        }
        pieces
    }

    /// How a file is put together from what Drive has and what is new, from its beginning up to `until`. A piece is a
    /// multiple of `part` long, which is what the store takes.
    pub fn from(&self, theirs: &Self, part: u64, until: u64) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = vec![];
        if self.block == 0 || self.block != theirs.block {
            return vec![Piece {
                at: 0..until,
                same: None,
            }];
        }
        let block = self.block;
        // As many blocks as make parts.
        let part = part.max(1);
        let step = (1..=block)
            .map(|times| times * part)
            .find(|step| step.is_multiple_of(block))
            .expect("the block times the part is one");
        let blocks = (step / block) as usize;
        // Only whole blocks: the last one of a file may be shorter than the place it would go to.
        let whole = |of: &Self| (of.size / block) as usize;
        let mut places: HashMap<&str, usize> = HashMap::new();
        for (at, hash) in theirs.hashes[..whole(theirs)].iter().enumerate() {
            places.entry(hash).or_insert(at);
        }
        let ours = &self.hashes[..whole(self)];
        for (number, hashes) in ours.chunks_exact(blocks).enumerate() {
            let at = number as u64 * step;
            if at >= until {
                break;
            }
            let equals = |from: usize| {
                let there = theirs.hashes[..whole(theirs)].get(from..from + hashes.len());
                there == Some(hashes)
            };
            // Where they stand now, before anywhere else: most changes move nothing.
            let here = number * blocks;
            let from = Some(here).filter(|from| equals(*from)).or_else(|| {
                let from = *places.get(hashes[0].as_str())?;
                equals(from).then_some(from)
            });
            let same = from.map(|from| from as u64 * block);
            let end = (at + step).min(until);
            match pieces.last_mut() {
                Some(last)
                    if last.same.map(|from| from + (last.at.end - last.at.start)) == same =>
                {
                    last.at.end = end;
                }
                _ => pieces.push(Piece { at: at..end, same }),
            }
        }
        let end = pieces.last().map_or(0, |piece| piece.at.end);
        if end < until {
            match pieces.last_mut() {
                Some(last) if last.same.is_none() => last.at.end = until,
                _ => pieces.push(Piece {
                    at: end..until,
                    same: None,
                }),
            }
        }
        pieces
    }
}

/// The hash of bytes as they go by, and of their blocks where these are wanted.
#[derive(Clone)]
pub struct Sum {
    whole: Sha256,
    size: u64,
    /// The size of a block, the one it is in, and the ones before.
    blocks: Option<(u64, Sha256, Vec<String>)>,
}

impl Sum {
    pub fn new(block: Option<u64>) -> Self {
        Self {
            whole: Sha256::new(),
            size: 0,
            blocks: block.map(|block| (block.max(1), Sha256::new(), vec![])),
        }
    }
    pub fn add(&mut self, bytes: &[u8]) {
        self.whole.update(bytes);
        let mut rest = bytes;
        if let Some((block, hash, done)) = &mut self.blocks {
            let mut size = self.size;
            while !rest.is_empty() {
                let left = *block - size % *block;
                let (now, later) = rest.split_at(rest.len().min(left as usize));
                hash.update(now);
                size += now.len() as u64;
                if size.is_multiple_of(*block) {
                    done.push(short(std::mem::take(hash)));
                }
                rest = later;
            }
        }
        self.size += bytes.len() as u64;
    }
    /// Whether the file is still the one of these blocks once `bytes` are added, which reach to the end of a block or
    /// of the file.
    pub fn goes_on(&self, bytes: &[u8], theirs: &Blocks) -> bool {
        let end = self.size + bytes.len() as u64;
        if end == theirs.size {
            let mut whole = self.whole.clone();
            whole.update(bytes);
            return hex(whole) == theirs.sha256;
        }
        let Some((block, hash, _)) = &self.blocks else {
            return false;
        };
        if *block != theirs.block || !end.is_multiple_of(*block) {
            return false;
        }
        let mut hash = hash.clone();
        hash.update(bytes);
        theirs.hashes.get((end / block - 1) as usize) == Some(&short(hash))
    }
    /// The hash of the whole, and its blocks where they were wanted.
    pub fn end(self) -> (String, Option<Blocks>) {
        let sha256 = hex(self.whole);
        let blocks = self.blocks.map(|(block, hash, mut hashes)| {
            if !self.size.is_multiple_of(block) {
                hashes.push(short(hash));
            }
            Blocks {
                sha256: sha256.clone(),
                size: self.size,
                block,
                hashes,
            }
        });
        (sha256, blocks)
    }
}
impl io::Write for Sum {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.add(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn hex(hash: Sha256) -> String {
    let digest = hash.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
/// Half of it tells the blocks of a file apart, and the whole file is compared in any case.
fn short(hash: Sha256) -> String {
    let mut text = hex(hash);
    text.truncate(DIGITS);
    text
}
const DIGITS: usize = 32;

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(bytes: &[u8], block: u64) -> Blocks {
        // However the bytes come, the blocks are the same.
        let mut sum = Sum::new(Some(block));
        let mut other = sum.clone();
        for part in bytes.chunks(3) {
            sum.add(part);
        }
        other.add(bytes);
        let (one, other) = (sum.end(), other.end());
        assert_eq!(one, other);
        assert_eq!(one.0, crate::carry::sha256_of(bytes));
        one.1.unwrap()
    }
    /// Puts a file together again from the pieces.
    fn made(ours: &[u8], theirs: &[u8], pieces: &[Piece]) -> Vec<u8> {
        let mut all = vec![];
        for piece in pieces {
            assert_eq!(piece.at.start, all.len() as u64);
            let length = (piece.at.end - piece.at.start) as usize;
            all.extend(match piece.same {
                Some(from) => &theirs[from as usize..][..length],
                None => &ours[piece.at.start as usize..][..length],
            });
        }
        all
    }
    fn sent(pieces: &[Piece]) -> u64 {
        let new = pieces.iter().filter(|piece| piece.same.is_none());
        new.map(|piece| piece.at.end - piece.at.start).sum()
    }

    #[test]
    fn only_changed_blocks_are_sent() {
        let theirs: Vec<u8> = (0..100u8).collect();
        let pieces = |ours: &[u8], part, until| {
            let pieces = blocks(ours, 4).from(&blocks(&theirs, 4), part, until);
            assert_eq!(made(ours, &theirs, &pieces), &ours[..until as usize]);
            pieces
        };
        // Nothing changed but the last byte, which is sent in any case.
        assert_eq!(
            pieces(&theirs, 1, 99),
            [Piece {
                at: 0..99,
                same: Some(0)
            }]
        );
        let mut one = theirs.clone();
        one[41] = 0;
        assert_eq!(sent(&pieces(&one, 1, 99)), 4);
        // Something was added at the end, and a block at the beginning.
        let mut longer = b"\xff\xff\xff\xff".to_vec();
        longer.extend(&theirs);
        longer.extend([7; 6]);
        assert_eq!(sent(&pieces(&longer, 1, 109)), 4 + 5);
        // A store with larger parts takes what is the same as a whole part.
        assert_eq!(sent(&pieces(&one, 8, 96)), 8);
        assert_eq!(sent(&pieces(&theirs[..50], 1, 49)), 1);
        assert_eq!(sent(&pieces(&[9; 30], 1, 29)), 29);
        let other = blocks(&theirs, 5);
        assert_eq!(sent(&blocks(&theirs, 4).from(&other, 1, 99)), 99);
    }

    #[test]
    fn a_file_is_only_gone_on_with_by_its_own_blocks() {
        let bytes: Vec<u8> = (0..30u8).collect();
        let theirs = blocks(&bytes, 4);
        let mut sum = Sum::new(Some(4));
        sum.add(&bytes[..6]);
        assert!(sum.goes_on(&bytes[6..8], &theirs));
        assert!(!sum.goes_on(&bytes[6..7], &theirs), "not a whole block");
        assert!(!sum.goes_on(b"xy", &theirs));
        assert!(!sum.goes_on(&bytes[6..12], &theirs), "more than a block");
        sum.add(&bytes[6..28]);
        assert!(sum.goes_on(&bytes[28..], &theirs));
        assert!(!sum.goes_on(b"xy", &theirs));
        // A small file is one block, and its hash is the whole's.
        let one = Blocks::one(&theirs.sha256, 30);
        assert_eq!(one, blocks(&bytes, 30));
        assert!(Sum::new(None).goes_on(&bytes, &one));
        assert!(!Sum::new(None).goes_on(&bytes[1..], &one));
    }

    #[test]
    fn any_two_files_give_the_new_one() {
        let mut random = fastrand::Rng::with_seed(5);
        for _ in 0..20_000 {
            let some = |random: &mut fastrand::Rng| -> Vec<u8> {
                let much = random.usize(0..40);
                (0..much).map(|_| random.u8(0..2)).collect()
            };
            let (ours, theirs) = (some(&mut random), some(&mut random));
            let part = random.u64(1..7);
            let until = ours.len().saturating_sub(1) as u64 / part * part;
            let pieces = blocks(&ours, 3).from(&blocks(&theirs, 3), part, until);
            assert_eq!(made(&ours, &theirs, &pieces), &ours[..until as usize]);
            let ends = pieces.iter().all(|piece| piece.at.end.is_multiple_of(part));
            assert!(ends, "{part} {until} {pieces:?}");
        }
    }

    #[test]
    fn whatever_is_here_only_what_is_new_comes_down() {
        let mut random = fastrand::Rng::with_seed(6);
        for _ in 0..20_000 {
            let some = |random: &mut fastrand::Rng| -> Vec<u8> {
                let much = random.usize(1..40);
                (0..much).map(|_| random.u8(0..2)).collect()
            };
            let (theirs, here) = (some(&mut random), some(&mut random));
            let pieces = blocks(&theirs, 3).down(&blocks(&here, 3));
            assert_eq!(made(&theirs, &here, &pieces), theirs);
            let end = theirs.len() as u64;
            assert_eq!(pieces.last().map(|piece| piece.at.end), Some(end));
        }
        let one: Vec<u8> = (0..99u8).collect();
        let all = blocks(&one, 4).down(&blocks(&one, 4));
        assert!(all.iter().all(|piece| piece.same == Some(piece.at.start)));
        let mut other = one.clone();
        other[50] = 0;
        let pieces = blocks(&one, 4).down(&blocks(&other, 4));
        assert_eq!(sent(&pieces), 4);
    }
}
