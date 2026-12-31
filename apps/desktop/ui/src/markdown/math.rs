//! Formulas in an answer. The page has Temml make MathML of them (`platform/client-core/src/markdown/Formula.tsx`). Here the part of
//! LaTeX that answers are written in is read, and `math::set` sets it. What it does not know stays the text it is.

mod set;

pub use set::Math;

/// How far each part stands from the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Plain,
    /// A name or a sign that works on what follows it: `sin`, a sum.
    Operator,
    Binary,
    Relation,
    Open,
    Close,
    Comma,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letters {
    Slanted,
    Upright,
    Bold,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Bar,
    Hat,
    Tilde,
    Arrow,
    Dot,
    Dots,
    Brace,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sides {
    Middle,
    Left,
    /// A column that ends at a sign, and then one that begins there.
    Turns,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Row(Vec<Node>),
    Sign(String, Class, Letters),
    /// A sum or an integral. It is larger in a formula of its own.
    Large(char),
    Space(f32),
    Fraction {
        over: Box<Node>,
        under: Box<Node>,
        line: bool,
    },
    Root {
        degree: Option<Box<Node>>,
        of: Box<Node>,
    },
    Script {
        base: Box<Node>,
        below: Option<Box<Node>>,
        above: Option<Box<Node>>,
        /// Whether they stand under and over it, where there is room for that.
        limits: bool,
    },
    /// With a line around it.
    Boxed(Box<Node>),
    /// Between two signs as high as what they hold. A dot is none.
    Fence(char, Box<Node>, char),
    /// One such sign alone, and how high it is.
    Tall(char, f32),
    Grid {
        rows: Vec<Vec<Node>>,
        sides: Sides,
        /// The columns that a line stands before.
        lines: Vec<usize>,
    },
    Marked {
        of: Box<Node>,
        mark: Mark,
        above: bool,
        /// Over all of it, and not over one letter.
        wide: bool,
    },
}

const GREEK: &str = "alpha beta gamma delta varepsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho \
    varsigma sigma tau upsilon varphi chi psi omega";
const NAMES: &str =
    "sin cos tan cot sec csc sinh cosh tanh arcsin arccos arctan log ln lg exp arg deg dim hom ker";
/// What is said of them stands under them.
const LIMITS: &str = "lim max min sup inf det gcd Pr limsup liminf argmax argmin";
const PLAIN: &[(&str, char)] = &[
    ("epsilon", '\u{3f5}'),
    ("vartheta", '\u{3d1}'),
    ("phi", '\u{3d5}'),
    ("varpi", '\u{3d6}'),
    ("varrho", '\u{3f1}'),
    ("ell", 'ℓ'),
    ("hbar", 'ℏ'),
    ("Re", 'ℜ'),
    ("Im", 'ℑ'),
    ("aleph", 'ℵ'),
    ("infty", '∞'),
    ("partial", '∂'),
    ("nabla", '∇'),
    ("forall", '∀'),
    ("exists", '∃'),
    ("nexists", '∄'),
    ("emptyset", '∅'),
    ("varnothing", '∅'),
    ("neg", '¬'),
    ("lnot", '¬'),
    ("angle", '∠'),
    ("triangle", '△'),
    ("square", '□'),
    ("blacksquare", '■'),
    ("checkmark", '✓'),
    ("degree", '°'),
    ("prime", '′'),
    ("ldots", '…'),
    ("dots", '…'),
    ("dotsc", '…'),
    ("cdots", '⋯'),
    ("dotsb", '⋯'),
    ("vdots", '⋮'),
    ("ddots", '⋱'),
    ("top", '⊤'),
    ("bot", '⊥'),
    ("%", '%'),
    ("$", '$'),
    ("#", '#'),
    ("&", '&'),
    ("_", '_'),
];
const BINARY: &[(&str, char)] = &[
    ("times", '×'),
    ("div", '÷'),
    ("cdot", '⋅'),
    ("pm", '±'),
    ("mp", '∓'),
    ("ast", '∗'),
    ("star", '⋆'),
    ("circ", '∘'),
    ("bullet", '∙'),
    ("cup", '∪'),
    ("cap", '∩'),
    ("setminus", '∖'),
    ("wedge", '∧'),
    ("land", '∧'),
    ("vee", '∨'),
    ("lor", '∨'),
    ("oplus", '⊕'),
    ("ominus", '⊖'),
    ("otimes", '⊗'),
    ("odot", '⊙'),
];
const RELATIONS: &[(&str, char)] = &[
    ("le", '≤'),
    ("leq", '≤'),
    ("leqslant", '⩽'),
    ("ge", '≥'),
    ("geq", '≥'),
    ("geqslant", '⩾'),
    ("lt", '<'),
    ("gt", '>'),
    ("ne", '≠'),
    ("neq", '≠'),
    ("equiv", '≡'),
    ("approx", '≈'),
    ("sim", '∼'),
    ("simeq", '≃'),
    ("cong", '≅'),
    ("propto", '∝'),
    ("ll", '≪'),
    ("gg", '≫'),
    ("in", '∈'),
    ("notin", '∉'),
    ("ni", '∋'),
    ("subset", '⊂'),
    ("subseteq", '⊆'),
    ("supset", '⊃'),
    ("supseteq", '⊇'),
    ("perp", '⊥'),
    ("parallel", '∥'),
    ("mid", '∣'),
    ("nmid", '∤'),
    ("models", '⊨'),
    ("vdash", '⊢'),
    ("doteq", '≐'),
    ("triangleq", '≜'),
    ("coloneqq", '≔'),
    ("to", '→'),
    ("rightarrow", '→'),
    ("leftarrow", '←'),
    ("gets", '←'),
    ("leftrightarrow", '↔'),
    ("uparrow", '↑'),
    ("downarrow", '↓'),
    ("Rightarrow", '⇒'),
    ("Leftarrow", '⇐'),
    ("Leftrightarrow", '⇔'),
    ("implies", '⟹'),
    ("impliedby", '⟸'),
    ("iff", '⟺'),
    ("longrightarrow", '⟶'),
    ("mapsto", '↦'),
    ("hookrightarrow", '↪'),
    ("nearrow", '↗'),
    ("searrow", '↘'),
    ("because", '∵'),
    ("therefore", '∴'),
];
const LARGE: &[(&str, char)] = &[
    ("sum", '∑'),
    ("prod", '∏'),
    ("coprod", '∐'),
    ("int", '∫'),
    ("iint", '∬'),
    ("iiint", '∭'),
    ("oint", '∮'),
    ("bigcup", '⋃'),
    ("bigcap", '⋂'),
    ("bigoplus", '⨁'),
    ("bigotimes", '⨂'),
    ("bigwedge", '⋀'),
    ("bigvee", '⋁'),
];
const FENCES: &[(&str, char)] = &[
    ("langle", '⟨'),
    ("rangle", '⟩'),
    ("lfloor", '⌊'),
    ("rfloor", '⌋'),
    ("lceil", '⌈'),
    ("rceil", '⌉'),
    ("lvert", '|'),
    ("rvert", '|'),
    ("vert", '|'),
    ("lVert", '‖'),
    ("rVert", '‖'),
    ("Vert", '‖'),
    ("lbrace", '{'),
    ("rbrace", '}'),
    ("lbrack", '['),
    ("rbrack", ']'),
    ("{", '{'),
    ("}", '}'),
    ("|", '‖'),
];
const MARKS: &[(&str, Mark, bool, bool)] = &[
    ("bar", Mark::Bar, true, false),
    ("overline", Mark::Bar, true, true),
    ("underline", Mark::Bar, false, true),
    ("hat", Mark::Hat, true, false),
    ("widehat", Mark::Hat, true, true),
    ("tilde", Mark::Tilde, true, false),
    ("widetilde", Mark::Tilde, true, true),
    ("vec", Mark::Arrow, true, false),
    ("overrightarrow", Mark::Arrow, true, true),
    ("dot", Mark::Dot, true, false),
    ("ddot", Mark::Dots, true, false),
    ("overbrace", Mark::Brace, true, true),
    ("underbrace", Mark::Brace, false, true),
];

fn listed(all: &[(&str, char)], name: &str) -> Option<char> {
    all.iter()
        .find(|(one, _)| *one == name)
        .map(|(_, sign)| *sign)
}
/// The Greek letters stand in Unicode in the order of their names. There is no capital for the sigma that ends a word.
fn greek(name: &str) -> Option<(char, Letters)> {
    let small = |name: &str| GREEK.split_whitespace().position(|one| one == name);
    if let Some(at) = small(name) {
        return Some((char::from_u32(0x3b1 + at as u32)?, Letters::Slanted));
    }
    let lower = name.to_lowercase();
    let capital = ["epsilon", "phi"].contains(&lower.as_str());
    let of = if capital {
        format!("var{lower}")
    } else {
        lower
    };
    let first = name.chars().next()?.is_uppercase() && !name.starts_with("Var");
    let at = small(&of).filter(|_| first && name[1..] == name[1..].to_lowercase())?;
    Some((char::from_u32(0x391 + at as u32)?, Letters::Upright))
}
/// A letter of one of the alphabets that Unicode has for mathematics. Some of them had their place before.
fn alphabet(name: &str, letter: char) -> char {
    let (upper, lower, digits, older) = match name {
        "mathbb" => (0x1d538, 0x1d552, 0x1d7d8, "Cℂ Hℍ Nℕ Pℙ Qℚ Rℝ Zℤ"),
        "mathcal" | "mathscr" => (0x1d49c, 0x1d4b6, 0, "Bℬ Eℰ Fℱ Hℋ Iℐ Lℒ Mℳ Rℛ eℯ gℊ oℴ"),
        _ => (0x1d504, 0x1d51e, 0, "Cℭ Hℌ Iℑ Rℜ Zℨ"),
    };
    let known = older.split(' ').find_map(|pair| pair.strip_prefix(letter));
    if let Some(known) = known.and_then(|known| known.chars().next()) {
        return known;
    }
    let at = |base: u32, first: char| char::from_u32(base + letter as u32 - first as u32);
    let found = match letter {
        'A'..='Z' => at(upper, 'A'),
        'a'..='z' => at(lower, 'a'),
        '0'..='9' if digits > 0 => at(digits, '0'),
        _ => None,
    };
    found.unwrap_or(letter)
}

/// Reads a formula. Nothing where it holds what is not known here, or is not whole.
pub fn read(text: &str) -> Option<Node> {
    if text.trim().is_empty() || text.chars().count() > 1500 {
        return None;
    }
    let mut reader = Reader {
        rest: text,
        depth: 0,
        letters: None,
    };
    let rows = reader.rows(None)?;
    Some(match <[Vec<Node>; 1]>::try_from(rows) {
        Ok([row]) => Node::Row(row),
        Err(rows) => Node::Grid {
            rows,
            sides: Sides::Middle,
            lines: vec![],
        },
    })
}

struct Reader<'a> {
    rest: &'a str,
    depth: u8,
    /// What the letters are inside `\mathrm` and the like: the name of the command.
    letters: Option<&'a str>,
}

