//! The person's own agent: the conversation with it, and everything that says how it works. What a tour changes it
//! changes back, since the workspace is used again.

use crate::support::{answers, call, go, script, stamp, start, tells, until};
use ows_ui::Language;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};

const SOON: Duration = Duration::from_millis(500);

/// Who the agent is, how it answers and what it keeps.
fn knows(look: &str, language: Language) {
    let Some(mut tour) = start("agent-knows", look, language) else {
        return;
    };
    let mark = stamp();
    let agent = || call("copilot.agent.get", json!({}));
    let before = agent();
    go(&mut tour, "agent/profile");
    tour.wait("save-agent");
    tour.shot("profile");
    tour.click("color teal");
    tour.click("random-face");
    tour.click("first-face");
    tour.click("color pink");
    tour.click("name");
    tour.keys("cmd-a");
    tour.write(&format!("Juno {}", &mark[4..]));
    tour.shot("profile-changed");
    tour.click("save-agent");
    until("the name is kept", || {
        agent()["name"] == format!("Juno {}", &mark[4..])
    });
    assert_eq!(agent()["face"]["color"], "#ec4899");
    let steps = call("identity.onboarding.get", json!({}));
    let steps = steps["completedSteps"].as_array().unwrap().clone();
    assert!(steps.contains(&json!("agent")), "it counts as set up");
    tour.pass(SOON);
    tour.shot("profile-saved");
    let back = json!({ "name": before["name"], "face": before["face"], "expectedVersion": agent()["version"] });
    call("copilot.agent.update", back);

    // How it answers, by the form and by a file.
    let own = || call("copilot.profile.read", json!({}))["profile"]["person"].clone();
    go(&mut tour, "agent/instructions");
    tour.wait("instructions");
    tour.shot("instructions");
    tour.click("instructions");
    tour.keys("cmd-a");
    tour.write(&format!("I lead the Acme project {mark}."));
    tour.shot("instructions-form");
    tour.click("save-instructions");
    until("the instructions are kept", || {
        own().to_string().contains(&mark)
    });
    tour.pass(SOON);
    let folder = std::env::temp_dir().join(format!("ows-agent-{mark}"));
    std::fs::create_dir_all(&folder).unwrap();
    let file: PathBuf = folder.join("agent.md");
    tour.answer([file.clone()]);
    tour.click("export-instructions");
    until("the file is written", || file.exists());
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains(&mark), "{written}");
    let other = format!("second {mark}");
    std::fs::write(&file, written.replace(&format!("project {mark}"), &other)).unwrap();
    tour.pass(SOON);
    tour.answer([file]);
    tour.click("import-instructions");
    until("the file is taken", || own().to_string().contains(&other));
    std::fs::remove_dir_all(folder).unwrap();
    tour.pass(SOON);
    tour.shot("instructions-imported");
    let none = json!({ "scope": "person", "items": { "instructions": null } });
    call("copilot.profile.update", none);

    // What it keeps.
    let notes = || call("copilot.memory.list", json!({})).to_string();
    let note = format!("My weekly report goes out on Fridays {mark}");
    go(&mut tour, "agent/memory");
    tour.wait("note");
    tour.click("note");
    tour.write(&note);
    tour.click("add-note");
    until("the note is kept", || notes().contains(&note));
    tour.wait("note 0");
    tour.shot("memory");
    // What is kept for a series of meetings stands on the same page.
    tour.click("places meeting_series");
    tour.pass(SOON);
    tour.shot("places");
    let kept = call("copilot.memory.list", json!({}));
    for kept in kept.as_array().unwrap() {
        if kept["text"] == note {
            call("copilot.memory.remove", json!({ "id": kept["id"] }));
        }
    }
    until("the note is gone", || !notes().contains(&note));
}

