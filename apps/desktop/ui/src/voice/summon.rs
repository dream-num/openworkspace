//! Talking to one's agent from anywhere in the client: a key that is held, or the star in the client's bar. This hears
//! both, and says to the capsule of `apps/copilot` what they come to (`VoiceSummon.tsx` and `panels.tsx` of the page).
//!
//! The client's window has a capsule, and so has each window of its own with room for the agent beside its page. The one
//! in which the person began has the turn until it is over, whichever window comes to the front meanwhile.
//!
//! No other program's keys are heard, and nothing asks the system for more than a window has. The framework tells
//! neither the side of a modifier nor a key that goes to a web view. Where the program names [`Keys`] of its own, as on
//! a Mac, both are known, and [`Summon::knows`] says what holds here.

use super::{
    hold::{Act, Answer, Hold, LONG, Now, State},
    is_busy,
    rim::{self, Rim},
    shortcut::{Key, Recorded, Recording, Shortcut},
};
use crate::{
    apart,
    workspace::{self, Over},
};
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, DispatchPhase, Global, Hitbox,
    HitboxBehavior, InteractiveElement, IntoElement, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, SharedString,
    Styled, Subscription, Task, Window, WindowId, canvas, deferred, div, px,
};
use std::{
    any::Any,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, OnceLock},
    time::Duration,
};

/// The panel whose button is the star.
pub const PANEL: &str = "copilot";
/// How far the pointer may slip before the star counts as held.
const SLIPS: f64 = 28.;

/// The keys of this computer's keyboard, where the system says more of them than the framework.
pub trait Keys: Send + Sync {
    /// Tells every key of the client's windows to `summon` until what is answered is dropped. Nothing where the
    /// framework's keys have to do.
    fn hear(&self, summon: Summon) -> Option<Box<dyn Any>>;
    /// Which of the two keys of this modifier is down, where the system says so.
    fn side(&self, _modifier: &str) -> Option<&'static str> {
        None
    }
    fn knows_sides(&self) -> bool;
}
struct Used(Arc<dyn Keys>);
impl Global for Used {}
/// Hears the keyboard by `keys` from now on.
pub fn use_keys(keys: Arc<dyn Keys>, cx: &mut App) {
    cx.set_global(Used(keys));
}

/// What holds for the shortcut on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Knows {
    /// Left and right are told apart. Otherwise either key counts.
    pub sides: bool,
    /// It is heard while a page of the workspace, such as an editor, has the focus.
    pub pages: bool,
}

static CAPSULE: OnceLock<Over> = OnceLock::new();
/// Names the view that is the capsule: over every app of the client's window, and in the windows of their own that have
/// the star. Once, when the client starts.
pub fn shows(capsule: Over) {
    let _ = CAPSULE.set(capsule);
    workspace::over(capsule);
}
/// The capsule of a window of its own, whose [`beside::now`](crate::beside::now) is known by then.
pub(crate) fn capsule(window: &mut Window, cx: &mut App) -> Option<AnyView> {
    CAPSULE.get().map(|make| make(window, cx))
}

/// What the star shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Star {
    #[default]
    Quiet,
    Listening,
    Polishing,
}
#[derive(Clone, Default, PartialEq)]
pub struct Shown {
    pub star: Star,
    /// What its strip says after its name, where one can talk.
    pub hint: Option<SharedString>,
}

