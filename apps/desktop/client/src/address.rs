//! The address of a workspace as a person types it: a domain or an IP address, with or without scheme and port.

use serde::{Deserialize, Serialize};
use std::fmt;
use url::{Host, Url};

/// The port of a workspace somebody started on a computer in the office, `npx openworkspace.io start`.
const OFFICE: u16 = 3010;
/// What stands around an address in a message, besides spaces.
const AROUND: &str = "\"'`<>(){}|,;";

/// The origin of a workspace. Nothing but scheme, host and port is kept of what was typed.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "String", try_from = "String")]
pub struct Address {
    origin: Url,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    Empty,
    Invalid,
}

impl Address {
    /// Reads what a person typed or pasted. Without a scheme it is HTTPS, and HTTP only for this computer.
    pub fn parse(typed: &str) -> Result<Self, AddressError> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Err(AddressError::Empty);
        }
        if typed.contains("://") {
            return Self::of(Url::parse(typed).map_err(|_| AddressError::Invalid)?);
        }
        let address =
            Self::of(Url::parse(&format!("https://{typed}")).map_err(|_| AddressError::Invalid)?)?;
        Ok(if address.is_this_computer() {
            address.unencrypted()
        } else {
            address
        })
    }

    /// Finds the address in what a person typed or pasted, such as a line of a message: words, quotes and marks around it
    /// are left out, and what an input method or a slip of the finger makes of a colon, a dot and the slashes is put
    /// right. A name is never corrected: with a slip in it nobody is led to another place than the one they see.
    pub fn in_text(text: &str) -> Result<Self, AddressError> {
        let plain: String = text.chars().filter_map(narrow).collect();
        let words = plain.split(|mark: char| mark.is_whitespace() || AROUND.contains(mark));
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        if words.is_empty() {
            return Err(AddressError::Empty);
        }
        let found = words.iter().filter_map(|word| in_word(word));
        // The first of those that look most like one.
        let best = found.rev().max_by_key(|(sure, _)| *sure);
        // A name of one word is an address only where nothing else was said.
        best.filter(|(sure, _)| *sure > Sure::Word || words.len() == 1)
            .map(|(_, address)| address)
            .ok_or(AddressError::Invalid)
    }

    fn of(url: Url) -> Result<Self, AddressError> {
        let named = !url.username().is_empty() || url.password().is_some();
        if !matches!(url.scheme(), "https" | "http") || named || url.host().is_none() {
            return Err(AddressError::Invalid);
        }
        let mut origin = url;
        origin.set_path("/");
        origin.set_query(None);
        origin.set_fragment(None);
        Ok(Self { origin })
    }

    /// Whether nothing in between can read along: TLS, or this computer.
    pub fn is_private(&self) -> bool {
        self.origin.scheme() == "https" || self.is_this_computer()
    }

    pub fn is_this_computer(&self) -> bool {
        match self.origin.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
    }

    /// The same host without encryption, for a person who was told and chose so. A port that was typed is kept.
    pub fn unencrypted(&self) -> Self {
        let mut origin = self.origin.clone();
        let _ = origin.set_scheme("http");
        Self { origin }
    }

    /// Where else a workspace may be on this computer or in the same network, for someone who wrote no port: the port it
    /// has when nobody chose another. What is encrypted comes first.
    pub fn nearby(&self) -> Vec<Self> {
        let near = match self.origin.host() {
            Some(Host::Ipv4(ip)) => {
                let [one, two, ..] = ip.octets();
                // The last is for networks between computers, such as Tailscale's.
                ip.is_private() || ip.is_loopback() || (one == 100 && two & 0xc0 == 64)
            }
            _ => self.is_this_computer(),
        };
        if !near || self.origin.port().is_some() {
            return vec![];
        }
        let at = |scheme: &str, port: Option<u16>| {
            let mut origin = self.origin.clone();
            let _ = origin.set_scheme(scheme);
            let _ = origin.set_port(port);
            Self { origin }
        };
        let mut all = vec![at("http", Some(OFFICE))];
        if self.origin.scheme() == "https" {
            all.insert(0, at("https", Some(OFFICE)));
            all.push(at("http", None));
        }
        all
    }

    /// The host and port to show, without the scheme.
    pub fn name(&self) -> String {
        let host = self.origin.host_str().unwrap_or_default();
        match self.origin.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }

    pub fn host(&self) -> &str {
        self.origin.host_str().unwrap_or_default()
    }

    /// `path` begins with a slash.
    pub fn at(&self, path: &str) -> String {
        format!("{self}{path}")
    }
}

/// How much a word looks like an address.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sure {
    Word,
    Port,
    Dots,
    Scheme,
}

