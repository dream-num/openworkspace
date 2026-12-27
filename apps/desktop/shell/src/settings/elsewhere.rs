//! The other organizations of the person, and those that invite them. The page has them in `AccountPanel.tsx` of
//! `platform/client-core`. Their files, settings and people are each their own, so the client starts over in the one
//! that is chosen, as the page does.

use super::Settings;
use crate::shell::Ended;
use gpui::{App, AppContext, Context, Window};
use ows_api::organization::{InvitationEnter, InvitationEnterInput, invitation_enter};
use ows_ui::{
    Calls, Route, Workspace, offer::leave, parts::toast_problem, route::encode,
    workspace::Organization,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// What the session says of them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Elsewhere {
    pub workspaces: Vec<Organization>,
    pub invitations: Vec<Invitation>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Invitation {
    pub id: String,
    pub workspace: String,
    pub workspace_name: String,
    pub invited_by_name: String,
}

/// What accepting an invitation answers: where they are now, and what they were invited to see first.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    workspace: Option<Organization>,
    destination: Option<Destination>,
}
#[derive(Deserialize)]
struct Destination {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}
impl Answer {
    fn place(self, workspace: &str) -> Option<Route> {
        let destination = self.destination?;
        let is_there = self.workspace.is_some_and(|there| there.id == workspace);
        let id = Some(destination.id).filter(|id| is_there && !id.is_empty())?;
        match destination.kind.as_str() {
            "drive.file" => Some(Route::of(["file", &id])),
            "chat.conversation" => Some(Route::of(["chat", "c", &id])),
            _ => None,
        }
    }
}

impl Settings {
    pub(super) fn read_elsewhere(&mut self, cx: &mut Context<Self>) {
        cx.work(
            |api| api.get::<Elsewhere>("/workspace-api/session"),
            |this, answer, cx| {
                if let Ok(elsewhere) = answer {
                    this.elsewhere = elsewhere;
                    cx.notify();
                }
            },
        );
    }

    /// Works in another of the person's organizations, once everything that is open may go.
    pub fn work_in(&mut self, workspace: String, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        leave(window, cx, move |window, cx| {
            let _ = this.update(cx, |_, cx| {
                cx.work_in(
                    window,
                    move |api| {
                        let chosen = json!({ "workspace": workspace });
                        api.put::<Value>("/workspace-api/session/workspace", &chosen)
                    },
                    |_, answer, window, cx| match answer {
                        Ok(_) => cx.emit(Ended::Moved(None)),
                        Err(error) => toast_problem(&error, window, cx),
                    },
                );
            });
        });
    }

    /// Goes to the organization that invites the person, and to what they were invited to see.
    pub fn accept(&mut self, invited: Invitation, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        leave(window, cx, move |window, cx| {
            let _ = this.update(cx, |_, cx| {
                let path = path(&invited);
                cx.work_in(
                    window,
                    move |api| api.post::<Answer>(&path, &json!({})),
                    move |_, answer, window, cx| match answer {
                        Ok(answer) => cx.emit(Ended::Moved(answer.place(&invited.workspace))),
                        Err(error) => toast_problem(&error, window, cx),
                    },
                );
            });
        });
    }
    pub fn decline(&mut self, invited: &Invitation, window: &Window, cx: &mut Context<Self>) {
        let path = path(invited);
        cx.work_in(
            window,
            move |api| api.delete::<Value>(&path),
            |this, answer, window, cx| {
                if let Err(error) = answer {
                    toast_problem(&error, window, cx);
                }
                this.read_elsewhere(cx);
            },
        );
    }
    /// The organizations besides the one that is open.
    pub fn others(&self, cx: &App) -> Vec<Organization> {
        let here = Workspace::of(cx).me.workspace.as_ref();
        let all = self.elsewhere.workspaces.iter();
        all.filter(|one| here.is_none_or(|here| here.id != one.id))
            .cloned()
            .collect()
    }
}

/// Tells the one who invited the person that they are there: what they were invited to see has opened.
pub fn arrived(at: &Route, cx: &App) {
    let destination = match at.path.as_slice() {
        [app, id] if app == "file" => ("drive.file", id),
        [app, _, id] if app == "chat" => ("chat.conversation", id),
        _ => return,
    };
    let input = InvitationEnterInput {
        destination: invitation_enter::Destination {
            r#type: destination.0.into(),
            id: destination.1.clone(),
        },
    };
    let api = Workspace::of(cx).api.clone();
    // Nothing of it is shown: a report that does not arrive takes nothing from the person.
    cx.background_spawn(async move { api.call::<InvitationEnter>(&input).ok() })
        .detach();
}
fn path(invited: &Invitation) -> String {
    format!("/workspace-api/invitations/{}", encode(&invited.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invitation_leads_to_what_it_names() {
        let place = |answer: Value| {
            let answer: Answer = serde_json::from_value(answer).unwrap();
            answer.place("globex").map(|route| route.to_string())
        };
        let joined = |kind: &str, id: &str| json!({ "workspace": { "id": "globex", "name": "Globex" }, "destination": { "type": kind, "id": id } });
        assert_eq!(place(joined("drive.file", "f1")).unwrap(), "#/file/f1");
        assert_eq!(
            place(joined("chat.conversation", "c1")).unwrap(),
            "#/chat/c/c1"
        );
        assert_eq!(place(joined("drive.file", "")), None);
        assert_eq!(place(joined("sites.site", "s1")), None);
        assert_eq!(place(json!({ "workspace": { "id": "globex" } })), None);
        // The place of another organization is not opened in this one.
        let mut other = joined("drive.file", "f1");
        other["workspace"]["id"] = "initech".into();
        assert_eq!(place(other), None);
    }
}
