//! Sends what a person changed without a network in a document that they closed before it could go out. The editor sends
//! it by itself as soon as it has the document open, so the client opens it where nobody sees it, one after the other.

use crate::{Part, WebPage, gate};
use gpui::{App, AppContext, Window};
use ows_ui::{Route, Workspace};
use std::{collections::HashSet, time::Duration};

/// How often it looks whether something waits.
const LOOKS: Duration = Duration::from_secs(5);
/// How long one document has. What is still not sent then is tried again when the workspace was away once more, at the
/// next start, or when the person opens the document.
const PATIENCE: Duration = Duration::from_secs(60);
const ROUND: Duration = Duration::from_millis(500);

/// For as long as the client shows this workspace.
pub(crate) fn begin(window: &mut Window, cx: &mut App) {
    let of = Workspace::hub(cx).downgrade();
    let work = window.spawn(cx, async move |cx| {
        let (mut returns, mut tried) = (0, HashSet::new());
        loop {
            cx.background_executor().timer(LOOKS).await;
            let begun = cx.update(|window, cx| {
                let here = Workspace::try_of(cx)?;
                if of.upgrade()? != Workspace::hub(cx) {
                    return None;
                }
                // Most of the time there is nothing, and the door need not be opened for that.
                if !ows_client::gate::is_waiting(&here.store, &here.account()) {
                    return Some(None);
                }
                let file = |unit: &str| Route::of(["file", unit]);
                let Some(gate) = gate::open(&file(""), &[], cx).filter(|gate| gate.is_there())
                else {
                    return Some(None);
                };
                if std::mem::replace(&mut returns, gate.returns()) != gate.returns() {
                    tried.clear();
                }
                let mut left = gate.left_waiting().into_iter();
                let unit = left.find(|unit| tried.insert(unit.clone()));
                Some(unit.map(|unit| {
                    let page =
                        cx.new(|cx| WebPage::ahead_at(file(&unit), Part::default(), window, cx));
                    (gate, unit, page)
                }))
            });
            // The window or the workspace is gone.
            let Ok(Some(begun)) = begun else { return };
            let Some((gate, unit, _page)) = begun else {
                continue;
            };
            for _ in 0..PATIENCE.as_millis() / ROUND.as_millis() {
                cx.background_executor().timer(ROUND).await;
                if !gate.waits_for(&unit) {
                    break;
                }
            }
        }
    });
    work.detach();
}
