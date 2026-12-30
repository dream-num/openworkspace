//! One calendar's own dialog, after the page's `SharingDialog`: who sees it and at which level, and several who are to
//! see it from now on. Under that is what the client alone has: its name and color, and its events as a file.

use crate::{
    choice::offered,
    dialogs::problem_text,
    marks::alike,
    model::{COLORS, color, ink_on},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, Role, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::DialogEntrance,
    input::InputState,
    scroll::ScrollableElement,
};
use ows_api::{
    calendar::{
        AccessList, AccessListInput, AccessListOutput, AccessRemove, AccessRemoveInput,
        AccessShare, AccessShareInput, CalendarDelete, CalendarDeleteInput, CalendarUpdate,
        CalendarUpdateInput, EventExport, EventExportInput, EventImport, EventImportInput,
        access_share::Subject, calendar_list::Calendar as Shared,
    },
    contacts::{AddressbookResolve, AddressbookResolveInput, addressbook_resolve::Entry},
    organization::{AudienceList, AudienceListInput},
};
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Sides, Words, Workspace,
    cut::cut,
    files,
    parts::{
        bare, button, column, confirm, failed, field, icon_button, input, quiet, row, symbol,
        waiting_rows,
    },
    pick::{Chosen, People, Someone, choice_field},
    who::{self, Card},
    written::{self, Keeps},
};
use std::{collections::HashMap, path::PathBuf};

const LEVELS: [&str; 4] = ["freeBusy", "read", "write", "manage"];
/// A group of recipients the organization keeps, as the server names it.
const AUDIENCE: &str = "organization.audience";
pub enum SharingSaid {
    Changed,
    /// The calendar is gone, and with it everything a form of it could hold.
    Deleted,
}

pub struct Sharing {
    calendar: Shared,
    name: Entity<InputState>,
    /// Of the dialog itself, which has it as it opens: the field is not taken before anybody asks for it.
    focus: FocusHandle,
    list: Loaded<AccessListOutput>,
    /// What the address book says of those who have it.
    entries: HashMap<String, Entry>,
    people: Entity<People>,
    /// Who is to see it from now on, in the order they were chosen.
    picked: Vec<Someone>,
    level: String,
    busy: bool,
    problem: Option<SharedString>,
    note: Option<SharedString>,
    _heard: Vec<Subscription>,
}
/// How large the face of whoever has the calendar is.
const FACE: f32 = 32.;
/// How wide the dialog is, and how much of the window it leaves free.
const WIDE: f32 = 520.;
const AROUND: f32 = 32.;

impl EventEmitter<SharingSaid> for Sharing {}