enum Told {
    /// What is to be done, by the capsule of this window.
    Act(Option<WindowId>, Act),
    /// The star is pressed for this time.
    Press(usize),
    Recorded(Recorded),
}
struct Press {
    window: WindowId,
    at: Point<Pixels>,
    held: bool,
}
struct Inner {
    hold: Hold,
    shortcut: Option<Shortcut>,
    /// Whether there is a model that listens, an agent to talk to and nothing said yet.
    on: bool,
    free: bool,
    /// The microphone is on its way.
    opens: bool,
    /// The window with a capsule that has the focus.
    here: Option<WindowId>,
    /// The window that has the turn, which is the last one that had it while nobody speaks.
    turn: Option<WindowId>,
    /// Whether [`Keys`] tells the keys, and not the framework.
    by_system: bool,
    recording: Option<Recording>,
    press: Option<Press>,
    presses: usize,
    was_held: bool,
    /// What the framework said last, and which sides are down.
    modifiers: Modifiers,
    sides: [Option<&'static str>; 4],
    tells: mpsc::UnboundedSender<Told>,
}
impl Inner {
    fn can_start(&self) -> bool {
        self.on && self.free && self.recording.is_none() && !is_busy()
    }
    fn does<T>(&mut self, act: impl FnOnce(&mut Hold, Now, &mut Vec<Act>) -> T) -> T {
        let mut acts = vec![];
        if self.hold.state() == State::Idle {
            self.turn = self.press.as_ref().map(|press| press.window).or(self.here);
        }
        let now = Now {
            shortcut: self.shortcut.as_ref().filter(|_| self.on),
            can_start: self.can_start(),
        };
        let answer = act(&mut self.hold, now, &mut acts);
        for act in acts {
            let _ = self.tells.unbounded_send(Told::Act(self.turn, act));
        }
        answer
    }
    fn hears(&mut self, key: &Key, down: bool) -> Answer {
        if let Some(recording) = &mut self.recording {
            if let Some(recorded) = recording.hears(key, down) {
                if recorded != Recorded::Refused {
                    self.recording = None;
                }
                let _ = self.tells.unbounded_send(Told::Recorded(recorded));
            }
            return Answer {
                heard: true,
                taken: down && !key.is_modifier(),
            };
        }
        match down {
            true => self.does(|hold, now, acts| hold.down(key, now, acts)),
            false => self.does(|hold, _, acts| hold.up(key, acts)),
        }
    }
}

type Ear<T> = Rc<dyn Fn(T, &mut App)>;
struct Talks {
    summon: Summon,
    shown: Shown,
    /// The window whose capsule says that the star is not quiet.
    of: Option<WindowId>,
    ears: HashMap<WindowId, Ear<Act>>,
    records: Option<Ear<Recorded>>,
    _told: Task<()>,
    _keys: Option<Box<dyn Any>>,
    _framework: Subscription,
}
impl Global for Talks {}

/// The key and the star of this client. [`Keys`] may tell it a key wherever it is on the main thread.
#[derive(Clone)]
pub struct Summon(Arc<Mutex<Inner>>);
impl Summon {
    pub fn of(cx: &mut App) -> Self {
        if let Some(talks) = cx.try_global::<Talks>() {
            return talks.summon.clone();
        }
        let (tells, mut told) = mpsc::unbounded();
        let summon = Self(Arc::new(Mutex::new(Inner {
            hold: Hold::default(),
            shortcut: None,
            on: false,
            free: true,
            opens: false,
            here: None,
            turn: None,
            by_system: false,
            recording: None,
            press: None,
            presses: 0,
            was_held: false,
            modifiers: Modifiers::default(),
            sides: [None; 4],
            tells,
        })));
        let does = summon.clone();
        let hears = cx.spawn(async move |cx| {
            while let Some(told) = told.next().await {
                cx.update(|cx| does.told(told, cx));
            }
        });
        let keys = cx.try_global::<Used>().map(|used| used.0.clone());
        let keys = keys.and_then(|keys| keys.hear(summon.clone()));
        summon.inner().by_system = keys.is_some();
        let framework = summon.clone();
        // Before the keys of whatever has the focus: Enter sends what was said, and not what is written there.
        let framework = cx.intercept_keystrokes(move |event, window, cx| {
            let mut around = event.context_stack.iter();
            let inside = around.any(|one| one.contains("Shell") || one.contains(apart::CONTEXT));
            if framework.keystroke(&event.keystroke, inside) {
                cx.stop_propagation();
                window.prevent_default();
            }
        });
        cx.set_global(Talks {
            summon: summon.clone(),
            shown: Shown::default(),
            of: None,
            ears: HashMap::new(),
            records: None,
            _told: hears,
            _keys: keys,
            _framework: framework,
        });
        summon
    }
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap()
    }

