//! The kinds of files that Office makes, each an app of its own as on the page (`modules/office/client/manifest.tsx`),
//! with the templates one begins with.

use crate::home;
use gpui::{App, Hsla, Window};
use ows_ui::{
    look::hsla,
    start::{About, EDGE, GAP, Starter, Tiles, fit, share},
    workspace::Opened,
};
use std::sync::LazyLock;

pub struct Office {
    pub about: About,
    pub name: &'static str,
    pub routes: &'static [&'static str],
    pub frame: Frame,
    /// The content of a sheet begins at its very edge: its picture stands on paper with a margin around it.
    pub margins: bool,
    /// The files of other programs that one can be made of. A board is made of none.
    pub brings: Option<Brings>,
    pub page: fn(&mut Window, &mut App) -> Box<dyn Opened>,
}

/// Files of other programs, by what their names end in.
#[derive(Clone, Copy)]
pub struct Brings {
    pub ends: &'static [&'static str],
    pub has: fn(&str) -> bool,
}
const TEXTS: &[&str] = &["docx", "doc"];
const TABLES: &[&str] = &["xlsx", "xls", "csv", "tsv"];
const DECKS: &[&str] = &["pptx", "ppt"];
const PDFS: &[&str] = &["pdf"];
fn ends_in(name: &str, ends: &[&str]) -> bool {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    end.is_some_and(|end| ends.contains(&end.as_str()))
}

/// What the pictures of a kind look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    Page,
    Sheet,
    Slide,
}
impl Frame {
    /// The picture of a template over the files.
    fn tile(self) -> (f32, f32) {
        match self {
            Self::Page => (140., 176.),
            Self::Sheet => (168., 126.),
            Self::Slide => (168., 96.),
        }
    }
    /// How high the picture of a file is in a card of this width.
    fn high(self, width: f32) -> f32 {
        let high = match self {
            Self::Page => 263.,
            Self::Sheet => 157.,
            Self::Slide => 119.,
        };
        (width * high / CARD).round()
    }
    /// The picture of a template where it is looked at, in a window of this height.
    pub fn look(self, window: f32) -> (f32, f32) {
        let (share, high) = match self {
            Self::Page => (0.44, 185. / 144.),
            Self::Sheet => (0.76, 3. / 4.),
            Self::Slide => (0.96, 9. / 16.),
        };
        let width = (window * share).min(LOOK).round();
        (width, (width * high).round())
    }
    pub fn tiles(self, width: f32) -> Tiles {
        let frame = self.tile();
        Tiles {
            frame,
            many: fit(width, frame.0),
            sideways: true,
            seek: 290.,
            foot: 24.,
        }
    }
    /// How many cards stand beside each other, and how large the picture of each is.
    pub fn cards(self, width: f32) -> (usize, (f32, f32)) {
        let many = fit(width, CARD);
        let wide = share(width, many);
        (many, (wide, self.high(wide)))
    }
}
/// How wide what is on a home is, in this much room. The page is never wider than five cards, which keep their size,
/// and stands in the middle.
pub fn width(room: f32) -> f32 {
    let room = room - 2. * EDGE;
    match fit(room, CARD).min(MOST) {
        many @ 3.. => many as f32 * (CARD + GAP) - GAP,
        _ => room,
    }
}
const MOST: usize = 5;
/// The least width of a card, and the most of a template that is looked at.
const CARD: f32 = 208.;
const LOOK: f32 = 572.;

macro_rules! kinds {
    ($($at:literal $kind:literal $frame:ident $margins:literal $brings:expr),* $(,)?) => {
        [$(Office {
            about: About {
                kind: $kind,
                texts: concat!("office.", $kind),
                without: "office without templates",
            },
            name: concat!("office.", $kind, ".name"),
            routes: &[$kind],
            frame: Frame::$frame,
            margins: $margins,
            brings: $brings,
            page: home::<$at>,
        }),*]
    };
}
macro_rules! brings {
    ($ends:expr) => {
        Some(Brings {
            ends: $ends,
            has: |name| ends_in(name, $ends),
        })
    };
}
/// In the order of the page.
pub static KINDS: [Office; 7] = kinds![
    0 "doc" Page false brings!(TEXTS),
    1 "smartdoc" Page false brings!(TEXTS),
    2 "sheet" Sheet true brings!(TABLES),
    3 "slide" Slide false brings!(DECKS),
    4 "base" Sheet true brings!(TABLES),
    5 "board" Sheet false None,
    6 "pdf" Page false brings!(PDFS),
];

