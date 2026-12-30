//! The file of a model as FlatBuffers writes it (<https://flatbuffers.dev/internals/>): tables whose fields are found
//! through a list of their places. What points outside of the file is not there.

#[derive(Clone, Copy)]
pub struct Table<'a> {
    file: &'a [u8],
    at: usize,
}

fn bytes<const N: usize>(file: &[u8], at: usize) -> Option<[u8; N]> {
    file.get(at..)?.first_chunk().copied()
}
fn whole(file: &[u8], at: usize) -> Option<u32> {
    bytes(file, at).map(u32::from_le_bytes)
}
/// What a place leads to that says how far away it is.
fn led(file: &[u8], at: usize) -> Option<usize> {
    at.checked_add(whole(file, at)? as usize)
}

impl<'a> Table<'a> {
    pub fn root(file: &'a [u8]) -> Option<Self> {
        Some(Self {
            file,
            at: led(file, 0)?,
        })
    }

    /// Where a field is, or nothing where the file leaves it at what it is by itself.
    fn field(self, field: usize) -> Option<usize> {
        let back = i32::from_le_bytes(bytes(self.file, self.at)?);
        let places = usize::try_from(self.at as i64 - i64::from(back)).ok()?;
        let entry = 4 + 2 * field;
        let short = |at| {
            bytes(self.file, at)
                .map(u16::from_le_bytes)
                .map(usize::from)
        };
        if entry + 2 > short(places)? {
            return None;
        }
        let away = short(places + entry)?;
        (away > 0).then_some(self.at + away)
    }

    pub fn byte(self, field: usize) -> u8 {
        let at = self.field(field);
        at.and_then(|at| self.file.get(at)).copied().unwrap_or(0)
    }
    pub fn number(self, field: usize) -> Option<i32> {
        let found = bytes(self.file, self.field(field)?)?;
        Some(i32::from_le_bytes(found))
    }
    pub fn table(self, field: usize) -> Option<Self> {
        let at = led(self.file, self.field(field)?)?;
        Some(Self { at, ..self })
    }

    /// Where a list begins, and how many entries it has.
    fn list(self, field: usize) -> Option<(usize, usize)> {
        let at = led(self.file, self.field(field)?)?;
        Some((at + 4, whole(self.file, at)? as usize))
    }
    pub fn data(self, field: usize) -> &'a [u8] {
        let list = self.list(field);
        let data = list.and_then(|(at, long)| self.file.get(at..at.checked_add(long)?));
        data.unwrap_or_default()
    }
    pub fn text(self, field: usize) -> &'a str {
        std::str::from_utf8(self.data(field)).unwrap_or_default()
    }
    pub fn numbers(self, field: usize) -> Vec<i32> {
        let (at, long) = self.list(field).unwrap_or_default();
        let entry = |index| Some(i32::from_le_bytes(bytes(self.file, at + 4 * index)?));
        (0..long).map_while(entry).collect()
    }
    pub fn tables(self, field: usize) -> Vec<Self> {
        let (at, long) = self.list(field).unwrap_or_default();
        let entry = |index| {
            let at = led(self.file, at + 4 * index)?;
            Some(Self { at, ..self })
        };
        (0..long).map_while(entry).collect()
    }
}
