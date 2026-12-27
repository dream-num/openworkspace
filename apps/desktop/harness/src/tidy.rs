//! What a program says names places on this computer. They go out as they are seen from the folder it works in, or
//! from the person's home. Only a question names every other place as it is: who says yes has to know to what.

use std::path::{Path, PathBuf};

/// The folders by name, the longest first, each with what is said instead.
#[derive(Clone, Debug, Default)]
pub struct Tidy {
    places: Vec<Place>,
    /// Those of a question: the folder it works in and the home.
    asked: Vec<Place>,
}

#[derive(Clone, Debug)]
struct Place {
    name: String,
    word: String,
    /// The folder it works in: what lies in it is named without it.
    here: bool,
}

impl Tidy {
    pub fn new(folder: &Path, own: &Path, home: Option<PathBuf>) -> Self {
        let mut places = vec![];
        let mut add = |path: &Path, word: &str, here: bool| {
            let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
            for path in [path, real.as_path()] {
                let name = path.to_string_lossy();
                let name = name.strip_prefix(r"\\?\").unwrap_or(&name);
                if name.len() < 4 {
                    continue;
                }
                // A path on Windows is also written with the other slash, and with two in what is quoted.
                let slashed = name.replace('\\', "/");
                // As the address of a file, where the drive of Windows comes after a slash.
                let address = |name: &str| match name.starts_with('/') {
                    true => format!("file://{name}"),
                    false => format!("file:///{name}"),
                };
                for name in [
                    name.to_owned(),
                    name.replace('\\', r"\\"),
                    encoded(&slashed),
                    address(&slashed),
                    address(&encoded(&slashed)),
                    slashed,
                ] {
                    if !places.iter().any(|place: &Place| place.name == name) {
                        let word = word.to_owned();
                        places.push(Place { name, word, here });
                    }
                }
            }
        };
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        add(folder, &name, true);
        add(own, "…", false);
        // What the folder lies in says where on the computer it is, except in the home, where that is said from there.
        for (path, inside) in [(folder, folder.parent()), (own, own.parent())] {
            let at_home = home.as_ref().is_some_and(|home| path.starts_with(home));
            for above in inside
                .filter(|_| !at_home)
                .into_iter()
                .flat_map(Path::ancestors)
            {
                // Not `/tmp` or `D:\\` themselves, which are on every computer.
                if above.components().count() > 2 {
                    add(above, "…", false);
                }
            }
        }
        if let Some(home) = home {
            add(&home, "~", false);
        }
        places.sort_by_key(|place| std::cmp::Reverse(place.name.len()));
        // No address, and no name of a file in one: a command means something else by them.
        let mut asked: Vec<Place> = places
            .iter()
            .filter(|place| place.here || place.word == "~")
            .filter(|place| !place.name.starts_with("file:") && !place.name.contains('%'))
            .cloned()
            .collect();
        for place in asked.iter_mut().filter(|place| place.here) {
            place.word = format!("…/{}", place.word);
        }
        Self { places, asked }
    }

    /// What a person says yes or no to. The dots before the name of the folder stand for where that lies and for
    /// nothing else, so that it is no folder of the same name inside. `from_here` is for the names of files, which
    /// are read from the folder: what lies in it goes without it.
    pub fn question(&self, text: &str, from_here: bool) -> String {
        let begins = |before: char| before.is_whitespace() || "\"'`=(,<>|&;[{".contains(before);
        let ends = |after: char| after.is_whitespace() || "/\\\"'`),<>|&;:]}".contains(after);
        let mut said = String::with_capacity(text.len());
        let (mut rest, mut before) = (text, None);
        while let Some(first) = rest.chars().next() {
            let fits = |place: &&Place| {
                let after = rest.strip_prefix(place.name.as_str());
                after.is_some_and(|after| after.chars().next().is_none_or(ends))
            };
            let place = before
                .is_none_or(begins)
                .then(|| self.asked.iter().find(fits));
            let Some(place) = place.flatten() else {
                said.push(first);
                before = Some(first);
                rest = &rest[first.len_utf8()..];
                continue;
            };
            rest = &rest[place.name.len()..];
            before = place.name.chars().next_back();
            let inside = rest.trim_start_matches(['/', '\\']);
            if from_here && place.here && inside.len() < rest.len() && !inside.is_empty() {
                rest = inside;
            } else {
                said += &place.word;
            }
        }
        said
    }

    pub fn text(&self, text: &str) -> String {
        self.through(Stream::default(), text)
    }

    /// The same for what a program says to the person. A link to a file leads nowhere in the workspace, so the file is
    /// named instead.
    pub fn words(&self, text: &str) -> String {
        self.through(Stream::of_words(), text)
    }

    fn through(&self, mut stream: Stream, text: &str) -> String {
        let mut tidied = stream.push(self, text);
        tidied += &stream.end(self);
        tidied
    }

    /// A title, whose every word that is a path elsewhere keeps its last name alone.
    pub fn title(&self, text: &str, most: usize) -> String {
        let text = self.text(text);
        let mut said = String::with_capacity(text.len());
        for word in text.split_inclusive(char::is_whitespace) {
            let path = word.trim_start_matches(['"', '\'', '(', '=']);
            let mut letters = path.chars();
            let drive = letters
                .next()
                .is_some_and(|letter| letter.is_ascii_alphabetic())
                && letters.next() == Some(':')
                && matches!(letters.next(), Some('/' | '\\'));
            let names =
                path.trim_end_matches(|end: char| end.is_whitespace() || "/\\'\",;)".contains(end));
            match names.rfind(['/', '\\']) {
                Some(last) if drive || path.starts_with('/') && last > 0 => {
                    said += &word[..word.len() - path.len()];
                    said.push('…');
                    said += &path[last..];
                }
                _ => said += word,
            }
        }
        self.cut(&said, most)
    }

    /// The same, for what has a length.
    pub fn cut(&self, text: &str, most: usize) -> String {
        let text = self.text(text);
        if text.chars().count() <= most {
            return text;
        }
        let mut cut: String = text.chars().take(most - 1).collect();
        cut.push('…');
        cut
    }

    /// What stands for a link to a file of this computer: its name, and the lines where the link has them. Nothing, where
    /// it leads elsewhere.
    fn file(&self, label: &str, target: &str) -> Option<String> {
        let target = target.trim().trim_matches(['<', '>']);
        let plain = decoded(target);
        let path = plain.strip_prefix("file://");
        let at_place = path.is_some() || self.at(&plain).is_some();
        let (path, lines) = lines(path.unwrap_or(&plain));
        let scheme = path
            .find(':')
            .is_some_and(|at| at > 1 && !path[..at].contains(['/', '\\']));
        // One that begins in the folder is known by the line it names.
        let from_here = lines.is_some() && !scheme && path.contains('.');
        if !at_place && !from_here {
            return None;
        }
        let name = path.trim_end_matches(['/', '\\']);
        let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
        let label = self.text(label.trim().trim_matches('`'));
        let (called, own) = self::lines(&label);
        let lines = lines.or(own).map(|lines| format!(":{lines}"));
        let lines = lines.unwrap_or_default();
        let is_name = called == name || called.ends_with(&format!("/{name}"));
        Some(if name.is_empty() {
            label
        } else if is_name {
            format!("`{called}{lines}`")
        } else {
            format!("{label} (`{name}{lines}`)")
        })
    }

    /// The place that a text begins with: how much of the text it is, and what is said instead.
    fn at(&self, rest: &str) -> Option<(usize, &str)> {
        // Another folder whose name begins the same is another folder, in the home that both are in.
        let goes_on = |after: &str| {
            after.starts_with(|next: char| next.is_alphanumeric() || matches!(next, '-' | '_'))
        };
        let place = self.places.iter().find(|place| {
            let after = rest.strip_prefix(place.name.as_str());
            after.is_some_and(|after| !goes_on(after))
        })?;
        let after = &rest[place.name.len()..];
        let inside = after.trim_start_matches(['/', '\\']);
        if place.here
            && inside.len() < after.len()
            // The end of what is quoted is no name in the folder.
            && inside.starts_with(|next: char| !next.is_whitespace() && !matches!(next, '"' | '\''))
        {
            return Some((rest.len() - inside.len(), ""));
        }
        Some((place.name.len(), &place.word))
    }
}

/// A path as an address writes it.
fn encoded(path: &str) -> String {
    let mut said = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            said.push(byte.into());
        } else {
            said += &format!("%{byte:02X}");
        }
    }
    said
}
fn decoded(address: &str) -> String {
    let bytes = address.as_bytes();
    let (mut said, mut at) = (Vec::with_capacity(bytes.len()), 0);
    while at < bytes.len() {
        let code = address.get(at + 1..at + 3).filter(|_| bytes[at] == b'%');
        let code = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        said.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8(said).unwrap_or_else(|_| address.to_owned())
}

/// A path without the lines that are named behind it, as `#L8`, `#L8-L12`, `:8` or `:8:3`, and those lines.
fn lines(path: &str) -> (&str, Option<String>) {
    let number = |part: &str| {
        let part = part.trim_start_matches(['L', 'l']);
        let end = part.find(|letter: char| !letter.is_ascii_digit());
        let digits = &part[..end.unwrap_or(part.len())];
        (!digits.is_empty()).then(|| digits.to_owned())
    };
    let named = |part: &str| {
        let (first, last) = part.split_once('-').unwrap_or((part, ""));
        let first = number(first)?;
        Some(match number(last) {
            Some(last) => format!("{first}-{last}"),
            None => first,
        })
    };
    if let Some((path, part)) = path.split_once('#') {
        return (path, named(part));
    }
    let end = path
        .trim_end_matches(|letter: char| letter.is_ascii_digit() || matches!(letter, ':' | '-'));
    match path[end.len()..].strip_prefix(':') {
        Some(part) => (end, named(part)),
        None => (path, None),
    }
}

/// How long the words and the target of a link may be. What is longer goes on as it is.
const LINK: usize = 1_200;

/// A link at the beginning of a text.
enum Link<'a> {
    No,
    /// It may become one.
    Open,
    Whole {
        length: usize,
        label: &'a str,
        target: &'a str,
    },
}

