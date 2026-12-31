//! The mailboxes, folders and labels on the left.

use crate::known::{Label, Mailbox};
use crate::{
    Mail, View,
    compose::Start,
    mailboxes::{ALL, can_read, can_send, waits},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Icon,
    button::ButtonVariants,
    input::InputState,
    menu::{DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use ows_api::mail::{
    AccountRemove, AccountRemoveInput, ExternalSync, ExternalSyncInput, LabelCreate,
    LabelCreateInput, LabelDelete, LabelDeleteInput, LabelRename, LabelRenameInput,
    StatusGetOutput,
};
use ows_ui::{
    CallError, Calls, Loaded, MEDIUM, Named, Paints, Sides, Words,
    cut::{self, Said},
    parts::{
        Ask, avatar, button, column, confirm, glyph, input, on_row, quiet, row, side, side_button,
        side_head, side_main, side_row, side_row_button, side_section, symbol, toast_problem,
    },
    texts::grouped,
    tip::Tip,
};

/// Whether a mailbox can do something, or why not.
pub(crate) fn able(mailbox: &Mailbox, ability: &str) -> Result<(), Option<String>> {
    let known = mailbox.abilities.as_ref();
    let found = known.and_then(|all| all.iter().find(|one| one.ability == ability));
    match found {
        Some(found) if found.available => Ok(()),
        Some(found) => Err(found.reason.clone()),
        None => Err(None),
    }
}

/// Why a mailbox outside the workspace cannot be looked at now.
#[derive(Debug, PartialEq)]
enum Unsynced {
    /// What its provider needs first, in the server's words.
    Said(String),
    /// The organization turned such mailboxes off.
    Policy,
    /// It waits to be connected again.
    Waits,
}
fn unsynced(mailbox: &Mailbox, status: Option<&StatusGetOutput>) -> Option<Unsynced> {
    let allowed = status.and_then(|status| status.external_accounts_allowed);
    if allowed == Some(false) || !can_read(mailbox) {
        let mut ways = status
            .into_iter()
            .flat_map(|status| &status.connect)
            .flatten();
        let way = ways.find(|way| way.provider == mailbox.provider);
        let reason = way.and_then(|way| way.reason.clone());
        return Some(reason.map_or(Unsynced::Policy, Unsynced::Said));
    }
    waits(mailbox).then_some(Unsynced::Waits)
}

/// Where a mailbox is kept, by its provider's id.
pub(crate) fn provider(provider: &str, cx: &App) -> SharedString {
    let known = ["native", "gmail", "microsoft", "imap"];
    match known.iter().find(|known| **known == provider) {
        Some(known) => cx.text(&format!("mail.provider.{known}")),
        None => provider.to_owned().into(),
    }
}

/// What the menu of the mailboxes says of one.
#[derive(Clone, Default)]
struct Choice {
    mailbox: String,
    name: SharedString,
    about: SharedString,
    note: Option<SharedString>,
    /// Whether it waits to be connected again.
    waits: bool,
    unread: i64,
    /// Whether it is the person's main one among several.
    main: bool,
}
/// What sets a mailbox apart from the person's own in the workspace's mail.
fn note(mailbox: &Mailbox, cx: &App) -> Option<SharedString> {
    if waits(mailbox) {
        return Some(cx.text("mail.web.reconnectNeeded"));
    }
    let shared = mailbox.kind == "shared";
    if mailbox.provider != "native" {
        let at = provider(&mailbox.provider, cx);
        let by = cx.text("mail.web.sharedByProvider");
        return Some(if shared {
            format!("{at} \u{b7} {by}").into()
        } else {
            at
        });
    }
    let sends = can_send(mailbox);
    let text = match mailbox.kind.as_str() {
        "delegated" => "mail.web.retained",
        "shared" if sends => "mail.web.sharedSend",
        "shared" => "mail.web.sharedRead",
        _ => return None,
    };
    Some(cx.text(text))
}
/// A mailbox in that menu.
fn draw_choice(entry: &Choice, open: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let name = Said::new(&entry.name).weight(ows_ui::MEDIUM);
    let quieter = if open {
        paint.on_primary_container
    } else {
        paint.on_surface_variant
    };
    let line = |text: AnyElement| {
        div()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(quieter)
            .child(text)
    };
    let face = if entry.mailbox == ALL {
        // All of them have a star, as on the page.
        row()
            .flex_none()
            .size(px(32.))
            .justify_center()
            .rounded(px(5.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .child(symbol("star-fill").size(px(18.)))
            .into_any_element()
    } else {
        avatar(entry.name.clone(), None::<String>, 32.)
            .on_card(1.)
            .into_any_element()
    };
    row()
        .relative()
        .flex_1()
        .min_w_0()
        .min_h(px(56.))
        .py(px(4.))
        .gap(px(12.))
        .when(open, |line| {
            // It fills what the menu leaves around an entry.
            line.mx(px(-8.))
                .px(px(8.))
                .rounded(px(5.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
        })
        .child(face)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(div().line_height(px(18.)).child(cut::cut_of([name])))
                .child(line(cut::cut(entry.about.clone()).into_any_element()))
                .children(entry.note.clone().map(|note| {
                    let note = line(note.into_any_element());
                    note.when(entry.waits, |note| note.text_color(paint.error))
                })),
        )
        .children(waiting(entry.unread).map(|count| count.font_weight(FontWeight::BOLD)))
        .children(entry.main.then(|| {
            let main = quiet(cx.text("mail.services.primary"), cx)
                .font_weight(FontWeight::BOLD)
                .text_color(quieter);
            div().relative().child(main).named("main-mailbox")
        }))
        .children(open.then(|| symbol("check").size(px(18.))))
        .named(format!("mailbox {}", entry.mailbox))
}
/// A button with the reason why it cannot be pressed: one that is off says nothing itself.
fn why(id: &'static str, button: impl IntoElement, reason: Option<SharedString>) -> AnyElement {
    let Some(reason) = reason else {
        return button.into_any_element();
    };
    div()
        .id((id, 0_usize))
        .flex_none()
        .child(button)
        .tip(reason)
        .into_any_element()
}

/// The icon of a row, which is filled while the row is open.
fn filled(icon: &str, open: bool) -> Icon {
    if open {
        symbol(&format!("{icon}-fill"))
    } else {
        symbol(icon)
    }
}

/// How many wait in a folder, a label or a mailbox.
fn waiting(count: i64) -> Option<Div> {
    (count > 0).then(|| div().flex_none().text_size(px(12.)).says(grouped(count)))
}
/// The words of a row, as heavy as it is drawn, so that they end where its room does.
fn weight(unread: bool, open: bool) -> FontWeight {
    match (unread, open) {
        (true, _) => FontWeight::BOLD,
        (_, true) => MEDIUM,
        _ => FontWeight::NORMAL,
    }
}
/// A line under the rows, which says something of the mailbox.
fn said(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(16.))
        .text_size(px(12.))
        .line_height(px(16.))
        .opacity(0.8)
        .says(text.into())
}

impl Mail {
    pub(crate) fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        let writes = self.sender().is_some();
        let write = side_main("compose", cx)
            .icon(glyph("edit").size(px(16.)))
            .label(cx.text("mail.web.compose"))
            .disabled(!writes)
            .on_click(cx.listener(|this, _, window, cx| {
                this.compose(Start::New, None, window, cx);
            }))
            .named("compose");
        let read_only = !writes && !self.known().is_empty();
        let write = why(
            "compose",
            write,
            if read_only {
                Some(cx.text("mail.web.readOnly"))
            } else {
                writes.then(|| ows_ui::shortcuts::Key::Compose.tip(&cx.text("mail.web.compose")))
            },
        );
        let actions = row()
            .flex_none()
            .gap(px(4.))
            .child(self.draw_settings_menu(cx))
            .child(write);
        let inside = match &self.mailboxes {
            Loaded::Ready(all) if !all.is_empty() => column()
                .size_full()
                .overflow_y_scrollbar()
                .pb(px(12.))
                .child(self.draw_mailboxes(cx))
                .children(self.draw_folders(cx))
                .children(self.draw_labels(cx))
                .children(self.draw_account(cx))
                .into_any_element(),
            _ => div().into_any_element(),
        };
        side(cx)
            .child(side_head(cx.text("mail.name"), actions))
            .child(div().flex_1().min_h_0().child(inside))
    }

    /// The mailbox that is open, and a menu of the others.
    fn draw_mailboxes(&self, cx: &mut Context<Self>) -> AnyElement {
        let many = self.readable().count();
        let all: i64 = self.unread.values().sum();
        let mut entries: Vec<Choice> = vec![];
        if many > 1 {
            entries.push(Choice {
                mailbox: ALL.into(),
                name: cx.text("mail.web.allInboxes"),
                about: cx.text_with("mail.web.allInboxesHint", &[("count", many.into())]),
                unread: all,
                ..Default::default()
            });
        }
        let mailboxes = self.known();
        entries.extend(mailboxes.iter().map(|mailbox| Choice {
            mailbox: mailbox.address.clone(),
            name: mailbox.name.clone().into(),
            about: mailbox.address.clone().into(),
            note: note(mailbox, cx),
            waits: waits(mailbox),
            unread: self.unread.get(&mailbox.address).copied().unwrap_or(0),
            main: mailbox.primary == Some(true) && mailboxes.len() > 1,
        }));
        let open = entries.iter().find(|entry| entry.mailbox == self.mailbox);
        let (name, address) = open
            .map(|open| (open.name.clone(), open.about.clone()))
            .unwrap_or_default();
        let connects = self.status.ready().is_some_and(crate::add::offered);
        let (this, now) = (cx.entity(), self.mailbox.clone());
        let button = button("mailboxes")
            .custom(self.on_side(cx))
            .w_full()
            .h(px(44.))
            .px(px(8.))
            .rounded(px(6.))
            .accessibility_label(cx.text_with(
                "mail.web.mailboxMenu",
                &[("address", address.to_string().into())],
            ))
            .child(
                row()
                    .w_full()
                    .gap(px(8.))
                    .child(avatar(name.clone(), None::<String>, 28.).on_card(1.))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .items_to_start()
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_start()
                                    .line_height(px(20.))
                                    .font_weight(MEDIUM)
                                    .child(ows_ui::cut::cut(name)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_start()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .opacity(0.8)
                                    .child(ows_ui::cut::cut(address)),
                            ),
                    )
                    .child(symbol("keyboard_arrow_down").size(px(16.))),
            )
            .dropdown_menu(move |menu, _, cx| {
                let menu = menu.min_w(px(340.)).max_w(px(340.)).scrollable(true);
                let menu = entries.iter().fold(menu, |menu, entry| {
                    let (this, to) = (this.clone(), entry.mailbox.clone());
                    let (on, entry) = (entry.mailbox == now, entry.clone());
                    menu.item(
                        PopupMenuItem::element(move |_, cx| draw_choice(&entry, on, cx)).on_click(
                            move |_, window, cx| {
                                this.update(cx, |this, cx| {
                                    this.show(to.clone(), View::Inbox, window, cx);
                                });
                            },
                        ),
                    )
                });
                if !connects {
                    return menu;
                }
                let (add, this) = (cx.text("mail.web.addMailbox"), this.clone());
                menu.item(
                    PopupMenuItem::element(move |_, cx| {
                        let paint = cx.paint();
                        row()
                            .relative()
                            .w_full()
                            .min_h(px(40.))
                            .gap(px(12.))
                            .child(
                                row()
                                    .flex_none()
                                    .size(px(32.))
                                    .justify_center()
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_dashed()
                                    .border_color(paint.outline)
                                    .child(symbol("add").size(px(18.))),
                            )
                            .child(div().font_weight(FontWeight::BOLD).says(add.clone()))
                            .named("add-mailbox")
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.add_mailbox(None, window, cx));
                    }),
                )
            });
        div()
            .relative()
            .px(px(8.))
            .pb(px(12.))
            .child(button)
            .named("mailboxes")
            .into_any_element()
    }

    /// How far a mailbox of the workspace is shared with the person.
    fn draw_account(&self, cx: &mut Context<Self>) -> Option<Div> {
        let mailbox = self.current()?;
        let shared = mailbox.provider == "native" && mailbox.kind == "shared";
        let note = shared.then(|| note(mailbox, cx)).flatten();
        note.map(|note| said(note).pt(px(16.)))
    }
    /// The mailbox that is open, where it is kept outside the workspace.
    pub(crate) fn outside(&self) -> Option<&Mailbox> {
        self.current()
            .filter(|mailbox| mailbox.provider != "native")
    }
    /// Why such a mailbox cannot be looked at now.
    pub(crate) fn unsynced(&self, mailbox: &Mailbox, cx: &App) -> Option<SharedString> {
        Some(match unsynced(mailbox, self.status.ready())? {
            Unsynced::Said(reason) => reason.into(),
            Unsynced::Policy => cx.text("mail.web.syncDisabledPolicy"),
            Unsynced::Waits => cx.text("mail.web.reconnectNeeded"),
        })
    }
    /// Reads the list again. Of a mailbox outside the workspace its provider is asked first.
    pub(crate) fn renew(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(outside) = self.outside() else {
            return self.refresh(cx);
        };
        if self.syncing.is_some() || self.unsynced(outside, cx).is_some() {
            return;
        }
        let mailbox = outside.address.clone();
        self.syncing = Some(mailbox.clone());
        let input = ExternalSyncInput { mailbox };
        cx.call_in::<ExternalSync>(window, input, |this, answer, window, cx| {
            this.syncing = None;
            match answer {
                // It answers with the first of the inbox alone: what is open is read where it stands.
                Ok(_) => {
                    this.read(cx);
                    this.refresh(cx);
                }
                // The mailbox says itself that it waits to be connected again.
                Err(CallError::Refused(refused)) if refused.detail["reconnect"] == true => {
                    this.read(cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
        cx.notify();
    }
    pub(crate) fn ask_disconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.mailbox.clone();
        let lead = cx.text_with(
            "mail.web.removeConfirm",
            &[("address", address.to_string().into())],
        );
        let (title, this) = (cx.text("mail.web.disconnectMailbox"), cx.entity());
        confirm(
            title.clone(),
            lead,
            title,
            true,
            move |window, cx| {
                let input = AccountRemoveInput {
                    address: address.clone(),
                };
                this.update(cx, |_, cx| {
                    cx.call_in::<AccountRemove>(window, input, |this, answer, window, cx| {
                        match answer {
                            Ok(_) => {
                                this.mailbox.clear();
                                this.read(cx);
                            }
                            Err(error) => toast_problem(&error, window, cx),
                        }
                    });
                });
            },
            window,
            cx,
        );
    }

    fn draw_folders(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let all = self.mailbox == ALL;
        let rows = View::FOLDERS.iter().map(|(view, folder, icon)| {
            let known = self.folders.iter().find(|known| known.folder == *folder);
            let held = self.held.len() as i64;
            let waits = match view {
                View::Inbox if all => self.unread.values().sum(),
                View::Inbox => known.map_or(0, |known| known.unread),
                View::Drafts => known.map_or(0, |known| known.total - held),
                View::Spam => known.map_or(0, |known| known.total),
                _ => 0,
            };
            let open = self.view == *view;
            let view = view.clone();
            let unread = view == View::Inbox && waits > 0;
            let name = cx.text(&format!("mail.folder.{folder}"));
            side_row(*folder, name.clone(), open, cx)
                .when(unread, |row| row.font_weight(FontWeight::BOLD))
                .child(filled(icon, open).size(px(18.)))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(cut::cut_of([Said::new(&name).weight(weight(unread, open))])),
                )
                .children(waiting(waits))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.show(this.mailbox.clone(), view.clone(), window, cx);
                }))
                .named(format!("folder {folder}"))
                .into_any_element()
        });
        rows.collect()
    }

    fn draw_labels(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(mailbox) = self.current() else {
            return vec![];
        };
        let labels = able(mailbox, "labels");
        // A mailbox that is only kept can still have some to look through.
        if labels.is_err() && self.labels.is_empty() {
            return vec![];
        }
        let off = labels.is_err();
        let title = labels
            .err()
            .flatten()
            .map_or(cx.text("mail.label.createNew"), SharedString::from);
        let create = side_button("new-label", "add", title, cx)
            .disabled(off)
            .on_click(cx.listener(|this, _, window, cx| this.ask_label(None, vec![], window, cx)))
            .named("new-label");
        let head = row()
            .justify_between()
            .pe(px(8.))
            .child(side_section(cx.text("mail.label.labels")))
            .child(create)
            .into_any_element();
        let rows = self.labels.iter();
        let rows: Vec<_> = rows.map(|label| self.draw_label(label, off, cx)).collect();
        [head].into_iter().chain(rows).collect()
    }

    fn draw_label(&self, label: &Label, off: bool, cx: &mut Context<Self>) -> AnyElement {
        let view = View::Label(label.id.clone());
        let open = self.view == view;
        let group = SharedString::from(label.id.clone());
        let given = [("name", (&label.name).into())];
        type Done = fn(&mut Mail, &Label, &mut Window, &mut Context<Mail>);
        let acts: [(&'static str, &str, &str, Done); 2] = [
            (
                "rename-label",
                "edit",
                "mail.label.rename",
                |this, label, window, cx| {
                    this.ask_label(Some(label.clone()), vec![], window, cx);
                },
            ),
            (
                "delete-label",
                "close",
                "mail.label.delete",
                Self::ask_delete_label,
            ),
        ];
        // Both are seen under the pointer, where the number of what is unread stands otherwise.
        let acts = acts.map(|(name, icon, text, act)| {
            let own = label.clone();
            let button = side_row_button(name, icon, cx.text_with(text, &given), open, cx)
                .disabled(off)
                .on_click(cx.listener(move |this, _, window, cx| act(this, &own, window, cx)));
            let place = SharedString::from(format!("{name}-{}", label.id));
            div()
                .relative()
                .named(format!("{name} {}", label.name))
                // Its button is no click on the label.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(on_row(place, group.clone(), move |focus| {
                    button.track_focus(focus).into_any_element()
                }))
        });
        let unread = label.unread.unwrap_or(0);
        let count = waiting(unread).map(|count| {
            count
                .absolute()
                .ends_at(px(8.))
                .group_hover(group.clone(), |count| count.opacity(0.))
        });
        side_row(group.clone(), label.name.clone(), open, cx)
            .group(group)
            .pe(px(0.))
            .when(unread > 0, |row| row.font_weight(FontWeight::BOLD))
            .child(filled("label", open).size(px(18.)))
            .child(div().flex_1().truncate().child(cut::cut_of([
                Said::new(&label.name).weight(weight(unread > 0, open)),
            ])))
            .child(row().flex_none().children(acts))
            .children(count)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.show(this.mailbox.clone(), view.clone(), window, cx);
            }))
            .named(format!("label {}", label.name))
            .into_any_element()
    }

    /// Asks for a label's name: a new one, which `messages` then carry, or another for one there is.
    pub(crate) fn ask_label(
        &mut self,
        label: Option<Label>,
        messages: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name: Entity<InputState> = cx.new(|cx| InputState::new(window, cx));
        name.update(cx, |name, cx| {
            if let Some(label) = &label {
                name.set_value(label.name.clone(), window, cx);
            }
            name.focus(window, cx);
            name.select_all(window, cx);
        });
        let (title, action) = match label {
            Some(_) => ("mail.label.renameTitle", "mail.label.save"),
            None => ("mail.label.newTitle", "mail.label.create"),
        };
        let (lead, field) = (cx.text("mail.label.nameField"), name.clone());
        let this = cx.entity();
        Ask::new(cx.text(title), cx.text(action)).width(400.).open(
            move |_, cx| {
                let input = div()
                    .relative()
                    .child(input(&field, cx))
                    .named("label-name");
                ows_ui::parts::field(lead.clone(), input, cx).into_any_element()
            },
            move |window, cx| {
                let name = name.read(cx).value().trim().to_owned();
                if name.is_empty() {
                    return false;
                }
                let (label, messages) = (label.clone(), messages.clone());
                this.update(cx, |this, cx| {
                    this.name_label(label, name, messages, window, cx)
                });
                true
            },
            window,
            cx,
        );
    }
    fn name_label(
        &mut self,
        label: Option<Label>,
        name: String,
        messages: Vec<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mailbox = self.mailbox.clone();
        if let Some(label) = label {
            let input = LabelRenameInput {
                mailbox,
                label: label.id,
                name,
            };
            return cx.call_in::<LabelRename>(
                window,
                input,
                |this, answer, window, cx| match answer {
                    Ok(_) => this.refresh(cx),
                    Err(error) => toast_problem(&error, window, cx),
                },
            );
        }
        let input = LabelCreateInput { mailbox, name };
        cx.call_in::<LabelCreate>(
            window,
            input,
            move |this, answer, window, cx| match answer {
                Ok(made) if !messages.is_empty() => {
                    this.label(messages, made.label.id, true, window, cx);
                }
                Ok(_) => this.refresh(cx),
                Err(error) => toast_problem(&error, window, cx),
            },
        );
    }
    fn ask_delete_label(&mut self, label: &Label, window: &mut Window, cx: &mut Context<Self>) {
        let given = [("name", (&label.name).into())];
        let lead = cx.text_with("mail.label.deleteConfirm", &given);
        let (this, label) = (cx.entity(), label.id.clone());
        confirm(
            cx.text("mail.label.deleteTitle"),
            lead,
            cx.text("mail.web.delete"),
            true,
            move |window, cx| {
                let id = label.clone();
                this.update(cx, |this, cx| {
                    let input = LabelDeleteInput {
                        mailbox: this.mailbox.clone(),
                        label: id.clone(),
                    };
                    cx.call_in::<LabelDelete>(window, input, move |this, answer, window, cx| {
                        match answer {
                            Ok(_) if this.view == View::Label(id) => {
                                this.first_pages = Default::default();
                                this.show(this.mailbox.clone(), View::Inbox, window, cx);
                                this.read_folders(cx);
                            }
                            Ok(_) => this.refresh(cx),
                            Err(error) => toast_problem(&error, window, cx),
                        }
                    });
                });
            },
            window,
            cx,
        );
    }

    /// The colors of a button on the list on the left.
    fn on_side(&self, cx: &App) -> gpui_component::button::ButtonCustomVariant {
        let paint = cx.paint();
        gpui_component::button::ButtonCustomVariant::new(cx)
            .color(gpui::transparent_black())
            .foreground(paint.on_chrome_container)
            .hover(paint.on_chrome_container.opacity(0.12))
            .active(paint.on_chrome_container.opacity(0.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_mailbox_elsewhere_says_why_it_is_not_looked_at() {
        let mailbox = |read: bool, state: Option<&str>| {
            let mut mailbox = Mailbox {
                provider: "gmail".into(),
                state: state.map(str::to_owned),
                ..Default::default()
            };
            mailbox.rights.read = Some(read);
            mailbox
        };
        let status = |allowed: bool, reason: Option<&str>| -> StatusGetOutput {
            let mut way = json!({ "provider": "gmail", "available": reason.is_none() });
            if let Some(reason) = reason {
                way["reason"] = reason.into();
            }
            let known = StatusGetOutput {
                external_accounts_allowed: Some(allowed),
                ..Default::default()
            };
            let mut known = serde_json::to_value(known).unwrap();
            known["connect"] = json!([way]);
            serde_json::from_value(known).unwrap()
        };
        let why = |mailbox: Mailbox, status: StatusGetOutput| unsynced(&mailbox, Some(&status));
        assert_eq!(why(mailbox(true, None), status(true, None)), None);
        let waits = mailbox(true, Some("reconnect"));
        assert_eq!(why(waits, status(true, None)), Some(Unsynced::Waits));
        let off = why(mailbox(true, None), status(false, None));
        assert_eq!(off, Some(Unsynced::Policy));
        let off = why(mailbox(false, None), status(true, Some("Not set up")));
        assert_eq!(off, Some(Unsynced::Said("Not set up".into())));
    }
}
