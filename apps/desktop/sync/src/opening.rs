//! A program opens a file whose bytes are only in Drive, and waits for them. They come from a computer nearby or from
//! Drive, and are compared with what Drive says of this version before the program gets any of them. What cannot be had
//! is an error for the program, and never other bytes.
//!
//! A pause of the synced folder is not one for whoever sits before the file. The limits of the person count here too.

use crate::{
    carry::lock,
    files::Service,
    nearby::Asking,
    remote::{Entry, Id},
    report::Moving,
    sums::Blocks,
};
use ows_client::CallError;
use std::{
    cell::RefCell,
    io::{self, Write},
    ops::Range,
    thread,
    time::{Duration, Instant},
};

/// The program that waits.
pub trait Waits {
    /// It gets these bytes, which were compared and begin at `from`. False where it takes no more.
    fn take(&mut self, from: u64, bytes: &[u8]) -> bool;
    /// Hears how many bytes are here by now, and says whether anybody still waits.
    fn still(&mut self, done: u64) -> bool;
}

/// Why the bytes do not come.
#[derive(Clone, Debug, PartialEq)]
pub enum Broken {
    /// Drive has another version by now, or none that may be here.
    Overtaken,
    /// Nobody waits any more.
    Left,
    /// What Drive gave is not what it says it is.
    Wrong,
    Failed(CallError),
}
impl From<CallError> for Broken {
    fn from(error: CallError) -> Self {
        Self::Failed(error)
    }
}

/// Where the way breaks, it is tried again after these times. Whoever sits before a program that does not answer waits
/// for no longer.
const AGAIN: [Duration; 3] = [
    Duration::from_millis(300),
    Duration::from_secs(1),
    Duration::from_secs(3),
];
/// How often somebody who waits is heard while nothing comes.
const LISTEN: Duration = Duration::from_millis(100);

/// One version of a file, for as long as somebody reads it.
pub struct Opening<'a> {
    service: &'a Service,
    id: Id,
    revision: i64,
    size: u64,
    name: String,
    /// What the bytes are compared with. None where Drive knows neither blocks nor a hash of this version: they are
    /// then as they come, over the encrypted way and of the right length.
    theirs: Option<Blocks>,
    asking: Option<Asking>,
}
impl<'a> Opening<'a> {
    pub fn new(
        service: &'a Service,
        id: &str,
        revision: i64,
        waits: &mut dyn Waits,
    ) -> Result<Self, Broken> {
        let remote = &service.remote;
        let there = patiently(waits, 0, || remote.one(id))?;
        let there = there.filter(|there| {
            !there.trashed && there.kept_there.is_none() && there.revision == revision
        });
        let Entry { name, size, .. } = there.ok_or(Broken::Overtaken)?;
        // As for every other file that comes: one that is small is looked at whole.
        let is_large = size >= remote.block() * 2;
        let theirs = if is_large {
            patiently(waits, 0, || remote.blocks(id, revision))?
        } else {
            match patiently(waits, 0, || remote.hash(id, revision))? {
                Some(hash) => Some(Blocks::one(&hash, size)),
                // Drive's versions have no hash of a file that nobody changed since it was made.
                None => patiently(waits, 0, || remote.blocks(id, revision))?,
            }
        };
        let asking = service.nearby.ask(id, revision, size);
        let theirs = theirs
            .or_else(|| {
                let whole = asking.as_ref().map(Asking::whole);
                whole.filter(|_| !is_large)
            })
            .filter(|theirs| theirs.size == size && theirs.block > 0);
        Ok(Self {
            service,
            id: id.to_owned(),
            revision,
            size,
            name,
            asking: asking.filter(|_| theirs.is_some()),
            theirs,
        })
    }

    /// Gives these bytes, and as many before and after them as are compared together.
    pub fn give(&mut self, wanted: Range<u64>, waits: &mut dyn Waits) -> Result<(), Broken> {
        let unit = match &self.theirs {
            Some(theirs) => theirs.block,
            None => self.service.remote.block().max(1),
        };
        let to = wanted.end.next_multiple_of(unit).min(self.size);
        let mut at = wanted.start - wanted.start % unit;
        if at >= to {
            return Ok(());
        }
        let shown = Shown::begin(self.service, &self.id, &self.name, at..to);
        at = self.nearby_gives(at..to, unit, &shown, waits)?;
        let waits = RefCell::new(waits);
        let mut tries = AGAIN.iter();
        while at < to {
            let mut comes = Comes {
                theirs: self.theirs.as_ref(),
                unit,
                to,
                at,
                bytes: vec![],
                waits: &waits,
                broken: None,
            };
            let mut had = 0;
            let is_left = |done| !waits.borrow_mut().still(done);
            let mut heard = |has: u64| {
                let (new, done) = (has.saturating_sub(had), at + has);
                had = has;
                shown.is_at(done);
                self.service.pace.pass(false, new, || is_left(done));
                !is_left(done)
            };
            let part = at..to;
            let remote = &self.service.remote;
            let answer = remote.part(&self.id, self.revision, part, &mut comes, &mut heard);
            let (came, broken) = (comes.at, comes.broken);
            if let Some(broken) = broken {
                return Err(broken);
            }
            if came > at {
                tries = AGAIN.iter();
            }
            at = came;
            match answer {
                _ if at >= to => {}
                Ok(_) if is_left(at) => return Err(Broken::Left),
                Ok(_) => return Err(Broken::Overtaken),
                Err(error) => {
                    let again = tries.next().filter(|_| may_go_by(&error));
                    let again = again.ok_or(error)?;
                    rest(*again, at, *waits.borrow_mut())?;
                }
            }
        }
        Ok(())
    }