fn boxed(nodes: Vec<Node>) -> Box<Node> {
    Box::new(Node::Row(nodes))
}
fn plain(text: impl Into<String>) -> Node {
    Node::Sign(text.into(), Class::Plain, Letters::Upright)
}

impl<'a> Reader<'a> {
    fn blank(&mut self) {
        self.rest = self.rest.trim_start();
        // A comment goes to the end of its line.
        while let Some(rest) = self.rest.strip_prefix('%') {
            self.rest = rest
                .split_once('\n')
                .map_or("", |(_, rest)| rest)
                .trim_start();
        }
    }
    fn next(&mut self) -> Option<char> {
        let letter = self.rest.chars().next()?;
        self.rest = &self.rest[letter.len_utf8()..];
        Some(letter)
    }
    fn takes(&mut self, what: &str) -> bool {
        let rest = self.rest.strip_prefix(what);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }
    /// The name after a backslash: letters, or one sign.
    fn name(&mut self) -> Option<&'a str> {
        let end = self.rest.find(|letter: char| !letter.is_ascii_alphabetic());
        let end = match end.unwrap_or(self.rest.len()) {
            0 => self.rest.chars().next()?.len_utf8(),
            end => end,
        };
        let name;
        (name, self.rest) = self.rest.split_at(end);
        Some(name)
    }
    /// What stands between two braces, as it is written.
    fn words(&mut self) -> Option<&'a str> {
        self.blank();
        let rest = self.rest.strip_prefix('{')?;
        let mut depth = 0;
        for (at, letter) in rest.char_indices() {
            match letter {
                '{' => depth += 1,
                '}' if depth == 0 => {
                    self.rest = &rest[at + 1..];
                    return Some(&rest[..at]);
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        None
    }
    /// Rows of cells, up to the end or to `\end` of an environment.
    fn rows(&mut self, environment: Option<&str>) -> Option<Vec<Vec<Node>>> {
        let mut rows = vec![vec![]];
        let mut cell = vec![];
        loop {
            self.blank();
            if self.rest.is_empty() {
                environment.is_none().then_some(())?;
                break;
            }
            if self.takes("\\\\") {
                // How far the next row is from this one is not kept.
                if self.rest.starts_with('[') {
                    self.rest = self.rest.split_once(']')?.1;
                }
                rows.last_mut()?.push(Node::Row(std::mem::take(&mut cell)));
                rows.push(vec![]);
                continue;
            }
            if environment.is_some() && self.takes("&") {
                rows.last_mut()?.push(Node::Row(std::mem::take(&mut cell)));
                continue;
            }
            if self.takes("\\end") {
                (Some(self.words()?) == environment).then_some(())?;
                break;
            }
            self.one(&mut cell)?;
        }
        let ends_empty = cell.is_empty() && rows.last()?.is_empty() && rows.len() > 1;
        if ends_empty {
            rows.pop();
        } else if environment.is_none() && rows.len() == 1 {
            return Some(vec![cell]);
        } else {
            rows.last_mut()?.push(Node::Row(cell));
        }
        Some(rows)
    }
    /// What a command works on: one group, or one sign.
    fn group(&mut self) -> Option<Box<Node>> {
        self.blank();
        let mut held = vec![];
        if self.takes("{") {
            self.depth += 1;
            (self.depth < 40).then_some(())?;
            loop {
                self.blank();
                if self.takes("}") {
                    break;
                }
                self.one(&mut held)?;
            }
            self.depth -= 1;
        } else if self
            .rest
            .starts_with(|letter: char| letter.is_ascii_digit())
        {
            // `x^12` is the first power of x and then a two.
            held.push(plain(self.next()?));
        } else {
            self.single(&mut held)?;
        }
        Some(match <[Node; 1]>::try_from(held) {
            Ok([one]) => Box::new(one),
            Err(held) => boxed(held),
        })
    }
    /// One part with what stands below and above it.
    fn one(&mut self, into: &mut Vec<Node>) -> Option<()> {
        let from = into.len();
        if !self.rest.starts_with(['^', '_']) {
            self.single(into)?;
        }
        let (mut below, mut above, mut limits) = (None, None, None);
        loop {
            self.blank();
            if self.takes("\\limits") {
                limits = Some(true);
            } else if self.takes("\\nolimits") {
                limits = Some(false);
            } else if below.is_none() && self.takes("_") {
                below = Some(self.group()?);
            } else if above.is_none() && self.takes("^") {
                above = Some(self.group()?);
            } else if above.is_none() && self.rest.starts_with('\'') {
                let count = self.rest.len() - self.rest.trim_start_matches('\'').len();
                self.rest = &self.rest[count..];
                let mut held = vec![plain("′".repeat(count))];
                if self.takes("^") {
                    held.push(*self.group()?);
                }
                above = Some(boxed(held));
            } else {
                break;
            }
        }
        if below.is_none() && above.is_none() {
            return Some(());
        }
        let base = (into.len() > from).then(|| into.pop()).flatten();
        let own = match &base {
            Some(Node::Large(sign)) => !"∫∬∭∮".contains(*sign),
            Some(Node::Sign(name, Class::Operator, _)) => LIMITS
                .split_whitespace()
                .any(|one| one == name.replace(' ', "")),
            Some(Node::Marked {
                mark: Mark::Brace, ..
            }) => true,
            _ => false,
        };
        into.push(Node::Script {
            base: Box::new(base.unwrap_or(Node::Row(vec![]))),
            below,
            above,
            limits: limits.unwrap_or(own),
        });
        Some(())
    }
    fn letter(&self, letter: char) -> Node {
        let (text, letters) = match self.letters {
            None if letter.is_ascii_digit() => (letter, Letters::Upright),
            None => (letter, Letters::Slanted),
            Some("mathrm" | "operatorname" | "mathsf" | "mathtt") => (letter, Letters::Upright),
            Some("mathbf" | "boldsymbol" | "bm" | "mathbfit") => (letter, Letters::Bold),
            Some("mathit") => (letter, Letters::Slanted),
            Some(name) => (alphabet(name, letter), Letters::Upright),
        };
        Node::Sign(text.into(), Class::Plain, letters)
    }
    fn single(&mut self, into: &mut Vec<Node>) -> Option<()> {
        if self.rest.starts_with('{') {
            into.push(*self.group()?);
            return Some(());
        }
        let sign = |text: char, class| Node::Sign(text.into(), class, Letters::Upright);
        let node = match self.next()? {
            '\\' => return self.command(into),
            letter if letter.is_ascii_digit() || letter == '.' => {
                let mut number = String::from(letter);
                while self.number_goes_on() {
                    number.push(self.next()?);
                }
                match self.letters {
                    Some("mathbb" | "mathbf") => {
                        into.extend(number.chars().map(|digit| self.letter(digit)));
                        return Some(());
                    }
                    _ => plain(number),
                }
            }
            letter if letter.is_alphabetic() => self.letter(letter),
            '+' => sign('+', Class::Binary),
            '-' => sign('−', Class::Binary),
            '*' => sign('∗', Class::Binary),
            '/' => sign('/', Class::Plain),
            '=' => sign('=', Class::Relation),
            '<' => sign('<', Class::Relation),
            '>' => sign('>', Class::Relation),
            ':' => sign(':', Class::Relation),
            ',' => sign(',', Class::Comma),
            ';' => sign(';', Class::Comma),
            letter @ ('(' | '[') => sign(letter, Class::Open),
            letter @ (')' | ']') => sign(letter, Class::Close),
            '~' => Node::Space(0.25),
            '&' | '}' | '#' | '$' | '^' | '_' => return None,
            letter if letter.is_control() => return None,
            letter => sign(letter, Class::Plain),
        };
        into.push(node);
        Some(())
    }
    fn number_goes_on(&self) -> bool {
        let mut rest = self.rest.chars();
        match rest.next() {
            Some(letter) if letter.is_ascii_digit() => true,
            Some('.') => rest.next().is_some_and(|next| next.is_ascii_digit()),
            _ => false,
        }
    }
    fn fence(&mut self) -> Option<char> {
        self.blank();
        match self.next()? {
            '\\' => {
                let name = self.name()?;
                listed(FENCES, name)
            }
            letter @ ('(' | ')' | '[' | ']' | '|' | '.' | '/') => Some(letter),
            '<' => Some('⟨'),
            '>' => Some('⟩'),
            _ => None,
        }
    }
    fn command(&mut self, into: &mut Vec<Node>) -> Option<()> {
        let name = self.name()?;
        let sign = |text: char, class| Node::Sign(text.into(), class, Letters::Upright);
        let node = match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => Node::Fraction {
                over: self.group()?,
                under: self.group()?,
                line: true,
            },
            "binom" | "dbinom" | "tbinom" => {
                let held = Node::Fraction {
                    over: self.group()?,
                    under: self.group()?,
                    line: false,
                };
                Node::Fence('(', Box::new(held), ')')
            }
            "sqrt" => {
                self.blank();
                let degree = match self.rest.strip_prefix('[') {
                    Some(rest) => {
                        let (degree, rest) = rest.split_once(']')?;
                        self.rest = rest;
                        Some(Box::new(read(degree)?))
                    }
                    None => None,
                };
                Node::Root {
                    degree,
                    of: self.group()?,
                }
            }
            "left" => {
                let open = self.fence()?;
                self.depth += 1;
                (self.depth < 40).then_some(())?;
                let mut held = vec![];
                loop {
                    self.blank();
                    // `\rightarrow` begins as `\right` does.
                    let ends = self.rest.strip_prefix("\\right");
                    if ends.is_some_and(|rest| !rest.starts_with(|a: char| a.is_ascii_alphabetic()))
                    {
                        self.takes("\\right");
                        break;
                    }
                    self.one(&mut held)?;
                }
                self.depth -= 1;
                Node::Fence(open, boxed(held), self.fence()?)
            }
            "middle" => match self.fence()? {
                '|' => sign('|', Class::Relation),
                other => sign(other, Class::Plain),
            },
            "begin" => self.environment()?,
            "text" | "textrm" | "textnormal" | "mbox" => plain(self.words()?),
            "textbf" => Node::Sign(self.words()?.into(), Class::Plain, Letters::Bold),
            "textit" => Node::Sign(self.words()?.into(), Class::Plain, Letters::Slanted),
            "operatorname" => {
                self.takes("*");
                let name = self.words()?;
                let known = name
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || letter == ' ');
                known.then_some(())?;
                Node::Sign(name.into(), Class::Operator, Letters::Upright)
            }
            "mathrm" | "mathbf" | "mathit" | "mathsf" | "mathtt" | "mathbb" | "mathcal"
            | "mathscr" | "mathfrak" | "boldsymbol" | "bm" => {
                let before = self.letters.replace(name);
                let held = self.group();
                self.letters = before;
                *held?
            }
            "overset" | "stackrel" => {
                let above = Some(self.group()?);
                Node::Script {
                    base: self.group()?,
                    below: None,
                    above,
                    limits: true,
                }
            }
            "underset" => {
                let below = Some(self.group()?);
                Node::Script {
                    base: self.group()?,
                    below,
                    above: None,
                    limits: true,
                }
            }
            "tag" => {
                into.push(Node::Space(2.));
                plain(format!("({})", self.words()?))
            }
            "boxed" => {
                let held = self.group()?;
                Node::Boxed(held)
            }
            "pmod" => {
                into.push(Node::Space(1.));
                into.push(plain("(mod "));
                into.push(Node::Space(0.33));
                into.push(*self.group()?);
                plain(")")
            }
            "bmod" => Node::Sign("mod".into(), Class::Binary, Letters::Upright),
            "not" => {
                let mut held = vec![];
                self.single(&mut held)?;
                match <[Node; 1]>::try_from(held) {
                    Ok([Node::Sign(text, class, letters)]) => {
                        Node::Sign(format!("{text}\u{338}"), class, letters)
                    }
                    _ => return None,
                }
            }
            "," | "thinspace" => Node::Space(0.167),
            ":" | ">" | "medspace" => Node::Space(0.222),
            ";" | "thickspace" => Node::Space(0.278),
            "!" => Node::Space(-0.167),
            " " | "\n" => Node::Space(0.25),
            "quad" => Node::Space(1.),
            "qquad" => Node::Space(2.),
            // How large a part is follows from where it stands.
            "displaystyle" | "textstyle" | "nonumber" | "notag" => return Some(()),
            _ => {
                let sizes = [("bigg", 2.4), ("Bigg", 3.), ("big", 1.2), ("Big", 1.8)];
                let by = sizes.into_iter().find_map(|(size, by)| {
                    let side = name.strip_prefix(size)?;
                    ["", "l", "r", "m"].contains(&side).then_some(by)
                });
                if let Some(by) = by {
                    Node::Tall(self.fence()?, by)
                } else if let Some((_, mark, above, wide)) =
                    MARKS.iter().find(|(one, ..)| *one == name)
                {
                    Node::Marked {
                        of: self.group()?,
                        mark: *mark,
                        above: *above,
                        wide: *wide,
                    }
                } else if let Some((letter, letters)) = greek(name) {
                    let letters = match self.letters {
                        Some("mathbf" | "boldsymbol" | "bm") => Letters::Bold,
                        _ => letters,
                    };
                    Node::Sign(letter.into(), Class::Plain, letters)
                } else if let Some(letter) = listed(PLAIN, name) {
                    sign(letter, Class::Plain)
                } else if let Some(letter) = listed(BINARY, name) {
                    sign(letter, Class::Binary)
                } else if let Some(letter) = listed(RELATIONS, name) {
                    sign(letter, Class::Relation)
                } else if let Some(letter) = listed(LARGE, name) {
                    Node::Large(letter)
                } else if let Some(letter) = listed(FENCES, name) {
                    let class = match letter {
                        '⟨' | '⌊' | '⌈' | '{' | '[' => Class::Open,
                        '⟩' | '⌋' | '⌉' | '}' | ']' => Class::Close,
                        _ => Class::Plain,
                    };
                    sign(letter, class)
                } else {
                    let all = NAMES.split_whitespace().chain(LIMITS.split_whitespace());
                    let name = all.into_iter().find(|one| *one == name)?;
                    let name = match name {
                        "limsup" => "lim sup",
                        "liminf" => "lim inf",
                        "argmax" => "arg max",
                        "argmin" => "arg min",
                        name => name,
                    };
                    Node::Sign(name.into(), Class::Operator, Letters::Upright)
                }
            }
        };
        into.push(node);
        Some(())
    }
    fn environment(&mut self) -> Option<Node> {
        let name = self.words()?;
        self.depth += 1;
        (self.depth < 40).then_some(())?;
        let mut lines = vec![];
        let mut sides = Sides::Middle;
        if name == "array" {
            let columns = self.words()?;
            let mut at = 0;
            for letter in columns.chars().filter(|letter| *letter != ' ') {
                match letter {
                    '|' => lines.push(at),
                    'l' | 'c' | 'r' => at += 1,
                    _ => return None,
                }
            }
            if !columns.contains(['c', 'r']) {
                sides = Sides::Left;
            }
        }
        let rows = self.rows(Some(name))?;
        self.depth -= 1;
        let fence = match name.trim_end_matches('*') {
            "matrix" | "array" | "smallmatrix" | "gathered" | "gather" | "equation" => None,
            "pmatrix" => Some(('(', ')')),
            "bmatrix" => Some(('[', ']')),
            "Bmatrix" => Some(('{', '}')),
            "vmatrix" => Some(('|', '|')),
            "Vmatrix" => Some(('‖', '‖')),
            "cases" => {
                sides = Sides::Left;
                Some(('{', '.'))
            }
            "aligned" | "align" | "split" | "alignat" => {
                sides = Sides::Turns;
                None
            }
            _ => return None,
        };
        let grid = Node::Grid { rows, sides, lines };
        Some(match fence {
            Some((open, close)) => Node::Fence(open, Box::new(grid), close),
            None => grid,
        })
    }
}