/// A kind, the id of a template of it and its category, out of the page's own files.
type Known = (&'static str, &'static str, &'static str);
static ALL: &[Known] = include!(concat!(env!("OUT_DIR"), "/starters.rs"));
static STARTERS: LazyLock<Vec<Vec<Starter>>> = LazyLock::new(|| {
    let of = |office: &Office| {
        let own = ALL.iter().filter(|one| one.0 == office.about.kind);
        own.map(|(_, id, category)| Starter { id, category })
            .collect()
    };
    KINDS.iter().map(of).collect()
});

/// The colors of the samples that are no templates any more, by their ids: that of their marks and that of their ground.
static SAMPLES: &[(&str, u32, u32)] = include!(concat!(env!("OUT_DIR"), "/samples.rs"));
/// The name of what a file shows that was made of such a sample, with its colors.
pub fn sample(id: &str) -> Option<(String, (Hsla, Hsla))> {
    let (id, mark, ground) = SAMPLES.iter().find(|(own, ..)| *own == id)?;
    Some((format!("office.sample.{id}"), (hsla(*mark), hsla(*ground))))
}

impl Office {
    pub fn kind(&self) -> &'static str {
        self.about.kind
    }
    /// The templates of the product, in the order of the page.
    pub fn starters(&self) -> &'static [Starter] {
        let at = KINDS.iter().position(|one| one.kind() == self.kind());
        &STARTERS[at.expect("it is one of them")]
    }
    /// Whether something is one of the templates of the product.
    pub fn starts_with(&self, template: &str) -> bool {
        self.starters().iter().any(|one| one.id == template)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_ui::start::GAP;
    use std::path::Path;

    #[test]
    fn every_kind_has_its_templates_with_words_and_a_picture() {
        let texts = include_str!(concat!(env!("OUT_DIR"), "/en.json"));
        let shared = include_str!("../../../ui/texts/en.json");
        for office in &KINDS {
            let kind = office.kind();
            assert_eq!(office.starters().len(), 20, "{kind}");
            for Starter { id, category, .. } in office.starters() {
                for of in ["template", "subtitle"] {
                    let text = format!("\"office.{kind}.{of}.{id}\"");
                    assert!(texts.contains(&text), "{text}");
                }
                let name = format!("\"ui.start.category.{category}\"");
                assert!(shared.contains(&name), "{name}");
            }
        }
        let known: usize = KINDS.iter().map(|office| office.starters().len()).sum();
        assert_eq!(known, ALL.len());
        // The workspace names their pictures by the kind and the id: each is where its name says.
        let covers = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../modules/office/client/covers"
        );
        for (kind, id, _) in ALL {
            let picture = Path::new(covers).join(kind).join(format!("{id}.webp"));
            assert!(picture.exists(), "{}", picture.display());
        }
    }

    #[test]
    fn the_kinds_are_the_pages() {
        let page = ows_page::flat(include_str!(
            "../../../../../modules/office/client/manifest.tsx"
        ));
        for office in &KINDS {
            let begins = format!(" {}: {{ name: ", office.kind());
            let of = page.split(&begins).nth(1).expect("the page has it");
            // The next one of all begins with its name as well.
            let of = of.split(": { name: ").next().unwrap_or_default();
            assert_eq!(of.contains("margins: true"), office.margins, "{begins}");
            let frame = match office.frame {
                Frame::Page => None,
                Frame::Sheet => Some("\"sheet\""),
                Frame::Slide => Some("\"slide\""),
            };
            let said = of.split("frame: ").nth(1);
            let said = said.map(|rest| rest.split(',').next().unwrap_or_default());
            assert_eq!(said, frame, "{begins}");
            let ends = office.brings.map(|brings| brings.ends);
            let ends = ends.map(|ends| format!("converts: {}", list(ends)));
            match ends {
                Some(ends) if office.margins => {
                    assert!(of.contains("converts: spreadsheets"));
                    let tables = ends.replace("converts: ", "const spreadsheets = ");
                    assert!(page.contains(&tables), "{tables}");
                }
                Some(ends) => assert!(of.contains(&ends), "{ends}"),
                None => assert!(!of.contains("converts")),
            }
        }
    }
    fn list(ends: &[&str]) -> String {
        let ends: Vec<_> = ends.iter().map(|end| format!("\"{end}\"")).collect();
        format!("[{}]", ends.join(", "))
    }

    #[test]
    fn cards_share_the_width_and_keep_the_shape_of_their_pictures() {
        assert_eq!(width(1370.), 1104.);
        assert_eq!(Frame::Sheet.cards(width(1370.)), (5, (208., 157.)));
        assert_eq!(Frame::Sheet.cards(width(960.)), (4, (208., 157.)));
        // Where there is little room it is used up.
        let (many, (wide, high)) = Frame::Sheet.cards(width(532.));
        assert_eq!((many, wide, high), (2, 242., 183.));
        assert_eq!(many as f32 * wide + GAP, 500.);
        assert_eq!(Frame::Page.cards(208.), (1, (208., 263.)));
        assert_eq!(Frame::Slide.look(2000.), (572., 322.));
        assert_eq!(Frame::Page.look(900.), (396., 509.));
    }

    #[test]
    fn a_sample_shows_what_its_sheet_has_calculated() {
        let texts = include_str!(concat!(env!("OUT_DIR"), "/en.json"));
        let texts: serde_json::Value = serde_json::from_str(texts).unwrap();
        for (id, ..) in SAMPLES {
            assert!(texts[format!("office.sample.{id}")].is_string(), "{id}");
        }
        let budget = texts["office.sample.budget"].as_str().unwrap();
        assert!(budget.ends_with("\nTotal\t7500\t6830\t670"), "{budget}");
        let todo = texts["office.sample.todo"].as_str().unwrap();
        assert!(todo.ends_with("\nOpen tasks\t2\t\t"), "{todo}");
        assert_eq!(
            texts["office.sample.launch"],
            "Launch review\nThe next chapter starts here"
        );
        assert!(sample("brief").is_some() && sample("target").is_none());
    }

    #[test]
    fn what_can_be_brought_is_told_by_its_name() {
        let has = KINDS[2].brings.unwrap().has;
        assert!(has("Budget 2026.XLSX") && has("a.csv") && !has("a.docx") && !has("csv"));
    }
}
