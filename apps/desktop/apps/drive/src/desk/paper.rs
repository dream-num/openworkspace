//! A file as a sheet of paper, for the desk: which kind of page it is, and what of its own text stands on it. The page's
//! is `modules/drive/client/paper.tsx`.

use crate::{
    content::{self, Way},
    file::File,
};
use gpui::{Hsla, SharedString, black, white};
use ows_ui::{
    desk::{Tints, mixed, shaded},
    look::over,
};

/// What a page is drawn as. An upload counts as the kind that opens it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Paper {
    Doc,
    SmartDoc,
    Pdf,
    Sheet,
    Slide,
    Board,
    Base,
    Flow,
    Form,
    Site,
    Audio,
    /// Nothing is known of what is on it: it bears the mark of its kind.
    Other,
}

impl Paper {
    pub fn of(file: &File) -> Self {
        match file.type_of() {
            "doc" => Self::Doc,
            "smartdoc" => Self::SmartDoc,
            "pdf" => Self::Pdf,
            "sheet" => Self::Sheet,
            "slide" => Self::Slide,
            "board" => Self::Board,
            "base" => Self::Base,
            "flow" => Self::Flow,
            "form" => Self::Form,
            "site" => Self::Site,
            "audio" => Self::Audio,
            _ if file.kind == "upload" => match content::way_of(file) {
                Way::Markdown | Way::Text => Self::Doc,
                _ => Self::Other,
            },
            _ => Self::Other,
        }
    }
    /// The hue each kind of paper is drawn in.
    fn tone(self, tints: &Tints) -> Hsla {
        match self {
            Self::Doc => tints.hue(5),
            Self::SmartDoc | Self::Base | Self::Form => tints.hue(1),
            Self::Sheet => tints.hue(3),
            Self::Slide | Self::Board => tints.hue(4),
            Self::Pdf | Self::Audio => tints.hue(2),
            Self::Flow | Self::Site => tints.hue(0),
            Self::Other => tints.mark,
        }
    }
    /// Whether its own words can be set in it, where it is large enough to be read.
    pub fn reads(self, file: &File) -> bool {
        match self {
            Self::Doc | Self::SmartDoc | Self::Pdf | Self::Slide => !lines_of(file).is_empty(),
            Self::Sheet => rows_of(file).len() > 1,
            _ => false,
        }
    }
}

/// The colors of a page. Paper stays paper in the dark theme, a little dimmed so that five pages do not glare.
#[derive(Clone, Copy)]
pub struct Colors {
    pub paper: Hsla,
    /// The paper of a board has a breath of its color.
    pub ground: Hsla,
    pub ink: Hsla,
    pub soft: Hsla,
    pub grid: Hsla,
    pub tone: Hsla,
    pub star: Hsla,
}
impl Colors {
    pub fn of(paper: Paper, tints: &Tints, dark: bool) -> Self {
        let tone = paper.tone(tints);
        let sheet = if dark {
            shaded(white(), |light, _| (light * 0.88, 0.))
        } else {
            white()
        };
        Self {
            paper: sheet,
            ground: match paper {
                Paper::Board => mixed(tone, 0.07, sheet),
                _ => sheet,
            },
            ink: black(),
            soft: over(black(), 0.733, white()),
            grid: over(black(), 0.115, white()),
            tone,
            star: shaded(tints.hue(4), |_, chroma| (0.66, chroma)),
        }
    }
}

/// Roughly how wide a text is, in letters as wide as they are high.
pub fn ems(text: &str) -> f32 {
    let wide = |letter: char| {
        matches!(letter,
            '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}')
    };
    let all = text.chars();
    all.map(|letter| if wide(letter) { 1. } else { 0.54 }).sum()
}

/// A small run of numbers between 0 and 1 that belongs to the file.
pub struct Chance(u32);
impl Chance {
    pub fn of(id: &str) -> Self {
        Self(id.chars().fold(0x811c_9dc5, |state: u32, letter| {
            (state ^ letter as u32).wrapping_mul(0x0100_0193)
        }))
    }
    pub fn next(&mut self) -> f32 {
        let state = (self.0 ^ (self.0 >> 15)).wrapping_mul(0x2c1b_3c6d);
        let state = (state ^ (state >> 12)).wrapping_mul(0x297a_2d39);
        self.0 = state ^ (state >> 15);
        (f64::from(self.0) / 4_294_967_296.) as f32
    }
}

const ENDS: [char; 6] = ['.', '?', '!', '\u{3002}', '\u{ff1f}', '\u{ff01}'];
const RESTS: [char; 6] = [',', ':', ';', '\u{ff0c}', '\u{ff1a}', '\u{ff1b}'];
pub fn is_heading(line: &str) -> bool {
    ems(line) < 10. && !line.ends_with(ENDS) && !line.ends_with(RESTS)
}
pub fn is_point(line: &str) -> bool {
    !is_heading(line) && ems(line) < 24. && !line.ends_with(ENDS)
}

