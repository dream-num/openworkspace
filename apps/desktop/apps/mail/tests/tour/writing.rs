//! Mail that is written: a new one with everything in it, answers, drafts, files, and the ways it goes out.

use crate::{MINE, Walk};
use ows_client::transfer;
use ows_ui::Workspace;
use ows_ui::share::{self, Action, Shared};
use serde_json::json;
use std::time::Duration;

const GRACE: &str = "bob@openworkspace.test";

impl Walk {
    fn compose(&mut self) {
        self.tour.click("compose");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(500));
    }
    /// Writes an address into a field for people, and takes it.
    fn address(&mut self, field: &str, address: &str) {
        self.tour.click(field);
        self.tour.write(address);
        self.tour.keys(",");
        self.tour.wait(&format!("chosen {address}"));
    }
    fn write_in(&mut self, field: &str, text: &str) {
        self.tour.click(field);
        self.tour.write(text);
    }
    fn body(&mut self, text: &str) {
        self.tour.click("body");
        for (at, line) in text.split('\n').enumerate() {
            if at > 0 {
                self.tour.keys("enter");
            }
            self.tour.write(line);
        }
    }
    /// Sends, and waits until the server has the mail.
    fn send(&mut self, subject: &str) {
        self.tour.click("send");
        self.tour.wait_gone("body");
        self.arrives(subject);
    }
    fn arrives(&mut self, subject: &str) {
        for _ in 0..80 {
            if !self.find(subject, "sent").is_empty() {
                return;
            }
            self.tour.pass(Duration::from_millis(500));
        }
        panic!("{subject} was not sent");
    }
    /// Throws away what is written. It asks first where the person wrote something.
    pub fn discard(&mut self) {
        self.tour.click("discard");
        self.tour.pass(Duration::from_millis(400));
        if self.tour.sees("confirm") {
            self.tour.click("confirm");
        }
        self.tour.wait_gone("composer");
        // The question goes away slowly, and hears the next press until then.
        self.tour.pass(Duration::from_millis(400));
    }
    fn away_said(&mut self) {
        if self.tour.sees("away-sent") {
            self.tour.click("away-sent");
        }
        self.tour.pass(Duration::from_millis(200));
    }

    pub fn write(&mut self) {
        let subject = format!("Tour {}", self.mark);
        self.compose();
        self.tour.shot("compose-empty");
        self.tour.click("to");
        self.tour.write("gra");
        self.tour.wait("found Grace Hopper");
        self.tour.shot("compose-people");
        self.tour.keys("enter");
        self.tour.wait("chosen Grace Hopper");
        self.tour.keys("backspace");
        self.tour.wait_gone("chosen Grace Hopper");
        self.address("to", GRACE);
        self.tour.click("add-cc");
        self.address("cc", MINE);
        self.tour.click("add-bcc");
        self.tour.pass(Duration::from_millis(200));
        self.write_in("subject", &subject);
        self.body("Hello Grace,\nthis is ");
        let tour = &mut self.tour;
        tour.keys("secondary-b");
        tour.write("important");
        tour.keys("secondary-b");
        tour.write(" and this is ");
        tour.keys("secondary-i");
        tour.write("not");
        tour.keys("secondary-i");
        tour.write(".");
        tour.keys("enter");
        tour.click("formatting");
        tour.wait("format-bar");
        tour.click("numbers");
        tour.write("First");
        tour.keys("enter");
        tour.write("Second");
        tour.keys("enter enter");
        tour.click("bullets");
        tour.write("A point");
        tour.keys("enter enter");
        tour.click("color");
        tour.pass(Duration::from_millis(300));
        tour.shot("compose-colors");
        tour.click("ink cc0000");
        tour.write("Red words");
        tour.click("color");
        tour.click("ink none");
        tour.write(" and a link: ");
        tour.click("insert-link");
        tour.wait("link-address");
        // The address has the focus, and says when it leads nowhere.
        tour.pass(Duration::from_millis(300));
        tour.write("no address");
        // A press beside it leaves what was written.
        let form = tour.wait("link-text").origin;
        tour.click_at(form - gpui::point(gpui::px(-20.), gpui::px(90.)));
        tour.pass(Duration::from_millis(300));
        assert!(tour.sees("link-address"), "the link is still there");
        tour.click("link-address");
        tour.keys("enter");
        tour.wait("link-invalid");
        tour.keys("secondary-a");
        tour.write("lunch.example/menu");
        tour.click("link-text");
        tour.write("the menu");
        tour.shot("compose-link");
        tour.keys("enter");
        tour.wait_gone("link-address");
        tour.click("insert-emoji");
        tour.pass(Duration::from_millis(300));
        tour.shot("compose-emoji");
        tour.click("emoji 2");
        tour.click("size");
        tour.wait("huge");
        tour.shot("compose-size");
        assert!(tour.wait("huge").bottom() < tour.wait("size").top());
        tour.keys("escape");
        tour.wait("body");
        tour.shot("compose-rich");
        // A picture among the words, and files.
        let picture = self.folder.join("chart.png");
        image::RgbImage::from_fn(320, 160, |x, y| {
            image::Rgb([40, (x / 2) as u8, (y + 60) as u8])
        })
        .save(&picture)
        .unwrap();
        let notes = self.folder.join("plan.txt");
        std::fs::write(&notes, "The plan, in one line.\n").unwrap();
        let table = self.folder.join("numbers.csv");
        std::fs::write(&table, "office,done\nBerlin,134\n").unwrap();
        let tour = &mut self.tour;
        tour.answer([picture]);
        tour.click("insert-picture");
        tour.pass(Duration::from_millis(700));
        tour.answer([notes]);
        tour.click("attach");
        tour.wait("attached plan.txt");
        tour.drop_files(vec![table], "body", |_| {});
        tour.wait("attached numbers.csv");
        tour.pass(Duration::from_millis(2500));
        tour.wait("kept");
        tour.shot("compose-files");
        tour.click("preview");
        tour.wait("preview");
        tour.pass(Duration::from_millis(400));
        tour.shot("compose-preview");
        tour.keys("escape");
        tour.pass(Duration::from_millis(400));
        tour.click("expand");
        tour.pass(Duration::from_millis(300));
        tour.shot("compose-full");
        tour.click("expand");
        tour.click("minimize");
        tour.pass(Duration::from_millis(300));
        tour.shot("compose-small");
        tour.click("compose-title");
        tour.wait("body");
        // Closed, it is kept, and found among the drafts as it was.
        tour.click("save-close");
        tour.wait_gone("composer");
        self.folder("drafts");
        self.tour.wait(&format!("message {subject}"));
        self.tour.shot("drafts");
        self.tour.click(&format!("message {subject}"));
        self.tour.wait("attached numbers.csv");
        self.tour.pass(Duration::from_millis(500));
        self.tour.shot("draft-again");
        // Sent, taken back, and sent again.
        self.tour.click("send");
        self.tour.wait("undo-send");
        self.tour.shot("sent");
        self.tour.click("undo-send");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(500));
        self.tour.shot("sent-taken-back");
        self.send(&subject);
        self.away_said();
        self.folder("sent");
        self.open(&subject);
        self.tour.pass(Duration::from_millis(1200));
        self.tour.shot("sent-mail");
        self.tour.scroll("subject", 1200.);
        self.tour.pass(Duration::from_millis(300));
        self.tour.shot("sent-delivery");
        self.back();
        self.folder("inbox");
    }

    pub fn answers(&mut self) {
        self.open("The numbers for November");
        // The buttons stand at the end, which a conversation has further down with each answer.
        self.tour.scroll("subject", 5000.);
        self.tour.click("reply");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(400));
        self.body("Thank you, I will look at it.");
        self.tour.shot("reply");
        self.tour.click("discard");
        self.tour.wait("confirm");
        self.tour.shot("discard");
        self.tour.click("confirm");
        self.tour.wait_gone("composer");
        self.tour.click("forward");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(700));
        self.address("to", GRACE);
        self.tour.shot("forward");
        self.send("Fwd: The numbers for November");
        self.away_said();
        self.tour.scroll("reply", -5000.);
        self.tour.click("forward-attached 0");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(500));
        self.tour.shot("forward-attached");
        self.tour.click("save-close");
        self.tour.wait_gone("composer");
        self.tour.pass(Duration::from_millis(900));
        self.tour.scroll("subject", 5000.);
        self.tour.click("reply-all");
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(400));
        self.tour.shot("reply-all");
        // What is put away is kept as a draft, as on the page.
        self.tour.keys("escape");
        self.tour.wait_gone("composer");
        self.back();
    }

    /// What is asked before a mail goes that seems not to be finished.
    pub fn warnings(&mut self) {
        let subject = format!("Forgotten {}", self.mark);
        self.compose();
        self.tour.click("send");
        self.tour.wait("problem");
        self.tour.shot("no-recipient");
        self.address("to", GRACE);
        self.tour.write("someone@elsewhere.example,");
        self.tour.wait("chosen someone@elsewhere.example");
        self.tour.pass(Duration::from_millis(300));
        self.tour.shot("outside-warning");
        self.tour.keys("backspace");
        self.body("Hello, ");
        self.tour.click("send");
        self.tour.wait("confirm");
        self.tour.shot("no-subject");
        self.tour.click("cancel");
        self.tour.wait_gone("confirm");
        self.write_in("subject", &subject);
        self.body("the file is attached.");
        self.tour.keys("secondary-enter");
        self.tour.wait("confirm");
        self.tour.shot("file-forgotten");
        self.tour.click("confirm");
        self.tour.wait_gone("composer");
        self.arrives(&subject);
        self.away_said();
    }

    /// Files of Drive as links, for those who may open them and those who may not.
    pub fn cards(&mut self) {
        let subject = format!("From Drive {}", self.mark);
        let path = self.folder.join(format!("shared {}.txt", self.mark));
        std::fs::write(&path, "For both of us.\n").unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        self.compose();
        self.address("to", GRACE);
        self.write_in("subject", &subject);
        self.body("Please have a look.");
        let tour = &mut self.tour;
        tour.click("insert-drive");
        tour.wait("drive-search");
        tour.pass(Duration::from_millis(700));
        tour.shot("drive");
        tour.click("drive-search");
        tour.write("notes");
        tour.pass(Duration::from_millis(900));
        tour.shot("drive-search");
        tour.answer([path]);
        tour.click("upload-to-drive");
        tour.wait("drive-chosen");
        tour.shot("drive-uploaded");
        tour.click("confirm");
        tour.wait(&format!("card {name}"));
        tour.wait(&format!("share {name}"));
        tour.shot("card");
        tour.click("send");
        tour.wait("access");
        tour.pass(Duration::from_millis(300));
        tour.shot("card-access");
        self.choose(
            "access-role",
            if self.chinese {
                "\u{8bc4}\u{8bba}"
            } else {
                "Comment"
            },
        );
        self.tour.click("confirm");
        self.tour.wait_gone("composer");
        self.arrives(&subject);
        self.away_said();
        self.folder("sent");
        self.open(&subject);
        self.tour.pass(Duration::from_millis(500));
        self.tour.shot("card-sent");
        self.back();
        self.folder("inbox");
    }

    /// The direct Drive shortcut opens a draft with the uploaded bytes and no link.
    pub fn attachment(&mut self) {
        let name = format!("Prices {}.csv", self.mark);
        let path = self.folder.join(&name);
        std::fs::write(&path, "office,total\nBerlin,134\n").unwrap();
        let api = self.tour.update(|_, cx| Workspace::of(cx).api.clone());
        let to = transfer::Destination {
            name: Some(name.clone()),
            ..Default::default()
        };
        let id = transfer::upload(&api, &path, &to, |_, _| true)
            .unwrap()
            .unwrap();
        let file = Shared::new(&id, "upload", &name);
        self.tour
            .update(move |window, cx| share::run(Action::Attachment, file, window, cx));
        self.tour.wait(&format!("attached {name}"));
        self.tour.wait_gone(&format!("card {name}"));
        self.tour.shot("shared-attachment");
        self.tour.click("save-close");
        self.tour.wait_gone("composer");
        self.folder("drafts");
        self.tour.click(&format!("message {name}"));
        self.tour.wait(&format!("attached {name}"));
        assert!(!self.tour.sees(&format!("card {name}")));
        self.discard();
        self.folder("inbox");
        self.call("drive.file.trash", json!({ "id": id }));
    }

    /// A file that is shared by mail from another app: the letter waits here with its name and its card.
    pub fn shared(&mut self) {
        let name = format!("Handed on {}", self.mark);
        let file = self.call("drive.folder.create", json!({ "name": name }));
        let id = file["id"].as_str().unwrap().to_owned();
        let shared = Shared::new(&id, "folder", &name);
        self.tour
            .update(move |window, cx| share::run(Action::Mail, shared, window, cx));
        self.tour.wait(&format!("card {name}"));
        self.tour.pass(Duration::from_millis(500));
        self.tour.shot("shared");
        self.address("to", GRACE);
        self.tour.click("send");
        self.tour.wait("access");
        self.tour.click("confirm");
        self.tour.wait_gone("composer");
        self.arrives(&name);
        self.away_said();
        self.call("drive.file.trash", json!({ "id": id }));
    }

    /// One mail for each, with their own names in it.
    pub fn merge(&mut self) {
        let subject = format!("For you {}", self.mark);
        self.compose();
        self.tour.click("merge-mode");
        self.tour.wait("row-address 1");
        self.write_in("subject", &subject);
        self.body("Dear {{name}} of {{company}}, welcome.");
        self.tour.click("paste-rows");
        self.tour.click("rows");
        for line in [
            format!("{GRACE},Grace,Harbor"),
            format!("{MINE},Ada,Northwind"),
        ] {
            self.tour.write(&line);
            self.tour.keys("enter");
        }
        self.tour.shot("merge-rows");
        self.tour.click("load-rows");
        self.tour.wait("row-address 2");
        self.tour.pass(Duration::from_millis(300));
        self.tour.shot("merge");
        self.tour.click("send");
        self.tour.wait_gone("composer");
        self.arrives(&subject);
        self.tour.shot("merge-sent");
        let mine = self.find(&subject, "inbox");
        assert_eq!(mine.len(), 1);
        let read = json!({ "mailbox": MINE, "message": mine[0]["id"] });
        let text = self.call("mail.thread.get", read).to_string();
        assert!(text.contains("Dear Ada of Northwind"), "{text}");
        self.away_said();
    }

    /// The help with writing: a draft, corrections, another tone.
    pub fn helped(&mut self) {
        self.compose();
        // What the merge said stands there for a moment.
        self.press("writing-help", "write");
        let tour = &mut self.tour;
        tour.shot("writing");
        tour.write("Ask Grace for lunch on Thursday");
        tour.click("write");
        tour.wait("proposal");
        tour.pass(Duration::from_millis(300));
        tour.shot("writing-proposal");
        tour.click("take-writing");
        tour.pass(Duration::from_millis(500));
        tour.shot("writing-taken");
        // A correction may not change a number, and the stand-in's text holds one.
        tour.click("body");
        tour.keys("secondary-a");
        tour.write("Hello Grace, are you fre on Thursday?");
        if !tour.sees("proofread") {
            tour.click("writing-help");
        }
        tour.click("proofread");
        tour.wait("proposal");
        tour.pass(Duration::from_millis(300));
        tour.shot("proofread");
        tour.click("close-writing");
        tour.click("writing-help");
        tour.click("refine shorten");
        tour.wait("proposal");
        tour.pass(Duration::from_millis(300));
        tour.shot("refined");
        tour.click("replace-writing");
        tour.pass(Duration::from_millis(300));
        self.discard();
    }
}
