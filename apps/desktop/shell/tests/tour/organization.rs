//! What an organization adds to the shell and what it asks of a person: the stop of its agents, its look and its links,
//! its own words, the help centre and the first steps. The workspace is made to say it for this walk alone.

use super::plain;
use gpui::{ParentElement, Styled, px};
use gpui_component::WindowExt;
use ows_client::Store;
use ows_shell::{
    Setup,
    testing::{Says, tour_again},
};
use ows_ui::{
    Language, News, Route, Words, Workspace,
    capture::Picture,
    open,
    setup::{Place, SetupPart, Stands},
    tour::Tour,
};
use serde_json::{Value, json};

const STOP: &str = "/workspace-api/emergency-stop";

const MARK: &str = "/workspace-api/brand/images/mark.png";

/// A sail on the organization's color.
fn mark() -> Vec<u8> {
    const SIDE: u32 = 96;
    let point = |at: u32| {
        let (x, y) = (at % SIDE, at / SIDE);
        let sail = (20..76).contains(&y) && x > 24 && x < 24 + (y - 16);
        // Blue comes first.
        if sail { [255; 4] } else { [12, 65, 194, 255] }
    };
    let points: Vec<_> = (0..SIDE * SIDE).flat_map(point).collect();
    Picture::new(SIDE, SIDE, points).png().expect("a file")
}

/// An organization with a name, a color and links of its own.
fn brand() -> Value {
    let ramp = [
        ("50", "#fff7ed"),
        ("100", "#ffedd5"),
        ("200", "#fed7aa"),
        ("300", "#fdba74"),
        ("400", "#fb923c"),
        ("500", "#ea6a0c"),
        ("600", "#c2410c"),
        ("700", "#9a3412"),
        ("800", "#7c2d12"),
        ("900", "#5f2410"),
    ];
    let ramp = ramp.map(|(step, hex)| (step.to_owned(), Value::from(hex)));
    let ramp = serde_json::Map::from_iter(ramp);
    json!({
        "name": "Northwind Trading", "productName": "Northwind", "logo": null,
        "mark": { "url": MARK, "type": "image/png" },
        "sharedLogo": { "url": MARK, "type": "image/png" },
        "color": "#c2410c", "ramp": ramp, "font": "default", "shape": "default", "sound": "crystal",
        "navigation": [
            { "label": "Travel policy", "href": "https://example.com/travel" },
            { "label": "Help for new colleagues", "href": "#/help?tab=guides" },
        ],
    })
}

/// The organization calls two things by its own words.
fn words(says: &Says, language: Language) {
    let tag = language.tag();
    let revision = format!("pack:{tag}:7:walk");
    let mut seen = says.ask("localization.preferences.get");
    seen["context"]["catalogRevision"] = revision.clone().into();
    seen["context"]["uiLocale"] = tag.into();
    says.answer("localization.preferences.get", seen);
    let help = match language {
        Language::Chinese => "帮助中心",
        _ => "Help Centre",
    };
    let entries = json!({
        "workspace.help.title": { "source": "Help Centre", "text": format!("{help} (Northwind)") },
    });
    says.answer(
        "localization.catalog.texts",
        json!({ "locale": tag, "version": 7, "entries": entries }),
    );
}

fn walk(look: &str, language: Language) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let says = Says::to(&address, &cookie);
    says.answer("admin.brand.get", brand());
    says.shows(MARK, mark());
    says.answer(
        "identity.onboarding.get",
        json!({ "status": "in_progress", "completedSteps": ["agent"], "remainingSteps": ["profile", "skills"] }),
    );
    words(&says, language);
    let kept = (says.address.as_str(), cookie.as_str(), Store::in_memory());
    let entries = vec![plain()];
    let mut tour = tour_again(kept, "organization", look, language, (1280., 820.), entries);
    tour.wait("app plain");

    // The agents are stopped while the client is open, and go on again.
    assert!(!tour.sees("stopped"));
    says.say(
        STOP,
        Some(
            json!({ "active": true, "reason": "A model answered with another customer's prices.",
            "activatedAt": 1_798_400_000_000_i64, "activatedByName": "Ada" }),
        ),
    );
    let again = |tour: &mut Tour| {
        tour.update(|_, cx| Workspace::hub(cx).update(cx, |_, cx| cx.emit(News::Reread)));
    };
    again(&mut tour);
    let strip = tour.wait("stopped");
    tour.wait("stopped-manage");
    assert!(strip.bottom() <= tour.wait("app plain").top());
    tour.shot("stopped");
    says.say(STOP, Some(json!({ "active": false })));
    again(&mut tour);
    tour.wait_gone("stopped");

    // The organization's links stand with the apps: one of them opens here, the other in the browser.
    tour.click("app all");
    tour.wait("link Travel policy");
    tour.shot("links");
    tour.click("link Travel policy");
    let gone = tour.opened();
    assert_eq!(gone, ["https://example.com/travel"]);
    tour.click("link Help for new colleagues");
    // It begins at the guides, not at its top.
    tour.wait("help-open flows");
    tour.pass(std::time::Duration::from_millis(600));
    tour.shot("help-guides");
    tour.click("help-tick member:drive");
    tour.until("the tick is kept", |cx| {
        let done: Option<Vec<String>> = Workspace::of(cx).own("help/done");
        done.filter(|done| done.contains(&"member:drive".to_owned()))
    });

    help(&mut tour, language);
    new_computer(&mut tour);
    first(&mut tour, &says);
}

