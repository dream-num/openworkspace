//! What is sent along: pictures of every shape, a video, sound, papers, and files that nobody may open any more.

use super::{enter, made::Maker, said, still};
use crate::{Sample, ask, folder, tours};
use ows_ui::{Language, voice::Clip};
use serde_json::json;
use std::path::PathBuf;

tours!(attached);

fn drawing(place: &std::path::Path, name: &str, (wide, high): (u32, u32), color: &str) -> PathBuf {
    let path = place.join(name);
    let round = wide.min(high) / 3;
    let drawn = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{wide}' height='{high}'><rect width='{wide}' height='{high}' \
         fill='{color}'/><circle cx='{}' cy='{}' r='{round}' fill='#fff'/></svg>",
        wide / 2,
        high / 2
    );
    std::fs::write(&path, drawn).unwrap();
    path
}

fn attached(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let maker = Maker::new(&sample);
    let (ada, grace) = (&sample.me, &sample.other);
    let place = folder(mark);
    let wrote = |name: &str, bytes: &[u8]| {
        let path = place.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    // Grace sends everything and shares it with the space, as her client does it.
    let send = |text: &str, files: &[PathBuf]| {
        let files: Vec<_> = files
            .iter()
            .map(|path| maker.uploaded(grace, path))
            .collect();
        let input =
            json!({ "conversation": sample.room, "text": text, "files": files, "share": "viewer" });
        ask(grace, "chat.message.send", input);
        files
    };
    let mut tour = enter(&sample, "chat-kind", look, language);

    let hall = drawing(&place, "hall.svg", (640, 360), "#4285f4");
    let tall = drawing(&place, "tall.svg", (240, 1200), "#188038");
    let wide = drawing(&place, "wide.svg", (1800, 180), "#e37400");
    let small = drawing(&place, "small.svg", (24, 24), "#d93025");
    send("One picture", std::slice::from_ref(&hall));
    said(&mut tour, "One picture");
    still(&mut tour, "file-picture");
    send(
        "Four of them",
        &[hall.clone(), tall.clone(), wide.clone(), small],
    );
    said(&mut tour, "Four of them");
    still(&mut tour, "file-pictures");
    send("", &[tall]);
    let turns = wrote("turns.gif", include_bytes!("../turns.gif"));
    send("One that moves", &[turns]);
    said(&mut tour, "One that moves");
    still(&mut tour, "file-tall-moving");

    // A video as a file, and one that was recorded as a message.
    let video = wrote("clip.mp4", include_bytes!("../clip.mp4"));
    send("The film", std::slice::from_ref(&video));
    let clip = maker.uploaded(grace, &video);
    let input = json!({ "conversation": sample.room, "files": [clip], "share": "viewer",
        "clip": { "kind": "video", "seconds": 2, "width": 320, "height": 180 } });
    ask(grace, "chat.message.send", input);
    said(&mut tour, "The film");
    still(&mut tour, "file-video");

    // Sound as a file.
    let sound =
        (0..24_000).map(|at: i32| ((at % 60 - 30) * (at / 4)).clamp(-16_000, 16_000) as i16);
    let sound = wrote("horn.wav", &Clip::of(sound.collect()).wav);
    send("The horn", &[sound]);
    said(&mut tour, "The horn");
    still(&mut tour, "file-sound");

    // Papers, an archive and what nobody knows.
    let pages = wrote("rules.pdf", super::links::PAGE);
    let letter = wrote("letter.docx", b"PK\x03\x04 not a letter");
    let bundle = wrote(
        "bundle.zip",
        b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
    );
    let odd = wrote("strange.xyz", b"?");
    let notes = wrote("notes.txt", b"The room is on the second floor.");
    send("One paper", std::slice::from_ref(&pages));
    said(&mut tour, "One paper");
    still(&mut tour, "file-paper");
    send("Several papers", &[pages, letter, bundle, odd, notes]);
    said(&mut tour, "Several papers");
    still(&mut tour, "file-papers");

    // A picture among papers, one's own.
    let own: Vec<_> = [&hall, &video]
        .iter()
        .map(|path| maker.uploaded(ada, path))
        .collect();
    let own: Vec<_> = own.iter().map(String::as_str).collect();
    maker.send(ada, "Mine", &own);
    said(&mut tour, "Mine");
    still(&mut tour, "file-own");

    // Thrown away after it was sent, and one nobody was let into.
    let thrown = maker.document(grace, "Thrown away", "doc", json!({}));
    let shut = maker.document(grace, "Shut", "sheet", json!({}));
    maker.send(grace, "Two that cannot be opened", &[&thrown, &shut]);
    ask(grace, "drive.file.trash", json!({ "id": thrown }));
    said(&mut tour, "Two that cannot be opened");
    still(&mut tour, "file-gone");
}
