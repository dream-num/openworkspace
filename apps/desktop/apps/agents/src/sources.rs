//! What the person uses again and again, and whose sources changed, ran out or are worth a look: what the workspace
//! advises for each, and what it rests on. The page's is `modules/models/client/SourceReview.tsx`.

use serde_json::Value;

/// What is looked at: a skill, a flow, a memory or knowledge, by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub kind: String,
    pub id: String,
}
impl Ref {
    fn of(value: &Value) -> Option<Self> {
        Some(Self {
            kind: value["kind"].as_str()?.to_owned(),
            id: value["id"].as_str()?.to_owned(),
        })
    }
}

/// A rule of the organization that a flow follows, and which version of it is in force.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub template: Option<String>,
    pub expected: i64,
    pub current: Option<i64>,
}

/// Why something that it rests on is to be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Conflict,
    Changed,
    Needed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub why: Why,
    /// What it is, where the person may see it. A source that is gone has neither a name nor a way.
    pub known: Option<(Ref, String)>,
    /// Whether it is a file, which has a place of its own.
    pub is_file: bool,
    /// The version that was used, and the one there is now.
    pub versions: Option<(Option<String>, String)>,
    /// Whether the person can say that the new version is right.
    pub confirms: bool,
}

/// What the workspace advises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    Update,
    Retire,
    Promote,
    Schedule,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Review {
    pub about: Ref,
    pub name: String,
    /// Whether it is one of the organization's.
    pub organization: Option<bool>,
    pub advice: Option<Advice>,
    /// What is no longer so where it was learned: the text's id.
    pub issue: Option<&'static str>,
    pub expired: bool,
    /// Until when it held, where the person can lift that.
    pub until: Option<i64>,
    pub rule: Option<Rule>,
    pub sources: Vec<Source>,
}
impl Review {
    pub fn key(&self) -> String {
        format!("{}:{}", self.about.kind, self.about.id)
    }
    /// The words of its state, and whether they are good news.
    pub fn state(&self) -> (&'static str, Option<bool>) {
        match self.advice {
            Some(Advice::Schedule) => ("agents.assets.draft", None),
            Some(Advice::Promote) => ("agents.assets.promoteHint", Some(true)),
            Some(Advice::Retire) => ("agents.assets.retireHint", Some(false)),
            Some(Advice::Update) => ("agents.assets.updateHint", Some(false)),
            None if self.expired => ("agents.assets.expired", Some(false)),
            None => ("agents.assets.review", Some(false)),
        }
    }
}

/// A version is said where it is a number. Others are keys of the workspace's own.
fn version(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    let is_number = matches!(text.len(), 1..=8) && text.bytes().all(|digit| digit.is_ascii_digit());
    is_number.then(|| text.to_owned())
}

fn rule(governed: &[Value], id: &str) -> Option<(Rule, bool)> {
    let row = governed.iter().find(|row| row["id"] == id)?;
    let rule = Rule {
        template: row["template"].as_str().map(str::to_owned),
        expected: row["expected"].as_i64().unwrap_or_default(),
        current: row["current"].as_i64(),
    };
    Some((rule, row["needsReview"] == true))
}

/// What is to be looked at, of everything the workspace lists. `governed` are the flows that follow a rule.
pub fn reviews(items: &[Value], governed: &[Value]) -> Vec<Review> {
    items
        .iter()
        .filter_map(|item| review(item, items, governed))
        .collect()
}

fn review(item: &Value, items: &[Value], governed: &[Value]) -> Option<Review> {
    let about = Ref::of(item)?;
    let blocked = item["blocked"] == true;
    let rule = (about.kind == "flow")
        .then(|| rule(governed, &about.id))
        .flatten();
    let rule = rule.and_then(|(rule, needs)| needs.then_some(rule));
    let advice = (!blocked && rule.is_none())
        .then(|| match item["value"]["action"].as_str()? {
            "update" => Some(Advice::Update),
            "retire" => Some(Advice::Retire),
            "promote" => Some(Advice::Promote),
            "schedule" => Some(Advice::Schedule),
            _ => None,
        })
        .flatten();
    if item["state"] == "retired" || (!blocked && rule.is_none() && advice.is_none()) {
        return None;
    }
    let mine = item["mine"] == true;
    let expired = item["state"] == "expired";
    let issue = match item["method"]["issue"].as_str() {
        None | Some("policy") => None,
        Some("department") => Some("agents.assets.transferred"),
        Some("project") => Some("agents.assets.project"),
        Some(_) => Some("agents.assets.unverified"),
    };
    let edges = item["dependencies"].as_array().into_iter().flatten();
    let may = mine || item["canManage"] == true;
    let sources = edges.filter_map(|edge| source(edge, items, may)).collect();
    let until = item["term"]["validUntil"].as_i64();
    Some(Review {
        about,
        name: item["name"].as_str().unwrap_or_default().to_owned(),
        organization: item["organization"].as_bool(),
        advice,
        issue,
        expired,
        until: until.filter(|_| expired && mine),
        rule,
        sources,
    })
}

