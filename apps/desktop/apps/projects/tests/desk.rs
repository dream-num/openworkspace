//! Projects' widget of the Workbench's desk, in every size, on a real workspace. See `apps/desktop/AGENTS.md`.

use jiff::{ToSpan, ZonedDateTime};
use ows_client::{Address, Api, Client};
use ows_projects::entry;
use ows_shell::testing::desk;
use ows_ui::{Answer, Language, desk::Size, tour::Tour};
use serde_json::{Value, json};
use std::time::Duration;

const ID: &str = "projects.progress";
const SIZES: [(&str, Size); 4] = [
    (ID, Size::Icon),
    (ID, Size::Small),
    (ID, Size::Medium),
    (ID, Size::Xlarge),
];
const LOOKS: [(&str, &str, Language); 2] = [
    ("light", "clear:light", Language::English),
    ("dark", "clear:dark", Language::Chinese),
];

/// Calls the workspace as the walk's person, to make what it needs or to see what it did.
fn call(id: &str, input: &Value) -> Value {
    ask(id, input).unwrap_or_else(|error| panic!("{id}: {error:?}"))
}
fn ask(id: &str, input: &Value) -> Answer<Value> {
    let (address, cookie) = Tour::at().expect("a workspace that runs");
    let address = Address::parse(&address).expect("an address");
    let api = Api::with_cookie(&Client::default(), address.unencrypted(), &cookie, "en-US");
    api.call_value(id, input)
}

/// A project of the walk alone, which is gone when the walk is over, however that ends.
struct Own(String);
impl Own {
    /// One milestone is late, one is in nine days and one in forty.
    /// It is there before the desk is opened: those that are shown first keep their places.
    fn new() -> Option<Self> {
        Tour::at()?;
        let today = ZonedDateTime::now().date();
        let mark = |id: &str, title: &str, days: i64| {
            let date = today.saturating_add(days.days()).to_string();
            json!({ "id": id, "title": title, "date": date, "done": false, "taskIds": [] })
        };
        let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let title = format!("Quay {}", now.as_millis() % 1_000_000);
        let made = call("projects.project.create", &json!({ "title": title }));
        let own = Self(made["id"].as_str().expect("a project").to_owned());
        let plan = json!({ "dependencies": [], "milestones": [
            mark("scope", "Scope agreed", -2),
            mark("trial", "Customer trial", 9),
            mark("live", "Go live", 40),
        ] });
        let input = json!({
            "projectId": own.0, "plan": plan, "expectedVersion": made["version"],
        });
        call("projects.project.update", &input);
        Some(own)
    }
    fn read(&self) -> Value {
        call("projects.project.get", &json!({ "projectId": self.0 }))
    }
    /// A milestone as the workspace has it.
    fn mark(&self, id: &str) -> (String, bool) {
        let goal = self.read();
        let marks = goal["plan"]["milestones"].as_array().expect("milestones");
        let mark = marks.iter().find(|mark| mark["id"] == id).expect("it");
        let date = mark["date"].as_str().unwrap_or_default().to_owned();
        (date, mark["done"] == true)
    }
    fn becomes(&self, tour: &mut Tour, id: &str, wanted: &(String, bool)) {
        for _ in 0..40 {
            if self.mark(id) == *wanted {
                return;
            }
            tour.pass(Duration::from_millis(150));
        }
        panic!("{id} is {:?} and not {wanted:?}", self.mark(id));
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        // The walk may be ending with a failure already, so this one only tells of its own.
        let gone =
            ask("projects.project.archive", &json!({ "projectId": self.0 })).and_then(|goal| {
                let input = json!({ "projectId": self.0, "expectedVersion": goal["version"] });
                ask("projects.project.remove", &input)
            });
        if let Err(error) = gone {
            eprintln!("the project {} is still there: {error:?}", self.0);
        }
    }
}

