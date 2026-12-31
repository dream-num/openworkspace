//! A folder page or conversation is stored in full. Only versions go back to the server on the
//! next read, and the server supplies the new order even when every message is already here.

use crate::known::{Mailbox, Thread};
use crate::mailboxes::{can_read, waits};
use ows_api::mail::{
    MessageSearch, MessageSearchInput, MessageSearchOutput, ThreadGet, ThreadGetInput,
};
use ows_client::Api;
use ows_ui::{Answer, CallError};
use std::collections::HashMap;

pub fn scope(mailbox: &Mailbox) -> Option<&str> {
    if mailbox.kind == "personal" && can_read(mailbox) && !waits(mailbox) {
        mailbox.cache_scope.as_deref()
    } else {
        None
    }
}

fn merge<T>(
    versions: Option<&[String]>,
    changes: Vec<T>,
    previous: Option<(Vec<String>, Vec<T>)>,
) -> Answer<Vec<T>> {
    let Some(order) = versions else {
        return Ok(changes);
    };
    let (keys, rows) = previous.unwrap_or_default();
    let mut held: HashMap<_, _> = keys.into_iter().zip(rows).collect();
    let mut changes = changes.into_iter();
    let mut result = Vec::with_capacity(order.len());
    let invalid = || CallError::Unreadable("Incomplete mail delta".into());
    for key in order {
        let next = held
            .remove(key)
            .or_else(|| changes.next())
            .ok_or_else(invalid)?;
        result.push(next);
    }
    if changes.next().is_some() {
        return Err(invalid());
    }
    Ok(result)
}

pub fn keep_page(page: &MessageSearchOutput) -> bool {
    page.versions
        .as_ref()
        .is_some_and(|keys| keys.len() == page.messages.len())
        && page
            .messages
            .iter()
            .all(|message| message.cards.as_ref().is_none_or(Vec::is_empty))
}

pub fn page(
    api: &Api,
    mut input: MessageSearchInput,
    old: Option<MessageSearchOutput>,
) -> Answer<MessageSearchOutput> {
    let old = old.filter(|page| {
        page.mailbox == input.mailbox && page.position == input.position.unwrap_or_default()
    });
    input.known_versions = Some(
        old.as_ref()
            .and_then(|page| page.versions.clone())
            .unwrap_or_default(),
    );
    let mut next = api.call::<MessageSearch>(&input)?;
    next.messages = merge(
        next.versions.as_deref(),
        next.messages,
        old.map(|page| (page.versions.unwrap_or_default(), page.messages)),
    )?;
    Ok(next)
}

pub fn keep_thread(thread: &Thread) -> bool {
    thread
        .versions
        .as_ref()
        .is_some_and(|keys| keys.len() == thread.messages.len())
        && thread
            .messages
            .iter()
            .all(|message| message.cards.as_ref().is_none_or(Vec::is_empty))
}

pub fn thread(api: &Api, mut input: ThreadGetInput, old: Option<Thread>) -> Answer<Thread> {
    input.known_versions = Some(
        old.as_ref()
            .and_then(|thread| thread.versions.clone())
            .unwrap_or_default(),
    );
    let mut next = api.call::<ThreadGet>(&input)?;
    next.messages = merge(
        next.versions.as_deref(),
        next.messages,
        old.map(|thread| (thread.versions.unwrap_or_default(), thread.messages)),
    )?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_sets_the_order_and_missing_rows_disappear() {
        let held = (vec!["a".into(), "b".into(), "c".into()], vec![1, 2, 3]);
        let order = ["c".into(), "d".into(), "a".into()];
        assert_eq!(merge(Some(&order), vec![4], Some(held)).unwrap(), [3, 4, 1]);
        assert!(merge(Some(&order), vec![1], None).is_err());
        assert!(merge(Some(&[]), vec![1], None).is_err());
        assert_eq!(merge(None, vec![5], None).unwrap(), [5]);
    }
}
