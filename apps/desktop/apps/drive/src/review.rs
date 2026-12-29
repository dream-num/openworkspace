//! The lock of a file, the approvals asked for it, and its versions: the page's `FileApprovalsPanel.tsx`. An approval
//! is bound to a version, so whoever decides says which version they saw.

mod approval;
pub mod place;

use crate::{Drive, content::is_shown_here, file::File};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render,
    SharedString, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, input::InputState};
use ows_api::drive::{
    ApprovalCancel, ApprovalCancelInput, ApprovalDecide, ApprovalDecideInput, FileLock,
    FileLockInput, FileUnlock, FileUnlockInput, FileVersions, FileVersionsInput,
    FileVersionsOutput, PolicyApprovalsGet, PolicyApprovalsGetInput, PolicyApprovalsGetOutput,
    approval_cancel::Approval,
    file_versions::{Approval as Stamp, Step, Version},
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words, Workspace,
    fields::{hint, problem},
    open,
    parts::{
        Waits, Worded, card, chip, column, confirm, glyph, quiet, row, small_button, small_input,
        symbol, tiny_button,
    },
    review::{Reading, Submitted},
    who::{self, Card},
};
use serde_json::Value;
use std::collections::HashMap;

pub struct Review {
    file: File,
    /// The one approval it is about, where it stands beside the files that belong to it.
    only: Option<String>,
    drive: WeakEntity<Drive>,
    known: Loaded<FileVersionsOutput>,
    policy: Option<PolicyApprovalsGetOutput>,
    /// Why the file is unlocked, for the record.
    reason: Entity<InputState>,
    comments: HashMap<String, Entity<InputState>>,
    versions_shown: bool,
    busy: bool,
    said: Option<Result<SharedString, SharedString>>,
    _follow: Subscription,
}
/// The person wants to read a file that belongs to the approval.
pub struct Reads(pub String);
impl EventEmitter<Reads> for Review {}

impl Review {
    pub fn new(
        file: File,
        drive: WeakEntity<Drive>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let say_reason = cx.text("drive.approvals.unlockReasonPlaceholder");
        let mut this = Self {
            file,
            only: None,
            drive,
            known: Loaded::Waiting,
            policy: None,
            reason: cx.new(|cx| InputState::new(window, cx).placeholder(say_reason)),
            comments: HashMap::new(),
            versions_shown: true,
            busy: false,
            said: None,
            _follow: cx.follow(&["drive.", "files.", "approvals.", "office."], Self::read),
        };
        this.read(cx);
        cx.read::<PolicyApprovalsGet>("", PolicyApprovalsGetInput {}, |this, answer, _| {
            if let Ok(policy) = answer {
                this.policy = Some(policy);
            }
        });
        this
    }
    pub fn tell(&mut self, file: File, cx: &mut Context<Self>) {
        self.file = file;
        cx.notify();
    }
    /// Shows this approval alone. Its file is not managed from there, and what happened to it before is folded.
    pub fn about(&mut self, approval: String) {
        (self.only, self.versions_shown) = (Some(approval), false);
    }
    /// The approval it is about, once it is known, or why it is not.
    fn focused(&self) -> Loaded<Option<&Approval>> {
        match &self.known {
            Loaded::Waiting => Loaded::Waiting,
            Loaded::Failed(error) => Loaded::Failed(error.clone()),
            Loaded::Ready(known) => {
                let mut all = known.approvals.iter();
                Loaded::Ready(all.find(|one| Some(&one.id) == self.only.as_ref()))
            }
        }
    }
    /// The files of that approval as they were submitted, its own first.
    pub fn submitted(&self) -> Loaded<Vec<Submitted>> {
        match (self.focused(), &self.known) {
            (Loaded::Ready(approval), Loaded::Ready(known)) => Loaded::Ready(
                approval
                    .map(|approval| approval::submitted(known, approval))
                    .unwrap_or_default(),
            ),
            (Loaded::Failed(error), _) => Loaded::Failed(error),
            _ => Loaded::Waiting,
        }
    }
    /// What the person decides, for the foot of the place.
    pub fn draw_foot(&self, cx: &mut Context<Self>) -> Option<Div> {
        let approval = match self.focused() {
            Loaded::Ready(approval) => approval?.clone(),
            _ => return None,
        };
        (approval.can_decide == Some(true)).then(|| {
            let what = format!(
                "{} \u{b7} {}",
                self.file.name,
                tag(approval.version_number, cx)
            );
            column()
                .gap(px(8.))
                .child(
                    div()
                        .truncate()
                        .font_weight(ows_ui::MEDIUM)
                        .child(ows_ui::cut::cut(what)),
                )
                .child(self.draw_decision(&approval, cx))
        })
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let id = self.file.id.clone();
        let input = FileVersionsInput { id: id.clone() };
        cx.read::<FileVersions>(&id, input, |this, answer, _| this.known.take(answer));
    }