impl Sharing {
    pub fn show(calendar: Shared, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let view = cx.new(|cx| Self::new(calendar, window, cx));
        let sharing = view.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let busy = sharing.read(cx).busy;
            let room = ows_ui::frame::inner(window).size;
            dialog
                .centered()
                .entrance(DialogEntrance::Fade)
                .on_ok(|_, _, _| false)
                // Closed on the way, only some of those who were chosen would have it, and nobody would hear who.
                .keyboard(!busy)
                .overlay_closable(!busy)
                .leaves(|_, _| true)
                .close_button(false)
                .w(px(WIDE).min(room.width - px(AROUND)))
                .p(px(24.))
                .bg(ows_ui::share::dialog_ground(cx))
                .text_size(px(14.))
                .line_height(px(20.))
                .child(sharing.clone())
        });
        view.read(cx).focus.clone().focus(window, cx);
        view
    }
    fn new(calendar: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(calendar.name.clone()));
        let hint = cx.text("calendar.addPeopleOrGroups");
        let people = cx.new(|cx| {
            People::new(hint, window, cx)
                .finds(&["person", "group"], &["directory", "group"])
                .patient()
                .tall()
        });
        let heard = vec![
            cx.subscribe(&people, |this, _, _: &Chosen, cx| this.pick(cx)),
            // Share waits for what is typed.
            cx.observe(&people, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            calendar,
            name,
            focus: cx.focus_handle(),
            list: Loaded::Waiting,
            entries: HashMap::new(),
            people,
            picked: vec![],
            level: LEVELS[0].into(),
            busy: false,
            problem: None,
            note: None,
            _heard: heard,
        };
        this.read(cx);
        if Workspace::of(cx).has("organization") {
            cx.call::<AudienceList>(AudienceListInput {}, |this, answer, cx| {
                let all = answer.unwrap_or_default().into_iter().map(|one| {
                    let name = [("name", one.name.as_str().into())];
                    let under = cx.text_with("calendar.anyoneInAudience", &name);
                    let one = Someone {
                        kind: "group".into(),
                        id: one.id,
                        name: one.name,
                        source: AUDIENCE.into(),
                        ..Default::default()
                    };
                    (one, under)
                });
                let all = all.collect();
                this.people.update(cx, |people, _| people.also(all));
            });
        }
        this
    }

    /// Takes who was chosen out of the field into the lines under it.
    fn pick(&mut self, cx: &mut Context<Self>) {
        let new = self.people.update(cx, |people, cx| {
            let new = people.chosen().to_vec();
            people.set(vec![], cx);
            new
        });
        if self.picked.is_empty() {
            self.level = LEVELS[0].into();
        }
        self.picked.extend(new);
        self.leave_out(cx);
        cx.notify();
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let input = AccessListInput {
            calendar: self.calendar.id.clone(),
        };
        cx.call::<AccessList>(input, |this, answer, cx| {
            this.list.take(answer);
            this.leave_out(cx);
            this.know(cx);
        });
    }
    /// Everybody who has it: the owner, people, groups and groups of recipients.
    fn holders(&self) -> Vec<Subject> {
        let list = self.list.ready();
        let owner = list.map(|list| Subject {
            id: list.owner.id.clone(),
            kind: "user".into(),
        });
        let given = list.into_iter().flat_map(|list| &list.entries);
        let given = given.map(|one| subject_of(&one.subject));
        owner.into_iter().chain(given).collect()
    }
    /// Who has it already, or was chosen, is not offered again.
    fn leave_out(&mut self, cx: &mut Context<Self>) {
        let ids = self.holders().into_iter().map(|one| one.id);
        let ids: Vec<_> = ids
            .chain(self.picked.iter().map(|one| one.id.clone()))
            .collect();
        self.people.update(cx, |people, _| people.leave_out(ids));
    }
    /// Asks the address book for the addresses and faces of those who have it.
    fn know(&mut self, cx: &mut Context<Self>) {
        let ids = self.holders().into_iter();
        let ids = ids.filter(|one| one.kind != AUDIENCE && !self.entries.contains_key(&one.id));
        let ids: Vec<_> = ids.map(|one| one.id).collect();
        if ids.is_empty() {
            return;
        }
        let input = AddressbookResolveInput {
            ids: Some(ids),
            ..Default::default()
        };
        cx.call::<AddressbookResolve>(input, |this, answer, cx| {
            let found = answer.map(|answer| answer.entries).unwrap_or_default();
            this.entries
                .extend(found.into_iter().map(|one| (one.id.clone(), one)));
            cx.notify();
        });
    }
    fn heed<T>(&mut self, answer: Result<T, CallError>, cx: &mut Context<Self>) -> Option<T> {
        self.busy = false;
        match answer {
            Ok(answer) => {
                self.problem = None;
                cx.emit(SharingSaid::Changed);
                Some(answer)
            }
            Err(error) => {
                self.problem = Some(cx.problem(&error));
                None
            }
        }
    }

    fn update(&mut self, input: CalendarUpdateInput, window: &Window, cx: &mut Context<Self>) {
        self.busy = true;
        let input = CalendarUpdateInput {
            calendar: self.calendar.id.clone(),
            expected_version: self.calendar.version,
            ..input
        };
        cx.call_in::<CalendarUpdate>(window, input, |this, answer, _, cx| {
            if let Some(calendar) = this.heed(answer, cx) {
                this.calendar = calendar;
            }
        });
    }
    fn rename(&mut self, window: &Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() || name == self.calendar.name {
            return;
        }
        let input = CalendarUpdateInput {
            name: Some(name),
            ..Default::default()
        };
        self.update(input, window, cx);
    }

    /// Shares with everyone who was chosen, one after the other: the server takes one at a time. Whoever has it leaves
    /// the lines at once, so that another try after a failure is for the rest alone.
    fn share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.waits(cx) || self.picked.is_empty() {
            return;
        }
        self.problem = None;
        self.share_next(window, cx);
    }
    fn share_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = !self.picked.is_empty();
        cx.notify();
        let Some(next) = self.picked.first() else {
            cx.emit(SharingSaid::Changed);
            self.read(cx);
            return self.people.read(cx).focus_handle(cx).focus(window, cx);
        };
        let input = AccessShareInput {
            calendar: self.calendar.id.clone(),
            level: self.level.clone(),
            subject: Subject {
                kind: match (next.kind.as_str(), next.source.as_str()) {
                    (_, AUDIENCE) => AUDIENCE,
                    ("group", _) => "group",
                    _ => "user",
                }
                .into(),
                id: next.id.clone(),
            },
        };
        cx.call_in::<AccessShare>(window, input, |this, answer, window, cx| match answer {
            Ok(_) => {
                this.picked.remove(0);
                this.share_next(window, cx);
            }
            Err(error) => {
                this.busy = false;
                this.problem = Some(cx.problem(&error));
                // Some may have it by now.
                cx.emit(SharingSaid::Changed);
                this.read(cx);
                cx.notify();
            }
        });
    }
    /// Whether something is typed that stands for nobody yet.
    fn waits(&self, cx: &App) -> bool {
        !self.people.read(cx).typed(cx).trim().is_empty()
    }
    /// Lets everybody go who was chosen.
    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picked.clear();
        self.leave_out(cx);
        self.people.update(cx, |people, cx| {
            people.clear(window, cx);
            people.focus_handle(cx).focus(window, cx);
        });
        cx.notify();
    }
    fn give(&mut self, subject: Subject, level: String, window: &Window, cx: &mut Context<Self>) {
        self.busy = true;
        let input = AccessShareInput {
            calendar: self.calendar.id.clone(),
            level,
            subject,
        };
        cx.call_in::<AccessShare>(window, input, |this, answer, _, cx| {
            this.heed(answer, cx);
            this.read(cx);
        });
    }
    fn stop(&mut self, subject: Subject, window: &Window, cx: &mut Context<Self>) {
        self.busy = true;
        let input = AccessRemoveInput {
            calendar: self.calendar.id.clone(),
            subject,
        };
        cx.call_in::<AccessRemove>(window, input, |this, answer, _, cx| {
            this.heed(answer, cx);
            this.read(cx);
        });
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        confirm(
            cx.text_with(
                "calendar.deleteNamed",
                &[("name", self.calendar.name.as_str().into())],
            ),
            cx.text("calendar.deleteLead"),
            cx.text("calendar.delete"),
            true,
            move |window, cx| {
                this.update(cx, |this, cx| {
                    let input = CalendarDeleteInput {
                        calendar: this.calendar.id.clone(),
                    };
                    cx.call_in::<CalendarDelete>(window, input, |this, answer, window, cx| {
                        if this.heed(answer, cx).is_some() {
                            cx.emit(SharingSaid::Deleted);
                            window.close_dialog(cx);
                        }
                    });
                });
            },
            window,
            cx,
        );
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(false, window, cx, |this, paths, window, cx| {
            this.take_file(paths, window, cx);
        });
    }
    /// Reads the events of a file into the calendar.
    fn take_file(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let calendar = self.calendar.id.clone();
        self.note = None;
        import_files(calendar, paths, window, cx, |this, answer, cx| {
            match answer {
                Ok(text) => this.note = Some(text),
                Err(text) => this.problem = Some(text),
            }
            cx.emit(SharingSaid::Changed);
        });
    }
    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = EventExportInput {
            calendar: self.calendar.id.clone(),
        };
        self.note = None;
        cx.call_in::<EventExport>(window, input, |this, answer, window, cx| match answer {
            Ok(answer) => {
                let name = format!("{}.ics", this.calendar.name);
                files::place(&name, window, cx, move |this, path, _, cx| {
                    match std::fs::write(&path, &answer.ics) {
                        Ok(()) => {
                            let given = [("count", answer.events.into())];
                            this.note = Some(cx.text_with("calendar.ics.exported", &given));
                        }
                        Err(_) => this.problem = Some(cx.text("calendar.ics.notWritten")),
                    }
                    cx.notify();
                });
            }
            Err(error) => this.problem = Some(cx.problem(&error)),
        });
    }

    fn draw_look(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let changed = self.name.read(cx).value().trim() != self.calendar.name;
        let colors: Vec<_> = COLORS
            .iter()
            .map(|hex| {
                let ground = color(hex);
                let on = self.calendar.color.eq_ignore_ascii_case(hex);
                div()
                    .id(SharedString::from(*hex))
                    .role(Role::RadioButton)
                    .aria_label(*hex)
                    .relative()
                    .size(px(24.))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(ground)
                    .hover(|dot| dot.border_2().border_color(paint.outline))
                    .when(on, |dot| {
                        dot.flex()
                            .items_center()
                            .justify_center()
                            .child(symbol("check").size(px(15.)).text_color(ink_on(ground)))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let input = CalendarUpdateInput {
                            color: Some((*hex).into()),
                            ..Default::default()
                        };
                        this.update(input, window, cx);
                    }))
                    .named(format!("color {hex}"))
            })
            .collect();
        column()
            .gap(px(12.))
            .child(field(
                cx.text("calendar.calendarName"),
                row()
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .child(input(&self.name, cx))
                            .named("calendar-name"),
                    )
                    .children(changed.then(|| {
                        button("rename")
                            .primary()
                            .loading(self.busy)
                            .label(cx.text("calendar.save"))
                            .on_click(cx.listener(|this, _, window, cx| this.rename(window, cx)))
                            .named("rename")
                    })),
                cx,
            ))
            .child(row().flex_wrap().gap(px(8.)).children(colors))
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = [("name", self.calendar.name.as_str().into())];
        let close = icon_button("close", "close", cx.text("calendar.close"))
            .icon(symbol("close").min_size(px(20.)))
            .size(px(32.))
            .tab_index(100)
            .disabled(self.busy)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let title = div()
            .flex_1()
            .min_w_0()
            .text_size(px(20.))
            .line_height(px(28.))
            .font_weight(FontWeight::BOLD)
            .line_clamp(2)
            .text_ellipsis()
            .says(cx.text_with("calendar.sharingOf", &name));
        row().gap(px(6.)).child(title).child(close.named("close"))
    }

    fn levels(cx: &App) -> Vec<(String, SharedString)> {
        let named = |level: &str| cx.text(&format!("calendar.level.{level}"));
        let levels = LEVELS.iter().map(|level| (level.to_string(), named(level)));
        levels.collect()
    }

    /// Those who are to see it, at which level, and what makes it so.
    fn draw_picked(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let lines = self.picked.iter().enumerate().map(|(at, one)| {
            let name = [("name", one.name.as_str().into())];
            let without = cx.text_with("calendar.removeName", &name);
            let without = icon_button(("without", at), "close", without)
                .icon(symbol("close").min_size(px(18.)))
                .size(px(32.))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.picked.remove(at);
                    this.leave_out(cx);
                    cx.notify();
                }))
                .named(format!("without {}", one.name));
            let under = match (one.source.as_str(), one.kind.as_str()) {
                (AUDIENCE, _) => Some(cx.text_with("calendar.anyoneInAudience", &name)),
                (_, "group") => Some(cx.text("calendar.team.groupTag")),
                _ => one.email.clone().map(Into::into),
            };
            line(("picked", at), one, under, cx)
                .child(without)
                .named(format!("picked {}", one.name))
        });
        let lines = lines.collect::<Vec<_>>();
        let view = cx.entity();
        let level = choice_field(
            "level",
            &self.level,
            Self::levels(cx),
            move |level, _, cx| {
                view.update(cx, |this, cx| {
                    this.level = level;
                    cx.notify();
                });
            },
        );
        let cancel = bare(button("forget").label(cx.text("calendar.cancel")), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.forget(window, cx)))
            .named("forget");
        let share = button("share")
            .px(px(16.))
            .primary()
            .loading(self.busy)
            .disabled(self.waits(cx))
            .label(cx.text("calendar.share"))
            .on_click(cx.listener(|this, _, window, cx| this.share(window, cx)))
            .named("share");
        let actions = row().mt(px(20.)).gap(px(8.)).justify_to_end();
        vec![
            list("picked", lines),
            setting(cx.text("calendar.permission"), level, cx),
            actions.child(cancel).child(share).into_any_element(),
        ]
    }

    /// Who sees it, and what everybody in the organization sees of it.
    fn draw_holders(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let title = div()
            .mt(px(16.))
            .mb(px(8.))
            .text_size(px(15.))
            .font_weight(FontWeight::BOLD)
            .says(cx.text("calendar.peopleWithAccess"))
            .into_any_element();
        let holders = match &self.list {
            Loaded::Waiting => waiting_rows(2).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(given) => {
                let owner = given.owner.clone();
                let subject = Subject {
                    id: owner.id,
                    kind: "user".into(),
                };
                let (one, under) = self.known(&subject, owner.name, cx);
                let one = Someone {
                    picture: one.picture.or(owner.picture),
                    ..one
                };
                let fixed = div()
                    .flex_none()
                    .px(px(10.))
                    .text_color(cx.paint().on_surface_disabled)
                    .says(cx.text("calendar.owner"));
                let mut lines = vec![line("owner", &one, under, cx).child(fixed)];
                for (at, entry) in given.entries.iter().enumerate() {
                    let subject = subject_of(&entry.subject);
                    lines.push(self.draw_holder(at, subject, entry.name.clone(), &entry.level, cx));
                }
                list("holders", lines)
            }
        };
        let view = cx.entity();
        let options = ["none", "freeBusy", "read"].map(|one| {
            let text = cx.text(&format!("calendar.organization.{one}"));
            (one.to_owned(), text)
        });
        let organization = choice_field(
            "organization",
            &self.calendar.organization,
            options.into(),
            move |value, window, cx| {
                let input = CalendarUpdateInput {
                    organization: Some(value),
                    ..Default::default()
                };
                view.update(cx, |this, cx| this.update(input, window, cx));
            },
        );
        vec![
            title,
            holders,
            setting(cx.text("calendar.organizationAccess"), organization, cx),
        ]
    }
    /// Somebody who has it, as the address book knows them, and what stands under their name.
    fn known(
        &self,
        subject: &Subject,
        name: Option<String>,
        cx: &App,
    ) -> (Someone, Option<SharedString>) {
        let entry = self.entries.get(&subject.id);
        let name = entry.map(|one| one.name.clone()).or(name);
        let one = Someone {
            kind: if subject.kind == "user" {
                "person"
            } else {
                "group"
            }
            .into(),
            id: subject.id.clone(),
            name: name.unwrap_or_else(|| subject.id.clone()),
            email: entry.and_then(|one| one.email.clone()),
            picture: entry.and_then(|one| one.picture.clone()),
            ..Default::default()
        };
        let under = match subject.kind.as_str() {
            "user" => one.email.clone().map(Into::into),
            _ => Some(cx.text("calendar.team.groupTag")),
        };
        (one, under)
    }
    fn draw_holder(
        &self,
        at: usize,
        subject: Subject,
        name: Option<String>,
        level: &String,
        cx: &mut Context<Self>,
    ) -> Div {
        let (one, under) = self.known(&subject, name, cx);
        let name = one.name.clone();
        let said = [("name", name.as_str().into())];
        let (view, given) = (cx.entity(), subject.clone());
        let sign = cx.paint().on_surface_variant;
        let level = offered(
            format!("level {name}").into(),
            cx.text_with("calendar.levelFor", &said),
            Self::levels(cx),
            level,
            !self.busy,
            move |level, window, cx| {
                let given = given.clone();
                view.update(cx, |this, cx| this.give(given, level, window, cx));
            },
            |button: Button, value| {
                let arrow = symbol("arrow_drop_down").size(px(16.)).flex_none();
                let words = div().text_size(px(13.)).font_weight(FontWeight::NORMAL);
                let arrow = arrow.text_color(sign);
                let words = row().gap(px(10.)).child(words.says(value)).child(arrow);
                button.h(px(32.)).ps(px(12.)).pe(px(8.)).child(words)
            },
        );
        let stop = cx.text_with("calendar.stopSharing", &said);
        let stop = icon_button(("stop", at), "close", stop)
            .icon(symbol("close").min_size(px(16.)))
            .size(px(32.))
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.stop(subject.clone(), window, cx);
            }))
            .named(format!("stop {name}"));
        line(("holder", at), &one, under, cx)
            .child(level)
            .child(stop)
            .named(format!("shared {name}"))
    }

    /// What the client alone does with a calendar: its name, its color, its events as a file, and its end.
    fn draw_own(&self, cx: &mut Context<Self>) -> AnyElement {
        let mine = self.calendar.owner.id == Workspace::of(cx).me.user.id;
        let act =
            |name: &'static str, icon: &str, id: &str| crate::words::offer(name, icon, cx.text(id));
        let files = row()
            .flex_wrap()
            .gap(px(8.))
            .child(
                act("import", "upload", "calendar.ics.import")
                    .on_click(cx.listener(|this, _, window, cx| this.import(window, cx)))
                    .named("import"),
            )
            .child(
                act("export", "download", "calendar.ics.export")
                    .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)))
                    .named("export"),
            )
            .children((mine && !self.calendar.primary).then(|| {
                act("delete-calendar", "delete", "calendar.deleteCalendar")
                    .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                    .named("delete-calendar")
            }));
        let note = self.note.clone().map(|text| {
            let note = quiet(text, cx);
            div().relative().child(note).named("calendar-note")
        });
        column()
            .mt(px(20.))
            .pt(px(16.))
            .gap(px(16.))
            .border_t_1()
            .border_color(cx.paint().outline_variant)
            .child(self.draw_look(cx))
            .child(files)
            .children(note)
            .into_any_element()
    }
}

