//! Who has a file and what they may do with it, as the workspace answers it.

use ows_api::{Capability, drive::AccessGet};
use ows_client::{Api, CallError};
use ows_ui::Answer;
use serde::Deserialize;
use serde_json::{Value, json};

pub const ROLES: [&str; 4] = ["viewer", "commenter", "editor", "manager"];
/// The kinds of subjects that are neither a person nor a group.
pub const AUDIENCE: &str = "organization.audience";
pub const DEPARTMENT: &str = "organization.department";
pub const ORGANIZATION_ROLE: &str = "organization.role";
pub const CONVERSATION: &str = "chat.conversation";
/// The ways of taking a file out, each of which may have a limit of its own below the common one.
pub const OUTPUTS: [&str; 4] = ["download", "export", "print", "duplicate"];

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Subject {
    pub kind: String,
    pub id: Option<String>,
}
impl Subject {
    pub fn new(kind: &str, id: impl Into<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            id: Some(id.into()),
        }
    }
    pub fn input(&self) -> Value {
        match &self.id {
            Some(id) => json!({ "kind": self.kind, "id": id }),
            None => json!({ "kind": self.kind }),
        }
    }
    /// What a menu calls it.
    pub fn value(&self) -> String {
        match &self.id {
            Some(id) => format!("{}:{id}", self.kind),
            None => self.kind.clone(),
        }
    }
    pub fn id(&self) -> &str {
        self.id.as_deref().unwrap_or_default()
    }
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Grant {
    pub subject: Subject,
    pub role: String,
    /// The folder the role comes from.
    pub inherited: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choice {
    pub value: String,
    pub available: bool,
    pub excluded_by: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Locked {
    pub reason: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Setting {
    pub key: String,
    pub value: String,
    pub from: String,
    #[serde(rename = "where")]
    pub folder: Option<String>,
    pub version: i64,
    pub choices: Vec<Choice>,
    pub locked: Option<Locked>,
    pub by_administrator: Option<bool>,
}
/// The capability's description leaves out what a setting may be set to, which the answer has.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Access {
    pub owner: String,
    pub grants: Vec<Grant>,
    pub settings: Vec<Setting>,
}

/// How far a role reaches, against another.
pub fn rank(role: &str) -> usize {
    ROLES.iter().position(|one| *one == role).unwrap_or(0)
}

impl Setting {
    /// Whether there is another value it may have.
    pub fn may_change(&self) -> bool {
        let mut others = self.choices.iter();
        self.locked.is_none() && others.any(|choice| choice.available && choice.value != self.value)
    }
}

impl Access {
    pub fn read(api: &Api, file: &str) -> Answer<Self> {
        Self::answer(api, AccessGet::ID, json!({ "id": file }))
    }
    pub fn answer(api: &Api, id: &str, input: Value) -> Answer<Self> {
        serde_json::from_value(api.call_value(id, &input)?)
            .map_err(|error| CallError::Unreadable(error.to_string()))
    }

    /// One line for each subject: its own role where it has one, and otherwise the one from a folder.
    pub fn lines(&self) -> Vec<Grant> {
        let mut lines: Vec<Grant> = vec![];
        for inherited in [false, true] {
            for grant in &self.grants {
                if grant.inherited.is_some() == inherited
                    && !lines.iter().any(|line| line.subject == grant.subject)
                {
                    lines.push(grant.clone());
                }
            }
        }
        lines
    }
    /// What everyone with the link may do, where they may anything.
    pub fn general(&self) -> Option<Grant> {
        let lines = self.lines();
        let of = |kind: &str| lines.iter().find(|line| line.subject.kind == kind).cloned();
        of("members").or_else(|| of(AUDIENCE))
    }
    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.key == key)
    }
    /// The people and groups who have it, and what stands for others, without what everyone with the link may do.
    pub fn people(&self) -> Vec<Grant> {
        let mut lines = self.lines();
        lines.retain(|line| !["members", AUDIENCE].contains(&line.subject.kind.as_str()));
        lines
    }
    /// How many ways of taking it out have another limit than the common one.
    pub fn own_limits(&self) -> usize {
        let value = |key: &str| self.setting(key).map(|setting| &setting.value);
        let common = value("take_out");
        OUTPUTS.iter().filter(|key| value(key) != common).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_of_its_own_stands_before_one_from_a_folder() {
        let access: Access = serde_json::from_str(
            r#"{"owner":"o","grants":[
                {"subject":{"kind":"user","id":"a"},"role":"viewer","inherited":"f"},
                {"subject":{"kind":"members"},"role":"viewer"},
                {"subject":{"kind":"user","id":"a"},"role":"editor"}],
              "settings":[{"key":"copy","value":"viewer","from":"default","version":3,
                "choices":[{"value":"viewer","available":true}]}]}"#,
        )
        .unwrap();
        let lines = access.lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].role == "editor" && lines[1].inherited.is_none());
        assert_eq!(access.general().unwrap().subject.value(), "members");
        assert_eq!(access.setting("copy").unwrap().version, 3);
        assert_eq!(Subject::new("user", "a").value(), "user:a");
        assert_eq!(access.people().len(), 1);
    }

    #[test]
    fn a_setting_has_its_limits_and_its_lock() {
        let setting = |key: &str, value: &str, others: &str, locked: bool| {
            let locked = if locked {
                r#""locked":{"reason":"Audit"},"#
            } else {
                ""
            };
            format!(
                r#"{{"key":"{key}","value":"{value}",{locked}"choices":[
                    {{"value":"{value}","available":true}},{others}]}}"#
            )
        };
        let open = r#"{"value":"manager","available":true}"#;
        let closed = r#"{"value":"manager","available":false,"excludedBy":"policy"}"#;
        let settings = [
            setting("take_out", "viewer", open, false),
            setting("download", "editor", open, true),
            setting("export", "viewer", closed, false),
            setting("print", "viewer", open, false),
            setting("duplicate", "manager", open, false),
        ];
        let access = format!(r#"{{"owner":"o","settings":[{}]}}"#, settings.join(","));
        let access: Access = serde_json::from_str(&access).unwrap();
        assert_eq!(access.own_limits(), 2);
        let may = |key: &str| access.setting(key).unwrap().may_change();
        assert!(may("take_out") && !may("download") && !may("export"));
        // One whose value the choices do not have anymore can still be set to one that they do.
        let gone = Setting {
            value: "viewer".into(),
            choices: vec![Choice {
                value: "editor".into(),
                available: true,
                excluded_by: None,
            }],
            ..Setting::default()
        };
        assert!(gone.may_change());
    }
}
