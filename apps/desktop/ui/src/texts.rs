//! The client's texts, by the ids they have in every language (decision 0139, item 11). English and Chinese are in the
//! client. The other languages are too as far as the first window goes ([`add_in`]), and the rest of one comes from the
//! workspace once somebody is signed in ([`crate::tongue`], decision 0155). What a language does not have is said in
//! English. A text is an ICU message: words, `{name}`, and `{count, plural, one {# file} other {# files}}` or
//! `{kind, select, a {…} other {…}}`, as in the page's catalogs.
//!
//! Each crate that draws adds its two files with [`add`], from its `init`, and tests them with [`check`].

use gpui::SharedString;
use std::{
    collections::{BTreeSet, HashMap},
    sync::{LazyLock, Mutex, RwLock},
};

use crate::{
    flow::led,
    wording::{self, Entries},
};

/// The languages of the workspace, in the order its page lists them (`interfaceLanguages` of `platform/core`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    Chinese,
    Taiwanese,
    HongKong,
    Japanese,
    Korean,
    French,
    German,
    Spanish,
    Catalan,
    Italian,
    Portuguese,
    Russian,
    Polish,
    Slovak,
    Indonesian,
    Vietnamese,
    Arabic,
    Persian,
}

/// Each by its tag and by its own name.
const LANGUAGES: [(Language, &str, &str); 19] = [
    (Language::English, "en-US", "English"),
    (
        Language::Chinese,
        "zh-CN",
        "\u{7b80}\u{4f53}\u{4e2d}\u{6587}",
    ),
    (
        Language::Taiwanese,
        "zh-TW",
        "\u{7e41}\u{9ad4}\u{4e2d}\u{6587}",
    ),
    (
        Language::HongKong,
        "zh-HK",
        "\u{7e41}\u{9ad4}\u{4e2d}\u{6587}\u{ff08}\u{9999}\u{6e2f}\u{ff09}",
    ),
    (Language::Japanese, "ja-JP", "\u{65e5}\u{672c}\u{8a9e}"),
    (Language::Korean, "ko-KR", "\u{d55c}\u{ad6d}\u{c5b4}"),
    (Language::French, "fr-FR", "Fran\u{e7}ais"),
    (Language::German, "de-DE", "Deutsch"),
    (Language::Spanish, "es-ES", "Espa\u{f1}ol"),
    (Language::Catalan, "ca-ES", "Catal\u{e0}"),
    (Language::Italian, "it-IT", "Italiano"),
    (Language::Portuguese, "pt-BR", "Portugu\u{ea}s (Brasil)"),
    (
        Language::Russian,
        "ru-RU",
        "\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}",
    ),
    (Language::Polish, "pl-PL", "Polski"),
    (Language::Slovak, "sk-SK", "Sloven\u{10d}ina"),
    (Language::Indonesian, "id-ID", "Bahasa Indonesia"),
    (Language::Vietnamese, "vi-VN", "Ti\u{1ebf}ng Vi\u{1ec7}t"),
    (
        Language::Arabic,
        "ar-SA",
        "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}",
    ),
    (
        Language::Persian,
        "fa-IR",
        "\u{641}\u{627}\u{631}\u{633}\u{6cc}",
    ),
];
/// A language by its own name, or its tag where the workspace does not know it.
pub fn language_name(tag: &str) -> SharedString {
    let own = LANGUAGES.iter().find(|(_, known, _)| *known == tag);
    own.map_or(tag, |(_, _, name)| name).to_owned().into()
}

type Texts = HashMap<String, String>;
static TEXTS: LazyLock<RwLock<HashMap<Language, Texts>>> = LazyLock::new(|| {
    let own = [
        (Language::English, include_str!("../texts/en.json")),
        (Language::Chinese, include_str!("../texts/zh-CN.json")),
    ];
    RwLock::new(own.map(|(language, file)| (language, parse(file))).into())
});

#[cfg(feature = "testing")]
thread_local! {
    /// The ids that were asked for on this thread and have no text: a tour fails by them, for it cannot read its pictures.
    static LOST: std::cell::RefCell<BTreeSet<String>> = const { std::cell::RefCell::new(BTreeSet::new()) };
    static FOREIGN: std::cell::RefCell<BTreeSet<String>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}
