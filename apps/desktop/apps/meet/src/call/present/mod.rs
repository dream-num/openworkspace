//! A file of the workspace that somebody presents in the call: everyone opens it on their own screen, and whoever
//! follows goes where the presenter goes (docs/ui/meet.md, "Presenting"). The stage is the page's own, which is in the
//! file's room: it shows the others where the presenter is, and tells them where this person goes. The client draws what
//! stands around it, and leads it by its address (`modules/meet/client/PresentedFile.tsx`).

mod draw;
mod pick;
mod place;
mod spoken;

pub use pick::ask;
pub use spoken::title as wished;

use super::{Room, panels::Hosting};
use gpui::{AppContext, Context, Entity, Subscription, Task, Window};
use ows_api::{
    Capability,
    meet::{
        PresentGet, PresentGetInput, PresentGetOutput, PresentNarrate, PresentNarrateInput,
        PresentStart, PresentStartInput, PresentStop, PresentStopInput, PresentView,
        PresentViewInput,
        present_get::{Presentation, View},
        present_start,
    },
    office::{SlideRead, SlideReadInput},
};
use ows_ui::{Calls, Look, Words};
use ows_web::{Happened, Part, WebPage};
use serde::Deserialize;
use std::time::{Duration, Instant};

/// How often the presenter's place is asked for, for the client's own bars. The page hears of it from the file's room.
const BEAT: Duration = Duration::from_secs(1);
/// And how often whether anything is presented, for when the workspace's word of it was missed.
const SELDOM: Duration = Duration::from_secs(15);

/// A slide, as its presenter needs it.
#[derive(Clone, Debug, Default, Deserialize)]
struct Slide {
    id: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    elements: Vec<Element>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Element {
    role: String,
    text: String,
}
impl Slide {
    fn title(&self) -> Option<&str> {
        let titled = self.elements.iter().find(|it| it.role == "title");
        let text = titled?.text.trim();
        (!text.is_empty()).then_some(text)
    }
}
#[derive(Deserialize)]
struct Deck {
    slides: Vec<Slide>,
}

/// What only the presenter of a deck sees beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Aside {
    #[default]
    Nothing,
    Slides,
    Notes,
}

pub struct Presented {
    room: Entity<Room>,
    hosting: Entity<Hosting>,
    known: PresentGetOutput,
    /// The person goes where the presenter goes.
    follows: bool,
    /// How the file looks for this person alone, if they chose it.
    dark: Option<bool>,
    /// Where they sent the deck last from the client's controls.
    turned: Option<place::Turned>,
    /// The slideshow has the whole screen, and whether the window had it before.
    whole: Option<bool>,
    deck: Vec<Slide>,
    aside: Aside,
    /// Since when the slideshow runs that the person presents, and whether they see their notes beside it.
    played: Option<Instant>,
    console: bool,
    /// The stage of the page, with what is heard from it.
    page: Option<(Entity<WebPage>, Subscription)>,
    /// Whether an agent can speak about a page at this moment. Asked once somebody could have it do so.
    narrates: Option<bool>,
    busy: bool,
    read_at: Option<Instant>,
    _beats: Task<()>,
    _news: Subscription,
}

impl Presented {
    pub fn new(room: Entity<Room>, hosting: Entity<Hosting>, cx: &mut Context<Self>) -> Self {
        cx.observe(&hosting, |_, _, cx| cx.notify()).detach();
        let beats = cx.spawn(async move |this, cx| {
            let beat = |this: &mut Self, cx: &mut Context<Self>| {
                let pause = if this.now().is_some() { BEAT } else { SELDOM };
                if this.read_at.is_none_or(|at| at.elapsed() >= pause) {
                    this.read(cx);
                }
            };
            while this.update(cx, beat).is_ok() {
                cx.background_executor().timer(BEAT).await;
            }
        });
        Self {
            room,
            hosting,
            known: PresentGetOutput::default(),
            follows: true,
            dark: None,
            turned: None,
            whole: None,
            deck: vec![],
            aside: Aside::Nothing,
            played: None,
            console: false,
            page: None,
            narrates: None,
            busy: false,
            read_at: None,
            _beats: beats,
            _news: cx.follow(&["meet.presentation."], Self::read),
        }
    }

    /// What is presented now.
    pub fn now(&self) -> Option<&Presentation> {
        self.known.presentation.as_ref()
    }
    fn view(&self) -> Option<&View> {
        self.now()?.view.as_ref()
    }

    /// Whether it is this person's own presentation.
    pub fn is_mine(&self, cx: &gpui::App) -> bool {
        let you = self.room.read(cx).you();
        self.now().is_some_and(|it| it.presenter.participant == you)
    }

