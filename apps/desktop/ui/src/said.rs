//! What is said about something the person did: it was saved, it can be taken back, it did not work. It stands at the
//! foot of the window, where the page has its own, and nothing else the person does takes it away: it has its whole
//! time, waits while the pointer is over it, and what did not work stays until it is closed.
//!
//! What happened elsewhere, as a new message, is no such word. The system shows it (`announce`).

use crate::{
    look::Paints,
    parts::{Named, Worded, column, on_ground, row, small_button, symbol, tiny_icon_button},
    sides::Sides,
    tip::Tip,
    workspace::Words,
};
use gpui::{
    App, Context, Entity, Global, Render, Role, SharedString, Task, Window, WindowId, div,
    prelude::*, px,
};
use gpui_component::{WindowExt, notification::Notification};
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

/// How long a word stands, and one with something to press, which has to be read and reached. Material's snackbars
/// stand 4 to 10 seconds: <https://m3.material.io/components/snackbar/guidelines>.
const WORD: Duration = Duration::from_secs(5);
const OFFER: Duration = Duration::from_secs(10);
/// How often the time that is left is counted.
const TICK: Duration = Duration::from_millis(250);
/// More than these at once cover what the person works on: the oldest goes.
const MOST: usize = 4;

pub type Then = Rc<dyn Fn(&mut Window, &mut App)>;
/// What is said while so many whole seconds are left.
type Counted = Rc<dyn Fn(u64) -> SharedString>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Done,
    Note,
    Problem,
}

#[derive(Clone)]
pub struct Said {
    kind: Kind,
    text: SharedString,
    actions: Vec<(SharedString, Then)>,
    /// What makes it one of a kind of which only one stands.
    only: Option<&'static str>,
    /// None for what stays until it is closed.
    left: Option<Duration>,
    /// The moment it goes, where that is not the window's to choose, and its words on the way there.
    until: Option<(Instant, Counted)>,
    /// What the buttons say under the pointer.
    hint: Option<SharedString>,
    closed: Option<Then>,
}
impl Said {
    pub fn new(kind: Kind, text: impl Into<SharedString>) -> Self {
        Self {
            kind,
            text: text.into(),
            actions: vec![],
            only: None,
            left: (kind != Kind::Problem).then_some(WORD),
            until: None,
            hint: None,
            closed: None,
        }
    }
    /// It says how many seconds are left until a moment that comes by itself, and goes then, also under the pointer.
    pub fn until(
        kind: Kind,
        moment: Instant,
        words: impl Fn(u64) -> SharedString + 'static,
        cx: &App,
    ) -> Self {
        let left = moment.saturating_duration_since(cx.background_executor().now());
        // These are read aloud: once, and not every second.
        let mut said = Self::new(kind, words(seconds(left)));
        said.left = Some(left);
        said.until = Some((moment, Rc::new(words)));
        said
    }
    pub fn action(
        mut self,
        words: impl Into<SharedString>,
        then: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.actions.push((words.into(), Rc::new(then)));
        if self.until.is_none() {
            self.left = self.left.map(|_| OFFER);
        }
        self
    }
    /// What its buttons say under a pointer that rests on them, as the keys that do the same.
    pub fn hint(mut self, words: impl Into<SharedString>) -> Self {
        self.hint = Some(words.into());
        self
    }
    /// A later one of this name takes its place, and [`over`] takes it away.
    pub fn only(mut self, name: &'static str) -> Self {
        self.only = Some(name);
        self
    }
    /// It stays until the person closes it, or presses what it offers.
    pub fn stays(mut self) -> Self {
        self.left = None;
        self
    }
    /// The person closed it without pressing what it offers.
    pub fn on_closed(mut self, then: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.closed = Some(Rc::new(then));
        self
    }

    /// What is written now.
    fn words(&self) -> SharedString {
        match (&self.until, self.left) {
            (Some((_, words)), Some(left)) => words(seconds(left)),
            _ => self.text.clone(),
        }
    }