    /// Takes what came of a change: what to say, and the list of files anew, whose signs show it.
    fn done<T>(&mut self, answer: ows_ui::Answer<T>, said: &str, cx: &mut Context<Self>) {
        self.busy = false;
        self.said = Some(match answer {
            Ok(_) => Ok(cx.text(said)),
            Err(error) => Err(cx.problem(&error)),
        });
        self.read(cx);
        let _ = self.drive.update(cx, |drive, cx| drive.read(cx));
    }

    fn lock(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        let input = FileLockInput {
            id: self.file.id.clone(),
            reason: None,
        };
        cx.call::<FileLock>(input, |this, answer, cx| {
            this.done(answer, "drive.approvals.lockedNotice", cx);
        });
        cx.notify();
    }
    fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        let reason = self.reason.read(cx).value().trim().to_owned();
        self.reason
            .update(cx, |input, cx| input.set_value("", window, cx));
        let input = FileUnlockInput {
            id: self.file.id.clone(),
            reason: (!reason.is_empty()).then_some(reason),
        };
        cx.call::<FileUnlock>(input, |this, answer, cx| {
            this.done(answer, "drive.approvals.unlockedNotice", cx);
        });
        cx.notify();
    }

    fn ask_to_decide(
        &self,
        approval: &Approval,
        approved: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let comment = self
            .comments
            .get(&approval.id)
            .map(|input| input.read(cx).value().trim().to_owned())
            .filter(|comment| !comment.is_empty());
        let mut about = format!(
            "{} \u{b7} {}",
            self.file.name,
            tag(approval.version_number, cx)
        );
        if let Some(comment) = &comment {
            about = format!("{about}\n\n{comment}");
        }
        let input = ApprovalDecideInput {
            id: approval.id.clone(),
            decision: if approved { "approved" } else { "declined" }.to_owned(),
            comment,
            step_id: approval
                .actionable_step_ids
                .iter()
                .flatten()
                .next()
                .cloned(),
            expected_version: Some(approval.version_number),
        };
        let view = cx.entity();
        let (title, action) = if approved {
            ("drive.review.approveTitle", "drive.review.confirmApprove")
        } else {
            ("drive.review.declineTitle", "drive.review.confirmDecline")
        };
        confirm(
            cx.text(title),
            about,
            cx.text(action),
            !approved,
            move |_, cx| view.update(cx, |this, cx| this.decide(input.clone(), cx)),
            window,
            cx,
        );
    }
    fn decide(&mut self, input: ApprovalDecideInput, cx: &mut Context<Self>) {
        self.busy = true;
        let id = input.id.clone();
        let said = if input.decision == "approved" {
            "drive.approvals.approvedNotice"
        } else {
            "drive.approvals.declinedNotice"
        };
        cx.call::<ApprovalDecide>(input, move |this, answer, cx| {
            let changed = answer
                .as_ref()
                .is_err_and(|error| error.code() == "conflict");
            if answer.is_ok() {
                this.comments.remove(&id);
            }
            this.done(answer, said, cx);
            if changed {
                this.said = Some(Err(cx.text("drive.approvals.changed")));
            }
        });
        cx.notify();
    }
    fn cancel(&mut self, id: String, cx: &mut Context<Self>) {
        self.busy = true;
        let input = ApprovalCancelInput { id, reason: None };
        cx.call::<ApprovalCancel>(input, |this, answer, cx| {
            this.done(answer, "drive.approvals.cancelledNotice", cx);
        });
        cx.notify();
    }

    /// Shows a version as it was: an editor's file in its editor, and an upload in its preview.
    fn open_version(&self, version: &Version, window: &mut Window, cx: &mut Context<Self>) {
        let number = version.version_number.to_string();
        if is_shown_here(&self.file) {
            let route =
                Route::of(["drive", "preview", &self.file.id]).with("version", number.as_str());
            return open(route, window, cx);
        }
        // Only these keep each version in their editor. The address of any other shows it as it is now.
        if !place::KEEPS.contains(&self.file.kind.as_str()) {
            let id = self.file.id.clone();
            let shown = vec![Submitted::new(&id, Some(version.version_number))];
            return open(
                Reading::of(&id, Some(id.clone()), shown).route(),
                window,
                cx,
            );
        }
        let revision = (version.content_revision as i64).to_string();
        let mut route = Route::of(["file", &self.file.id])
            .with("viewSnapshot", "1")
            .with("docVersion", number)
            .with("revision", revision);
        if let Some(revision) = version.note.as_deref().and_then(native_revision) {
            route = route.with("nativeRevision", revision);
        }
        open(route, window, cx);
    }

    fn draw_head(&self, locked: bool, cx: &mut Context<Self>) -> Div {
        let mine = self.file.source.is_none() && self.file.capabilities.can_edit;
        let guest = Workspace::of(cx)
            .me
            .workspace
            .as_ref()
            .is_some_and(|workspace| workspace.role == "guest");
        let refused = self
            .policy
            .as_ref()
            .is_some_and(|policy| !policy.request_allowed);
        let why = cx.text("drive.approvals.requestDisabled");
        column()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(8.))
                    .flex_wrap()
                    .when(mine && !guest, |row| {
                        let text = cx.text("drive.approvals.requestAction");
                        row.child(
                            small_button("request-approval")
                                .primary()
                                .worded(text)
                                .waits(self.busy || refused, cx)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.said = None;
                                    let file = this.file.clone();
                                    let _ = this.drive.update(cx, |drive, cx| {
                                        drive.ask_for_approval(&file, window, cx);
                                    });
                                }))
                                .named("request-approval"),
                        )
                    })
                    .when(mine && !locked, |row| {
                        let text = cx.text("drive.approvals.lockFile");
                        row.child(
                            small_button("lock")
                                .worded(text)
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _, _, cx| this.lock(cx)))
                                .named("lock"),
                        )
                    }),
            )
            .when(mine && !guest && refused, |head| head.child(hint(why, cx)))
    }

    fn draw_lock(&self, known: &FileVersionsOutput, cx: &mut Context<Self>) -> Option<Div> {
        let lock = &known.lock;
        if !lock.locked {
            return None;
        }
        let paint = cx.paint();
        let title = cx.text(match lock.lock_reason.as_deref() {
            Some("approved") => "drive.approvals.lockReason.approved",
            Some("pending_approval") => "drive.approvals.lockReason.pending",
            _ => "drive.approvals.lockReason.manual",
        });
        let by = lock.locked_by_name.clone().map(|name| {
            let when = lock
                .locked_at
                .map(|at| cx.long(at as i64).to_string())
                .unwrap_or_default();
            let who = Card::person(lock.locked_by.clone().unwrap_or_default(), name);
            let when = vec![("when", when.into())];
            let who = who::chip("locked-by", who, 18., cx);
            who::told("drive.approvals.lockedByAt", "who", who, when, cx)
        });
        let note = lock
            .note
            .clone()
            .filter(|_| lock.lock_reason.as_deref() == Some("manual"));
        let part = column()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(paint.warning_container)
            .text_color(paint.on_warning_container)
            .child(
                row()
                    .gap(px(8.))
                    .child(symbol("lock").size(px(16.)))
                    .child(div().font_weight(gpui::FontWeight::BOLD).says(title)),
            )
            .children(by)
            .children(note.map(|note| div().says(note)));
        if !self.file.capabilities.can_edit {
            return Some(part);
        }
        Some(
            part.child(
                div()
                    .relative()
                    .text_color(paint.on_surface)
                    .child(small_input(&self.reason, cx))
                    .named("unlock-reason"),
            )
            .child(
                row().child(
                    small_button("unlock")
                        .worded(cx.text("drive.approvals.unlockFile"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx)))
                        .named("unlock"),
                ),
            ),
        )
    }

    fn draw_versions(&self, known: &FileVersionsOutput, cx: &mut Context<Self>) -> Option<Div> {
        if known.versions.is_empty() {
            return None;
        }
        let title = format!(
            "{} ({})",
            cx.text("drive.approvals.versionHistory"),
            known.versions.len()
        );
        let head = small_button("versions")
            .ghost()
            .icon(glyph(if self.versions_shown {
                "keyboard_arrow_down"
            } else {
                "chevron_right"
            }))
            .child(symbol("history").size(px(16.)))
            .worded(title)
            .on_click(cx.listener(|this, _, _, cx| {
                this.versions_shown = !this.versions_shown;
                cx.notify();
            }))
            .named("versions");
        let part = column().gap(px(8.)).child(row().child(head));
        if !self.versions_shown {
            return Some(part);
        }
        Some(part.children(known.versions.iter().map(|version| {
            let by = version.created_by_name.clone().unwrap_or_default();
            let mut about = cx.long(version.created_at as i64).to_string();
            let note = version
                .note
                .as_deref()
                .map(without_revision)
                .unwrap_or_default();
            if !note.is_empty() {
                about = format!("{about} \u{b7} {note}");
            }
            let shown = version.clone();
            let number = version.version_number;
            let current = number == known.current_version;
            column()
                .gap(px(4.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(tag(number, cx)),
                        )
                        .when(current, |row| {
                            let paint = cx.paint();
                            row.child(chip(
                                cx.text("drive.review.live"),
                                paint.surface_container_high,
                                paint.on_surface,
                            ))
                        })
                        .child(div().flex_1())
                        .when(!self.file.is_protected(), |row| {
                            row.child(
                                tiny_button(SharedString::from(format!("view {number}")))
                                    .ghost()
                                    .label(cx.text("drive.approvals.viewVersion"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_version(&shown, window, cx);
                                    }))
                                    .named(format!("view version {number}")),
                            )
                        }),
                )
                .child(
                    row()
                        .flex_wrap()
                        .gap_x(px(4.))
                        .when(!by.is_empty(), |row| {
                            let id = SharedString::from(format!("by {number}"));
                            let card = Card::person(&version.created_by, by.clone());
                            row.child(who::chip(id, card, 16., cx))
                                .child(quiet("\u{b7}", cx))
                        })
                        .child(quiet(about, cx).min_w_0()),
                )
                .children(
                    version
                        .approvals
                        .iter()
                        .map(|stamp| draw_stamp(stamp_text(stamp, cx), cx)),
                )
        })))
    }
}

