//! Mail's own settings: how long a mail can be taken back, the signature, the reply while away, blocked senders, the
//! ways in for other programs, and old mail that is brought in. The page's dialogs are `modules/mail/client/*Dialog.tsx`.

mod access;
mod blocked;
mod copy;
mod imports;
mod server;
mod vacation;

use crate::{Mail, known::Mailbox, mailboxes::ALL, side::provider, told::list_time};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString, Window,
    div, prelude::*, px,
};
use gpui_component::{
    Icon, WindowExt,
    input::TextareaState,
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_api::mail::{
    SignatureGet, SignatureGetInput, SignatureUpdate, SignatureUpdateInput, UndoPreferenceGet,
    UndoPreferenceGetInput, UndoPreferenceGetOutput, UndoPreferenceUpdate,
    UndoPreferenceUpdateInput,
};
use ows_ui::{
    Answer, CallError, Calls, Loaded, MEDIUM, Named, Paints, Sides, When, Words,
    parts::{Ask, button, column, failed, field, menu_danger, menu_item, side_button, waiting},
    pick::choice_field,
};
use std::rc::Rc;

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
            .footer(ows_ui::parts::row().w_full().justify_to_end().child(close))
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
            .says(problem)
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
        let connects = self.status.ready().is_some_and(crate::add::offered);
        let mailbox = self.current().cloned();
        if mailbox.is_none() && !(self.mailbox == ALL && connects) {
            return div().into_any_element();
        }
        let one = mailbox.is_some();
        let known = mailbox.clone().unwrap_or_default();
        let own = known.personal_settings == Some(true);
        let native = one && known.provider == "native";
        type Do = fn(&Mailbox, &mut Window, &mut App);
        let entries: Vec<(&'static str, &'static str, &str, bool, Do)> = vec![
            (
                "settings-undo",
                "undo",
                "mail.undo.title",
                one,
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
                one,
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
        let outside = self.outside().map(|mailbox| self.draw_outside(mailbox, cx));
        let (this, add) = (cx.entity(), cx.text("mail.web.addMailbox"));
        let leave = cx.text("mail.web.disconnectMailbox");
        let menu = button.dropdown_menu(move |menu, _, cx| {
            let to = this.clone();
            let add =
                menu_item("settings-add", "add", add.clone()).on_click(move |_, window, cx| {
                    to.update(cx, |this, cx| this.add_mailbox(None, window, cx));
                });
            let menu = menu.max_w(px(320.)).when(connects, |menu| menu.item(add));
            let menu = entries.iter().fold(menu, |menu, (name, icon, label, act)| {
                let (mailbox, act) = (known.clone(), *act);
                let entry = menu_item(*name, icon, label.clone());
                menu.item(entry.on_click(move |_, window, cx| act(&mailbox, window, cx)))
            });
            let Some(outside) = outside.clone() else {
                return menu;
            };
            let to = this.clone();
            let leave = menu_danger("disconnect", "logout", leave.clone(), cx);
            menu.separator()
                .item(outside())
                .item(leave.on_click(move |_, window, cx| {
                    to.update(cx, |this, cx| this.ask_disconnect(window, cx));
                }))
        });
        div()
            .relative()
            .named("mail-settings")
            .child(menu)
            .into_any_element()
    }
}

impl Mail {
    /// What the settings say of a mailbox outside the workspace: which it is, where it is kept or why it cannot be
    /// looked at, and when it last was.
    fn draw_outside(&self, mailbox: &Mailbox, cx: &App) -> Rc<dyn Fn() -> PopupMenuItem> {
        let address = SharedString::from(&mailbox.address);
        let at = [("provider", provider(&mailbox.provider, cx).as_ref().into())];
        let blocked = self.unsynced(mailbox, cx);
        let stands = blocked.unwrap_or_else(|| cx.text_with("mail.web.connectedAt", &at));
        let last = mailbox.sync.as_ref().and_then(|sync| sync.last_synced_at);
        let last = last.map(|at| {
            let at = [("time", list_time(at, cx.clock()).into())];
            cx.text_with("mail.web.lastSyncedAt", &at)
        });
        Rc::new(move || {
            let (address, stands, last) = (address.clone(), stands.clone(), last.clone());
            let read = [Some(address.clone()), Some(stands.clone()), last.clone()];
            let read = read.into_iter().flatten().collect::<Vec<_>>().join(", ");
            PopupMenuItem::element(move |_, cx| {
                let paint = cx.paint();
                column()
                    .relative()
                    .max_w(px(288.))
                    .whitespace_normal()
                    .gap(px(2.))
                    .py(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(paint.on_surface_variant)
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(MEDIUM)
                            .text_color(paint.on_surface)
                            .says(address.clone()),
                    )
                    .child(stands.clone())
                    .children(last.clone())
                    .named("outside")
            })
            .accessibility_label(read)
            // It begins where the icons of the entries do.
            .icon(Icon::empty().size(px(0.)))
            .disabled(true)
        })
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
                        .says(cx.text_with("mail.undo.locked", &reason))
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
            .says(cx.text("mail.undo.help"))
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
            .says(cx.text_with("mail.signature.help", &mailbox))
            .child(inside)
            .children(wrong(self.problem.clone(), cx))
    }
}
