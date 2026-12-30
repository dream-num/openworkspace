//! The guided copy of a whole old mailbox, with the stand-ins of `OWS_TOUR_MAILS` as the old mailbox. The workspace is
//! told of an import worker that counts for some seconds, and loses one message the first time.

use super::{MINE, Walk};
use serde_json::{Value, json};
use std::time::Duration;

const OLD: &str = "grace@imap.test";

impl Walk {
    pub fn copies(&mut self) {
        let Ok(stand) = std::env::var("OWS_TOUR_MAILS") else {
            return;
        };
        let stand: Value = serde_json::from_str(&stand).unwrap();
        self.end_copies();
        self.setting("settings-import");
        self.near("import-copy");
        self.tour.click("import-copy");
        self.near("copy-prepare");
        self.tour.shot("copy");
        // A service that is known brings its server, and is signed in to in the browser.
        self.choose_in("copy-service", "Gmail");
        self.fill("copy-address", "ann@gmail.example");
        self.near("copy-prepare");
        self.tour.shot("copy-service");
        self.tour.click("copy-prepare");
        self.near("copy awaiting_source");
        self.near("copy-by-hand");
        self.tour.shot("copy-gmail");
        self.tour.opened();
        self.tour.click("copy-authorize");
        self.near("copy-away");
        let sent = self.tour.opened();
        assert!(
            sent.iter().any(|to| to.contains("/google/authorize")),
            "{sent:?}"
        );
        self.near("copy-by-hand");
        self.tour.shot("copy-away");
        self.tour.click("copy-by-hand");
        self.tour.pass(Duration::from_millis(300));
        self.near("copy-test");
        self.tour.shot("copy-by-hand");
        self.end_copy();

        // One's own server: prepared, signed in to, started, stopped, gone on with, tried again and ended.
        let (own, plain) = if self.chinese {
            (
                "\u{5176}\u{4ed6} IMAP \u{670d}\u{52a1}\u{5668}",
                "\u{672a}\u{52a0}\u{5bc6}\u{7684}\u{672c}\u{673a}\u{6d4b}\u{8bd5}\u{670d}\u{52a1}\u{5668}",
            )
        } else {
            ("Other IMAP server", "Unencrypted local test server")
        };
        self.choose_in("copy-service", own);
        self.choose_in("copy-security", plain);
        self.fill("copy-address", OLD);
        self.fill("copy-host", "127.0.0.1");
        self.fill("copy-port", &stand["imap"].to_string());
        self.near("copy-prepare");
        self.tour.click("copy-prepare");
        self.near("copy awaiting_source");
        self.fill("copy-secret", "wrong");
        self.near("copy-test");
        self.tour.click("copy-test");
        self.near("settings-problem");
        self.tour.shot("copy-refused");
        self.fill("copy-secret", "imap-app-password");
        self.near("copy-test");
        self.tour.shot("copy-login");
        self.tour.click("copy-test");
        self.near("copy ready");
        self.near("copy-run");
        self.tour.shot("copy-ready");
        self.tour.click("copy-run");
        self.tour.wait("copied running INBOX");
        self.near("copy-end");
        self.tour.shot("copy-running");
        self.tour.click("copy-stop");
        self.tour.wait("copy stopped");
        self.near("copy-end");
        self.tour.shot("copy-stopped");
        self.tour.click("copy-run");
        self.tour.wait("copy failed");
        self.near("copy-end");
        self.tour.shot("copy-failed");
        self.tour.click("copy-retry");
        self.tour.wait("copy complete");
        self.near("copy-end");
        self.tour.shot("copy-complete");
        self.end_copy();
        self.tour.shot("copy-ended");
        let known = self.call("mail.import.personal.list", json!({ "target": MINE }));
        let all = known["imports"].as_array().unwrap();
        assert!(all.iter().all(|one| one["state"] == "ended"), "{known}");
        self.close_setting();
    }

    /// Ends what a walk that broke off left.
    fn end_copies(&mut self) {
        let known = self.call("mail.import.personal.list", json!({ "target": MINE }));
        for one in known["imports"].as_array().unwrap() {
            if one["state"] != "ended" && one["pending"] != "end" {
                let input = json!({ "id": one["id"], "revision": one["revision"], "target": MINE });
                self.call("mail.import.personal.end", input);
            }
        }
    }
    /// Scrolls the dialog until something stands well in it, which may still be on its way.
    fn near(&mut self, name: &str) {
        self.tour.bring(name);
        self.tour.pass(Duration::from_millis(250));
    }
    fn choose_in(&mut self, field: &str, choice: &str) {
        self.near(field);
        self.choose(field, choice);
    }
    fn end_copy(&mut self) {
        self.near("copy-end");
        self.tour.click("copy-end");
        self.near("copy-erase");
        self.near("copy-erase");
        self.tour.shot("copy-end");
        self.tour.click("copy-erase");
        self.tour.wait_gone("copy-end");
        self.tour.pass(Duration::from_millis(300));
    }
}
