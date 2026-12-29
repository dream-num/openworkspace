//! The workbench, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-workbench --test tour --
//! --ignored`.

use ows_client::Api;
use ows_shell::testing::tour;
use ows_ui::{Language, Route, Workspace, tour::Tour};
use std::{
    cell::RefCell,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

#[path = "tour/desk.rs"]
mod desk;
#[path = "tour/duties.rs"]
mod duties;

const LIGHT: (&str, Language) = ("clear:light", Language::Chinese);
const DARK: (&str, Language) = ("slack.emerald:dark", Language::English);

/// One walk at a time: they look at the desk of one person, and what one changes would be what another sees.
static ONE: Mutex<()> = Mutex::new(());
thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

fn open(name: &str, (look, language): (&str, Language)) -> Option<Tour> {
    let mine = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.with_borrow_mut(|held| *held = Some(mine));
    let mut tour = tour(
        name,
        look,
        language,
        (1280., 860.),
        vec![ows_workbench::entry()],
    )?;
    tour.wait("board");
    Some(tour)
}

fn api(tour: &mut Tour) -> Api {
    tour.update(|_, cx| Workspace::of(cx).api.clone())
}
/// Asks the workspace itself, as the person whose client it is.
fn ask<C: ows_api::Capability>(tour: &mut Tour, input: &C::Input) -> C::Output {
    api(tour).call::<C>(input).expect(C::ID)
}
/// Follows a link, as a message or another app holds it.
fn go(tour: &mut Tour, link: &str) {
    let route = Route::parse(link, "").expect("a place of the workspace");
    tour.update(|window, cx| ows_ui::open(route, window, cx));
}
/// Waits for something that leads out of the workbench, and answers where it led.
fn led(tour: &mut Tour) -> String {
    for _ in 0..80 {
        if let Some(address) = tour.opened().pop() {
            return address;
        }
        tour.pass(Duration::from_millis(100));
    }
    panic!("nothing was opened");
}