/// A character as an address has it. A Chinese or Japanese input method gives wide letters and marks of its own.
fn narrow(mark: char) -> Option<char> {
    Some(match mark {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(mark) - 0xfee0)?,
        '\u{3002}' | '\u{ff61}' => '.',
        '\\' => '/',
        // Brackets, quotes and the comma between the parts of a list.
        '\u{3001}' | '\u{3008}'..='\u{3011}' | '\u{2018}'..='\u{201f}' => ' ',
        // Nothing is to be seen of these.
        '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' => return None,
        _ => mark,
    })
}

fn in_word(word: &str) -> Option<(Sure, Address)> {
    let (scheme, rest) = match scheme(word) {
        Some((scheme, rest)) => (Some(scheme), rest),
        // `address:work.example.com`, but not `work:3010`.
        None => match word.split_once(':') {
            Some((name, rest))
                if !name.contains(['.', '['])
                    && !rest
                        .starts_with(|mark: char| mark.is_ascii_digit() && !rest.contains('.')) =>
            {
                (None, rest)
            }
            _ => (None, word),
        },
    };
    let rest = rest.trim_matches(|mark: char| ".:!?*~_-/".contains(mark));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = without_words(&rest[..end]);
    // A number alone would be read as an IP address.
    if host.chars().all(|mark| mark.is_ascii_digit()) {
        return None;
    }
    let address = match scheme {
        Some(scheme) => Address::parse(&format!("{scheme}://{host}")),
        None => Address::parse(host),
    };
    let sure = match scheme {
        Some(_) => Sure::Scheme,
        None if host.contains(['.', '[']) || host == "localhost" => Sure::Dots,
        None if host.contains(':') => Sure::Port,
        None => Sure::Word,
    };
    Some((sure, address.ok()?))
}

/// The scheme in a word and what follows it, also where a colon or a slash was forgotten or doubled.
fn scheme(word: &str) -> Option<(&'static str, &str)> {
    let lower = word.to_ascii_lowercase();
    lower.match_indices("http").find_map(|(at, _)| {
        let apart = |mark: char| !mark.is_ascii_alphanumeric() && !".-/".contains(mark);
        if !lower[..at].chars().next_back().is_none_or(apart) {
            return None;
        }
        let rest = &word[at + 4..];
        let (scheme, rest) = match rest.strip_prefix(['s', 'S']) {
            Some(rest) => ("https", rest),
            None => ("http", rest),
        };
        let after = rest.trim_start_matches([':', '/']);
        (after.len() < rest.len()).then_some((scheme, after))
    })
}

/// A host without the words of another script that stand against it: Chinese has no spaces between words.
fn without_words(host: &str) -> &str {
    let is_latin = |mark: char| mark.is_ascii_alphanumeric();
    let mut marks = host.char_indices().peekable();
    let (mut begin, mut end) = (0, host.len());
    while let Some((_, mark)) = marks.next() {
        let Some(&(at, next)) = marks.peek() else {
            break;
        };
        if !mark.is_ascii() && is_latin(next) && host[at..].contains('.') {
            (begin, end) = (at, host.len());
        } else if is_latin(mark) && !next.is_ascii() && host[begin..at].contains('.') {
            end = at;
            break;
        }
    }
    &host[begin..end]
}

impl From<Address> for String {
    fn from(address: Address) -> Self {
        address.to_string()
    }
}
impl TryFrom<String> for Address {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).map_err(|_| "no address of a workspace")
    }
}

