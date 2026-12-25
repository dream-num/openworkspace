//! What waits for a decision, in the words the widget shows, and the order it stands in.

use crate::words::{source, text, title};
use gpui::{App, SharedString};
use ows_api::notifications::attention_list::{Action, Actor, Item};
use ows_ui::{When, Words, money, texts::grouped};

const HOUR: i64 = 3_600_000;
/// The longest number whose every digit is kept.
const DIGITS: usize = 15;

/// One decision.
#[derive(Clone, Default)]
pub struct Ask {
    pub id: String,
    pub question: SharedString,
    pub text: Option<SharedString>,
    pub source: SharedString,
    /// The figure it turns on, and what that is.
    pub figure: Option<(SharedString, SharedString)>,
    pub by: Option<Actor>,
    pub due: Option<i64>,
    /// What was asked has to be read in full before it can be accepted.
    pub review: bool,
    pub item: Item,
}
impl Ask {
    pub fn of(item: &Item, cx: &App) -> Self {
        let language = cx.language();
        let source = source(language, item);
        let effect = item.effect.as_ref();
        let amounts = item.facts.as_ref().and_then(|facts| facts.amounts.as_ref());
        let figure = match effect.and_then(|effect| effect.figure.as_ref()) {
            Some(figure) => Some((figure.value.clone().into(), figure.label.clone().into())),
            None => amounts
                .and_then(|amounts| amounts.first())
                .map(|amount| (read_amount(amount, cx), source.clone())),
        };
        let told = effect
            .and_then(|effect| effect.because.as_ref())
            .or(item.body.as_ref())
            .or(item.account.as_ref())
            .or(effect.and_then(|effect| effect.summary.as_ref()));
        let question = effect.and_then(|effect| effect.question.clone());
        Self {
            id: item.id.clone(),
            question: question.map_or_else(|| title(language, item), Into::into),
            text: (told.filter(|told| !told.is_empty())).map(|told| text(language, item, told)),
            source,
            figure,
            by: (item.actor.clone()).filter(|_| item.personal_agent.is_none()),
            due: item.deadline_at.map(|due| due as i64),
            review: item.requires_detail_review && item.opened_at.is_none(),
            item: item.clone(),
        }
    }
    /// The action that carries the color, and the other one.
    pub fn actions(&self) -> (Option<&Action>, Option<&Action>) {
        let all = &self.item.actions;
        let first = all.iter().position(|action| action.primary == Some(true));
        let first = first.unwrap_or(0);
        let second = (all.iter().enumerate()).find_map(|(at, one)| (at != first).then_some(one));
        (all.get(first), second)
    }
    /// The small line over a figure or a face.
    pub fn about(&self) -> SharedString {
        let of_figure = self.figure.as_ref().map(|(_, label)| label.clone());
        of_figure.unwrap_or_else(|| self.source.clone())
    }
    /// Until when, as `Overdue`, `By 2:00 PM` or `By Dec 28`. The day is enough for what is not today's.
    pub fn until(&self, cx: &App) -> Option<SharedString> {
        let due = self.due?;
        let clock = cx.clock();
        let now = clock.now().timestamp().as_millisecond();
        if due < now {
            return Some(cx.text("notices.desk.overdue"));
        }
        let when = if due - now < 20 * HOUR {
            clock.time(due)
        } else {
            clock.date(due)
        };
        Some(cx.text_with("notices.desk.due", &[("when", when.into())]))
    }
}