/// The file's own lines, without the title that stands above them already.
pub fn lines_of(file: &File) -> Vec<String> {
    let words = file.preview.as_deref().unwrap_or_default();
    if words.starts_with("data:") {
        return vec![];
    }
    let mut lines: Vec<String> = (words.lines())
        // A document's tables leave marks of their own between the words.
        .map(|line| line.replace(|one: char| one.is_control() && one != '\t', ""))
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.first().map(|line| line.trim()) == Some(file.name.trim()) {
        lines.remove(0);
    }
    lines
}
pub fn rows_of(file: &File) -> Vec<Vec<String>> {
    (lines_of(file).iter())
        .map(|line| line.split('\t').map(|cell| cell.trim().into()).collect())
        .filter(|row: &Vec<String>| row.iter().any(|cell| !cell.is_empty()))
        .collect()
}
/// How many columns of a table have something in them, at the most.
pub fn columns(rows: &[Vec<String>]) -> usize {
    let filled = |row: &Vec<String>| row.iter().filter(|cell| !cell.is_empty()).count();
    rows.iter().map(filled).max().unwrap_or(0)
}
/// The number a cell holds.
pub fn amount(cell: &str) -> Option<f64> {
    let digits = cell.strip_suffix('%').unwrap_or(cell);
    let bare = digits.strip_prefix('-').unwrap_or(digits);
    let written = |sign: char| sign.is_ascii_digit() || matches!(sign, '.' | ',');
    (!bare.is_empty() && bare.chars().all(written))
        .then(|| digits.replace(',', "").parse().ok())
        .flatten()
}
/// The same as it is read: a number with its thousands apart.
pub fn cell(cell: &str) -> SharedString {
    match amount(cell) {
        Some(value) if !cell.contains('%') => ows_ui::money::number(value, 3).into(),
        _ => cell.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: &str, name: &str, words: &str) -> File {
        File {
            kind: kind.into(),
            name: name.into(),
            preview: Some(words.into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_line_is_told_by_its_length_and_its_end() {
        assert!(is_heading("Result"));
        assert!(!is_heading("Bring the plan."));
        assert!(is_point("The picture waits for design"));
        assert!(!is_point("Bring the plan."));
        // Letters of the East are as wide as they are high.
        assert!((ems("\u{4e00}a") - 1.54).abs() < 0.001);
    }

    #[test]
    fn the_title_is_not_said_twice() {
        let doc = file(
            "doc",
            "Bars doc",
            "Bars doc \n\nThe crane\u{7} comes at ten.\n",
        );
        assert_eq!(lines_of(&doc), ["The crane comes at ten."]);
        assert!(lines_of(&file("board", "Plan", "data:image/png;base64,AAAA")).is_empty());
    }

    #[test]
    fn a_table_has_the_columns_that_are_filled() {
        let rows = rows_of(&file(
            "sheet",
            "Bars",
            "Item\tCost\tShare\t\t\nCrane\t1200\t0.5\t\t\n\t\t",
        ));
        assert_eq!(rows.len(), 2);
        assert_eq!(columns(&rows), 3);
        assert_eq!(amount("1,240"), Some(1240.));
        assert_eq!(amount("-81%"), Some(-81.));
        assert_eq!(amount("Q1"), None);
        assert_eq!(amount("1.2.3"), None);
        assert_eq!(cell("180000"), "180,000");
        assert_eq!(cell("0.25"), "0.25");
        assert_eq!(cell("81%"), "81%");
    }

    #[test]
    fn chance_is_the_files_own() {
        let run = |id: &str| {
            let mut chance = Chance::of(id);
            [(); 4].map(|()| chance.next())
        };
        // What the page draws for the same id.
        let page = [0.134865, 0.714139, 0.423216, 0.398611];
        for (ours, theirs) in run("sample-deck").into_iter().zip(page) {
            let far: f32 = ours - theirs;
            assert!(far.abs() < 0.000_01, "{ours} is not {theirs}");
        }
        assert_ne!(run("a"), run("b"));
    }

    #[test]
    fn an_upload_is_what_opens_it() {
        let of = |name: &str| Paper::of(&file("upload", name, ""));
        assert_eq!(of("Plan.docx"), Paper::Doc);
        assert_eq!(of("notes.md"), Paper::Doc);
        assert_eq!(of("song.mp3"), Paper::Audio);
        assert_eq!(of("film.mp4"), Paper::Other);
        assert_eq!(Paper::of(&file("base", "Suppliers", "")), Paper::Base);
    }
}
