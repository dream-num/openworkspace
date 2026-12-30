//! Sharing a thing from wherever it is shown: the button with its two halves, the actions behind its arrow, and what
//! each does. On the page it is `platform/client-core/src/sharing/index.tsx`.
//!
//! The dialog is Drive's, which registers it with [`draws`]: it opens over whatever is shown, so that nobody loses the
//! place they share from. Mail takes the letter that is prepared for it by the key in its address.

use crate::{
    look::{MEDIUM, Paints, over},
    parts::{Named, base_button, glyph, menu_item, row, toast, toast_note, toast_problem},
    route::Route,
    sides::Sides,
    tip::Tip,
    workspace::{Words, Workspace, open as open_place},
};
use gpui::{
    Anchor, App, ClipboardItem, Global, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::FluentBuilder, px,
};
use gpui_component::{
    Disableable,
    button::{ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenu},
};
use ows_api::mail::{MailboxList, MailboxListInput};
use ows_client::{Api, api::Answer, new_id};
use serde_json::Value;
use std::{
    rc::Rc,
    sync::{Mutex, PoisonError},
};

/// Less room than this in the window, and the button has no word.
const NARROW: f32 = 780.;

pub type Then = Rc<dyn Fn(&mut Window, &mut App)>;

/// What can be done about sharing, in the order of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Copy,
    Chat,
    Mail,
    Attachment,
    Manage,
}

/// A file as the place knows it from which it is shared.
#[derive(Clone, Default)]
pub struct Shared {
    pub id: String,
    pub kind: String,
    pub name: String,
    /// The role somebody new has at first, where the place knows better than Editor.
    pub role: Option<&'static str>,
    /// Leads to the parts of the file that are protected, where its editor has them.
    pub parts: Option<Then>,
    /// Hears that the dialog is closed: who has the file may be others now.
    pub closed: Option<Then>,
}
impl Shared {
    pub fn new(id: impl Into<String>, kind: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            name: name.into(),
            ..Self::default()
        }
    }
    /// Somebody new has this role at first.
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }
    pub fn closed(mut self, then: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.closed = Some(Rc::new(then));
        self
    }
}

/// What a kind of file is when it is handed on, where its app knows more than the file says: a form is answered by one
/// address and edited by another. On the page it is `DeliveryItem`.
#[derive(Clone, Debug, Default)]
pub struct Delivery {
    pub title: String,
    /// The file whose access is managed, as Drive lists it. None where the person may not see it.
    pub file: Option<Value>,
    pub policy: Option<Policy>,
    pub publication: Option<Publication>,
}
/// The roles that such a thing has, and what they are called there.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub roles: &'static [&'static str],
    pub first: &'static str,
    pub label: fn(&str, &App) -> SharedString,
    pub hint: fn(&str, &App) -> Option<SharedString>,
}
/// A thing that others answer: where they do, while it is open to them, and where it is managed.
#[derive(Clone, Debug, Default)]
pub struct Publication {
    pub reply: Option<String>,
    pub manage: String,
}
/// Reads it anew each time: whether a form is open may have changed since its card was drawn.
pub type Delivers = fn(&Api, &str) -> Answer<Delivery>;
/// Opens Drive's dialog, to manage who has it or to send it.
pub type Dialog = fn(Shared, Action, &mut Window, &mut App);

