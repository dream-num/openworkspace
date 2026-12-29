//! The second, short names that Windows gives to files with long ones: "PLANNI~1.TXT" is "Planning the year.txt". The
//! path leads there, and no folder shows it.

use crate::{drive, even, even_but_for};
use ows_sync::{names::System, remote::MINE, report::Why, testing::desk::Desk};

const LONG: &str = "My files/Planning the year.txt";

fn windows() -> Desk {
    let mut desk = Desk::new(System::Windows, 1);
    even(&mut desk);
    desk
}

#[test]
fn a_removed_file_is_gone_though_another_answers_to_its_name() {
    let mut desk = windows();
    desk.save("My files/PLANNI~1.TXT", "short");
    desk.make_folder("My files/QUARTE~1");
    even(&mut desk);
    let gone = ["PLANNI~1.TXT", "QUARTE~1"].map(|name| desk.there(name).unwrap());
    desk.delete("My files/PLANNI~1.TXT");
    desk.delete("My files/QUARTE~1");
    desk.save(LONG, "long");
    desk.make_folder("My files/Quarterly numbers");
    even(&mut desk);
    for id in gone {
        assert!(desk.cloud.is_gone(&id));
    }
    assert_eq!(drive(&desk, "Planning the year.txt").unwrap(), "long");
    assert_eq!(desk.text(LONG).unwrap(), "long");
    assert!(desk.there("Quarterly numbers").is_some());
}

#[test]
fn what_drive_calls_like_a_second_name_waits() {
    let mut desk = windows();
    desk.save(LONG, "long");
    even(&mut desk);
    let file = desk.cloud.file(MINE, "PLANNI~1.TXT", b"short");
    let taken = [("My files/PLANNI~1.TXT", Why::NameTaken)];
    for _ in 0..3 {
        // An hour each, with everything that is tried in it.
        even_but_for(&mut desk, &taken);
        assert_eq!(desk.here(), ["My files/", &format!("{LONG}=long")]);
    }
    // Everything else goes on.
    desk.save(LONG, "longer");
    desk.cloud.file(MINE, "Other.txt", b"other");
    even_but_for(&mut desk, &taken);
    assert_eq!(drive(&desk, "Planning the year.txt").unwrap(), "longer");
    assert_eq!(desk.text("My files/Other.txt").unwrap(), "other");
    desk.cloud
        .change(&file, |item| item.name = "Plan.txt".into());
    even(&mut desk);
    assert_eq!(desk.text("My files/Plan.txt").unwrap(), "short");
}

#[test]
fn a_new_name_or_a_folder_that_is_a_second_name_waits() {
    let mut desk = windows();
    desk.save(LONG, "long");
    desk.make_folder("My files/Quarterly numbers");
    let file = desk.cloud.file(MINE, "a.txt", b"a");
    even(&mut desk);
    desk.cloud
        .change(&file, |item| item.name = "PLANNI~1.TXT".into());
    desk.cloud.folder(MINE, "QUARTE~1");
    let before = desk.here();
    even_but_for(
        &mut desk,
        &[
            ("My files/QUARTE~1", Why::NameTaken),
            // Where it is, not where it cannot go.
            ("My files/a.txt", Why::NameTaken),
        ],
    );
    assert_eq!(desk.here(), before);
    // The person here makes the names free.
    desk.rename(LONG, "My files/Year.txt");
    desk.rename("My files/Quarterly numbers", "My files/Numbers");
    even(&mut desk);
    assert_eq!(
        desk.here(),
        [
            "My files/",
            "My files/Numbers/",
            "My files/PLANNI~1.TXT=a",
            "My files/QUARTE~1/",
            "My files/Year.txt=long"
        ]
    );
}

/// Drive moved it into a folder that has no place here, for the file's own second name is the folder's.
#[test]
fn what_is_in_a_file_goes_on_while_its_new_folder_waits() {
    let mut desk = windows();
    desk.save(LONG, "long");
    even(&mut desk);
    let file = desk.there("Planning the year.txt").unwrap();
    let folder = desk.cloud.folder(MINE, "PLANNI~1.TXT");
    desk.cloud
        .change(&file, |item| item.parent = folder.clone());
    let taken = [("My files/PLANNI~1.TXT", Why::NameTaken)];
    even_but_for(&mut desk, &taken);
    desk.save(LONG, "longer");
    even_but_for(&mut desk, &taken);
    assert_eq!(desk.cloud.bytes(&file).unwrap(), b"longer");
    desk.cloud
        .change(&folder, |item| item.name = "Plans".into());
    even(&mut desk);
    let there = "My files/Plans/Planning the year.txt";
    assert_eq!(desk.text(there).unwrap(), "longer");
}
