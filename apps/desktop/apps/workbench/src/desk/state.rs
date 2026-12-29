//! What a desk is, as the server keeps it, and when it is saved. A change shows at once and is saved behind it, one at a
//! time and only the latest, so that quick moves make few versions. The page's side is
//! `modules/workbench/client/desk/useDesk.ts`.

use super::{Desk, UNDO};
use gpui::{Context, Window};
use ows_api::{
    Capability,
    workbench::{DeskGet, DeskGetInput, DeskRestore, DeskRestoreInput, DeskUpdate},
};
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, Words,
    desk::{Put, Size},
    parts::toast_note,
    said,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The backdrop without a picture, and the one with the person's own. Every other is one of [`super::scene::BUILT`].
pub const CALM: &str = "calm";
pub const OWN: &str = "own";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Placed {
    pub widget: String,
    pub size: Size,
}
/// A widget the server knows, and the sizes there are of it.
#[derive(Clone, Debug, Deserialize)]
pub struct Declared {
    pub id: String,
    pub sizes: Vec<Size>,
    /// The size it is offered in first.
    pub first: Size,
    /// It belongs to no single app, for the dialog that offers them.
    #[serde(default)]
    pub general: bool,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Template {
    pub id: String,
    pub label: String,
    pub description: String,
    pub widgets: Vec<Placed>,
}
/// The picture of the person's own that a desk stands on, as it was at one time.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Own {
    pub file: String,
    pub version: i64,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub widgets: Vec<Placed>,
    pub backdrop: String,
    pub picture: Option<String>,
    /// Absent where the picture cannot be read any more. Then the desk looks clean.
    pub picture_version: Option<i64>,
    pub glass: bool,
    pub version: i64,
    pub available: Vec<Declared>,
    pub templates: Vec<Template>,
}
impl State {
    /// The three capabilities answer the same thing, each with types of its own.
    fn of(answer: &impl Serialize) -> Result<Self, CallError> {
        serde_json::to_value(answer)
            .and_then(serde_json::from_value)
            .map_err(|error| CallError::Unreadable(error.to_string()))
    }
    pub fn look(&self) -> Look {
        Look {
            widgets: puts(&self.widgets),
            backdrop: self.backdrop.clone(),
            own: self.own(),
            glass: self.glass,
        }
    }
    pub fn own(&self) -> Option<Own> {
        Some(Own {
            file: self.picture.clone()?,
            version: self.picture_version?,
        })
    }
    fn wear(&mut self, look: &Look) {
        self.widgets = (look.widgets.iter())
            .map(|(widget, size)| Placed {
                widget: widget.clone(),
                size: *size,
            })
            .collect();
        self.backdrop.clone_from(&look.backdrop);
        self.glass = look.glass;
        self.picture = look.own.as_ref().map(|own| own.file.clone());
        self.picture_version = look.own.as_ref().map(|own| own.version);
    }
}
pub fn puts(placed: &[Placed]) -> Vec<Put> {
    let put = |one: &Placed| (one.widget.clone(), one.size);
    placed.iter().map(put).collect()
}

/// What a person decides about their desk, saved together.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub widgets: Vec<Put>,
    pub backdrop: String,
    pub own: Option<Own>,
    pub glass: bool,
}

#[derive(Clone, Debug)]
enum Want {
    Look(Look),
    /// What everyone starts with, which changes with the workspace.
    Default,
}
/// What the head says of the last change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kept {
    Saving,
    Saved,
}
/// What is saved, and what is on its way there.
#[derive(Default)]
pub struct Keep {
    saved: Option<State>,
    want: Option<Want>,
    saving: bool,
    pub kept: Option<Kept>,
    /// A widget is in the person's hand: the desk under it stays as it is.
    held: bool,
    /// The newest version that was heard of.
    seen: i64,
}
impl Keep {
    fn version(&self) -> i64 {
        self.saved.as_ref().map_or(0, |saved| saved.version)
    }
    /// Takes an answer about how the desk is, unless something is newer than it. Says whether it changed since the last.
    fn take(&mut self, state: State) -> Option<bool> {
        // What the person did meanwhile is newer than this answer, and its own save brings the next one. Nor may an
        // answer that was long on its way put back what has changed since.
        if self.saving || self.held || state.version < self.version() {
            return None;
        }
        let followed = self.saved.is_some() && state.version > self.version();
        self.saved = Some(state);
        Some(followed)
    }
}