fn tag(version: i64, cx: &App) -> SharedString {
    cx.text_with("drive.approvals.versionTag", &[("version", version.into())])
}
fn stamp_text(stamp: &Stamp, cx: &App) -> SharedString {
    let date = cx.clock().date(stamp.approved_at as i64);
    cx.text_with(
        "drive.approvals.stamp",
        &[
            ("names", stamp.approver_names.join(", ").into()),
            ("date", date.into()),
            ("version", stamp.version_number.into()),
        ],
    )
}
fn draw_stamp(text: SharedString, cx: &App) -> Div {
    let ink = cx.paint().success;
    row()
        .items_start()
        .gap(px(6.))
        .child(
            symbol("check_circle")
                .size(px(14.))
                .mt(px(2.))
                .text_color(ink),
        )
        .child(div().flex_1().min_w_0().says(text))
}

/// The editor's own number of a version, which its note carries: `collab:12 · Before the review`.
fn native_revision(note: &str) -> Option<String> {
    let rest = &note[note.find("collab:")? + "collab:".len()..];
    let number: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!number.is_empty()).then_some(number)
}
/// A note without it.
fn without_revision(note: &str) -> String {
    let Some(number) = native_revision(note) else {
        return note.to_owned();
    };
    note.replacen(&format!("collab:{number}"), "", 1)
        .trim()
        .trim_start_matches('\u{b7}')
        .trim()
        .to_owned()
}

