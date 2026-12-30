//! What may be given to whom: the rules of the page's `permissions.ts`, `ShareDialog.tsx` and `PublicLink.tsx`. The
//! workspace checks every one of them again. Here they decide what is offered, so that nobody chooses what is refused.

use crate::{
    access::{ROLES, rank},
    file::File,
};
use ows_ui::share::Policy;

/// What may be given in a conversation. Who manages a file is never decided by who is in one.
const SENT: [&str; 3] = ["viewer", "commenter", "editor"];
/// The kinds whose text can be read without an account.
const PUBLIC: [&str; 7] = ["doc", "smartdoc", "sheet", "slide", "board", "pdf", "base"];
/// The shortest and the longest password: `PASSWORD_MIN` and `PASSWORD_MAX` of `platform/core/src/accounts.ts`.
pub const PASSWORD: (usize, usize) = (8, 128);
pub const DAY: i64 = 86_400_000;

/// The roles the person may give: up to their own, and those that the thing has. Who has no role gives none. A
/// workspace without accounts names no role: everything is its one person's.
pub fn offered(file: &File, policy: Option<&Policy>) -> Vec<&'static str> {
    let mine = rank(file.role.as_deref().unwrap_or("manager"));
    let has = |role: &str| policy.is_none_or(|policy| policy.roles.contains(&role));
    let roles = ROLES.into_iter().filter(|role| rank(role) <= mine);
    roles.filter(|role| has(role)).collect()
}
/// The same for everyone in a conversation.
pub fn sent(file: Option<&File>, policy: Option<&Policy>) -> Vec<&'static str> {
    let Some(file) = file.filter(|file| file.capabilities.can_share) else {
        return vec![];
    };
    let mut roles = offered(file, policy);
    roles.retain(|role| SENT.contains(role));
    roles
}
/// The role somebody new has at first: the place's, or else the most that may be given.
pub fn first(offered: &[&'static str], wanted: &'static str) -> &'static str {
    if offered.contains(&wanted) {
        return wanted;
    }
    offered.last().copied().unwrap_or("viewer")
}

/// Whether the dialog has a part for a link that needs no account.
pub fn may_be_public(file: &File, is_delivered: bool) -> bool {
    file.capabilities.can_manage_access && !is_delivered && PUBLIC.contains(&file.kind.as_str())
}
/// What keeps a public link from being made with these. The days are checked before the password, as they stand.
pub fn public_link(days: &str, password: &str, most: i64, required: bool) -> Result<i64, Wrong> {
    let days = days.trim().parse::<i64>().map_err(|_| Wrong::Days)?;
    if !(1..=most).contains(&days) {
        return Err(Wrong::Days);
    }
    let long = password.chars().count();
    let (least, most) = PASSWORD;
    // The workspace counts a password without the spaces around it, and the longest with them.
    let short = password.trim().chars().count() < least;
    if (password.is_empty() && required) || (!password.is_empty() && (short || long > most)) {
        return Err(Wrong::Password);
    }
    Ok(days)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Days,
    Password,
}

/// The domains guests may come from, where the organization keeps such a list.
#[derive(Clone, Debug, Default)]
pub struct Trusted {
    pub only: bool,
    pub domains: Vec<String>,
}
impl Trusted {
    /// The domain of an address that keeps its owner out.
    pub fn blocks(&self, email: &str) -> Option<String> {
        let (_, domain) = email.split_once('@')?;
        let domain = domain.split('@').next()?.to_lowercase();
        (self.only && !domain.is_empty() && !self.domains.contains(&domain)).then_some(domain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::tests::file, file::Allowed};
    use ows_ui::share::Policy;

    fn of(role: &str) -> File {
        File {
            role: Some(role.into()),
            ..file("a", "doc", None)
        }
    }
    const FORM: Policy = Policy {
        roles: &["viewer", "editor", "manager"],
        first: "viewer",
        label: |role, _| role.to_owned().into(),
        hint: |_, _| None,
    };

    #[test]
    fn nobody_gives_more_than_they_have() {
        assert_eq!(offered(&of("commenter"), None), ["viewer", "commenter"]);
        assert_eq!(offered(&of("manager"), None), ROLES);
        assert_eq!(offered(&file("a", "doc", None), None), ROLES);
        assert_eq!(offered(&of("editor"), Some(&FORM)), ["viewer", "editor"]);
        assert_eq!(offered(&of("commenter"), Some(&FORM)), ["viewer"]);
        assert_eq!(first(&["viewer", "commenter"], "editor"), "commenter");
        assert_eq!(first(&["viewer", "editor"], "viewer"), "viewer");
        assert_eq!(first(&[], "editor"), "viewer");
    }

    #[test]
    fn a_conversation_never_manages_a_file() {
        assert_eq!(
            sent(Some(&of("manager")), None),
            ["viewer", "commenter", "editor"]
        );
        assert_eq!(
            sent(Some(&of("manager")), Some(&FORM)),
            ["viewer", "editor"]
        );
        let kept = File {
            capabilities: Allowed {
                can_share: false,
                ..Allowed::default()
            },
            ..of("editor")
        };
        assert!(sent(Some(&kept), None).is_empty() && sent(None, None).is_empty());
    }

    #[test]
    fn a_public_link_ends_and_has_its_password() {
        assert_eq!(public_link("1", "", 7, false), Ok(1));
        assert_eq!(public_link(" 7 ", "12345678", 7, true), Ok(7));
        for days in ["", "0", "8", "-1", "1.5", "two"] {
            assert_eq!(public_link(days, "12345678", 7, true), Err(Wrong::Days));
        }
        assert_eq!(public_link("1", "", 7, true), Err(Wrong::Password));
        assert_eq!(public_link("1", "1234567", 7, false), Err(Wrong::Password));
        assert_eq!(public_link("1", "  12345 ", 7, false), Err(Wrong::Password));
        let long = "a".repeat(129);
        assert_eq!(public_link("1", &long, 7, false), Err(Wrong::Password));
        assert!(may_be_public(&of("manager"), false) && !may_be_public(&of("manager"), true));
        assert!(!may_be_public(&file("a", "folder", None), false));
    }

    #[test]
    fn guests_come_from_trusted_domains_where_there_is_a_list() {
        let mut trusted = Trusted {
            only: true,
            domains: vec!["partner.example".into()],
        };
        assert_eq!(trusted.blocks("a@Partner.example"), None);
        assert_eq!(
            trusted.blocks("a@Other.example").as_deref(),
            Some("other.example")
        );
        assert_eq!(trusted.blocks("nobody"), None);
        trusted.only = false;
        assert_eq!(trusted.blocks("a@other.example"), None);
    }
}
