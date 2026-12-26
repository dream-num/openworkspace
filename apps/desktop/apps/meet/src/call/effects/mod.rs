//! What stands behind the person in the picture of their camera, and what they change of their own preview. The choice
//! holds for every call of this client: before it, in it, and in a call between two. The page's rules are in
//! `modules/meet/client/call/background.ts`, and what does the work is the crate `ows-backdrop`.

mod entries;
mod panel;
mod pictures;
mod told;

pub use entries::entries;
pub use panel::EffectsPanel;
pub use told::{Told, told};

use self::pictures::{COLOURS, Own, Photo};
use super::Desk;
use futures_util::StreamExt;
use gpui::{App, AppContext, Context, Entity, Subscription, Task, Window};
use ows_api::meet::{
    PreferencesGet, PreferencesGetInput, PreferencesUpdate, PreferencesUpdateInput,
    preferences_get::Preferences,
};
use ows_backdrop::{Behind, Effects, Finish, Listening, State, Touch};
use ows_ui::{Calls, Workspace, parts::toast_problem, work};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

/// Where the choice is kept on this computer, for the next time the client starts.
const KEPT: &str = "meet.background";
/// It takes this long as a rule before anything is said of it: most of the time it is there at once.
const SOON: Duration = Duration::from_millis(400);

pub struct Backgrounds {
    effects: Effects,
    /// One of `off`, `soft`, `blur`, `custom`, the colours and the photos: the page's names, and the ends of the ids of
    /// their texts.
    mode: &'static str,
    /// The person's own picture, which can be chosen again for as long as the client runs.
    own: Option<Own>,
    /// A picture that is read now.
    reading: Option<Task<()>>,
    /// Why a picture could not be taken: `invalid` or `missing`.
    problem: Option<&'static str>,
    state: State,
    /// Whether it has been getting ready for so long that the person is told.
    slow: Option<Task<()>>,
    preferences: Option<Preferences>,
    finish: Arc<Mutex<Finish>>,
    _heard: (Listening, Task<()>),
    _followed: Subscription,
}

impl Backgrounds {
    /// Those of this client. Whoever opens a camera asks for them first, so that no picture goes past a choice that was
    /// kept.
    pub fn of(cx: &mut App) -> Entity<Self> {
        let desk = Desk::of(cx);
        if let Some(kept) = desk.read(cx).backgrounds.clone() {
            return kept;
        }
        let engine = desk.read(cx).engine();
        let effects = engine.map(|engine| engine.effects());
        let effects = effects.unwrap_or_default();
        let made = cx.new(|cx| Self::new(effects, cx));
        desk.update(cx, |desk, _| desk.backgrounds = Some(made.clone()));
        made
    }

    fn new(effects: Effects, cx: &mut Context<Self>) -> Self {
        let (tell, mut told) = futures_channel::mpsc::unbounded();
        let listening = effects.listen(move |state| {
            let _ = tell.unbounded_send(state);
        });
        let hears = cx.spawn(async move |this, cx| {
            while let Some(state) = told.next().await {
                if this.update(cx, |this, cx| this.hear(state, cx)).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            effects,
            mode: "off",
            own: None,
            reading: None,
            problem: None,
            state: State::Off,
            slow: None,
            preferences: None,
            finish: Arc::default(),
            _heard: (listening, hears),
            _followed: cx.follow(&["meet.preferences."], Self::read),
        };
        this.read(cx);
        let kept = Workspace::of(cx).store.choice::<String>(KEPT);
        let kept = kept.unwrap_or_else(|| "off".into());
        if Photo::of(&kept).is_some() {
            // It is dark behind the person until the photo is read, and never their room.
            let dark = [[0x20, 0x21, 0x24]; 3];
            this.effects.choose(Some(Behind::Colours(dark)));
        }
        this.choose(&kept, cx);
        this
    }

    fn hear(&mut self, state: State, cx: &mut Context<Self>) {
        self.state = state;
        self.slow = None;
        if state == State::Preparing {
            let told = async move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                cx.background_executor().timer(SOON).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            };
            self.slow = Some(cx.spawn(told));
        }
        cx.notify();
    }

    pub fn mode(&self) -> &'static str {
        self.mode
    }
    /// How the person's own preview is drawn, for whoever draws it on another thread.
    pub fn finish(&self) -> Arc<Mutex<Finish>> {
        self.finish.clone()
    }

