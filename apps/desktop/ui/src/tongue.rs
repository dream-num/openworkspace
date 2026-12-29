//! A language that the client does not bring along (decision 0155). The workspace has the client's texts in every
//! language of its page, under `/desktop-texts/<tag>.json`: each by the client's id, with the English it was written for.
//! So a translation that was mended reaches everybody with the workspace, and the client stays small. One that was read
//! is kept on this computer, for the time without a network. What only one app says, and thousands of times, is a file of
//! its own, `<tag>.<part>.json`, which is read from the time the app is opened ([`also`]).

use crate::{
    Calls, Words, Workspace,
    texts::{self, Language},
    work,
};
use gpui::{App, Context, Window};
use ows_client::{Api, CallError, Store};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Mutex};

/// The most a file may take. They take two million bytes and less.
const MOST: u64 = 8 << 20;

/// The texts of a language, and what stands apart of those that were asked for, by its name.
#[derive(Clone, Debug)]
pub struct Tongue {
    language: Language,
    files: Vec<(&'static str, File)>,
}
/// A file as the workspace had it last, and the mark by which it says whether it is still that.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct File {
    mark: String,
    texts: HashMap<String, (String, String)>,
}
/// The file that has what every app says.
const WHOLE: &str = "";
/// What was asked for since the client began, and belongs to every language from then on.
static ALSO: Mutex<Vec<&'static str>> = Mutex::new(vec![]);

/// The language from the workspace, or as it was read the last time where it is the same or nothing answers. `None` is
/// for one that the client has itself.
pub fn read(api: &Api, store: &Store, language: Language) -> Result<Option<Tongue>, CallError> {
    if language.is_brought() {
        return Ok(None);
    }
    let mut files = vec![(WHOLE, file(api, store, language, WHOLE)?)];
    // Without what stands apart the language is spoken all the same.
    let also = ALSO.lock().unwrap().clone();
    let also = also.into_iter();
    files.extend(also.filter_map(|part| Some((part, file(api, store, language, part).ok()?))));
    Ok(Some(Tongue { language, files }))
}

fn file(api: &Api, store: &Store, language: Language, part: &str) -> Result<File, CallError> {
    let address = api.address().to_string();
    let parts = [language.tag(), part].into_iter();
    let name = parts.filter(|part| !part.is_empty()).collect::<Vec<_>>();
    let name = name.join(".");
    let (path, name) = (
        format!("/desktop-texts/{name}.json"),
        format!("tongue {name}"),
    );
    let kept = store.answer::<File>(&address, &name);
    let mark = kept.as_ref().map(|kept| kept.mark.as_str());
    let answer = api.newer(&path, mark.filter(|mark| !mark.is_empty()), MOST);
    let (mark, bytes) = match (answer, kept) {
        (Ok(Some(newer)), _) => newer,
        (Ok(None) | Err(_), Some(kept)) => return Ok(kept),
        (Ok(None), None) => return Err(CallError::Offline),
        (Err(error), None) => return Err(error),
    };
    // An older workspace answers such an address with its page.
    let texts = serde_json::from_slice(&bytes).map_err(|_| is_older())?;
    let file = File { mark, texts };
    store.keep(&address, &name, &file);
    Ok(file)
}

fn is_older() -> CallError {
    CallError::Unreadable("desktop-texts".into())
}
/// Whether the workspace has no texts for the client at all, or none in this language, which trying again changes
/// nothing about.
pub fn has_none(error: &CallError) -> bool {
    *error == is_older() || matches!(error, CallError::Refused(refused) if refused.status == 404)
}

impl Tongue {
    pub fn language(&self) -> Language {
        self.language
    }
}

/// Adds what was read to the client's texts.
pub fn take(tongue: Tongue) {
    for (part, file) in tongue.files {
        texts::learn(tongue.language, part, file.texts);
    }
}

/// Reads what stands apart of every language that is spoken from now on, and of the one that is now, which is shown
/// once it is there. An app asks for its own each time it is opened. Its texts in the client's own languages are
/// added before.
pub fn also(part: &'static str, cx: &mut App) {
    let mut also = ALSO.lock().unwrap();
    if !also.contains(&part) {
        also.push(part);
    }
    drop(also);
    let language = cx.language();
    if language.is_brought() || texts::learned(language, part) {
        return;
    }
    let (api, store) = {
        let here = Workspace::of(cx);
        (here.api.clone(), here.store.clone())
    };
    let answer = work::aside(move || file(&api, &store, language, part).ok());
    cx.spawn(async move |cx| {
        if let Ok(Some(file)) = answer.await {
            texts::learn(language, part, file.texts);
            cx.update(Workspace::say_again);
        }
    })
    .detach();
}

/// Reads a language where it is not here yet, and says how that went.
pub fn fetch<V: 'static>(
    language: Language,
    window: &Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Result<(), CallError>, &mut Window, &mut Context<V>) + 'static,
) {
    let store = Workspace::of(cx).store.clone();
    cx.work_in(
        window,
        move |api| read(&api, &store, language),
        move |view, answer, window, cx| {
            let answer = answer.map(|tongue| tongue.into_iter().for_each(take));
            then(view, answer, window, cx);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_client::{
        Client, Session,
        testing::{answer, session, workspace},
    };

    #[test]
    fn a_language_is_kept_for_the_time_without_a_network() {
        let good = r#"{"ui.cancel":["Cancel","Annuleren"]}"#;
        let (address, _asked) = workspace(vec![
            answer("200 OK", "ETag: \"one\"\r\n", good),
            answer("304 Not Modified", "", ""),
        ]);
        let known: Session = session(address.clone(), "ow_session=token");
        let api = Api::new(&Client::default(), address, Some(&known), "en-US");
        let store = Store::in_memory();
        assert!(read(&api, &store, Language::Chinese).unwrap().is_none());
        // New, then the same, and then nothing answers any more.
        for _ in 0..3 {
            let tongue = read(&api, &store, Language::French).unwrap().unwrap();
            assert_eq!(tongue.language(), Language::French);
            assert_eq!(tongue.files[0].1.texts["ui.cancel"].1, "Annuleren");
        }
        let error = read(&api, &store, Language::German).unwrap_err();
        assert!(!has_none(&error));
    }

    #[test]
    fn an_older_workspace_answers_with_its_page() {
        let (address, _asked) = workspace(vec![
            answer("200 OK", "Content-Type: text/html\r\n", "<!doctype html>"),
            answer("404 Not Found", "", ""),
        ]);
        let api = Api::new(&Client::default(), address, None, "en-US");
        for _ in 0..2 {
            let error = read(&api, &Store::in_memory(), Language::French).unwrap_err();
            assert!(has_none(&error), "{error:?}");
        }
    }
}
