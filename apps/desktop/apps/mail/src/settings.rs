//! Mail's own settings: how long a mail can be taken back, the signature, the reply while away, blocked senders, the
//! ways in for other programs, and old mail that is brought in. The page's dialogs are `modules/mail/client/*Dialog.tsx`.

mod access;
mod blocked;
mod copy;
mod imports;
mod server;
mod vacation;

use crate::Mail;
use crate::known::Mailbox;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Window,
    div, prelude::*, px,
};
use gpui_component::{WindowExt, input::TextareaState, menu::DropdownMenu};
use ows_api::mail::{
    SignatureGet, SignatureGetInput, SignatureUpdate, SignatureUpdateInput, UndoPreferenceGet,
    UndoPreferenceGetInput, UndoPreferenceGetOutput, UndoPreferenceUpdate,
    UndoPreferenceUpdateInput,
};
use ows_ui::{
    Answer, CallError, Calls, Loaded, Named, Paints, Words,
    parts::{Ask, button, column, failed, field, menu_item, side_button, waiting},
    pick::choice_field,
};

/// How long a mail can be taken back, in seconds.
const SECONDS: [i64; 5] = [5, 10, 15, 20, 30];
/// As long as a signature may be.
const LONGEST: usize = 2047;
/// How wide most of the dialogs are.
const WIDE: f32 = 640.;

/// A dialog of the settings.
trait Sheet: Render + Sized {
    /// Whether there is something to save. Until then its button waits.
    fn ready(&self, cx: &App) -> bool;
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>);
}
/// Shows one with a button that saves. It closes when the server has taken it.
fn show<V: Sheet>(title: &str, width: f32, view: Entity<V>, window: &mut Window, cx: &mut App) {
    let (shown, ready) = (view.clone(), view.clone());
    Ask::new(cx.text(title), cx.text("mail.vacation.save"))
        .width(width)
        .ready(move |cx| ready.read(cx).ready(cx))
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                view.update(cx, |view, cx| view.save(window, cx));
                false
            },
            window,
            cx,
        );
}
/// Shows one that has nothing to save.
fn look<V: Render>(title: &str, width: f32, view: Entity<V>, window: &mut Window, cx: &mut App) {
    let (title, close) = (cx.text(title), cx.text("mail.read.close"));
    window.open_dialog(cx, move |dialog, _, _| {
        let close = button("close-settings")
            .label(close.clone())
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("close-settings");
        crate::framed(dialog, title.clone(), width)
            .child(view.clone())
            .footer(ows_ui::parts::row().w_full().justify_end().child(close))
    });
}
/// How high what scrolls in a dialog may be: its title and its buttons stay in the window.
fn room(window: &Window) -> gpui::Pixels {
    (window.viewport_size().height - px(190.)).max(px(200.))
}
/// Whether somebody else changed it meanwhile: it is read again before it is saved.
fn is_stale(error: &CallError) -> bool {
    matches!(error.code(), "conflict")
}
fn wrong(problem: Option<SharedString>, cx: &App) -> Option<Div> {
    let ink = cx.paint().error;
    problem.map(|problem| {
        div()
            .relative()
            .text_color(ink)
            .child(problem)
            .named("settings-problem")
    })
}