    /// Long words on the buttons leave none of the line for the text: they stand under it then.
    fn is_wide(&self) -> bool {
        let wide = |c: char| if crate::cut::is_broad(c) { 2 } else { 1 };
        let words = self.actions.iter().flat_map(|(words, _)| words.chars());
        self.actions.len() > 1 || words.map(wide).sum::<usize>() > 12
    }

    pub fn say(self, window: &mut Window, cx: &mut App) {
        let foot = Foot::of(window, cx);
        foot.update(cx, |foot, cx| foot.add(self, window, cx));
    }
    fn is(&self, other: &Self) -> bool {
        match (self.only, other.only) {
            // Each offer takes back something else, also where the words are the same.
            (None, None) => {
                let offers = !self.actions.is_empty() || !other.actions.is_empty();
                !offers && self.kind == other.kind && self.text == other.text
            }
            (one, two) => one == two,
        }
    }
}
/// A part of a second is still a second to go.
fn seconds(left: Duration) -> u64 {
    left.as_millis().div_ceil(1000).max(1) as u64
}
/// Takes away the one of this name.
pub fn over(only: &'static str, window: &mut Window, cx: &mut App) {
    let foot = Foot::of(window, cx);
    foot.update(cx, |foot, cx| {
        foot.keep(|said| said.only != Some(only));
        foot.look(window, cx);
    });
}

/// Takes away what would go by itself, for a large dialog that opens where it stands. What did not work stays.
pub fn done(window: &mut Window, cx: &mut App) {
    let foot = Foot::of(window, cx);
    foot.update(cx, |foot, cx| {
        foot.keep(|said| said.left.is_none());
        foot.look(window, cx);
    });
}

/// What stands at the foot of one window.
struct Foot {
    said: Vec<Said>,
    /// The last one, which is seen while the card leaves.
    last: Option<Said>,
    /// The pointer is over them.
    held: bool,
    /// Counts the time while there is any to count.
    counts: Option<Task<()>>,
}
#[derive(Default)]
struct Feet(HashMap<WindowId, Entity<Foot>>);
impl Global for Feet {}

impl Foot {
    fn of(window: &Window, cx: &mut App) -> Entity<Self> {
        let here = window.window_handle().window_id();
        if let Some(foot) = cx.default_global::<Feet>().0.get(&here) {
            return foot.clone();
        }
        let open: Vec<_> = cx.windows().iter().map(|one| one.window_id()).collect();
        let foot = cx.new(|_| Self {
            said: vec![],
            last: None,
            held: false,
            counts: None,
        });
        let feet = &mut cx.default_global::<Feet>().0;
        feet.retain(|window, _| open.contains(window));
        feet.insert(here, foot.clone());
        foot
    }

    fn add(&mut self, said: Said, window: &mut Window, cx: &mut Context<Self>) {
        let begins = self.said.is_empty();
        if let Some(at) = self.said.iter().position(|known| known.is(&said)) {
            self.said[at] = said;
        } else {
            if self.said.len() >= MOST {
                self.said.remove(0);
            }
            self.said.push(said);
        }
        if begins {
            let foot = cx.entity();
            let note = Notification::new()
                .id::<Self>()
                .autohide(false)
                .closable(false)
                .content(move |note, _, cx| {
                    // A problem can stay open across a theme change, so resolve the background on each render.
                    note.style().background = Some(cx.paint().inverse_surface.into());
                    foot.clone().into_any_element()
                })
                .on_close({
                    let foot = cx.weak_entity();
                    move |_, cx| {
                        let _ = foot.update(cx, |foot, _| foot.said.clear());
                    }
                })
                .p_0()
                .border_0()
                .rounded(px(6.));
            window.push_notification(note, cx);
        }
        self.count(window, cx);
        cx.notify();
    }

