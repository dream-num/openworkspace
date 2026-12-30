//! What a page asks and what it is answered, as HTTP/1.1 on a line of this computer.

use std::{
    borrow::Cow,
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpStream,
    sync::mpsc::Receiver,
};

/// The longest line of a question's head, and the longest head.
const LINE: u64 = 64 * 1024;
const HEAD: usize = 256 * 1024;

pub(super) struct Question {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
impl Question {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut all = self.headers.iter();
        let (_, value) = all.find(|(key, _)| key.eq_ignore_ascii_case(name))?;
        Some(value)
    }
    /// The path without what is asked of it.
    pub fn plain(&self) -> &str {
        self.path.split('?').next().unwrap_or("/")
    }
    /// The parts of the plain path.
    pub fn parts(&self) -> Vec<&str> {
        self.plain().trim_start_matches('/').split('/').collect()
    }
    /// What is asked under this name.
    pub fn value(&self, name: &str) -> Option<String> {
        let (_, asked) = self.path.split_once('?')?;
        let mut all = url::form_urlencoded::parse(asked.as_bytes());
        all.find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    /// The next one on the line. None where the page ended it.
    pub fn read(line: &mut BufReader<TcpStream>) -> io::Result<Option<Self>> {
        let wrong = || io::Error::from(io::ErrorKind::InvalidData);
        let (mut text, mut length) = (String::new(), 0);
        let mut next = |line: &mut BufReader<TcpStream>, text: &mut String| {
            text.clear();
            let read = line.by_ref().take(LINE).read_line(text)?;
            length += read;
            if length > HEAD {
                Err(wrong())
            } else {
                Ok(read)
            }
        };
        if next(line, &mut text)? == 0 {
            return Ok(None);
        }
        let mut first = text.split_whitespace();
        let (Some(method), Some(path)) = (first.next(), first.next()) else {
            return Err(wrong());
        };
        // Two slashes would name another host.
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(wrong());
        }
        let mut asked = Self {
            method: method.to_owned(),
            path: path.to_owned(),
            headers: vec![],
            body: vec![],
        };
        while next(line, &mut text)? > 2 {
            let (key, value) = text.split_once(':').ok_or_else(wrong)?;
            let header = (key.trim().to_owned(), value.trim().to_owned());
            asked.headers.push(header);
        }
        if asked.header("Transfer-Encoding").is_some() {
            asked.read_chunks(line)?;
        } else if let Some(length) = asked.header("Content-Length") {
            asked.body.resize(length.parse().map_err(|_| wrong())?, 0);
            line.read_exact(&mut asked.body)?;
        }
        Ok(Some(asked))
    }
    fn read_chunks(&mut self, line: &mut BufReader<TcpStream>) -> io::Result<()> {
        let mut text = String::new();
        loop {
            text.clear();
            line.by_ref().take(LINE).read_line(&mut text)?;
            let length = text.trim().split(';').next().unwrap_or_default();
            let length = usize::from_str_radix(length, 16).map_err(io::Error::other)?;
            let from = self.body.len();
            self.body.resize(from + length, 0);
            line.read_exact(&mut self.body[from..])?;
            text.clear();
            line.by_ref().take(LINE).read_line(&mut text)?;
            if length == 0 {
                return Ok(());
            }
        }
    }
}

pub(super) struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Content,
}
pub(super) enum Content {
    Whole(Vec<u8>),
    /// It is handed on as it arrives.
    Comes(Receiver<Part>),
}
/// An answer on its way. What ends without `End` broke off.
pub(super) enum Part {
    Head(u16, Vec<(String, String)>),
    Bytes(Vec<u8>),
    End,
}

impl Reply {
    pub fn only(status: u16) -> Self {
        Self {
            status,
            headers: vec![("Cache-Control".into(), "no-store".into())],
            body: Content::Whole(vec![]),
        }
    }
    pub fn json(text: Vec<u8>) -> Self {
        let mut reply = Self::only(200);
        let kind = "application/json; charset=utf-8".to_owned();
        reply.headers.push(("Content-Type".into(), kind));
        reply.body = Content::Whole(text);
        reply
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut all = self.headers.iter();
        let (_, value) = all.find(|(key, _)| key.eq_ignore_ascii_case(name))?;
        Some(value)
    }
    pub fn set(&mut self, name: &str, value: &str) {
        self.headers
            .retain(|(key, _)| !key.eq_ignore_ascii_case(name));
        self.headers.push((name.to_owned(), value.to_owned()));
    }
    /// What it says, where that is here as a whole.
    pub fn whole(&self) -> &[u8] {
        match &self.body {
            Content::Whole(bytes) => bytes,
            Content::Comes(_) => &[],
        }
    }
    /// The entry page and the JSON the client reads need the content without its
    /// HTTP encoding. Leave the wire reply alone for the web view and for downloads.
    pub fn decoded(&self) -> Option<Cow<'_, [u8]>> {
        let Content::Whole(body) = &self.body else {
            return None;
        };
        let encoding = self.header("Content-Encoding").unwrap_or("identity");
        let reader: Box<dyn Read + '_> = match encoding.to_ascii_lowercase().as_str() {
            "identity" => return Some(Cow::Borrowed(body)),
            "gzip" => Box::new(flate2::read::MultiGzDecoder::new(body.as_slice())),
            "br" => Box::new(brotli_decompressor::Decompressor::new(
                body.as_slice(),
                super::PART,
            )),
            "deflate" => Box::new(flate2::read::ZlibDecoder::new(body.as_slice())),
            _ => return None,
        };
        let mut decoded = Vec::new();
        reader
            .take(super::LARGE as u64 + 1)
            .read_to_end(&mut decoded)
            .ok()?;
        (decoded.len() <= super::LARGE).then_some(Cow::Owned(decoded))
    }
    pub fn is_good(&self) -> bool {
        (200..300).contains(&self.status) && self.status != 206
    }

    /// Writes it. `next` hands out the parts of one that is still on its way, and says when it broke off.
    pub fn write(
        self,
        mut line: &TcpStream,
        head_only: bool,
        next: impl Fn(&Receiver<Part>) -> Option<Part>,
    ) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {} \r\n", self.status);
        for (key, value) in &self.headers {
            head += &format!("{key}: {value}\r\n");
        }
        // These have no body, and none may be told of.
        let bare = matches!(self.status, 204 | 304) || head_only;
        match self.body {
            Content::Whole(bytes) => {
                if !matches!(self.status, 204 | 304) {
                    head += &format!("Content-Length: {}\r\n", bytes.len());
                }
                line.write_all(format!("{head}\r\n").as_bytes())?;
                if !bare {
                    line.write_all(&bytes)?;
                }
            }
            Content::Comes(_) if bare => line.write_all(format!("{head}\r\n").as_bytes())?,
            Content::Comes(parts) => {
                line.write_all(format!("{head}Transfer-Encoding: chunked\r\n\r\n").as_bytes())?;
                loop {
                    match next(&parts) {
                        Some(Part::Bytes(bytes)) if !bytes.is_empty() => {
                            line.write_all(format!("{:x}\r\n", bytes.len()).as_bytes())?;
                            line.write_all(&bytes)?;
                            line.write_all(b"\r\n")?;
                        }
                        Some(Part::End) => break line.write_all(b"0\r\n\r\n")?,
                        Some(_) => {}
                        // The page sees that it broke off, as it would without us.
                        None => return Err(io::ErrorKind::ConnectionAborted.into()),
                    }
                }
            }
        }
        line.flush()
    }
}
