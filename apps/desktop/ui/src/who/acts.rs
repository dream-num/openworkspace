//! Reading a card, and what it offers: how to reach whom it shows. What another app does is a place of that app.

use super::{Card, Kind};
use gpui::{App, EntityId, Global};
use ows_api::{
    Value,
    contacts::{AddressbookResolve, AddressbookResolveInput},
    mail::{MailboxList, MailboxListInput},
    organization::{PeopleGet, PeopleGetInput},
};
use ows_client::{Api, api::Answer};
use serde_json::json;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// As long as the page keeps a card. A name that is passed again asks for nothing.
const KEPT: Duration = Duration::from_secs(60);

/// What was read for cards lately, in the workspace it is from.
#[derive(Default)]
pub(super) struct Lately {
    of: Option<EntityId>,
    cards: HashMap<String, (Instant, Option<Card>)>,
    /// Whether the person has a mailbox to send from.
    writes: Option<(Instant, bool)>,
    phone: Option<(Instant, Telephone)>,
}
impl Global for Lately {}

impl Lately {
    pub fn here(cx: &mut App) -> &mut Self {
        let hub = super::hub(cx);
        let kept = cx.default_global::<Self>();
        if kept.of != Some(hub) {
            *kept = Self {
                of: Some(hub),
                ..Self::default()
            };
        }
        kept
    }
    /// What is known of somebody: nothing yet, or that the person may not find them, or their card.
    pub fn card(&self, id: &str) -> Option<Option<Card>> {
        let (at, card) = self.cards.get(id)?;
        (at.elapsed() < KEPT).then(|| card.clone())
    }
    pub fn keep(&mut self, id: String, card: Option<Card>) {
        self.cards.retain(|_, (at, _)| at.elapsed() < KEPT);
        self.cards.insert(id, (Instant::now(), card));
    }
    /// After the person changed something about one.
    pub fn forget(&mut self) {
        self.cards.clear();
    }
    pub fn writes(&mut self) -> &mut Option<(Instant, bool)> {
        &mut self.writes
    }
    pub fn phone(&mut self) -> &mut Option<(Instant, Telephone)> {
        &mut self.phone
    }
}
pub(super) fn fresh<T: Clone>(kept: &Option<(Instant, T)>) -> Option<T> {
    let (at, value) = kept.as_ref()?;
    (at.elapsed() < KEPT).then(|| value.clone())
}

/// Reads who somebody is: from the address book, which knows contacts as well, or from the directory where the
/// workspace has no Contacts. Of whoever is only written to, `id` is the address.
pub(super) fn find(api: &Api, contacts: bool, id: String, address: bool) -> Answer<Option<Card>> {
    if contacts {
        let one = Some(vec![id.clone()]);
        let (ids, emails) = if address { (None, one) } else { (one, None) };
        let input = AddressbookResolveInput { ids, emails };
        match api.call::<AddressbookResolve>(&input) {
            Ok(found) => return Ok(found.entries.into_iter().next().map(Card::from)),
            Err(error) if is_missing(error.code()) => {}
            Err(error) => return Err(error),
        }
    }
    // A colon stands in the ids of contacts alone.
    if address || id.contains(':') {
        return Ok(None);
    }
    let found = api.call::<PeopleGet>(&PeopleGetInput { ids: vec![id] })?;
    Ok(found.people.into_iter().next().map(Card::from))
}
fn is_missing(code: &str) -> bool {
    matches!(code, "not_found" | "not_enabled" | "not_configured")
}

pub(super) fn may_write(api: &Api) -> Answer<bool> {
    let found = api.call::<MailboxList>(&MailboxListInput {})?;
    Ok(found.mailboxes.iter().any(|mailbox| {
        mailbox.rights.send_as == Some(true) && mailbox.state.as_deref() != Some("reconnect")
    }))
}

