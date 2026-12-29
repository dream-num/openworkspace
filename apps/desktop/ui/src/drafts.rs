//! What somebody writes and has not sent is kept by the client under a name, such as
//! `chat.draft/<conversation>/<thread>`. While a field shows it, the words are the field's. Whoever adds to a draft
//! from elsewhere, as the assistant does with a reply, does it here: the field gives what it has first, and shows what
//! became of it.

use crate::workspace::Workspace;
use gpui::{App, Global};
use serde_json::{Value, json};
use std::rc::Rc;

/// What a field is asked to do with its draft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Keep,
    Show,
}
/// Answers false once its field is gone.
type Field = Rc<dyn Fn(Do, &mut App) -> bool>;

#[derive(Default)]
struct Shown(Vec<(String, Field)>);
impl Global for Shown {}

/// Says that a field shows the draft of this name from now on.
pub fn shown(name: String, field: impl Fn(Do, &mut App) -> bool + 'static, cx: &mut App) {
    let shown = &mut cx.default_global::<Shown>().0;
    shown.push((name, Rc::new(field)));
}

/// Tells the fields that show it, and forgets those that are gone.
fn tell(name: &str, what: Do, cx: &mut App) {
    let shown = cx.default_global::<Shown>().0.clone();
    for (_, field) in shown.iter().filter(|(known, _)| known == name) {
        if !field(what, cx) {
            let all = &mut cx.default_global::<Shown>().0;
            all.retain(|(_, known)| !Rc::ptr_eq(known, field));
        }
    }
}

/// Has every field that shows this draft give what was written in it until now, before another one shows it too.
pub fn settle(name: &str, cx: &mut App) {
    tell(name, Do::Keep, cx);
}
/// Says that a field gave something else than before: where the same draft is shown in another window, it changes too.
pub fn gave(name: &str, cx: &mut App) {
    tell(name, Do::Show, cx);
}

/// Changes a draft wherever it is, in a field or only kept. It stays as it was where `change` answers false.
pub fn change(name: &str, change: impl FnOnce(&mut Value) -> bool, cx: &mut App) -> bool {
    tell(name, Do::Keep, cx);
    let kept = Workspace::of(cx).own::<Value>(name);
    let kept = kept.filter(Value::is_object);
    let mut draft = kept.unwrap_or_else(|| json!({ "text": "" }));
    let changed = change(&mut draft);
    if changed {
        Workspace::of(cx).keep_own(name, &draft);
        tell(name, Do::Show, cx);
    }
    changed
}