/// How it works: when, what it may do, which model and which apps.
fn works(look: &str, language: Language) {
    let Some(mut tour) = start("agent-works", look, language) else {
        return;
    };
    go(&mut tour, "agent/background");
    tour.wait("minutes");
    tour.shot("background");
    let wake = || call("copilot.wake.get", json!({}));
    let minutes = wake()["effectiveMinutes"].as_i64().unwrap() + 30;
    tour.click("minutes");
    tour.keys("cmd-a");
    tour.write(&minutes.to_string());
    tour.pass(SOON);
    tour.shot("cadence");
    tour.click("save-cadence");
    until("the minutes are kept", || wake()["ownMinutes"] == minutes);
    tour.wait("reset-cadence");
    tour.pass(SOON);
    tour.click("reset-cadence");
    until("the default is back", || {
        wake()["ownMinutes"] == Value::Null
    });
    tour.pass(SOON);

    go(&mut tour, "agent/permissions");
    tour.wait("answers *");
    tour.shot("permissions");
    let flows = || call("copilot.approvals.get", json!({}))["flows"].to_string();
    let every = flows().contains('*');
    tour.click("answers *");
    until("the rule is changed", || flows().contains('*') != every);
    tour.pass(SOON);
    tour.shot("answers");
    tour.click("answers *");
    until("the rule is back", || flows().contains('*') == every);
    tour.pass(SOON);

    go(&mut tour, "agent/voice");
    tour.wait("language");
    tour.shot("voice");
    let aloud = || call("copilot.speech.get", json!({}))["readAloud"] == true;
    let before = aloud();
    tour.bring("read-aloud");
    tour.click("read-aloud");
    until("the setting is kept", || aloud() != before);
    tour.pass(SOON);
    tour.click("read-aloud");
    until("the setting is back", || aloud() == before);

    go(&mut tour, "agent/apps");
    tour.wait("workspace-apps");
    assert!(!tour.sees("manage-connectors"));
    tour.shot("apps");
    go(&mut tour, "agent/models");
    tour.wait("model");
    tour.shot("models");
}

fn working_hours(look: &str, language: Language) {
    let Some(mut tour) = start("agent-hours", look, language) else {
        return;
    };
    let own = || {
        let calendars = call("calendar.businesscalendar.list", json!({}));
        calendars
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["owner"]["kind"] == "person")
            .cloned()
    };
    let before = own();
    go(&mut tour, "agent/background");
    tour.click("set-hours");
    tour.wait("working-day-7");
    tour.shot("edit");
    assert!(tour.sees("settings agent-background"));
    tour.click("working-day-7");
    tour.click("cancel-hours");
    tour.wait("set-hours");
    assert_eq!(own(), before);

    // A first calendar cannot be deleted. Only change a test calendar we can restore.
    if let Some(before) = before.filter(|_| std::env::var_os("OWS_TOUR_ALONE").is_some()) {
        tour.click("set-hours");
        tour.click("working-day-7");
        tour.bring("save-hours");
        tour.click("save-hours");
        tour.wait("set-hours");
        let after = own().unwrap();
        let rules = &before["rules"];
        call(
            "calendar.workinghours.save",
            json!({ "expectedVersion": after["version"], "rules": rules }),
        );
        assert_ne!(after["rules"]["workingDays"], rules["workingDays"]);
        assert_eq!(after["rules"]["exceptions"], rules["exceptions"]);
        assert_eq!(after["rules"]["hours"], rules["hours"]);
    }

    tour.click("settings agent-apps");
    tour.wait("workspace-apps");
    assert!(!tour.sees("manage-connectors"));
}

