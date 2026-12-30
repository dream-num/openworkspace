//! A mailbox the person already has, added and connected again, at the stand-ins the repository's tests have for the mail
//! services (`tests/support/mail-providers.mjs`). `OWS_TOUR_MAILS` holds the line that program says when it starts, and
//! the workspace is told of it as `tests/mail.spec.ts` does.

use super::{MINE, Walk};
use gpui::{point, px};
use ows_ui::{Route, workspace::open};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

/// The mailboxes this part connects.
const OTHERS: [&str; 3] = ["grace@imap.test", "ada@gmail.test", "ada@contoso.test"];

#[test]
#[ignore = "needs a workspace that offers IMAP"]
fn invalid_ports_keep_the_server_rows_in_place() {
    let _alone = super::ALONE.lock();
    let entries = vec![ows_mail::entry()];
    let Some(mut tour) = ows_shell::testing::tour(
        "mail-ports",
        "clear:light",
        ows_ui::Language::Chinese,
        (1360., 860.),
        entries,
    ) else {
        return;
    };
    let setup = Route::of(["mail"]).with("setup", "1");
    tour.update(|window, cx| open(setup, window, cx));
    tour.wait("way imap");
    tour.pass(Duration::from_millis(400));
    tour.click("way imap");
    tour.wait("add-address");
    for (field, valid) in [("imap-port", "993"), ("smtp-port", "587")] {
        tour.bring(field);
        tour.click(field);
        tour.pass(Duration::from_millis(300));
        let bounds = tour.wait(field);
        tour.keys("secondary-a backspace");
        tour.pass(Duration::from_millis(300));
        assert_eq!(tour.wait(field), bounds);
        tour.write("65536");
        assert_eq!(tour.wait(field), bounds);
        tour.keys("secondary-a");
        tour.write(valid);
    }
}

/// Where a page sends the browser on to.
fn sent_on(address: &str, cookie: &str) -> String {
    let rest = address.strip_prefix("http://").expect("a plain address");
    let (host, path) = rest.split_once('/').expect("a path");
    let mut stream = TcpStream::connect(host).expect("the service answers");
    write!(
        stream,
        "GET /{path} HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let to = answer.lines().find_map(|line| {
        let (name, to) = line.split_once(": ")?;
        name.eq_ignore_ascii_case("location").then(|| to.to_owned())
    });
    to.unwrap_or_else(|| panic!("no redirection: {answer}"))
}

impl Walk {
    pub fn adding(&mut self) {
        let Ok(stand) = std::env::var("OWS_TOUR_MAILS") else {
            return;
        };
        let stand: Value = serde_json::from_str(&stand).unwrap();
        self.leave_others();
        self.recommended();
        self.by_servers(&stand);
        self.by_browser("way gmail", "Hello in Gmail");
        self.by_browser("way microsoft", "Hello at Contoso");
        self.shared_with();
        self.again(&stand);
        self.by_settings();
        self.leave_others();
        self.tour.wait_gone("reconnect");
        self.tour.wait("mailboxes");
    }
    /// Takes away what a walk connected, this one or one that broke off.
    fn leave_others(&mut self) {
        let all = self.call("mail.account.list", json!({}));
        for account in all["accounts"].as_array().unwrap() {
            let address = &account["address"];
            // One that was opened through another goes with it.
            if account["via"].is_null() && OTHERS.iter().any(|one| address == one) {
                self.call("mail.account.remove", json!({ "address": address }));
            }
        }
        self.tour.pass(Duration::from_millis(900));
    }
    fn add(&mut self) {
        self.tour.click("mailboxes");
        self.tour.wait(&format!("mailbox {MINE}"));
        self.tour.pass(Duration::from_millis(300));
        if !self.tour.sees("add-mailbox") {
            self.tour.scroll(&format!("mailbox {MINE}"), 900.);
            self.tour.pass(Duration::from_millis(300));
        }
        self.tour.click("add-mailbox");
        self.tour.wait("way gmail");
        self.tour.pass(Duration::from_millis(400));
    }
    /// Writes over what a field holds.
    pub fn fill(&mut self, field: &str, text: &str) {
        self.tour.bring(field);
        self.tour.click(field);
        self.tour.keys("secondary-a");
        self.tour.write(text);
    }