impl Mail {
    pub(crate) fn draw_settings_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = side_button(
            "mail-settings",
            "settings",
            cx.text("mail.web.settings"),
            cx,
        );
        let Some(mailbox) = self.current().or_else(|| self.sender()).cloned() else {
            return div().into_any_element();
        };
        let own = mailbox.personal_settings == Some(true);
        let native = mailbox.provider == "native";
        type Do = fn(&Mailbox, &mut Window, &mut App);
        let entries: Vec<(&'static str, &'static str, &str, bool, Do)> = vec![
            (
                "settings-undo",
                "undo",
                "mail.undo.title",
                true,
                |_, window, cx| {
                    let view = cx.new(UndoTime::new);
                    show("mail.undo.title", 440., view, window, cx);
                },
            ),
            (
                "settings-signature",
                "edit",
                "mail.signature.title",
                own,
                |mailbox, window, cx| {
                    let view = cx.new(|cx| Signature::new(mailbox.address.clone(), window, cx));
                    show("mail.signature.title", WIDE, view, window, cx);
                },
            ),
            (
                "settings-vacation",
                "reply",
                "mail.vacation.title",
                own,
                |mailbox, window, cx| {
                    let view =
                        cx.new(|cx| vacation::Vacation::new(mailbox.address.clone(), window, cx));
                    show("mail.vacation.title", WIDE, view, window, cx);
                },
            ),
            (
                "settings-import",
                "move_to_inbox",
                "mail.import.personalTitle",
                own,
                |mailbox, window, cx| {
                    let view =
                        cx.new(|cx| imports::Imports::new(mailbox.address.clone(), window, cx));
                    look("mail.import.personalTitle", 560., view, window, cx);
                },
            ),
            (
                "settings-blocked",
                "person_remove",
                "mail.blocked.title",
                true,
                |mailbox, window, cx| {
                    let view =
                        cx.new(|cx| blocked::Blocks::new(mailbox.address.clone(), window, cx));
                    look("mail.blocked.title", WIDE, view, window, cx);
                },
            ),
            (
                "settings-access",
                "language",
                "mail.access.title",
                native,
                |mailbox, window, cx| {
                    let view =
                        cx.new(|cx| access::Access::new(mailbox.address.clone(), window, cx));
                    look("mail.access.title", WIDE, view, window, cx);
                },
            ),
            (
                "settings-aliases",
                "alternate_email",
                "mail.aliases.title",
                native,
                |mailbox, window, cx| {
                    let view = cx.new(|cx| access::Aliases::new(mailbox.address.clone(), cx));
                    look("mail.aliases.title", WIDE, view, window, cx);
                },
            ),
        ];
        let entries: Vec<_> = entries
            .into_iter()
            .filter(|entry| entry.3)
            .map(|(name, icon, text, _, act)| (name, icon, cx.text(text), act))
            .collect();
        let menu = button.dropdown_menu(move |menu, _, _| {
            entries.iter().fold(menu, |menu, (name, icon, label, act)| {
                let (mailbox, act) = (mailbox.clone(), *act);
                let entry = menu_item(*name, icon, label.clone());
                menu.item(entry.on_click(move |_, window, cx| act(&mailbox, window, cx)))
            })
        });
        div()
            .relative()
            .named("mail-settings")
            .child(menu)
            .into_any_element()
    }
}

/// How long a mail can be taken back.
struct UndoTime {
    saved: Loaded<UndoPreferenceGetOutput>,
    seconds: Option<i64>,
    problem: Option<SharedString>,
}
impl UndoTime {
    fn new(cx: &mut Context<Self>) -> Self {
        let this = Self {
            saved: Loaded::Waiting,
            seconds: None,
            problem: None,
        };
        this.read(cx);
        this
    }
    fn read(&self, cx: &mut Context<Self>) {
        cx.call::<UndoPreferenceGet>(UndoPreferenceGetInput {}, |this, answer, cx| {
            if let Ok(saved) = &answer {
                this.seconds = saved
                    .personal_seconds
                    .filter(|_| saved.locked_reason.is_none());
            }
            this.saved.take(answer);
            cx.notify();
        });
    }
}
impl Sheet for UndoTime {
    fn ready(&self, _: &App) -> bool {
        let saved = self.saved.ready();
        saved.is_some_and(|saved| {
            saved.locked_reason.is_none() && saved.personal_seconds != self.seconds
        })
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self
            .saved
            .ready()
            .filter(|saved| saved.locked_reason.is_none())
        else {
            return;
        };
        if saved.personal_seconds == self.seconds {
            return window.close_dialog(cx);
        }
        let input = UndoPreferenceUpdateInput {
            expected_member: saved.member.clone(),
            expected_version: saved.version,
            expected_workspace: saved.workspace.clone(),
            seconds: self.seconds,
        };
        cx.call_in::<UndoPreferenceUpdate>(
            window,
            input,
            |this, answer, window, cx| match answer {
                Ok(_) => window.close_dialog(cx),
                Err(error) => {
                    this.problem = Some(cx.problem(&error));
                    if is_stale(&error) {
                        this.read(cx);
                    }
                    cx.notify();
                }
            },
        );
    }
}
impl Render for UndoTime {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inside = match &self.saved {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(saved) => {
                let inherit = [("seconds", saved.organization_seconds.into())];
                let inherit = cx.text_with("mail.undo.inherit", &inherit);
                if let Some(reason) = &saved.locked_reason {
                    let reason = [("reason", reason.into())];
                    column()
                        .gap(px(8.))
                        .child(inherit)
                        .child(cx.text_with("mail.undo.locked", &reason))
                        .into_any_element()
                } else {
                    let own = SECONDS.map(|seconds| {
                        let given = [("seconds", seconds.into())];
                        (Some(seconds), cx.text_with("mail.undo.seconds", &given))
                    });
                    let choices = std::iter::once((None, inherit)).chain(own).collect();
                    let view = cx.entity();
                    let choose =
                        choice_field("undo-time", &self.seconds, choices, move |to, _, cx| {
                            view.update(cx, |this, cx| {
                                this.seconds = to;
                                cx.notify();
                            });
                        });
                    field(cx.text("mail.undo.period"), choose, cx).into_any_element()
                }
            }
        };
        column()
            .gap(px(12.))
            .child(cx.text("mail.undo.help"))
            .child(inside)
            .children(wrong(self.problem.clone(), cx))
    }
}

