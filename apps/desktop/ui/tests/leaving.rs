//! Leaving the workspace while something is still under way: a timer that asks again, as the telephone's, or a view that
//! is on its way out. Nobody answers it anymore, and nothing ends with it. No workspace is there, and none is needed.

use gpui::{AppContext, Context, IntoElement, Render, Subscription, Task, Window, div};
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
                let asked = this.update(cx, |_: &mut Self, cx| {
                    cx.call::<NotificationCount>(
                        NotificationCountInput::default(),
                        |this, answer, _| this.answers.extend(answer.err()),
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
            }
        });
        Self {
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