/// Takes the ids whose text was shown in English, for the language that was asked for has none.
#[cfg(feature = "testing")]
pub fn foreign() -> BTreeSet<String> {
    FOREIGN.take()
}
/// Takes the ids that stood on the screen instead of a text.
#[cfg(feature = "testing")]
pub fn lost() -> BTreeSet<String> {
    LOST.take()
}
/// Notes a text that shows the names of its values, since nobody gave them.
#[cfg(feature = "testing")]
fn lacks(id: &str, message: &str) {
    let names = values(message).collect::<Vec<_>>().join(", ");
    if !names.is_empty() {
        LOST.with_borrow_mut(|lost| lost.insert(format!("{id} without {names}")));
    }
}

fn parse(file: &str) -> Texts {
    serde_json::from_str(file).expect("texts are JSON")
}

/// Adds a crate's texts. An id belongs to one crate: it begins with the app's name. They are all added before a
/// workspace opens, so that an organization's words reach every one.
pub fn add(english: &'static str, chinese: &'static str) {
    let mut all = TEXTS.write().unwrap();
    for (language, file) in [(Language::English, english), (Language::Chinese, chinese)] {
        all.entry(language).or_default().extend(parse(file));
    }
}

/// The ids of a language's texts by their words, for what has kept the words and not the id.
pub(crate) fn ids(language: Language) -> HashMap<String, String> {
    let all = TEXTS.read().unwrap();
    let texts = all.get(&language).into_iter().flatten();
    texts
        .map(|(id, words)| (words.clone(), id.clone()))
        .collect()
}

/// Adds the texts of one language for what is shown before anybody is signed in.
pub fn add_in(language: Language, file: &'static str) {
    let mut all = TEXTS.write().unwrap();
    all.entry(language).or_default().extend(parse(file));
}

/// The first window can bring a few more labels along on demand. They never
/// replace a workspace's translations or mark its full language as learned.
pub fn add_fallbacks(language: Language, labels: HashMap<String, String>) {
    let mut all = TEXTS.write().unwrap();
    let texts = all.entry(language).or_default();
    for (id, text) in labels {
        texts.entry(id).or_insert(text);
    }
}

/// Adds the texts of a language that came from the workspace, each with the English it was written for. The workspace
/// may be of another age than the client: a text whose English is not the client's is left out, and one that asks for
/// other values than the client gives. One without English is of what the client has none for either, since the server
/// says it.
pub(crate) fn learn(
    language: Language,
    part: &'static str,
    texts: HashMap<String, (String, String)>,
) {
    // What is laid over the texts is taken off first, for the English under it is what the client was made with. What
    // comes later of a language that is spoken leaves it: no organization has words for that.
    if part.is_empty() {
        lay(None);
    }
    let mut all = TEXTS.write().unwrap();
    let english = &all[&Language::English];
    let fits = |id: &String, source: &String, text: &String| {
        let own = match english.get(id) {
            Some(own) => own == source && arguments(source) == arguments(text),
            None => source.is_empty(),
        };
        own && !text.trim().is_empty()
    };
    let texts = texts.into_iter();
    let good = texts.filter(|(id, (source, text))| fits(id, source, text));
    let good: Texts = good.map(|(id, (_, text))| (id, text)).collect();
    all.entry(language).or_default().extend(good);
    drop(all);
    LEARNED.lock().unwrap().push((language, part));
}

/// The languages whose texts came from the workspace since the client was started, by the file they were in.
static LEARNED: Mutex<Vec<(Language, &str)>> = Mutex::new(vec![]);
/// Whether what stands apart of a language came ([`crate::tongue::also`]).
pub fn learned(language: Language, part: &str) -> bool {
    LEARNED.lock().unwrap().contains(&(language, part))
}
/// Whether a language can be spoken now, in every app.
pub fn knows(language: Language) -> bool {
    language.is_brought() || learned(language, "")
}

/// The client's own texts that an organization's stand in the place of, and nothing where it had none.
type Under = (Language, Vec<(String, Option<String>)>);
static UNDER: Mutex<Option<Under>> = Mutex::new(None);

