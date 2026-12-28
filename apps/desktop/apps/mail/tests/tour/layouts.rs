//! A draft from elsewhere that holds a table and other layout: the text around it is edited, and they stay.

use super::*;

const TABLE: &str = "<table border=\"1\" cellpadding=\"6\"><tbody><tr><th>Office</th><th>Plan</th></tr>\
    <tr><td>Berlin</td><td style=\"text-align:right\">120</td></tr>\
    <tr><td>Lisbon</td><td style=\"text-align:right\">90</td></tr></tbody></table>";
const BOX: &str = "<table width=\"100%\" bgcolor=\"#1a4f8b\"><tbody><tr><td align=\"center\" \
    style=\"padding:16px\"><font color=\"#ffffff\">Northwind</font></td>\
    <td><table><tbody><tr><td>one</td><td>two</td></tr></tbody></table></td></tr></tbody></table>";

impl Walk {
    /// What the mailbox has of a draft.
    fn draft(&mut self, subject: &str) -> Value {
        let found = self.find(subject, "drafts");
        assert_eq!(found.len(), 1, "one draft is kept");
        let input = json!({ "mailbox": MINE, "draft": found[0]["id"] });
        self.call("mail.draft.get", input)["draft"].take()
    }

    pub fn layouts(&mut self) {
        let subject = format!("The plan by office {}", self.mark);
        let html = format!(
            "<h2>Plan</h2><p>Hi Bob,</p><p>the numbers <b>by office</b>:</p>{TABLE}<p>See you</p>{BOX}<p>Ada</p>"
        );
        let text = "Plan\n\nHi Bob,\n\nthe numbers by office:\n\nOffice Plan\nBerlin 120\nLisbon 90\n\nSee you\n\nAda";
        let input = json!({ "mailbox": MINE, "subject": subject, "text": text, "html": html,
            "to": ["bob@openworkspace.test"] });
        self.call("mail.draft.save", input);

        self.folder("drafts");
        self.tour.click(&format!("message {subject}"));
        self.tour.wait("body");
        self.tour.pass(Duration::from_millis(700));
        let (table, layout) = if self.chinese {
            ("\u{8868}\u{683c}", "\u{7248}\u{5f0f}")
        } else {
            ("Table", "Layout")
        };
        self.tour.wait(&format!("layout {table}"));
        self.tour.shot("kept");
        self.tour.click("preview");
        self.tour.wait("preview");
        self.tour.pass(Duration::from_millis(400));
        self.tour.shot("kept-preview");
        self.tour.keys("escape");
        self.tour.pass(Duration::from_millis(400));

        // Words are written at the beginning, and the table is still the same.
        self.tour.click("body");
        self.tour.keys(if cfg!(target_os = "macos") {
            "cmd-up"
        } else {
            "ctrl-home"
        });
        self.tour.write("New ");
        self.tour.wait("kept");
        self.tour.pass(Duration::from_secs(3));
        let kept = self.draft(&subject);
        let html = kept["html"].as_str().unwrap();
        assert!(html.contains("New Plan</h2>"), "{html}");
        assert!(html.contains(TABLE), "{html}");
        assert!(html.contains("Northwind"), "{html}");
        assert!(kept["text"].as_str().unwrap().contains("Berlin\t120"));

        // One is taken out, and comes back.
        let away = format!("take-out {layout}");
        self.tour.bring(&away);
        self.tour.shot("kept-below");
        self.tour.click(&away);
        self.tour.wait_gone(&format!("layout {layout}"));
        self.tour.shot("kept-one-less");
        self.tour.keys("secondary-z");
        self.tour.pass(Duration::from_millis(400));
        // With the bar of looks open it stands further down than the table leaves room for.
        self.tour.scroll(&format!("layout {table}"), 400.);
        self.tour.wait(&format!("layout {layout}"));
        self.tour.keys("secondary-shift-z");
        self.tour.wait_gone(&format!("layout {layout}"));
        self.tour.pass(Duration::from_secs(3));
        let html = self.draft(&subject)["html"].take();
        let html = html.as_str().unwrap();
        assert!(
            html.contains(TABLE) && !html.contains("Northwind"),
            "{html}"
        );
        self.discard();
        self.folder("inbox");
    }
}
