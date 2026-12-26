//! The places that are no part of an app, such as a file, in the client's window: one at a time, at the right of the app
//! the person came from, whose list leads on to the next one. Each can have a window of its own, by a double click where
//! a click opens it, or from the menu there.

use super::{At, Grip, Shell};
use gpui::{AnyElement, App, Context, Div, Pixels, Stateful, Window, div, prelude::*, px};
use ows_ui::{
    Named, Paints, Route, Words, Workspace,
    apart::{alone_at, module_of, opens},
    edge::{GRIP, Limits, Moved, Side, edge},
    workspace::{Neighbor, Opened},
};
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

/// How many of them keep their page: the one that is seen, and the one before, so that going back is at once. The page
/// of a document is a program of its own with some hundred megabytes.
const AWAKE: usize = 2;
/// After how long out of sight the page goes as well.
const RESTS: Duration = Duration::from_secs(600);
/// The least such a place is read in. Where an app beside it would leave less, it has the whole room.
const LEAST: f32 = 440.;
/// Under which name the client keeps how wide the apps are drawn there.
const KEPT: &str = "besideDocuments";

pub(super) fn kept(cx: &App) -> HashMap<String, f32> {
    Workspace::of(cx).store.choice(KEPT).unwrap_or_default()
}

pub(super) struct Alone {
    place: Route,
    /// Where in it the person was.
    at: Route,
    page: Rc<dyn Opened>,
    left: Instant,
}
impl Alone {
    pub fn page(&self) -> Rc<dyn Opened> {
        self.page.clone()
    }
}

impl Shell {
    pub(super) fn alone_of(&self, place: &Route) -> Option<&Alone> {
        self.alone.iter().find(|one| one.place == *place)
    }

    /// The app that is lit on the rail: the open one, the one beside a place that stands alone, or the one such a place
    /// belongs to.
    pub(super) fn app_of(&self, at: &At) -> Option<usize> {
        match at {
            At::App(app) => Some(*app),
            At::Alone(place) => self.with.or_else(|| self.owner(place)),
            At::All | At::Settings => None,
        }
    }
    /// The app a place that stands alone belongs to.
    fn owner(&self, place: &Route) -> Option<usize> {
        let module = module_of(place)?;
        self.entries.iter().position(|entry| entry.id == module)
    }

    /// Finds the app that stays beside the place that is open now: the one the person came from, or the one the place
    /// belongs to. None where neither has anything to show there.
    pub(super) fn accompany(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut with = None;
        if let At::Alone(place) = self.at.clone() {
            let from = self.trail[..=self.step].iter().rev();
            let from = from.into_iter().find_map(|(at, _)| match at {
                At::App(app) => Some(*app),
                _ => None,
            });
            with = [from, self.owner(&place)]
                .into_iter()
                .flatten()
                .find(|app| {
                    let room = Workspace::now(cx).read(cx).wide.max(px(LEAST));
                    let next = self.next_to(*app, &place, room);
                    let page = self.lead(*app, None, window, cx);
                    page.beside(Some(next), cx).is_some()
                });
        }
        if let Some(app) = std::mem::replace(&mut self.with, with).filter(|app| Some(*app) != with)
        {
            self.pages[&app].beside(None, cx);
        }
    }
    /// Whether the app that stands beside such a place shows an address there, and the place stays open.
    pub(super) fn stays_beside(&self, app: usize, route: &Route, cx: &Context<Self>) -> bool {
        self.with == Some(app) && self.pages[&app].keeps(route, cx)
    }
    pub(super) fn lead_beside(
        &mut self,
        app: usize,
        route: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The way back leads to where the app is now.
        let mut before = self.trail[..=self.step].iter_mut().rev();
        if let Some((_, at)) = before.find(|(at, _)| *at == At::App(app)) {
            *at = Some(route.clone());
        }
        self.lead(app, Some(route), window, cx);
        self.notices_open = false;
        cx.notify();
    }