/// The extensions of the organization, for whoever has one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Telephone {
    pub number: String,
    pub ready: bool,
    /// By the ids of the members: the number, and whether it does not ring yet.
    others: HashMap<String, (String, bool)>,
}
impl Telephone {
    pub fn read(api: &Api) -> Answer<Self> {
        Ok(Self::of(&api.call_value("rtc.phone.status", &json!({}))?))
    }
    fn of(status: &Value) -> Self {
        let number = status["number"].as_str().unwrap_or_default();
        if status["enabled"] != true || number.is_empty() {
            return Self::default();
        }
        let others = status["extensions"].as_array().into_iter().flatten();
        let others = others.filter_map(|one| {
            let number = one["number"].as_str()?.to_owned();
            Some((
                one["user"].as_str()?.to_owned(),
                (number, one["inactive"] == true),
            ))
        });
        Self {
            number: number.to_owned(),
            ready: status["ready"] == true,
            others: others.collect(),
        }
    }
    pub fn extension(&self, user: &str) -> Option<(&str, bool)> {
        let (number, inactive) = self.others.get(user)?;
        Some((number, *inactive))
    }
}

/// What a card offers for whom it shows, in the page's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Message,
    /// What was written with somebody who left. Nobody writes to them any more.
    History,
    Mail,
    Schedule,
    Call,
    Keep,
    Groups,
    Copy,
}
/// What the workspace and the person have for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Has {
    pub chat: bool,
    pub calendar: bool,
    pub writes: bool,
    pub history: bool,
    pub calls: bool,
}
pub(super) fn acts(card: &Card, has: Has) -> Vec<Act> {
    let person = card.kind == Kind::Person;
    let reached = person || card.kind == Kind::Group;
    let email = reached && card.email.is_some() && !card.former();
    let other = card.source.as_deref() == Some("other") && card.contact.is_some();
    let offered = [
        (Act::Message, person && !card.former() && has.chat),
        (Act::History, card.former() && has.chat && has.history),
        (Act::Mail, email && has.writes),
        (Act::Schedule, email && has.calendar),
        (Act::Call, person && !card.former() && has.calls),
        (
            Act::Keep,
            person && !card.former() && other && !card.in_contacts,
        ),
        (Act::Groups, card.own_groups().next().is_some()),
        (Act::Copy, card.email.is_some() && !card.former()),
    ];
    let offered = offered.into_iter().filter(|(_, offered)| *offered);
    offered.map(|(act, _)| act).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Has = Has {
        chat: true,
        calendar: true,
        writes: true,
        history: true,
        calls: true,
    };

    #[test]
    fn a_card_offers_what_reaches_them() {
        let member = Card {
            source: Some("directory".into()),
            ..Card::person("grace", "Grace").email(Some("grace@example.org".into()))
        };
        assert_eq!(
            acts(&member, ALL),
            [Act::Message, Act::Mail, Act::Schedule, Act::Call, Act::Copy]
        );
        let few = Has {
            chat: true,
            ..Has::default()
        };
        assert_eq!(acts(&member, few), [Act::Message, Act::Copy]);
        let nameless = Card {
            email: None,
            ..member.clone()
        };
        assert_eq!(acts(&nameless, ALL), [Act::Message, Act::Call]);
        let gone = Card {
            state: Some("departed".into()),
            ..member.clone()
        };
        assert_eq!(acts(&gone, ALL), [Act::History]);
        let group = Card::group("g", "Design").email(Some("design@example.org".into()));
        assert_eq!(acts(&group, ALL), [Act::Mail, Act::Schedule, Act::Copy]);
        assert_eq!(acts(&Card::agent("a", "Scout", None), ALL), []);
    }

    #[test]
    fn somebody_written_to_once_can_be_kept() {
        let other = |kept| Card {
            source: Some("other".into()),
            contact: Some("c".into()),
            in_contacts: kept,
            ..Card::person("other:c", "Lin")
        };
        let calls = Has::default();
        assert_eq!(acts(&other(false), calls), [Act::Keep]);
        assert_eq!(acts(&other(true), calls), []);
    }

    #[test]
    fn an_extension_is_for_whoever_has_one() {
        let status = |enabled: bool| {
            json!({ "enabled": enabled, "ready": true, "number": "1001", "extensions": [
                { "user": "grace", "number": "1002" },
                { "user": "alan", "number": "1003", "inactive": true },
            ] })
        };
        let phone = Telephone::of(&status(true));
        assert_eq!(phone.extension("grace"), Some(("1002", false)));
        assert_eq!(phone.extension("alan"), Some(("1003", true)));
        assert_eq!(phone.extension("ada"), None);
        assert_eq!(Telephone::of(&status(false)).extension("grace"), None);
    }
}
