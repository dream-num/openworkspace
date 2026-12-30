//! What can be done: with the chosen files, in their menu and over the list, and in the New menu. What the person may
//! not do is there and cannot be clicked, as on the page, so that they know to ask.

use crate::{
    Drive,
    convert::{ask_for_copy, edit_in},
    details::Part,
    file::{File, MADE, editors},
    place::Place,
};
use gpui::{App, Context, Entity, Hsla, SharedString, Window, prelude::*, px};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use ows_ui::{
    Sides, Words, Workspace,
    kind::look,
    parts::{long_menu, menu_item, menu_words, symbol},
    share::{Action as Way, entries, send_entries},
};
use std::rc::Rc;

pub type Act = Rc<dyn Fn(&mut Drive, &mut Window, &mut Context<Drive>)>;

#[derive(Clone)]
pub struct Action {
    pub name: &'static str,
    pub icon: &'static str,
    pub text: SharedString,
    pub allowed: bool,
    /// Whether it stands over the list as well, and not in the menu alone.
    pub handy: bool,
    section: Section,
    /// The second level it stands in, where that holds more than one.
    under: Option<Under>,
    pub act: Act,
}

/// What stands together in the menu, with a line between one and the next.
#[derive(Clone, Copy, PartialEq)]
enum Section {
    Open,
    Work,
    More,
    Trash,
}

/// What opens into a second level, so that the first holds what is done every day.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Under {
    Share,
    Organize,
    About,
    Here,
}
impl Under {
    fn look(self) -> (&'static str, &'static str) {
        match self {
            Under::Share => ("person_add", "drive.share"),
            Under::Organize => ("drive_file_move", "drive.organize"),
            Under::About => ("info", "drive.about"),
            Under::Here => ("computer", "drive.page.sync"),
        }
    }
}

pub(crate) fn action(
    name: &'static str,
    icon: &'static str,
    text: SharedString,
    act: impl Fn(&mut Drive, &mut Window, &mut Context<Drive>) + 'static,
) -> Action {
    Action {
        name,
        icon,
        text,
        allowed: true,
        handy: false,
        section: Section::Open,
        under: None,
        act: Rc::new(act),
    }
}
impl Action {
    pub(crate) fn allowed(mut self, allowed: bool) -> Self {
        self.allowed = allowed;
        self
    }
    fn handy(mut self) -> Self {
        self.handy = true;
        self
    }
    fn at(mut self, section: Section) -> Self {
        self.section = section;
        self
    }
    pub(crate) fn under(mut self, under: Under) -> Self {
        self.under = Some(under);
        self.at(Section::More)
    }
}

