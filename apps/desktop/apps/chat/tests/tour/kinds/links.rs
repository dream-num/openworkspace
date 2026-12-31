//! Links: what each kind of thing in the workspace looks like in a message, in every state it can be in, what stays a
//! plain address, and a page outside.

use super::{
    enter,
    made::{Maker, id_of},
    said, still,
};
use crate::{Sample, ask, files, folder, tours};
use ows_ui::Language;
use serde_json::json;

tours!(links);

/// A document of one page, which any reader opens.
pub const PAGE: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";

fn links(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let maker = Maker::new(&sample);
    let (ada, grace) = (&sample.me, &sample.other);
    let file = |id: &str| maker.address(&format!("file/{id}"));
    let mut tour = enter(&sample, "chat-kind", look, language);

    // One of one's own, and one that somebody else gave.
    let text = json!({ "text": "# The hall\n\nThe hall is booked from nine to six.\n\n- Chairs for 120\n- A stage" });
    let doc = maker.document(ada, "Hall", "doc", text);
    maker.lead(ada, "Please read this first", &[file(&doc)]);
    said(&mut tour, "Please read this first");
    still(&mut tour, "link-own");
    tour.click("card-access");
    tour.wait("access settings");
    still(&mut tour, "link-access");
    let button = tour.wait("card-access");
    assert!(
        tour.wait("access viewer").top() > button.bottom()
            || tour.wait("access settings").bottom() < button.top()
    );
    tour.keys("escape");
    tour.wait_gone("access settings");
    let rows = json!({ "rows": [["Region", "Seats"], ["North", 120], ["South", 130]] });
    let sheet = maker.document(grace, "Seats", "sheet", rows);
    maker.share(grace, &sheet, &sample.ada, "commenter");
    maker.lead(
        grace,
        "The seats by region",
        &[format!("{}?range=A1:B3", file(&sheet))],
    );
    said(&mut tour, "The seats by region");
    still(&mut tour, "link-given");

    // Several of them side by side: each editor's, and what was uploaded.
    let kinds = ["slide", "board", "base", "smartdoc"];
    let documents: Vec<_> = kinds
        .iter()
        .map(|kind| file(&maker.document(ada, kind, kind, json!({}))))
        .collect();
    maker.lead(ada, "One of each editor", &documents);
    said(&mut tour, "One of each editor");
    still(&mut tour, "link-editors");
    let place = folder(mark);
    let pages = place.join("rules.pdf");
    std::fs::write(&pages, PAGE).unwrap();
    let uploads: Vec<_> = files(mark)
        .iter()
        .chain([&pages])
        .map(|path| file(&maker.uploaded(ada, path)))
        .collect();
    let inside = ask(
        ada,
        "drive.folder.create",
        json!({ "name": maker.named("Folder") }),
    );
    let inside = maker.address(&format!("drive/folder/{}", id_of(&inside)));
    maker.lead(
        ada,
        "What was uploaded, and a folder",
        &[
            uploads[0].clone(),
            uploads[1].clone(),
            uploads[3].clone(),
            inside,
        ],
    );
    said(&mut tour, "What was uploaded");
    still(&mut tour, "link-uploads");

    // A site and a form have a picture of their own.
    let site = ask(
        ada,
        "sites.project.create",
        json!({ "name": maker.named("Site"), "template": "event" }),
    );
    let form = ask(
        ada,
        "forms.form.create",
        json!({ "title": maker.named("Form") }),
    );
    let (site, form) = (id_of(&site), id_of(&form));
    let pair = [
        maker.address(&format!("sites/{site}")),
        maker.address(&format!("forms/{form}/respond")),
    ];
    maker.lead(ada, "The site and its form", &pair);
    said(&mut tour, "The site and its form");
    still(&mut tour, "link-site-form");

    // What has a time.
    let time = json!({ "kind": "zoned", "start": "2027-01-15T10:00:00", "end": "2027-01-15T11:00:00", "timeZone": "Asia/Shanghai" });
    let event = ask(
        ada,
        "calendar.event.create",
        json!({ "title": maker.named("Rehearsal"), "time": time }),
    );
    let days = json!({ "kind": "allDay", "start": "2027-01-15", "end": "2027-01-16" });
    let day = ask(
        ada,
        "calendar.event.create",
        json!({ "title": maker.named("Opening"), "time": days }),
    );
    let event = maker.address(&format!("calendar/event/{}", id_of(&event)));
    let day = maker.address(&format!("calendar/event/{}", id_of(&day)));
    maker.lead(ada, "Two dates", &[event, day]);
    let (start, end) = (1_799_834_400_000i64, 1_799_838_000_000i64);
    let meeting = ask(
        ada,
        "meet.meeting.create",
        json!({ "title": maker.named("Meeting"), "start": start, "end": end }),
    );
    let code = meeting["meeting"]["code"].as_str().unwrap().to_owned();
    maker.lead(
        ada,
        "The meeting by its code",
        &[maker.address(&format!("meet/{code}"))],
    );
    said(&mut tour, "The meeting by its code");
    still(&mut tour, "link-times");

    // What was said, and what is to be done.
    let said_before = sample.say(grace, "The key is at the desk");
    let message = maker.address(&format!("chat/c/{}/m/{}", sample.room, id_of(&said_before)));
    maker.lead(ada, "See what was said", &[message]);
    let task = ask(
        ada,
        "todos.item.create",
        json!({ "title": maker.named("Print the signs"), "due": "2027-01-15" }),
    );
    let task = id_of(&task);
    maker.goes(ada, "todos.item.delete", json!({ "item": task }));
    maker.lead(
        ada,
        "Somebody has to do this",
        &[maker.address(&format!("tasks/item/{task}"))],
    );
    said(&mut tour, "Somebody has to do this");
    still(&mut tour, "link-said");

    // What the page has no card for stays an address, and opens in its app.
    let plain = [
        maker.address(&format!("chat/c/{}", sample.room)),
        maker.address("projects"),
        maker.address("approvals"),
        maker.address(&format!("contacts/person/{}", sample.grace)),
        maker.address("mail"),
    ];
    maker.lead(ada, "No cards for these", &plain);
    said(&mut tour, "No cards for these");
    still(&mut tour, "link-plain");

    // Shut, thrown away and gone.
    let secret = maker.document(grace, "Secret", "doc", json!({}));
    maker.lead(grace, "Can you open this?", &[file(&secret)]);
    let thrown = maker.document(ada, "Thrown away", "doc", json!({}));
    maker.lead(ada, "This was here", &[file(&thrown)]);
    ask(ada, "drive.file.trash", json!({ "id": thrown }));
    said(&mut tour, "This was here");
    tour.wait("request-access");
    still(&mut tour, "link-shut");
    tour.click("request-access");
    still(&mut tour, "link-asked");

    // A page outside, as the workspace saw it.
    let outside = "https://example.invalid/guide";
    let page = json!({ "url": outside, "title": "Visitor guide", "siteName": "Events",
        "description": "How to get to the hall by train and by car, where to leave a coat, and what to do when it rains on the day itself, which happens more often than one likes to think." });
    let input = json!({ "conversation": sample.room, "text": format!("Read this\n{outside}"), "linkPreview": page });
    ask(grace, "chat.message.send", input);
    tour.wait("page Visitor guide");
    still(&mut tour, "link-outside");
}
