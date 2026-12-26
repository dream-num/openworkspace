//! The hash of a file and of its blocks. With the blocks of the version that Drive has, a changed file sends only the
//! blocks that are new, and Drive takes the others from what it has. The hash of the whole is still compared there, so
//! a block that is taken for another one can never make a file.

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
    text.truncate(32);
    text
}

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
}