/// Everything that can be done with these files.
fn actions(drive: &Drive, files: &[File], cx: &App) -> Vec<Action> {
    let all = files.to_vec();
    let every = |may: fn(&File) -> bool| files.iter().all(may);
    let mut out = vec![];
    if files.is_empty() {
        return out;
    }
    if drive.place == Place::Trash || files.iter().any(|file| file.trashed_at.is_some()) {
        let restored = all.clone();
        out.push(
            action(
                "restore",
                "restore_from_trash",
                cx.text("drive.restore"),
                move |this, window, cx| this.restore(restored.clone(), window, cx),
            )
            .allowed(every(|file| file.capabilities.can_trash))
            .handy(),
        );
        out.push(
            action(
                "delete",
                "delete",
                cx.text("drive.deleteForever"),
                move |this, window, cx| this.ask_to_delete(all.clone(), window, cx),
            )
            .allowed(every(|file| file.capabilities.can_delete))
            .handy(),
        );
        return out;
    }
    let one = match files {
        [file] => Some(file.clone()),
        _ => None,
    };
    // The page of one file has it open.
    let is_open = matches!(drive.place, Place::Preview(_));
    if let Some(file) = one.clone() {
        if !is_open {
            let opened = file.clone();
            out.push(action(
                "open",
                match file.kind.as_str() {
                    _ if file.is_folder() => "folder",
                    "upload" => "visibility",
                    kind => look(kind, cx).0,
                },
                cx.text("drive.open"),
                move |this, window, cx| this.open_file(&opened, window, cx),
            ));
        }
        // What is open has the browser as a button at its head, so the menu does not say it again.
        if !file.is_folder() && !is_open {
            let shown = file.clone();
            out.push(action(
                "window",
                "picture_in_picture_alt",
                cx.text("ui.window.apart"),
                move |this, window, cx| this.open_apart(&shown, window, cx),
            ));
        }
        for (kind, name) in editors(&file, cx)
            .iter()
            .zip(["edit-copy", "edit-other-copy"])
        {
            let edited = file.clone();
            out.push(
                action(
                    name,
                    look(kind, cx).0,
                    edit_in(kind, cx),
                    move |_, window, cx| {
                        ask_for_copy(&edited, kind, window, cx);
                    },
                )
                .allowed(file.capabilities.can_duplicate && file.capabilities.can_download),
            );
        }
        if file.is_protected() {
            let asked = file.clone();
            out.push(action(
                "ask-browser",
                "lock",
                cx.text("drive.askForThisBrowser"),
                move |this, window, cx| this.ask_for_browser(&asked, window, cx),
            ));
        }
    }
    let downloaded = all.clone();
    out.push(
        action(
            "download",
            "download",
            cx.text("drive.download"),
            move |this, window, cx| this.download(downloaded.clone(), window, cx),
        )
        .allowed(every(|file| file.capabilities.can_download))
        .handy()
        .at(Section::Work),
    );
    if let Some(file) = one.clone() {
        let renamed = file.clone();
        out.push(
            action(
                "rename",
                "edit",
                cx.text("drive.rename"),
                move |this, window, cx| this.rename(&renamed, window, cx),
            )
            .allowed(file.capabilities.can_edit)
            .at(Section::Work),
        );
        if !file.is_folder() {
            let copied = file.clone();
            out.push(
                action(
                    "copy",
                    "content_copy",
                    cx.text("drive.makeACopy"),
                    move |this, window, cx| this.copy(&copied, window, cx),
                )
                .allowed(file.capabilities.can_duplicate)
                .at(Section::Work),
            );
            let of_extensions = drive.acts_of_extensions(&file, cx);
            out.extend(of_extensions.into_iter().map(|act| act.at(Section::Work)));
        }
        if file.is_drive() {
            let managed = file.clone();
            out.push(
                action(
                    "manage",
                    "group",
                    cx.text("drive.teamDrives.manage"),
                    move |this, window, cx| this.manage(&managed, window, cx),
                )
                .handy()
                .at(Section::More),
            );
        }
        let shared = file.clone();
        out.push(
            action(
                "share",
                "person_add",
                cx.text("drive.share"),
                move |this, window, cx| this.share(&shared, window, cx),
            )
            .under(Under::Share),
        );
    }
    if !files.iter().any(File::is_drive) {
        let moved = all.clone();
        out.push(
            action(
                "move",
                "drive_file_move",
                cx.text("drive.move"),
                move |this, window, cx| this.ask_where(moved.clone(), window, cx),
            )
            .allowed(every(|file| file.capabilities.can_move))
            .handy()
            .under(Under::Organize),
        );
    }
    let starred = every(File::is_starred);
    let stars = all.clone();
    out.push(
        action(
            "star",
            // Filled in the menu of an open file alone, as on the page.
            if starred && is_open {
                "star-fill"
            } else {
                "star"
            },
            cx.text(if starred {
                "drive.removeFromStarred"
            } else {
                "drive.addToStarred"
            }),
            move |this, window, cx| this.star(stars.clone(), !starred, window, cx),
        )
        .handy()
        .under(Under::Organize),
    );
    if let Some(file) = one {
        out.extend(about(&file, drive.can_publish(), cx));
    }
    out.extend(drive.acts_here(files, cx));
    out.push(
        action(
            "trash",
            "delete",
            cx.text("drive.moveToTrash"),
            move |this, window, cx| this.trash(all.clone(), window, cx),
        )
        .allowed(every(|file| file.capabilities.can_trash))
        .handy()
        .at(Section::Trash),
    );
    out
}

