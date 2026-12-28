//! What an organization says in its own words: the pack of texts it published over the page's (`organizationText` of
//! `platform/client-core/src/i18n`). A pack names the page's texts, by their ids and their English, and the client's
//! have ids of their own; so a text of the client is said in the organization's words where the page has the same
//! English in the same module. Where that leaves a doubt, the client's own text stays.
//!
//! [`crate::texts::lay`] writes them into the texts once, so that asking for a text costs what it did before. A whole
//! language could come the same way, as a pack that has every text.

use crate::{Calls, Language, Words, Workspace, texts};
use gpui::{App, Context, Global};
use ows_client::{Api, CallError, Store};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

/// The texts of one version of a pack, which any member may read.
const READ: &str = "localization.catalog.texts";
/// Its name among the answers that are kept.
const KEPT: &str = "wording";

/// What the page says in English, and what the organization says for it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entry {
    pub source: String,
    pub text: String,
}
pub type Entries = HashMap<String, Entry>;

/// A version of the organization's texts. One that was published never changes.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Pack {
    revision: String,
    entries: Entries,
}

/// The language and the version that `catalogRevision` names, or nothing where the release's own texts hold.
fn named(revision: &str) -> Option<(&str, u64)> {
    let mut parts = revision.strip_prefix("pack:")?.split(':');
    let (locale, version) = (parts.next()?, parts.next()?.parse().ok()?);
    parts.next().is_some().then_some((locale, version))
}

/// The pack that holds, from this computer where it was read before.
pub fn read(api: &Api, store: &Store, revision: &str) -> Result<Option<Pack>, CallError> {
    let Some((locale, version)) = named(revision) else {
        return Ok(None);
    };
    let address = api.address().to_string();
    let kept = store.answer::<Pack>(&address, KEPT);
    if let Some(kept) = kept.filter(|kept| kept.revision == revision) {
        return Ok(Some(kept));
    }
    let input = json!({ "locale": locale, "version": version });
    let answer = api.call_value(READ, &input)?;
    let entries = Entries::deserialize(&answer["entries"])
        .map_err(|error| CallError::Unreadable(error.to_string()))?;
    let revision = revision.to_owned();
    let pack = Pack { revision, entries };
    store.keep(&address, KEPT, &pack);
    Ok(Some(pack))
}

/// The version that is shown, or that was asked for last, and the language it was for.
#[derive(Clone, PartialEq)]
struct Shown(String, Language);
impl Global for Shown {}

/// Says everything in the words of this pack, or in the client's own again.
pub fn wear(pack: Option<Pack>, cx: &mut App) {
    let revision = pack.as_ref().map_or("", |pack| &pack.revision).to_owned();
    let language = cx.language();
    // A pack is of one language, and the client may speak another: that of this computer.
    let pack =
        pack.filter(|pack| named(&pack.revision).is_some_and(|(tag, _)| tag == language.tag()));
    texts::lay(pack.map(|pack| (language, pack.entries)));
    cx.set_global(Shown(revision, language));
    cx.refresh_windows();
}

/// Follows what the workspace says of the person's language: another version is read, and shown when it is there.
pub fn follow<V: 'static>(revision: &str, cx: &mut Context<V>) {
    let revision = named(revision).map_or("", |_| revision);
    let asked = Shown(revision.to_owned(), cx.language());
    if cx.try_global::<Shown>() == Some(&asked) {
        return;
    }
    if revision.is_empty() {
        return wear(None, cx);
    }
    cx.set_global(asked.clone());
    let (store, revision) = (Workspace::of(cx).store.clone(), revision.to_owned());
    cx.work(
        move |api| read(&api, &store, &revision),
        move |_, answer, cx| {
            // Another was asked for meanwhile.
            if cx.try_global::<Shown>() != Some(&asked) {
                return;
            }
            match answer {
                Ok(pack) => wear(pack, cx),
                // It is asked for again the next time.
                Err(_) => cx.set_global(Shown(String::new(), asked.1)),
            }
        },
    );
}

/// The modules of the page whose texts a part of the client shows, where they are not of the same name. What every
/// app shares is `workspace` there.
fn modules(own: &str) -> &'static [&'static str] {
    match own {
        "shell" => &["localization", "identity", "notifications", "organization"],
        "notices" => &["notifications", "identity"],
        "security" => &["identity"],
        "groups" => &["organization"],
        "todos" => &["calendar"],
        "files" => &["drive"],
        "agents" | "knowledge" => &["copilot"],
        _ => &[],
    }
}

/// What the organization says for one of the client's texts, of those entries that have its English.
fn own<'a>(id: &str, same: &[(&'a str, &'a Entry)]) -> Option<&'a str> {
    let first = |id: &'_ str| id.split('.').next().unwrap_or_default().to_owned();
    let last = |id: &str| id.rsplit('.').next().unwrap_or_default().to_lowercase();
    let module = first(id);
    let places = [module.as_str()].into_iter();
    let places = places.chain(modules(&module).iter().copied());
    let found = places.chain(["workspace"]).find_map(|place| {
        let there = same.iter().filter(|(page, _)| first(page) == place);
        let there: Vec<_> = there.collect();
        (!there.is_empty()).then_some(there)
    })?;
    let text = found[0].1.text.as_str();
    if found.iter().all(|(_, one)| one.text == text) {
        return Some(text);
    }
    // The page says the same English in two ways here, such as a verb and a state: only its own name tells them apart.
    let mut alike = found.iter().filter(|(page, _)| last(page) == last(id));
    let one = alike.next()?;
    alike.next().is_none().then_some(one.1.text.as_str())
}