static DIALOG: Mutex<Option<Dialog>> = Mutex::new(None);
static KINDS: Mutex<Vec<(&'static str, Delivers)>> = Mutex::new(vec![]);

/// Brings the dialog. Once, when the client starts.
pub fn draws(dialog: Dialog) {
    *DIALOG.lock().unwrap_or_else(PoisonError::into_inner) = Some(dialog);
}
/// Says how a kind of file is handed on. Once, when the client starts.
pub fn delivers(kind: &'static str, how: Delivers) {
    let mut kinds = KINDS.lock().unwrap_or_else(PoisonError::into_inner);
    if !kinds.iter().any(|(known, _)| *known == kind) {
        kinds.push((kind, how));
    }
}
pub fn delivery(kind: &str) -> Option<Delivers> {
    let kinds = KINDS.lock().unwrap_or_else(PoisonError::into_inner);
    let known = kinds.iter().find(|(known, _)| *known == kind);
    known.map(|(_, how)| *how)
}

/// The address of a file for whoever gets it.
pub fn link(id: &str, cx: &App) -> String {
    format!("{}/d/{id}", Workspace::of(cx).api.address())
}

/// A letter that is prepared for Mail. Nothing is granted by it: Mail asks who of its readers can open the file before
/// it sends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub subject: String,
    pub text: String,
    /// The id, the name and the kind of the file that goes along as a card.
    pub file: Option<(String, String, String)>,
    /// The sender explicitly chose a copy rather than the ordinary Drive card.
    pub as_attachment: bool,
}
struct Ready {
    key: String,
    /// Whose it is, and from which address it goes: it is nobody else's after they signed out.
    account: String,
    address: String,
    letter: Letter,
}
#[derive(Default)]
struct Letters(Option<Ready>);
impl Global for Letters {}

/// The letter of this key for this address, once.
pub fn take_letter(key: &str, address: &str, cx: &mut App) -> Option<Letter> {
    let account = Workspace::of(cx).account();
    let letters = &mut cx.default_global::<Letters>().0;
    if letters.as_ref()?.key != key {
        return None;
    }
    let ready = letters.take()?;
    (ready.account == account && ready.address == address).then_some(ready.letter)
}

/// Whether the workspace has what an action needs.
fn has(action: Action, cx: &App) -> bool {
    let workspace = Workspace::of(cx);
    match action {
        Action::Copy | Action::Manage => true,
        Action::Chat => workspace.has("chat"),
        Action::Mail | Action::Attachment => workspace.has("mail"),
    }
}
const ALL: [Action; 4] = [Action::Copy, Action::Chat, Action::Mail, Action::Manage];

/// The actions as entries of a menu, those for which `keeps` says so. `manage` names the last one where the menu itself
/// is called Share.
pub fn entries(
    menu: PopupMenu,
    shared: &Shared,
    manage: Option<SharedString>,
    keeps: impl Fn(Action) -> bool,
    cx: &App,
) -> PopupMenu {
    action_entries(
        menu,
        shared,
        manage,
        ALL.into_iter().filter(|a| keeps(*a)),
        cx,
    )
}

/// Direct file-menu shortcuts. The full Share menu always keeps the link option.
pub fn send_entries(menu: PopupMenu, shared: &Shared, attach: bool, cx: &App) -> PopupMenu {
    let mail = if attach {
        Action::Attachment
    } else {
        Action::Mail
    };
    action_entries(menu, shared, None, [Action::Chat, mail], cx)
}

fn action_entries(
    menu: PopupMenu,
    shared: &Shared,
    manage: Option<SharedString>,
    actions: impl IntoIterator<Item = Action>,
    cx: &App,
) -> PopupMenu {
    let delivered = delivery(&shared.kind).is_some();
    let mut menu = menu;
    for action in actions {
        if !has(action, cx) {
            continue;
        }
        let (name, icon, label) = match action {
            Action::Copy if delivered => ("share copy", "link", cx.text("ui.share.copyReply")),
            Action::Copy => ("share copy", "link", cx.text("ui.share.copyLink")),
            Action::Chat => ("share chat", "chat", cx.text("ui.share.chat")),
            Action::Mail => ("share mail", "mail", cx.text("ui.share.mail")),
            Action::Attachment => ("send attachment", "mail", cx.text("ui.share.attachment")),
            Action::Manage => (
                "share manage",
                "person_add",
                manage.clone().unwrap_or_else(|| cx.text("ui.share.manage")),
            ),
        };
        if action == Action::Manage && manage.is_none() {
            menu = menu.separator();
        }
        let shared = shared.clone();
        menu = menu.item(
            menu_item(name, icon, label)
                .on_click(move |_, window, cx| run(action, shared.clone(), window, cx)),
        );
    }
    menu
}

