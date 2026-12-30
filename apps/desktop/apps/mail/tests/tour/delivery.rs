//! What became of a sent message, for each kind of recipient the mail stand-in has: one of the workspace, one that is
//! tried again (`defer`), one that was tried long enough (`expire`) and one nobody knows. `OWS_TOUR_REFUSED=1` walks a
//! workspace that refuses to say (its `mail.delivery.get` fails).

use super::*;

impl Walk {
    pub fn delivery(&mut self) {
        let subject = format!("Delivery {}", self.mark);
        let to = |name: &str| format!("{name}@openworkspace.test");
        let (known, tried) = (to("bob"), to(&format!("defer-{}", self.mark)));
        let (late, lost) = (
            to(&format!("expire-{}", self.mark)),
            to(&format!("nobody-{}", self.mark)),
        );
        let (tried, late, lost) = (
            tried.to_lowercase(),
            late.to_lowercase(),
            lost.to_lowercase(),
        );
        let input = json!({
            "mailbox": MINE, "to": [&known, &tried, &late, &lost], "subject": subject,
            "text": "The crane comes at ten.",
        });
        self.call("mail.message.send", input);
        self.folder("sent");
        self.tour.wait(&format!("message {subject}"));
        self.open(&subject);
        if std::env::var("OWS_TOUR_REFUSED").is_ok() {
            self.tour.wait("delivery-problem");
            self.tour.shot("delivery-refused");
            return self.back();
        }
        self.tour.wait(&format!("delivery {known} delivered"));
        self.tour.wait(&format!("delivery {tried} retrying"));
        self.tour.wait(&format!("delivery {late} bounced"));
        self.tour.wait(&format!("delivery {lost} bounced"));
        assert!(!self.tour.sees("delivery-problem"));
        self.tour.shot("delivery");
        self.back();
        // One that the workspace did not send itself: it says that it does not know, and why.
        self.open("Re: Question about the invoice");
        self.tour.bring("no-delivery");
        self.tour.shot("delivery-unknown");
        self.back();
        self.folder("inbox");
    }
}