fn link(rest: &str) -> Link<'_> {
    let inside = match rest.strip_prefix('!') {
        Some("") => return Link::Open,
        picture => picture.unwrap_or(rest).strip_prefix('['),
    };
    let Some(inside) = inside else {
        return Link::No;
    };
    let open = if rest.len() < LINK {
        Link::Open
    } else {
        Link::No
    };
    let Some(end) = inside.find([']', '[', '\n']) else {
        return open;
    };
    let after = &inside[end..];
    let Some(target) = after.strip_prefix("](") else {
        return if after == "]" { open } else { Link::No };
    };
    // What leads to a page needs no waiting for.
    if ["http", "mailto:", "#"]
        .iter()
        .any(|begins| target.starts_with(begins))
    {
        return Link::No;
    }
    let mut depth = 0;
    for (at, letter) in target.char_indices() {
        match letter {
            '\n' => return Link::No,
            '(' => depth += 1,
            ')' if depth == 0 => {
                return Link::Whole {
                    length: rest.len() - target.len() + at + 1,
                    label: &inside[..end],
                    target: &target[..at],
                };
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    open
}

/// A text that comes in pieces, whose end may be the beginning of a path or of a link.
#[derive(Default)]
pub struct Stream {
    held: String,
    /// Whether links are looked at: they are in what is said, and not in a command or a change.
    links: bool,
}

impl Stream {
    pub fn of_words() -> Self {
        Self {
            links: true,
            ..Self::default()
        }
    }

    pub fn push(&mut self, tidy: &Tidy, piece: &str) -> String {
        self.held += piece;
        self.pass(tidy, false)
    }

    /// What was held back.
    pub fn end(&mut self, tidy: &Tidy) -> String {
        self.pass(tidy, true)
    }

    /// Says what is known to be no beginning of something, or all of it at the end.
    fn pass(&mut self, tidy: &Tidy, is_end: bool) -> String {
        let longest = tidy.places.first().map_or(0, |place| place.name.len());
        let (mut out, mut from) = (String::new(), 0);
        while from < self.held.len() {
            let rest = &self.held[from..];
            match if self.links { link(rest) } else { Link::No } {
                Link::Open if !is_end => break,
                Link::Whole {
                    length,
                    label,
                    target,
                } => {
                    if let Some(name) = tidy.file(label, target) {
                        out += &name;
                        from += length;
                        continue;
                    }
                }
                _ => {}
            }
            let begins = |Place { name, .. }: &Place| {
                name.starts_with(rest)
                    || rest.len() <= name.len() + 2 && rest.starts_with(name.as_str())
            };
            // It may still become a path, or the name of a folder may go on.
            if !is_end && rest.len() <= longest + 2 && tidy.places.iter().any(begins) {
                break;
            }
            if let Some((length, word)) = tidy.at(rest) {
                out += word;
                from += length;
            } else {
                let next = rest.chars().next().expect("there is a rest");
                out.push(next);
                from += next.len_utf8();
            }
        }
        self.held.drain(..from);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tidy() -> Tidy {
        Tidy::new(
            Path::new("/people/ada/work/plan"),
            Path::new("/people/ada/Library/Open Workspace/agents/one"),
            Some("/people/ada".into()),
        )
    }

    #[test]
    fn a_path_is_said_from_the_folder_or_from_home() {
        let tidy = tidy();
        for (said, told) in [
            ("/people/ada/work/plan/src/main.rs", "src/main.rs"),
            ("in /people/ada/work/plan.", "in plan."),
            ("ls /people/ada/work/plan", "ls plan"),
            ("ls /people/ada/work/plan/ now", "ls plan/ now"),
            ("/people/ada/work/plan-b/x", "~/work/plan-b/x"),
            ("cat /people/ada/.ssh/id", "cat ~/.ssh/id"),
            ("/people/adam/x", "/people/adam/x"),
            ("/people/ada/Library/Open Workspace/agents/one/a", "…/a"),
            ("nothing", "nothing"),
        ] {
            assert_eq!(tidy.text(said), told, "{said}");
        }
        assert_eq!(tidy.cut("/people/ada/work/plan/abcdef", 4), "abc…");
    }

    #[test]
    fn a_folder_outside_of_home_does_not_say_where_it_lies() {
        let tidy = Tidy::new(
            Path::new("/Volumes/Customers/Rose/plan"),
            Path::new("/people/ada/own"),
            Some("/people/ada".into()),
        );
        assert_eq!(tidy.text("/Volumes/Customers/Rose/plan/a"), "a");
        assert_eq!(tidy.text("see /Volumes/Customers/Rose/b"), "see …/b");
        assert_eq!(
            tidy.text("see /Volumes/Customers/b, /Volumes"),
            "see …/b, /Volumes"
        );
    }

    #[test]
    fn a_question_hides_no_place_that_it_touches() {
        let outside = Tidy::new(
            Path::new("/Volumes/Customers/Rose/plan"),
            Path::new("/people/ada/own"),
            Some("/people/ada".into()),
        );
        for (asked, told) in [
            ("rm -rf /Volumes/Customers", "rm -rf /Volumes/Customers"),
            (
                "mv /Volumes/Customers/b /Volumes/Customers/Rose/b",
                "mv /Volumes/Customers/b /Volumes/Customers/Rose/b",
            ),
            (
                "cd sub && rm -rf /Volumes/Customers/Rose/plan",
                "cd sub && rm -rf …/plan",
            ),
            (
                "cp '/Volumes/Customers/Rose/plan/a' /Volumes/Customers/Rose/plan.old",
                "cp '…/plan/a' /Volumes/Customers/Rose/plan.old",
            ),
            (
                "tar -C /Volumes/Customers/Rose/plan/../.. -x",
                "tar -C …/plan/../.. -x",
            ),
            ("ls /people/ada/own/x", "ls ~/own/x"),
        ] {
            assert_eq!(outside.question(asked, false), told);
        }
        for (asked, told) in [
            ("cat /etc/hosts /people/ada", "cat /etc/hosts ~"),
            // Neither is the home of the person.
            ("rm -rf /backup/people/ada", "rm -rf /backup/people/ada"),
            ("rm -rf /people/ada.old", "rm -rf /people/ada.old"),
            (
                "scp a pear:/people/ada/work/plan/a",
                "scp a pear:/people/ada/work/plan/a",
            ),
            (
                "open file:///people/ada/work/plan/a",
                "open file:///people/ada/work/plan/a",
            ),
            ("make --into=/people/ada/work/plan", "make --into=…/plan"),
        ] {
            assert_eq!(tidy().question(asked, false), told);
        }
        // The name of a file is read from the folder.
        for (asked, told) in [
            (
                "/people/ada/work/plan/src/a.rs, /people/ada/work/plan/b",
                "src/a.rs, b",
            ),
            ("/people/ada/.zshrc", "~/.zshrc"),
            ("/etc/ssl/cert.pem", "/etc/ssl/cert.pem"),
        ] {
            assert_eq!(tidy().question(asked, true), told);
        }
    }

    #[test]
    fn a_title_keeps_the_last_name_of_a_path_elsewhere() {
        for (said, told) in [
            ("/etc/ssl/cert.pem", "…/cert.pem"),
            ("/usr/bin/git status '/opt/a/b/'", "…/git status '…/b/'"),
            (r"type D:\work\a.txt now", r"type …\a.txt now"),
            ("/people/ada/work/plan/src/a.rs", "src/a.rs"),
            ("ls ~/b /tmp and/or a/b/c", "ls ~/b /tmp and/or a/b/c"),
        ] {
            assert_eq!(tidy().title(said, 300), told, "{said}");
        }
    }

    #[test]
    fn a_path_that_comes_in_pieces_never_shows() {
        let tidy = tidy();
        let text =
            "Read /people/ada/work/plan/a.txt, /people/ada/b and 你好 /people/ad. Done /people/ada";
        for size in 1..text.chars().count() {
            let mut stream = Stream::default();
            let chars: Vec<char> = text.chars().collect();
            let mut said = String::new();
            for piece in chars.chunks(size) {
                said += &stream.push(&tidy, &piece.iter().collect::<String>());
                assert!(!said.contains("/people/ada"), "{said}");
            }
            said += &stream.end(&tidy);
            assert_eq!(said, "Read a.txt, ~/b and 你好 /people/ad. Done ~");
        }
    }

    #[test]
    fn a_link_to_a_file_is_the_name_of_that_file() {
        let tidy = tidy();
        for (said, told) in [
            (
                "in [total.js](file:///people/ada/work/plan/src/total.js#L8).",
                "in `total.js:8`.",
            ),
            (
                "[src/total.js](file:///people/ada/work/plan/src/total.js#L8-L12)",
                "`src/total.js:8-12`",
            ),
            (
                "[`total.js:8`](/people/ada/work/plan/src/total.js:8)",
                "`total.js:8`",
            ),
            ("[the sum](src/total.js:8)", "the sum (`total.js:8`)"),
            (
                "[my notes](file:///people/ada/My%20notes/a%20b.md)",
                "my notes (`a b.md`)",
            ),
            (
                "![plan](file:///people/ada/work/plan/a(1).png)",
                "plan (`a(1).png`)",
            ),
            (
                "[the folder](file:///people/ada/work/plan/)",
                "the folder (`plan`)",
            ),
            ("see file:///people/ada/work/plan/src/a.js", "see src/a.js"),
            (
                "- [ ] one\n- [x] two [1] a[0](b)",
                "- [ ] one\n- [x] two [1] a[0](b)",
            ),
            (
                "[page](https://example.com/a:8) [here](#/file/1)",
                "[page](https://example.com/a:8) [here](#/file/1)",
            ),
            (
                "[a](workspace:file/1) [b](/d/1) [c](",
                "[a](workspace:file/1) [b](/d/1) [c](",
            ),
            ("[call](tel:112)", "[call](tel:112)"),
        ] {
            assert_eq!(tidy.words(said), told, "{said}");
            let chars: Vec<char> = said.chars().collect();
            for size in 1..chars.len() {
                let mut stream = Stream::of_words();
                let pieces = chars
                    .chunks(size)
                    .map(|piece| piece.iter().collect::<String>());
                let mut pieces: String = pieces.map(|piece| stream.push(&tidy, &piece)).collect();
                pieces += &stream.end(&tidy);
                assert_eq!(pieces, told, "in pieces of {size}");
            }
        }
        // A person says yes to what a change holds, so there it stands as it is.
        let change = "+[a](file://src/a.js)";
        assert_eq!(tidy.text(change), change);
    }

    #[test]
    fn a_path_of_windows_is_known_in_every_writing() {
        let tidy = Tidy::new(
            Path::new(r"C:\people\ada\plan"),
            Path::new(r"C:\people\ada\AppData\one"),
            Some(r"C:\people\ada".into()),
        );
        assert_eq!(tidy.text(r"C:\people\ada\plan\a.txt"), "a.txt");
        assert_eq!(tidy.text(r"C:\\people\\ada\\plan\\a.txt"), "a.txt");
        assert_eq!(tidy.text("C:/people/ada/x"), "~/x");
        assert_eq!(tidy.text("file:///C:/people/ada/x"), "~/x");
        let link = "[a.txt](file:///C:/people/ada/plan/b/a.txt#L3)";
        assert_eq!(tidy.words(link), "`a.txt:3`");
    }
}
