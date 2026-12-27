//! What a form is when it is handed on: it is answered at one address, and who builds it is said of the file that its
//! answers go to. The page's `modules/forms/client/delivery.ts`.

use crate::{
    model::{Asked, Definition, Get, Read, Status},
    publish::needs_sign_in,
};
use gpui::{App, SharedString};
use ows_client::Api;
use ows_ui::{
    Answer, CallError, Words,
    share::{Delivery, Policy, Publication},
};
use serde_json::json;

const POLICY: Policy = Policy {
    roles: &["viewer", "editor", "manager"],
    first: "viewer",
    label,
    hint,
};
fn label(role: &str, cx: &App) -> SharedString {
    cx.text(match role {
        "viewer" => "forms.share.viewer",
        "commenter" => "forms.share.commenter",
        "manager" => "forms.share.manager",
        _ => "forms.share.editor",
    })
}
fn hint(role: &str, cx: &App) -> Option<SharedString> {
    match role {
        "viewer" => Some(cx.text("forms.share.viewerHint")),
        "editor" => Some(cx.text("forms.share.editorHint")),
        _ => None,
    }
}

/// Reads the form as it is now: whether it is open to answers, and at which address.
pub fn delivery(api: &Api, id: &str) -> Answer<Delivery> {
    let read = api.call::<Get>(&json!({ "id": id }))?;
    let edited = read.form.as_ref().filter(|_| read.can_edit);
    let file = match edited {
        Some(form) => match api.get(&format!("/workspace-api/files/{}", form.base_file_id)) {
            Ok(file) => Some(file),
            // The file is kept from the person: the form can be handed on for all that.
            Err(CallError::Refused(_)) => None,
            Err(error) => return Err(error),
        },
        None => None,
    };
    Ok(of(&read, id, file))
}

fn of(read: &Read, id: &str, file: Option<serde_json::Value>) -> Delivery {
    let (form, asked) = (read.form.as_ref(), read.respondent_form.as_ref());
    let titled = form.map(|form| &form.title);
    let titled = titled.or(asked.map(|asked| &asked.title));
    let id = form.map_or(id, |form| form.id.as_str());
    Delivery {
        title: titled.cloned().unwrap_or_default(),
        file,
        policy: Some(POLICY),
        publication: Some(Publication {
            reply: answered_at(form, asked),
            manage: format!("#/forms/{id}"),
        }),
    }
}

/// Where a form is answered, while it takes answers.
fn answered_at(form: Option<&Definition>, asked: Option<&Asked>) -> Option<String> {
    let is_open = |form: &&Definition| {
        form.status == Status::Published && form.publishing.accepting_responses
    };
    if let Some(form) = form.filter(is_open) {
        return Some(place(form));
    }
    let asked = asked.filter(|asked| asked.accepting_responses);
    asked.map(|asked| format!("#/forms/{}/respond", asked.id))
}
/// Outside the workspace nobody can sign in to answer, so a form that must know who answers has its own address in it.
fn place(form: &Definition) -> String {
    let is_public = form.publishing.audience.kind == "public" && !needs_sign_in(form);
    match form.public_token.as_ref().filter(|_| is_public) {
        Some(token) => format!("#/public-forms/{token}"),
        None => format!("#/forms/{}/respond", form.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn read(change: impl Fn(&mut Value)) -> Read {
        let mut read = json!({
            "canEdit": true,
            "form": {
                "id": "one",
                "status": "published",
                "publishing": {
                    "audience": { "kind": "organization" },
                    "collectIdentity": "do_not_collect",
                    "acceptingResponses": true,
                },
            },
        });
        change(&mut read);
        serde_json::from_value(read).unwrap()
    }
    fn reply(read: &Read) -> Option<String> {
        of(read, "one", None).publication.unwrap().reply
    }

    #[test]
    fn a_form_is_answered_outside_only_where_nobody_must_sign_in() {
        let public = |read: &mut Value| {
            read["form"]["publishing"]["audience"]["kind"] = "public".into();
            read["form"]["publicToken"] = "key".into();
        };
        assert_eq!(reply(&read(public)).as_deref(), Some("#/public-forms/key"));
        let signed = read(|read| {
            public(read);
            read["form"]["publishing"]["limitOneResponse"] = json!(true);
        });
        assert_eq!(reply(&signed).as_deref(), Some("#/forms/one/respond"));
        let inside = read(|read| read["form"]["publicToken"] = "key".into());
        assert_eq!(reply(&inside).as_deref(), Some("#/forms/one/respond"));
    }

    #[test]
    fn a_form_that_takes_no_answers_has_no_address_for_them() {
        let closed = read(|read| {
            read["form"]["publishing"]["acceptingResponses"] = json!(false);
        });
        assert_eq!(reply(&closed), None);
        assert_eq!(
            reply(&read(|read| read["form"]["status"] = "draft".into())),
            None
        );
    }
}