/// Publishing, which stands with where a file is, and then what is known about it, its versions and its approvals. Only
/// what Drive keeps itself has versions that can be approved, and there is something to publish into only where a shared
/// drive takes files so.
fn about(file: &File, can_publish: bool, cx: &App) -> Vec<Action> {
    let mut out = vec![];
    let is_ours = !file.is_folder() && file.source.is_none();
    if is_ours && can_publish {
        let published = file.clone();
        out.push(
            action(
                "publish",
                "cloud_upload",
                cx.text("drive.publish.action"),
                move |this, window, cx| this.publish(&published, window, cx),
            )
            .under(Under::Organize),
        );
    }
    let informed = file.clone();
    let title = if file.is_folder() {
        "drive.folderInformation"
    } else {
        "drive.fileInformation"
    };
    let mut known = vec![
        action("info", "info", cx.text(title), move |this, window, cx| {
            this.inform(&informed, Part::Facts, window, cx);
        })
        .handy(),
    ];
    if is_ours {
        let reviewed = file.clone();
        known.push(action(
            "versions",
            "history",
            cx.text("drive.approvals.versionsMenu"),
            move |this, window, cx| this.inform(&reviewed, Part::Review, window, cx),
        ));
        let asked = file.clone();
        known.push(
            action(
                "approval",
                "admin_panel_settings",
                cx.text("drive.approvals.requestAction"),
                move |this, window, cx| this.ask_for_approval(&asked, window, cx),
            )
            .allowed(file.capabilities.can_edit),
        );
    }
    if !file.is_folder() {
        let told = file.clone();
        known.push(action(
            "notify",
            "notifications",
            cx.text("drive.notificationSettings"),
            move |this, window, cx| this.ask_what_to_tell(&told, window, cx),
        ));
    }
    // Without approvals there is too little for a second level.
    out.extend(known.into_iter().map(|act| match is_ours {
        true => act.under(Under::About),
        false => act.at(Section::More),
    }));
    out
}

/// Those that stand over the list.
pub fn toolbar(drive: &Drive, files: &[File], cx: &App) -> Vec<Action> {
    let mut actions = actions(drive, files, cx);
    actions.retain(|action| action.handy);
    actions
}

fn item(action: &Action, view: &Entity<Drive>) -> PopupMenuItem {
    let (act, view) = (action.act.clone(), view.clone());
    menu_item(action.name, action.icon, action.text.clone())
        .disabled(!action.allowed)
        .on_click(move |_, window, cx| view.update(cx, |this, cx| act(this, window, cx)))
}

/// The menu of the chosen files, or of the place where none is.
pub fn on_chosen(
    menu: PopupMenu,
    view: &Entity<Drive>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let drive = view.read(cx);
    let chosen = drive.chosen();
    if chosen.is_empty() {
        return new_files(menu, view, window, cx);
    }
    on_files(menu, view, &chosen, window, cx)
}