/// How the widget looks at the three widths a desk has.
#[test]
#[ignore = "needs a workspace that runs"]
fn looks() {
    for (name, look, language) in LOOKS {
        for width in [1160., 800., 366.] {
            let name = format!("{name}-{width}");
            let Some(mut tour) = desk(&name, look, language, width, vec![entry()], &SIZES) else {
                return;
            };
            tour.wait("projects.progress medium");
            tour.wait("project-icon");
            tour.pass(Duration::from_secs(2));
            tour.shot("widgets");
        }
    }
}

/// A milestone is reached with its check and on its line, moved there, and all of it taken back.
#[test]
#[ignore = "needs a workspace that runs"]
fn keeps_a_plan() {
    for (name, look, language) in LOOKS {
        let Some(own) = Own::new() else {
            return;
        };
        let sizes = [(ID, Size::Xlarge)];
        let name = format!("plan-{name}");
        let Some(mut tour) = desk(&name, look, language, 1160., vec![entry()], &sizes) else {
            return;
        };
        let before = |id: &str| own.mark(id);
        let (scope, trial) = (before("scope"), before("trial"));

        // One of its milestones is late, so it comes first.
        tour.wait("milestone-0-0");
        tour.pass(Duration::from_secs(1));
        tour.shot("own");
        tour.hover("next-0");
        tour.shot("underlined");

        tour.click("reach-0");
        own.becomes(&mut tour, "scope", &(scope.0.clone(), true));
        tour.wait_gone("milestone-0-0");
        tour.shot("reached");
        tour.click("toast-action");
        own.becomes(&mut tour, "scope", &scope);
        tour.wait("milestone-0-0");

        tour.hover("milestone-0-1");
        tour.shot("grown");
        tour.click("milestone-0-1");
        tour.wait("milestone-move");
        tour.pass(Duration::from_millis(300));
        tour.shot("card");
        tour.click("milestone-day");
        tour.pass(Duration::from_millis(400));
        tour.shot("days");
        let field = tour.wait("milestone-day");
        tour.click_at(gpui::point(
            field.left() + gpui::px(83.),
            // There is no room for the calendar below, so it opens upwards.
            field.top() - gpui::px(86.),
        ));
        tour.pass(Duration::from_millis(400));
        tour.shot("chosen");
        tour.click("milestone-move");
        tour.wait_gone("milestone-move");
        let moved = own.mark("trial");
        assert!(moved.0 != trial.0 && !moved.1, "it moved: {moved:?}");
        tour.pass(Duration::from_millis(400));
        tour.shot("moved");
        tour.click("toast-action");
        own.becomes(&mut tour, "trial", &trial);

        tour.pass(Duration::from_millis(400));
        tour.click("milestone-0-1");
        tour.wait("milestone-reached");
        tour.click("milestone-reached");
        tour.wait_gone("milestone-reached");
        own.becomes(&mut tour, "trial", &(trial.0.clone(), true));
        tour.shot("trial reached");
        tour.click("toast-action");
        own.becomes(&mut tour, "trial", &trial);
    }
}

/// Its words lead to the project, and to its plan.
#[test]
#[ignore = "needs a workspace that runs"]
fn leads_to_a_project() {
    let sizes = [(ID, Size::Medium)];
    for link in ["project-0", "next-0"] {
        let Some(own) = Own::new() else {
            return;
        };
        let (look, language) = ("clear:light", Language::English);
        let Some(mut tour) = desk(link, look, language, 1160., vec![entry()], &sizes) else {
            return;
        };
        tour.wait("reach-0");
        tour.pass(Duration::from_secs(1));
        tour.shot("widget");
        tour.click(link);
        tour.wait_gone("projects.progress medium");
        let at = tour.update(|_, cx| ows_ui::Workspace::at(cx));
        let at = at.expect("a place").to_string();
        assert!(at.contains(&own.0), "{at}");
        assert_eq!(at.contains("section=progress"), link == "next-0", "{at}");
        tour.pass(Duration::from_secs(2));
        tour.shot("opened");
    }
}