    fn told(&self, told: Told, cx: &mut App) {
        let after = |due: Box<dyn Fn(&Self)>| {
            let summon = self.clone();
            let time = cx.background_executor().timer(LONG);
            cx.spawn(async move |_| {
                time.await;
                due(&summon);
            })
            .detach();
        };
        match told {
            Told::Act(_, Act::Arm(turn)) => after(Box::new(move |summon| {
                summon
                    .inner()
                    .does(|hold, now, acts| hold.due(turn, now, acts));
            })),
            Told::Press(turn) => after(Box::new(move |summon| summon.pressed_long(turn))),
            Told::Act(window, act) => {
                let ears = &cx.global::<Talks>().ears;
                if let Some(ear) = window.and_then(|window| ears.get(&window)).cloned() {
                    ear(act, cx);
                }
            }
            Told::Recorded(recorded) => {
                if let Some(ear) = cx.global::<Talks>().records.clone() {
                    ear(recorded, cx);
                }
            }
        }
    }

    // What the capsule says.

    /// Tells `ear` what is to be done in this window.
    pub fn tell(&self, window: WindowId, ear: impl Fn(Act, &mut App) + 'static, cx: &mut App) {
        cx.global_mut::<Talks>().ears.insert(window, Rc::new(ear));
    }
    /// The window goes, with its capsule. Nobody can talk once that was the last.
    pub fn leaves(&self, window: WindowId, cx: &mut App) {
        let talks = cx.global_mut::<Talks>();
        talks.ears.remove(&window);
        let is_last = talks.ears.is_empty();
        {
            let mut inner = self.inner();
            inner.on &= !is_last;
            inner.here.take_if(|here| *here == window);
            if inner.turn.take_if(|turn| *turn == window).is_some() {
                inner.hold.reset();
                (inner.free, inner.opens, inner.press) = (true, false, None);
            }
        }
        let hint = talks.shown.hint.clone().filter(|_| !is_last);
        let star = Star::Quiet;
        self.show(window, Shown { star, hint }, cx);
    }
    /// Whether one can talk here, and the shortcut for it.
    pub fn offer(&self, on: bool, shortcut: &str) {
        let mut inner = self.inner();
        inner.on = on;
        inner.shortcut = Shortcut::of(shortcut);
    }
    /// Whether nothing is said or sent yet, and whether the microphone is on its way.
    pub fn stands(&self, free: bool, opens: bool) {
        let mut inner = self.inner();
        inner.free = free;
        inner.opens = opens;
    }
    /// A window with a capsule has the focus, or lost it. Which of two is told first is the system's to say.
    pub fn focus(&self, window: WindowId, here: bool) {
        let mut inner = self.inner();
        if inner.here.is_some_and(|before| here == (before != window)) {
            inner.modifiers = Modifiers::default();
            let opens = inner.opens;
            inner.does(|hold, _, acts| hold.blur(opens, acts));
            inner.here = None;
        }
        if here {
            inner.here = Some(window);
        }
    }
    /// The window is not seen any more.
    pub fn hidden(&self, window: WindowId) {
        let mut inner = self.inner();
        if inner.turn == Some(window) {
            inner.does(|hold, _, acts| hold.hidden(acts));
        }
    }
    pub fn lock(&self) {
        self.inner().does(|hold, _, acts| hold.lock(acts));
    }
    pub fn reset(&self) {
        self.inner().hold.reset();
    }
    /// What the star of this window shows. It is the same in every window: one sees anywhere that somebody listens.
    pub fn show(&self, window: WindowId, mut shown: Shown, cx: &mut App) {
        let talks = cx.global_mut::<Talks>();
        if shown.star != Star::Quiet {
            talks.of = Some(window);
        } else if talks.of.is_some_and(|of| of != window) {
            // Another one listens.
            shown.star = talks.shown.star;
        } else {
            talks.of = None;
        }
        if talks.shown != shown {
            talks.shown = shown;
            cx.refresh_windows();
        }
    }

    // What the settings say.

    pub fn knows(&self, cx: &App) -> Knows {
        let keys = cx.try_global::<Used>();
        Knows {
            sides: keys.is_some_and(|used| used.0.knows_sides()),
            pages: self.inner().by_system,
        }
    }
    /// Tells `ear` which key is pressed, in place of whatever the key does.
    pub fn record(&self, ear: impl Fn(Recorded, &mut App) + 'static, cx: &mut App) {
        cx.global_mut::<Talks>().records = Some(Rc::new(ear));
        let mut inner = self.inner();
        inner.hold.reset();
        inner.recording = Some(Recording::default());
    }
    pub fn record_no_more(&self) {
        self.inner().recording = None;
    }