    /// What is left of each one's time, a tick at a time.
    fn count(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.counts.is_some() || self.said.iter().all(|said| said.left.is_none()) {
            return;
        }
        self.counts = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let more = this.update_in(cx, |this, window, cx| this.tick(window, cx));
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        }));
    }
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (now, held) = (cx.background_executor().now(), self.held);
        for said in &mut self.said {
            said.left = match (&said.until, said.left) {
                (Some((moment, _)), _) => Some(moment.saturating_duration_since(now)),
                (None, left) if held => left,
                (None, left) => left.map(|left| left.saturating_sub(TICK)),
            };
        }
        self.keep(|said| said.left != Some(Duration::ZERO));
        self.look(window, cx);
        let more = self.said.iter().any(|said| said.left.is_some());
        if !more {
            // The task ends by itself: it is not dropped from within.
            if let Some(task) = self.counts.take() {
                task.detach();
            }
        }
        more
    }
    fn keep(&mut self, stays: impl Fn(&Said) -> bool) {
        let gone = self.said.extract_if(.., |said| !stays(said)).last();
        self.last = gone.or(self.last.take());
    }
    /// Draws what is left, and goes with the last.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.said.is_empty() {
            self.held = false;
            let foot = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                // What was said in the meantime, as the next thing to undo, stands on the same card.
                let empty = foot.read_with(cx, |foot, _| foot.said.is_empty());
                if empty.unwrap_or(true) {
                    window.remove_notification::<Self>(cx);
                }
            });
        }
        cx.notify();
    }

    fn leave(
        &mut self,
        at: usize,
        pressed: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if at >= self.said.len() {
            return;
        }
        let said = self.said.remove(at);
        self.last = Some(said.clone());
        let then = match pressed {
            Some(which) => said.actions.into_iter().nth(which).map(|(_, then)| then),
            None => said.closed,
        };
        self.look(window, cx);
        if let Some(then) = then {
            window.defer(cx, move |window, cx| then(window, cx));
        }
    }
}

