//! What an extension of this installation adds to Drive: the name Drive goes by, links in the list on the left, and
//! ways of copying a file of its own. The page has them in `Drive.tsx`, and `platform/core/src/extensions.ts` says what
//! an extension may hold.

use crate::{
    Drive,
    file::File,
    menus::{Action, action},
    refused,
};
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*, px};
use ows_ui::{
    Answer, Calls, Language, Named, Words, open_link,
    parts::{side_row, symbol, toast},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

/// What the session says, of which only this is read.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Session {
    extensions: Vec<Extension>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Extension {
    brand: Option<Text>,
    navigation: Vec<Link>,
    file_actions: Vec<FileAction>,
}
/// The same words in several languages. English is always among them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Text(HashMap<String, String>);
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Link {
    label: Text,
    href: String,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct FileAction {
    /// The capability that does it.
    id: String,
    label: Text,
    allowed_kinds: Vec<String>,
}

impl Text {
    fn say(&self, language: Language) -> SharedString {
        let tag = match language {
            Language::English => "en-US",
            Language::Chinese => "zh-CN",
        };
        let words = self.0.get(tag).or_else(|| self.0.get("en-US"));
        words.cloned().unwrap_or_default().into()
    }
}

impl Drive {
    pub(crate) fn read_extensions(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.get::<Session>("/workspace-api/session"),
            |this, answer, cx| {
                if let Ok(session) = answer
                    && this.extensions != session.extensions
                {
                    this.extensions = session.extensions;
                    cx.notify();
                }
            },
        );
    }

    /// What Drive is called here.
    pub fn brand(&self, cx: &gpui::App) -> SharedString {
        let brand = self.extensions.iter().find_map(|one| one.brand.as_ref());
        brand.map_or_else(|| cx.text("drive.name"), |brand| brand.say(cx.language()))
    }

    /// The links the extensions add at the end of the list on the left, each extension's apart from the others.
    pub fn draw_links(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![];
        for (at, extension) in self.extensions.iter().enumerate() {
            for (turn, link) in extension.navigation.iter().enumerate() {
                if turn == 0 {
                    out.push(div().h(px(11.)).flex_none().into_any_element());
                }
                let (name, to) = (format!("extension {at} {turn}"), link.href.clone());
                let words = SharedString::from(link.label.say(cx.language()));
                let line = side_row(SharedString::from(name.clone()), words.clone(), false, cx)
                    .child(symbol("link").size(px(18.)))
                    .child(div().flex_1().truncate().child(ows_ui::cut::cut(words)))
                    .on_click(move |_, window, cx| open_link(&to, window, cx));
                out.push(line.named(name).into_any_element());
            }
        }
        out
    }

    /// The copies of a file that the extensions make.
    pub(crate) fn acts_of_extensions(&self, file: &File, cx: &gpui::App) -> Vec<Action> {
        let all = self.extensions.iter().flat_map(|one| &one.file_actions);
        all.filter(|act| act.allowed_kinds.contains(&file.kind))
            .map(|act| {
                let (capability, id) = (act.id.clone(), file.id.clone());
                action(
                    "extension-copy",
                    "content_copy",
                    act.label.say(cx.language()),
                    move |_, window, cx| {
                        let (capability, input) = (capability.clone(), json!({ "id": id }));
                        cx.work_in(
                            window,
                            move |api| api.call_value(&capability, &input),
                            |this, answer: Answer<Value>, window, cx| {
                                match answer {
                                    Ok(_) => toast(cx.text("drive.fileCopied"), window, cx),
                                    Err(error) => refused::say(&error, window, cx),
                                }
                                this.read(cx);
                            },
                        );
                    },
                )
                .allowed(file.capabilities.can_duplicate)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_says_what_it_adds() {
        let session: Session = serde_json::from_value(json!({
            "principal": { "id": "ada" },
            "extensions": [{
                "apiVersion": 1, "id": "northstar", "version": "1.0.0", "name": { "en-US": "Northstar" },
                "brand": { "en-US": "Files", "zh-CN": "\u{6587}\u{4ef6}" },
                "navigation": [{ "label": { "en-US": "Handbook" }, "href": "https://example.com/handbook" }],
                "fileActions": [{
                    "id": "northstar.review.copy", "label": { "en-US": "Copy for review" }, "description": "…",
                    "operation": "copy", "allowedKinds": ["doc"], "copyNamePrefix": { "en-US": "Review of" }
                }]
            }]
        }))
        .unwrap();
        let [extension] = &session.extensions[..] else {
            panic!("one extension");
        };
        let brand = extension.brand.as_ref().unwrap();
        assert_eq!(brand.say(Language::Chinese), "\u{6587}\u{4ef6}");
        // What it does not say in the person's language it says in English.
        assert_eq!(
            extension.navigation[0].label.say(Language::Chinese),
            "Handbook"
        );
        assert_eq!(extension.file_actions[0].allowed_kinds, ["doc"]);
        // Most workspaces have none, and say nothing of it.
        let session: Session = serde_json::from_value(json!({ "principal": {} })).unwrap();
        assert!(session.extensions.is_empty());
    }
}
