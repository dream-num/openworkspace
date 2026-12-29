//! A video that plays where it stands in a message. It is fetched when somebody wants to see it, into a file that goes
//! away with it. What cannot be played here is opened as any other file.

use gpui::{
    AnyElement, App, AppContext, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Task, Window, div, px, relative,
};
use ows_client::transfer;
use ows_ui::{
    Paints, Sides, Workspace,
    capture::{Scrap, film::Player},
    parts::{large, row},
    work,
};
use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

/// What is larger is not fetched whole only to look into it.
const MOST: i64 = 512 * 1024 * 1024;
const TURN: Duration = Duration::from_millis(150);

#[derive(Default)]
enum Step {
    #[default]
    Waiting,
    /// It arrives. How far it is, of 1000.
    Coming(Arc<AtomicU32>),
    Here(Entity<Player>),
}
#[derive(Default)]
pub struct Shown {
    step: Step,
    work: Option<Task<()>>,
    failed: Option<Subscription>,
}

/// Opens the file as any other.
pub type Otherwise = Rc<dyn Fn(&mut Window, &mut App)>;

/// What stands for this film for as long as its message is on the screen.
pub fn of(id: &str, window: &mut Window, cx: &mut App) -> Entity<Shown> {
    let key = SharedString::from(format!("film of {id}"));
    window.use_keyed_state(key, cx, |_, _| Shown::default())
}

impl Shown {
    /// The film itself, once it is here.
    pub fn player(&self) -> Option<AnyElement> {
        match &self.step {
            Step::Here(player) => Some(player.clone().into_any_element()),
            _ => None,
        }
    }
    /// Drawn over the first picture while the film arrives, in place of the sign that it plays.
    pub fn progress(&self, cx: &App) -> Option<AnyElement> {
        let Step::Coming(far) = &self.step else {
            return None;
        };
        let (paint, share) = (cx.paint(), far.load(Relaxed) as f32 / 1000.);
        let sign = row()
            .size(px(56.))
            .justify_center()
            .rounded_full()
            .bg(paint.primary)
            .text_color(paint.on_primary)
            .child(large("progress_activity").size(px(24.)));
        let bar = div()
            .absolute()
            .at_start()
            .at_end()
            .bottom_0()
            .h(px(3.))
            .child(div().h_full().w(relative(share)).bg(paint.primary));
        let both = div()
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center();
        Some(both.child(sign).child(bar).into_any_element())
    }
}

/// Fetches the film and plays it.
pub fn play(
    shown: &Entity<Shown>,
    id: &str,
    size: Option<i64>,
    otherwise: Otherwise,
    window: &mut Window,
    cx: &mut App,
) {
    if !matches!(shown.read(cx).step, Step::Waiting) {
        return;
    }
    let here = ows_ui::capture::capture(cx).is_some();
    let scrap = Scrap::new("mp4").ok();
    let scrap = scrap.filter(|_| here && size.is_none_or(|size| size <= MOST));
    let Some(scrap) = scrap.map(Arc::new) else {
        return otherwise(window, cx);
    };
    let far = Arc::<AtomicU32>::default();
    let (api, route) = (Workspace::of(cx).api.clone(), transfer::content_of(id));
    let (to, told) = (scrap.clone(), far.clone());
    let job = work::apart(move || {
        transfer::download(&api, &route, to.path(), |done, all| {
            let share = done * 1000 / all.unwrap_or(done).max(1);
            told.store(share as u32, Relaxed);
            // Nobody waits for it any more.
            Arc::strong_count(&told) > 1
        })
    });
    let this = shown.downgrade();
    let work = window.spawn(cx, async move |cx| {
        let came = job.await;
        let _ = cx.update(|window, cx| {
            if !matches!(came, Ok(Ok(true))) {
                let _ = this.update(cx, |this, _| this.step = Step::Waiting);
                return otherwise(window, cx);
            }
            let path = scrap.path().to_owned();
            let player = cx.new(|cx| Player::new(path, Some(scrap), true, cx));
            let told = this.clone();
            // What the system cannot read is opened where it can be read.
            let failed = window.observe(&player, cx, move |player, window, cx| {
                if player.read(cx).trouble().is_some() {
                    let _ = told.update(cx, |this, cx| {
                        this.step = Step::Waiting;
                        cx.notify();
                    });
                    otherwise(window, cx);
                }
            });
            let _ = this.update(cx, |this, cx| {
                this.step = Step::Here(player);
                this.failed = Some(failed);
                cx.notify();
            });
        });
    });
    shown.update(cx, |shown, cx| {
        shown.step = Step::Coming(far);
        shown.work = Some(work);
        cx.notify();
        // How far it is changes on another thread.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TURN).await;
                let goes = this.update(cx, |this, cx| {
                    cx.notify();
                    matches!(this.step, Step::Coming(_))
                });
                if !matches!(goes, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    });
}