/// One thing it rests on. What is as it was says nothing.
fn source(edge: &Value, items: &[Value], may: bool) -> Option<Source> {
    let known = Ref::of(&edge["source"]).and_then(|of| {
        let mut items = items.iter();
        let item = items.find(|item| Ref::of(item).as_ref() == Some(&of))?;
        Some((of, item))
    });
    let (conflict, changed) = (edge["resultConflict"] == true, edge["changed"] == true);
    let (review, blocked) = (conflict || changed, edge["blocked"] == true);
    if known.is_some() && !review && !blocked {
        return None;
    }
    let is_file = known
        .as_ref()
        .is_some_and(|(of, _)| of.kind == "knowledge" && !of.id.starts_with("ontology:"));
    let versions = known.as_ref().filter(|_| is_file && changed);
    let versions = versions.and_then(|(_, item)| {
        let now = version(&item["revision"])?;
        Some((version(&edge["revision"]), now))
    });
    Some(Source {
        why: match (conflict, changed) {
            (true, _) => Why::Conflict,
            (_, true) => Why::Changed,
            _ => Why::Needed,
        },
        is_file,
        versions,
        confirms: known.is_some() && review && !blocked && may,
        known: known.map(|(of, item)| {
            let name = item["name"].as_str().unwrap_or_default();
            (of, name.to_owned())
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asset(kind: &str, id: &str, more: Value) -> Value {
        let mut asset = json!({
            "kind": kind,
            "id": id,
            "name": id.to_uppercase(),
            "mine": true,
            "revision": "2",
            "state": "current",
            "blocked": false,
            "dependencies": [],
        });
        let more = more.as_object().unwrap().clone();
        asset.as_object_mut().unwrap().extend(more);
        asset
    }

    #[test]
    fn only_what_needs_a_look_is_there() {
        let items = [
            asset("skill", "fine", json!({})),
            asset("skill", "kept", json!({ "value": { "action": "keep" } })),
            asset(
                "skill",
                "gone",
                json!({ "state": "retired", "blocked": true }),
            ),
            asset("skill", "old", json!({ "value": { "action": "retire" } })),
            asset("skill", "good", json!({ "value": { "action": "promote" } })),
            asset(
                "flow",
                "often",
                json!({ "value": { "action": "schedule" } }),
            ),
            asset(
                "memory",
                "over",
                json!({ "blocked": true, "state": "expired", "term": { "validUntil": 5 } }),
            ),
        ];
        let reviews = reviews(&items, &[]);
        let states: Vec<_> = reviews
            .iter()
            .map(|one| (&*one.about.id, one.state()))
            .collect();
        assert_eq!(
            states,
            [
                ("old", ("agents.assets.retireHint", Some(false))),
                ("good", ("agents.assets.promoteHint", Some(true))),
                ("often", ("agents.assets.draft", None)),
                ("over", ("agents.assets.expired", Some(false))),
            ]
        );
        assert_eq!(reviews[3].until, Some(5));
    }

    #[test]
    fn a_flow_whose_rule_changed_is_looked_at_before_any_advice() {
        let items = [asset(
            "flow",
            "f",
            json!({ "value": { "action": "schedule" }, "method": { "issue": "policy" } }),
        )];
        let governed = [json!({
            "id": "f", "template": "Travel", "expected": 2, "current": 3, "needsReview": true,
        })];
        let found = &reviews(&items, &governed)[0];
        assert_eq!((found.advice, found.issue), (None, None));
        assert_eq!(found.rule.as_ref().unwrap().current, Some(3));
        assert_eq!(found.state().0, "agents.assets.review");
    }

    #[test]
    fn a_source_is_named_only_where_it_may_be_seen() {
        let edge = |id: &str, more: Value| {
            let mut edge = json!({ "source": { "kind": "knowledge", "id": id }, "revision": "1" });
            let more = more.as_object().unwrap().clone();
            edge.as_object_mut().unwrap().extend(more);
            edge
        };
        let skill = json!({
            "blocked": true,
            "dependencies": [
                edge("policy", json!({ "changed": true })),
                edge("same", json!({})),
                edge("ontology:term", json!({ "resultConflict": true })),
                { "blocked": true },
            ],
        });
        let items = [
            asset("skill", "s", skill),
            asset("knowledge", "policy", json!({})),
            asset("knowledge", "same", json!({})),
            asset("knowledge", "ontology:term", json!({})),
        ];
        let sources = &reviews(&items, &[])[0].sources;
        assert_eq!(sources.len(), 3);
        let changed = &sources[0];
        assert_eq!((changed.why, changed.is_file), (Why::Changed, true));
        assert_eq!(changed.versions, Some((Some("1".into()), "2".into())));
        assert!(changed.confirms);
        assert_eq!((sources[1].why, sources[1].is_file), (Why::Conflict, false));
        let gone = &sources[2];
        assert_eq!((gone.why, &gone.known), (Why::Needed, &None));
        assert!(!gone.confirms);
    }
}
