//! Keeps the meetings that are mirrored from Google as new as somebody who looks at them expects. The server asks
//! Google every five minutes; with the calendar in front of a person it is asked at once and every half minute, as
//! the page does.

use crate::Calendar;
use gpui::{Context, Task, Window};
use ows_api::calendar::{
    ExternalAccountList, ExternalAccountListInput, GoogleSync, GoogleSyncInput,
    calendar_list::Calendar as Shared, external_account_list::Account,
};
use ows_client::CallError;
use ows_ui::{Calls, Words, Workspace};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30);

pub(crate) struct Mirror {
    /// The person has the calendar in front of them.
    shown: bool,
    active: bool,
    running: bool,
    /// The calendar says that Google could not be asked, until it can be again.
    failed: bool,
    /// The calendars that were there when Google was last asked for them.
    known: Vec<String>,
    _every: Task<()>,
}

/// The person's own calendars that are mirrored from Google.
fn mirrored(calendars: &[Shared], me: &str) -> Vec<String> {
    let own = |one: &&Shared| one.id.starts_with("google-") && one.owner.id == me;
    calendars
        .iter()
        .filter(own)
        .map(|one| one.id.clone())
        .collect()
}
/// Whether an account's meetings can be asked for.
fn is_mirrored(account: &Account) -> bool {
    account.meeting_sync_enabled == Some(true) && account.can_write
}

impl Mirror {
    pub(crate) fn new(window: &Window, cx: &mut Context<Calendar>) -> Self {
        Self {
            shown: true,
            active: window.is_window_active(),
            running: false,
            failed: false,
            known: vec![],
            _every: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(EVERY).await;
                    if this.update(cx, |this, cx| this.ask_google(cx)).is_err() {
                        break;
                    }
                }
            }),
        }
    }
}

impl Calendar {
    /// The person came to the calendar or its window, or went elsewhere.
    pub(crate) fn look(&mut self, shown: Option<bool>, window: &Window, cx: &mut Context<Self>) {
        self.mirror.shown = shown.unwrap_or(self.mirror.shown);
        self.mirror.active = window.is_window_active();
        self.ask_google(cx);
    }
    /// The calendars were read: one that is new among the mirrored is asked for at once.
    pub(crate) fn follow_google(&mut self, cx: &mut Context<Self>) {
        let me = &Workspace::of(cx).me.user.id;
        let known = mirrored(self.calendars.ready().map_or(&[], Vec::as_slice), me);
        if self.mirror.known != known {
            self.mirror.known = known;
            self.ask_google(cx);
        }
    }

    fn ask_google(&mut self, cx: &mut Context<Self>) {
        let mirror = &mut self.mirror;
        if mirror.running || !mirror.shown || !mirror.active || mirror.known.is_empty() {
            return;
        }
        mirror.running = true;
        cx.work(
            |api| -> Result<bool, CallError> {
                let all = api.call::<ExternalAccountList>(&ExternalAccountListInput {})?;
                let mut changed = false;
                for account in all.accounts.into_iter().filter(is_mirrored) {
                    let answer = api.call::<GoogleSync>(&GoogleSyncInput {
                        account_id: account.id,
                        ..Default::default()
                    })?;
                    changed |= answer.changed > 0;
                }
                Ok(changed)
            },
            |this, answer, cx| {
                this.mirror.running = false;
                match answer {
                    Ok(changed) => {
                        if std::mem::take(&mut this.mirror.failed) {
                            this.trouble = None;
                            cx.notify();
                        }
                        if changed {
                            this.read_days(cx);
                        }
                    }
                    // Without a connection the client says so itself.
                    Err(CallError::Offline) => {}
                    Err(error) => {
                        this.mirror.failed = true;
                        this.trouble = Some(cx.problem(&error));
                        cx.notify();
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn google_is_asked_for_what_the_person_mirrors() {
        let calendar = |id: &str, owner: &str| -> Shared {
            serde_json::from_value(json!({"id": id, "owner": {"id": owner, "name": owner}}))
                .unwrap()
        };
        let all = [
            calendar("primary:ada", "ada"),
            calendar("google-1", "ada"),
            calendar("google-2", "grace"),
        ];
        assert_eq!(mirrored(&all, "ada"), ["google-1"]);
        assert!(mirrored(&all, "alan").is_empty());

        let account = |enabled: bool, writes: bool| -> Account {
            let one = json!({"id": "a", "meetingSyncEnabled": enabled, "canWrite": writes});
            serde_json::from_value(one).unwrap()
        };
        assert!(is_mirrored(&account(true, true)));
        assert!(!is_mirrored(&account(true, false)));
        assert!(!is_mirrored(&account(false, true)));
        assert!(!is_mirrored(&Account::default()));
    }
}