    /// As much as computers nearby have, from the beginning of the range on. Answers how far that was.
    fn nearby_gives(
        &mut self,
        range: Range<u64>,
        unit: u64,
        shown: &Shown,
        waits: &mut dyn Waits,
    ) -> Result<u64, Broken> {
        let mut at = range.start;
        while at < range.end
            && let (Some(asking), Some(theirs)) = (&mut self.asking, &self.theirs)
        {
            let part = at..(at + unit).min(range.end);
            match asking.bytes(&part) {
                // From here on it is Drive's.
                None => self.asking = None,
                Some(bytes) if theirs.has((at / unit) as usize, &bytes) => {
                    if !waits.take(at, &bytes) {
                        return Err(Broken::Left);
                    }
                    at = part.end;
                    shown.is_at(at);
                    let pace = &self.service.pace;
                    pace.pass(false, bytes.len() as u64, || false);
                }
                Some(_) => asking.wrong(),
            }
            if !waits.still(at) {
                return Err(Broken::Left);
            }
        }
        Ok(at)
    }
}

/// Bytes from Drive, which go on as soon as those that are compared together are all here.
struct Comes<'a, 'b> {
    theirs: Option<&'a Blocks>,
    unit: u64,
    to: u64,
    /// What came before this is given.
    at: u64,
    bytes: Vec<u8>,
    waits: &'a RefCell<&'b mut dyn Waits>,
    broken: Option<Broken>,
}
impl Write for Comes<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let end = (self.at + self.unit).min(self.to);
        let left = (end - self.at) as usize - self.bytes.len();
        let now = bytes.len().min(left);
        self.bytes.extend_from_slice(&bytes[..now]);
        if now == left && now > 0 {
            let number = (self.at / self.unit) as usize;
            let is_it = self
                .theirs
                .is_none_or(|theirs| theirs.has(number, &self.bytes));
            if !is_it {
                self.broken = Some(Broken::Wrong);
            } else if !self.waits.borrow_mut().take(self.at, &self.bytes) {
                self.broken = Some(Broken::Left);
            }
            if self.broken.is_some() {
                return Err(io::ErrorKind::Other.into());
            }
            self.at = end;
            self.bytes.clear();
        }
        Ok(now)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The file in the list of those that are on their way.
struct Shown<'a> {
    service: &'a Service,
    key: String,
    from: u64,
}
impl<'a> Shown<'a> {
    fn begin(service: &'a Service, id: &str, name: &str, range: Range<u64>) -> Self {
        // The synced folder itself may be at the same file.
        let key = format!("{id} is open");
        let moving = Moving {
            id: Some(id.to_owned()),
            name: name.to_owned(),
            up: false,
            done: 0,
            size: range.end - range.start,
        };
        lock(&service.moving).insert(key.clone(), moving);
        Self {
            service,
            key,
            from: range.start,
        }
    }
    fn is_at(&self, at: u64) {
        if let Some(moving) = lock(&self.service.moving).get_mut(&self.key) {
            moving.done = at.saturating_sub(self.from);
        }
    }
}
impl Drop for Shown<'_> {
    fn drop(&mut self) {
        lock(&self.service.moving).remove(&self.key);
    }
}

/// Whether the same question may have an answer in a moment.
fn may_go_by(error: &CallError) -> bool {
    match error {
        CallError::Offline => true,
        CallError::Refused(refused) => refused.retryable || refused.status >= 500,
        _ => false,
    }
}
fn patiently<T>(
    waits: &mut dyn Waits,
    done: u64,
    mut ask: impl FnMut() -> Result<T, CallError>,
) -> Result<T, Broken> {
    let mut tries = AGAIN.iter();
    loop {
        match ask() {
            Ok(answer) => return Ok(answer),
            Err(error) => {
                let again = tries.next().filter(|_| may_go_by(&error));
                rest(*again.ok_or(error)?, done, waits)?;
            }
        }
    }
}
/// Rests for a while, unless nobody waits any more.
fn rest(time: Duration, done: u64, waits: &mut dyn Waits) -> Result<(), Broken> {
    let until = Instant::now() + time;
    loop {
        if !waits.still(done) {
            return Err(Broken::Left);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        thread::sleep(left.min(LISTEN));
    }
}