    /// The place that is open, with the app at its left.
    pub(super) fn draw_alone(
        &self,
        place: &Route,
        room: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view = self.alone_of(place)?.page.view();
        let left = self.with.and_then(|app| {
            let page = self.pages.get(&app)?;
            let next = self.next_to(app, place, room);
            let (width, limits) = page.beside(Some(next), cx)?;
            (room - width >= px(LEAST)).then(|| (app, page.view(), width, limits))
        });
        self.stands
            .set(left.as_ref().map(|(_, _, _, limits)| *limits));
        let wide = room - left.as_ref().map_or(px(0.), |(_, _, width, _)| *width);
        Workspace::now(cx).update(cx, |now, _| now.wide = wide);
        let line = cx.paint().outline_variant;
        // The page of a document takes what the pointer does over it, so that the edge lies on the app's side.
        let edge = left.as_ref().map(|(app, _, width, limits)| {
            self.company_edge(*app, *width, *limits, cx)
                .left(*width - px(GRIP - 2.))
                .named("alone-grip")
        });
        let left = left.map(|(_, app, width, _)| {
            let app = div().w(width).flex_none().h_full().child(app);
            app.border_r_1().border_color(line)
        });
        let place = div().flex_1().min_w_0().h_full().child(view);
        let both = div().relative().flex().size_full();
        let both = both.children(left).child(place).children(edge);
        Some(both.into_any_element())
    }

    /// What an app stands beside, with the width the person drew it to there.
    fn next_to<'a>(&self, app: usize, place: &'a Route, room: Pixels) -> Neighbor<'a> {
        let drawn = self.company.get(self.entries[app].id);
        Neighbor {
            place,
            most: room - px(LEAST),
            room,
            drawn: drawn.map(|wide| px(*wide)),
        }
    }
    fn company_edge(
        &self,
        app: usize,
        width: Pixels,
        limits: Limits,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let shell = cx.entity();
        let moved = move |moved, _: &mut Window, cx: &mut App| {
            shell.update(cx, |this, cx| {
                match moved {
                    Moved::To(wide) => this.draw_company(app, wide, cx),
                    Moved::Back => {
                        this.company.remove(this.entries[app].id);
                        cx.notify();
                    }
                }
                this.keep_company(cx);
            });
        };
        let label = cx.text("shell.alone.width");
        let drawn = (width, limits, Side::Before);
        let ink = cx.paint().primary;
        edge("alone-grip", label, drawn, ink, Grip::App(app), moved, cx)
    }
    /// Draws the app beside a document so wide, as far as its limits let it.
    pub(super) fn draw_company(&mut self, app: usize, wide: Pixels, cx: &mut Context<Self>) {
        let id = self.entries[app].id;
        let wide = self.stands.get().map_or(wide, |limits| limits.hold(wide));
        self.company.insert(id.to_owned(), wide.into());
        cx.notify();
    }
    pub(super) fn keep_company(&self, cx: &App) {
        Workspace::of(cx).store.choose(KEPT, &self.company);
    }

    /// Says goodbye to what is open, before something else is.
    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let left = match self.at.clone() {
            At::App(app) => {
                if let Some(page) = self.pages.get(&app) {
                    page.shown(false, window, cx);
                }
                self.places.get(&app).cloned()
            }
            At::Alone(place) => {
                let one = self.alone.iter_mut().find(|one| one.place == place);
                one.map(|one| {
                    one.left = Instant::now();
                    one.page.shown(false, window, cx);
                    one.at.clone()
                })
                .inspect(|_| Self::rest(place, window, cx))
            }
            At::All | At::Settings => None,
        };
        if let Some(left) = left {
            Workspace::leave(left, cx);
        }
    }

    /// Shows such a place, with the page it has still or a new one. Answers where in it the person is.
    pub(super) fn show_alone(
        &mut self,
        place: Route,
        route: Option<Route>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Route> {
        let known = self.alone.iter().position(|one| one.place == place);
        let mut one = match known {
            Some(known) => self.alone.remove(known),
            None => Alone {
                page: Rc::from((alone_at(&place, cx)?.0.page)(window, cx)),
                at: place.clone(),
                place,
                left: Instant::now(),
            },
        };
        if known.is_none() || route.is_some() {
            one.at = route.unwrap_or_else(|| one.place.clone());
        }
        let (page, at) = (one.page.clone(), one.at.clone());
        self.alone.push(one);
        page.go(&at, window, cx);
        page.shown(true, window, cx);
        while self.alone.len() > AWAKE {
            let longest_ago = self.alone.remove(0);
            Self::put_away(longest_ago, window, cx);
        }
        Some(at)
    }

    /// Closes such a place. The app beside it has the whole room again, and without one the person is back where they
    /// came from.
    pub(super) fn close_alone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(app) = self.with {
            let route = self.places.get(&app).cloned();
            return self.open(At::App(app), route, window, cx);
        }
        let app = self.app_of(&self.at);
        if !self.back_past(|at| matches!(at, At::Alone(_)), window, cx) {
            self.open(app.map_or(At::All, At::App), None, window, cx);
        }
    }

    /// Opens the place that is seen in a window of its own, once it has saved, and goes back to where the person was.
    pub(super) fn take_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let At::Alone(place) = &self.at else { return };
        let Some(one) = self.alone_of(place) else {
            return;
        };
        let (page, at) = (one.page.clone(), one.at.clone());
        let Some(leaves) = page.leave(window, cx) else {
            // It opens there from inside of this window's update.
            return window.defer(cx, move |window, cx| {
                opens(&at, window, cx);
            });
        };
        cx.spawn_in(window, async move |_, cx| {
            if leaves.await {
                let _ = cx.update(|window, cx| opens(&at, window, cx));
            }
        })
        .detach();
    }
    /// A place has a window of its own now: nothing here leads to it any more.
    pub(super) fn is_out(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, place)) = alone_at(route, cx) else {
            return;
        };
        let gone = At::Alone(place.clone());
        if self.at == gone && !self.back_past(|at| *at == gone, window, cx) {
            let app = self.app_of(&gone);
            self.open(app.map_or(At::All, At::App), None, window, cx);
        }
        if let Some(at) = self.alone.iter().position(|one| one.place == place) {
            let one = self.alone.remove(at);
            Self::put_away(one, window, cx);
        }
        (self.trail, self.step) = without(std::mem::take(&mut self.trail), self.step, &gone);
        cx.notify();
    }

    /// Lets a page go that is out of sight, once it has saved. Where the person keeps what cannot be saved, they see it
    /// again.
    fn put_away(one: Alone, window: &mut Window, cx: &mut Context<Self>) {
        let Some(leaves) = one.page.leave(window, cx) else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            if leaves.await {
                return;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                let (place, at) = (one.place.clone(), one.at.clone());
                this.alone.retain(|other| other.place != place);
                this.alone.push(one);
                this.open(At::Alone(place), Some(at), window, cx);
            });
        })
        .detach();
    }
    /// Lets it go after a while in which nobody came back.
    fn rest(place: Route, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(RESTS).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let seen = this.at == At::Alone(place.clone());
                let rested = |one: &Alone| one.place == place && one.left.elapsed() >= RESTS;
                let one = this.alone.iter().position(rested).filter(|_| !seen);
                if let Some(one) = one.map(|one| this.alone.remove(one)) {
                    Self::put_away(one, window, cx);
                }
            });
        })
        .detach();
    }
}

