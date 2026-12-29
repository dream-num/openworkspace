//! Pictures, films and sounds: their small pictures in the list, what plays in place, the copy the Images app edits, a
//! PDF whose words are chosen and found, and what the workspace refuses of a file under protection.

use super::*;
use ows_capture::pretended::{Moods, pretended};
use ows_ui::capture::use_capture;
use std::{path::Path, sync::Arc};

const SETTLE: Duration = Duration::from_millis(900);

/// A walk with a computer that is made up: it reads files as they are, and is heard by nobody.
fn begin_quietly(name: &str, look: &str, language: Language) -> Option<(Tour, Arc<Moods>)> {
    let mut tour = begin(name, look, language)?;
    let (computer, moods) = pretended();
    tour.update(|_, cx| use_capture(computer, cx));
    Some((tour, moods))
}

/// Three seconds of a tone.
fn tone() -> Vec<u8> {
    let rate = 16_000_u32;
    let sound = (0..3 * rate).flat_map(|at| {
        let turn = at as f32 / rate as f32 * 440. * std::f32::consts::TAU;
        ((turn.sin() * 6000.) as i16).to_le_bytes()
    });
    let sound: Vec<u8> = sound.collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + sound.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend((sound.len() as u32).to_le_bytes());
    out.extend(sound);
    out
}
fn sea() -> image::RgbImage {
    image::RgbImage::from_fn(900, 560, |x, y| {
        let light = (x / 5) as u8;
        image::Rgb(if y < 260 {
            [120, 170 + light / 4, 240]
        } else {
            [20, 90 + light / 3, 150]
        })
    })
}
/// The same picture as the system writes it, where it can.
fn converted(from: &Path, format: &str) -> bool {
    let mut sips = std::process::Command::new("/usr/bin/sips");
    let to = from.with_extension(format);
    let sips = sips
        .args(["-s", "format", format])
        .arg(from)
        .arg("--out")
        .arg(to);
    cfg!(target_os = "macos") && sips.output().is_ok_and(|done| done.status.success())
}