    /// Whether the person may open the file themselves, and not only see it while it is presented.
    fn may_open(&self, cx: &gpui::App) -> bool {
        let rights = self.known.effective_rights.as_ref();
        self.is_mine(cx) || rights.is_some_and(|rights| rights.access == "own")
    }

    /// Why the person may only look, though they may do more with the file at other times.
    fn only_looks(&self) -> Option<&str> {
        let rights = self.known.effective_rights.as_ref()?;
        rights.view_only_reason.as_deref()
    }

    /// Whether the person appointed the agent that would speak about the file: it is theirs to have it do so.
    fn has_speaker(&self, cx: &gpui::App) -> bool {
        let agent = self.now().and_then(|it| it.presenter.kind.as_deref()) == Some("agent");
        self.hosting.read(cx).is_mine(cx) && (agent || self.is_mine(cx))
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let room = self.room.read(cx);
        // Only a meeting has files presented in it.
        let Some(call) = room.id().filter(|_| room.is_meeting()) else {
            return;
        };
        let input = PresentGetInput {
            call: call.to_owned(),
        };
        self.read_at = Some(Instant::now());
        cx.call::<PresentGet>(input, |this, answer, cx| {
            // What cannot be read now is read again a moment later.
            if let Ok(answer) = answer {
                this.took(answer, cx);
            }
        });
    }

    fn took(&mut self, mut new: PresentGetOutput, cx: &mut Context<Self>) {
        let of = |it: Option<&Presentation>| it.map(|it| (it.file.id.clone(), it.since));
        let same = of(self.now()) == of(new.presentation.as_ref());
        if let (true, Some(old), Some(now)) = (same, self.view(), &mut new.presentation) {
            // An answer to what the person did can overtake one that was asked for before it.
            let revision = now.view.as_ref().map_or(0, |view| view.revision);
            if revision < old.revision {
                now.view = Some(old.clone());
            }
        }
        self.known = new;
        if !same {
            (self.follows, self.turned) = (true, None);
            (self.aside, self.console, self.played) = (Aside::Nothing, false, None);
            self.deck.clear();
            self.read_deck(cx);
        }
        self.time_show(cx);
        if self.has_speaker(cx) && self.narrates.is_none() {
            self.narrates = Some(true);
            cx.usable(PresentNarrate::ID, |this, can, _| this.narrates = Some(can));
        }
    }

    /// The slides of a deck, for whoever leads through them or wants to know which one the presenter is at.
    fn read_deck(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.now().map(|it| it.file.clone()) else {
            return;
        };
        if file.kind != "slide" || !self.may_open(cx) {
            return;
        }
        let input = SlideReadInput {
            id: file.id.clone(),
            ..Default::default()
        };
        cx.call::<SlideRead>(input, move |this, answer, cx| {
            let deck = answer.ok().and_then(|deck| serde_json::to_value(deck).ok());
            let deck = deck.and_then(|deck| serde_json::from_value::<Deck>(deck).ok());
            let still = this.now().is_some_and(|it| it.file.id == file.id);
            let (true, Some(deck)) = (still, deck) else {
                return;
            };
            this.deck = deck.slides;
            // Everyone begins at the first slide, unless a lecture is further on already.
            if this.is_mine(cx)
                && place::slide(this.view()).is_none()
                && let Some(first) = this.deck.first().map(|slide| slide.id.clone())
            {
                this.turn(first, false, true, cx);
            }
        });
    }

    /// Whether a slideshow runs, which has the stage for itself.
    pub fn plays(&self) -> bool {
        place::plays(self.view())
    }
    fn time_show(&mut self, cx: &mut Context<Self>) {
        let shows = self.plays() && self.is_mine(cx);
        if shows != self.played.is_some() {
            self.played = shows.then(Instant::now);
            self.console = shows;
        }
    }

    // The page's stage.

    fn is_dark(&self, cx: &gpui::App) -> bool {
        self.dark.unwrap_or(cx.global::<Look>().dark)
    }

