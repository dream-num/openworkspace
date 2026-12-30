//! What comes from another tool: files, a folder and an archive, looked through first and then imported while the person
//! does something else.

use super::*;

const SETTLE: Duration = Duration::from_millis(900);

/// An archive of files as they are, without compression.
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let sum = |bytes: &[u8]| {
        !bytes.iter().fold(u32::MAX, |sum, byte| {
            (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
                (sum >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(sum & 1))
            })
        })
    };
    let (mut out, mut list) = (vec![], vec![]);
    for (name, words) in files {
        let at = out.len() as u32;
        let size = (words.len() as u32).to_le_bytes();
        // Version 2.0, a name in UTF-8, no compression, and the first day there is.
        let mut about = vec![20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0];
        about.extend(sum(words.as_bytes()).to_le_bytes());
        about.extend(size);
        about.extend(size);
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&about);
        out.extend(name.as_bytes());
        out.extend(words.as_bytes());
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&about);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let count = (files.len() as u16).to_le_bytes();
    let at = (out.len() as u32).to_le_bytes();
    let size = (list.len() as u32).to_le_bytes();
    out.extend(list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([count, count].concat());
    out.extend(size);
    out.extend(at);
    out.extend([0, 0]);
    out
}

fn event(mark: &str) -> String {
    let id = mark.replace(' ', "-");
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//tour//EN\r\nBEGIN:VEVENT\r\nUID:{id}@example.com\r\n\
         DTSTAMP:20270104T090000Z\r\nDTSTART:20270104T090000Z\r\nDTEND:20270104T093000Z\r\n\
         SUMMARY:{mark}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}
fn contact(mark: &str) -> String {
    let id = mark.replace(' ', "-").to_lowercase();
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{mark}\r\nEMAIL:{id}@example.com\r\nEND:VCARD\r\n")
}

/// The dialog, from the button for what is new.
fn open_import(tour: &mut Tour) {
    tour.click("new");
    tour.wait("new-folder");
    tour.bring("import");
    tour.pass(SETTLE);
    tour.click("import");
    tour.wait("import-dialog");
}
/// Writes the folder's name and has what was chosen looked through.
fn look_through(tour: &mut Tour, folder: &str) {
    tour.wait("import-chosen");
    tour.click("import-folder");
    tour.keys("secondary-a");
    tour.write(folder);
    tour.click("import-preview");
    tour.wait("import is preview");
    tour.pass(SETTLE);
}

/// The imports of the person whose folder has this mark in its name.
fn imports(me: &Person, mark: &str) -> Vec<Value> {
    let all = me.call("admin.import.list", json!({ "limit": 50 }));
    let all = all.as_array().unwrap().iter();
    let ours = all.filter(|job| {
        job["destinationFolderName"]
            .as_str()
            .is_some_and(|name| name.starts_with(mark))
    });
    ours.map(|job| me.call("admin.import.get", json!({ "id": job["id"] })))
        .collect()
}
/// Whether a thing of an import is a file of theirs. Others may have the same name.
fn has_come(me: &Person, job: &Value, path: &str) -> bool {
    let mut items = job["items"].as_array().unwrap().iter();
    let item = items.find(|item| item["sourcePath"] == path).unwrap();
    let files: Vec<Value> = me.0.get("/workspace-api/files").unwrap();
    let name = path.rsplit('/').next().unwrap();
    let mut files = files.iter();
    files.any(|file| file["id"] == item["createdId"] && file["name"] == name)
}
/// Takes away everything they made. The imports themselves stay in the list, as they do for everyone.
fn take_back(me: &Person, mark: &str) {
    for job in imports(me, mark) {
        for item in job["items"].as_array().unwrap() {
            let Some(made) = item["createdId"].as_str() else {
                continue;
            };
            match item["targetApp"].as_str().unwrap() {
                "calendar" => {
                    me.call("calendar.event.delete", json!({ "event": made }));
                }
                "contacts" => {
                    let held = |found: &Value| json!([{ "id": made, "version": found["version"] }]);
                    let found = me.call("contacts.contact.get", json!({ "id": made }));
                    me.call(
                        "contacts.contact.trash",
                        json!({ "contacts": held(&found) }),
                    );
                    let trash = me.call("contacts.trash.list", json!({}));
                    let mut trash = trash.as_array().unwrap().iter();
                    let found = trash.find(|one| one["contact"]["id"] == made).unwrap();
                    let input = json!({ "contacts": held(&found["contact"]), "action": "purge" });
                    me.call("contacts.trash.change", input);
                }
                _ => {}
            }
        }
        // The folder takes along what is in it.
        let name = job["destinationFolderName"].as_str().unwrap();
        if let Some(folder) = me.file(name) {
            me.destroy(folder["id"].as_str().unwrap());
        }
    }
}

