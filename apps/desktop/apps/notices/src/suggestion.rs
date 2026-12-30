//! What the assistant suggests from the person's work. The app that learns draws how it stands now, and here it gets
//! its place: a card of its own with what is suggested and the choices, or a part of all the details where somebody
//! else has to decide or something lies outside. The page's are `AttentionDetailPanel.tsx` and
//! `modules/models/client/my-learning.tsx`.

use ows_api::notifications::attention_list::Item;
use ows_ui::{Route, inside};

/// The app whose assistant suggests it, whichever module found it.
const SECRETARY: &str = "copilot";
const LEARNS: &str = "copilot.learning.";

/// Of what kind it is, and which.
fn about(item: &Item) -> Option<(&str, &str)> {
    if !matches!(
        item.kind.as_str(),
        "models.learning.proposal" | "copilot.learning"
    ) {
        return None;
    }
    let about = item.resource.as_ref()?;
    let category = match item.app.as_str() {
        "models" if about.r#type == "models.learning" => "flow",
        SECRETARY => about.r#type.strip_prefix(LEARNS)?,
        _ => return None,
    };
    (!category.is_empty()).then_some((category, &about.id))
}
/// Whether there is still something to look at.
fn stands(item: &Item) -> bool {
    !matches!(item.state.as_str(), "dismissed" | "expired" | "decided")
}

/// Who tells of an item: what was learned is always the assistant's to say.
pub fn told_by(item: &Item) -> &str {
    match item.kind.as_str() {
        "models.learning.proposal" | "copilot.learning" => SECRETARY,
        _ => &item.app,
    }
}
/// Where the part that draws it stands, while there is one.
pub fn place(item: &Item) -> Option<Route> {
    let (category, id) = about(item).filter(|_| stands(item))?;
    inside::page("notifications", "suggestion")?;
    Some(Route::of(["notifications", "suggestion", category, id]))
}
/// Whether a press shows it. Without the part it is followed by its link, like anything else.
pub fn is_one(item: &Item) -> bool {
    about(item).is_some() && inside::page("notifications", "suggestion").is_some()
}
/// Whether it concerns the person alone and can wait: then what is suggested and the choices are all there is to see.
pub fn is_private(item: &Item) -> bool {
    place(item).is_some() && concerns_nobody_else(item)
}
fn concerns_nobody_else(item: &Item) -> bool {
    matches!(item.level.as_str(), "P2" | "P3")
        && item.on_behalf_of_user_id.is_none()
        && item.deadline_at.is_none()
        && item.effect.is_none()
        && item.facts.is_none()
        && item.evidence.is_empty()
        && item.provenance.is_none()
        && !item.requires_detail_review
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_api::notifications::attention_list::{EvidenceItem, Resource};

    fn suggested(app: &str, kind: &str, about: &str) -> Item {
        Item {
            app: app.into(),
            kind: kind.into(),
            level: "P3".into(),
            state: "new".into(),
            resource: Some(Resource {
                r#type: about.into(),
                id: "one".into(),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn its_kind_is_said_by_what_it_is_about() {
        let flow = suggested("models", "models.learning.proposal", "models.learning");
        assert_eq!(about(&flow), Some(("flow", "one")));
        let kinds = ["skill", "memory", "knowledge", "assets"];
        for kind in kinds {
            let one = suggested(SECRETARY, "copilot.learning", &format!("{LEARNS}{kind}"));
            assert_eq!(about(&one), Some((kind, "one")));
        }
        let others = [
            suggested(SECRETARY, "copilot.learning", LEARNS),
            suggested("models", "copilot.learning", "copilot.learning.skill"),
            suggested(SECRETARY, "copilot.proposal", "copilot.learning.skill"),
            Item {
                resource: None,
                ..flow.clone()
            },
        ];
        for other in others {
            assert_eq!(about(&other), None, "{other:?}");
        }
    }

    #[test]
    fn the_assistant_says_what_was_learned() {
        let flow = suggested("models", "models.learning.proposal", "models.learning");
        assert_eq!(told_by(&flow), SECRETARY);
        let other = suggested("models", "models.provider.degraded", "models.provider");
        assert_eq!(told_by(&other), "models");
    }

    #[test]
    fn what_reaches_others_or_presses_has_all_its_details() {
        let one = || suggested(SECRETARY, "copilot.learning", "copilot.learning.skill");
        assert!(concerns_nobody_else(&one()));
        let others: [fn(&mut Item); 5] = [
            |item| item.level = "P1".into(),
            |item| item.on_behalf_of_user_id = Some("grace".into()),
            |item| item.deadline_at = Some(1.),
            |item| item.evidence = vec![EvidenceItem::default()],
            |item| item.requires_detail_review = true,
        ];
        for (which, change) in others.iter().enumerate() {
            let mut item = one();
            change(&mut item);
            assert!(!concerns_nobody_else(&item), "{which}");
        }
        for state in ["dismissed", "expired", "decided"] {
            let mut item = one();
            item.state = state.into();
            assert!(!stands(&item), "{state}");
        }
    }
}