/// Puts an organization's words in the place of the client's in one language, or takes them away again.
pub(crate) fn lay(own: Option<(Language, Entries)>) {
    let (mut under, mut all) = (UNDER.lock().unwrap(), TEXTS.write().unwrap());
    if let Some((language, before)) = under.take() {
        let texts = all.entry(language).or_default();
        for (id, text) in before {
            match text {
                Some(text) => texts.insert(id, text),
                None => texts.remove(&id),
            };
        }
    }
    let Some((language, entries)) = own else {
        return;
    };
    let own = wording::matched(all[&Language::English].iter(), &entries);
    let texts = all.entry(language).or_default();
    let packed = own.into_iter().map(|(id, text)| {
        let before = texts.insert(id.clone(), text);
        (id, before)
    });
    *under = Some((language, packed.collect()));
}

/// What a text is given.
#[derive(Clone, Debug)]
pub enum Given {
    Words(String),
    Count(i64),
}
impl From<&str> for Given {
    fn from(words: &str) -> Self {
        Self::Words(words.to_owned())
    }
}
impl From<&String> for Given {
    fn from(words: &String) -> Self {
        Self::Words(words.clone())
    }
}
impl From<String> for Given {
    fn from(words: String) -> Self {
        Self::Words(words)
    }
}
impl From<SharedString> for Given {
    fn from(words: SharedString) -> Self {
        Self::Words(words.into())
    }
}
impl From<i64> for Given {
    fn from(count: i64) -> Self {
        Self::Count(count)
    }
}
impl From<usize> for Given {
    fn from(count: usize) -> Self {
        Self::Count(count as i64)
    }
}

impl Language {
    pub const ALL: [Self; 19] = {
        let mut all = [Self::English; 19];
        let mut at = 0;
        while at < all.len() {
            all[at] = LANGUAGES[at].0;
            at += 1;
        }
        all
    };