/// Somebody's line: their face, their name with what is under it, and room for what may be done with them.
fn line(
    at: impl Into<gpui::ElementId>,
    one: &Someone,
    under: Option<SharedString>,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let face = match one.kind.as_str() {
        "person" => {
            let picture = one.picture.clone();
            let face = ows_ui::people::person(&one.id, one.name.clone(), picture, FACE, cx);
            let card = Card::person(&one.id, &one.name).picture(one.picture.clone());
            who::known(at, card.email(one.email.clone()), face.on_card(1.).plain())
                .into_any_element()
        }
        _ => row()
            .size(px(FACE))
            .flex_none()
            .justify_center()
            .rounded(px(6.))
            .bg(paint.surface_container)
            .text_color(paint.on_surface_variant)
            .child(symbol("group").size(px(18.)))
            .into_any_element(),
    };
    let under = under.filter(|under| !under.is_empty()).map(|under| {
        let under = div()
            .text_size(px(12.))
            .line_height(px(16.))
            .child(cut(under));
        under.text_color(paint.on_surface_variant)
    });
    let name = div().font_weight(MEDIUM).child(cut(one.name.clone()));
    row()
        .relative()
        .flex_none()
        .min_h(px(48.))
        .py(px(4.))
        .gap(px(12.))
        .child(face)
        .child(column().flex_1().min_w_0().child(name).children(under))
}
fn list(id: &'static str, lines: Vec<Div>) -> AnyElement {
    let list = column().max_h(px(260.)).children(lines);
    list.id(id).overflow_y_scrollbar().into_any_element()
}
/// What is chosen for everybody at once, under its name.
fn setting(label: SharedString, value: Div, cx: &App) -> AnyElement {
    let label = div().text_color(cx.paint().on_surface_variant).says(label);
    column()
        .mt(px(16.))
        .gap(px(6.))
        .child(label)
        .child(value)
        .into_any_element()
}