    /// Chooses what stands behind them. The same one again tries it once more, where it did not work.
    pub fn choose(&mut self, mode: &str, cx: &mut Context<Self>) {
        self.problem = None;
        self.reading = None;
        if self.state == State::Failed {
            self.again(cx);
            if self.mode == mode {
                return;
            }
        }
        let colours = COLOURS.iter().find(|(id, _)| *id == mode);
        match (mode, colours, Photo::of(mode)) {
            ("off", ..) => self.take("off", None, cx),
            ("soft", ..) => self.take("soft", Some(Behind::Soft), cx),
            ("blur", ..) => self.take("blur", Some(Behind::Blur), cx),
            (_, Some((id, colours)), _) => self.take(id, Some(Behind::Colours(*colours)), cx),
            (_, _, Some(photo)) if self.mode != photo.id => {
                let read = work::aside(move || photo.whole());
                self.reading = Some(cx.spawn(async move |this, cx| {
                    let read = read.await.ok().flatten();
                    let _ = this.update(cx, |this, cx| {
                        this.reading = None;
                        match read {
                            Some(whole) => this.take(photo.id, Some(Behind::Still(whole)), cx),
                            None => this.problem = Some("missing"),
                        }
                        cx.notify();
                    });
                }));
            }
            ("custom", ..) => {
                if let Some(own) = &self.own {
                    let whole = own.whole.clone();
                    self.take("custom", Some(Behind::Still(whole)), cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// Tries once more what is chosen.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.effects.retry();
        cx.notify();
    }

    fn take(&mut self, mode: &'static str, behind: Option<Behind>, cx: &mut Context<Self>) {
        self.effects.choose(behind);
        self.mode = mode;
        // A picture of one's own is gone with the client. Whoever hid their room behind one does not show it the next
        // time.
        let kept = if mode == "custom" { "blur" } else { mode };
        Workspace::of(cx).store.choose(KEPT, &kept);
    }

    /// Blurs the room with one press, or shows it again.
    pub fn turn_blur(&mut self, cx: &mut Context<Self>) {
        let mode = if self.mode == "blur" { "off" } else { "blur" };
        self.choose(mode, cx);
    }

    /// Asks for a picture of the person's own.
    fn ask(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.problem = None;
        cx.notify();
        ows_ui::files::choose(false, window, cx, |this, mut paths, _, cx| {
            if let Some(path) = paths.pop() {
                this.read_own(path, cx);
            }
        });
    }
    fn read_own(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let read = work::aside(move || Own::read(&path));
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = read.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                match read {
                    Some(own) => {
                        this.own = Some(own);
                        this.choose("custom", cx);
                    }
                    None => this.problem = Some("invalid"),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<PreferencesGet>("", PreferencesGetInput {}, |this, answer, _| {
            if let Ok(answer) = answer {
                this.prefer(answer.preferences);
            }
        });
    }
    fn prefer(&mut self, preferences: Preferences) {
        *self.finish.lock().unwrap() = Finish {
            light: preferences.lighting_adjustment,
            touch: match preferences.appearance_touch_up.as_str() {
                "subtle" => Touch::Subtle,
                "smooth" => Touch::Smooth,
                _ => Touch::Off,
            },
        };
        self.preferences = Some(preferences);
    }
    /// Changes how the person sees themselves. The workspace keeps it, as the page does.
    fn change(
        &mut self,
        input: PreferencesUpdateInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.call_in::<PreferencesUpdate>(window, input, |this, answer, window, cx| match answer {
            Ok(answer) => this.prefer(answer.preferences),
            Err(error) => {
                toast_problem(&error, window, cx);
                this.read(cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{pictures::PLACES, *};
    use serde_json::{Value, from_str};

    /// The names are put together from what is chosen, so no search of the code finds them.
    #[test]
    fn everything_that_can_be_chosen_has_a_name_in_both_languages() {
        let photos = PLACES
            .iter()
            .flat_map(|(_, all)| all.iter().map(|it| it.id));
        let own = ["off", "soft", "blur", "custom", "invalid", "missing"];
        let of = own.into_iter().chain(photos);
        let of = of.chain(COLOURS.iter().map(|(id, _)| *id));
        let of = of.chain(PLACES.iter().map(|(group, _)| *group));
        for id in of {
            for texts in [
                include_str!("../../../texts/en.json"),
                include_str!("../../../texts/zh-CN.json"),
            ] {
                let texts: Value = from_str(texts).unwrap();
                assert!(texts[format!("meet.effects.{id}")].is_string(), "{id}");
            }
        }
    }
}
