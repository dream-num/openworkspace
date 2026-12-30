//! What is said after somebody was named with @: "Lina will be notified in 5 seconds", with Undo. The page's is
//! `platform/client-core/src/people/MentionNotice.tsx`.
//!
//! The delay is the server's (decision 0094). This shows what the server holds for the person who wrote it, counts down
//! to the server's own moment, and asks the server to take it back. An app keeps one for as long as its place is open,
//! and does nothing else for it: `cx.new(|cx| mention::Notice::new("todos", window, cx))`.

use crate::{
    Calls, Words,
    said::{Kind, Said, over},
    texts::Language,
    voice::shortcut::Shortcut,
};
use gpui::{AnyWindowHandle, App, Context, SharedString, Subscription, Window};
use ows_api::notifications::{
    MentionPending, MentionPendingInput, MentionUndo, MentionUndoInput, mention_pending::Mention,
};
use std::{
    collections::HashSet,
    rc::Rc,
    time::{Duration, Instant},
};

/// Undo from the keyboard, wherever the focus is: the time is short and the button may be far. The page's own keys.
const KEYS: &str = "Alt+Shift+KeyZ";

type Undone = Rc<dyn Fn(&[Mention], &mut Window, &mut App)>;

pub struct Notice {
    /// Whose mentions it is about: the app they were made in, and one thing in it where the place shows one.
    app: &'static str,
    of: Option<(&'static str, SharedString)>,
    delivered: bool,
    undone: Option<Undone>,
    window: AnyWindowHandle,
    /// The ones it speaks of now.
    shown: Vec<Mention>,
    /// They are being taken back.
    busy: bool,
    keys: Option<Subscription>,
    _follows: [Subscription; 2],
}

impl Notice {
    pub fn new(app: &'static str, window: &Window, cx: &mut Context<Self>) -> Self {
        Self::read(cx);
        let follows = [
            cx.follow(&["notifications.mention."], |_, cx| Self::read(cx)),
            // With the place goes what was said about it.
            cx.on_release(|this, cx| {
                if !this.shown.is_empty() {
                    let gone = |_, window: &mut Window, cx: &mut App| over(this.app, window, cx);
                    let _ = this.window.update(cx, gone);
                }
            }),
        ];
        Self {
            app,
            of: None,
            delivered: false,
            undone: None,
            window: window.window_handle(),
            shown: vec![],
            busy: false,
            keys: None,
            _follows: follows,
        }
    }
    /// Only of what was written in this one, as `chat.conversation` and its id.
    pub fn of(mut self, kind: &'static str, id: impl Into<SharedString>) -> Self {
        self.of = Some((kind, id.into()));
        self
    }
    /// What the name stands in is with the others already, as a message is: Undo takes back the notification alone, and
    /// says so.
    pub fn delivered(mut self) -> Self {
        self.delivered = true;
        self
    }
    /// For an app that takes the name out of what it shows, too.
    pub fn on_undone(mut self, then: impl Fn(&[Mention], &mut Window, &mut App) + 'static) -> Self {
        self.undone = Some(Rc::new(then));
        self
    }

    fn read(cx: &mut Context<Self>) {
        cx.call::<MentionPending>(MentionPendingInput {}, |this, answer, cx| {
            // Without the notifications module nothing is held, and nothing is shown.
            let Ok(answer) = answer else { return };
            let now = cx.background_executor().now();
            this.show(answer.mentions, answer.at, now, cx);
        });
    }
    /// `at` is the server's time when it answered, which was now.
    fn show(&mut self, held: Vec<Mention>, at: i64, now: Instant, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let of = self.of.as_ref().map(|(kind, id)| (*kind, id.as_ref()));
        let held = waiting(held, at, self.app, of);
        let before = std::mem::replace(&mut self.shown, held);
        let Some(first) = self.shown.first() else {
            self.keys = None;
            if !before.is_empty() {
                let app = self.app;
                self.say(cx, move |window, cx| over(app, window, cx));
            }
            return;
        };
        let moment = now + Duration::from_millis((first.due_at - at) as u64);
        let (people, language) = (people(&self.shown), cx.language());
        let words = move |seconds| words(&people, seconds, language);
        let here = cx.weak_entity();
        let undo = move |window: &mut Window, cx: &mut App| {
            let _ = here.update(cx, |this, cx| this.undo(window, cx));
        };
        if self.keys.is_none() {
            self.keys = Some(self.listen(cx));
        }
        let keys = Shortcut::of(KEYS).map(|keys| keys.label(cfg!(target_os = "macos")));
        let keys = keys.unwrap_or_default();
        let hint = cx.text_with("ui.mention.undoKeys", &[("keys", keys.into())]);
        let said = Said::until(Kind::Note, moment, words, cx)
            .action(cx.text("ui.undo"), undo)
            .hint(hint)
            .only(self.app);
        self.say(cx, move |window, cx| said.say(window, cx));
    }
    /// At the foot of its window, once whatever draws or changes that window now is done.
    fn say(&self, cx: &mut Context<Self>, says: impl FnOnce(&mut Window, &mut App) + 'static) {
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| says(window, cx));
        });
    }

    fn listen(&self, cx: &mut Context<Self>) -> Subscription {
        let (this, here) = (cx.weak_entity(), self.window);
        cx.intercept_keystrokes(move |event, window, cx| {
            let (key, with) = (&event.keystroke.key, event.keystroke.modifiers);
            let held = with.alt && with.shift && !with.control && !with.platform;
            if !held || !key.eq_ignore_ascii_case("z") || window.window_handle() != here {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if !this.shown.is_empty() {
                    cx.stop_propagation();
                    window.prevent_default();
                    over(this.app, window, cx);
                    this.undo(window, cx);
                }
            });
        })
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = std::mem::take(&mut self.shown);
        if asked.is_empty() || self.busy {
            return;
        }
        (self.busy, self.keys) = (true, None);
        let work = move |api: ows_client::Api| {
            let undo = |one: &Mention| {
                let input = MentionUndoInput {
                    mention: one.id.clone(),
                };
                api.call::<MentionUndo>(&input).is_ok()
            };
            let all = asked.len();
            let undone: Vec<_> = asked.into_iter().filter(undo).collect();
            (all, undone)
        };
        cx.work_in(window, work, |this, (all, undone), window, cx| {
            this.busy = false;
            let people = people(&undone);
            // One that was told already, or just then, cannot be taken back.
            let (kind, text) = if undone.len() < all {
                (Kind::Note, cx.text("ui.mention.tooLate"))
            } else if this.delivered {
                let name = people.first().cloned().unwrap_or_default();
                let given = [("count", people.len().into()), ("name", name.into())];
                (
                    Kind::Done,
                    cx.text_with("ui.mention.undoneDelivered", &given),
                )
            } else {
                (Kind::Done, cx.text("ui.mention.undone"))
            };
            Said::new(kind, text).say(window, cx);
            if let (Some(then), false) = (this.undone.clone(), undone.is_empty()) {
                window.defer(cx, move |window, cx| then(&undone, window, cx));
            }
            // What was made meanwhile.
            Self::read(cx);
        });
    }
}