fn subject_of(value: &serde_json::Value) -> Subject {
    alike(value)
}

/// Reads files of events into a calendar, and answers with a sentence that says what came of it, or what went wrong.
pub fn import_files<V: 'static>(
    calendar: String,
    paths: Vec<PathBuf>,
    window: &Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Result<SharedString, SharedString>, &mut Context<V>) + 'static,
) {
    cx.work_in(
        window,
        move |api| {
            let (mut created, mut updated, mut different) = (0i64, 0i64, 0i64);
            for path in paths {
                let ics = std::fs::read_to_string(&path).map_err(|_| None)?;
                let input = EventImportInput {
                    calendar: Some(calendar.clone()),
                    ics,
                };
                let answer = api.call::<EventImport>(&input).map_err(Some)?;
                created += answer.created.len() as i64;
                updated += answer.updated.len() as i64;
                different += answer.differences.len() as i64;
            }
            Ok((created, updated, different))
        },
        |this, answer: Result<_, Option<CallError>>, _, cx| {
            let said = match answer {
                Ok((created, updated, different)) => Ok(cx.text_with(
                    "calendar.ics.imported",
                    &[
                        ("created", created.into()),
                        ("updated", updated.into()),
                        ("different", different.into()),
                    ],
                )),
                Err(Some(error)) => Err(cx.problem(&error)),
                Err(None) => Err(cx.text("calendar.ics.notRead")),
            };
            then(this, said, cx);
        },
    );
}

impl Render for Sharing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = div()
            .relative()
            .mt(px(14.))
            .child(self.people.clone())
            .named("share-with");
        let body = if self.picked.is_empty() {
            let done = button("done")
                .px(px(16.))
                .primary()
                .label(cx.text("calendar.done"))
                .on_click(|_, window, cx| window.close_dialog(cx))
                .named("done");
            let done = row().mt(px(20.)).justify_to_end().child(done);
            let mut body = self.draw_holders(cx);
            body.push(self.draw_own(cx));
            body.push(done.into_any_element());
            body
        } else {
            self.draw_picked(cx)
        };
        column()
            .id("sharing")
            .track_focus(&self.focus)
            .relative()
            .child(written::Mark)
            .child(self.draw_head(cx))
            .children(problem_text(self.problem.as_ref(), cx))
            .child(field)
            .children(body)
            .named("sharing")
    }
}
