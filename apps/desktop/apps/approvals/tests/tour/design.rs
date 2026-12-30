//! Templates: one made quickly, and one with branches and sections.

use crate::common::*;
use ows_ui::Language;

/// The pane of the designer, and where the first step of a route stands in it.
const DESIGN: &str = "design";
/// The settings of what is chosen in the route.
const CHOSEN: &str = "inspector";
const NODE: &str = "/chainSpec/nodes/0";

#[test]
#[ignore = "needs a workspace that runs"]
fn makes_a_template_quickly() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-templates", look, language) else {
            return;
        };
        let chinese = language == Language::Chinese;
        tour.click("templates");
        tour.wait("templates-page");
        settle(&mut tour);
        settle(&mut tour);
        tour.shot("all");
        let starter = if chinese { "简易请假" } else { "Time off" };
        reach(&mut tour, "templates-page", &format!("customize {starter}"));
        tour.shot("starters");
        press(&mut tour, "templates-page", &format!("customize {starter}"));
        tour.wait(DESIGN);
        settle(&mut tour);
        tour.shot("simple");
        let name = of_now("Tour leave");
        tour.click("at /name");
        tour.keys("cmd-a");
        tour.write(&name);
        press(&mut tour, DESIGN, "route");
        settle(&mut tour);
        tour.shot("routes");
        let users = if chinese {
            "指定成员"
        } else {
            "Specific people"
        };
        tour.click(&format!("choose {users}"));
        settle(&mut tour);
        reach(&mut tour, DESIGN, &format!("at {NODE}/target/userIds"));
        tour.shot("gap");
        tour.click(&format!("at {NODE}/target/userIds"));
        tour.write("grace");
        tour.wait("found Grace Hopper");
        tour.click("found Grace Hopper");
        settle(&mut tour);
        press(&mut tour, DESIGN, "simulate");
        opens(&mut tour, "trial-requester");
        settle(&mut tour);
        tour.shot("trial");
        tour.click("confirm");
        tour.wait("trial-result");
        settle(&mut tour);
        tour.shot("tried");
        tour.keys("escape");
        tour.wait_gone("trial-requester");
        tour.click("save-draft");
        settle(&mut tour);
        tour.shot("kept");
        clear(&mut tour);
        tour.click("publish");
        opens(&mut tour, "review");
        settle(&mut tour);
        tour.shot("review");
        tour.keys("escape");
        tour.wait_gone("review");
        tour.click("leave-design");
        press(&mut tour, "templates-page", &format!("publish {name}"));
        opens(&mut tour, "review");
        settle(&mut tour);
        tour.click("confirm");
        tour.wait(&format!("start {name}"));
        settle(&mut tour);
        tour.shot("published");
        press(&mut tour, "templates-page", &format!("archive {name}"));
        opens(&mut tour, "confirm");
        tour.shot("archive");
        tour.click("confirm");
        tour.wait_gone(&format!("start {name}"));
        settle(&mut tour);
        tour.shot("archived");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn validates_timeout_without_moving_the_form() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-timeout", look, language) else {
            return;
        };
        tour.click("templates");
        opens(&mut tour, "new-template");
        tour.click("new-template");
        opens(&mut tour, DESIGN);
        tour.click("at /name");
        tour.write(&of_now("Tour timing"));
        tour.click("setup");
        opens(&mut tour, "part specialCases");
        tour.click("part specialCases");
        settle(&mut tour);
        let timeout = "at /specialCases/timeouts/escalateAfterHours";
        tour.click(timeout);
        let action = "at /specialCases/timeouts/action";
        let before = tour.wait(action);
        tour.keys("secondary-a backspace");
        settle(&mut tour);
        assert_eq!(tour.wait(action), before);
        tour.click("publish");
        settle(&mut tour);
        assert!(!tour.sees("review"));
        tour.click(timeout);
        tour.write("1");
        tour.click("at /specialCases/timeouts/remindAfterHours");
        tour.keys("secondary-a");
        tour.write("0.3333333333333333");
        tour.click("publish");
        opens(&mut tour, "review");
    }
}