/// Does one of them.
pub fn run(action: Action, shared: Shared, window: &mut Window, cx: &mut App) {
    match action {
        Action::Copy => copy(shared, window, cx),
        Action::Mail => mail(shared, false, window, cx),
        Action::Attachment => mail(shared, true, window, cx),
        Action::Chat | Action::Manage => open(shared, action, window, cx),
    }
}
/// The ground of a dialog, which in the dark is raised from that of the page under it, as every dialog of the page is.
pub fn dialog_ground(cx: &App) -> gpui::Hsla {
    let paint = cx.paint();
    match crate::pieces::is_dark(cx) {
        true => paint.surface_container_high,
        false => paint.surface,
    }
}
/// Opens the dialog in which it is managed who has a file.
pub fn manage(shared: Shared, window: &mut Window, cx: &mut App) {
    open(shared, Action::Manage, window, cx);
}
fn open(shared: Shared, action: Action, window: &mut Window, cx: &mut App) {
    let dialog = *DIALOG.lock().unwrap_or_else(PoisonError::into_inner);
    match dialog {
        // The menu it was chosen in, and a dialog that it is opened from, are done first.
        Some(dialog) => window.defer(cx, move |window, cx| dialog(shared, action, window, cx)),
        None => open_place(Route::of(["drive", "share", &shared.id]), window, cx),
    }
}

/// Reads what a thing is when it is handed on, and says what went wrong.
fn resolve(
    shared: &Shared,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Option<Delivery>, &mut Window, &mut App) + 'static,
) {
    let Some(delivers) = delivery(&shared.kind) else {
        return then(None, window, cx);
    };
    let (api, id) = (Workspace::of(cx).api.clone(), shared.id.clone());
    let answer = crate::work::aside(move || delivers(&api, &id));
    window
        .spawn(cx, async move |cx| {
            let Ok(answer) = answer.await else { return };
            let _ = cx.update(|window, cx| match answer {
                Ok(delivery) => then(Some(delivery), window, cx),
                Err(error) => toast_problem(&error, window, cx),
            });
        })
        .detach();
}