fn media(look: &str, language: Language) {
    let Some((mut tour, _)) = begin_quietly("drive-media", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    folder(&mut tour, &mark);
    let here = local(&mark, &[("drawing.svg", DRAWING), ("odd.mp3", "no sound")]);
    sea().save(here.join("sea.png")).unwrap();
    sea().save(here.join("scan.tif")).unwrap();
    // Two bytes of it say that it moves.
    let mut moving = std::fs::read(here.join("sea.png")).unwrap();
    moving.splice(33..33, *b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\0\0\0\0");
    std::fs::write(here.join("moving.png"), moving).unwrap();
    std::fs::write(here.join("clip.mp4"), include_bytes!("../files/clip.mp4")).unwrap();
    std::fs::write(here.join("tone.wav"), tone()).unwrap();
    let mut names = vec![
        "sea.png",
        "scan.tif",
        "moving.png",
        "clip.mp4",
        "tone.wav",
        "odd.mp3",
        "drawing.svg",
    ];
    for (format, name) in [("heic", "sea.heic"), ("avif", "sea.avif")] {
        if converted(&here.join("sea.png"), format) {
            names.push(name);
        }
    }
    tour.drop_files(
        names.iter().map(|name| here.join(name)).collect(),
        "files",
        |_| {},
    );
    for name in &names {
        tour.wait(&format!("file {name}"));
    }
    tour.wait("close-transfers");
    tour.click("close-transfers");
    for name in &names {
        let file = me.file_in(&mark, name).unwrap();
        let preview = file["preview"].as_str().unwrap_or_default();
        let has_picture = !["tone.wav", "odd.mp3", "moving.png"].contains(name);
        if has_picture {
            assert!(
                preview.starts_with("data:image/"),
                "{name} has no small picture"
            );
        }
    }
    tour.click("layout");
    tour.pass(Duration::from_millis(2500));
    tour.shot("cards");
    tour.click("layout");

    // A film and a sound play where they stand.
    tour.click("file clip.mp4");
    tour.wait("film-play");
    tour.pass(SETTLE);
    tour.shot("film");
    tour.click("film-play");
    tour.pass(Duration::from_millis(1500));
    tour.shot("film-plays");
    tour.click("film-play");
    tour.click("file tone.wav");
    tour.wait("sound");
    tour.click("film-play");
    tour.pass(SETTLE);
    tour.shot("sound");
    tour.click("film-play");
    // What cannot be played here is for the system.
    tour.click("file odd.mp3");
    tour.wait("play");
    tour.pass(SETTLE);
    tour.shot("played-outside");
    for name in ["sea.heic", "sea.avif", "scan.tif"] {
        if names.contains(&name) {
            tour.click(&format!("file {name}"));
            tour.wait("picture");
            tour.pass(SETTLE);
            tour.shot(name.split('.').next_back().unwrap());
        }
    }

    // The Images app edits a copy.
    assert!(edits(&mut tour, &me, &mark, "sea.png"));
    // Of a TIFF the workspace makes it, where it runs the service for that. Where it does not, it says so.
    edits(&mut tour, &me, &mark, "scan.tif");
    // One that moves is refused, and leaves nothing behind.
    tour.wait("file moving.png");
    tour.right_click("file moving.png");
    tour.click("edit-copy");
    tour.wait("copy-name");
    tour.click("make-copy");
    tour.wait("problem");
    tour.pass(SETTLE);
    tour.shot("refused");
    tour.click("cancel");
    tour.wait_gone("copy-name");
    std::fs::remove_dir_all(here).unwrap();
    clean(&mut tour, &mark);
}
/// Asks for a copy that Images edits, and comes back to the folder. Answers whether there is one.
fn edits(tour: &mut Tour, me: &Person, folder: &str, name: &str) -> bool {
    tour.wait(&format!("file {name}"));
    tour.click(&format!("file {name}"));
    tour.wait("picture");
    tour.click("edit-copy");
    tour.wait("copy-name");
    let (short, _) = name.split_once('.').unwrap();
    let copy = format!("{folder} {short}");
    tour.click("copy-name");
    tour.keys("secondary-a");
    tour.write(&copy);
    tour.pass(SETTLE);
    tour.shot(&format!("copy-{short}"));
    tour.click("make-copy");
    let mut made = None;
    for _ in 0..200 {
        made = me.file(&copy);
        if made.is_some() || tour.sees("problem") {
            break;
        }
        tour.pass(Duration::from_millis(100));
    }
    if let Some(made) = &made {
        assert_eq!(made["kind"], "image", "{name}");
        tour.wait(&format!("shown {}", made["id"].as_str().unwrap()));
    } else {
        tour.wait("problem");
        tour.pass(SETTLE);
        tour.shot(&format!("not-{short}"));
        tour.click("cancel");
        tour.wait_gone("copy-name");
        tour.click("leave-place");
        tour.wait("place files");
        return false;
    }
    tour.update(|window, cx| open(Route::of(["drive"]), window, cx));
    tour.wait("place files");
    tour.click("place files");
    tour.bring(&format!("file {folder}"));
    tour.click(&format!("file {folder}"));
    true
}
const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 80 60\"><circle cx=\"40\" cy=\"30\" r=\"24\" fill=\"#d93025\"/></svg>";

#[test]
#[ignore = "walks through a running workspace"]
fn media_in_english() {
    media("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn media_in_chinese() {
    media("google:dark", Language::Chinese);
}

/// A PDF with text and links, and a second page.
fn report() -> String {
    let words = |at: usize| {
        if at == 0 {
            "BT /F1 26 Tf 60 760 Td (Quarterly plan) Tj /F1 13 Tf 0 -44 Td (The budget for travel grows by a tenth.) Tj \
             0 -20 Td (Every team says by Friday what it needs.) Tj 0 -40 Td (See example.com, or page 2.) Tj ET"
        } else {
            "BT /F1 26 Tf 60 760 Td (Budget) Tj /F1 13 Tf 0 -44 Td (Trains before planes.) Tj ET"
        }
    };
    let links = "/Annots[<</Type/Annot/Subtype/Link/Rect[84 652 158 668]/A<</S/URI/URI(https://example.com/plan)>>>>\
         <</Type/Annot/Subtype/Link/Rect[178 652 222 668]/Dest[6 0 R/Fit]>>]";
    let mut pdf = "%PDF-1.4\n1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n\
         2 0 obj <</Type/Pages/Kids[4 0 R 6 0 R]/Count 2>> endobj\n\
         3 0 obj <</Type/Font/Subtype/Type1/BaseFont/Helvetica>> endobj\n"
        .to_owned();
    for page in 0..2 {
        let (at, words) = (4 + 2 * page, words(page));
        let links = if page == 0 { links } else { "" };
        pdf += &format!(
            "{at} 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]{links}\
             /Resources<</Font<</F1 3 0 R>>>>/Contents {next} 0 R>> endobj\n\
             {next} 0 obj <</Length {}>> stream\n{words}\nendstream endobj\n",
            words.len(),
            next = at + 1,
        );
    }
    pdf + "trailer <</Root 1 0 R>>\n%%EOF"
}

fn pages(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-pages", look, language) else {
        return;
    };
    let mark = mark();
    folder(&mut tour, &mark);
    let here = local(&mark, &[("plan.pdf", &report())]);
    tour.drop_files(vec![here.join("plan.pdf")], "files", |_| {});
    tour.wait("file plan.pdf");
    tour.click("file plan.pdf");
    tour.wait("painted 1");
    tour.pass(SETTLE);
    let copied = |tour: &mut Tour| {
        tour.keys("secondary-c");
        let held = tour.update(|_, cx| cx.read_from_clipboard());
        held.and_then(|held| held.text()).unwrap_or_default()
    };
    // From before the first word of a line to after its last.
    let page = tour.wait("painted 1");
    let zoom = f32::from(page.size.width) / 595.;
    let at = |x: f32, y: f32| page.origin + gpui::point(gpui::px(x * zoom), gpui::px(y * zoom));
    tour.drag_between(at(50., 122.), at(500., 142.), |_| {});
    assert_eq!(
        copied(&mut tour),
        "The budget for travel grows by a tenth.\nEvery team says by Friday what it needs."
    );
    tour.shot("chosen");
    tour.click_at(at(20., 300.));
    // Its words, on every page.
    tour.keys("secondary-f");
    tour.wait("find-words");
    tour.write("budget");
    tour.wait("found");
    tour.pass(SETTLE);
    tour.shot("found");
    tour.keys("enter");
    tour.pass(SETTLE);
    tour.shot("found-next");
    tour.keys("secondary-a");
    tour.write("nowhere");
    tour.pass(SETTLE);
    tour.shot("not-found");
    tour.keys("escape");
    tour.wait_gone("find-bar");
    // All of it, with the page below.
    tour.keys("secondary-a");
    assert!(copied(&mut tour).ends_with("or page 2.\nBudget\nTrains before planes."));
    tour.keys("escape");
    tour.click("page-before");
    tour.wait("link 1 1");
    tour.pass(SETTLE);
    tour.hover("link 1 1");
    tour.pass(SETTLE);
    tour.shot("link");
    tour.click("link 1 1");
    assert!(
        tour.opened()
            .iter()
            .any(|to| to == "https://example.com/plan")
    );
    tour.click("link 1 2");
    tour.wait("painted 2");
    tour.pass(SETTLE);
    tour.shot("page-2");
    // What is found at the edge of a page wider than the window is brought into view.
    tour.click("page-before");
    for _ in 0..3 {
        tour.click("larger");
    }
    tour.wait("painted 1");
    tour.pass(SETTLE);
    let (page, seen) = (tour.wait("painted 1"), tour.wait("pages"));
    assert!(page.left() == seen.left() && page.right() == seen.right());
    tour.click("find-open");
    tour.wait("find-words");
    tour.keys("secondary-a");
    tour.write("Quarterly");
    tour.wait("found");
    tour.pass(SETTLE);
    tour.shot("wide");
    let page = tour.wait("painted 1");
    assert!(page.left() > seen.left(), "the left edge is in view");
    tour.keys("escape");
    tour.click("fit");
    tour.pass(SETTLE);
    // Printing is for the system's own app, and it says so.
    tour.click("print");
    let laid = std::env::temp_dir().join("open-workspace-played/plan.pdf");
    tour.until("the file lies ready for it", |_| {
        laid.exists().then_some(())
    });
    tour.pass(SETTLE);
    tour.shot("print");
    std::fs::remove_dir_all(here).unwrap();
    tour.click("leave-place");
    clean(&mut tour, &mark);
}

#[test]
#[ignore = "walks through a running workspace"]
fn pages_in_english() {
    pages("google:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn pages_in_chinese() {
    pages("clear:dark", Language::Chinese);
}

/// Another person's table with a range that only they change, and a file that opens in approved browsers alone.
fn protection(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-protection", look, language) else {
        return;
    };
    let (me, other, mark) = (Person::me(), Person::other(), mark());
    let input = json!({ "kind": "sheet", "name": mark, "parentId": null });
    let table: Value = other.0.post("/workspace-api/files", &input).unwrap();
    let table = table["id"].as_str().unwrap().to_owned();
    let protected = json!({ "file": table, "range": "A1:B4", "name": "Salaries" });
    let part = other.call("office.part.protect", protected);
    let subject = json!({ "kind": "user", "id": me.id() });
    let grant = json!({ "id": table, "subject": subject, "role": "editor", "notify": false });
    other.call("drive.access.grant", grant);
    tour.click("place shared");
    tour.wait(&format!("file {mark}"));
    tour.right_click(&format!("file {mark}"));
    tour.wait("copy");
    tour.click("copy");
    tour.wait("parts-refused");
    tour.pass(SETTLE);
    tour.shot("parts");
    tour.click("ask-part 1");
    tour.wait("follow-part 1");
    tour.pass(SETTLE);
    tour.shot("asked");
    tour.click("close-parts");
    tour.wait_gone("parts-refused");
    let asked = me.call("workspace.request.list", json!({}));
    let asked = asked.as_array().unwrap().iter();
    let mut asked = asked.filter(|one| one["resource"]["id"] == part["id"]);
    let asked = asked.next().expect("access to the part was asked for");
    me.call("workspace.request.cancel", json!({ "id": asked["id"] }));
    other.destroy(&table);

    let mine = format!("{mark} mine");
    folder(&mut tour, &mine);
    send(&mut tour, "secret.txt", "for approved browsers");
    let id = me.file_in(&mine, "secret.txt").unwrap()["id"].clone();
    let place = json!({ "resource": { "type": "drive.file", "id": id } });
    me.call("authorization.protection.set", place.clone());
    tour.until("Drive hears that it is protected", |_| {
        let file = me.file_in(&mine, "secret.txt").unwrap();
        (file["protected"] == true).then_some(())
    });
    tour.click("place files");
    tour.bring(&format!("file {mine}"));
    tour.click(&format!("file {mine}"));
    tour.pass(SETTLE);
    tour.right_click("file secret.txt");
    tour.wait("ask-browser");
    tour.pass(SETTLE);
    tour.shot("menu");
    tour.click("ask-browser");
    let wanted = format!("security?protect=drive.file:{}", id.as_str().unwrap());
    let mut opened = vec![];
    for _ in 0..100 {
        opened.extend(tour.opened());
        if !opened.is_empty() {
            break;
        }
        tour.pass(Duration::from_millis(100));
    }
    me.call("authorization.protection.remove", place);
    assert!(opened[0].ends_with(&wanted), "{opened:?}");
    clean(&mut tour, &mine);
}

#[test]
#[ignore = "walks through a running workspace"]
fn protection_in_english() {
    protection("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn protection_in_chinese() {
    protection("google:dark", Language::Chinese);
}

/// What an extension of the installation adds. Most workspaces have none, and there is nothing to walk through then.
fn extension(look: &str, language: Language) {
    let Some(mut tour) = begin("drive-extension", look, language) else {
        return;
    };
    let (me, mark) = (Person::me(), mark());
    let session: Value = me.0.get("/workspace-api/session").unwrap();
    if session["extensions"][0]["fileActions"][0].is_null() {
        return;
    }
    folder(&mut tour, &mark);
    send(&mut tour, "plan.txt", "what we do next");
    tour.pass(SETTLE);
    tour.shot("side");
    tour.right_click("file plan.txt");
    tour.wait("extension-copy");
    tour.pass(SETTLE);
    tour.shot("menu");
    tour.click("extension-copy");
    tour.wait("file Review of it");
    tour.pass(SETTLE);
    tour.shot("copied");
    clean(&mut tour, &mark);
}

#[test]
#[ignore = "walks through a running workspace"]
fn extension_in_english() {
    extension("clear:light", Language::English);
}
#[test]
#[ignore = "walks through a running workspace"]
fn extension_in_chinese() {
    extension("google:dark", Language::Chinese);
}