#[test]
#[ignore = "needs a workspace that runs"]
fn designs_a_template() {
    for (look, language) in LOOKS {
        let Some(mut tour) = begin("approvals-designer", look, language) else {
            return;
        };
        let word = |chinese: &'static str, english: &'static str| {
            if language == Language::Chinese {
                chinese
            } else {
                english
            }
        };
        tour.click("templates");
        tour.wait("new-template");
        tour.click("new-template");
        tour.wait(DESIGN);
        settle(&mut tour);
        tour.click("at /name");
        tour.keys("cmd-a");
        tour.write(&of_now("Tour venue"));
        tour.click("setup");
        settle(&mut tour);
        tour.shot("advanced");
        press(&mut tour, DESIGN, "add-field");
        settle(&mut tour);
        pick(
            &mut tour,
            DESIGN,
            "at /formSchema/fields/2/type",
            word("金额", "Currency"),
        );
        press(&mut tour, DESIGN, "at /formSchema/fields/2/label");
        tour.keys("cmd-a");
        tour.write("Cost");
        press(&mut tour, DESIGN, "add-field");
        pick(
            &mut tour,
            DESIGN,
            "at /formSchema/fields/3/type",
            word("单选", "Multiple choice"),
        );
        settle(&mut tour);
        press(&mut tour, DESIGN, "add-section");
        settle(&mut tour);
        reach(&mut tour, DESIGN, "add-field");
        tour.shot("fields");
        press(&mut tour, DESIGN, "fold field-settings");
        settle(&mut tour);
        pick(
            &mut tour,
            DESIGN,
            "at /formSchema/amountFieldId",
            "Cost (field_3)",
        );
        settle(&mut tour);
        reach(&mut tour, DESIGN, "at /formSchema/amountFieldId");
        tour.shot("sections");
        press(&mut tour, DESIGN, "insert /chainSpec/nodes 1");
        settle(&mut tour);
        tour.shot("kinds");
        press(&mut tour, CHOSEN, "kind branch");
        settle(&mut tour);
        press(
            &mut tour,
            CHOSEN,
            "at /chainSpec/nodes/1/branches/0/when/value",
        );
        tour.write("5000");
        press(&mut tour, CHOSEN, "add /chainSpec/nodes/1/branches/0/when");
        settle(&mut tour);
        press(
            &mut tour,
            CHOSEN,
            "at /chainSpec/nodes/1/branches/0/when/conditions/1/value",
        );
        tour.write("Fair");
        settle(&mut tour);
        tour.shot("branch");
        // The branch's step goes up by the amount. Nobody here has a limit, so there is nothing to try yet.
        press(&mut tour, DESIGN, "simulate");
        opens(&mut tour, "trial-requester");
        settle(&mut tour);
        tour.shot("nobody-decides");
        tour.click("confirm");
        settle(&mut tour);
        tour.wait_gone("trial-result");
        tour.keys("escape");
        tour.wait_gone("trial-requester");
        let escalated = "/chainSpec/nodes/1/branches/0/steps/0";
        let edit = format!("edit {}", word("升级审批", "Escalated approval"));
        press(&mut tour, DESIGN, &edit);
        settle(&mut tour);
        pick(
            &mut tour,
            CHOSEN,
            &format!("at {escalated}/target/kind"),
            word("按主管层级审批", "Successive managers"),
        );
        settle(&mut tour);
        tour.shot("managers");
        let whole = format!("edit {}", word("条件规则", "Conditional rule"));
        press(&mut tour, DESIGN, &whole);
        settle(&mut tour);
        // A trial offers the values the route turns on.
        press(&mut tour, DESIGN, "simulate");
        opens(&mut tour, "trial-requester");
        tour.wait("sample 1");
        tour.click("sample 1");
        settle(&mut tour);
        tour.click("confirm");
        tour.wait("trial-result");
        settle(&mut tour);
        tour.shot("sample");
        tour.keys("escape");
        tour.wait_gone("trial-requester");
        reach(&mut tour, DESIGN, "insert /chainSpec/nodes 2");
        tour.shot("otherwise");
        let fold = format!("fold {}", word("条件规则", "Conditional rule"));
        let inner = format!("insert {}/steps 0", "/chainSpec/nodes/1/branches/0");
        reach(&mut tour, DESIGN, &inner);
        press(&mut tour, DESIGN, &fold);
        tour.wait_gone(&inner);
        settle(&mut tour);
        tour.shot("folded");
        press(&mut tour, DESIGN, &fold);
        tour.wait(&inner);
        settle(&mut tour);
        press(&mut tour, DESIGN, "undo");
        settle(&mut tour);
        press(&mut tour, DESIGN, "redo");
        settle(&mut tour);
        // Another step, moved up and down, and a department with a route of its own.
        press(&mut tour, DESIGN, "insert /chainSpec/nodes 2");
        settle(&mut tour);
        press(&mut tour, CHOSEN, "kind organization_head");
        settle(&mut tour);
        // It is chosen as it comes, and what moves it stands over its settings.
        let up = first(&mut tour, "up ");
        press(&mut tour, CHOSEN, &up);
        settle(&mut tour);
        tour.shot("moved");
        press(&mut tour, CHOSEN, &up.replacen("up", "down", 1));
        settle(&mut tour);
        press(&mut tour, DESIGN, "fold trial");
        settle(&mut tour);
        reach(&mut tour, DESIGN, "way-through");
        tour.shot("way-through");
        press(&mut tour, DESIGN, "fold others");
        settle(&mut tour);
        press(&mut tour, DESIGN, "at add-route");
        opens(&mut tour, "choose Engineering");
        tour.shot("departments");
        tour.click("choose Engineering");
        settle(&mut tour);
        if tour.sees("confirm") {
            tour.click("confirm");
            tour.wait_gone("confirm");
        }
        press(&mut tour, DESIGN, "fold route Engineering");
        settle(&mut tour);
        reach(&mut tour, DESIGN, "remove-route Engineering");
        tour.shot("department");
        // Who sends it from there goes the department's way, and the trial says so.
        press(&mut tour, DESIGN, "simulate");
        opens(&mut tour, "trial-requester");
        tour.click("trial-requester");
        let name = ows_shell::testing::colleague(&mut tour);
        tour.write(&name);
        let found = first(&mut tour, &format!("found {name}"));
        tour.click(&found);
        settle(&mut tour);
        tour.click("sample 1");
        settle(&mut tour);
        tour.click("confirm");
        tour.wait("trial-result");
        settle(&mut tour);
        tour.shot("rules-of-department");
        tour.keys("escape");
        tour.wait_gone("trial-requester");
        reach(&mut tour, DESIGN, "remove-route Engineering");
        tour.click("remove-route Engineering");
        tour.wait_gone("remove-route Engineering");
        press(&mut tour, DESIGN, "add-option 4");
        settle(&mut tour);
        tour.shot("option");
        press(&mut tour, DESIGN, "remove-field 4");
        tour.wait_gone("remove-field 4");
        press(&mut tour, DESIGN, "remove-section 1");
        tour.wait_gone("remove-section 1");
        settle(&mut tour);
        tour.shot("fewer");
        reach(&mut tour, DESIGN, "at /specialCases/noApproverFound");
        tour.shot("rules");
        press(&mut tour, DESIGN, "assistant");
        opens(&mut tour, "goal");
        tour.shot("assistant");
        tour.keys("escape");
        tour.wait_gone("goal");
        clear(&mut tour);
        tour.click("publish");
        opens(&mut tour, "review");
        settle(&mut tour);
        tour.shot("review");
        tour.keys("escape");
        tour.wait_gone("review");
        tour.click("leave-design");
        tour.wait("new-template");
    }
}