/// The page of a new computer has the organization's mark, and does not offer the agent that the person met already.
fn new_computer(tour: &mut Tour) {
    tour.update(|window, cx| {
        let agent = SetupPart {
            id: "agent",
            name: "shell.first.agent",
            lead: "shell.first.agentLead",
            icon: "smart_toy",
            module: "copilot",
            stands: |_| Stands::Waiting,
            place: Place::App(|| Route::of(["agent"])),
        };
        agent.add(cx);
        let setup = Setup::due(&Store::in_memory(), cx).expect("nobody has seen it");
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.p_0().w(px(640.)).h(px(600.)).child(setup.clone())
        });
    });
    tour.wait("setup skip");
    tour.wait("organization-mark");
    tour.shot("new-computer");
    tour.update(|window, cx| window.close_dialog(cx));
    tour.wait_gone("setup skip");
}

/// The help centre: what fits the person, what they look for, and what they have done.
fn help(tour: &mut Tour, language: Language) {
    // The person is in it already, and the menu leads to its top.
    tour.click("me");
    tour.wait("account-leave");
    tour.wait("organization-mark");
    tour.shot("account-menu");
    tour.click("account-help");
    tour.wait_gone("account-leave");
    tour.wait("help-search");
    let named = tour.update(|_, cx| cx.text("shell.help"));
    assert!(named.ends_with("(Northwind)"), "{named}");
    tour.shot("help");
    tour.click("help-quick");
    tour.wait("quick-close");
    tour.shot("help-quick");
    tour.click("quick-editors");
    assert_eq!(tour.opened(), ["https://docs.univer.ai"]);
    tour.click("quick-close");
    tour.wait_gone("quick-close");
    tour.click("help-filter admin");
    tour.shot("help-admin");
    tour.click("help-filter all");
    tour.click("help-search");
    tour.write("qqqq");
    tour.wait("help-none");
    tour.shot("help-none");
    tour.keys("cmd-a backspace");
    tour.wait_gone("help-none");
    assert!(tour.opened().is_empty(), "{language:?}");
}

/// What a person is asked at first. It is answered by the stand-in, so nobody's steps are taken for them.
fn first(tour: &mut Tour, says: &Says) {
    let done = |steps: &[&str]| json!({ "status": "in_progress", "completedSteps": steps, "remainingSteps": [] });
    says.answer(
        "identity.onboarding.step.complete",
        done(&["profile", "agent"]),
    );
    says.answer(
        "identity.onboarding.finish",
        done(&["profile", "agent", "skills"]),
    );
    says.answer("identity.onboarding.defer", done(&["agent"]));
    tour.click("me");
    tour.wait("account-leave");
    tour.click("account-first-time");
    // It begins with what is left to do.
    tour.wait("first-step profile");
    tour.wait("shell.profile.bio");
    tour.shot("first-profile");
    tour.click("first-later");
    tour.wait_gone("first-later");
    tour.until("it is put off", |_| {
        (says.heard("identity.onboarding.defer").len() == 1).then_some(())
    });

    tour.update(|window, cx| open(Route::of(["onboarding"]), window, cx));
    tour.wait("shell.profile.bio");
    tour.click("first-go-on");
    // Nothing was written, so nothing is sent but that the step is done.
    tour.wait("first-open agent");
    tour.shot("first-agent");
    tour.click("first-later");
    tour.wait("first-open skills");
    tour.shot("first-skills");
    tour.click("first-go-on");
    tour.wait_gone("first-go-on");
    let steps = says.heard("identity.onboarding.step.complete");
    assert_eq!(
        steps,
        [json!({ "step": "profile" }), json!({ "step": "skills" })]
    );
    assert_eq!(says.heard("identity.onboarding.finish").len(), 1);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn an_organization_light_in_chinese() {
    walk("clear:light", Language::Chinese);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn an_organization_dark_in_english() {
    walk("slack.plum:dark", Language::English);
}

#[test]
#[ignore = "needs a workspace that runs"]
fn an_organization_light_in_english() {
    walk("google:light", Language::English);
}