/// A sign before a number is a price, unless it is a formula that ends as one does. The page's `prices` in
/// `answer-code.ts`, and as there, code is left alone.
pub fn prices(text: &str) -> String {
    let mut fence: Option<String> = None;
    let lines = text.split_inclusive('\n').map(|line| {
        let start = line.trim_start_matches(' ');
        let mark: String = (start.chars())
            .take_while(|letter| matches!(letter, '`' | '~'))
            .collect();
        let indent = line.len() - start.len();
        match &fence {
            Some(open) => {
                if mark.starts_with(open) && start.trim() == mark {
                    fence = None;
                }
                line.to_owned()
            }
            None if mark.len() >= 3 && indent < 4 => {
                fence = Some(mark);
                line.to_owned()
            }
            None if indent >= 4 || !line.contains('$') => line.to_owned(),
            None => priced(line),
        }
    });
    lines.collect()
}
fn priced(line: &str) -> String {
    let mut said = String::new();
    let mut at = 0;
    let digit = |text: &str| text.starts_with(|letter: char| letter.is_ascii_digit());
    while let Some(letter) = line[at..].chars().next() {
        let rest = &line[at..];
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        if ticks > 0 {
            let inside = &rest[ticks..];
            if let Some(end) = inside.find('`') {
                let after = inside[end..].trim_start_matches('`');
                said += &rest[..rest.len() - after.len()];
                at = line.len() - after.len();
                continue;
            }
        }
        let before = line[..at].chars().next_back();
        if letter == '$' && digit(&rest[1..]) && !matches!(before, Some('\\' | '$')) {
            let formula = rest[1..].find('$').is_some_and(|end| {
                let held = &rest[1..1 + end];
                !digit(&rest[end + 2..]) && !held.ends_with(char::is_whitespace)
            });
            if !formula {
                said.push('\\');
            }
        }
        said.push(letter);
        at += letter.len_utf8();
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(text: &str) -> Node {
        plain(text)
    }
    fn slanted(text: &str) -> Node {
        Node::Sign(text.into(), Class::Plain, Letters::Slanted)
    }

    #[test]
    fn formulas_are_read_as_they_are_built() {
        let half = read("\\frac{1}{2}").unwrap();
        let expected = Node::Fraction {
            over: Box::new(sign("1")),
            under: Box::new(sign("2")),
            line: true,
        };
        assert_eq!(half, Node::Row(vec![expected.clone()]));
        // One sign needs no braces, and a number that does not end is one part.
        assert_eq!(read("\\frac12"), Some(Node::Row(vec![expected])));
        let power = read("x_i^2").unwrap();
        let expected = Node::Script {
            base: Box::new(slanted("x")),
            below: Some(Box::new(slanted("i"))),
            above: Some(Box::new(sign("2"))),
            limits: false,
        };
        assert_eq!(power, Node::Row(vec![expected]));
        let Some(Node::Row(sum)) = read("\\sum_{i=1}^{n} i") else {
            panic!("a sum is a row");
        };
        assert!(matches!(&sum[0], Node::Script { limits: true, .. }));
        let Some(Node::Row(area)) = read("\\int_0^1 f") else {
            panic!("an integral is a row");
        };
        assert!(matches!(&area[0], Node::Script { limits: false, .. }));
        let Some(Node::Row(matrix)) = read("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}")
        else {
            panic!("a matrix is a row");
        };
        let Node::Fence('(', grid, ')') = &matrix[0] else {
            panic!("{matrix:?}");
        };
        assert!(
            matches!(&**grid, Node::Grid { rows, .. } if rows.len() == 2 && rows[1].len() == 2)
        );
    }

    #[test]
    fn everyday_formulas_are_known() {
        for formula in [
            "E = mc^2",
            "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
            "\\sqrt[3]{x+1}",
            "e^{i\\pi} + 1 = 0",
            "\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1",
            "\\left( \\sum_{k=1}^n a_k b_k \\right)^2 \\le \\left\\{ 1 \\right.",
            "f(x) = \\begin{cases} x^2 & \\text{if } x \\ge 0 \\\\ -x & \\text{otherwise} \\end{cases}",
            "\\begin{aligned} a &= b + c \\\\ &= d \\end{aligned}",
            "P(A \\mid B) = \\frac{P(B \\mid A) P(A)}{P(B)}",
            "\\hat{y} = \\mathbf{w}^\\top \\mathbf{x} + b, \\quad \\mathbf{x} \\in \\mathbb{R}^n",
            "\\nabla \\times \\vec{E} = -\\frac{\\partial \\vec{B}}{\\partial t}",
            "\\underbrace{a + b}_{\\text{sum}}",
            "\\mathcal{L}(\\theta) = -\\log p_\\theta(x) \\tag{1}",
            "f''(x) \\neq \\Omega\\left(n \\log n\\right) \\Rightarrow \\varepsilon",
            "\\begin{array}{cc|c} 1 & 2 & 3 \\\\ 4 & 5 & 6 \\end{array}",
            "a \\\\ b",
            "50\\% \\% a comment",
            "\\operatorname{ReLU}(x) = \\max(0, x)",
        ] {
            assert!(read(formula).is_some(), "{formula}");
        }
        // What is not known or not whole stays the text it is.
        for text in [
            "",
            "\\frac{1}",
            "{a",
            "a}",
            "\\left( a",
            "\\href{https://example.com}{a}",
            "\\begin{pmatrix} a",
            "\\includegraphics{a}",
            "a & b",
            "\\left",
            "\\",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(read(&"x".repeat(1501)), None);
        assert_eq!(read(&"{".repeat(1000)), None);
        assert_eq!(read(&"\\left(".repeat(200)), None);
    }

    #[test]
    fn letters_have_their_own_places() {
        assert_eq!(greek("alpha"), Some(('\u{3b1}', Letters::Slanted)));
        assert_eq!(greek("omega"), Some(('\u{3c9}', Letters::Slanted)));
        assert_eq!(greek("Omega"), Some(('\u{3a9}', Letters::Upright)));
        assert_eq!(greek("Phi"), Some(('\u{3a6}', Letters::Upright)));
        assert_eq!(greek("Varphi"), None);
        assert_eq!(greek("frac"), None);
        assert_eq!(alphabet("mathbb", 'R'), 'ℝ');
        assert_eq!(alphabet("mathbb", 'E'), '\u{1d53c}');
        assert_eq!(alphabet("mathcal", 'L'), 'ℒ');
    }

    #[test]
    fn prices_are_no_formulas() {
        assert_eq!(prices("$5 and $10"), "\\$5 and \\$10");
        assert_eq!(prices("$2x$ is one"), "$2x$ is one");
        assert_eq!(prices("$x$ costs $3."), "$x$ costs \\$3.");
        assert_eq!(prices("`$5` and \\$6"), "`$5` and \\$6");
        assert_eq!(prices("```\n$5\n```\n$5"), "```\n$5\n```\n\\$5");
        assert_eq!(prices("$$\n5\n$$"), "$$\n5\n$$");
    }
}
