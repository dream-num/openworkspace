//! Shared drives, their members and settings, and publishing.

use super::*;
use ows_client::testing::Relay;
use ows_shell::testing::tour_at;

/// A shared drive from its making to its trash: members, settings, rules, a file published into it, and asking for it.
/// It changes the rules of an organization's drive, so it is walked in a workspace of its own.
fn shared_drive(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-shared", look, language) else {
        return;
    };
    let (other, mark) = (Person::other(), mark());
    let name = other.name();
    tour.click("new");
    tour.click("new-drive");
    tour.wait("name");
    tour.shot("new");
    tour.write(&mark);
    tour.click("confirm");
    tour.wait(&format!("drive {mark}"));
    tour.wait("empty");
    tour.shot("empty");
    tour.click("place shared-drives");
    let line = format!("file {mark}");
    tour.wait(&line);
    tour.click("name-drives");
    tour.write("nobody has this one");
    tour.wait_gone(&line);
    tour.keys("secondary-a");
    tour.write(&mark);
    tour.wait(&line);
    tour.shot("named");
    choose(&mut tour, &mark);
    tour.click("do info");
    tour.wait("close-details");
    tour.pass(Duration::from_millis(500));
    tour.shot("details");
    tour.click("close-details");
    tour.click("do manage");
    tour.wait("new-member");
    tour.pass(Duration::from_millis(500));
    tour.click("new-member");
    tour.pass(Duration::from_millis(300));
    tour.shot("choosing");
    let id = other.id();
    tour.click(&format!("choose {id}"));
    tour.click("new-member-role");
    tour.click("choose contributor");
    tour.click("add-member");
    let role = format!("role {name}");
    tour.wait(&role);
    tour.shot("members");
    let theirs = other.file(&mark).expect("the drive is theirs too");
    // Whoever contributes to a drive edits what is in it.
    assert_eq!(theirs["role"], "editor");
    tour.click(&role);
    tour.click("choose viewer");
    tour.until("the second person only reads", |_| {
        (other.file(&mark).unwrap()["role"] == "viewer").then_some(())
    });
    tour.click("drive-settings");
    tour.wait("owner-department");
    tour.pass(Duration::from_millis(500));
    tour.shot("settings");
    tour.click("allowViewerCopies");
    tour.pass(Duration::from_millis(600));
    tour.scroll("panel", 900.);
    tour.pass(Duration::from_millis(300));
    tour.shot("rules");
    tour.click("publish-enabled");
    tour.wait("publish-source");
    tour.scroll("panel", 900.);
    tour.pass(Duration::from_millis(300));
    tour.shot("publishing");
    tour.click("save-rules");
    tour.pass(Duration::from_millis(800));
    tour.scroll("save-rules", 900.);
    tour.pass(Duration::from_millis(300));
    tour.shot("saved");
    let id = theirs["id"].as_str().unwrap();
    let rules = Person::me().call("drive.drive.governance.get", json!({ "id": id }));
    assert_eq!(rules["governance"]["publishApproval"]["enabled"], true);
    tour.click("done");
    tour.wait_gone("done");
    tour.pass(Duration::from_millis(500));
    // A file of the person's own is sent to be published there. It lies in a folder of the walk's: among the person's
    // files, what is dropped may meet a folder of theirs.
    folder(&mut tour, &mark);
    let file = format!("{mark}.txt");
    send(&mut tour, &file, "to be published");
    tour.right_click(&format!("file {file}"));
    tour.wait("rename");
    tour.open_level("publish");
    tour.click("publish");
    tour.wait("target");
    tour.pass(Duration::from_millis(500));
    tour.click("note");
    tour.write("The final text");
    tour.shot("publish");
    tour.click("send");
    tour.wait("see-request");
    tour.shot("published");
    tour.click("done");
    clean(&mut tour, &mark);
    tour.click("place shared-drives");
    choose(&mut tour, &mark);
    tour.click("do trash");
    tour.wait_gone(&line);
    tour.shot("trashed");
}