fn learns(look: &str, language: Language) {
    let Some(mut tour) = start("agent-learns", look, language) else {
        return;
    };
    let mark = stamp();
    let name = format!("Weekly status {mark}");
    let mine = || {
        let skills = call("copilot.skill.list", json!({}));
        let mut skills = skills.as_array().unwrap().iter();
        skills.find(|skill| skill["name"] == name).cloned()
    };
    go(&mut tour, "agent/skills");
    tour.wait("write-skill");
    tour.shot("skills");
    // The templates stand under the skills, by what they are for.
    tour.bring("customize project-summary");
    tour.shot("templates");
    tour.click("kind finance-legal");
    tour.wait_gone("customize project-summary");
    tour.click("kind all");
    tour.click("customize project-summary");
    tour.wait("line");
    tour.pass(SOON);
    tour.shot("customized");
    tour.click("leave-skill");
    tour.wait_gone("line");
    tour.click("write-skill");
    tour.wait("line");
    tour.click("name");
    tour.write(&name);
    tour.click("line");
    tour.write("When asked for a weekly status");
    tour.click("instructions");
    tour.write("Write three bullets: done, next, risks.");
    tour.shot("skill-form");
    tour.click("create-skill");
    until("the skill is made", || mine().is_some());
    assert_eq!(mine().unwrap()["state"], "off");
    tour.wait("save-skill");
    tour.pass(SOON);
    tour.shot("skill");
    // It is changed where it stands.
    tour.click("line");
    tour.keys("cmd-a");
    tour.write("When asked how the week went");
    tour.click("save-skill");
    until("the skill is changed", || {
        mine().unwrap()["description"] == "When asked how the week went"
    });
    let switch = format!("turn {name}");
    tour.click(&switch);
    until("the skill is on", || mine().unwrap()["state"] == "on");
    tour.pass(SOON);
    tour.shot("skill-on");
    // It goes to one person, then to everyone, and is taken back.
    tour.click("share-skill");
    tour.wait("people");
    tour.click("people");
    tour.write("Grace");
    tour.click("found Grace Hopper");
    tour.pass(SOON);
    tour.shot("share");
    tour.click("confirm");
    tour.wait_gone("confirm");
    tour.pass(SOON);
    let everyone = || {
        let skills = call("copilot.skill.list", json!({}));
        let mut skills = skills.as_array().unwrap().iter();
        skills.any(|skill| skill["name"] == name && skill["scope"] == "organization")
    };
    tour.click("publish-skill");
    tour.wait("confirm");
    tour.shot("publish");
    tour.click("confirm");
    until("everyone has the skill", everyone);
    tour.wait_gone("confirm");
    tour.pass(SOON);
    tour.shot("published");
    let skills = call("copilot.skill.list", json!({}));
    for skill in skills.as_array().unwrap() {
        if skill["name"] == name && skill["scope"] == "organization" {
            call("copilot.skill.unpublish", json!({ "id": skill["id"] }));
        }
    }
    let id = mine().unwrap()["id"].clone();
    call("copilot.skill.turnoff", json!({ "id": id }));
    // One comes in as a file.
    let file = std::env::temp_dir().join(format!("SKILL-{mark}.md"));
    let words = format!(
        "---\nname: Call notes {mark}\ndescription: When asked to sum up a call\n---\n\nList what was agreed.\n"
    );
    std::fs::write(&file, words).unwrap();
    tour.keys("escape");
    tour.answer([file.clone()]);
    tour.bring("import-skill");
    tour.click("import-skill");
    tour.wait("save-skill");
    tour.pass(SOON);
    tour.shot("imported");
    let listed = call("copilot.skill.list", json!({})).to_string();
    assert!(listed.contains(&format!("Call notes {mark}")));
    std::fs::remove_file(file).unwrap();
    // The agent drafts one, and nothing is made before the person says so.
    let draft = "---\nname: Supplier notes\ndescription: When asked to sum up a supplier call\n---\n\n\
                 List what was agreed, by whom and until when.";
    script(json!([{ "text": draft }]));
    tour.keys("escape");
    tour.click("describe-skill");
    tour.wait("words");
    tour.click("words");
    tour.write("Sum up a call with a supplier.");
    tour.click("draft-skill");
    tour.wait("line");
    tour.pass(SOON);
    tour.shot("drafted");
    tour.click("leave-skill");
    tour.wait_gone("line");
}

