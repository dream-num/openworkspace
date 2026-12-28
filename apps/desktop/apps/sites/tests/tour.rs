//! The sites, walked through as a person: `OWS_TOUR=… OWS_TOUR_COOKIE=… cargo test -p ows-sites --test tour -- --ignored`.
//! What the page draws is in `pages.rs`, which needs a real window.

use gpui::{point, px};
use ows_client::Api;
use ows_shell::testing::{colleague, tour};
use ows_ui::{Language, Route, Workspace, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

fn call(tour: &mut Tour, id: &str, input: Value) -> Value {
    let api: Api = tour.update(|_, cx| Workspace::of(cx).api.clone());
    api.call_value(id, &input)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
}
/// Waits until the workspace answers what the tour did.
fn until(tour: &mut Tour, what: &str, id: &str, input: Value, done: fn(&Value) -> bool) -> Value {
    tour.until(what, |cx| {
        let answer = Workspace::of(cx).api.call_value(id, &input).ok()?;
        done(&answer).then_some(answer)
    })
}
/// Waits for a dialog, which slides to its place first.
fn dialog(tour: &mut Tour, holds: &str) {
    tour.wait(holds);
    tour.pass(Duration::from_millis(400));
}
/// Goes through the pane of a site until something in it is seen: it may be longer than the window.
fn reach(tour: &mut Tour, name: &str) {
    for at in 1..60 {
        if tour.sees(name) {
            return;
        }
        let back = at % 12 == 0;
        tour.scroll("detail", if back { -3000. } else { 160. });
        tour.pass(Duration::from_millis(200));
    }
    tour.wait(name);
}
fn home(tour: &mut Tour) {
    tour.update(|window, cx| ows_ui::open(Route::of(["sites"]), window, cx));
    tour.wait("view all");
}

fn walk(look: &str, language: Language, mark: &str) {
    let entries = vec![ows_sites::entry(), ows_sites::company_entry()];
    let Some(mut tour) = tour("sites", look, language, (1280., 800.), entries) else {
        return;
    };
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    let name = format!("Sites {mark} {}", now.as_secs());
    home(&mut tour);
    tour.wait("template blank");
    tour.shot("home");
    tour.click("gallery");
    tour.wait("template type");
    tour.shot("gallery");
    // The gallery is looked through by words and by kinds, and a template is looked at before it is taken.
    tour.click("kind products");
    tour.wait_gone("template folio");
    assert!(tour.sees("template valley") && !tour.sees("template blank"));
    tour.click("seek");
    tour.write("zebra");
    tour.wait("no-templates");
    tour.shot("gallery-none");
    tour.keys("cmd-a backspace");
    tour.wait("template valley");
    tour.hover("template valley");
    tour.shot("gallery-kind");
    tour.click("look valley");
    dialog(&mut tour, "template-look");
    tour.shot("template");
    tour.click("cancel");
    tour.wait_gone("template-look");
    tour.click("kind all");

    // A site out of a template opens in its editor, which is the files' place; here it is only made.
    let ids = |answer: &Value| -> Vec<Value> {
        let sites = answer.as_array().unwrap().iter();
        sites.map(|site| site["id"].clone()).collect()
    };
    // It is a file at first, and a site once its editor began it.
    let files = |cx: &gpui::App| -> Option<Value> {
        let api = Workspace::of(cx).api.clone();
        api.get("/workspace-api/files").ok()
    };
    let known = ids(&tour.update(|_, cx| files(cx)).unwrap());
    tour.click("template folio");
    let made = tour.until("a new site", |cx| {
        ids(&files(cx)?).into_iter().find(|id| !known.contains(id))
    });
    let id = made.as_str().unwrap().to_owned();
    let first = call(&mut tour, "sites.project.get", json!({ "site": id }))["name"]
        .as_str()
        .unwrap()
        .to_owned();
    home(&mut tour);
    tour.click("gallery");
    tour.wait(&format!("site {first}"));
    tour.right_click(&format!("site {first}"));
    tour.wait("rename-site");
    tour.shot("menu");
    tour.click("rename-site");
    dialog(&mut tour, "confirm");
    tour.keys("cmd-a");
    tour.write(&name);
    tour.keys("enter");
    tour.wait(&format!("site {name}"));

    about(&mut tour, &name);
    tour.wait("publish");
    tour.shot("detail");
    publish(&mut tour, &id, &format!("tour-{mark}-{}", now.as_secs()));
    share(&mut tour, &id);
    releases(&mut tour, &id);

    // The details stay beside a list with the site in it, and go with it.
    tour.click("view mine");
    tour.pass(Duration::from_millis(200));
    assert!(tour.sees("detail"));
    tour.click("view published");
    tour.wait_gone("detail");
    tour.click("view draft");
    tour.wait(&format!("site {name}"));
    tour.click("view all");
    tour.click("sort");
    tour.wait("sort title");
    tour.shot("sort");
    tour.click("sort title");
    tour.wait_gone("sort title");
    tour.click("sort");
    tour.click("sort opened");
    stands(&mut tour, &name);
    published(
        &mut tour,
        &id,
        &format!("Template {mark} {}", now.as_secs()),
    );
    tour.click("search");
    tour.write("zebra");
    tour.wait("empty");
    tour.shot("none-found");
    tour.click("clear-search");
    tour.wait("template blank");
    tour.right_click(&format!("site {name}"));
    tour.click("trash-site");
    dialog(&mut tour, "confirm");
    tour.shot("trash");
    tour.click("confirm");
    tour.wait_gone(&format!("site {name}"));
    let left = call(&mut tour, "sites.project.list", json!({}));
    assert!(!ids(&left).contains(&made));

    // No administrator of the demo chose a company home, so nothing offers one. `pages.rs` draws it with one and without.
    let company = call(&mut tour, "sites.home.check", json!({}));
    assert_eq!(company["open"], false);
    tour.click("app all");
    tour.wait("card sites");
    assert!(!tour.sees("card company"));
}

/// Whose sites are shown, how they stand, and the templates over them.
fn stands(tour: &mut Tour, name: &str) {
    let site = format!("site {name}");
    tour.click("owner");
    tour.shot("owner");
    tour.click("owner others");
    tour.wait_gone(&site);
    tour.click("owner");
    tour.click("owner me");
    tour.wait(&site);
    tour.click("layout lines");
    tour.wait("layout cards");
    tour.wait(&site);
    tour.shot("lines");
    tour.click("layout cards");
    tour.click("templates");
    tour.click("hide-templates");
    tour.wait_gone("template blank");
    tour.shot("no-templates");
    tour.click("templates");
    tour.click("show-templates");
    tour.wait("template blank");
}

/// The organization's templates stand beside the product's as soon as there is one, and a site is made of it.
fn published(tour: &mut Tour, id: &str, title: &str) {
    assert!(!tour.sees("templates organization"));
    let input = json!({ "title": title, "category": "Tour", "kind": "site", "sourceFileId": id });
    let made = call(tour, "office.template.org.publish", input);
    again(tour);
    tour.click("templates organization");
    let card = format!("template {title}");
    tour.wait(&card);
    assert!(!tour.sees("template blank"));
    tour.shot("organization");
    tour.click("gallery");
    tour.wait("scope");
    tour.click("seek");
    tour.write("zebra");
    tour.wait("no-templates");
    tour.keys("cmd-a backspace");
    tour.hover(&card);
    tour.shot("organization-gallery");
    tour.click(&format!("look {}", made["id"].as_str().unwrap()));
    dialog(tour, "template-look");
    tour.shot("organization-look");
    tour.click("cancel");
    tour.wait_gone("template-look");
    let input = json!({ "id": made["id"] });
    call(tour, "office.template.org.delete", input);
    again(tour);
    // Without any there is no choice between two kinds of templates.
    tour.wait_gone("templates organization");
    tour.wait("template blank");
    tour.click("gallery");
}

/// Leaves the sites and comes back, upon which the templates are read again.
fn again(tour: &mut Tour) {
    tour.click("app all");
    tour.wait("card sites");
    tour.click("app sites");
}

/// Opens the details of a site, which its menu has.
fn about(tour: &mut Tour, name: &str) {
    tour.right_click(&format!("site {name}"));
    tour.click("site-details");
    tour.wait("detail");
}

/// Publishes the draft at an address of the tour's own.
fn publish(tour: &mut Tour, id: &str, address: &str) {
    tour.click("publish");
    dialog(tour, "review");
    tour.click("address");
    tour.keys("cmd-a");
    tour.write("Not an address");
    tour.wait("address-wrong");
    tour.shot("publish-wrong");
    tour.keys("cmd-a");
    tour.write(address);
    tour.wait_gone("address-wrong");
    tour.shot("publish");
    tour.click("confirm");
    tour.wait_gone("publish-dialog");
    tour.wait("toast-action");
    tour.shot("publish-said");
    tour.click("toast-action");
    let site = json!({ "site": id });
    let project = until(tour, "it is published", "sites.project.get", site, |site| {
        !site["published"].is_null()
    });
    assert_eq!(project["address"], address);
    let copied = tour.update(|_, cx| cx.read_from_clipboard().and_then(|copied| copied.text()));
    assert!(copied.is_some_and(|link| link.ends_with(&format!("/s/{address}"))));
    reach(tour, "unpublish");
    tour.shot("published");
}

fn share(tour: &mut Tour, id: &str) {
    let who = colleague(tour);
    let input = json!({ "site": id });
    reach(tour, "share");
    tour.click("share");
    dialog(tour, "manage");
    tour.shot("share-people");
    tour.click("manage");
    dialog(tour, "add-published");
    tour.click("add-published");
    tour.write(&who);
    tour.wait(&format!("found {who}"));
    tour.click(&format!("found {who}"));
    tour.shot("share-adding");
    tour.click("send published");
    tour.wait(&format!("role published {who}"));
    let of = |grants: &Value, kind: &str| {
        let grants = grants["grants"].as_array().unwrap().iter();
        grants.filter(|one| one["subject"]["kind"] == kind).count()
    };
    let access = call(tour, "sites.access.get", input.clone());
    assert_eq!(of(&access, "user"), 1);
    tour.shot("share");
    // Their face shows their card, and a press keeps it.
    let (line, card) = (tour.wait(&format!("has {who}")), format!("card {who}"));
    // At the end of the line the card is never over the pointer, wherever it finds room.
    let aside = format!("role published {who}");
    let face = point(line.left() + px(16.), line.center().y);
    tour.hover_at(face);
    tour.wait(&card);
    tour.shot("share-card");
    tour.hover(&aside);
    tour.wait_gone(&card);
    tour.click_at(face);
    tour.wait(&card);
    tour.hover(&aside);
    tour.pass(Duration::from_millis(700));
    assert!(tour.sees(&card), "a press keeps it");
    tour.keys("escape");
    tour.wait_gone(&card);
    // Everyone in the organization, by the menu's keys: the second of its lines.
    tour.click("back-to-people");
    tour.click("general published");
    tour.keys("down down enter");
    until(
        tour,
        "the organization sees it",
        "sites.access.get",
        input.clone(),
        |access| {
            let grants = access["grants"].as_array().unwrap().iter();
            grants
                .filter(|one| one["subject"]["kind"] == "members")
                .count()
                == 1
        },
    );
    tour.click("manage");
    tour.click(&format!("role published {who}"));
    tour.keys("up enter");
    until(
        tour,
        "they are removed",
        "sites.access.get",
        input.clone(),
        |access| {
            let grants = access["grants"].as_array().unwrap().iter();
            grants
                .filter(|one| one["subject"]["kind"] == "user")
                .count()
                == 0
        },
    );
    tour.click("done");
    public(tour, id);
    tour.click("share-settings");
    tour.click("editors-publish");
    until(
        tour,
        "editors publish",
        "sites.project.get",
        input,
        |site| site["editorsPublish"] == true,
    );
    tour.shot("shared");
    tour.keys("escape");
    tour.wait_gone("access-dialog");
}

/// Where the organization lets anyone see a site, the way to what they see is beside that choice.
fn public(tour: &mut Tour, id: &str) {
    const ALLOWED: &str = "sites.publicPublishing";
    let own = |tour: &mut Tour| {
        let all = json!({ "scope": "organization" });
        let all = call(tour, "admin.setting.list", all);
        let all = all.as_array().unwrap().iter();
        let one = all.clone().find(|one| one["key"] == ALLOWED).unwrap();
        one["own"].clone()
    };
    let set = |tour: &mut Tour, value: &Value| {
        let version = own(tour)["version"].as_i64().unwrap_or(0);
        let change = json!({ "key": ALLOWED, "value": value, "expectedVersion": version });
        call(tour, "admin.setting.change", change);
    };
    let before = own(tour)["value"].clone();
    set(tour, &json!(true));
    assert!(!tour.sees("open-public-link"));
    tour.click("general published");
    tour.shot("share-general");
    tour.keys("down down down enter");
    tour.wait("open-public-link");
    tour.shot("share-public");
    let site = call(tour, "sites.project.get", json!({ "site": id }));
    tour.opened();
    tour.click("open-public-link");
    let address = site["address"].as_str().unwrap();
    let opened = tour.opened();
    let ours = |link: &String| link.ends_with(&format!("/public-sites/{address}"));
    assert!(opened.iter().any(ours), "{opened:?}");
    // The organization alone again, as before.
    tour.click("general published");
    tour.keys("down down enter");
    tour.wait_gone("open-public-link");
    set(tour, &json!(before == true));
}

/// A page's cell that shows a sheet's, and one that writes there: what each is, is said before a person agrees.
fn bindings(tour: &mut Tour, id: &str) {
    let named = json!({ "kind": "sheet", "name": "Orders of the workshop" });
    let sheet = call(tour, "office.document.create", named)["id"].clone();
    for (cell, direction) in [("D2", "read"), ("B2", "readwrite")] {
        let content = json!({
            "name": format!("quantity-{direction}"), "source": sheet, "sheet": "sheet-1",
            "target": { "cell": cell }, "direction": direction,
        });
        let proposal = json!({ "site": id, "kind": "binding", "content": content });
        call(tour, "sites.proposal.create", proposal);
    }
    reach(tour, "accept binding");
    tour.pass(Duration::from_millis(400));
    tour.shot("proposal-binding");
    let open = call(tour, "sites.proposal.list", json!({ "site": id }));
    for one in open.as_array().unwrap() {
        if one["state"] == "open" {
            call(
                tour,
                "sites.proposal.reject",
                json!({ "proposal": one["id"] }),
            );
        }
    }
    tour.wait_gone("accept binding");
    call(tour, "drive.file.trash", json!({ "id": sheet }));
}

/// A second release, the first one again, a proposal that is accepted, and the end of publishing.
fn releases(tour: &mut Tour, id: &str) {
    let input = json!({ "site": id });
    let project = call(tour, "sites.project.get", input.clone());
    let review = json!({ "site": id, "publication": true });
    let review = call(tour, "sites.preview.create", review);
    let again = json!({
        "site": id, "address": project["address"], "review": review["publication"]["token"],
    });
    call(tour, "sites.release.publish", again);
    // The change comes from elsewhere, and shows by itself.
    reach(tour, "restore 1");
    tour.shot("releases");
    tour.click("restore 1");
    until(
        tour,
        "it is restored",
        "sites.project.get",
        input.clone(),
        |site| site["published"]["restoredFrom"].is_string() || site["published"]["number"] == 3,
    );
    let items = json!([{ "label": "Home", "target": { "page": "index.html" } }]);
    let proposal = json!({ "site": id, "kind": "navigation", "content": { "items": items } });
    call(tour, "sites.proposal.create", proposal);
    reach(tour, "accept navigation");
    tour.shot("proposal");
    tour.click("accept navigation");
    tour.wait_gone("accept navigation");
    let decided = call(tour, "sites.proposal.list", input.clone());
    assert_eq!(decided[0]["state"], "accepted");
    bindings(tour, id);
    reach(tour, "unpublish");
    tour.click("unpublish");
    dialog(tour, "confirm");
    tour.click("confirm");
    until(
        tour,
        "it is taken down",
        "sites.project.get",
        input,
        |site| site["published"].is_null(),
    );
    tour.wait_gone("unpublish");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn light_in_chinese() {
    walk("clear:light", Language::Chinese, "one");
}

#[test]
#[ignore = "needs a workspace that runs"]
fn dark_in_english() {
    walk("google:dark", Language::English, "two");
}