    // What the keyboard says.

    /// A key of one of the client's windows, by [`Keys`]. Whoever tells it asks nobody else about what is taken.
    /// `in_page` is a key that goes to a page of the workspace, which has a shortcut of its own for the same: it would
    /// ask for a microphone that no page gets here.
    pub fn hears(&self, key: &Key, down: bool, in_page: bool) -> bool {
        let mut inner = self.inner();
        // Nobody is listened to in a window that does not show it.
        let begins = inner.hold.state() == State::Idle && inner.recording.is_none();
        let answer = match begins && inner.here.is_none() {
            true => Answer::default(),
            false => inner.hears(key, down),
        };
        let own = inner.shortcut.as_ref().filter(|_| inner.on && in_page);
        let own = own.is_some_and(|own| own.is(key) && (own.is_modifier() || own.begins(key)));
        // Whoever heard a modifier go down has to hear it go up.
        own || answer.taken && !key.is_modifier()
    }

    /// A keystroke, by the framework. It is said for a modifier alone too, once that is let go.
    fn keystroke(&self, stroke: &Keystroke, inside: bool) -> bool {
        let mut inner = self.inner();
        let begins = inner.hold.state() == State::Idle && inner.recording.is_none();
        let Some(code) = code(&stroke.key).filter(|_| !inner.by_system && (inside || !begins))
        else {
            return false;
        };
        inner.hears(&held(code, stroke.modifiers), true).taken
    }
    fn key_up(&self, stroke: &Keystroke) -> bool {
        let mut inner = self.inner();
        match code(&stroke.key).filter(|_| !inner.by_system) {
            Some(code) => inner.hears(&held(code, stroke.modifiers), false).taken,
            None => false,
        }
    }
    /// The framework says which modifiers are down now, and not which key that was.
    fn modifiers(&self, now: Modifiers, side: impl Fn(&str) -> Option<&'static str>) {
        let mut inner = self.inner();
        if inner.by_system {
            return;
        }
        let list = |of: Modifiers| [of.control, of.alt, of.shift, of.platform];
        let (before, after) = (list(inner.modifiers), list(now));
        inner.modifiers = now;
        for (at, name) in ["Control", "Alt", "Shift", "Meta"].into_iter().enumerate() {
            if before[at] == after[at] {
                continue;
            }
            if after[at] {
                inner.sides[at] = side(name);
            }
            let code = format!("{name}{}", inner.sides[at].unwrap_or_default());
            inner.hears(&held(code, now), after[at]);
        }
    }

    // What the pointer says.

    fn press(&self, window: WindowId, at: Point<Pixels>) {
        let mut inner = self.inner();
        inner.was_held = false;
        inner.press = None;
        if inner.can_start() {
            let held = false;
            inner.press = Some(Press { window, at, held });
            inner.presses += 1;
            let _ = inner.tells.unbounded_send(Told::Press(inner.presses));
        }
    }
    fn pressed_long(&self, turn: usize) {
        let mut inner = self.inner();
        let can = inner.presses == turn && inner.can_start();
        let Some(press) = inner.press.as_mut().filter(|_| can) else {
            return;
        };
        press.held = true;
        inner.was_held = true;
        inner.does(Hold::pointer);
    }
    fn slips(&self, to: Point<Pixels>) {
        let mut inner = self.inner();
        let far = |press: &Press| !press.held && (to - press.at).magnitude() > SLIPS;
        if inner.press.as_ref().is_some_and(far) {
            inner.press = None;
        }
    }
    fn lets_go(&self) {
        let mut inner = self.inner();
        if inner.press.take().is_some_and(|press| press.held) {
            inner.does(|hold, _, acts| hold.pointer_ends(Act::Finish, acts));
        }
    }
    /// Whether the capsule of this window has the turn.
    pub fn is_in(window: &Window, cx: &App) -> bool {
        let of = cx.try_global::<Talks>().and_then(|talks| talks.of);
        of == Some(window.window_handle().window_id())
    }
    /// Whether the press that ends was no click, as the star was held.
    pub fn was_held(cx: &App) -> bool {
        let talks = cx.try_global::<Talks>();
        talks.is_some_and(|talks| std::mem::take(&mut talks.summon.inner().was_held))
    }
}