fn talks(look: &str, language: Language) {
    let Some(mut tour) = start("agent-talks", look, language) else {
        return;
    };
    let mark = stamp();
    go(&mut tour, "agent/talk");
    tour.wait("highlights");
    tour.pass(SOON);
    tour.shot("notices");
    let said = json!({ "text": "The offer to Acme is due on Friday. I drafted it and left it for you to look at." });
    answers(&mark, [said]);
    tour.click("field");
    tour.write(&format!("What is next for Acme? {mark}"));
    tour.keys("enter");
    tour.pass(Duration::from_secs(3));
    tour.shot("talk");
    let set = || {
        let read = call("copilot.agent.conversation.get", json!({}));
        read["highlightPreferences"]["sources"].to_string()
    };
    let before = set();
    tour.click("highlights");
    tour.wait("minutes");
    tour.shot("highlights");
    tour.keys("escape");
    tour.wait_gone("minutes");
    assert_eq!(set(), before, "nothing is set by looking");
}

/// The history with one's agent is removed, and the conversation begins anew.
fn forgets(look: &str, language: Language) {
    let Some(mut tour) = start("agent-forgets", look, language) else {
        return;
    };
    let mark = stamp();
    let told = || {
        let read = call("copilot.agent.conversation.get", json!({}));
        let turns = call("copilot.session.read", json!({ "id": read["session"] }));
        turns["turns"].as_array().map_or(0, Vec::len)
    };
    go(&mut tour, "agent/talk");
    tour.wait("composer");
    tour.pass(SOON);
    tour.click("remove-history");
    tour.wait("confirm");
    tour.shot("asks");
    tour.keys("escape");
    tour.wait_gone("confirm");
    tour.pass(SOON);
    tour.click("remove-history");
    tour.wait("confirm");
    tour.click("confirm");
    until("the history is gone", || told() == 0);
    tour.wait("hello");
    tour.pass(SOON);
    tour.shot("anew");
    answers(&mark, [json!({ "text": "Good morning." })]);
    tour.click("field");
    tour.write(&format!("Are you there? {mark}"));
    tour.keys("enter");
    tour.wait("copy-answer");
    tour.shot("again");
    assert_eq!(told(), 1, "the conversation goes on");
}

/// The agent tells no more of a project that has ended.
fn end(project: &Value) {
    let gone = json!({ "projectId": project["id"], "state": "cancelled" });
    call("projects.project.update", gone);
}