/// Files and a folder become files, an event and a contact, while the person goes on with something else.
fn loose(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-import-files", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    let here = local(
        &mark,
        &[
            ("plan.txt", "The plan"),
            ("team.ics", &event(&mark)),
            ("people.vcf", &contact(&mark)),
            ("install.sh", "echo no"),
            ("Trip/route.md", "# Route"),
            (
                "Trip/Pictures/map.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            ),
        ],
    );
    let large = here.join("film.mp4");
    let film = std::fs::File::create(&large).unwrap();
    film.set_len(33 * 1024 * 1024).unwrap();

    open_import(&mut tour);
    tour.pass(SETTLE);
    tour.shot("begins");
    // What the workspace would not take is said before it is sent.
    tour.answer([large]);
    tour.click("import-files");
    tour.wait("problem");
    tour.pass(SETTLE);
    tour.shot("too-large");
    tour.click("import-preview");
    tour.answer([here.join("Trip")]);
    tour.click("import-from-folder");
    tour.wait_gone("problem");
    tour.wait("import-chosen");
    let names = ["plan.txt", "team.ics", "people.vcf", "install.sh", "Trip"];
    let paths = names.iter().map(|name| here.join(name)).collect();
    tour.drop_files(paths, "import-place", |tour| tour.shot("over"));
    tour.pass(SETTLE);
    look_through(&mut tour, &mark);
    tour.wait("import-item plan.txt");
    tour.wait("import-item Trip/Pictures/map.svg");
    tour.shot("preview");
    tour.click("import-shows skipped");
    tour.wait("import-item install.sh");
    tour.wait_gone("import-item plan.txt");
    tour.pass(SETTLE);
    tour.shot("left-out");
    assert!(me.file(&mark).is_none(), "a preview writes nothing");

    // It waits for the person, also without its dialog.
    tour.keys("escape");
    tour.wait_gone("import-dialog");
    open_import(&mut tour);
    tour.wait("import is preview");
    tour.click("import-shows all");
    tour.click("import-start");
    tour.pass(Duration::from_millis(100));
    tour.shot("begun");
    tour.keys("escape");
    tour.wait_gone("import-dialog");
    // It says that it has ended, and shows how, unless it was quicker than the person.
    tour.click("place files");
    tour.bring(&format!("file {mark}"));
    tour.pass(Duration::from_millis(1500));
    tour.shot("ended");
    if tour.sees("toast-action") {
        tour.click("toast-action");
    } else {
        open_import(&mut tour);
        tour.pass(SETTLE);
        if tour.sees("import-report 1") {
            tour.click("import-report 1");
        }
    }
    tour.wait("import is completed");
    tour.pass(SETTLE);
    tour.shot("report");
    let job = imports(&me, &mark).remove(0);
    assert_eq!(job["counts"]["succeeded"], 5, "{job}");
    assert_eq!(job["counts"]["skipped"], 1);
    assert!(has_come(&me, &job, "Trip/route.md"));

    tour.click("import-anew");
    tour.wait("import-place");
    tour.keys("escape");
    tour.wait_gone("import-dialog");
    take_back(&me, &mark);
    std::fs::remove_dir_all(here).unwrap();
}