impl fmt::Display for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.origin.as_str().trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_domain_or_an_ip_address_with_or_without_a_port() {
        for (typed, origin) in [
            ("work.example.com", "https://work.example.com"),
            ("  Work.Example.com/  ", "https://work.example.com"),
            ("192.168.20.7:4999", "https://192.168.20.7:4999"),
            ("http://192.168.20.7:4999", "http://192.168.20.7:4999"),
            ("[2001:db8::7]:8443", "https://[2001:db8::7]:8443"),
            (
                "https://work.example.com/#/file/abc?view=1",
                "https://work.example.com",
            ),
            ("localhost:3010", "http://localhost:3010"),
            ("127.0.0.1:3010", "http://127.0.0.1:3010"),
            ("[::1]:3010", "http://[::1]:3010"),
        ] {
            assert_eq!(
                Address::parse(typed)
                    .map(|found| found.to_string())
                    .as_deref(),
                Ok(origin),
                "{typed}"
            );
        }
        assert_eq!(Address::parse("  "), Err(AddressError::Empty));
        for typed in [
            "ftp://work.example.com",
            "https://ada@work.example.com",
            "two words",
            "https://",
            "work.example.com:99999",
        ] {
            assert_eq!(Address::parse(typed), Err(AddressError::Invalid), "{typed}");
        }
    }

    #[test]
    fn an_address_is_found_in_what_was_pasted() {
        for (pasted, origin) in [
            ("work.example.com", "https://work.example.com"),
            ("\"work.example.com\"", "https://work.example.com"),
            ("work.example.com, thanks!", "https://work.example.com"),
            ("work.example.com \u{3002}", "https://work.example.com"),
            (
                "Our address is work.example.com.",
                "https://work.example.com",
            ),
            ("Address: work.example.com", "https://work.example.com"),
            ("address:work.example.com", "https://work.example.com"),
            (
                "\u{5730}\u{5740}\u{ff1a}https://work.example.com/#/drive",
                "https://work.example.com",
            ),
            (
                "\u{8bf7}\u{6253}\u{5f00}https://work.example.com\u{767b}\u{5f55}",
                "https://work.example.com",
            ),
            (
                "\u{8bf7}\u{6253}\u{5f00}work.example.com\u{767b}\u{5f55}",
                "https://work.example.com",
            ),
            ("<https://work.example.com/>", "https://work.example.com"),
            (
                "[Work](https://work.example.com)",
                "https://work.example.com",
            ),
            ("192.168.1.20\u{ff1a}3010", "https://192.168.1.20:3010"),
            ("work\u{3002}example\u{3002}com", "https://work.example.com"),
            (
                "\u{ff57}\u{ff4f}\u{ff52}\u{ff4b}.example.com",
                "https://work.example.com",
            ),
            // A slash or a colon that was forgotten, which would name the computer `https`.
            ("https:/work.example.com", "https://work.example.com"),
            ("https//work.example.com", "https://work.example.com"),
            ("http//192.168.1.20:3010", "http://192.168.1.20:3010"),
            ("HTTP:\\\\192.168.1.20:3010", "http://192.168.1.20:3010"),
            // A name that begins like a scheme is none.
            ("https.example.com", "https://https.example.com"),
            ("intranet", "https://intranet"),
            ("intranet:8443", "https://intranet:8443"),
            ("localhost:3010", "http://localhost:3010"),
            ("[2001:db8::7]:8443", "https://[2001:db8::7]:8443"),
            // A name in another script is whole.
            (
                "https://\u{4f8b}\u{5b50}.\u{516c}\u{53f8}",
                "https://xn--fsqu00a.xn--55qx5d",
            ),
            // Of several the one that says that it is an address.
            (
                "Write to ada@example.com or see notes.txt and http://192.168.1.20:3010",
                "http://192.168.1.20:3010",
            ),
        ] {
            let found = Address::in_text(pasted).map(|found| found.to_string());
            assert_eq!(found.as_deref(), Ok(origin), "{pasted}");
        }
        assert_eq!(
            Address::in_text(" \u{3000}\u{200b}"),
            Err(AddressError::Empty)
        );
        for pasted in ["two words", "12345", "ada@example.com", "https://"] {
            assert_eq!(
                Address::in_text(pasted),
                Err(AddressError::Invalid),
                "{pasted}"
            );
        }
    }

    #[test]
    fn a_workspace_in_the_office_is_looked_for_at_its_usual_port_too() {
        let nearby = |typed| -> Vec<String> {
            let address = Address::parse(typed).unwrap();
            address.nearby().iter().map(Address::to_string).collect()
        };
        assert_eq!(
            nearby("192.168.1.20"),
            [
                "https://192.168.1.20:3010",
                "http://192.168.1.20:3010",
                "http://192.168.1.20"
            ]
        );
        assert_eq!(nearby("http://10.0.0.7"), ["http://10.0.0.7:3010"]);
        assert_eq!(nearby("localhost"), ["http://localhost:3010"]);
        assert_eq!(nearby("100.64.0.9").len(), 3);
        for other in ["192.168.1.20:8443", "work.example.com", "8.8.8.8"] {
            assert_eq!(nearby(other), [""; 0], "{other}");
        }
    }

    #[test]
    fn only_tls_and_this_computer_are_private() {
        let private = |typed| Address::parse(typed).unwrap().is_private();
        assert!(
            private("work.example.com") && private("localhost:3010") && private("http://127.0.0.1")
        );
        assert!(!private("http://192.168.20.7") && !private("http://localhost.example.com"));
        let plain = Address::parse("192.168.20.7:4999").unwrap().unencrypted();
        assert_eq!(
            (plain.to_string().as_str(), plain.name().as_str()),
            ("http://192.168.20.7:4999", "192.168.20.7:4999")
        );
    }
}