/// What the star shows now.
pub fn shown(cx: &App) -> Shown {
    let talks = cx.try_global::<Talks>();
    talks.map(|talks| talks.shown.clone()).unwrap_or_default()
}

fn held(code: impl Into<String>, with: Modifiers) -> Key {
    Key {
        code: code.into(),
        control: with.control,
        alt: with.alt,
        shift: with.shift,
        meta: with.platform,
        again: false,
    }
}
/// The place on the keyboard that the framework's name stands for. It goes by the letter, so another layout has its own
/// places. Nothing for a modifier alone, which is heard otherwise.
fn code(key: &str) -> Option<String> {
    let named = match key {
        "space" | " " => "Space",
        "escape" => "Escape",
        "enter" => "Enter",
        "." => "Period",
        "," => "Comma",
        "/" => "Slash",
        ";" => "Semicolon",
        "'" => "Quote",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "\\" => "Backslash",
        "-" => "Minus",
        "=" => "Equal",
        "`" => "Backquote",
        "pause" => "Pause",
        "insert" => "Insert",
        "alt" | "shift" | "control" | "platform" | "function" => return None,
        _ => "",
    };
    let one = key.chars().next().filter(|_| key.chars().count() == 1);
    Some(match one {
        _ if !named.is_empty() => named.to_owned(),
        Some(letter) if letter.is_ascii_alphabetic() => {
            format!("Key{}", letter.to_ascii_uppercase())
        }
        Some(digit) if digit.is_ascii_digit() => format!("Digit{digit}"),
        // A function key, or one that no shortcut has.
        _ => key.to_uppercase(),
    })
}

/// Hears the framework's keys in everything that `root` holds. A dialog is no part of the client's root: there only a
/// key with a modifier is heard, and only while somebody is listened to.
pub fn hears<E: InteractiveElement>(root: E, cx: &mut App) -> E {
    let summon = Summon::of(cx);
    let up = summon.clone();
    root.on_modifiers_changed(move |event, _, cx| {
        let keys = cx.try_global::<Used>().map(|used| used.0.clone());
        summon.modifiers(event.modifiers, |modifier| keys.as_ref()?.side(modifier));
    })
    .capture_key_up(move |event, _, cx| {
        if up.key_up(&event.keystroke) {
            cx.stop_propagation();
        }
    })
}

