//! Leaving the workspace while something is still under way: a timer that asks again, as the telephone's, or a view that
//! is on its way out. Nobody answers it anymore, and nothing ends with it. No workspace is there, and none is needed.

use gpui::{App, AppContext, Context, IntoElement, Render, Subscription, Task, Window, div};
use ows_api::notifications::{NotificationCount, NotificationCountInput};
use ows_client::{Address, Api, CallError, Client, Store};
use ows_ui::{
    Calls, Language, News, Workspace,
    tour::Tour,
    when::Clock,
    workspace::{Here, Me},
};
use std::time::Duration;

/// It asks as long as the client runs, whoever is signed in.
struct Asks {
    /// Whether an answer is still to come. Windows takes two seconds to say that nobody listens at a port, and what was
    /// asked meanwhile would keep every thread busy for longer than the test waits.
    waits: bool,
    answers: Vec<CallError>,
    /// Whether the workspace was there when it was told that the person leaves.
    told: Option<bool>,
    _asks: Task<()>,
    _news: Subscription,
}
impl Asks {
    fn new(cx: &mut Context<Self>) -> Self {
        let asks = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
                let asked = this.update(cx, |this: &mut Self, cx| {
                    if std::mem::replace(&mut this.waits, true) {
                        return;
                    }
                    cx.call::<NotificationCount>(
                        NotificationCountInput::default(),
                        |this, answer, _| {
                            this.waits = false;
                            this.answers.extend(answer.err());
                        },
                    );
                });
                if asked.is_err() {
                    return;
                }
            }
        });
        let hub = Workspace::hub(cx);
        let news = cx.subscribe(&hub, |this, _, news, cx| {
            if matches!(news, News::Left) {
                this.told = Some(Workspace::try_of(cx).is_some());
                // What is under way gets no answer any more.
                this.waits = false;
            }
        });
        Self {
            waits: false,
            answers: vec![],
            told: None,
            _asks: asks,
            _news: news,
        }
    }
}
impl Render for Asks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn what_is_still_under_way_when_the_person_leaves_gets_no_answers_and_ends_nothing() {
    let folder = std::env::temp_dir().join(format!("ows-leaving-{}", std::process::id()));
    let mut asks = None;
    let language = Language::English;
    let mut tour = Tour::open("leaving", "clear:light", language, (300., 200.), |_, cx| {
        let nobody = Address::parse("127.0.0.1:9").unwrap();
        let here = Here {
            api: Api::new(&Client::default(), nobody, None, language.tag()),
            store: Store::open(&folder).expect("a folder of its own"),
            me: Me::default(),
            clock: Clock::new(language),
            modules: Default::default(),
            portraits: false,
        };
        Workspace::begin(here, |_, _, _| {}, cx);
        let made = cx.new(Asks::new);
        asks = Some(made.clone());
        made
    });
    let _ = std::fs::remove_dir_all(folder);
    let asks = asks.unwrap();
    tour.until("the workspace does not answer", |cx| {
        let answers = &asks.read(cx).answers;
        answers.contains(&CallError::Offline).then_some(())
    });
    tour.update(|_, cx| Workspace::end(cx));
    tour.update(|_, cx| {
        assert!(Workspace::try_of(cx).is_none());
        assert_eq!(asks.read(cx).told, Some(true));
    });
    tour.until("nobody is signed in", |cx| {
        let answers = &asks.read(cx).answers;
        answers.contains(&CallError::SignedOut).then_some(())
    });
}

/// A composer keeps what is written in it when it goes, which is after the person signed out.
#[test]
fn signing_out_leaves_no_draft_behind() {
    struct Composer;
    impl Render for Composer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let language = Language::English;
    let store = Store::in_memory();
    let begin = |cx: &mut App| {
        let nobody = Address::parse("127.0.0.1:9").unwrap();
        let here = Here {
            api: Api::new(&Client::default(), nobody, None, language.tag()),
            store: store.clone(),
            me: Me::default(),
            clock: Clock::new(language),
            modules: Default::default(),
            portraits: false,
        };
        Workspace::begin(here, |_, _, _| {}, cx);
        cx.new(|cx| {
            cx.on_release(|_, cx| Workspace::of(cx).keep_own("draft", &"a word"))
                .detach();
            Composer
        })
    };
    let mut composer = None;
    let mut tour = Tour::open(
        "signing-out",
        "clear:light",
        language,
        (300., 200.),
        |_, cx| {
            composer = Some(begin(cx));
            cx.new(|_| Composer)
        },
    );
    let account = tour.update(|_, cx| Workspace::of(cx).account());
    let kept = || store.own::<String>(&account, "draft");
    // Their session only ended: the draft waits for them.
    tour.update(|_, cx| {
        Workspace::forget(cx);
        Workspace::end(cx);
        composer = None;
    });
    tour.update(|_, _| {});
    assert_eq!(kept().as_deref(), Some("a word"));

    tour.update(|_, cx| {
        composer = Some(begin(cx));
        Workspace::sign_out(cx);
        Workspace::end(cx);
    });
    assert_eq!(kept(), None);
    tour.update(|_, _| composer = None);
    tour.update(|_, _| {});
    assert_eq!(kept(), None);
}