#[test]
#[ignore = "walks through a running workspace"]
fn shared_drive_in_english() {
    shared_drive("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn shared_drive_in_chinese() {
    shared_drive("slack.plum:dark", Language::Chinese);
}

/// A word of the client in the language it is walked in: a choice is found by what it says.
fn word(tour: &mut Tour, id: &str) -> String {
    tour.update(|_, cx| ows_ui::Words::text(cx, id).to_string())
}
/// Opens a choice of the dialog and takes the one that says this.
fn take(tour: &mut Tour, field: &str, says: &str) {
    tour.click(field);
    tour.wait(&format!("choose {says}"));
    tour.click(&format!("choose {says}"));
}

/// The dialog of a new shared drive with all that it can ask for, and who has a drive where drives are listed. The
/// departments and drives are the walk's own, and gone at its end.
fn new_drives(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-new-shared", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    let department = |name: &str, under: Option<&str>| {
        let mut input = json!({ "name": format!("{name} {mark}") });
        if let Some(under) = under {
            input["parentId"] = json!(under);
        }
        let made = me.call("organization.department.create", input);
        made["id"].as_str().unwrap().to_owned()
    };
    let sales = department("Sales", None);
    let north = department("North", Some(&sales));
    let closed = department("Closed", None);
    let path = |name: &str| format!("Sales {mark} \u{203a} {name} {mark}");
    let audience = |tour: &mut Tour, kind: &str| {
        word(
            tour,
            &format!("drive.teamDrives.governance.audience.{kind}"),
        )
    };
    let (members, departments) = (
        audience(&mut tour, "members"),
        audience(&mut tour, "departments"),
    );

    tour.resize(1440., 900.);
    tour.click("place shared-drives");
    tour.click("create-drive");
    tour.wait("name");
    // It waits for a name.
    tour.click("confirm");
    tour.pass(Duration::from_millis(300));
    tour.wait("name");
    tour.shot("new");
    tour.click("cancel");
    tour.wait_gone("name");

    // One that a department has from the beginning.
    tour.click("create-drive");
    tour.wait("name");
    let drive = format!("Playbook {mark}");
    tour.write(&drive);
    take(&mut tour, "audience", &departments);
    tour.wait("department");
    tour.pass(Duration::from_millis(300));
    tour.shot("of-a-department");
    tour.click("department");
    tour.pass(Duration::from_millis(300));
    tour.shot("departments");
    tour.click(&format!("choose {}", path("North")));
    let contributes = word(&mut tour, "drive.role.contributor");
    take(&mut tour, "audience-role", &contributes);
    tour.pass(Duration::from_millis(300));
    tour.shot("written");
    tour.click("confirm");
    tour.wait(&format!("drive {drive}"));
    tour.wait("drive-people");
    tour.pass(Duration::from_millis(500));
    tour.shot("made");
    let made = me.file(&drive).expect("the drive is there");
    let id = made["id"].as_str().unwrap().to_owned();
    let known = me.call("drive.drive.get", json!({ "id": id }));
    let rules = &known["governance"];
    assert_eq!(rules["defaultAudience"], "departments");
    assert_eq!(rules["defaultAudienceRole"], "contributor");
    assert_eq!(rules["ownerDepartmentId"], json!(north));
    assert_eq!(rules["defaultDepartmentIds"], json!([north]));
    assert_eq!(known["settings"]["creatorsManage"], false);

    // Its rules name the department as the dialog did, with the one over it.
    tour.click("manage-members");
    tour.wait("drive-settings");
    tour.click("drive-settings");
    tour.wait("owner-department");
    tour.scroll("panel", 420.);
    tour.pass(Duration::from_millis(300));
    tour.shot("its-rules");
    tour.scroll("panel", 2000.);
    tour.pass(Duration::from_millis(300));
    tour.click("done");
    tour.wait_gone("done");

    // The department is closed while the dialog is open: the drive is made, and its rules are refused.
    tour.click("place shared-drives");
    tour.click("create-drive");
    tour.wait("name");
    let kept = format!("Handbook {mark}");
    tour.write(&kept);
    take(&mut tour, "audience", &departments);
    take(&mut tour, "department", &format!("Closed {mark}"));
    me.call("organization.department.archive", json!({ "id": closed }));
    tour.click("confirm");
    tour.wait("problem");
    tour.pass(Duration::from_millis(300));
    tour.shot("only-made");
    take(&mut tour, "audience", &members);
    tour.click("confirm");
    tour.wait(&format!("drive {kept}"));
    let files: Vec<Value> = me.0.get("/workspace-api/files").unwrap();
    let handbooks: Vec<_> = files.iter().filter(|file| file["name"] == *kept).collect();
    assert_eq!(handbooks.len(), 1, "it is not made twice");
    let kept_id = handbooks[0]["id"].as_str().unwrap().to_owned();

    // Who has them, in lines and as cards.
    tour.click("place shared-drives");
    tour.wait(&format!("file {drive}"));
    tour.pass(Duration::from_millis(500));
    tour.shot("one-layout");
    tour.click("layout");
    tour.pass(Duration::from_millis(500));
    tour.shot("other-layout");
    let says = |name: &str, who: &str| format!("members of {name}: {who}");
    if !tour.sees(&says(&kept, &members)) {
        tour.click("layout");
    }
    tour.bring(&says(&kept, &members));
    // Another person changes who has it, and it says so at once.
    let version = me.call("drive.drive.get", json!({ "id": id }))["settingsVersion"].clone();
    let rules = json!({ "defaultAudience": "members" });
    let input = json!({ "id": id, "expectedVersion": version, "governance": rules });
    me.call("drive.drive.governance.update", input);
    tour.wait(&says(&drive, &members));
    tour.resize(700., 800.);
    tour.pass(Duration::from_millis(500));
    tour.shot("narrow");
    tour.click("create-drive");
    tour.wait("name");
    take(&mut tour, "audience", &departments);
    tour.wait("department");
    tour.pass(Duration::from_millis(300));
    tour.shot("narrow-new");
    tour.click("cancel");
    tour.wait_gone("name");
    tour.click("layout");
    tour.pass(Duration::from_millis(300));
    tour.shot("narrow-lines");
    tour.click(&format!("file {drive}"));
    tour.wait("drive-people");
    tour.pass(Duration::from_millis(500));
    tour.shot("narrow-made");

    me.destroy(&id);
    me.destroy(&kept_id);
    me.call("organization.department.archive", json!({ "id": north }));
    me.call("organization.department.archive", json!({ "id": sales }));
}

