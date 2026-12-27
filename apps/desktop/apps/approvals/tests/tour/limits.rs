//! Steps that decide by amount: whose limits count, what an amount leads to, and a limit for one template alone.
//! `OWS_TOUR_OTHER` is a file with the cookie of somebody else in the workspace, who holds the higher limit and sends a
//! request. The roles are made for the walk and taken away after it.

use crate::common::*;
use ows_client::{Address, Api, Client};
use ows_ui::{Language, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const DESIGN: &str = "design";
/// The settings of what is chosen in the route.
const CHOSEN: &str = "inspector";
const NODE: &str = "/chainSpec/nodes/0";

/// Two roles with limits, the person of the walk in the lower and the other in the higher one, and somebody the person
/// of the walk is the manager of.
struct Team {
    me: Api,
    other: Api,
    lead: String,
    head: String,
    roles: Vec<String>,
    asker: String,
    template: String,
    request: String,
}
fn asks(api: &Api, capability: &str, input: Value) -> Value {
    let answer = api.call_value(capability, &input);
    answer.unwrap_or_else(|error| panic!("{capability}: {error:?}"))
}
impl Team {
    fn new() -> Option<Self> {
        let (address, cookie) = Tour::at()?;
        let other = std::fs::read_to_string(std::env::var("OWS_TOUR_OTHER").ok()?).ok()?;
        let address = Address::parse(&address).expect("OWS_TOUR is an address");
        let client = Client::default();
        let api =
            |cookie: &str| Api::with_cookie(&client, address.clone().unencrypted(), cookie, "en");
        let (me, other) = (api(&cookie), api(other.trim()));
        let who = |api: &Api| {
            let session = api.get::<Value>("/workspace-api/session");
            let session = session.expect("the workspace answers");
            session["principal"]["user"]["id"]
                .as_str()
                .expect("somebody is signed in")
                .to_owned()
        };
        let (mine, others) = (who(&me), who(&other));
        let members = asks(&me, "organization.member.list", json!({}));
        let asker = members
            .as_array()
            .expect("a list of members")
            .iter()
            .find(|one| one["managerId"] == mine.as_str())
            .expect("somebody whose manager is the person of the walk");
        let asker = asker["name"].as_str().unwrap().to_owned();
        let mut team = Self {
            me,
            other,
            lead: of_now("Tour lead"),
            head: of_now("Tour head"),
            roles: vec![],
            asker,
            template: String::new(),
            request: String::new(),
        };
        for (name, sum, holder) in [
            (team.lead.clone(), 10_000, mine),
            (team.head.clone(), 50_000, others),
        ] {
            let limit = json!({ "amount": sum, "currency": "USD" });
            let role = asks(
                &team.me,
                "organization.role.create",
                json!({ "name": name, "approvalLimit": limit }),
            );
            let id = role["id"].as_str().unwrap().to_owned();
            team.roles.push(id.clone());
            asks(
                &team.me,
                "organization.role.holder.assign",
                json!({ "roleId": id, "userId": holder, "departmentId": null }),
            );
        }
        Some(team)
    }
    fn stored(&self, name: &str) -> Value {
        let all = asks(
            &self.me,
            "approvals.template.list",
            json!({ "includeAll": true }),
        );
        let all = all["templates"].as_array().unwrap();
        let known = all.iter().find(|one| one["name"] == name);
        known.expect("the template is there").clone()
    }
}
impl Drop for Team {
    fn drop(&mut self) {
        if !self.request.is_empty() {
            let _ = self
                .other
                .call_value("approvals.request.withdraw", &json!({ "id": self.request }));
        }
        if !self.template.is_empty() {
            let _ = self.me.call_value(
                "approvals.template.archive",
                &json!({ "id": self.template }),
            );
        }
        for id in &self.roles {
            let _ = self
                .me
                .call_value("organization.role.delete", &json!({ "id": id }));
        }
    }
}

/// What the settings of the step scroll in: beside the chart they do so by themselves.
fn pane(tour: &Tour) -> &'static str {
    if tour.sees("inspector") {
        "inspector"
    } else {
        DESIGN
    }
}
/// Chooses something from a button of the step whose name ends in the step's own id.
fn choose(tour: &mut Tour, begins: &str, label: &str) {
    reach_first(tour, begins);
    let name = tour.first(begins).expect("the button");
    pick(tour, pane(tour), &name, label);
    settle(tour);
}
fn reach_first(tour: &mut Tour, begins: &str) {
    look(tour, |tour| tour.first(begins));
}
/// Brings something of the step into view. Beside the chart its settings scroll alone, and the page only once they are
/// at an end.
fn beside(tour: &mut Tour, name: &str) {
    look(tour, |tour| tour.sees(name).then(|| name.to_owned()));
}
fn look(tour: &mut Tour, find: impl Fn(&Tour) -> Option<String>) {
    if pane(tour) == DESIGN && !tour.sees("full-route") {
        for by in [200., -200.] {
            for _ in 0..60 {
                if let Some(name) = find(tour) {
                    return reach(tour, DESIGN, &name);
                }
                tour.scroll(DESIGN, by);
                tour.pass(Duration::from_millis(60));
            }
        }
        panic!("it does not come into view: {:?}", tour.names());
    }
    for by in [200., -200.] {
        clear(tour);
        tour.click("part chain");
        settle(tour);
        for _ in 0..20 {
            if let Some(name) = find(tour) {
                return reach(tour, CHOSEN, &name);
            }
            if !tour.sees(CHOSEN) {
                break;
            }
            tour.scroll(CHOSEN, by);
            tour.pass(Duration::from_millis(60));
        }
    }
    panic!("it does not come into view: {:?}", tour.names());
}
/// Writes an amount to try and waits for what it leads to.
fn tries(tour: &mut Tour, sum: &str) {
    beside(tour, "sample-amount");
    tour.click("sample-amount");
    tour.keys("cmd-a");
    tour.write(sum);
    settle(tour);
    tour.wait_gone("waiting");
    settle(tour);
}
/// Says what a role holds for this template alone.
fn limits(tour: &mut Tour, role: &str, sum: &str) {
    // What was opened once stays open for the step.
    beside(tour, "draft-limit");
    if tour.first("limit-role ").is_none() {
        tour.click("draft-limit");
        settle(tour);
    }
    choose(tour, "limit-role ", role);
    beside(tour, "maximum");
    tour.click("maximum");
    tour.keys("cmd-a");
    tour.write(sum);
    settle(tour);
    beside(tour, "apply-limit");
    tour.click("apply-limit");
    settle(tour);
    tour.wait_gone("waiting");
    settle(tour);
    beside(tour, &format!("undo-limit {role}"));
}

