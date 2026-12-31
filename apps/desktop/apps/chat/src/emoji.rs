//! The emoji, from the page's own catalog: by their groups and by the words they are found by.

use ows_ui::Language;
use std::{collections::HashMap, sync::OnceLock};

/// The groups in the page's order, each with its category icon.
pub const GROUPS: [(&str, &str); 9] = [
    ("faces", "mood"),
    ("people", "back_hand"),
    ("nature", "pets"),
    ("food", "restaurant"),
    ("travel", "flight"),
    ("activities", "sports_soccer"),
    ("objects", "lightbulb"),
    ("symbols", "favorite"),
    ("flags", "flag"),
];

pub struct Emoji {
    pub glyph: String,
    english: String,
    chinese: String,
    /// Everything it is found by, in small letters.
    words: String,
    /// The same with a light skin, for those that have one.
    light: Option<String>,
}
/// The skins, from none in particular to the darkest.
pub const TONES: [&str; 6] = [
    "",
    "\u{1f3fb}",
    "\u{1f3fc}",
    "\u{1f3fd}",
    "\u{1f3fe}",
    "\u{1f3ff}",
];
impl Emoji {
    pub fn with_tone(&self, tone: &str) -> String {
        match &self.light {
            Some(light) if !tone.is_empty() => light.replace(TONES[1], tone),
            _ => self.glyph.clone(),
        }
    }
    pub fn name(&self, language: Language) -> &str {
        match language {
            Language::Chinese => &self.chinese,
            _ => &self.english,
        }
    }
}

fn catalog() -> &'static HashMap<String, Vec<Emoji>> {
    static CATALOG: OnceLock<HashMap<String, Vec<Emoji>>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let file = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../modules/chat/client/emoji-data.json"
        ));
        let groups: HashMap<String, Vec<Vec<String>>> =
            serde_json::from_str(file).expect("the page's emoji can be read");
        let read = |given: Vec<String>| {
            let part = |at: usize| given.get(at).cloned().unwrap_or_default();
            Emoji {
                glyph: part(0),
                english: part(1),
                chinese: part(2),
                words: given[1..given.len().min(4)].join(" ").to_lowercase(),
                light: given.get(4).filter(|light| !light.is_empty()).cloned(),
            }
        };
        let groups = groups.into_iter();
        groups
            .map(|(name, all)| (name, all.into_iter().map(read).collect()))
            .collect()
    })
}

/// The page and desktop offer the same choices, independently of the messages already sent.
fn hidden(language: Language) -> &'static [String] {
    static HIDDEN: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    let by_language = HIDDEN.get_or_init(|| {
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../modules/chat/client/emoji-hidden.json"
        )))
        .expect("the page's emoji exclusions can be read")
    });
    by_language.get(language.tag()).map_or(&[], Vec::as_slice)
}

pub fn group(name: &str, language: Language) -> impl Iterator<Item = &'static Emoji> {
    let excluded = hidden(language);
    catalog()[name]
        .iter()
        .filter(move |emoji| !excluded.contains(&emoji.glyph))
}

/// Fill a hidden slot with a distinct default, keeping the person's stored order intact.
pub fn quick_reactions(mut recent: Vec<String>, language: Language) -> Vec<String> {
    let excluded = hidden(language);
    let count = recent.len();
    recent.retain(|glyph| !excluded.contains(glyph));
    for fallback in ["\u{1f44d}", "\u{1f602}", "\u{2764}\u{fe0f}"] {
        if recent.len() == count {
            break;
        }
        if !recent.iter().any(|glyph| glyph == fallback) {
            recent.push(fallback.to_owned());
        }
    }
    recent
}

/// The emoji every word of `query` stands for.
pub fn find(query: &str, language: Language) -> Vec<&'static Emoji> {
    let query = query.trim().to_lowercase();
    let all = GROUPS.iter().flat_map(|(name, _)| group(name, language));
    let fits = |emoji: &&Emoji| {
        let mut words = query.split_whitespace();
        emoji.glyph == query || words.all(|word| emoji.words.contains(word))
    };
    let mut found: Vec<_> = all.filter(fits).collect();
    // The rocket itself comes before the astronaut, who is found by it too.
    found.sort_by_key(|emoji| {
        let is_named = emoji.english.eq_ignore_ascii_case(&query) || emoji.chinese == query;
        (!is_named, !emoji.words.starts_with(&query))
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_are_found_by_words_in_both_languages() {
        let find = |query: &str| super::find(query, Language::English);
        assert!(
            GROUPS
                .iter()
                .all(|(group, _)| !catalog()[*group].is_empty())
        );
        assert_eq!(find("waving hand")[0].glyph, "\u{1f44b}");
        assert_eq!(find("\u{6325}\u{624b}")[0].glyph, "\u{1f44b}");
        assert_eq!(find("rocket")[0].glyph, "\u{1f680}");
        assert_eq!(
            find("waving hand")[0].with_tone(TONES[3]),
            "\u{1f44b}\u{1f3fd}"
        );
        assert_eq!(find("rocket")[0].with_tone(TONES[3]), "\u{1f680}");
        assert!(find("no such emoji at all").is_empty());
    }

    #[test]
    fn flags_and_quick_reactions_follow_the_interface_language() {
        let flag = "\u{1f1f9}\u{1f1fc}";
        let recent = [flag, "\u{1f44d}", "\u{1f680}"].map(str::to_owned);
        for language in Language::ALL {
            let offered = language != Language::Chinese;
            assert_eq!(
                group("flags", language).any(|item| item.glyph == flag),
                offered
            );
            assert_eq!(!find("Taiwan", language).is_empty(), offered);
            let quick = quick_reactions(recent.to_vec(), language);
            if offered {
                assert_eq!(quick, recent);
            } else {
                assert_eq!(quick, ["\u{1f44d}", "\u{1f680}", "\u{1f602}"]);
            }
        }
    }
}
