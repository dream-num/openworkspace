//! Signing out: the views of a workspace go before it does, and nothing they keep on their way out stays behind.

use gpui::{App, AppContext, Context, Entity, TestAppContext};
use ows_client::{Address, Api, Client, Store};
use ows_ui::{
    Calls, Language, Workspace,
    when::Clock,
    workspace::{Here, Me},
};

/// Keeps what is written in it when it goes, as the composer of a conversation does.
struct Composer;
impl Composer {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.on_release(|_, cx| Workspace::of(cx).keep_own("draft", &"a word"))
            .detach();
        Self
    }
}
struct Shell {
    _composer: Entity<Composer>,
}

fn begin(store: &Store, cx: &mut App) {
    let address = Address::parse("http://127.0.0.1:9").expect("an address");
    let here = Here {
        api: Api::new(&Client::default(), address, None, "en"),
        store: store.clone(),
        me: Me::default(),
        clock: Clock::new(Language::English),
        modules: Default::default(),
        portraits: false,
    };
    Workspace::begin(here, |_, _, _| {}, cx);
}
fn shell(cx: &mut TestAppContext) -> Entity<Shell> {
    cx.update(|cx| {
        let _composer = cx.new(Composer::new);
        cx.new(|_| Shell { _composer })
    })
}

#[gpui::test]
fn a_workspace_ends_after_what_is_shown_of_it(cx: &mut TestAppContext) {
    let store = Store::in_memory();
    cx.update(|cx| begin(&store, cx));
    let shell = shell(cx);
    // The last frame holds it a while longer.
    let frame = shell.clone();
    let account = cx.update(|cx| Workspace::of(cx).account());
    cx.update(|cx| {
        let (store, account) = (store.clone(), account.clone());
        Workspace::end_after(&shell, move || store.sign_out(&account), cx);
        drop(shell);
    });
    assert!(cx.update(|cx| Workspace::try_of(cx).is_some()));
    cx.update(|_| drop(frame));
    assert!(cx.update(|cx| Workspace::try_of(cx).is_none()));
    assert_eq!(store.own::<String>(&account, "draft"), None);
}

#[gpui::test]
fn the_next_workspace_stays(cx: &mut TestAppContext) {
    let store = Store::in_memory();
    cx.update(|cx| begin(&store, cx));
    let shell = shell(cx);
    cx.update(|cx| {
        Workspace::end_after(&shell, || {}, cx);
        begin(&store, cx);
        drop(shell);
    });
    assert!(cx.update(|cx| Workspace::try_of(cx).is_some()));
}

/// The telephone and others like it stay when the workspace is left, and go on looking.
#[gpui::test]
fn what_stays_asks_nothing(cx: &mut TestAppContext) {
    struct Phone {
        answers: usize,
    }
    let looks = |phone: &Entity<Phone>, cx: &mut TestAppContext| {
        phone.update(cx, |_, cx| {
            cx.work(|_| (), |phone: &mut Phone, _, _| phone.answers += 1)
        });
    };
    let phone = cx.new(|_| Phone { answers: 0 });
    let store = Store::in_memory();
    cx.update(|cx| begin(&store, cx));
    looks(&phone, cx);
    cx.update(Workspace::end);
    looks(&phone, cx);
    cx.run_until_parked();
    assert_eq!(phone.read_with(cx, |phone, _| phone.answers), 0);
}