fn copy(shared: Shared, window: &mut Window, cx: &mut App) {
    let own = link(&shared.id, cx);
    resolve(&shared, window, cx, move |delivery, window, cx| {
        let publication = delivery.and_then(|delivery| delivery.publication);
        let link = match publication {
            None => own,
            Some(Publication {
                reply: Some(reply), ..
            }) => format!("{}/{reply}", Workspace::of(cx).api.address()),
            Some(_) => return toast_note(cx.text("ui.share.unpublished"), window, cx),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        toast(cx.text("ui.share.linkCopied"), window, cx);
    });
}

fn mail(shared: Shared, as_attachment: bool, window: &mut Window, cx: &mut App) {
    let account = Workspace::of(cx).account();
    resolve(&shared.clone(), window, cx, move |delivery, window, cx| {
        if Workspace::of(cx).account() != account {
            return;
        }
        let origin = Workspace::of(cx).api.address().to_string();
        let letter = match delivery {
            None => Letter {
                subject: shared.name.clone(),
                text: String::new(),
                file: Some((shared.id, shared.name, shared.kind)),
                as_attachment,
            },
            Some(delivery) => {
                let publication = delivery.publication.unwrap_or_default();
                let Some(reply) = publication.reply else {
                    return toast_note(cx.text("ui.share.unpublished"), window, cx);
                };
                Letter {
                    subject: delivery.title,
                    text: format!("{origin}/{reply}"),
                    file: None,
                    as_attachment: false,
                }
            }
        };
        let api = Workspace::of(cx).api.clone();
        let answer = crate::work::aside(move || api.call::<MailboxList>(&MailboxListInput {}));
        window
            .spawn(cx, async move |cx| {
                let Ok(answer) = answer.await else { return };
                let _ = cx.update(|window, cx| {
                    if Workspace::of(cx).account() != account {
                        return;
                    }
                    match answer {
                        Ok(answer) => {
                            let sends = answer.mailboxes.into_iter();
                            let mut sends = sends.filter(|one| {
                                one.rights.send_as == Some(true)
                                    && one.state.as_deref() != Some("reconnect")
                            });
                            match sends.next() {
                                Some(mailbox) => write(letter, mailbox.address, window, cx),
                                None => toast_note(cx.text("ui.share.noMailbox"), window, cx),
                            }
                        }
                        Err(error) => toast_problem(&error, window, cx),
                    }
                });
            })
            .detach();
    });
}
fn write(letter: Letter, address: String, window: &mut Window, cx: &mut App) {
    let (key, account) = (new_id(), Workspace::of(cx).account());
    let route = Route::of(["mail", &address, "inbox"]).with("shared", &key);
    cx.default_global::<Letters>().0 = Some(Ready {
        key,
        account,
        address,
        letter,
    });
    open_place(route, window, cx);
}

/// How large the button is, and how much of it there is room for.
#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    /// In the head of an editor.
    Whole,
    /// The same without its word.
    Sign,
    /// Among the actions for what is chosen in a list.
    Compact,
}
impl Size {
    /// The one for a head, by the room there is.
    pub fn of_head(has_room: bool) -> Self {
        if has_room { Self::Whole } else { Self::Sign }
    }
    /// How much room it takes.
    pub fn wide(self, word: f32) -> f32 {
        match self {
            Self::Whole => 16. + 18. + 8. + word + 12. + 36.,
            Self::Sign => 38. + 36.,
            Self::Compact => 38. + 36.,
        }
    }
}

/// The button with its two halves: the first opens who has it, the arrow the other ways.
pub fn split(
    shared: Shared,
    size: Size,
    off: Option<SharedString>,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let size = match size {
        Size::Whole if window.viewport_size().width < px(NARROW) => Size::Sign,
        size => size,
    };
    let (high, round) = match size {
        Size::Compact => (28., 8.),
        _ => (36., 18.),
    };
    let (ground, ink) = (paint.secondary_container, paint.on_secondary_container);
    let hover = over(ink, 0.1, ground);
    let look = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(ink)
        .hover(hover)
        .active(hover);
    let is_off = off.is_some();
    let first = shared.clone();
    let hint = off.unwrap_or_else(|| cx.text("ui.share.manage"));
    let label = cx.text("ui.share");
    let word = (size == Size::Whole).then(|| {
        div()
            .text_size(px(14.))
            .font_weight(MEDIUM)
            .whitespace_nowrap()
            .says(label.clone())
    });
    let half = |id: &'static str| {
        base_button(id)
            .custom(look)
            .bg(ground)
            .h(px(high))
            .p_0()
            .disabled(is_off)
    };
    let menu = shared;
    row()
        .flex_none()
        .child(
            half("share")
                .accessibility_label(label)
                .map(|button| match size {
                    Size::Whole => button.ps(px(16.)).pe(px(12.)),
                    _ => button.px(px(10.)),
                })
                .rounded_s(px(round))
                .rounded_e(px(0.))
                .child(row().gap(px(8.)).child(glyph("person_add")).children(word))
                .on_click(move |_, window, cx| manage(first.clone(), window, cx))
                .tip(hint)
                .named("share"),
        )
        .child(
            div()
                .relative()
                .child(
                    half("share-options")
                        .accessibility_label(cx.text("ui.share.options"))
                        .w(px(36.))
                        .rounded_s(px(0.))
                        .rounded_e(px(round))
                        .border_s_1()
                        .border_color(over(ink, 0.22, ground))
                        .child(glyph("keyboard_arrow_down"))
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |popup, _, cx| {
                            entries(popup.min_w(px(208.)), &menu, None, |_| true, cx)
                        }),
                )
                .named("share-options"),
        )
}
