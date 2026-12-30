//! The expressions an answer has to fit, as the owner of a form writes them: JavaScript's, checked the way
//! `assertSafeRegex` of the page checks them, and read as this program's own, which take no longer for a hard one.

use regex::Regex;

const LONGEST: usize = 200;
const HIGHEST: u32 = 100;
const VARIABLE_IN_BRANCH: u32 = 3;
const UNBOUNDED_UNANCHORED: u32 = 1;
const VARIABLE_UNANCHORED: u32 = 2;
const OVERLAPPING: u32 = 2;
const ALTERNATIONS: u32 = 8;
const ALTERNATING_GROUPS: u32 = 4;

/// What JavaScript takes for white space, inside of a class.
const SPACE: &str = "\\t\\n\\x0b\\x0c\\r\\x20\\xa0\\u{1680}\\u{2000}-\\u{200a}\\u{2028}\\u{2029}\\u{202f}\\u{205f}\\u{3000}\\u{feff}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// The page takes it for no expression, or for one that might take forever.
    Refused,
    /// The page can read it, and this program cannot: only the server knows whether an answer fits.
    Unknown,
}

/// Which letters an atom stands for.
#[derive(Clone)]
enum Letters {
    Any,
    Of(Box<Regex>),
}
impl Letters {
    fn of(source: &str) -> Self {
        translated(source).map_or(Self::Any, |found| Self::Of(Box::new(found)))
    }
    fn one(letter: char) -> Self {
        let source = regex::escape(&letter.to_string());
        Regex::new(&source).map_or(Self::Any, |found| Self::Of(Box::new(found)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Atom {
    None,
    Other,
    Wildcard,
}
#[derive(Clone, Copy, PartialEq)]
enum Many {
    Unbounded,
    Variable,
    Fixed,
}

/// A group while it is read, or the whole.
#[derive(Default)]
struct Frame {
    quantifier: bool,
    alternation: bool,
    unbounded: bool,
    pending: bool,
    pending_wildcard: bool,
    variables: u32,
    most_variables: u32,
    unbounds: u32,
    most_unbounds: u32,
    chain: u32,
    longest_chain: u32,
    before: Option<Letters>,
}

struct Reading {
    stack: Vec<Frame>,
    anchored: bool,
    /// The branch of the whole has something in it already.
    begun: bool,
    atom: Atom,
    letters: Letters,
    repeated: bool,
}
impl Reading {
    fn frame(&mut self) -> &mut Frame {
        self.stack.last_mut().expect("the whole stays")
    }
    fn is_root(&self) -> bool {
        self.stack.len() == 1
    }
    fn begin(&mut self) {
        if self.is_root() {
            self.begun = true;
        }
    }
    fn after(&mut self, atom: Atom, letters: Letters) {
        (self.atom, self.letters, self.repeated) = (atom, letters, false);
    }
    fn caps(&self) -> Result<(), Wrong> {
        let frame = self.stack.last().expect("the whole stays");
        let loose = self.is_root() && !self.anchored;
        let refused = frame.variables > VARIABLE_IN_BRANCH
            || frame.chain > OVERLAPPING
            || (loose && frame.unbounds > UNBOUNDED_UNANCHORED)
            || (loose && frame.variables > VARIABLE_UNANCHORED);
        if refused { Err(Wrong::Refused) } else { Ok(()) }
    }
    fn repeat(&mut self, many: Many) -> Result<(), Wrong> {
        let (atom, letters) = (self.atom, self.letters.clone());
        let frame = self.frame();
        frame.quantifier = true;
        match many {
            Many::Unbounded => {
                if frame.pending {
                    return Err(Wrong::Refused);
                }
                (frame.unbounded, frame.pending) = (true, true);
                frame.pending_wildcard |= atom == Atom::Wildcard;
                frame.variables += 1;
                frame.unbounds += 1;
                frame.chain += 1;
                frame.before = Some(letters);
            }
            Many::Variable => frame.variables += 1,
            Many::Fixed => {}
        }
        self.repeated = true;
        self.caps()
    }
    /// A letter that is there exactly once stands between two repetitions, unless the one before could be it too.
    fn apart(&mut self, letter: Option<char>) {
        let frame = self.frame();
        if !frame.pending_wildcard {
            frame.pending = false;
        }
        if let (Some(letter), Some(Letters::Of(before))) = (letter, &frame.before)
            && !before.is_match(&letter.to_string())
        {
            frame.chain = 0;
            frame.before = None;
        }
    }
}

fn repeats(letter: Option<&char>) -> bool {
    matches!(letter, Some('+' | '*' | '?' | '{'))
}
/// The letter that stands behind a backslash.
fn escaped(letter: char) -> Option<char> {
    match letter {
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        letter if "^$\\.*+?()[]{}|/-@#:,;=!~'`\" ".contains(letter) => Some(letter),
        _ => None,
    }
}
fn find(letters: &[char], from: usize, wanted: char) -> Option<usize> {
    let rest = letters.get(from..)?;
    Some(from + rest.iter().position(|letter| *letter == wanted)?)
}

/// Reads an expression that may be asked of answers.
pub fn read(pattern: &str) -> Result<Regex, Wrong> {
    check(pattern)?;
    translated(pattern)
}

fn check(pattern: &str) -> Result<(), Wrong> {
    let refused = Err(Wrong::Refused);
    let all: Vec<char> = pattern.chars().collect();
    if all.is_empty() || pattern.encode_utf16().count() > LONGEST {
        return refused;
    }
    let refers = all
        .windows(2)
        .any(|two| two[0] == '\\' && ('1'..='9').contains(&two[1]));
    let looks = ["(?<", "(?=", "(?!", "\\k<"];
    if refers || looks.iter().any(|looks| pattern.contains(looks)) {
        return refused;
    }
    let mut now = Reading {
        stack: vec![Frame::default()],
        anchored: false,
        begun: false,
        atom: Atom::None,
        letters: Letters::Any,
        repeated: false,
    };
    // Where a class began, and whether it is what it does not name.
    let mut class: Option<(usize, bool)> = None;
    let (mut alternations, mut groups) = (0, 0);
    let mut at = 0;
    while at < all.len() {
        let letter = all[at];
        if let Some((from, negated)) = class {
            match letter {
                '\\' => at += 1,
                ']' => {
                    class = None;
                    let source: String = all[from..=at].iter().collect();
                    let (atom, letters) = match negated {
                        true => (Atom::Wildcard, Letters::Any),
                        false => (Atom::Other, Letters::of(&source)),
                    };
                    now.after(atom, letters);
                }
                _ => {}
            }
            at += 1;
            continue;
        }
        match letter {
            '\\' => {
                let Some(next) = all.get(at + 1).copied() else {
                    return refused;
                };
                now.begin();
                let from = at;
                at += 1;
                let broad = "wWdDsSpP".contains(next);
                if matches!(next, 'p' | 'P') && all.get(at + 1) == Some(&'{') {
                    let Some(end) = find(&all, at + 2, '}') else {
                        return refused;
                    };
                    at = end;
                }
                let one = if broad { None } else { escaped(next) };
                if !broad && !repeats(all.get(at + 1)) {
                    now.apart(one);
                }
                let source: String = all[from..=at].iter().collect();
                let letters = match (broad, one) {
                    (true, _) => Letters::of(&source),
                    (false, Some(one)) => Letters::one(one),
                    (false, None) => Letters::Any,
                };
                now.after(Atom::Other, letters);
            }
            '[' => {
                now.begin();
                class = Some((at, all.get(at + 1) == Some(&'^')));
                now.repeated = false;
            }
            '(' => {
                now.begin();
                now.stack.push(Frame::default());
                if all.get(at + 1) == Some(&'?') {
                    // A name would need `(?<`, which was refused above, with what looks behind.
                    if all.get(at + 2) != Some(&':') {
                        return refused;
                    }
                    at += 2;
                }
                now.after(Atom::None, Letters::Any);
            }
            '|' => {
                alternations += 1;
                if alternations > ALTERNATIONS {
                    return refused;
                }
                let root = now.is_root();
                let frame = now.frame();
                if !frame.alternation {
                    frame.alternation = true;
                    groups += u32::from(!root);
                }
                frame.most_variables = frame.most_variables.max(frame.variables);
                frame.most_unbounds = frame.most_unbounds.max(frame.unbounds);
                frame.longest_chain = frame.longest_chain.max(frame.chain);
                (frame.variables, frame.unbounds, frame.chain) = (0, 0, 0);
                (frame.pending, frame.pending_wildcard) = (false, false);
                frame.before = None;
                if groups > ALTERNATING_GROUPS {
                    return refused;
                }
                if root {
                    (now.anchored, now.begun) = (false, false);
                }
                now.after(Atom::None, Letters::Any);
            }
            ')' => {
                if now.is_root() {
                    return refused;
                }
                let closed = now.stack.pop().expect("a group is open");
                let quantified = repeats(all.get(at + 1));
                let parent = now.frame();
                if (quantified && (closed.quantifier || closed.alternation))
                    || (parent.pending && closed.unbounded)
                {
                    return refused;
                }
                parent.quantifier |= quantified || closed.quantifier;
                parent.alternation |= closed.alternation;
                parent.unbounded |= closed.unbounded;
                parent.pending |= closed.pending;
                parent.pending_wildcard |= closed.pending_wildcard;
                parent.variables += closed.most_variables.max(closed.variables);
                parent.unbounds += closed.most_unbounds.max(closed.unbounds);
                let chain = closed.longest_chain.max(closed.chain);
                if chain > 0 {
                    parent.chain += chain;
                    parent.before = Some(match closed.before {
                        Some(before) if !closed.alternation => before,
                        _ => Letters::Any,
                    });
                }
                now.caps()?;
                let atom = match closed.pending_wildcard {
                    true => Atom::Wildcard,
                    false => Atom::Other,
                };
                now.after(atom, Letters::Any);
            }
            '+' | '*' => {
                if now.repeated || now.atom == Atom::None {
                    return refused;
                }
                now.repeat(Many::Unbounded)?;
            }
            // `a+?` takes as little as it can. What is said of it already cannot be said again.
            '?' if now.repeated => now.after(Atom::None, Letters::Any),
            '?' => {
                if now.atom == Atom::None {
                    return refused;
                }
                now.repeat(Many::Variable)?;
            }
            '{' => {
                if now.repeated || now.atom == Atom::None {
                    return refused;
                }
                let Some(end) = find(&all, at + 1, '}') else {
                    return refused;
                };
                let said: String = all[at + 1..end].iter().collect();
                let many = bounds(&said).ok_or(Wrong::Refused)?;
                now.repeat(many)?;
                at = end;
            }
            '^' => {
                if now.is_root() && !now.begun {
                    now.anchored = true;
                }
                now.after(Atom::None, Letters::Any);
            }
            '$' => now.after(Atom::None, Letters::Any),
            '.' => {
                now.begin();
                now.after(Atom::Wildcard, Letters::Any);
            }
            letter => {
                now.begin();
                if !repeats(all.get(at + 1)) {
                    now.apart(Some(letter));
                }
                now.after(Atom::Other, Letters::one(letter));
            }
        }
        at += 1;
    }
    if class.is_some() || !now.is_root() {
        return refused;
    }
    now.caps()
}

/// `{2}`, `{2,}` and `{2,5}`.
fn bounds(said: &str) -> Option<Many> {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (least, most) = match said.split_once(',') {
        Some((least, most)) => (least, Some(most)),
        None => (said, None),
    };
    if !digits(least) || most.is_some_and(|most| !most.is_empty() && !digits(most)) {
        return None;
    }
    let read = |text: &str| text.parse::<u32>().unwrap_or(u32::MAX);
    let least = read(least);
    if least > HIGHEST {
        return None;
    }
    match most {
        None => Some(Many::Fixed),
        Some("") => Some(Many::Unbounded),
        Some(most) => match read(most) {
            most if most > HIGHEST || most < least => None,
            most if most == least => Some(Many::Fixed),
            _ => Some(Many::Variable),
        },
    }
}

/// An expression of JavaScript with its flag `u`, in the words of this program's own.
fn translated(source: &str) -> Result<Regex, Wrong> {
    let all: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut in_class = false;
    let mut at = 0;
    while at < all.len() {
        let letter = all[at];
        at += 1;
        match letter {
            '\\' => {
                let next = all.get(at).copied().ok_or(Wrong::Refused)?;
                at += 1;
                match next {
                    'd' if in_class => out.push_str("0-9"),
                    'd' => out.push_str("[0-9]"),
                    'D' => out.push_str("[^0-9]"),
                    'w' if in_class => out.push_str("A-Za-z0-9_"),
                    'w' => out.push_str("[A-Za-z0-9_]"),
                    'W' => out.push_str("[^A-Za-z0-9_]"),
                    's' if in_class => out.push_str(SPACE),
                    's' => out.push_str(&format!("[{SPACE}]")),
                    'S' => out.push_str(&format!("[^{SPACE}]")),
                    'b' if in_class => out.push_str("\\x08"),
                    // An edge cannot be there twice.
                    'b' if repeats(all.get(at)) => return Err(Wrong::Refused),
                    'b' => out.push_str("(?-u:\\b)"),
                    'B' if !in_class => return Err(Wrong::Unknown),
                    'n' | 'r' | 't' | 'f' | 'v' => {
                        out.push('\\');
                        out.push(next);
                    }
                    '0' if !all.get(at).is_some_and(char::is_ascii_digit) => out.push_str("\\x00"),
                    'p' | 'P' => {
                        if all.get(at) != Some(&'{') {
                            return Err(Wrong::Refused);
                        }
                        let end = find(&all, at, '}').ok_or(Wrong::Refused)?;
                        out.push('\\');
                        out.push(next);
                        out.extend(&all[at..=end]);
                        at = end + 1;
                    }
                    'x' | 'u' => {
                        let count = if next == 'x' { 2 } else { 4 };
                        let (digits, end) = if next == 'u' && all.get(at) == Some(&'{') {
                            let end = find(&all, at, '}').ok_or(Wrong::Refused)?;
                            (&all[at + 1..end], end + 1)
                        } else {
                            let digits = all.get(at..at + count).ok_or(Wrong::Refused)?;
                            (digits, at + count)
                        };
                        let digits: String = digits.iter().collect();
                        let code = u32::from_str_radix(&digits, 16).map_err(|_| Wrong::Refused)?;
                        // Half of a letter, which a text of this program never has.
                        if (0xd800..0xe000).contains(&code) {
                            return Err(Wrong::Unknown);
                        }
                        out.push_str(&format!("\\x{{{code:x}}}"));
                        at = end;
                    }
                    'c' => return Err(Wrong::Unknown),
                    '-' if in_class => out.push_str("\\-"),
                    // JavaScript lets nothing else stand behind a backslash.
                    next if "^$\\.*+?()[]{}|/".contains(next) => {
                        out.push_str(&regex::escape(&next.to_string()));
                    }
                    _ => return Err(Wrong::Refused),
                }
            }
            '[' if !in_class => {
                in_class = true;
                out.push('[');
                if all.get(at) == Some(&'^') {
                    out.push('^');
                    at += 1;
                }
                // A class of nothing fits nothing, and one of everything but nothing fits all.
                if all.get(at) == Some(&']') {
                    return Err(Wrong::Unknown);
                }
            }
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            // What this program's classes mean something by.
            '[' | '&' | '~' if in_class => {
                out.push('\\');
                out.push(letter);
            }
            // `a-b` in a class, and a line at its beginning or its end that means itself.
            '-' if in_class => {
                let ends = out.ends_with('[') || out.ends_with("[^") || all.get(at) == Some(&']');
                let after_a_class = {
                    let two = at.checked_sub(3).map(|from| (all[from], all[from + 1]));
                    two.is_some_and(|(slash, kind)| slash == '\\' && "wWdDsS".contains(kind))
                };
                let before_a_class = all.get(at) == Some(&'\\')
                    && all
                        .get(at + 1)
                        .is_some_and(|kind| "wWdDsSpP".contains(*kind));
                if !ends && (after_a_class || before_a_class) {
                    return Err(Wrong::Refused);
                }
                out.push_str(if ends { "\\-" } else { "-" });
            }
            letter if in_class => out.push(letter),
            '.' => out.push_str("[^\\n\\r\\x{2028}\\x{2029}]"),
            ']' | '}' => return Err(Wrong::Refused),
            '{' => {
                let end = find(&all, at, '}').ok_or(Wrong::Refused)?;
                out.push('{');
                out.extend(&all[at..=end]);
                at = end + 1;
            }
            letter => out.push(letter),
        }
    }
    // What the page reads and this program does not is a difference of the two, unless it is plainly no expression.
    Regex::new(&out).map_err(|error| match error {
        regex::Error::Syntax(_) => Wrong::Refused,
        _ => Wrong::Unknown,
    })
}
