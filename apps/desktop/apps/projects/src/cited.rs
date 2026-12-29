//! A policy that an answer or an old link names. The policies have no place of their own in Projects any more: one that
//! was locked in a file leads to the file, and one that has only its text shows it. The page's side is `SourceLink` in
//! `Projects.tsx`.

use gpui::{Context, SharedString, Window, div, prelude::*, px};
use gpui_component::{WindowExt, scroll::ScrollableElement};
use ows_api::projects::{PolicyGet, PolicyGetInput, policy_get::Policy};
use ows_client::{Api, api::CallError};
use ows_ui::{
    Calls, Named, Route, Sides, When, Words, open,
    parts::{column, framed},
};
use serde_json::Value;

use crate::Projects;

/// Where a link led that was followed once. The shell leaves out of the person's steps a page that leads on while it is
/// told its address, so the link is told a second time as soon as it is known where it goes.
pub struct Led {
    link: Route,
    to: Route,
}

/// What a link comes to.
enum Cited {
    /// The organization has no policies here, so the projects stay.
    Nothing,
    To(Route),
    Text(Box<Policy>),
}

/// The shared drives, where an organization's documents are now.
fn drives() -> Route {
    Route::of(["shared-drives"])
}

fn read(api: &Api, id: Option<&str>) -> Result<Cited, CallError> {
    let session = api.get::<Value>("/workspace-api/session")?;
    let suites = session["enabledSuites"].as_array().into_iter().flatten();
    if !suites.into_iter().any(|suite| suite == "policies") {
        return Ok(Cited::Nothing);
    }
    let Some(id) = id else {
        return Ok(Cited::To(drives()));
    };
    let policy = api.call::<PolicyGet>(&PolicyGetInput {
        policy_id: id.to_owned(),
    })?;
    Ok(match policy.drive_file_id.as_deref() {
        Some(file) if !file.is_empty() => Cited::To(Route::of(["file", file])),
        _ => Cited::Text(Box::new(policy)),
    })
}

impl Projects {
    /// Leads on to what a link names.
    pub fn cite(&mut self, link: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(led) = self.led.take()
            && led.link == *link
        {
            return open(led.to, window, cx);
        }
        let id = link.get("policy").map(str::to_owned);
        let link = link.clone();
        self.citing = Some(link.clone());
        cx.work_in(
            window,
            move |api| read(&api, id.as_deref()),
            move |this: &mut Self, found, window, cx| {
                // Who went elsewhere meanwhile is not taken away from there.
                if this.citing.take_if(|at| *at == link).is_none() {
                    return;
                }
                match found {
                    Ok(Cited::Nothing) => {}
                    Ok(Cited::Text(policy)) => this.show_policy(&policy, link, window, cx),
                    Ok(Cited::To(to)) => this.lead(link, to, window, cx),
                    // Whoever may not see it, or no longer finds it, looks where the documents are.
                    Err(_) => this.lead(link, drives(), window, cx),
                }
            },
        );
    }
    fn lead(&mut self, link: Route, to: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.led = Some(Led {
            link: link.clone(),
            to,
        });
        open(link, window, cx);
    }
    /// The text of a policy that no file has. Closing it leads to the documents, as on the page.
    fn show_policy(
        &mut self,
        policy: &Policy,
        link: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let version = cx.text_with(
            "projects.policies.versionBadge",
            &[("version", policy.version_number.into())],
        );
        let from = policy.effective_from.as_deref().and_then(|from| {
            let date = from.get(..10)?.parse().ok()?;
            let date = cx.clock().dated(date);
            Some(cx.text_with(
                "projects.policies.effectiveFromLabel",
                &[("date", date.into())],
            ))
        });
        let facts: Vec<String> = [Some(version), from]
            .into_iter()
            .flatten()
            .map(|words| words.to_string())
            .collect();
        let facts = SharedString::from(facts.join(" · "));
        let summary = SharedString::from(&policy.summary);
        let rules = SharedString::from(&policy.rules_text);
        let (title, shown) = (policy.title.clone(), cx.entity().downgrade());
        window.open_dialog(cx, move |dialog, window, _| {
            let (link, shown) = (link.clone(), shown.clone());
            // Longer rules scroll under their title.
            let most = ows_ui::frame::inner(window).size.height - px(200.);
            let body = column()
                .max_h(most)
                .overflow_y_scrollbar()
                .gap(px(14.))
                .child(facts.clone())
                .child(div().says(summary.clone()))
                .child(div().child(rules.clone()))
                .named("policy-text");
            framed(dialog, title.clone(), 480.)
                .child(body)
                .on_close(move |_, window, cx| {
                    let link = link.clone();
                    let _ = shown.update(cx, |this, cx| this.lead(link, drives(), window, cx));
                })
        });
    }
}