    fn own(self) -> &'static (Self, &'static str, &'static str) {
        &LANGUAGES[self as usize]
    }
    /// The tag the server knows it by.
    pub fn tag(self) -> &'static str {
        self.own().1
    }
    /// Its name in itself, for the list of languages.
    pub fn name(self) -> &'static str {
        self.own().2
    }
    /// Whether all its texts are in the client. Those of another come from the workspace.
    pub fn is_brought(self) -> bool {
        matches!(self, Self::English | Self::Chinese)
    }
    /// Whether it is one of those written in Chinese characters alone, with their signs and their spaces.
    pub fn is_chinese(self) -> bool {
        matches!(self, Self::Chinese | Self::Taiwanese | Self::HongKong)
    }
    /// Whether it is written in Latin or Cyrillic letters. The others are taller, and none of them is slanted.
    pub fn is_low(self) -> bool {
        !self.is_chinese()
            && !matches!(
                self,
                Self::Japanese | Self::Korean | Self::Arabic | Self::Persian
            )
    }
    /// What stands between two sentences.
    pub fn between_sentences(self) -> &'static str {
        if self.is_chinese() || self == Self::Japanese {
            ""
        } else {
            " "
        }
    }
    /// The comma between names that are not joined by a word.
    pub fn comma(self) -> &'static str {
        match self {
            Self::Chinese | Self::Taiwanese | Self::HongKong | Self::Japanese => "\u{3001}",
            Self::Arabic | Self::Persian => "\u{60c} ",
            _ => ", ",
        }
    }
    /// The short word for it in the name of a file.
    pub fn short(self) -> &'static str {
        self.tag().split('-').next().unwrap_or_default()
    }
    /// Whether it is read from right to left.
    pub fn is_from_the_right(self) -> bool {
        matches!(self, Self::Arabic | Self::Persian)
    }

    /// The one of a tag, where there is one: `zh-Hant-HK`, `pt_PT.UTF-8`, `fr`.
    pub fn known(tag: &str) -> Option<Self> {
        let tag = tag.split('.').next().unwrap_or_default();
        let tag = tag.replace('_', "-").to_ascii_lowercase();
        let mut parts = tag.split('-');
        let language = parts.next()?;
        if language == "zh" {
            let rest: Vec<_> = parts.collect();
            let is = |part: &str| rest.contains(&part);
            return Some(match () {
                () if is("hk") || is("mo") => Self::HongKong,
                () if is("tw") || is("hant") => Self::Taiwanese,
                () => Self::Chinese,
            });
        }
        let known = LANGUAGES.iter().find(|(_, known, _)| {
            known.split('-').next() == Some(language) && !known.starts_with("zh")
        });
        known.map(|(known, _, _)| *known)
    }

    /// The first of the person's languages there are texts in, and English where there is none.
    pub fn of(preferred: impl IntoIterator<Item = String>) -> Self {
        let found = preferred.into_iter().find_map(|tag| Self::known(&tag));
        found.unwrap_or(Self::English)
    }

    pub fn of_system() -> Self {
        Self::of(sys_locale::get_locales())
    }

    fn message(self, id: &str) -> Option<String> {
        self.written(id).map(|(_, message)| message)
    }
    /// The text of an id, and the language it is in: English where this one has none.
    fn written(self, id: &str) -> Option<(Self, String)> {
        let all = TEXTS.read().unwrap();
        let said = |language: Self| Some((language, all.get(&language)?.get(id)?.clone()));
        said(self).or_else(|| {
            let english = said(Self::English)?;
            #[cfg(feature = "testing")]
            FOREIGN.with_borrow_mut(|foreign| foreign.insert(id.to_owned()));
            Some(english)
        })
    }

    /// The text of an id. An id without a text is a mistake the tests find; it shows itself instead of nothing.
    pub fn text(self, id: &str) -> SharedString {
        let message = self.message_or_id(id);
        #[cfg(feature = "testing")]
        lacks(id, &message);
        message.into()
    }
    /// Whether there is a text of this id.
    pub fn has(self, id: &str) -> bool {
        self.message(id).is_some()
    }
    fn message_or_id(self, id: &str) -> String {
        self.message(id).unwrap_or_else(|| {
            #[cfg(feature = "testing")]
            LOST.with_borrow_mut(|lost| lost.insert(id.to_owned()));
            id.to_owned()
        })
    }

    /// A text by an id that may have none, such as one made from what the server names.
    pub fn text_if(self, id: &str) -> Option<SharedString> {
        let message = self.message(id)?;
        #[cfg(feature = "testing")]
        lacks(id, &message);
        Some(message.into())
    }
    /// Whether the text of this id is asked for with values: without them it shows their names in braces.
    pub fn takes_values(self, id: &str) -> bool {
        self.message(id)
            .is_some_and(|message| values(&message).next().is_some())
    }

    pub fn text_with(self, id: &str, given: &[(&str, Given)]) -> SharedString {
        let (language, message) = self
            .written(id)
            .unwrap_or_else(|| (self, self.message_or_id(id)));
        let mut out = String::new();
        // A text that is English here counts as English does.
        language.write(&message, given, None, &mut out);
        #[cfg(feature = "testing")]
        for name in values(&message) {
            // What another case of the message is given need not be there.
            let braced = format!("{{{name}}}");
            if out.contains(&braced) && !given.iter().any(|(given, _)| *given == name) {
                lacks(id, &braced);
            }
        }
        match self {
            _ if self.is_chinese() && !given.is_empty() => spaced(&out).into(),
            _ if self.is_from_the_right() => led(out).into(),
            _ => out.into(),
        }
    }

    /// CLDR's plural category of a whole number.
    fn plural(self, count: i64) -> &'static str {
        let count = count.unsigned_abs();
        let (ten, hundred) = (count % 10, count % 100);
        let teens = (11..=14).contains(&hundred);
        let is_millions = count != 0 && count.is_multiple_of(1_000_000);
        match self {
            Self::English | Self::German if count == 1 => "one",
            Self::French | Self::Portuguese if count <= 1 => "one",
            Self::Spanish | Self::Catalan | Self::Italian if count == 1 => "one",
            Self::French | Self::Portuguese | Self::Spanish | Self::Catalan | Self::Italian
                if is_millions =>
            {
                "many"
            }
            Self::Persian if count <= 1 => "one",
            Self::Russian if ten == 1 && hundred != 11 => "one",
            Self::Russian | Self::Polish if (2..=4).contains(&ten) && !teens => "few",
            Self::Polish | Self::Slovak if count == 1 => "one",
            Self::Russian | Self::Polish => "many",
            Self::Slovak if (2..=4).contains(&count) => "few",
            Self::Arabic => match (count, hundred) {
                (0, _) => "zero",
                (1, _) => "one",
                (2, _) => "two",
                (_, 3..=10) => "few",
                (_, 11..) => "many",
                _ => "other",
            },
            _ => "other",
        }
    }

    /// Writes a message with what is given. `number` is what `#` stands for: the number of the plural around it.
    fn write(self, message: &str, given: &[(&str, Given)], number: Option<&str>, out: &mut String) {
        let mut rest = message;
        while let Some(at) = rest.find(['{', '#']) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix('#') {
                out.push_str(number.unwrap_or("#"));
                rest = after;
                continue;
            }
            let Some(end) = closing(rest) else {
                break;
            };
            let argument = &rest[1..end];
            rest = &rest[end + 1..];
            let mut parts = argument.splitn(3, ',').map(str::trim);
            let name = parts.next().unwrap_or_default();
            let value = given
                .iter()
                .find_map(|(given, value)| (*given == name).then_some(value));
            match (value, parts.next(), parts.next()) {
                (Some(value), Some(kind), Some(cases)) => {
                    let (key, exact, number) = match value {
                        Given::Count(count) if kind == "plural" => (
                            self.plural(*count),
                            format!("={count}"),
                            Some(grouped(*count)),
                        ),
                        // A number that comes as words, such as one with a fraction, which every language that tells
                        // them apart counts as "other" or has the same words for.
                        Given::Words(words) if kind == "plural" => {
                            let whole = words.parse().map_or("other", |count| self.plural(count));
                            (whole, format!("={words}"), Some(words.clone()))
                        }
                        Given::Count(count) => ("other", count.to_string(), Some(grouped(*count))),
                        Given::Words(words) => (words.as_str(), String::new(), None),
                    };
                    let cases = cases_of(cases);
                    let case = [exact.as_str(), key, "other"]
                        .into_iter()
                        .find_map(|key| cases.iter().find(|(name, _)| *name == key));
                    if let Some((_, case)) = case {
                        self.write(case, given, number.as_deref(), out);
                    }
                }
                (Some(Given::Words(words)), ..) => out.push_str(words),
                (Some(Given::Count(count)), ..) => out.push_str(&grouped(*count)),
                (None, ..) => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
            }
        }
        out.push_str(rest);
    }
}

