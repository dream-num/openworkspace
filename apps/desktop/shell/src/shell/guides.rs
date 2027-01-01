//! The places of the shell that are no app: the help centre, and what a person is asked once in an organization.

use super::{At, Shell};
use crate::{
    first::{First, Left},
    help::Help,
};
use gpui::{AnyView, AppContext, Context, Entity, Subscription, Window};
use ows_ui::Route;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Guide {
    Help,
    First,
}
impl Guide {
    pub(super) fn of(route: &Route) -> Option<Self> {
        match route.part(0)? {
            "help" => Some(Self::Help),
            "onboarding" => Some(Self::First),
            _ => None,
        }
    }
    pub(super) fn place(self) -> Route {
        match self {
            Self::Help => Route::of(["help"]),
            Self::First => Route::of(["onboarding"]),
        }
    }
}

/// Their pages, each made when it is first opened.
#[derive(Default)]
pub(super) struct Guides {
    pub(super) help: Option<Entity<Help>>,
    first: Option<(Entity<First>, Subscription)>,
}
impl Guides {
    pub(super) fn view(&self, guide: Guide) -> Option<AnyView> {
        match guide {
            Guide::Help => self.help.clone().map(Into::into),
            Guide::First => self.first.as_ref().map(|(first, _)| first.clone().into()),
        }
    }
}

impl Shell {
    pub(super) fn show_guide(
        &mut self,
        guide: Guide,
        route: Option<&Route>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let models = self.models;
        match guide {
            Guide::Help => {
                let entries = self.entries.clone();
                let help = self.guides.help.get_or_insert_with(|| {
                    cx.new(|cx| Help::new(entries, models.there, window, cx))
                });
                help.update(cx, |help, cx| help.go(route, cx));
            }
            Guide::First => {
                let (first, _) = self.guides.first.get_or_insert_with(|| {
                    let first = cx.new(|cx| First::new(models.there, window, cx));
                    let left = cx.subscribe_in(&first, window, Self::leave_first);
                    (first, left)
                });
                first.update(cx, |first, cx| first.go(route, cx));
            }
        }
    }

    /// Whoever is done with it goes back to where they came from, or else to their first app.
    fn leave_first(
        &mut self,
        _: &Entity<First>,
        _: &Left,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The person may have left it for another place meanwhile.
        if self.at != At::Guide(Guide::First) {
            return;
        }
        if !self.back_past(|at| matches!(at, At::Guide(_)), window, cx) {
            let first = self.entries.iter().position(|entry| entry.pinned);
            self.open(first.map_or(At::All, At::App), None, window, cx);
        }
    }
}