impl Render for Foot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let last = self.last.iter().filter(|_| self.said.is_empty());
        let lines = self.said.iter().chain(last).enumerate().map(|(at, said)| {
            let icon = match said.kind {
                Kind::Done => "check",
                Kind::Note => "info",
                Kind::Problem => "error",
            };
            let actions = said.actions.iter().enumerate();
            let mut actions: Vec<_> = actions
                .map(|(which, (words, _))| {
                    let id = SharedString::from(format!("said-action-{at}-{which}"));
                    let button = small_button(id).worded(words.clone());
                    on_ground(button, paint.inverse_primary, cx)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.leave(at, Some(which), window, cx);
                        }))
                        .when_some(said.hint.clone(), |button, hint| button.tip(hint))
                        .named(match which {
                            0 => "toast-action".into(),
                            _ => format!("toast-action {which}"),
                        })
                })
                .collect();
            let beside = !said.is_wide();
            // What goes by itself needs no button for it, and has one where it can be reached.
            let close = said.left.is_none().then(|| {
                let button = tiny_icon_button(("said-close", at), "close", cx.text("ui.close"));
                on_ground(button, paint.on_inverse_surface, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.leave(at, None, window, cx);
                    }))
                    .named("toast-close")
            });
            row()
                .id(("said", at))
                .role(Role::Status)
                .aria_label(said.text.clone())
                .min_h(px(44.))
                .py(px(8.))
                .ps(px(14.))
                .pe(px(if beside && !actions.is_empty() || close.is_some() {
                    8.
                } else {
                    14.
                }))
                .gap(px(10.))
                .when(at > 0, |line| {
                    line.border_t_1()
                        .border_color(paint.on_inverse_surface.opacity(0.16))
                })
                .child(symbol(icon).size(px(18.)).flex_none())
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(div().line_clamp(5).text_ellipsis().says(said.words()))
                        .when(!beside, |text| {
                            let under = row().relative().pt(px(4.)).ms(px(-8.)).gap(px(4.));
                            text.child(under.children(std::mem::take(&mut actions)))
                        }),
                )
                .children(actions)
                .children(close)
                .relative()
                .named("toast")
        });
        column()
            .id("said")
            .w_full()
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(paint.on_inverse_surface)
            .on_hover(cx.listener(|this, over: &bool, _, _| this.held = *over))
            .children(lines)
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::{look::Look, parts::toast_problem, tour::Stands};
    use gpui::{Empty, TestAppContext, VisualTestContext, WindowAppearance, WindowHandle};
    use gpui_component::Root;
    use ows_client::CallError;
    use std::cell::Cell;

    fn window(cx: &mut TestAppContext) -> WindowHandle<Root> {
        cx.update(|cx| {
            gpui_component::init(cx);
            Look::parse("clear:light")
                .expect("a palette and a mode")
                .apply(cx);
        });
        cx.add_window(|window, cx| {
            let view = cx.new(|_| Empty);
            Root::new(view, window, cx)
        })
    }
    fn say(said: Said, window: WindowHandle<Root>, cx: &mut TestAppContext) {
        let said = window.update(cx, |_, window, cx| {
            window.defer(cx, move |window, cx| said.say(window, cx))
        });
        said.expect("the window is there");
        cx.run_until_parked();
    }
    fn foot(window: WindowHandle<Root>, cx: &mut TestAppContext) -> Entity<Foot> {
        let foot = window.update(cx, |_, window, cx| Foot::of(window, cx));
        foot.expect("the window is there")
    }
    /// Lets the clock go on, a tick at a time as it does, and says what stands then.
    fn after(seconds: u64, window: WindowHandle<Root>, cx: &mut TestAppContext) -> Vec<String> {
        for _ in 0..seconds * 4 {
            cx.executor().advance_clock(TICK);
            cx.run_until_parked();
        }
        let foot = foot(window, cx);
        cx.read_entity(&foot, |foot, _| {
            foot.said.iter().map(|said| said.text.to_string()).collect()
        })
    }

    #[gpui::test]
    fn an_open_problem_follows_the_system_appearance(cx: &mut TestAppContext) {
        let mut view = VisualTestContext::from_window(window(cx).into(), cx);
        view.update(|window, cx| {
            cx.set_reduce_motion(true);
            Look::of_system(WindowAppearance::Dark).apply(cx);
            toast_problem(&CallError::Offline, window, cx);
            window.draw(cx).clear(cx);
        });
        for appearance in [WindowAppearance::Light, WindowAppearance::Dark] {
            cx.update(|cx| Look::of_system(appearance).apply(cx));
            view.update(|window, cx| {
                Stands::begin_drawing(window.window_handle());
                window.draw(cx).clear(cx);
                let toast = Stands::place("toast").expect("the problem is still visible");
                let center = toast.center().scale(window.scale_factor());
                assert!(window.painted_quads().iter().any(|quad| {
                    quad.bounds.contains(&center)
                        && quad.background.as_solid() == Some(cx.paint().inverse_surface)
                }));
            });
        }
    }

    #[gpui::test]
    fn nothing_else_takes_a_word_away(cx: &mut TestAppContext) {
        let window = window(cx);
        let undone = Rc::new(Cell::new(0));
        let undo = |text: &'static str, by: i32| {
            let undone = undone.clone();
            Said::new(Kind::Done, text).action("Undo", move |_, _| undone.set(by))
        };
        say(undo("Moved", 1), window, cx);
        assert_eq!(after(4, window, cx), ["Moved"]);
        // Each keeps its own time, and its own way back.
        say(Said::new(Kind::Done, "Saved"), window, cx);
        say(undo("Moved", 2), window, cx);
        say(Said::new(Kind::Problem, "Not sent"), window, cx);
        assert_eq!(
            after(1, window, cx),
            ["Moved", "Saved", "Moved", "Not sent"]
        );
        assert_eq!(after(4, window, cx), ["Moved", "Moved", "Not sent"]);
        let foot = foot(window, cx);
        let press = window.update(cx, |_, window, cx| {
            window.defer(cx, move |window, cx| {
                foot.update(cx, |foot, cx| foot.leave(0, Some(0), window, cx));
            });
        });
        press.expect("the window is there");
        cx.run_until_parked();
        assert_eq!(undone.get(), 1);
        // What did not work stays until the person closes it.
        assert_eq!(after(60, window, cx), ["Not sent"]);
    }

    #[gpui::test]
    fn a_large_dialog_opens_on_what_did_not_work_alone(cx: &mut TestAppContext) {
        let window = window(cx);
        for (kind, text) in [
            (Kind::Done, "Added"),
            (Kind::Problem, "Not sent"),
            (Kind::Note, "Kept"),
        ] {
            say(Said::new(kind, text), window, cx);
        }
        let opens = window.update(cx, |_, window, cx| {
            window.defer(cx, done);
        });
        opens.expect("the window is there");
        cx.run_until_parked();
        assert_eq!(after(0, window, cx), ["Not sent"]);
    }

    #[gpui::test]
    fn time_waits_under_the_pointer(cx: &mut TestAppContext) {
        let window = window(cx);
        say(Said::new(Kind::Done, "Saved"), window, cx);
        let foot = foot(window, cx);
        foot.update(cx, |foot, _| foot.held = true);
        assert_eq!(after(20, window, cx), ["Saved"]);
        foot.update(cx, |foot, _| foot.held = false);
        assert_eq!(after(4, window, cx), ["Saved"]);
        assert!(after(2, window, cx).is_empty());
        // The place is free for the next.
        say(Said::new(Kind::Note, "Again"), window, cx);
        assert_eq!(after(1, window, cx), ["Again"]);
    }

    #[gpui::test]
    fn what_counts_down_goes_at_its_moment(cx: &mut TestAppContext) {
        let window = window(cx);
        let counts = |cx: &mut TestAppContext, seconds: u64| {
            let moment = cx.executor().now() + Duration::from_secs(seconds);
            let words = |left| format!("In {left}").into();
            let said = cx.update(|cx| Said::until(Kind::Note, moment, words, cx));
            said.only("count").action("Undo", |_, _| {})
        };
        let said = counts(cx, 5);
        say(said, window, cx);
        let foot = foot(window, cx);
        let words = |cx: &mut TestAppContext| {
            cx.read_entity(&foot, |foot, _| {
                foot.said.iter().map(Said::words).collect::<Vec<_>>()
            })
        };
        assert_eq!(words(cx), ["In 5"]);
        // It does not wait for the pointer, and what is said meanwhile stands under it.
        foot.update(cx, |foot, _| foot.held = true);
        say(Said::new(Kind::Done, "Saved"), window, cx);
        after(3, window, cx);
        assert_eq!(words(cx), ["In 2", "Saved"]);
        // Another one of its name begins anew in the same place.
        let said = counts(cx, 4);
        say(said, window, cx);
        assert_eq!(words(cx), ["In 4", "Saved"]);
        assert_eq!(after(4, window, cx), ["Saved"]);
    }

    #[gpui::test]
    fn one_of_a_name_stands(cx: &mut TestAppContext) {
        let window = window(cx);
        for text in ["One", "Two"] {
            say(
                Said::new(Kind::Note, text).only("offer").stays(),
                window,
                cx,
            );
        }
        say(Said::new(Kind::Done, "Saved"), window, cx);
        say(Said::new(Kind::Done, "Saved"), window, cx);
        assert_eq!(after(20, window, cx), ["Two"]);
        let gone = window.update(cx, |_, window, cx| {
            window.defer(cx, |window, cx| over("offer", window, cx));
        });
        gone.expect("the window is there");
        cx.run_until_parked();
        assert!(after(1, window, cx).is_empty());
        // The last one gives way in the same moment as the next is said, as when a desk is changed again.
        for text in ["Moved", "Removed"] {
            let next = window.update(cx, |_, window, cx| {
                window.defer(cx, move |window, cx| {
                    over("offer", window, cx);
                    let said = Said::new(Kind::Done, text).only("offer").stays();
                    said.say(window, cx);
                });
            });
            next.expect("the window is there");
            cx.run_until_parked();
            assert_eq!(after(1, window, cx), [text]);
        }
        let cards = window.update(cx, |_, window, cx| {
            let seen = Rc::new(Cell::new(0));
            let there = seen.clone();
            window.defer(cx, move |window, cx| {
                there.set(window.notifications(cx).len())
            });
            seen
        });
        cx.run_until_parked();
        assert_eq!(cards.expect("the window is there").get(), 1);
    }
}