impl Desk {
    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<DeskGet>("desk", DeskGetInput {}, |this, answer, cx| {
            match answer.and_then(|answer| State::of(&answer)) {
                Ok(state) => {
                    let Some(followed) = this.keep.take(state.clone()) else {
                        return;
                    };
                    this.state = Loaded::Ready(state);
                    if followed {
                        this.keep.kept = None;
                        this.follow_others(cx);
                    }
                }
                Err(error) if this.state.ready().is_none() => this.state = Loaded::Failed(error),
                Err(_) => {}
            }
            cx.notify();
        });
    }

    /// Something changed the desk elsewhere, or may have.
    pub(super) fn heard(&mut self, version: Option<i64>, cx: &mut Context<Self>) {
        if let Some(version) = version {
            self.keep.seen = version;
            if self.keep.saving || self.keep.held || version == self.keep.version() {
                return;
            }
        }
        self.read(cx);
    }
    /// Going back would also take away what was changed elsewhere since: the offer to do it goes.
    fn follow_others(&self, cx: &mut Context<Self>) {
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| said::over(UNDO, window, cx));
        });
    }

    /// Shows the desk like this, and saves it.
    pub(super) fn set(&mut self, look: Look, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(state) = self.state.ready_mut() {
            state.wear(&look);
        }
        self.want(Want::Look(look), window, cx);
    }
    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.want(Want::Default, window, cx);
    }
    fn want(&mut self, want: Want, window: &mut Window, cx: &mut Context<Self>) {
        self.keep.want = Some(want);
        self.keep.kept = Some(Kept::Saving);
        if !self.keep.saving {
            self.save(window, cx);
        }
        cx.notify();
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(want), Some(expected_version)) = (
            self.keep.want.take(),
            self.keep.saved.as_ref().map(|saved| saved.version),
        ) else {
            return;
        };
        self.keep.saving = true;
        match want {
            Want::Default => {
                let input = DeskRestoreInput {
                    version: 0,
                    expected_version,
                };
                self.send::<DeskRestore>(input, window, cx);
            }
            Want::Look(look) => {
                // A picture is named only while the desk stands on it: the server remembers it, and does not ask again
                // whether it can be read.
                let own = look.own.filter(|_| look.backdrop == OWN);
                let widgets = look.widgets.into_iter();
                let widgets = widgets.map(|(widget, size)| Placed { widget, size });
                let mut input = json!({
                    "widgets": widgets.collect::<Vec<_>>(),
                    "backdrop": look.backdrop,
                    "glass": look.glass,
                    "expectedVersion": expected_version,
                });
                if let Some(own) = own {
                    input["picture"] = own.file.into();
                }
                let input = serde_json::from_value(input).unwrap_or_default();
                self.send::<DeskUpdate>(input, window, cx);
            }
        }
    }
    fn send<C: Capability>(&mut self, input: C::Input, window: &mut Window, cx: &mut Context<Self>)
    where
        C::Output: Serialize,
    {
        cx.call_in::<C>(window, input, |this, answer, window, cx| {
            this.keep.saving = false;
            let problem = match answer.and_then(|answer| State::of(&answer)) {
                Ok(state) => {
                    this.keep.saved = Some(state);
                    None
                }
                Err(error) => {
                    this.keep.want = None;
                    Some(if error.code() == "conflict" {
                        // Another window or the person's agent was first, and the desk now shows theirs.
                        "workbench.desk.changed"
                    } else {
                        "workbench.desk.unsaved"
                    })
                }
            };
            if this.keep.want.is_some() {
                this.save(window, cx);
                return;
            }
            this.keep.kept = problem.is_none().then_some(Kept::Saved);
            if !this.keep.held || problem.is_some() {
                // Where it did not go, this is the last one that was saved.
                this.state = this
                    .keep
                    .saved
                    .clone()
                    .map_or(Loaded::Waiting, Loaded::Ready);
            }
            if let Some(problem) = problem {
                said::over(UNDO, window, cx);
                toast_note(cx.text(problem), window, cx);
            }
            if problem.is_some() || this.keep.seen > this.keep.version() {
                this.read(cx);
            }
            cx.notify();
        });
    }

    /// While a widget is held, the desk under it stays as it is.
    pub(super) fn hold(&mut self, held: bool, cx: &mut Context<Self>) {
        self.keep.held = held;
        let behind = self.keep.seen > self.keep.version();
        if !held && !self.keep.saving && self.keep.want.is_none() && behind {
            self.read(cx);
        }
    }

    /// The picture is given up, or cannot be read any more: this computer keeps none.
    pub(super) fn is_without_own(&self) -> bool {
        let saved = self.keep.saved.as_ref();
        saved.is_some_and(|saved| saved.picture_version.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(version: i64) -> State {
        State {
            version,
            ..Default::default()
        }
    }

    #[test]
    fn an_answer_that_is_older_than_what_was_done_since_is_left() {
        let mut keep = Keep::default();
        assert_eq!(keep.take(state(3)), Some(false));
        assert_eq!(keep.take(state(4)), Some(true));
        assert_eq!(keep.take(state(4)), Some(false));
        assert_eq!(keep.take(state(2)), None);
        keep.saving = true;
        assert_eq!(keep.take(state(9)), None);
        keep.saving = false;
        keep.held = true;
        assert_eq!(keep.take(state(9)), None);
        assert_eq!(keep.version(), 4);
    }

    #[test]
    fn a_desk_is_read_from_what_the_server_says() {
        let state: State = serde_json::from_value(json!({
            "widgets": [{ "widget": "calendar.agenda", "size": "xlarge" }],
            "version": 7, "isDefault": false, "backdrop": "own", "glass": true, "picture": "file-1",
            "available": [{ "id": "calendar.agenda", "label": "Schedule", "description": "", "sizes": ["icon", "small"], "first": "small" }],
            "templates": [{ "id": "quiet", "label": "Quiet", "description": "", "widgets": [] }],
        }))
        .unwrap();
        assert_eq!(
            puts(&state.widgets),
            [("calendar.agenda".to_owned(), Size::Xlarge)]
        );
        assert_eq!(state.available[0].sizes, [Size::Icon, Size::Small]);
        assert_eq!(
            state.own(),
            None,
            "the picture has no version: it is not there any more"
        );
    }
}
