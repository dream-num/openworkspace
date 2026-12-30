//! What the capsule says that the words will be about: the place that is open, and what is selected there. The page's
//! is `modules/copilot/client/voice-context.ts`.

use crate::on_screen::OnScreen;
use gpui::{App, SharedString};
use ows_ui::{Words, beside::Now};
use serde_json::Value;

/// A name, a count of files, or the id of a text.
#[derive(Debug, PartialEq)]
enum Said {
    Name(String),
    Files(usize),
    Text(&'static str),
}
impl Said {
    fn words(self, cx: &App) -> SharedString {
        match self {
            Self::Name(name) => name.into(),
            Self::Files(count) => cx.text_with(
                "copilot.voiceSummon.contextFiles",
                &[("count", count.into())],
            ),
            Self::Text(id) => cx.text(id),
        }
    }
}

fn text(value: &Value) -> Option<Said> {
    let text = value.as_str().map(str::trim);
    let text = text.filter(|text| !text.is_empty());
    text.map(|text| Said::Name(text.to_owned()))
}
/// What the place is called: as its app says it to the assistant, as the workspace names what is open there, or the
/// app.
fn place(
    shows: &Value,
    seen: Option<&OnScreen>,
    app: Option<(&str, &'static str)>,
) -> Option<Said> {
    let own = ["title", "label"].map(|part| &shows[part]);
    let inside = ["pdf", "folder", "file"].map(|part| &shows[part]["name"]);
    let named = own.into_iter().chain(inside).find_map(text);
    let files = || {
        let count = shows["files"].as_array()?.len();
        (count > 1).then_some(Said::Files(count))
    };
    let open = || {
        Some(match &seen?.name {
            Ok(name) => Said::Name(name.clone()),
            Err(word) => Said::Text(word),
        })
    };
    // The assistant itself is no place to ask about.
    let app = app.filter(|(id, _)| *id != "copilot");
    named
        .or_else(files)
        .or_else(open)
        .or_else(|| app.map(|(_, name)| Said::Text(name)))
}
/// The cells that are selected, or what else is.
fn selected(selection: &Value) -> Option<Said> {
    let at = |name: &str| selection[name].as_f64();
    let words = at("start").zip(at("end"));
    let words = words.filter(|(start, end)| end > start);
    text(&selection["range"])
        .or_else(|| words.map(|_| Said::Text("copilot.voiceSummon.selectedText")))
        .or_else(|| {
            text(&selection["element"]).map(|_| Said::Text("copilot.voiceSummon.selectedElement"))
        })
}

/// `seen` is what is open there, once the workspace has said its name.
pub fn label(now: &Now, seen: Option<&OnScreen>, cx: &App) -> SharedString {
    let surface = now.offered().and_then(|offers| offers.surface.as_ref());
    let shows = surface.and_then(|surface| surface.shows.as_ref());
    let shows = shows.unwrap_or(&Value::Null);
    let place = place(shows, seen, now.app).map(|said| said.words(cx));
    let detail = selected(&shows["selection"]).map(|said| said.words(cx));
    match (place, detail) {
        (Some(place), Some(detail)) => {
            let given = [("label", place.into()), ("detail", detail.into())];
            cx.text_with("copilot.voiceSummon.contextRange", &given)
        }
        (place, detail) => place.or(detail).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seen(name: &str) -> OnScreen {
        OnScreen {
            name: Ok(name.into()),
            part: None,
            kind: None,
            edits: true,
            protected: false,
            context: Default::default(),
        }
    }
    fn name(name: &str) -> Option<Said> {
        Some(Said::Name(name.into()))
    }

    #[test]
    fn cells_words_and_shapes_are_what_is_selected() {
        let cells = json!({ "sheet": "Sheet1", "sheetId": "s1", "range": "B2:E6" });
        assert_eq!(selected(&cells), name("B2:E6"));
        let words = Some(Said::Text("copilot.voiceSummon.selectedText"));
        assert_eq!(selected(&json!({ "start": 12, "end": 48 })), words);
        // The cursor alone selects nothing.
        assert_eq!(selected(&json!({ "start": 12, "end": 12 })), None);
        let shape = Some(Said::Text("copilot.voiceSummon.selectedElement"));
        let one = json!({ "slide": "slide-2", "element": "shape-7" });
        assert_eq!(selected(&one), shape);
        assert_eq!(selected(&Value::Null), None);
    }

    #[test]
    fn a_place_has_the_name_its_app_says_or_its_own_or_the_app_s() {
        let budget = seen("Q4 Budget");
        assert_eq!(place(&Value::Null, Some(&budget), None), name("Q4 Budget"));
        let inbox = json!({ "title": " Inbox " });
        assert_eq!(place(&inbox, Some(&budget), None), name("Inbox"));
        let folder = json!({ "folder": { "name": "Plans" } });
        assert_eq!(place(&folder, None, None), name("Plans"));
        let files = json!({ "files": ["f1", "f2", "f3"] });
        let drive = Some(("drive", "drive.name"));
        assert_eq!(place(&files, None, drive), Some(Said::Files(3)));
        let chat = Some(("chat", "chat.name"));
        let app = Some(Said::Text("chat.name"));
        assert_eq!(place(&Value::Null, None, chat), app);
        let own = Some(("copilot", "copilot.name"));
        assert_eq!(place(&Value::Null, None, own), None);
    }
}