impl Render for Review {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A field for the comment of each approval that waits for the person.
        let waiting: Vec<String> = self
            .known
            .ready()
            .into_iter()
            .flat_map(|known| &known.approvals)
            .filter(|approval| approval.can_decide == Some(true))
            .map(|approval| approval.id.clone())
            .collect();
        for id in waiting {
            let say = cx.text("drive.approvals.commentPlaceholder");
            self.comments
                .entry(id)
                .or_insert_with(|| cx.new(|cx| InputState::new(window, cx).placeholder(say)));
        }
        let locked = self.known.ready().is_some_and(|known| known.lock.locked);
        let body = column()
            .gap(px(12.))
            .children(self.only.is_none().then(|| self.draw_head(locked, cx)))
            .children(self.said.as_ref().map(|said| match said {
                Ok(text) => hint(text.clone(), cx).into_any_element(),
                Err(text) => problem(text.clone(), cx).into_any_element(),
            }));
        let known = match &self.known {
            Loaded::Waiting => {
                return body.child(quiet(cx.text("drive.approvals.loading"), cx));
            }
            Loaded::Failed(error) => return body.child(problem(cx.problem(error), cx)),
            Loaded::Ready(known) => known,
        };
        // Those that wait for the person come first, then those that wait for others.
        let shown = |approval: &&Approval| self.only.as_ref().is_none_or(|id| *id == approval.id);
        let mut approvals: Vec<&Approval> = known.approvals.iter().filter(shown).collect();
        approvals.sort_by_key(|approval| match approval.status.as_str() {
            _ if approval.can_decide == Some(true) => 0,
            "pending" => 1,
            _ => 2,
        });
        let approvals: Vec<Div> = approvals
            .into_iter()
            .map(|approval| self.draw_approval(known, approval, cx))
            .collect();
        body.children(self.draw_lock(known, cx))
            .when(approvals.is_empty(), |body| {
                body.child(quiet(cx.text("drive.approvals.none"), cx))
            })
            .children(approvals)
            .children(self.draw_versions(known, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_carries_the_editors_number() {
        let note = "collab:12 \u{b7} Before the review";
        assert_eq!(native_revision(note).as_deref(), Some("12"));
        assert_eq!(without_revision(note), "Before the review");
        assert_eq!(native_revision("Before the review"), None);
        assert_eq!(without_revision("collab:3"), "");
    }
}