fn second_level(
    menu: PopupMenu,
    under: Under,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
    entries: impl Fn(PopupMenu, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> PopupMenu {
    let (icon, label) = under.look();
    // The room that `menu_line` gives every other line of the menu.
    let icon = symbol(icon).size(px(18.)).my(px(6.)).me(px(6.));
    let label = cx.text(label);
    menu.submenu_with_icon(Some(icon), label, window, cx, move |menu, _, cx| {
        entries(menu, cx)
    })
}

/// The ways to share a file. Who has a shared drive are its members, so of one there is the link alone.
fn ways_to_share(
    menu: PopupMenu,
    file: File,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    second_level(menu, Under::Share, window, cx, move |menu, cx| {
        let named = cx.text("drive.share");
        let is_drive = file.is_drive();
        let keeps = move |way: Way| !is_drive || way == Way::Copy;
        entries(menu, &Drive::shared(&file), Some(named), keeps, cx)
    })
}

/// The menu of these files.
pub fn on_files(
    menu: PopupMenu,
    view: &Entity<Drive>,
    files: &[File],
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let actions = actions(view.read(cx), files, cx);
    let all_allowed = actions.iter().all(|action| action.allowed);
    let mut menu = long_menu(menu, window);
    let mut section = None;
    for these in actions.chunk_by(|one, next| one.under.is_some() && one.under == next.under) {
        let first = &these[0];
        let before = section.replace(first.section);
        if before.is_some_and(|before| before != first.section) {
            menu = menu.separator();
        }
        menu = match (first.under, files) {
            (Some(Under::Share), [file]) => {
                if !file.is_folder() && file.source.is_none() {
                    let attach = file.kind == "upload"
                        && file.capabilities.can_download
                        && !file.is_protected();
                    menu = send_entries(menu, &Drive::shared(file), attach, cx);
                }
                ways_to_share(menu, file.clone(), window, cx)
            }
            // One alone is quicker to reach where it is.
            (Some(under), _) if these.len() > 1 => {
                let these = these.to_vec();
                let view = view.clone();
                second_level(menu, under, window, cx, move |menu, _| {
                    let items = these.iter().map(|action| item(action, &view));
                    items.fold(menu, PopupMenu::item)
                })
            }
            _ => menu.item(item(first, view)),
        };
    }
    if !all_allowed {
        menu = menu.separator().label(cx.text("drive.askForAccess"));
    }
    menu
}

impl Drive {
    /// Whether the person can make shared drives at all: a guest of the organization cannot.
    pub fn makes_drives(cx: &App) -> bool {
        let me = &Workspace::of(cx).me;
        let role = me.workspace.as_ref().map(|here| &*here.role);
        role.is_some_and(|role| role != "guest") && me.scopes.iter().any(|scope| scope == "write")
    }
    /// Whether the organization lets its people make shared drives.
    pub fn allows_drives(&self) -> bool {
        let policy = self.creation.ready();
        policy.is_none_or(|policy| policy.allow_shared_drive_creation)
    }
    /// Why the organization lets nobody make files of a kind, where it does not.
    pub fn refusal(&self, kind: &str) -> Option<String> {
        let policy = self.creation.ready()?;
        if !policy.allow_file_creation {
            return Some(policy.reason.clone().unwrap_or_default());
        }
        policy.disabled_kinds.get(kind).cloned()
    }
}

/// The New menu: a folder, uploads, and every kind of file. What the organization turned off says why.
pub fn new_files(
    menu: PopupMenu,
    view: &Entity<Drive>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let drive = view.read(cx);
    let creation = drive.creation.ready().cloned();
    let may_add = drive.may_add();
    let allows_drives = drive.allows_drives();
    let modules = &Workspace::of(cx).modules;
    let kinds: Vec<&'static str> = MADE
        .into_iter()
        .filter(|kind| match *kind {
            "form" => modules.contains("forms"),
            "site" => modules.contains("sites"),
            _ => modules.contains("office"),
        })
        .collect();
    let act = |act: fn(&mut Drive, &mut Window, &mut Context<Drive>)| {
        let view = view.clone();
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| act(this, window, cx));
        }
    };
    let entry = |name: &'static str, icon, id: &str, kind: &str| {
        menu_item(name, icon, cx.text(id)).disabled(!may_add || drive.refusal(kind).is_some())
    };
    let mut menu = long_menu(menu, window)
        .item(
            entry(
                "new-folder",
                "create_new_folder",
                "drive.newFolder",
                "folder",
            )
            .on_click(act(Drive::new_folder)),
        )
        .separator()
        .item(
            entry("upload-files", "upload_file", "drive.fileUpload", "upload")
                .on_click(act(Drive::choose_files)),
        )
        .item(
            entry(
                "upload-folder",
                "drive_folder_upload",
                "drive.folderUpload",
                "upload",
            )
            .on_click(act(Drive::choose_folder)),
        )
        .item(
            menu_item(
                "from-template",
                "grid_view",
                cx.text("drive.orgTemplates.fromTemplate"),
            )
            .disabled(
                !may_add
                    || !modules.contains("office")
                    || creation
                        .as_ref()
                        .is_some_and(|policy| !policy.allow_file_creation),
            )
            .on_click(act(Drive::choose_template)),
        )
        .when(Drive::may_import(cx), |menu| {
            menu.item(
                menu_item("import", "archive", cx.text("drive.importFromTools"))
                    .on_click(act(Drive::import)),
            )
        })
        .separator();
    for kind in &kinds {
        let (view, kind) = (view.clone(), *kind);
        menu = menu.item(
            kind_item(
                format!("new {kind}"),
                look(kind, cx),
                cx.text(&format!("drive.kind.{kind}")),
            )
            .disabled(!may_add || drive.refusal(kind).is_some())
            .on_click(move |_, window, cx| {
                view.update(cx, |this, cx| this.make(kind, window, cx));
            }),
        );
    }
    if Drive::makes_drives(cx) {
        menu = menu.separator().item(
            menu_item("new-drive", "folder_special", cx.text("drive.newProject"))
                .disabled(!allows_drives)
                .on_click(act(Drive::new_drive)),
        );
    }
    let reasons: std::collections::BTreeSet<String> = kinds
        .iter()
        .filter_map(|kind| drive.refusal(kind))
        .filter(|reason| !reason.is_empty())
        .collect();
    for reason in reasons {
        menu = menu.separator().label(reason);
    }
    menu
}

/// An entry of a menu that makes a file: its icon has the color of the kind.
fn kind_item(
    name: String,
    (icon, color): (&'static str, Hsla),
    text: SharedString,
) -> PopupMenuItem {
    menu_words(name, text).icon(symbol(icon).size(px(18.)).text_color(color))
}