/// What is a decision here. A reminder of one's own to-do waits for work, and not for a decision: Tasks shows it.
pub fn waiting(items: Vec<Item>, now: i64) -> Vec<Item> {
    let items = items.into_iter().filter(|item| {
        let of = item.resource.as_ref().map(|of| of.r#type.as_str());
        item.decision
            && item.state != "snoozed"
            && !item.actions.is_empty()
            && of != Some("todos.item")
    });
    let mut items = once(items.collect());
    items.sort_by_key(|item| days_left(item.deadline_at, now));
    items
}
/// What an answer cannot wait for comes first, by the day.
fn days_left(due: Option<f64>, now: i64) -> i64 {
    due.map_or(i64::MAX, |due| (due as i64 - now).div_euclid(24 * HOUR))
}
/// An app that sends its own notice about a request also has one from the workspace's requests, for the phone. They are
/// one decision, and the app's own says more: the figure, the reason and its words for the buttons.
fn once(items: Vec<Item>) -> Vec<Item> {
    let told_better = |item: &Item| {
        let asked = item.facts.as_ref().and_then(|it| it.capability.as_ref());
        let of = item.resource.as_ref().map(|of| of.r#type.as_str());
        let (Some(asked), Some("workspace.request")) = (asked, of) else {
            return false;
        };
        let who = |item: &Item| item.actor.as_ref().map(|actor| actor.id.clone());
        let effect = item.effect.as_ref();
        let names = effect.and_then(|it| it.affected.as_deref()).unwrap_or(&[]);
        items.iter().any(|other| {
            other.id != item.id
                && who(other) == who(item)
                && other.actions.iter().any(|act| act.capability == *asked)
                && names.iter().any(|name| other.title.contains(name.as_str()))
        })
    };
    let kept: Vec<bool> = items.iter().map(|item| !told_better(item)).collect();
    let mut kept = kept.into_iter();
    items
        .into_iter()
        .filter(|_| kept.next() == Some(true))
        .collect()
}
/// While a hand is on the widget, what it shows keeps its order, and what comes in waits behind it.
pub fn in_order(asks: &mut [Ask], held: &[String]) {
    let place = |ask: &Ask| held.iter().position(|id| *id == ask.id);
    asks.sort_by_key(|ask| place(ask).unwrap_or(held.len()));
}

/// The number that digits with separators stand for, in whichever country they were written, as `1234.5`. Nothing
/// where two readings are possible.
fn read_number(written: &str) -> Option<String> {
    let marks: Vec<char> = (written.chars())
        .filter(|sign| !sign.is_ascii_digit())
        .collect();
    let groups: Vec<&str> = written.split(|sign: char| !sign.is_ascii_digit()).collect();
    let Some(last) = marks.last() else {
        return Some(written.to_owned());
    };
    // The last point or comma begins the decimals when no other mark is like it, and alone when three digits do not
    // follow.
    let decimal = matches!(last, '.' | ',')
        && if marks.len() > 1 {
            marks.iter().position(|mark| mark == last) == Some(marks.len() - 1)
        } else {
            groups[1].len() != 3 || groups[0] == "0"
        };
    // "1.500" and "1 500" are fifteen hundred in one country, and one and a half or two numbers in another.
    if !decimal && marks.len() == 1 && matches!(last, '.' | ' ') {
        return None;
    }
    let before = usize::from(decimal);
    let (whole, apart) = (
        &groups[..groups.len() - before],
        &marks[..marks.len() - before],
    );
    if apart.iter().any(|mark| *mark != apart[0]) {
        return None;
    }
    let (first, rest) = whole.split_first()?;
    if !rest.is_empty() && (first.len() > 3 || rest.iter().any(|group| group.len() != 3)) {
        return None;
    }
    let after = groups.last().filter(|_| decimal);
    let after = after.map(|after| format!(".{after}"));
    Some(whole.concat() + &after.unwrap_or_default())
}
/// The currency and the number of an amount. Only a code names its currency, and only digits with one reading become a
/// number.
fn amount_of(written: &str) -> Option<(String, String)> {
    let (code, digits) = written.split_at_checked(3)?;
    let digits = digits.strip_prefix(char::is_whitespace).unwrap_or(digits);
    let known = |sign: char| sign.is_ascii_digit() || ".,'\u{2019}\u{a0}\u{202f} ".contains(sign);
    let fits = code.bytes().all(|letter| letter.is_ascii_alphabetic())
        && digits.starts_with(|sign: char| sign.is_ascii_digit())
        && digits.chars().all(known)
        && digits.chars().filter(char::is_ascii_digit).count() <= DIGITS;
    let number = fits.then(|| read_number(digits)).flatten()?;
    let code = match code.to_uppercase() {
        code if code == "RMB" => "CNY".to_owned(),
        code => code,
    };
    Some((code, number))
}
/// An amount as a reader writes it. Anything that has more than one reading stays as it was written.
fn read_amount(written: &str, cx: &App) -> SharedString {
    let Some((code, number)) = amount_of(written) else {
        return written.to_owned().into();
    };
    let (whole, after) = number.split_once('.').unwrap_or((&number, ""));
    let after = after.trim_end_matches('0');
    if after.len() <= 2 {
        return money::money(number.parse().unwrap_or_default(), Some(&code), cx);
    }
    // A price of a very small thing keeps every digit.
    let sum = money::money(whole.parse().unwrap_or_default(), Some(&code), cx);
    format!("{}.{after}", sum.strip_suffix(".00").unwrap_or(&sum)).into()
}

/// The made-up decisions of the dialogs.
pub fn samples(cx: &App) -> Vec<Ask> {
    let text = |id: &str| cx.text(&format!("notices.desk.sample.{id}"));
    let ask =
        |id: &str, [question, told, source]: [&str; 3], figure, answers: [SharedString; 2]| {
            let actions = answers.into_iter().enumerate().map(|(at, label)| Action {
                id: at.to_string(),
                label: label.into(),
                primary: Some(at == 0),
                ..Default::default()
            });
            let actions = actions.collect();
            Ask {
                id: id.into(),
                question: text(question),
                text: Some(text(told)),
                source: text(source),
                figure,
                item: Item {
                    actions,
                    ..Default::default()
                },
                ..Default::default()
            }
        };
    let budget = money::money(48_000., Some("USD"), cx);
    let budget: SharedString = budget.trim_end_matches(".00").to_owned().into();
    let known = |id: &str| cx.text(&format!("notices.detail.defaultText.{id}"));
    vec![
        ask(
            "a",
            ["quote", "quoteText", "sales"],
            Some((grouped(186_000).into(), text("quoteLabel"))),
            [text("send"), text("hold")],
        ),
        ask(
            "b",
            ["budget", "budgetText", "finance"],
            Some((budget, text("budgetLabel"))),
            [known("approve"), known("decline")],
        ),
        Ask {
            by: Some(Actor {
                id: "sample-home".into(),
                name: text("person").into(),
                picture: None,
            }),
            ..ask(
                "c",
                ["home", "homeText", "design"],
                None,
                [text("use"), text("change")],
            )
        },
        ask(
            "d",
            ["move", "moveText", "calendar"],
            Some(("14:00".into(), text("moveLabel"))),
            [text("agree"), text("keep")],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::notifications::attention_list::{Effect, Facts, Resource};

    /// The amounts of `platform/core/src/pending-changes.test.ts`.
    #[test]
    fn an_amount_is_read_whole_in_whichever_country_it_was_written() {
        for (written, number) in [
            ("EUR 1.500,00", 1500.),
            ("EUR 1,500.00", 1500.),
            ("EUR 1.234.567,8", 1_234_567.8),
            ("EUR 1.234.567", 1_234_567.),
            ("USD 12,500", 12500.),
            ("EUR 1 500,00", 1500.),
            ("EUR 1\u{202f}500,00", 1500.),
            ("EUR 1\u{a0}500", 1500.),
            ("EUR 1'500.50", 1500.5),
            ("EUR 1\u{2019}500", 1500.),
            ("EUR 1,50", 1.5),
            ("USD 0.0005", 0.0005),
            ("USD 0,459", 0.459),
            ("USD 1,234.567", 1234.567),
            ("JPY 1000", 1000.),
        ] {
            let (code, read) = amount_of(written).unwrap_or_else(|| panic!("{written}"));
            assert_eq!(code, written[..3], "{written}");
            assert_eq!(read.parse(), Ok(number), "{written}");
        }
        assert_eq!(
            amount_of("rmb 12").map(|(code, _)| code),
            Some("CNY".into())
        );
    }
    #[test]
    fn an_amount_with_more_than_one_reading_stays_as_written() {
        for written in [
            "EUR 1.500",
            "EUR 1 500",
            "EUR 1.500 000",
            "EUR 12,34,567",
            "$40",
            "USD 12k",
            "USD",
            "USD 1234567890123456",
            "\u{5143}\u{5143}12",
        ] {
            assert_eq!(amount_of(written), None, "{written}");
        }
    }

    fn item(id: &str, due: Option<i64>) -> Item {
        Item {
            id: id.into(),
            decision: true,
            state: "new".into(),
            deadline_at: due.map(|hours| (hours * HOUR) as f64),
            actions: vec![Action::default()],
            ..Default::default()
        }
    }
    fn ids(items: &[Item]) -> String {
        items.iter().map(|item| item.id.as_str()).collect()
    }
    #[test]
    fn what_cannot_wait_comes_first_by_the_day() {
        let items = vec![
            item("a", None),
            item("b", Some(30)),
            item("c", Some(9)),
            // The same day as the one before it: the workspace's own order holds.
            item("d", Some(2)),
            item("e", Some(-1)),
        ];
        assert_eq!(ids(&waiting(items, 0)), "ecdba");
    }
    #[test]
    fn only_what_can_be_decided_here_is_shown() {
        let mut later = item("a", None);
        later.state = "snoozed".into();
        let mut own = item("b", None);
        own.resource = Some(Resource {
            r#type: "todos.item".into(),
            id: String::new(),
        });
        let mut told = item("c", None);
        told.actions.clear();
        let items = vec![later, own, told, item("d", None)];
        assert_eq!(ids(&waiting(items, 0)), "d");
    }
    #[test]
    fn a_request_is_shown_once() {
        let mut request = item("a", None);
        request.resource = Some(Resource {
            r#type: "workspace.request".into(),
            id: String::new(),
        });
        request.facts = Some(Facts {
            capability: Some("sites.site.publish".into()),
            ..Default::default()
        });
        request.effect = Some(Effect {
            affected: Some(vec!["Launch".into()]),
            ..Default::default()
        });
        let mut own = item("b", None);
        own.title = "Publish Launch?".into();
        own.actions[0].capability = "sites.site.publish".into();
        let other = item("c", None);
        let all = vec![request.clone(), own, other.clone()];
        assert_eq!(ids(&waiting(all, 0)), "bc");
        assert_eq!(ids(&waiting(vec![request, other], 0)), "ac");
    }
    #[test]
    fn a_hand_on_the_widget_holds_the_order() {
        let ask = |id: &str| Ask {
            id: id.into(),
            ..Default::default()
        };
        let mut asks = ["n", "a", "m", "b"].map(ask);
        in_order(&mut asks, &["b".into(), "gone".into(), "a".into()]);
        let order: String = asks.iter().map(|ask| ask.id.as_str()).collect();
        assert_eq!(order, "banm");
    }
}