/// Chinese sets a space between its characters and a Latin word or a number beside them. A message has them where it
/// was written, and this puts them around what it was given, as the page does (`platform/client-core/src/i18n`).
fn spaced(text: &str) -> String {
    let han = |letter: char| ('\u{4e00}'..='\u{9fff}').contains(&letter);
    let mut out = String::with_capacity(text.len() + 8);
    let mut before = None;
    for letter in text.chars() {
        let meets = before.is_some_and(|before: char| {
            han(before) && letter.is_ascii_alphanumeric()
                || before.is_ascii_alphanumeric() && han(letter)
        });
        if meets {
            out.push(' ');
        }
        out.push(letter);
        before = Some(letter);
    }
    out
}

/// A whole number with its thousands apart, as the person who is here reads numbers.
pub fn grouped(count: i64) -> String {
    crate::formats::numbers().number(&count.to_string())
}

/// The place of the brace that closes the one `text` begins with.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    text.char_indices().find_map(|(at, letter)| {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(at)
    })
}

/// `one {# file} other {# files}` as its cases.
fn cases_of(mut text: &str) -> Vec<(&str, &str)> {
    let mut cases = vec![];
    while let Some(at) = text.find('{') {
        let Some(end) = closing(&text[at..]) else {
            break;
        };
        cases.push((text[..at].trim(), &text[at + 1..at + end]));
        text = &text[at + end + 1..];
    }
    cases
}

/// The names a message is given values by.
pub(crate) fn arguments(message: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = message;
    while let Some(at) = rest.find('{') {
        let Some(end) = closing(&rest[at..]) else {
            break;
        };
        let mut parts = rest[at + 1..at + end].splitn(3, ',').map(str::trim);
        names.insert(parts.next().unwrap_or_default().to_owned());
        if let Some(cases) = parts.nth(1) {
            for (_, case) in cases_of(cases) {
                names.extend(arguments(case));
            }
        }
        rest = &rest[at + end + 1..];
    }
    names
}