#[test]
#[ignore = "walks through a running workspace"]
fn new_drives_in_english() {
    new_drives("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn new_drives_in_chinese() {
    new_drives("slack:dark", Language::Chinese);
}

/// The same dialog while the workspace does not answer: it says why, and works once the workspace is back.
fn new_drive_unanswered(look: &str, language: Language) {
    let Some((address, cookie)) = Tour::at() else {
        return;
    };
    let relay = Relay::to(address.strip_prefix("http://").expect("without encryption"));
    let by_relay = relay.address.to_string();
    let (name, entries) = ("drive-new-unanswered", vec![ows_drive::entry(), stand_in()]);
    let size = (1440., 900.);
    let mut tour = tour_at(&by_relay, &cookie, name, look, language, size, entries);
    let mark = mark();
    tour.wait("place files");
    // The departments are not read before they are asked for, so that the client has none kept.
    tour.click("place files");
    tour.click("new");
    tour.wait("new-drive");
    tour.click("new-drive");
    tour.wait("name");
    tour.write(&mark);
    let departments = "drive.teamDrives.governance.audience.departments";
    let departments = word(&mut tour, departments);
    let none = word(&mut tour, "drive.teamDrives.governance.audience.none");
    relay.cut();
    tour.wait("offline");
    take(&mut tour, "audience", &departments);
    tour.wait("departments-unread");
    tour.shot("departments");
    // Without a department it could be made, if somebody answered.
    take(&mut tour, "audience", &none);
    tour.click("confirm");
    tour.wait("problem");
    tour.shot("not-made");
    relay.mend();
    // Asked for again, they are read again.
    tour.wait_gone("offline");
    assert!(Person::me().file(&mark).is_none());
    take(&mut tour, "audience", &departments);
    tour.wait("department");
    take(&mut tour, "audience", &none);
    tour.click("confirm");
    tour.wait(&format!("drive {mark}"));
    let id = Person::me().file(&mark).expect("it is made")["id"].clone();
    Person::me().destroy(id.as_str().unwrap());
}

#[test]
#[ignore = "walks through a running workspace"]
fn new_drive_unanswered_in_english() {
    new_drive_unanswered("clear:dark", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn new_drive_unanswered_in_chinese() {
    new_drive_unanswered("slack:light", Language::Chinese);
}