/// The places the person was at but for this one, and which of them they are at. What was before and after it may be the
/// same place, and is one then.
fn without(
    trail: Vec<(At, Option<Route>)>,
    step: usize,
    gone: &At,
) -> (Vec<(At, Option<Route>)>, usize) {
    let (mut left, mut now) = (vec![], 0);
    for (at, one) in trail.into_iter().enumerate() {
        if one.0 != *gone && left.last() != Some(&one) {
            left.push(one);
        }
        if at == step {
            now = left.len().saturating_sub(1);
        }
    }
    (left, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_with_a_window_is_on_no_way_back() {
        let drive = || (At::App(0), Some(Route::of(["drive"])));
        let chat = || (At::App(1), None);
        let file = At::Alone(Route::of(["file", "a"]));
        let opened = || (file.clone(), Some(Route::of(["file", "a"])));
        let trail = vec![chat(), drive(), opened(), drive(), chat()];
        assert_eq!(
            without(trail.clone(), 3, &file),
            (vec![chat(), drive(), chat()], 1)
        );
        assert_eq!(
            without(trail.clone(), 4, &file),
            (vec![chat(), drive(), chat()], 2)
        );
        assert_eq!(without(trail, 1, &file), (vec![chat(), drive(), chat()], 1));
    }
}