/// What the agent told of its own accord, and what the person prepares from it.
fn follows(look: &str, language: Language) {
    let Some(mut tour) = start("agent-follows", look, language) else {
        return;
    };
    let mark = stamp();
    let (title, late) = (format!("Supplier {mark}"), format!("Confirm {mark}"));
    let project = call("projects.project.create", json!({ "title": title }));
    // Late wherever the workspace counts its days.
    let late_since = jiff::ZonedDateTime::now().date();
    let late_since = late_since.yesterday().unwrap().yesterday().unwrap();
    let task =
        json!({ "list": project["scheduleId"], "title": late, "due": late_since.to_string() });
    call("todos.item.create", task);
    tells("the agent tells of the project", || {
        let read = call("copilot.agent.conversation.get", json!({}));
        read["notices"].to_string().contains(&title)
    });
    go(&mut tour, "agent/talk");
    // The model behind the agent says which steps come next; all of them are behind the dots.
    let steps = format!("steps {title}");
    tour.bring(&steps);
    tour.pass(SOON);
    tour.shot("notice");
    // A notification leads to what it was about, and that alone.
    let read = call("copilot.agent.conversation.get", json!({}));
    let told = read["notices"].as_array().unwrap().iter();
    let told = told.flat_map(|notice| {
        let projects = notice["projects"].as_array().into_iter().flatten();
        projects.map(|project| (notice["id"].clone(), project.clone()))
    });
    let told: Vec<_> = told.collect();
    let (id, one) = told.iter().rfind(|(_, one)| one["title"] == title).unwrap();
    let reference = one["reminder"].as_str().or(id.as_str()).unwrap();
    go(&mut tour, &format!("agent/talk?notice={reference}"));
    tour.wait(&steps);
    tour.bring("history");
    tour.pass(SOON);
    tour.shot("reminder");
    go(&mut tour, "agent/talk?notice=gone");
    tour.wait("caught-up");
    tour.pass(SOON);
    tour.shot("caught-up");
    tour.click("history");
    tour.wait_gone("caught-up");
    let report = format!("next report {title}");
    tour.bring(&steps);
    if tour.sees(&report) {
        tour.click(&report);
    } else {
        tour.click(&steps);
        tour.wait("step report");
        tour.click("step report");
    }
    tour.wait("confirm");
    tour.shot("report");
    tour.click("confirm");
    let files = || {
        let found = call("drive.file.search", json!({ "query": mark }));
        found["files"].as_array().cloned().unwrap_or_default()
    };
    until("the report is written", || !files().is_empty());
    tour.wait_gone("confirm");
    // What came of it is shown where the person stands.
    tour.wait(&format!("output {}", files()[0]["name"].as_str().unwrap()));
    tour.pass(SOON);
    tour.shot("made");
    tour.keys("escape");
    let done = format!("done report {title}");
    if tour.sees(&done) {
        tour.bring(&done);
        tour.pass(SOON);
        tour.shot("done");
    }

    go(&mut tour, "agent/talk");
    tour.bring(&steps);
    // The field takes the focus once all is read, which would close the menu.
    tour.pass(SOON);
    tour.click(&steps);
    tour.wait("step flow");
    tour.shot("steps");
    tour.click("step flow");
    tour.wait("confirm");
    tour.pass(SOON);
    tour.shot("flow");
    tour.click("confirm");
    let flows = || {
        let list = call("copilot.schedule.list", json!({}));
        let flows = list["actions"].as_array().unwrap().iter();
        let mine = flows.filter(|flow| flow["name"].as_str().unwrap().contains(&mark));
        mine.cloned().collect::<Vec<_>>()
    };
    until("the flow is kept", || !flows().is_empty());
    assert_eq!(flows()[0]["enabled"], false, "a new flow stays off");
    for file in files() {
        call("drive.file.trash", json!({ "id": file["id"] }));
    }
    for flow in flows() {
        call("automation.flow.delete", json!({ "id": flow["id"] }));
    }
    end(&project);
}

