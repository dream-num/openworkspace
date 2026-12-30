//! The files of the workspace that are linked in what is written about a to-do, each as a line that opens it. The page's
//! are `DriveLinkCards` of `client-core`.

use super::Detail;
use gpui::{Context, Div, prelude::*, px};
use ows_api::drive::{FileList, FileListInput};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, Workspace,
    drive::file_line,
    kind, open,
    parts::{column, row, symbol},
};
use std::collections::BTreeMap;

/// How many files a text shows at most, as on the page.
const MOST: usize = 20;
/// The apps that a file's address begins with.
const APPS: [&str; 5] = ["file", "open", "sheets", "slides", "docs"];

/// What is known of the files that were linked: their name and kind, or nothing where the person may not see them.
#[derive(Default)]
pub(super) struct Linked {
    known: BTreeMap<String, Option<(String, String)>>,
    asked: Vec<String>,
}

/// The files a text links to, each once, in the order of the text. `address` is where the workspace is.
fn files(text: &str, address: &str) -> Vec<String> {
    let ends = |sign: char| sign.is_whitespace() || "<>\"'`()[]".contains(sign) || !sign.is_ascii();
    let mut found: Vec<String> = vec![];
    for rest in text.split(address).skip(1) {
        let link = &rest[..rest.find(ends).unwrap_or(rest.len())];
        let link = link.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        let id = match link.strip_prefix("/d/") {
            Some(id) => id.split(['/', '?', '#']).next().map(str::to_owned),
            None => Route::parse(link, "").and_then(|route| {
                let app = route.part(0).filter(|app| APPS.contains(app));
                app.and_then(|_| route.part(1)).map(str::to_owned)
            }),
        };
        let new = id.filter(|id| !id.is_empty() && !found.contains(id));
        found.extend(new);
        if found.len() == MOST {
            break;
        }
    }
    found
}

impl Detail {
    fn linked_files(&self, cx: &Context<Self>) -> Vec<String> {
        let address = Workspace::of(cx).api.address().to_string();
        files(&self.notes.read(cx).value(), &address)
    }
    /// Asks for the names of the files that are linked now. The person sees those that they may open.
    pub(super) fn read_links(&mut self, cx: &mut Context<Self>) {
        let ids = self.linked_files(cx);
        if ids.is_empty() || ids == self.linked.asked {
            return;
        }
        self.linked.asked.clone_from(&ids);
        let input = FileListInput {
            ids: Some(ids.clone()),
            ..Default::default()
        };
        cx.read::<FileList>("links", input, move |this, answer, cx| {
            // Without Drive a link stays what it is in the text.
            let Ok(found) = answer else { return };
            let known = ids.iter().map(|id| {
                let file = found.iter().find(|file| file.id == *id);
                let file = file.map(|file| (file.name.clone(), file.kind.clone()));
                (id.clone(), file)
            });
            // While a link is typed each letter asks, and an older answer may come last.
            this.linked.known.extend(known);
            cx.notify();
        });
    }

    pub(super) fn draw_links(&self, cx: &Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let lines = self.linked_files(cx).into_iter().filter_map(|id| {
            let line = match self.linked.known.get(&id)? {
                Some((name, kind)) => {
                    let mark = kind::mark(kind::of(kind, name), 18., cx);
                    let line = gpui::SharedString::from(format!("link {id}"));
                    let line = file_line(line, mark, name.clone(), cx);
                    line.on_click(move |_, window, cx| open(Route::of(["file", &id]), window, cx))
                        .into_any_element()
                }
                None => row()
                    .relative()
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(6.))
                    .text_color(paint.on_surface_variant)
                    .child(symbol("lock").size(px(18.)))
                    .says(cx.text("todos.restricted"))
                    .named("restricted")
                    .into_any_element(),
            };
            Some(line)
        });
        let lines: Vec<_> = lines.collect();
        (!lines.is_empty()).then(|| column().items_to_start().gap(px(4.)).children(lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_shown_once_whichever_address_leads_to_it() {
        let at = "https://work.example.com";
        let text = format!(
            "The plan: {at}/#/file/a?range=B2, the deck ({at}/#/slides/b) and again {at}/d/a?review=1.\n\
             \u{89c1}{at}/d/c\u{3002} [notes]({at}/#/docs/e) {at}/#/chat/room {at}.evil/#/file/x \
             https://elsewhere.example/#/file/y",
        );
        assert_eq!(files(&text, at), ["a", "b", "c", "e"]);
        assert!(files("nothing here", at).is_empty());
    }
}