/// Hears whether the button that holds this is held. The button's own click asks [`Summon::was_held`] first.
pub fn holds(cx: &App) -> impl IntoElement {
    let summon = cx.try_global::<Talks>().map(|talks| talks.summon.clone());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, over: Hitbox, window, _| {
            let Some(summon) = summon else { return };
            let (moves, ends) = (summon.clone(), summon.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                let is_own = event.button == MouseButton::Left && over.is_hovered(window);
                if phase == DispatchPhase::Capture && is_own {
                    summon.press(window.window_handle().window_id(), event.position);
                }
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    moves.slips(event.position);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    ends.lets_go();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// The star of the bar, which breathes while the agent listens.
pub fn star(size: f32, cx: &App) -> AnyElement {
    let whole = div().size(px(size)).flex().items_center().justify_center();
    if shown(cx).star == Star::Quiet || cx.reduce_motion() {
        return whole.child(rim::star(size, 0.)).into_any_element();
    }
    let breathes = Animation::new(Duration::from_millis(1600)).repeat();
    let star = div().with_animation("voice-star", breathes, move |place, way| {
        place.child(rim::star(size * (1. + 0.12 * rim::there_and_back(way)), 0.))
    });
    whole.child(star).into_any_element()
}
/// The frame that turns around the star's button meanwhile. It stands beside the button, which cuts off what is wider
/// than itself, in what is as large and as round as `radius`.
pub fn frame(radius: f32, cx: &App) -> Option<AnyElement> {
    let turns = match shown(cx).star {
        Star::Quiet => return None,
        Star::Polishing => 900,
        Star::Listening => 1800,
    };
    let Rim {
        aqua,
        blue,
        lilac,
        tertiary,
    } = Rim::of(cx);
    let colors = [aqua, blue, lilac, tertiary, aqua];
    let colors: rim::Colors = (0..5).map(|at| at as f32 / 4.).zip(colors).collect();
    let place = div().absolute().inset(px(-3.));
    let draw = move |way: f32| rim::frame(radius, 2., colors.clone(), way);
    if cx.reduce_motion() {
        return Some(deferred(place.child(draw(0.))).into_any_element());
    }
    let turns = Animation::new(Duration::from_millis(turns)).repeat();
    let place = place.with_animation("voice-frame", turns, move |place, way| {
        place.child(draw(way))
    });
    // Its corners reach over what is under the bar, which is painted later.
    Some(deferred(place).into_any_element())
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::{super::Busy, super::shortcut::tests::key, *};
    use gpui::{TestAppContext, point};
    use std::cell::RefCell;

    /// The client's window.
    fn own() -> WindowId {
        WindowId::from(1)
    }
    /// One can talk, and what is to be done is written down.
    fn talks(shortcut: &str, cx: &mut TestAppContext) -> (Summon, Rc<RefCell<Vec<Act>>>) {
        let acts = Rc::new(RefCell::new(vec![]));
        let heard = acts.clone();
        let summon = cx.update(|cx| {
            let summon = Summon::of(cx);
            summon.tell(own(), move |act, _| heard.borrow_mut().push(act), cx);
            summon.offer(true, shortcut);
            summon.focus(own(), true);
            summon
        });
        (summon, acts)
    }
    fn waits(millis: u64, cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(millis));
        cx.run_until_parked();
    }
    fn with(alt: bool) -> Modifiers {
        Modifiers {
            alt,
            ..Default::default()
        }
    }

    #[gpui::test]
    fn the_key_is_held_let_go_and_sent(cx: &mut TestAppContext) {
        let (summon, acts) = talks("AltRight", cx);
        summon.modifiers(with(true), |_| None);
        waits(200, cx);
        assert_eq!(*acts.borrow(), []);
        waits(30, cx);
        summon.modifiers(with(false), |_| None);
        waits(0, cx);
        assert_eq!(*acts.borrow(), [Act::Start, Act::Finish]);
        // The other key, where the system says which it is.
        summon.modifiers(with(true), |_| Some("Left"));
        waits(300, cx);
        summon.modifiers(with(false), |_| None);
        assert_eq!(acts.borrow().len(), 2);
    }

    #[gpui::test]
    fn the_star_is_held_and_a_click_stays_one(cx: &mut TestAppContext) {
        let (summon, acts) = talks("off", cx);
        let at = |x: f32| point(px(x), px(10.));
        summon.press(own(), at(10.));
        waits(100, cx);
        summon.lets_go();
        waits(300, cx);
        assert!(!cx.update(|cx| Summon::was_held(cx)));
        // It slips away too early, and is a click still.
        summon.press(own(), at(10.));
        summon.slips(at(39.));
        waits(300, cx);
        summon.lets_go();
        assert!(!cx.update(|cx| Summon::was_held(cx)));
        assert_eq!(*acts.borrow(), []);
        // Once it is held it may go anywhere.
        summon.press(own(), at(10.));
        summon.slips(at(37.));
        waits(220, cx);
        summon.slips(at(400.));
        summon.lets_go();
        waits(0, cx);
        assert!(cx.update(|cx| Summon::was_held(cx)));
        assert_eq!(*acts.borrow(), [Act::Start, Act::Finish]);
    }

    #[gpui::test]
    fn nothing_starts_where_it_would_be_in_the_way(cx: &mut TestAppContext) {
        let (summon, acts) = talks("AltRight", cx);
        let tries = |cx: &mut TestAppContext| {
            summon.hears(&key("AltRight"), true, false);
            waits(300, cx);
            summon.hears(&key("AltRight"), false, false);
            waits(0, cx);
            std::mem::take(&mut *acts.borrow_mut()).len()
        };
        assert_eq!(tries(cx), 2);
        summon.stands(false, false);
        assert_eq!(tries(cx), 0);
        summon.stands(true, false);
        let other = Busy::new();
        assert_eq!(tries(cx), 0);
        drop(other);
        summon.focus(own(), false);
        assert_eq!(tries(cx), 0);
        summon.focus(own(), true);
        summon.offer(false, "AltRight");
        assert_eq!(tries(cx), 0);
        summon.offer(true, "AltRight");
        assert_eq!(tries(cx), 2);
    }

    #[gpui::test]
    fn a_window_of_its_own_has_its_turn(cx: &mut TestAppContext) {
        let (summon, acts) = talks("AltRight", cx);
        let (other, heard) = (WindowId::from(2), Rc::new(RefCell::new(vec![])));
        let hears = heard.clone();
        cx.update(|cx| summon.tell(other, move |act, _| hears.borrow_mut().push(act), cx));
        let taken = |acts: &Rc<RefCell<Vec<Act>>>| std::mem::take(&mut *acts.borrow_mut());
        let press = |down| summon.hears(&key("AltRight"), down, false);
        // The other comes to the front before the client's hears that it lost the focus.
        summon.focus(other, true);
        summon.focus(own(), false);
        press(true);
        waits(300, cx);
        press(false);
        waits(0, cx);
        assert_eq!(taken(&heard), [Act::Start, Act::Finish]);
        assert_eq!(taken(&acts), []);
        // What is locked goes on when the person turns to the client's window, and ends where it began.
        press(true);
        waits(300, cx);
        summon.lock();
        summon.focus(other, false);
        summon.focus(own(), true);
        summon.hidden(own());
        waits(0, cx);
        assert_eq!(taken(&heard), [Act::Start, Act::Lock]);
        summon.hears(&key("Escape"), true, false);
        waits(0, cx);
        assert_eq!(taken(&heard), [Act::Cancel]);
        // What is only held ends with the focus.
        press(true);
        waits(300, cx);
        summon.focus(other, true);
        waits(0, cx);
        assert_eq!(taken(&acts), [Act::Start, Act::Cancel]);

        let listens = |star| Shown { star, hint: None };
        cx.update(|cx| {
            summon.show(other, listens(Star::Listening), cx);
            // The client's window has nothing to say on it.
            summon.show(own(), listens(Star::Quiet), cx);
            assert_eq!(shown(cx).star, Star::Listening);
            summon.leaves(other, cx);
            assert_eq!(shown(cx).star, Star::Quiet);
        });
        // Its window is gone, and one can talk in the client's still.
        summon.focus(own(), true);
        press(true);
        waits(300, cx);
        press(false);
        waits(0, cx);
        assert_eq!(taken(&acts), [Act::Start, Act::Finish]);
        assert_eq!(taken(&heard), []);
    }

    #[gpui::test]
    fn a_page_never_hears_the_key(cx: &mut TestAppContext) {
        let (summon, _) = talks("AltRight", cx);
        assert!(!summon.hears(&key("AltRight"), true, false));
        assert!(summon.hears(&key("AltRight"), true, true));
        assert!(!summon.hears(&key("AltLeft"), true, true));
        summon.offer(true, "off");
        assert!(!summon.hears(&key("AltRight"), true, true));
    }

    #[gpui::test]
    fn a_shortcut_is_recorded_and_does_nothing_meanwhile(cx: &mut TestAppContext) {
        let (summon, acts) = talks("AltRight", cx);
        let recorded = Rc::new(RefCell::new(vec![]));
        let heard = recorded.clone();
        cx.update(|cx| summon.record(move |one, _| heard.borrow_mut().push(one), cx));
        assert!(summon.hears(&key("KeyA"), true, false));
        assert!(!summon.hears(&key("AltRight"), true, false));
        assert!(summon.hears(&key("Alt+Period"), true, false));
        waits(300, cx);
        let is = Recorded::Is("Alt+Period".into());
        assert_eq!(*recorded.borrow(), [Recorded::Refused, is]);
        assert_eq!(*acts.borrow(), []);
    }

    #[test]
    fn the_framework_s_names_are_places_on_the_keyboard() {
        for (key, place) in [
            ("a", "KeyA"),
            ("7", "Digit7"),
            (".", "Period"),
            ("space", "Space"),
            ("f8", "F8"),
            ("left", "LEFT"),
        ] {
            assert_eq!(code(key).as_deref(), Some(place));
        }
        assert_eq!(code("alt"), None);
    }
}
