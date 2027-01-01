//! A virtual list of variable-height blocks shared by the file and attachment viewers.
//! A visible row requests its missing range. A sentinel opens the next range on approach.

use super::segments::{Batch, Cursor, READ_SIZE, split};
use crate::{
    Answer, CallError, Calls, Named,
    parts::{failed, waiting},
    prose::Prose,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{
    AnyElement, App, Context, IntoElement, ListAlignment, ListState, ParentElement, Render,
    RenderOnce, Styled, Window, div, list, prelude::*, px,
};
use gpui_component::{ActiveTheme, scroll::ScrollableElement};
use ows_client::{Api, steps};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

/// The extra byte lets the splitter distinguish an exact final window from a continuing block.
pub const RANGE_LENGTH: i64 = READ_SIZE as i64 + 1;

pub struct AttachmentPart {
    pub offset: Option<i64>,
    pub size: i64,
    pub content: String,
}

impl AttachmentPart {
    fn bytes(self, start: i64, size: i64, prefix: &[u8]) -> Answer<Vec<u8>> {
        let invalid = || CallError::Unreadable("Invalid attachment range".into());
        if start < 0 || start > size || self.offset != Some(start) || self.size != size {
            return Err(invalid());
        }
        let expected = (size - start).min(RANGE_LENGTH - prefix.len() as i64) as usize;
        if self.content.len() != expected.div_ceil(3) * 4 {
            return Err(invalid());
        }
        let mut bytes = Vec::with_capacity(prefix.len() + self.content.len() / 4 * 3);
        bytes.extend_from_slice(prefix);
        STANDARD
            .decode_vec(self.content, &mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != prefix.len() + expected {
            return Err(invalid());
        }
        Ok(bytes)
    }
}

type ReadPart = dyn Fn(&Api, i64, i64) -> Answer<AttachmentPart> + Send + Sync;

// Only the growing end of a document keeps an unfinished paragraph. Evicted
// windows can still be read independently from their original byte cursors.
struct Tail {
    start: u64,
    bytes: Arc<[u8]>,
}

impl Tail {
    fn after(batch: &Batch, start: u64, bytes: &[u8]) -> Option<Self> {
        let next = batch.next.as_ref()?.byte;
        Some(Self {
            start: next,
            bytes: Arc::from(&bytes[(next - start) as usize..]),
        })
    }
}

enum Source {
    Ranges {
        size: i64,
        read: Box<ReadPart>,
        tail: Mutex<Option<Tail>>,
    },
    Upload {
        id: String,
        version: Option<String>,
        revision: Option<i64>,
        digest: Option<String>,
        stream: Option<Mutex<Stream>>,
    },
    Local(Mutex<File>),
    Attachment(Vec<u8>),
}

fn unreadable(error: std::io::Error) -> CallError {
    CallError::Unreadable(error.to_string())
}

fn limited(reader: impl Read) -> Answer<Vec<u8>> {
    let mut bytes = vec![];
    reader
        .take(READ_SIZE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    Ok(bytes)
}

// Mounted providers may only serve HTTP 200. Keep the response open for forward
// scrolling and the unfinished tail for the next split. Never spool protected bytes.
struct Stream {
    input: Box<dyn Read + Send>,
    start: u64,
    bytes: Vec<u8>,
}

impl Stream {
    fn read(&mut self, at: u64) -> Answer<&[u8]> {
        let skip = at - self.start;
        let buffered = skip.min(self.bytes.len() as u64);
        self.bytes.drain(..buffered as usize);
        self.start += buffered;
        let remaining = skip - buffered;
        if remaining > 0 {
            let skipped = std::io::copy(
                &mut self.input.by_ref().take(remaining),
                &mut std::io::sink(),
            )
            .map_err(unreadable)?;
            self.start += skipped;
            if skipped != remaining {
                return Err(unreadable(std::io::ErrorKind::UnexpectedEof.into()));
            }
        }
        let need = READ_SIZE + 1 - self.bytes.len();
        self.input
            .by_ref()
            .take(need as u64)
            .read_to_end(&mut self.bytes)
            .map_err(unreadable)?;
        Ok(&self.bytes)
    }
}

impl Source {
    fn batch(&self, api: &Api, cursor: &Cursor, markdown: bool) -> Answer<Batch> {
        let start = cursor.byte;
        let bytes = match self {
            Self::Ranges { size, read, tail } => {
                let prefix = tail
                    .lock()
                    .unwrap()
                    .as_ref()
                    .filter(|t| t.start == start)
                    .map(|t| t.bytes.clone());
                let prefix = prefix.as_deref().unwrap_or_default();
                let offset = start as i64 + prefix.len() as i64;
                let combined;
                let bytes = if offset == *size {
                    prefix
                } else {
                    let part = read(api, offset, RANGE_LENGTH - prefix.len() as i64)?;
                    combined = part.bytes(offset, *size, prefix)?;
                    &combined
                };
                let batch = split(bytes, markdown, cursor);
                let mut tail = tail.lock().unwrap();
                if tail.as_ref().is_some_and(|t| t.start == start) {
                    *tail = Tail::after(&batch, start, bytes);
                }
                return Ok(batch);
            }
            Self::Attachment(bytes) => {
                return Ok(split(&bytes[start as usize..], markdown, cursor));
            }
            Self::Local(file) => {
                let mut file = file.lock().unwrap();
                file.seek(SeekFrom::Start(start)).map_err(unreadable)?;
                limited(&mut *file)?
            }
            Self::Upload {
                id,
                version,
                revision,
                digest,
                stream,
            } => {
                let mut forward = stream.as_ref().map(|s| s.lock().unwrap());
                if let Some(reader) = &mut forward
                    && start >= reader.start
                {
                    return Ok(split(reader.read(start)?, markdown, cursor));
                }
                let part = steps::version_content_in(
                    api,
                    id,
                    version.as_deref(),
                    start..start + READ_SIZE as u64 + 1,
                )?
                .ok_or_else(|| CallError::Unreadable(id.clone()))?;
                // Never stitch together two revisions or a partial and a full response.
                if part.revision != *revision || part.sha256 != *digest {
                    return Err(CallError::Unreadable(id.clone()));
                }
                if let Some(mut reader) = forward {
                    // Reopen a non-seekable response only to revisit an evicted prefix.
                    reader.start = part.from;
                    reader.input = part.bytes;
                    reader.bytes.clear();
                    return Ok(split(reader.read(start)?, markdown, cursor));
                }
                if !part.partial || part.from != start || (revision.is_none() && digest.is_none()) {
                    return Err(CallError::Unreadable(id.clone()));
                }
                limited(part.bytes)?
            }
        };
        Ok(split(&bytes, markdown, cursor))
    }
}

#[derive(Clone)]
pub struct Document {
    source: Arc<Source>,
    first: Arc<Batch>,
    code: Option<String>,
    markdown: bool,
}

impl Document {
    pub fn upload(
        api: &Api,
        id: &str,
        version: Option<&str>,
        expected: Option<i64>,
        markdown: bool,
    ) -> Answer<Self> {
        let part = steps::version_content_in(api, id, version, 0..READ_SIZE as u64 + 1)?;
        let Some(part) = part else {
            if expected.is_some() {
                return Err(CallError::Unreadable(id.to_owned()));
            }
            return Ok(Self::attachment(vec![], markdown));
        };
        if expected.is_some() && expected != part.revision {
            return Err(CallError::Unreadable(id.to_owned()));
        }
        let mut input = part.bytes;
        let bytes = limited(&mut input)?;
        let first = Arc::new(split(&bytes, markdown, &Cursor::default()));
        let stream = (!part.partial && first.next.is_some()).then(|| {
            Mutex::new(Stream {
                input,
                start: 0,
                bytes,
            })
        });
        Ok(Self {
            first,
            source: Arc::new(Source::Upload {
                id: id.to_owned(),
                version: version.map(str::to_owned),
                revision: part.revision,
                digest: part.sha256,
                stream,
            }),
            markdown,
            code: None,
        })
    }

    pub fn local(path: &Path, markdown: bool) -> Answer<Self> {
        let mut file = File::open(path).map_err(unreadable)?;
        let bytes = limited(&mut file)?;
        Ok(Self {
            first: Arc::new(split(&bytes, markdown, &Cursor::default())),
            source: Arc::new(Source::Local(Mutex::new(file))),
            markdown,
            code: None,
        })
    }

    pub fn ranged(
        first: AttachmentPart,
        markdown: bool,
        read: impl Fn(&Api, i64, i64) -> Answer<AttachmentPart> + Send + Sync + 'static,
    ) -> Answer<Self> {
        let size = first.size;
        let bytes = first.bytes(0, size, &[])?;
        let batch = split(&bytes, markdown, &Cursor::default());
        let tail = Tail::after(&batch, 0, &bytes);
        Ok(Self {
            first: Arc::new(batch),
            source: Arc::new(Source::Ranges {
                size,
                read: Box::new(read),
                tail: Mutex::new(tail),
            }),
            markdown,
            code: None,
        })
    }

    pub fn attachment(bytes: Vec<u8>, markdown: bool) -> Self {
        let first = Arc::new(split(&bytes, markdown, &Cursor::default()));
        let source = if first.next.is_some() { bytes } else { vec![] };
        Self {
            first,
            source: Arc::new(Source::Attachment(source)),
            markdown,
            code: None,
        }
    }

    pub fn with_code(mut self, language: String) -> Self {
        self.code = Some(language);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.first.blocks.is_empty()
    }

    pub fn view(&self, id: &'static str) -> impl IntoElement + use<> {
        Reader {
            id,
            document: self.clone(),
        }
    }
}

#[derive(IntoElement)]
struct Reader {
    id: &'static str,
    document: Document,
}

impl RenderOnce for Reader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = (self.id, Arc::as_ptr(&self.document.source) as usize);
        window.use_keyed_state(key, cx, |_, _| Viewport::open(self.document))
    }
}

struct Viewport {
    document: Document,
    list: ListState,
    windows: Vec<(usize, Cursor)>,
    cache: HashMap<usize, Arc<Batch>>,
    measured: HashSet<usize>,
    loading: Option<usize>,
    errors: HashMap<usize, CallError>,
    count: usize,
}

impl Viewport {
    fn open(document: Document) -> Self {
        let count = document.first.blocks.len();
        let mut windows = vec![(0, Cursor::default())];
        if let Some(next) = &document.first.next {
            windows.push((count, next.clone()));
        }
        let list = ListState::new(
            count + usize::from(document.first.next.is_some()),
            ListAlignment::Top,
            px(700.),
        );
        Self {
            list,
            windows,
            cache: HashMap::from([(0, document.first.clone())]),
            measured: HashSet::new(),
            loading: None,
            errors: HashMap::new(),
            count,
            document,
        }
    }

    fn load(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.loading.is_some() {
            return;
        }
        self.loading = Some(index);
        if self.document.markdown || self.document.code.is_some() {
            // TextView parses asynchronously. A row measured before that finishes
            // can bring the sentinel into view for just the first layout pass.
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let _ = view.update(cx, |this, cx| {
                    if this.measured.contains(&index) {
                        this.fetch(index, cx);
                    } else {
                        this.loading = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        } else {
            self.fetch(index, cx);
        }
    }

    fn fetch(&mut self, index: usize, cx: &mut Context<Self>) {
        let cursor = self.windows[index].1.clone();
        let source = self.document.source.clone();
        let markdown = self.document.markdown;
        cx.work(
            move |api| source.batch(&api, &cursor, markdown),
            move |this, answer, cx| {
                this.loading = None;
                match answer {
                    Err(error) => {
                        this.errors.insert(index, error);
                    }
                    Ok(batch) => this.remember(index, batch),
                }
                cx.notify();
            },
        );
    }

    fn remember(&mut self, index: usize, batch: Batch) {
        let first = self.windows[index].0;
        let len = batch.blocks.len();
        if first == self.count {
            self.count += len;
            if let Some(next) = &batch.next {
                self.windows.push((self.count, next.clone()));
            }
            self.list
                .splice(first..first + 1, len + usize::from(batch.next.is_some()));
        } else {
            self.list.remeasure_items(first..first + len);
        }
        // Evicting a window still being measured makes the list fetch it in a loop.
        self.cache
            .retain(|key, _| key.abs_diff(index) <= 1 || self.measured.contains(key));
        self.cache.insert(index, Arc::new(batch));
    }

    fn row(&mut self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let index = self.windows.partition_point(|(first, _)| *first <= row) - 1;
        self.measured.insert(index);
        let first = self.windows[index].0;
        let Some(batch) = self.cache.get(&index) else {
            if let Some(error) = self.errors.get(&index) {
                return failed(
                    error,
                    cx.listener(move |this, _, _, cx| {
                        this.errors.remove(&index);
                        cx.notify();
                    }),
                    cx,
                )
                .into_any_element();
            }
            self.load(index, cx);
            return div().h(px(48.)).child(waiting(cx)).into_any_element();
        };
        let Some(block) = batch.blocks.get(row - first) else {
            return div().into_any_element();
        };
        let body = if let Some(language) = &self.document.code {
            let code = super::fenced(block.text.trim_end(), language);
            super::markdown(("source", row), code, cx).into_any_element()
        } else if block.literal {
            let text = block
                .text
                .strip_suffix("\r\n")
                .or_else(|| block.text.strip_suffix('\n'))
                .unwrap_or(&block.text);
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(13.))
                .line_height(px(20.))
                .child(Prose::new(("plain", row), text.to_owned()))
                .into_any_element()
        } else {
            super::markdown(("text-view", row), block.text.clone(), cx).into_any_element()
        };
        div()
            .max_w(px(860.))
            .mx_auto()
            .px(px(24.))
            .when(row == 0, |el| el.pt(px(24.)))
            .when(!block.literal, |el| el.pb(px(12.)))
            .child(body)
            .named(format!("text-block-{row}"))
            .into_any_element()
    }
}

impl Render for Viewport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measured.clear();
        let view = cx.entity();
        div()
            .relative()
            .size_full()
            .child(
                list(self.list.clone(), move |row, _, cx| {
                    view.update(cx, |this, cx| this.row(row, cx))
                })
                .size_full(),
            )
            .vertical_scrollbar(&self.list)
            .named("text")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_reads_continue_after_the_last_byte_and_reject_mixed_responses() {
        use ows_client::{Client, testing};
        let (address, _) = testing::workspace(vec![]);
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        let data = "first paragraph\n\n".repeat(6000);
        let size = data.len() as i64;
        let first = AttachmentPart {
            offset: Some(0),
            size,
            content: STANDARD.encode(&data.as_bytes()[..RANGE_LENGTH as usize]),
        };
        let (sent, requested) = std::sync::mpsc::channel();
        let doc = Document::ranged(first, true, move |_, offset, length| {
            sent.send((offset, length)).unwrap();
            Ok(AttachmentPart {
                offset: Some(offset),
                size,
                content: STANDARD.encode(&data.as_bytes()[offset as usize..]),
            })
        })
        .unwrap();
        assert!(requested.try_recv().is_err());
        let next = doc.first.next.as_ref().unwrap();
        assert!(doc.source.batch(&api, next, true).unwrap().next.is_none());
        assert_eq!(requested.recv().unwrap(), (RANGE_LENGTH, next.byte as i64));
        let tail = || AttachmentPart {
            offset: Some(size - 1),
            size,
            content: STANDARD.encode(b"x"),
        };
        assert!(tail().bytes(size - 2, size, &[]).is_err());
        assert!(tail().bytes(size - 1, size + 1, &[]).is_err());
        assert!(tail().bytes(size - 1, size, &[]).is_ok());
    }

    #[test]
    fn a_retry_and_a_cold_read_preserve_the_forward_attachment_suffix() {
        use ows_client::{Client, testing};
        use std::sync::atomic::{AtomicBool, Ordering};
        let (address, _) = testing::workspace(vec![]);
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        let line = format!("{}\r\n", "x".repeat(16381));
        let text = format!("{}abc\u{1F30D}\r\n", line.repeat(4)).repeat(5);
        let data = text.clone().into_bytes();
        let size = data.len() as i64;
        let first = AttachmentPart {
            offset: Some(0),
            size,
            content: STANDARD.encode(&data[..RANGE_LENGTH as usize]),
        };
        let (sent, requested) = std::sync::mpsc::channel();
        let tried = AtomicBool::default();
        let doc = Document::ranged(first, false, move |_, offset, length| {
            if !tried.swap(true, Ordering::Relaxed) {
                return Err(CallError::Offline);
            }
            let end = size.min(offset + length);
            sent.send((offset, end)).unwrap();
            Ok(AttachmentPart {
                offset: Some(offset),
                size,
                content: STANDARD.encode(&data[offset as usize..end as usize]),
            })
        })
        .unwrap();
        let next = doc.first.next.as_ref().unwrap();
        assert!(doc.source.batch(&api, next, false).is_err());
        let mut received = RANGE_LENGTH;
        let mut result = String::default();
        for block in &doc.first.blocks {
            result.push_str(&block.text);
        }
        let mut at = doc.first.next.clone();
        while let Some(cursor) = at {
            if cursor.byte > next.byte {
                doc.source.batch(&api, &Cursor::default(), false).unwrap();
                assert_eq!(requested.try_recv().unwrap(), (0, RANGE_LENGTH));
            }
            let batch = doc.source.batch(&api, &cursor, false).unwrap();
            for block in batch.blocks {
                result.push_str(&block.text);
            }
            at = batch.next;
            if received < size {
                let (offset, end) = requested.try_recv().unwrap();
                assert_eq!(offset, received);
                received = end;
            }
        }
        assert_eq!(received, size);
        assert!(requested.try_recv().is_err());
        assert_eq!(result, text);
    }

    #[test]
    fn a_layout_spanning_three_windows_keeps_the_first_until_it_leaves_view() {
        use ows_client::{Client, testing};
        let (address, _) = testing::workspace(vec![]);
        let api = Api::with_cookie(&Client::default(), address, "", "en-US");
        let text = "# Report\n\nA paragraph.\n\n".repeat(12000);
        let mut view = Viewport::open(Document::attachment(text.into_bytes(), true));
        view.measured.extend([0, 1, 2]);
        for index in 1..=3 {
            let cursor = &view.windows[index].1;
            let batch = view.document.source.batch(&api, cursor, true).unwrap();
            view.remember(index, batch);
            if index == 2 {
                assert!(view.cache.contains_key(&0));
                view.measured.clear();
            }
        }
        assert!(!view.cache.contains_key(&0));
        assert_eq!(view.cache.len(), 2);
    }

    #[test]
    fn a_forward_only_response_keeps_only_the_unconsumed_tail_and_next_window() {
        let bytes = "abcdefghij".repeat(READ_SIZE / 2).into_bytes();
        let mut stream = Stream {
            input: Box::new(std::io::Cursor::new(bytes.clone())),
            start: 0,
            bytes: vec![],
        };
        for at in [0, READ_SIZE - 201, READ_SIZE * 3, bytes.len() - 3] {
            let end = bytes.len().min(at + READ_SIZE + 1);
            assert_eq!(stream.read(at as u64).unwrap(), &bytes[at..end]);
        }
    }
}