/// A text as the client writes one. ICU writes an apostrophe twice, and sets signs apart with a single one, which the
/// client does not do: such a text is left out.
fn plain(text: &str) -> Option<String> {
    let quotes = ["'{", "'}", "'#", "'|", "'<"];
    (!quotes.iter().any(|quoted| text.contains(quoted))).then(|| text.replace("''", "'"))
}

/// The organization's words for the client's texts, by the client's ids. `english` is what the client was made with.
pub(crate) fn matched<'a>(
    english: impl Iterator<Item = (&'a String, &'a String)>,
    entries: &Entries,
) -> Vec<(String, String)> {
    let mut by_english = HashMap::<String, Vec<(&str, &Entry)>>::new();
    for (id, entry) in entries {
        if let Some(source) = plain(&entry.source) {
            by_english.entry(source).or_default().push((id, entry));
        }
    }
    let matched = english.filter_map(|(id, english)| {
        let text = plain(own(id, by_english.get(english)?)?)?;
        // What is given to the one must be all that the other asks for.
        let fits = !text.trim().is_empty() && texts::arguments(english) == texts::arguments(&text);
        fits.then(|| (id.clone(), text))
    });
    matched.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(entries: &[(&str, &str, &str)]) -> Entries {
        let entry = |source: &str, text: &str| Entry {
            source: source.into(),
            text: text.into(),
        };
        let entries = entries.iter();
        let entries = entries.map(|(id, source, text)| (id.to_string(), entry(source, text)));
        entries.collect()
    }
    fn say(id: &str, english: &str, entries: &[(&str, &str, &str)]) -> Option<String> {
        let (id, english) = (id.to_owned(), english.to_owned());
        let texts = [(&id, &english)].into_iter();
        let said = matched(texts, &pack(entries)).pop();
        said.map(|(_, text)| text)
    }

    #[test]
    fn a_revision_names_a_language_and_a_version() {
        assert_eq!(named("pack:zh-CN:12:0f3a"), Some(("zh-CN", 12)));
        for other in ["bundled", "", "pack:zh-CN", "pack:zh-CN:x:0f"] {
            assert_eq!(named(other), None, "{other}");
        }
    }

    #[test]
    fn a_text_is_known_by_its_english_and_its_module() {
        let trash = [("drive.trash", "Trash", "Bin")];
        assert_eq!(
            say("drive.places.bin", "Trash", &trash).as_deref(),
            Some("Bin")
        );
        // The same word of another module is another text, and so is another English.
        assert_eq!(say("mail.trash", "Trash", &trash), None);
        assert_eq!(say("drive.trash", "Rubbish", &trash), None);
        // What every app shares holds everywhere, after a module's own.
        let both = [
            ("workspace.trash", "Trash", "Waste"),
            ("drive.trash", "Trash", "Bin"),
        ];
        assert_eq!(say("mail.trash", "Trash", &both).as_deref(), Some("Waste"));
        assert_eq!(say("shell.trash", "Trash", &both).as_deref(), Some("Waste"));
        assert_eq!(say("drive.gone", "Trash", &both).as_deref(), Some("Bin"));
        let people = [("organization.people", "People", "Colleagues")];
        assert_eq!(
            say("groups.all", "People", &people).as_deref(),
            Some("Colleagues")
        );
    }

    #[test]
    fn a_doubt_leaves_the_clients_own_text() {
        let open = [
            ("chat.action.open", "Open", "Look at"),
            ("chat.state.open", "Open", "Not settled"),
        ];
        assert_eq!(say("chat.menu.word", "Open", &open), None);
        assert_eq!(say("chat.menu.open", "Open", &open), None);
        let open = [
            ("chat.action.open", "Open", "Look at"),
            ("chat.state", "Open", "Not settled"),
        ];
        assert_eq!(
            say("chat.menu.open", "Open", &open).as_deref(),
            Some("Look at")
        );
    }

    #[test]
    fn a_text_asks_for_what_the_client_gives() {
        let of = |text| [("chat.from", "From {who}", text)];
        assert_eq!(
            say("chat.a", "From {who}", &of("By {who}")).as_deref(),
            Some("By {who}")
        );
        for bad in ["By {name}", "By", "By {who} on {day}", "'{'{who}'}'", " "] {
            assert_eq!(say("chat.a", "From {who}", &of(bad)), None, "{bad}");
        }
        let own = [("chat.no", "Can''t send", "Won''t go")];
        assert_eq!(
            say("chat.no", "Can't send", &own).as_deref(),
            Some("Won't go")
        );
    }
}