/// What stands under every mail that is begun.
struct Signature {
    mailbox: String,
    text: Entity<TextareaState>,
    saved: Loaded<(String, String)>,
    problem: Option<SharedString>,
}
impl Signature {
    fn new(mailbox: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = Self {
            mailbox,
            text: cx.new(|cx| TextareaState::new(window, cx)),
            saved: Loaded::Waiting,
            problem: None,
        };
        this.read(window, cx);
        this
    }
    fn read(&self, window: &mut Window, cx: &mut Context<Self>) {
        let input = SignatureGetInput {
            mailbox: self.mailbox.clone(),
        };
        cx.call_in::<SignatureGet>(window, input, |this, answer, window, cx| {
            this.take(answer.map(|answer| (answer.state, answer.text)), window, cx);
        });
    }
    fn take(
        &mut self,
        answer: Answer<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Ok((_, text)) = &answer {
            self.text.update(cx, |field, cx| {
                field.set_value(text.clone(), window, cx);
                field.focus(window, cx);
            });
        }
        self.saved.take(answer);
        cx.notify();
    }
}
impl Sheet for Signature {
    fn ready(&self, cx: &App) -> bool {
        let saved = self.saved.ready();
        saved.is_some_and(|(_, saved)| *saved != *self.text.read(cx).value())
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((state, saved)) = self.saved.ready() else {
            return;
        };
        let text = self.text.read(cx).value().to_string();
        if text == *saved {
            return window.close_dialog(cx);
        }
        if text.encode_utf16().count() > LONGEST {
            let most = [("count", (LONGEST as i64).into())];
            self.problem = Some(cx.text_with("mail.signature.tooLong", &most));
            return cx.notify();
        }
        let input = SignatureUpdateInput {
            expected_state: state.clone(),
            mailbox: self.mailbox.clone(),
            text,
        };
        cx.call_in::<SignatureUpdate>(window, input, |this, answer, window, cx| match answer {
            Ok(_) => window.close_dialog(cx),
            Err(error) => {
                this.problem = Some(cx.problem(&error));
                if is_stale(&error) {
                    this.read(window, cx);
                }
                cx.notify();
            }
        });
    }
}
impl Render for Signature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mailbox = [("mailbox", (&self.mailbox).into())];
        let inside = match &self.saved {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this: &mut Self, _, window, cx| this.read(window, cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) => {
                let text = ows_ui::parts::area(&self.text, cx).h(px(110.));
                let text = div().relative().child(text).named("signature");
                field(cx.text("mail.signature.text"), text, cx).into_any_element()
            }
        };
        column()
            .gap(px(12.))
            .child(cx.text_with("mail.signature.help", &mailbox))
            .child(inside)
            .children(wrong(self.problem.clone(), cx))
    }
}