#[test]
#[ignore = "needs a workspace that runs, and somebody else in it"]
fn decides_by_amount() {
    for (look, language) in LOOKS {
        let Some(mut team) = Team::new() else { return };
        let Some(mut tour) = begin("approvals-limits", look, language) else {
            return;
        };
        let word = |chinese: &'static str, english: &'static str| {
            if language == Language::Chinese {
                chinese
            } else {
                english
            }
        };
        let by_amount = word("按额度逐级审批", "Approve by amount");
        tour.click("templates");
        let starter = word("customize 简易报销", "customize Reimbursement");
        reach(&mut tour, "templates-page", starter);
        press(&mut tour, "templates-page", starter);
        tour.wait(DESIGN);
        settle(&mut tour);
        let name = of_now("Tour by amount");
        press(&mut tour, DESIGN, "at /name");
        tour.keys("cmd-a");
        tour.write(&name);

        // The managers one after the other, until somebody's limit covers the amount.
        pick(&mut tour, DESIGN, "route", by_amount);
        settle(&mut tour);
        reach(&mut tour, DESIGN, "effective-limits");
        tour.wait_gone("waiting");
        choose(&mut tour, "after ", &team.head);
        press(&mut tour, DESIGN, "sample-requester");
        tour.write(&team.asker);
        let found = first(&mut tour, "found ");
        tour.click(&found);
        settle(&mut tour);
        tries(&mut tour, "8000");
        reach(&mut tour, DESIGN, "route-now");
        assert_eq!(steps(&tour), 1, "{:?}", tour.names());
        tour.shot("within");
        press(&mut tour, DESIGN, "turn 10,001");
        settle(&mut tour);
        tour.wait_gone("waiting");
        settle(&mut tour);
        reach(&mut tour, DESIGN, "route-now");
        assert_eq!(steps(&tour), 2, "{:?}", tour.names());
        tour.shot("beyond");
        tries(&mut tour, "60000");
        reach(&mut tour, DESIGN, "route-now");
        tour.shot("blocked");

        // A lower limit for this template: what would be different, beside what is.
        limits(&mut tour, &team.lead, "5000");
        press(&mut tour, DESIGN, "turn 5,001");
        settle(&mut tour);
        tour.wait_gone("waiting");
        press(&mut tour, DESIGN, "before-change");
        settle(&mut tour);
        reach(&mut tour, DESIGN, "effective-limits");
        tour.shot("draft-limit");
        reach(&mut tour, DESIGN, "route-now");
        tour.shot("compared");
        let undo = format!("undo-limit {}", team.lead);
        press(&mut tour, DESIGN, &undo);
        tour.wait_gone(&undo);
        settle(&mut tour);
        tour.wait_gone("before-change");

        // The advanced setup, by the roles alone.
        press(&mut tour, DESIGN, "setup");
        settle(&mut tour);
        tour.click("part chain");
        settle(&mut tour);
        let edit = first(&mut tour, "edit ");
        press(&mut tour, DESIGN, &edit);
        settle(&mut tour);
        choose(
            &mut tour,
            "begins ",
            word("按角色额度从低到高", "Roles by increasing limit"),
        );
        tour.wait_gone("waiting");
        limits(&mut tour, &team.lead, "6000");
        tries(&mut tour, "12000");
        beside(&mut tour, &format!("at {NODE}/target/kind"));
        tour.shot("by-role");
        beside(&mut tour, "route-now");
        tour.shot("roles");

        // The whole form, tried as somebody.
        press(&mut tour, DESIGN, "simulate");
        opens(&mut tour, "trial-requester");
        tour.click("trial-requester");
        tour.write(&team.asker);
        let found = first(&mut tour, "found ");
        tour.click(&found);
        settle(&mut tour);
        let fields = tour.names();
        let amount = word("field 金额", "field Amount");
        assert!(fields.iter().any(|one| one == amount), "{fields:?}");
        press(&mut tour, "trial", amount);
        tour.write("7000");
        settle(&mut tour);
        tour.click("confirm");
        tour.wait("trial-result");
        settle(&mut tour);
        tour.shot("trial");
        tour.keys("escape");
        tour.wait_gone("trial-requester");

        // A draft keeps the limit without its counting yet.
        tour.click("save-draft");
        settle(&mut tour);
        tour.wait_gone("waiting");
        team.template = team.stored(&name)["id"].as_str().unwrap().to_owned();
        beside(&mut tour, &undo);
        clear(&mut tour);
        tour.click("publish");
        opens(&mut tour, "limits");
        settle(&mut tour);
        tour.shot("review");
        tour.click("confirm");
        tour.wait_gone("review");
        tour.wait_gone(&undo);
        settle(&mut tour);
        tour.wait_gone("waiting");
        beside(&mut tour, &format!("limit {}", team.lead));
        clear(&mut tour);
        tour.shot("published");
        tour.click("leave-design");
        tour.wait("new-template");

        // Whoever writes a request sees by which limit somebody decides it.
        tour.click("new-request");
        tour.wait(&format!("template {name}"));
        settle(&mut tour);
        tour.click(&format!("template {name}"));
        tour.wait("paper");
        settle(&mut tour);
        press(&mut tour, "paper", amount);
        tour.write("9000");
        settle(&mut tour);
        settle(&mut tour);
        first(&mut tour, "preview ");
        tour.shot("request");
        if tour.sees("discard") {
            tour.click("discard");
            agree(&mut tour);
            tour.wait_gone("discard");
        }
        if tour.sees("cancel-paper") {
            tour.click("cancel-paper");
            tour.wait_gone("cancel-paper");
            settle(&mut tour);
        }

        // Nobody joins a step that goes by amount: another approver comes after it.
        let title = of_now("Tour: chairs");
        let request = asks(
            &team.other,
            "approvals.request.create",
            json!({ "templateId": team.template, "title": title,
                "formValues": { "amount": 3000, "currency": "USD", "reason": "Six chairs for the studio." } }),
        );
        team.request = request["id"].as_str().unwrap().to_owned();
        tour.click("awaiting_me");
        let line = format!("request {title}");
        tour.wait("requests");
        tour.wait(&line);
        settle(&mut tour);
        tour.click(&line);
        tour.wait("facts");
        settle(&mut tour);
        do_with(&mut tour, &title, "add-approver");
        opens(&mut tour, "approver");
        assert!(!tour.sees("approver-place"));
        tour.shot("after-only");
        press(&mut tour, "acts", "never-mind");
        tour.wait_gone("approver");
    }
}
/// How many steps the way of the sample has.
fn steps(tour: &Tour) -> usize {
    let names = tour.names();
    names
        .iter()
        .filter(|name| name.starts_with("preview "))
        .count()
}
