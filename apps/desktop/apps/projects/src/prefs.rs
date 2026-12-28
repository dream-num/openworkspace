//! What a person keeps of a project, or of all projects, for themselves: the tabs that stay, views, and what they
//! follow. All of it is one record with a version, which every part of the project changes. The page's side is
//! `use-project-preferences.ts`.

use gpui::{Context, SharedString, Subscription, Window};
use ows_api::{
    Capability, Value,
    projects::{self as api, preferences_get},
};
use ows_ui::{Calls, Words};
use serde_json::json;

pub use preferences_get::Value2 as Own;

/// Where what belongs to no single project is kept.
pub const HOME: &str = "home";

pub struct Save;
impl Capability for Save {
    const ID: &'static str = <api::PreferencesSave as Capability>::ID;
    type Input = Value;
    type Output = api::PreferencesGetOutput;
}

pub struct Prefs {
    scope: String,
    own: Option<(i64, Own)>,
    pub busy: bool,
    pub error: Option<SharedString>,
    _heard: Subscription,
}
impl Prefs {
    pub fn new(scope: &str, cx: &mut Context<Self>) -> Self {
        let mut prefs = Self {
            scope: scope.into(),
            own: None,
            busy: false,
            error: None,
            _heard: cx.follow(&["projects.preferences."], Self::read),
        };
        prefs.read(cx);
        prefs
    }
    pub fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::PreferencesGetInput {
            scope: self.scope.clone(),
        };
        let name = self.scope.clone();
        cx.read::<api::PreferencesGet>(&name, input, |this, answer, cx| {
            match answer {
                Ok(answer) => {
                    this.error = None;
                    this.take(answer);
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            cx.notify();
        });
    }
    fn take(&mut self, answer: api::PreferencesGetOutput) {
        let known = self.own.as_ref().map_or(-1, |(version, _)| *version);
        if answer.version > known {
            self.own = Some((answer.version, answer.value));
        }
    }
    /// Nothing until the workspace has answered once.
    pub fn value(&self) -> Option<&Own> {
        self.own.as_ref().map(|(_, value)| value)
    }
    /// Changes the record as it is now. `then` hears whether it was saved.
    pub fn change(
        &mut self,
        change: impl FnOnce(&mut Own),
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(bool, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        let Some((version, value)) = &self.own else {
            self.error = Some(cx.text("projects.loading"));
            return cx.notify();
        };
        let mut next = value.clone();
        change(&mut next);
        let input = json!({ "scope": self.scope, "version": version, "value": next });
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.call_in::<Save>(window, input, |this, answer, window, cx| {
            this.busy = false;
            let is_saved = answer.is_ok();
            match answer {
                Ok(answer) => this.take(answer),
                Err(error) => {
                    this.read(cx);
                    this.error = Some(cx.problem(&error));
                }
            }
            cx.notify();
            then(is_saved, window, cx);
        });
    }
}