/// The same without what a message shows in braces of its own, as `'{{name}}'`.
fn values(message: &str) -> impl Iterator<Item = String> {
    arguments(message).into_iter().filter(|name| {
        name.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

/// What a crate's test asks of its texts: the same ids and arguments in every language, and a text for every id its
/// code names, its own or a shared one. `prefixes` are the beginnings of the crate's ids; a string in the code that
/// begins with one, or with `ui.`, is an id.
pub fn check(english: &str, chinese: &str, code: &[&str], prefixes: &[&str]) {
    let (english, chinese) = (parse(english), parse(chinese));
    let ids = |texts: &Texts| texts.keys().cloned().collect::<BTreeSet<_>>();
    assert_eq!(
        ids(&english),
        ids(&chinese),
        "both languages have the same ids"
    );
    for (id, text) in &english {
        assert!(
            prefixes.iter().any(|prefix| id.starts_with(prefix)),
            "{id} is another crate's"
        );
        for text in [text, &chinese[id]] {
            assert!(!text.trim().is_empty(), "{id}");
            assert_eq!(
                text.matches('{').count(),
                text.matches('}').count(),
                "{id}: {text}"
            );
        }
        assert_eq!(arguments(text), arguments(&chinese[id]), "{id}");
    }
    let shared = parse(include_str!("../texts/en.json"));
    for code in code {
        for word in code.split('"').skip(1).step_by(2) {
            let plain = word
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.');
            let ours = prefixes.iter().any(|prefix| word.starts_with(prefix));
            if plain && !word.ends_with('.') && (ours || word.starts_with("ui.")) {
                assert!(
                    english.contains_key(word) || shared.contains_key(word),
                    "the code names {word}, which has no text"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::PoisonError;

    #[test]
    fn chinese_sets_a_space_around_what_is_latin() {
        assert_eq!(
            spaced("\u{548c}Grace Hopper\u{7684}3\u{4e2a}\u{4f1a}\u{8bae}"),
            "\u{548c} Grace Hopper \u{7684} 3 \u{4e2a}\u{4f1a}\u{8bae}"
        );
        // What has its space keeps the one, and what stands beside a sign gets none.
        assert_eq!(
            spaced("\u{7b2c} 2 \u{6b21}\u{ff0c}ok"),
            "\u{7b2c} 2 \u{6b21}\u{ff0c}ok"
        );
    }

    #[test]
    fn the_shared_texts() {
        check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("fields.rs"),
                include_str!("report.rs"),
                include_str!("markdown.rs"),
                include_str!("markdown/pages.rs"),
                include_str!("markdown/diagram.rs"),
                include_str!("parts.rs"),
                include_str!("passage.rs"),
                include_str!("quiet.rs"),
                include_str!("cited.rs"),
                include_str!("collect.rs"),
                include_str!("board.rs"),
                include_str!("cards.rs"),
                include_str!("form.rs"),
                include_str!("records.rs"),
                include_str!("share.rs"),
                include_str!("workspace.rs"),
                include_str!("start.rs"),
                include_str!("start/gallery.rs"),
                include_str!("start/published.rs"),
                include_str!("start/recent.rs"),
                include_str!("stopped.rs"),
                include_str!("when.rs"),
                include_str!("voice/player.rs"),
                include_str!("voice/recorder.rs"),
            ],
            &["ui."],
        );
    }

    /// Whoever lays words over the texts does it for the whole program: two tests would take away each other's.
    static LAYS: Mutex<()> = Mutex::new(());

    #[test]
    fn an_organizations_words_stand_over_the_clients_and_go_again() {
        let _alone = LAYS.lock().unwrap_or_else(PoisonError::into_inner);
        add(
            r#"{"laid.trash": "Trash", "laid.from": "From {who}"}"#,
            r#"{"laid.trash": "T", "laid.from": "F {who}"}"#,
        );
        let entry = |source: &str, text: &str| wording::Entry {
            source: source.into(),
            text: text.into(),
        };
        let entries: Entries = [
            ("laid.one".to_owned(), entry("Trash", "Bin")),
            ("laid.two".to_owned(), entry("From {who}", "By {who}")),
        ]
        .into();
        let said = |language: Language| {
            let from = language.text_with("laid.from", &[("who", "Ada".into())]);
            [language.text("laid.trash"), from].map(|text| text.to_string())
        };
        lay(Some((Language::Chinese, entries.clone())));
        assert_eq!(said(Language::Chinese), ["Bin", "By Ada"]);
        assert_eq!(said(Language::English), ["Trash", "From Ada"]);
        // Those of another language take their place, though the English that they are known by is laid over too.
        lay(Some((Language::English, entries.clone())));
        assert_eq!(said(Language::Chinese), ["T", "F Ada"]);
        assert_eq!(said(Language::English), ["Bin", "By Ada"]);
        lay(Some((Language::English, entries)));
        assert_eq!(said(Language::English), ["Bin", "By Ada"]);
        lay(None);
        assert_eq!(said(Language::English), ["Trash", "From Ada"]);
    }

    #[test]
    fn a_message_counts_and_chooses() {
        let say = |language: Language, message: &str, given: &[(&str, Given)]| {
            let mut out = String::new();
            language.write(message, given, None, &mut out);
            out
        };
        let files = "{n, plural, =0 {Nothing} one {# file by {who}} other {# files by {who}}} #1";
        let who = ("who", Given::from("Ada {x}"));
        for (count, expected) in [
            (0, "Nothing #1"),
            (1, "1 file by Ada {x} #1"),
            (1200, "1,200 files by Ada {x} #1"),
        ] {
            assert_eq!(
                say(
                    Language::English,
                    files,
                    &[("n", Given::Count(count)), who.clone()]
                ),
                expected
            );
        }
        assert_eq!(
            say(Language::Chinese, files, &[("n", 1usize.into()), who]),
            "1 files by Ada {x} #1"
        );
        let minutes = "{n, plural, one {# minute} other {# minutes}}";
        for (count, expected) in [("1", "1 minute"), ("2.5", "2.5 minutes")] {
            let given = [("n", Given::from(count))];
            assert_eq!(say(Language::English, minutes, &given), expected);
        }
        let kind = "{kind, select, a {first} other {rest}}";
        assert_eq!(
            say(Language::English, kind, &[("kind", "a".into())]),
            "first"
        );
        assert_eq!(
            say(Language::English, kind, &[("kind", "z".into())]),
            "rest"
        );
        assert_eq!(arguments(files), ["n", "who"].map(str::to_owned).into());
    }

    /// A walk fails by a text that shows the name of a value in braces, and not by one that writes braces on purpose.
    #[test]
    fn a_text_without_its_values_is_noted() {
        let braces = r#"{"texts.pause": "Pause {agent}", "texts.write": "Write {{name}}", "texts.plain": "Pause"}"#;
        add(braces, braces);
        let english = Language::English;
        assert!(english.takes_values("texts.pause"));
        assert!(!english.takes_values("texts.write") && !english.takes_values("texts.plain"));
        lost();
        english.text_with("texts.pause", &[("agent", "Juniper".into())]);
        english.text("texts.write");
        english.text_if("texts.plain");
        assert!(lost().is_empty());
        english.text("texts.pause");
        assert_eq!(
            lost().into_iter().collect::<Vec<_>>(),
            ["texts.pause without agent"]
        );
        english.text_with("texts.pause", &[("name", "Juniper".into())]);
        assert_eq!(lost().len(), 1);
    }

    #[test]
    fn the_first_language_there_is() {
        let of = |tags: &[&str]| Language::of(tags.iter().map(|tag| tag.to_string()));
        assert_eq!(of(&["nl-NL", "zh-Hans-CN", "en-US"]), Language::Chinese);
        assert_eq!(of(&["fr-CA", "en-US"]), Language::French);
        assert_eq!(of(&["en_GB.UTF-8"]), Language::English);
        assert_eq!(
            (of(&["nl-NL"]), of(&["C"]), of(&[])),
            (Language::English, Language::English, Language::English)
        );
        for (tag, language) in [
            ("zh-Hant", Language::Taiwanese),
            ("zh-Hant-MO", Language::HongKong),
            ("zh_TW.UTF-8", Language::Taiwanese),
            ("zh-SG", Language::Chinese),
            ("pt-PT", Language::Portuguese),
        ] {
            assert_eq!(Language::known(tag), Some(language), "{tag}");
        }
        for language in Language::ALL {
            assert_eq!(Language::known(language.tag()), Some(language));
        }
    }

    /// The numbers and their categories are `Intl.PluralRules`'.
    #[test]
    fn every_language_counts_its_own_way() {
        let numbers = [0, 1, 2, 3, 5, 11, 12, 21, 22, 25, 101, 102, 111, 1_000_000];
        let one = "one other other other other other other other other other other other other";
        for (language, said) in [
            (Language::English, format!("other {one}")),
            (Language::German, format!("other {one}")),
            (
                Language::French,
                format!("one {}many", one.strip_suffix("other").unwrap()),
            ),
            (
                Language::Spanish,
                format!("other {}many", one.strip_suffix("other").unwrap()),
            ),
            (Language::Persian, format!("one {one}")),
            (Language::Japanese, ["other"; 14].join(" ")),
            (
                Language::Russian,
                "many one few few many many many one few many one few many many".into(),
            ),
            (
                Language::Polish,
                "many one few few many many many many few many many few many many".into(),
            ),
            (
                Language::Slovak,
                "other one few few other other other other other other other other other other"
                    .into(),
            ),
            (
                Language::Arabic,
                "zero one two few few many many many many many other other many other".into(),
            ),
        ] {
            let own = numbers.map(|number| language.plural(number)).join(" ");
            assert_eq!(own, said, "{language:?}");
        }
    }

    /// What the workspace hands out may be older or newer than the client.
    #[test]
    fn a_language_is_learned_as_far_as_it_fits() {
        let _alone = LAYS.lock().unwrap_or_else(PoisonError::into_inner);
        add(
            r#"{"learned.open": "Open", "learned.from": "From {who}", "learned.files": "{n, plural, one {# file} other {# files}}"}"#,
            r#"{"learned.open": "O", "learned.from": "F {who}", "learned.files": "{n} F"}"#,
        );
        let text = |source: &str, text: &str| (source.to_owned(), text.to_owned());
        let german = Language::German;
        learn(
            german,
            "",
            [
                ("learned.open".to_owned(), text("Open", "\u{d6}ffnen")),
                ("learned.from".to_owned(), text("From {who}", "Von {name}")),
                (
                    "learned.files".to_owned(),
                    text("{n, plural, one {# file} other {# old}}", "{n} Dateien"),
                ),
                ("learned.gone".to_owned(), text("Gone", "Weg")),
            ]
            .into(),
        );
        // What the server says in English, in a file of its own that comes later.
        let named = ("learned.step".to_owned(), text("", "Datei lesen"));
        assert!(knows(german) && !learned(german, "names"));
        learn(german, "names", [named].into());
        assert!(learned(german, "names"));
        let step = german.text_if("learned.step");
        assert_eq!(step.unwrap(), "Datei lesen");
        foreign();
        assert_eq!(german.text("learned.open"), "\u{d6}ffnen");
        assert!(foreign().is_empty() && !german.has("learned.gone"));
        // The rest is said in English, and counted so.
        let ada = [("who", "Ada".into())];
        assert_eq!(german.text_with("learned.from", &ada), "From Ada");
        let files = german.text_with("learned.files", &[("n", 1usize.into())]);
        assert_eq!(files, "1 file");
        assert_eq!(foreign().len(), 2);
        // An organization's words stand over both, and leave them as they were.
        let entry = |source: &str, text: &str| wording::Entry {
            source: source.into(),
            text: text.into(),
        };
        let entries: Entries = [
            ("learned.one".to_owned(), entry("Open", "Auf")),
            ("learned.two".to_owned(), entry("From {who}", "Durch {who}")),
        ]
        .into();
        lay(Some((german, entries)));
        assert_eq!(german.text("learned.open"), "Auf");
        assert_eq!(german.text_with("learned.from", &ada), "Durch Ada");
        lay(None);
        assert_eq!(german.text("learned.open"), "\u{d6}ffnen");
        assert_eq!(german.text_with("learned.from", &ada), "From Ada");
    }
}