/// Those of this place that nobody was told of at this moment of the server, the next one first.
fn waiting(
    held: Vec<Mention>,
    at: i64,
    app: &str,
    of: Option<(&'static str, &str)>,
) -> Vec<Mention> {
    let is_here = |one: &Mention| {
        let there = one.resource.as_ref();
        let there = there.map(|there| (there.r#type.as_str(), there.id.as_str()));
        one.due_at > at && one.app == app && (of.is_none() || of == there)
    };
    let mut held: Vec<_> = held.into_iter().filter(is_here).collect();
    held.sort_by(|one, other| (one.due_at, &one.id).cmp(&(other.due_at, &other.id)));
    held
}
/// Everybody once, however often they are named.
fn people(held: &[Mention]) -> Vec<SharedString> {
    let mut seen = HashSet::new();
    let new = held.iter().filter(|one| seen.insert(&one.person.id));
    new.map(|one| one.person.name.clone().into()).collect()
}
fn words(people: &[SharedString], seconds: u64, language: Language) -> SharedString {
    let seconds = ("seconds", (seconds as i64).into());
    match people {
        [name] => {
            let given = [("name", name.clone().into()), seconds];
            language.text_with("ui.mention.willNotifyOne", &given)
        }
        _ => {
            let given = [("count", people.len().into()), seconds];
            language.text_with("ui.mention.willNotifyMany", &given)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(id: &str, person: &str, due: i64) -> Mention {
        let given = serde_json::json!({
            "id": id, "person": { "id": person.to_lowercase(), "name": person }, "app": "chat",
            "resource": { "type": "chat.conversation", "id": "room" },
            "createdAt": 1000, "dueAt": due,
        });
        serde_json::from_value(given).unwrap()
    }
    fn ids(held: &[Mention]) -> Vec<&str> {
        held.iter().map(|one| one.id.as_str()).collect()
    }

    #[test]
    fn it_names_who_is_told_next_and_counts_people_once() {
        let all = vec![
            held("b", "Omar", 14_000),
            held("a", "Lina", 11_000),
            held("c", "Lina", 12_000),
            held("told", "Ada", 4_000),
        ];
        let all = waiting(all, 5_000, "chat", None);
        assert_eq!(ids(&all), ["a", "c", "b"]);
        let said = |held: &[Mention], seconds, language| words(&people(held), seconds, language);
        let (en, zh) = (Language::English, Language::Chinese);
        assert_eq!(said(&all, 6, en), "2 people will be notified in 6 seconds");
        assert_eq!(said(&all[..1], 1, en), "Lina will be notified in 1 second");
        assert_eq!(
            said(&all[..2], 5, zh),
            "Lina \u{5c06}\u{5728} 5 \u{79d2}\u{540e}\u{6536}\u{5230}\u{901a}\u{77e5}"
        );
    }

    #[test]
    fn it_is_about_its_app_and_the_thing_that_is_open() {
        let mut todo = held("t", "Lina", 9_000);
        todo.app = "todos".into();
        let all = vec![held("a", "Lina", 9_000), todo];
        let of = |app, of| waiting(all.clone(), 0, app, of);
        assert_eq!(ids(&of("todos", None)), ["t"]);
        let room = |id| Some(("chat.conversation", id));
        assert_eq!(ids(&of("chat", room("room"))), ["a"]);
        assert!(of("chat", room("other")).is_empty());
    }
}