/// What the agent proposes when more than one project needs the person: times, a table, slides, and a question.
fn proposes(look: &str, language: Language) {
    let Some(mut tour) = start("agent-proposes", look, language) else {
        return;
    };
    let mark = stamp();
    let today = jiff::ZonedDateTime::now().date();
    let (due, late) = (
        today.tomorrow().unwrap(),
        today.yesterday().unwrap().yesterday().unwrap(),
    );
    let (due, late) = (due.to_string(), late.to_string());
    let names = ["Line", "Hall"].map(|name| format!("{name} {mark}"));
    let mut projects = vec![];
    for name in &names {
        let project = json!({ "title": name, "deadlineAt": due });
        let project = call("projects.project.create", project);
        let task = format!("Order parts for {name}");
        let task = json!({ "list": project["scheduleId"], "title": task, "due": late });
        call("todos.item.create", task);
        projects.push(project);
    }
    let read = || call("copilot.agent.conversation.get", json!({}));
    tells("the agent tells of both", || {
        let told = read()["notices"].to_string();
        names.iter().all(|name| told.contains(name))
    });
    go(&mut tour, "agent/talk");
    // Where the agent decided on steps for one of the projects, they stand in the place of the drafts.
    let mut projects_told = read()["notices"].as_array().unwrap().clone();
    projects_told.retain(|notice| notice["projects"].is_array());
    let projects_told = projects_told
        .iter()
        .flat_map(|one| one["projects"].as_array().unwrap());
    let decided = projects_told.into_iter().any(|one| one["steps"].is_array());
    let table = (!decided).then(|| {
        tour.bring("look at tracker");
        tour.pass(SOON);
        tour.shot("proposed");
        tour.click("look at tracker");
        tour.wait("confirm");
        tour.shot("tracker");
        let files = |kind: &str| {
            let files = call("drive.file.list", json!({}));
            let made = files.as_array().unwrap().iter();
            let made = made.filter(|file| file["kind"] == kind);
            made.map(|file| file["id"].clone()).collect::<Vec<_>>()
        };
        let before = files("sheet");
        tour.click("confirm");
        // The client asks first whether the draft still holds, so it has to go on meanwhile.
        tour.until("the table is made", |_| {
            (files("sheet").len() > before.len()).then_some(())
        });
        let table = files("sheet");
        let table = table.iter().find(|id| !before.contains(id)).unwrap();
        tour.wait_gone("confirm");
        go(&mut tour, "agent/talk");
        tour.bring("look at briefing");
        // The table that was made appears beside it and moves the card.
        tour.pass(SOON);
        tour.click("look at briefing");
        tour.wait("confirm");
        tour.shot("briefing");
        tour.keys("escape");
        tour.wait_gone("confirm");
        table.clone()
    });

    // The first few times are shown, in the order of their names.
    let task = format!("schedule Order parts for {}", names[1]);
    // What was told of meanwhile lies over the times for a few seconds, for as long as the pointer is not on it.
    tour.hover("field");
    tour.pass(Duration::from_secs(6));
    tour.bring(&task);
    tour.click(&task);
    let planned = || {
        let items = call(
            "todos.item.list",
            json!({ "list": projects[1]["scheduleId"] }),
        );
        items["items"][0]["planned"].is_object()
    };
    tour.until("the task has its time", |_| planned().then_some(()));
    tour.pass(SOON);
    tour.shot("scheduled");
    // The question is written, and asked by nobody but the person.
    tour.bring("compare");
    tour.click("compare");
    tour.pass(SOON);
    tour.shot("question");
    // What else the person has under way is left out, for the stand-in's answer holds for these two alone.
    for other in tour.names() {
        if other.starts_with("leave-out ") && !names.iter().any(|name| other.ends_with(name)) {
            tour.click(&other);
            tour.wait_gone(&other);
        }
    }
    // The conversation stays with the projects until the person leaves them.
    answers(
        &mark,
        [json!({ "text": "Start with the line: its parts are late." })],
    );
    tour.keys("enter");
    tour.wait("leave-projects");
    until("the answer is there", || {
        let kept = json!({ "id": read()["session"] });
        let kept = call("copilot.session.read", kept);
        kept.to_string().contains("its parts are late")
    });
    tour.pass(SOON);
    tour.shot("stays");
    tour.click("leave-projects");
    tour.wait_gone("leave-projects");
    tour.pass(SOON);
    tour.shot("left");
    if let Some(table) = table {
        call("drive.file.trash", json!({ "id": table }));
    }
    for project in projects {
        end(&project);
    }
}

macro_rules! looks {
    ($($name:ident: $tour:ident;)*) => {$(
        mod $name {
            use super::*;
            #[test]
            #[ignore = "needs a workspace, a model stand-in and a screen"]
            fn light_in_chinese() {
                $tour("clear:light", Language::Chinese);
            }
            #[test]
            #[ignore = "needs a workspace, a model stand-in and a screen"]
            fn dark_in_english() {
                $tour("slack.emerald:dark", Language::English);
            }
        }
    )*};
}
looks! {
    own_knows: knows;
    own_works: works;
    own_hours: working_hours;
    own_learns: learns;
    own_talks: talks;
    own_forgets: forgets;
    own_follows: follows;
    own_proposes: proposes;
}