    /// The servers the organization recommends, looked at only: nobody signs in to them. A link opens the dialog too.
    fn recommended(&mut self) {
        let setup = Route::of(["mail"]).with("setup", "1");
        self.tour.update(|window, cx| open(setup, window, cx));
        self.tour.wait("way gmail");
        if self.tour.sees("work-mail") {
            self.tour.click("work-mail");
            self.tour.wait("recommended");
            self.tour.shot("add-recommended");
            self.tour.click("advanced");
            self.tour.wait("imap-host");
            self.tour.shot("add-recommended-servers");
            self.tour.click("back");
            self.tour.wait("way gmail");
        }
        self.tour.keys("escape");
        self.tour.wait_gone("way gmail");
    }

    fn by_servers(&mut self, stand: &Value) {
        self.add();
        self.tour.shot("add");
        self.tour.click("way imap");
        self.tour.wait("add-address");
        self.tour.pass(Duration::from_millis(300));
        // An address of a service that is known brings its servers.
        self.tour.write("ann@foxmail.com");
        self.tour.wait("detected");
        self.tour.shot("add-known");
        self.tour.click("fill icloud");
        self.tour.pass(Duration::from_millis(200));
        self.tour.shot("add-filled");
        self.write_servers(stand);
        self.tour.shot("add-servers");
        // The first password is wrong: the server says so, and the form keeps the rest.
        self.fill("add-password", "wrong");
        self.fill("smtp-port", "65536");
        self.tour.click("submit");
        self.tour.pass(Duration::from_millis(300));
        assert!(!self.tour.sees("add-problem"));
        self.fill("smtp-port", &stand["smtp"].to_string());
        self.tour.click("submit");
        self.tour.wait("add-problem");
        self.tour.shot("add-refused");
        self.fill("add-password", "imap-app-password");
        self.tour.keys("enter");
        self.tour.wait_gone("submit");
        self.tour.wait("message Plan by IMAP");
        self.tour.shot("added");
        // The same mailbox, signed in to on the organization's page.
        self.leave_others();
        self.add();
        self.tour.opened();
        self.tour.click("way imap");
        self.tour.wait("add-address");
        self.write_servers(stand);
        self.tour.bring("method");
        let method = self.tour.wait("method");
        let second = method.bottom_left() + point(px(12.), px(-10.));
        self.tour.click_at(second);
        self.tour.wait_gone("add-password");
        self.tour.click("submit");
        self.tour.wait("signing-in");
        self.tour.shot("add-signs-in");
        self.sign_in();
        self.tour.wait_gone("signing-in");
        self.tour.wait("message Plan by IMAP");
    }
    /// Writes the stand-in's servers over whatever is filled in.
    fn write_servers(&mut self, stand: &Value) {
        self.fill("add-address", "grace@imap.test");
        for server in ["imap", "smtp"] {
            let none = if self.chinese {
                "\u{65e0}\u{ff08}\u{4ec5}\u{9650}\u{672c}\u{673a}\u{ff09}"
            } else {
                "None (this machine only)"
            };
            self.fill(&format!("{server}-host"), "127.0.0.1");
            self.choose(&format!("{server}-security"), none);
            self.fill(&format!("{server}-port"), &stand[server].to_string());
        }
    }
    /// Signs in as the person's browser would, which has their session.
    fn sign_in(&mut self) {
        let address = self.tour.opened().pop().expect("the browser opens");
        let (_, cookie) = ows_ui::tour::Tour::at().unwrap();
        let back = sent_on(&address, "");
        let to = sent_on(&back, &cookie);
        assert!(to.contains("/inbox"), "{to}");
    }
    fn by_browser(&mut self, way: &str, subject: &str) {
        self.add();
        self.tour.opened();
        self.tour.click(way);
        self.tour.wait("signing-in");
        self.tour.shot("add-in-browser");
        self.sign_in();
        // The dialog closes by itself, and the mailbox is open.
        self.tour.wait_gone("signing-in");
        self.tour.wait(&format!("message {subject}"));
        self.tour.shot("added-in-browser");
    }
    fn shared_with(&mut self) {
        self.add();
        self.tour.bring("way shared");
        self.tour.shot("add-more");
        self.tour.click("way shared");
        self.tour.wait("found team@contoso.test");
        self.tour.shot("add-shared");
        self.tour.click("open team@contoso.test");
        self.tour.wait("message A question for the team");
        self.tour.shot("added-shared");
        self.add();
        self.tour.bring("way delegated");
        self.tour.click("way delegated");
        self.tour.wait("other-address");
        self.tour.write("ceo@gmail.test");
        self.tour.click("submit");
        self.tour.wait("add-problem");
        self.tour.shot("add-delegated");
        self.tour.click("back");
        self.tour.wait("way gmail");
        self.tour.keys("escape");
        self.tour.wait_gone("way gmail");
    }
    /// The service ended the sign-in: the mailbox says so, and is connected again where it says it.
    fn again(&mut self, stand: &Value) {
        let http = stand["http"].as_str().unwrap();
        for act in ["revoke", "expire"] {
            let body = json!({ "provider": "gmail", "address": "ada@gmail.test" }).to_string();
            let host = http.strip_prefix("http://").unwrap();
            let mut stream = TcpStream::connect(host).unwrap();
            write!(
                stream,
                "POST /control/{act} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            assert!(answer.contains(" 200 "), "{answer}");
        }
        self.tour.click("mailboxes");
        self.tour.click("mailbox ada@gmail.test");
        // The mailbox itself says that it waits, and nothing else has to be closed.
        self.tour.click("refresh");
        self.tour.wait("reconnect");
        self.tour.shot("waits");
        assert!(!self.tour.sees("toast-close"));
        self.tour.opened();
        self.tour.click("reconnect");
        self.tour.wait("way gmail");
        self.tour.shot("reconnect");
        self.tour.click("way gmail");
        self.tour.wait("signing-in");
        self.sign_in();
        self.tour.wait_gone("signing-in");
        self.tour.wait_gone("reconnect");
        self.tour.shot("reconnected");
        // It is read again where its messages are.
        self.tour.click("refresh");
        self.tour.pass(Duration::from_millis(900));
        self.tour.hover("refresh");
        self.tour.pass(Duration::from_millis(900));
        self.tour.shot("refreshed");
    }
    /// The settings lead to another mailbox, also over all of them, and take the one that is open away.
    fn by_settings(&mut self) {
        let menu = |walk: &mut Self, shot: &str| {
            walk.tour.click("mail-settings");
            walk.tour.wait("settings-add");
            walk.tour.pass(Duration::from_millis(300));
            walk.tour.shot(shot);
        };
        self.tour.click("mailboxes");
        self.tour.click("mailbox __all__");
        self.tour.pass(Duration::from_millis(900));
        menu(self, "settings-of-all");
        assert!(!self.tour.sees("disconnect"));
        self.tour.click("settings-add");
        self.tour.wait("way gmail");
        self.tour.keys("escape");
        self.tour.wait_gone("way gmail");
        self.tour.click("mailboxes");
        self.tour.click("mailbox ada@gmail.test");
        self.tour.wait("message Hello in Gmail");
        menu(self, "settings-of-one");
        self.tour.click("disconnect");
        self.tour.wait("confirm");
        self.tour.pass(Duration::from_millis(300));
        self.tour.shot("disconnect");
        self.tour.click("confirm");
        self.tour.wait_gone("message Hello in Gmail");
        self.tour.click("mailboxes");
        self.tour.wait(&format!("mailbox {MINE}"));
        assert!(!self.tour.sees("mailbox ada@gmail.test"));
        self.tour.click(&format!("mailbox {MINE}"));
        self.tour.wait("message Budget, draft 3");
    }
}
