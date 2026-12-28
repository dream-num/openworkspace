//! A link to a paragraph of a mail: it is marked and in view, or it is said why not.

use super::*;

impl Walk {
    /// Follows a link to a paragraph, given as its quote or its beginning.
    fn follow(&mut self, mailbox: &str, message: &str, say: &[(&str, &str)]) {
        let mut route = Route::of(["mail", "message", message]).with("mailbox", mailbox);
        for (name, value) in say {
            route = route.with(name, *value);
        }
        self.tour.update(|window, cx| open(route, window, cx));
        self.tour.wait("to-list");
        self.tour.pass(Duration::from_millis(900));
    }

    pub fn cited(&mut self) {
        // One of several messages, further down than the window shows.
        let found = self.find("Re: Rollout in January", "all");
        let id = found[0]["id"].as_str().unwrap().to_owned();
        let input = json!({ "mailbox": MINE, "message": id });
        let thread = self.call("mail.thread.get", input);
        let messages = thread["messages"].as_array().unwrap();
        let of = |back: usize| {
            let message = &messages[messages.len() - back];
            let text = message["text"].as_str().unwrap();
            let quoted = text.find("\n\n").unwrap() + 2;
            let start = text[..quoted].encode_utf16().count().to_string();
            let words = text.lines().next().unwrap().to_owned();
            (message["id"].as_str().unwrap().to_owned(), start, words)
        };
        let (id, _, words) = of(3);
        self.follow(MINE, &id, &[("part", "text/plain"), ("offset", "0")]);
        assert!(!self.tour.sees("cited"), "nothing is said where it stands");
        self.tour.wait("cited 0");
        self.tour.shot("cited");
        // What it answers is folded away, and opens for the mark.
        let (last, start, _) = of(1);
        self.follow(MINE, &last, &[("part", "text/plain"), ("offset", &start)]);
        assert!(!self.tour.sees("cited"));
        self.tour.wait("cited 0");
        self.tour.shot("cited-quoted");
        // Another mail that is opened from the list has no mark.
        self.back();
        self.open("Lunch on Thursday?");
        assert!(!self.tour.sees("cited 0"));
        self.back();

        // It stands elsewhere than the link says.
        let say = [("part", "text/plain"), ("offset", "1"), ("quote", &*words)];
        self.follow(MINE, &id, &say);
        self.tour.wait("cited 0");
        self.tour.wait("cited");
        self.tour.shot("cited-moved");

        // Words in a table of a letter that was laid out.
        let found = self.find("The numbers for November", "all");
        let table = found[0]["id"].as_str().unwrap().to_owned();
        let input = json!({ "mailbox": MINE, "message": table });
        let html = self.call("mail.thread.get", input)["messages"][0]["html"].take();
        let cell = html.as_str().unwrap().split("<td").nth(2).unwrap();
        let cell = cell.split(['>', '<']).nth(1).unwrap().trim().to_owned();
        let say = [("part", "text/html"), ("offset", "0"), ("quote", &*cell)];
        self.follow(MINE, &table, &say);
        self.tour.wait("cited 0");
        self.tour.shot("cited-table");

        // Nobody wrote that: the mail is shown, and it is said.
        let say = [
            ("part", "text/plain"),
            ("offset", "0"),
            ("quote", "never written"),
        ];
        self.follow(MINE, &id, &say);
        self.tour.wait("cited");
        assert!(!self.tour.sees("cited 0"));
        // The conversation stands at the mail that was named, and not at its own beginning.
        assert!(self.tour.sees("block 9") && !self.tour.sees("subject"));
        self.tour.shot("cited-gone");

        // A mail that is not there, and a mailbox of somebody else: nothing of it is shown.
        self.follow(MINE, "no-such-mail", &say);
        self.tour.wait("cited");
        assert!(!self.tour.sees("subject"));
        self.tour.shot("cited-deleted");
        self.follow("grace@openworkspace.test", &id, &say);
        self.tour.wait("cited");
        assert!(!self.tour.sees("subject"));
        self.tour.shot("cited-unreadable");
        self.back();
    }
}