/// An archive of another suite: looked through and let go, then imported, and found again among the earlier ones.
fn archive(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-import-archive", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    let here = local(&mark, &[]);
    std::fs::create_dir_all(&here).unwrap();
    let mut files = vec![
        ("Takeout/Drive/Notes/first.txt".to_owned(), "One".to_owned()),
        (
            "Takeout/Google Chat/Groups/Space 1/messages.json".to_owned(),
            "{\"messages\":[]}".to_owned(),
        ),
        ("Takeout/Calendar/Work.ics".to_owned(), event(&mark)),
    ];
    // More than fits, for a list that scrolls.
    let more = 1..=24;
    files.extend(more.map(|at| {
        (
            format!("Takeout/Drive/Papers/paper {at:02}.txt"),
            at.to_string(),
        )
    }));
    let files: Vec<_> = files
        .iter()
        .map(|(name, words)| (&name[..], &words[..]))
        .collect();
    let path = here.join("takeout-20270104.zip");
    std::fs::write(&path, zip(&files)).unwrap();

    open_import(&mut tour);
    tour.click("import-source");
    tour.pass(SETTLE);
    tour.shot("sources");
    tour.keys("escape");
    tour.pass(SETTLE);
    // What was pressed last was a key: only a pointer that moves is over something again.
    tour.hover("import-place");
    tour.drop_files(vec![path.clone()], "import-place", |_| {});
    look_through(&mut tour, &format!("{mark} no"));
    tour.shot("archive");
    tour.click("import-shows skipped");
    tour.wait("import-item Takeout/Google Chat/Groups/Space 1/messages.json");
    tour.pass(SETTLE);
    tour.shot("archive-left-out");
    tour.click("import-cancel");
    tour.wait("import is cancelled");
    tour.pass(SETTLE);
    tour.shot("cancelled");

    // One that runs is found again after the person began another one and thought better of it.
    tour.click("import-anew");
    tour.drop_files(vec![path.clone()], "import-place", |_| {});
    look_through(&mut tour, &format!("{mark} stopped"));
    tour.click("import-start");
    tour.wait("import-cancel");
    tour.wait_gone("import-start");
    tour.click("import-anew");
    tour.wait("import-place");
    tour.keys("escape");
    tour.wait_gone("import-dialog");
    open_import(&mut tour);
    tour.wait("import-cancel");
    tour.click("import-cancel");
    tour.wait("import is cancelled");
    tour.pass(SETTLE);
    tour.shot("stopped");

    tour.click("import-anew");
    tour.drop_files(vec![path], "import-place", |_| {});
    look_through(&mut tour, &mark);
    tour.click("import-start");
    tour.wait("import is running");
    sees_either(&mut tour, |tour| tour.sees("import is completed"));
    tour.wait("import is completed");
    tour.pass(SETTLE);
    tour.shot("completed");
    // The dialog stays until the list is at its end.
    tour.scroll("import-items", 600.);
    tour.wait("import-item Takeout/Drive/Papers/paper 12.txt");
    tour.wait("import-shows all");
    tour.scroll("import-items", 9000.);
    tour.wait("import-item Takeout/Drive/Papers/paper 24.txt");
    tour.scroll("import-items", 400.);
    tour.wait("import-report 3");
    tour.pass(SETTLE);
    tour.shot("earlier");
    tour.click("import-report 3");
    tour.wait("import is cancelled");
    tour.keys("escape");
    tour.wait_gone("import-dialog");
    tour.click("place files");
    tour.bring(&format!("file {mark}"));
    assert!(me.file(&format!("{mark} no")).is_none());
    let job = imports(&me, &mark).remove(0);
    assert!(has_come(&me, &job, "Takeout/Drive/Papers/paper 07.txt"));
    take_back(&me, &mark);
    std::fs::remove_dir_all(here).unwrap();
}

#[test]
#[ignore = "walks through a running workspace"]
fn import_files_in_english() {
    loose("google:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn import_files_in_chinese() {
    loose("clear:dark", Language::Chinese);
}
#[test]
#[ignore = "walks through a running workspace"]
fn import_archive_in_english() {
    archive("google:dark", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn import_archive_in_chinese() {
    archive("clear:light", Language::Chinese);
}
