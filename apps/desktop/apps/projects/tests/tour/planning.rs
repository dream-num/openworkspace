//! What stands behind the plan of a project: its milestones, what waits for what, the rules of its stages, and the
//! answers to a form that become tasks.

use ows_ui::tour::Tour;
use serde_json::{Value, json};

use crate::{
    common::*,
    own::{Own, text, work},
};

/// The planning tools of an own project, unfolded.
fn planning(tour: &mut Tour, own: &Own) {
    project(tour, &own.title);
    section(tour, "progress");
    tour.click("plan-overview");
    tour.wait("planning");
    settle(tour);
}
fn gates(own: &Own) -> Vec<Value> {
    let gates = own.read()["plan"]["work"]["gates"].clone();
    gates.as_array().cloned().unwrap_or_default()
}

#[test]
#[ignore = "needs a workspace that runs"]
fn says_what_a_stage_asks_for() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-rules", look, language) else {
            return;
        };
        let own = Own::new("Rules day");
        let first = own.task("Write the announcement", json!({}));
        own.task("Send the announcement", json!({}));
        own.plan(|plan| plan["work"] = work());
        planning(&mut tour, &own);
        tour.shot("planning");
        tour.click("plan-rules");
        tour.wait("rules");
        settle(&mut tour);
        tour.click("rule-stage");
        settle(&mut tour);
        tour.click("choose Ready");
        settle(&mut tour);
        tour.click("rule-owner");
        settle(&mut tour);
        tour.shot("people");
        tour.click("choose Ada Lovelace");
        settle(&mut tour);
        tour.click("rule-before");
        settle(&mut tour);
        tour.click("rule-fields");
        settle(&mut tour);
        tour.click("rule needs Points");
        settle(&mut tour);
        tour.shot("rule");
        tour.click("rule-save");
        tour.wait_gone("rule-save");
        settle(&mut tour);
        let all = gates(&own);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0]["stage"], "ready");
        assert_eq!(all[0]["dependencies"], true);
        assert_eq!(all[0]["required"], json!(["points"]));

        // One task has a rule of its own beside the one for all.
        tour.click("rule-task");
        settle(&mut tour);
        tour.click("choose Write the announcement");
        settle(&mut tour);
        tour.click("rule-from");
        settle(&mut tour);
        tour.click("choose In progress");
        settle(&mut tour);
        tour.shot("only");
        tour.click("rule-save");
        tour.wait_gone("rule-save");
        settle(&mut tour);
        let all = gates(&own);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1]["taskId"], json!(first));

        // A rule that asks for nothing is gone. What was not saved is thrown away.
        tour.click("rule-from");
        settle(&mut tour);
        let none = text(language, "projects.work.none");
        tour.click(&format!("choose {none}"));
        settle(&mut tour);
        tour.click("rule-save");
        tour.wait_gone("rule-save");
        settle(&mut tour);
        assert_eq!(gates(&own).len(), 1);
        tour.click("rule-before");
        tour.wait("rule-cancel");
        tour.click("rule-cancel");
        tour.wait_gone("rule-cancel");
        assert_eq!(gates(&own).len(), 1);
        drop(own);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn marks_the_way_and_connects_tasks() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-planning", look, language) else {
            return;
        };
        let own = Own::new("Plan day");
        for title in ["Write the text", "Print the text", "Hand it out"] {
            own.task(title, json!({}));
        }
        planning(&mut tour, &own);
        tour.click("new-milestone");
        opens(&mut tour, "milestone-name");
        tour.click("milestone-name");
        tour.write("Everything printed");
        tour.some_day("milestone-day");
        settle(&mut tour);
        tour.click("of the milestone Print the text");
        settle(&mut tour);
        tour.shot("milestone");
        tour.click("confirm");
        tour.wait_gone("milestone-name");
        tour.wait("milestone Everything printed");
        settle(&mut tour);
        tour.click("milestone Everything printed");
        opens(&mut tour, "milestone-reached");
        tour.click("milestone-reached");
        tour.click("find-of-milestone");
        tour.write("hand");
        tour.wait_gone("of the milestone Write the text");
        settle(&mut tour);
        tour.shot("reached");
        tour.click("confirm");
        tour.wait_gone("milestone-name");
        settle(&mut tour);
        assert_eq!(own.read()["plan"]["milestones"][0]["done"], true);

        tour.click("dependencies");
        opens(&mut tour, "link-before");
        for (name, title) in [
            ("link-before", "Write the text"),
            ("link-after", "Print the text"),
        ] {
            tour.click(name);
            settle(&mut tour);
            tour.click(&format!("choose {title}"));
            settle(&mut tour);
        }
        tour.shot("link");
        tour.click("confirm");
        tour.wait_gone("link-before");
        settle(&mut tour);
        // The other way round they would wait for each other for ever.
        tour.click("dependencies");
        opens(&mut tour, "link-before");
        for (name, title) in [
            ("link-before", "Print the text"),
            ("link-after", "Write the text"),
        ] {
            tour.click(name);
            settle(&mut tour);
            tour.click(&format!("choose {title}"));
            settle(&mut tour);
        }
        tour.click("confirm");
        settle(&mut tour);
        tour.shot("cycle");
        tour.wait("link-before");
        tour.click("unlink Write the text Print the text");
        tour.wait_gone("link-before");
        settle(&mut tour);
        let plan = own.read()["plan"].clone();
        assert_eq!(plan["dependencies"].as_array().map(Vec::len), Some(0));

        tour.click("milestone Everything printed");
        opens(&mut tour, "remove-milestone");
        tour.click("remove-milestone");
        tour.wait_gone("milestone-name");
        tour.wait_gone("milestone Everything printed");
        settle(&mut tour);
        tour.shot("removed");
        drop(own);
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn takes_tasks_out_of_a_form() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("projects-intake", look, language) else {
            return;
        };
        let own = Own::new("Intake day");
        let title = of_now("Requests to the press");
        let form = own.call(
            "forms.form.create",
            &json!({
                "title": title,
                "sections": [
                    { "id": "s1", "title": "Request", "order": 1, "nextAction": { "kind": "submit" } },
                ],
                "questions": [{
                    "id": "what", "sectionId": "s1", "order": 1, "type": "short_answer",
                    "title": "What is needed?", "required": false,
                }],
            }),
        );
        let form = form["id"].as_str().expect("a form").to_owned();
        own.call("forms.form.publish", &json!({ "id": form }));
        for words in [
            "A banner for the entrance",
            "Two hundred programs",
            "Name tags",
        ] {
            let input = json!({ "formId": form, "answers": { "what": words } });
            own.call("forms.response.submit", &input);
        }
        planning(&mut tour, &own);
        tour.click("plan-forms");
        tour.wait("intake-form");
        settle(&mut tour);
        tour.click("intake-form");
        settle(&mut tour);
        tour.click(&format!("choose {title}"));
        tour.wait("idea-title");
        settle(&mut tour);
        tour.shot("answers");
        tour.click("idea-owner");
        settle(&mut tour);
        tour.click("choose Ada Lovelace");
        settle(&mut tour);
        tour.click("idea-add");
        tour.wait("idea-open");
        settle(&mut tour);
        tour.shot("taken");
        let tasks = own.read()["bindings"].as_array().map_or(0, |all| {
            let tasks = all
                .iter()
                .filter(|one| one["resource"]["type"] == "todos.item");
            tasks.count()
        });
        assert_eq!(tasks, 1);
        // Another answer is not for this project.
        let later = text(language, "projects.pulse.later");
        let other = first(&mut tour, "triage Two hundred");
        reach(&mut tour, "project progress", &other);
        tour.click(&other);
        settle(&mut tour);
        tour.click(&format!("choose {later}"));
        tour.wait("triage-return");
        settle(&mut tour);
        tour.shot("later");
        tour.click("triage-return");
        tour.wait_gone("triage-return");
        own.call("forms.form.delete", &json!({ "id": form }));
        drop(own);
    }
}
