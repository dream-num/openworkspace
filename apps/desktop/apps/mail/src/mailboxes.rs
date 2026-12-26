//! Which of the person's mailboxes is opened, and which one they write from.

use crate::known::Mailbox;

/// Stands for the inboxes of all the person's mailboxes together, as in the page's addresses.
pub const ALL: &str = "__all__";

/// Whether a mailbox waits for the person to connect it again.
pub fn waits(mailbox: &Mailbox) -> bool {
    mailbox.state.as_deref() == Some("reconnect")
}
pub fn can_read(mailbox: &Mailbox) -> bool {
    mailbox.rights.read == Some(true)
}
pub fn can_send(mailbox: &Mailbox) -> bool {
    mailbox.rights.send_as == Some(true)
}

/// The mailbox the person mainly writes from: the one the server names, or else the first of their own.
pub fn primary(all: &[Mailbox]) -> Option<&Mailbox> {
    let mut able = all
        .iter()
        .filter(|mailbox| can_send(mailbox) && !waits(mailbox));
    able.clone()
        .find(|mailbox| mailbox.primary == Some(true))
        .or_else(|| able.find(|mailbox| mailbox.kind == "personal"))
}

/// The mailbox to open: the one that is open as long as it is there, then the one that was open last if it can still be
/// read, then the main one, then any that can be read. One that cannot is opened where there is no other: the server says
/// why it cannot.
pub fn to_open(all: &[Mailbox], open: &str, last: Option<&str>) -> Option<String> {
    let many = all.iter().filter(|mailbox| can_read(mailbox)).count() > 1;
    let there = |address: &str, still: fn(&Mailbox) -> bool| {
        let mut found = all.iter().filter(|mailbox| still(mailbox));
        address == ALL && many || found.any(|mailbox| mailbox.address == address)
    };
    if there(open, |_| true) {
        return Some(open.to_owned());
    }
    let last = last.filter(|last| there(last, |mailbox| can_read(mailbox) && !waits(mailbox)));
    last.map(str::to_owned).or_else(|| {
        let main = primary(all).or_else(|| all.iter().find(|mailbox| can_read(mailbox)));
        Some(main.or(all.first())?.address.clone())
    })
}

/// Which mailboxes a list is read from, that of one or that of all. One that waits to be connected again says so once,
/// above the list, and is not asked.
pub fn asked(all: &[Mailbox], open: &str) -> Vec<String> {
    if open == ALL {
        let asked = all
            .iter()
            .filter(|mailbox| can_read(mailbox) && !waits(mailbox));
        return asked.map(|mailbox| mailbox.address.clone()).collect();
    }
    let known = all.iter().find(|mailbox| mailbox.address == open);
    if known.is_some_and(waits) {
        vec![]
    } else {
        vec![open.to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mailbox by what may be done with it: `r` read, `s` send, `m` the main one, `w` waits to be connected again.
    fn mailbox(address: &str, kind: &str, may: &str) -> Mailbox {
        let mut mailbox = Mailbox {
            address: address.into(),
            kind: kind.into(),
            primary: may.contains('m').then_some(true),
            state: may.contains('w').then(|| "reconnect".into()),
            ..Default::default()
        };
        mailbox.rights.read = Some(may.contains('r'));
        mailbox.rights.send_as = Some(may.contains('s'));
        mailbox
    }
    fn named(all: &[Mailbox]) -> Option<&str> {
        primary(all).map(|mailbox| mailbox.address.as_str())
    }

    #[test]
    fn a_new_mail_is_written_from_the_main_mailbox() {
        let (own, second) = (
            mailbox("own", "personal", "rs"),
            mailbox("second", "personal", "rsm"),
        );
        let team = mailbox("team", "shared", "rs");
        assert_eq!(named(&[own.clone(), second]), Some("second"));
        // One that cannot send, or waits, is not it, and a shared one never.
        assert_eq!(
            named(&[mailbox("main", "personal", "rsmw"), own.clone()]),
            Some("own")
        );
        assert_eq!(named(&[mailbox("off", "personal", ""), own]), Some("own"));
        assert_eq!(named(&[team]), None);
    }

    #[test]
    fn the_mailbox_that_was_open_last_is_opened_as_long_as_it_can_be_read() {
        let all = [
            mailbox("team", "shared", "rs"),
            mailbox("own", "personal", "rsm"),
            mailbox("off", "personal", ""),
            mailbox("waits", "personal", "rsw"),
        ];
        let open = |now: &str, last| to_open(&all, now, last).unwrap();
        assert_eq!(open("", Some("team")), "team");
        assert_eq!(open("", Some(ALL)), ALL);
        for last in [None, Some("off"), Some("waits"), Some("gone")] {
            assert_eq!(open("", last), "own");
        }
        // What is open stays open while others come and go.
        assert_eq!(open("waits", Some("team")), "waits");
        assert_eq!(open("gone", None), "own");
        // All inboxes are there where there is more than one.
        assert_eq!(to_open(&all[1..3], ALL, None).unwrap(), "own");
        assert_eq!(to_open(&all[2..3], "", None).unwrap(), "off");
        assert_eq!(to_open(&[], "", None), None);
    }

    #[test]
    fn a_mailbox_that_waits_is_not_asked() {
        let all = [
            mailbox("own", "personal", "rs"),
            mailbox("off", "personal", ""),
            mailbox("waits", "personal", "rsw"),
        ];
        assert_eq!(asked(&all, ALL), ["own"]);
        assert_eq!(asked(&all, "off"), ["off"]);
        assert!(asked(&all, "waits").is_empty());
    }
}