    /// Has the page show what the person is to see now.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.whole.is_some() && !self.plays() {
            self.fill(false, window, cx);
        }
        let Some(now) = self.now() else {
            self.page = None;
            return;
        };
        let call = self.call(cx);
        let to = place::stage(
            &call,
            now,
            &place::Led {
                presents: self.is_mine(cx),
                follows: self.follows,
                dark: self.is_dark(cx),
                turned: self.turned.as_ref(),
            },
        );
        if let Some((page, _)) = &self.page {
            return page.clone().update(cx, |page, cx| page.go(to, window, cx));
        }
        let place = format!("meet/present/{call}");
        let page = cx.new(|cx| WebPage::within(&[&place], to, Part::default(), window, cx));
        cx.observe(&page, |_, _, cx| cx.notify()).detach();
        let heard = cx.subscribe(&page, |this, _, happened: &Happened, cx| {
            // Whoever goes elsewhere in the file follows no longer, and the page says so.
            if let Happened::Moved(to) = happened
                && this.follows != place::follows(to)
            {
                this.follows = !this.follows;
                cx.notify();
            }
        });
        self.page = Some((page, heard));
        cx.notify();
    }

    /// Whether the slideshow has the whole screen now. The person can leave it by the system's own ways too.
    pub fn is_whole(&self, window: &Window) -> bool {
        self.whole.is_some() && window.is_fullscreen()
    }
    /// Gives the slideshow the whole screen, or takes it back.
    pub fn fill(&mut self, whole: bool, window: &mut Window, cx: &mut Context<Self>) {
        let had = self.whole.take().unwrap_or_default();
        let full = window.is_fullscreen();
        if whole {
            self.whole = Some(full);
        }
        if whole && !full || !whole && full && !had {
            window.toggle_fullscreen();
        }
        cx.notify();
    }

    // What the person does.

    fn ask<C: Capability>(
        &mut self,
        input: C::Input,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, C::Output, &mut Context<Self>) + 'static,
    ) {
        self.busy = true;
        cx.call::<C>(input, |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => then(this, answer, cx),
                Err(error) => {
                    let problem = cx.problem(&error);
                    this.room.update(cx, |room, cx| room.say(problem, cx));
                }
            }
            this.read(cx);
        });
        cx.notify();
    }

    fn call(&self, cx: &gpui::App) -> String {
        self.room.read(cx).id().unwrap_or_default().to_owned()
    }

    /// Takes everyone who follows to a slide.
    fn turn(&mut self, slide: String, plays: bool, first: bool, cx: &mut Context<Self>) {
        let Some(file) = self.now().map(|it| it.file.id.clone()) else {
            return;
        };
        let operation = place::turn(&file, &slide, plays);
        // The page goes there at once, and the workspace tells the others.
        self.turned = Some(place::Turned {
            count: self.turned.take().map_or(1, |last| last.count + 1),
            slide,
            plays,
        });
        let input = PresentViewInput {
            call: self.call(cx),
            file,
            operation: ows_api::meet::present_view::Operation {
                id: operation.id,
                params: operation.params,
            },
            initial: first.then_some(true),
            ..Default::default()
        };
        self.ask::<PresentView>(input, cx, |this, answer, cx| {
            if let Some(now) = &mut this.known.presentation {
                now.view = Some(answer.view);
            }
            this.time_show(cx);
        });
    }

    /// Where in the deck the presenter is, counted from nothing.
    fn at(&self) -> Option<usize> {
        let slide = place::slide(self.view())?;
        self.deck.iter().position(|it| it.id == slide)
    }

    fn step(&mut self, on: bool, cx: &mut Context<Self>) {
        let at = self.at().unwrap_or(0);
        let to = if on { Some(at + 1) } else { at.checked_sub(1) };
        if let Some(slide) = to.and_then(|to| self.deck.get(to)) {
            self.turn(slide.id.clone(), self.played.is_some(), false, cx);
        }
    }

    /// Begins the slideshow at the slide that is shown, or ends it there.
    fn play(&mut self, plays: bool, cx: &mut Context<Self>) {
        if let Some(slide) = self.deck.get(self.at().unwrap_or(0)) {
            self.turn(slide.id.clone(), plays, false, cx);
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        self.follows = true;
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        let input = PresentStopInput {
            call: self.call(cx),
        };
        self.ask::<PresentStop>(input, cx, |_, _, _| {});
    }

    /// Presents the same file in the other's place, from where they were.
    fn take_over(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.now().map(|it| it.file.id.clone()) else {
            return;
        };
        let input = PresentStartInput {
            call: self.call(cx),
            file,
            takeover: Some(true),
            view: place::best(self.view()).map(|at| present_start::View {
                id: at.id.clone(),
                params: at.params.clone(),
            }),
            ..Default::default()
        };
        self.ask::<PresentStart>(input, cx, |_, _, _| {});
    }

    /// Has the agent speak: about this page alone, or on from it in a lecture.
    fn narrate(&mut self, action: Option<&str>, cx: &mut Context<Self>) {
        let input = PresentNarrateInput {
            call: self.call(cx),
            action: action.map(str::to_owned),
            // A question somebody asks is answered in between: nobody has to start the lecture again after it.
            resume_after_questions: (action == Some("lecture")).then_some(true),
            ..Default::default()
        };
        self.ask::<PresentNarrate>(input, cx, |_, _, _| {});
    }
}
