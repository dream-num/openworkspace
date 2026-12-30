//! What is done with a file from its home, the ways to one that is elsewhere, and the menu that leads to the other
//! homes.

use crate::{
    Home,
    kinds::{Brings, KINDS},
};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, Div, Entity, InteractiveElement, IntoElement,
    ParentElement, SharedString, Styled, Window, div, px,
};
use gpui_component::{
    Disableable,
    input::InputState,
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
};
use ows_api::drive::{FileTrash, FileTrashInput, FileUpdate, FileUpdateInput};
use ows_client::transfer::{self, Destination};
use ows_ui::{
    Answer, Calls, Named, Route, Sides, Words, Workspace, apart,
    drive::{Shelf, ask_files},
    files,
    marks::app_mark,
    parts::{
        Ask, button, check, glyph, icon_button, input, menu_item, menu_line, sized, toast,
        toast_note, toast_problem, toast_with,
    },
    share::{Shared, send_entries},
    start::recent::File,
    tip::Tip,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// A file of another program that one of Office is made of.
enum Source {
    Computer(PathBuf),
    /// One that lies in Drive as it was sent: its id and its name.
    Drive(String, String),
}

/// What the menu leads to besides the kinds of Office: every other app that makes files, by its id, its module and the
/// text of its name. The first stands before Office, as in the page's drawer.
const MAKERS: [(&str, &str, &str); 5] = [
    ("meet", "meet", "office.app.meet"),
    ("flows", "automation", "office.app.flows"),
    ("copilot", "copilot", "office.app.copilot"),
    ("forms", "forms", "office.app.forms"),
    ("sites", "sites", "office.app.sites"),
];

impl Home {
    /// The apps that make files, and what the page's drawer has under them.
    pub fn draw_menu(&self, cx: &mut Context<Self>) -> Div {
        let own = self.office.kind();
        // Every sign stands in one column, after the place of the tick at the app that is open.
        let line = move |name: String, words: SharedString, sign: fn(&str, &App) -> AnyElement| {
            let (label, is_own) = (words.clone(), name == own);
            PopupMenuItem::element(move |_, cx| {
                let line = menu_line().child(sign(&name, cx)).says(words.clone());
                line.named(format!("to {name}"))
            })
            .icon(check(is_own))
            .checked(is_own)
            .accessibility_label(label)
        };
        let to = move |id: &'static str, name: SharedString| {
            line(id.into(), name, |id, cx| app_mark(id, 20., cx))
                .on_click(move |_, window, cx| ows_ui::open(Route::of([id]), window, cx))
        };
        let button = icon_button("menu", "menu", cx.text("office.menu"));
        let button = button.dropdown_menu(move |menu, _, cx| {
            let menu = menu.min_w(px(240.)).max_h(px(640.)).scrollable(true);
            let others = |menu: PopupMenu, some: &[(&'static str, &str, &str)], cx: &App| {
                let there = some
                    .iter()
                    .filter(|(_, module, _)| Workspace::of(cx).has(module));
                there.fold(menu, |menu, (id, _, name)| menu.item(to(id, cx.text(name))))
            };
            let mut menu = others(menu, &MAKERS[..1], cx);
            for office in &KINDS {
                menu = menu.item(to(office.kind(), cx.text(office.name)));
            }
            let menu = others(menu, &MAKERS[1..], cx);
            let sign = |name: &str, _: &App| sized(name, 20.).into_any_element();
            let settings = line("settings".into(), cx.text("office.settings"), sign);
            let help = line("help".into(), cx.text("office.help"), sign);
            menu.separator()
                .item(settings.on_click(|_, window, cx| {
                    ows_ui::open(Route::of(["settings"]), window, cx);
                }))
                .item(help.on_click(|_, window, cx| {
                    ows_ui::open(Route::of(["help"]), window, cx);
                }))
                .separator()
                .item(to("drive", cx.text("office.app.drive")))
        });
        div().relative().flex_none().child(button).named("menu")
    }

    pub fn draw_more(&self, file: &File, cx: &mut Context<Self>) -> Div {
        let (this, menu_of) = (cx.entity(), file.clone());
        let label = cx.text_with("office.actions", &[("name", (&file.name).into())]);
        let more = icon_button("more", "more_vert", label)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                Self::menu_of(menu, &this, &menu_of, cx)
            });
        let more = div().relative().child(more);
        // The menu is its own: a click on it does not open the file behind it.
        let more = more.named(format!("more {}", file.name));
        div().flex_none().occlude().child(more)
    }
    pub fn menu_of(menu: PopupMenu, this: &Entity<Self>, file: &File, cx: &mut App) -> PopupMenu {
        let act = |item: PopupMenuItem,
                   act: fn(&mut Self, &File, &mut Window, &mut Context<Self>)| {
            let (this, file) = (this.clone(), file.clone());
            item.on_click(move |_, window, cx| {
                this.update(cx, |this, cx| act(this, &file, window, cx));
            })
        };
        let rename = menu_item("rename", "text_fields", cx.text("office.rename"));
        let remove = menu_item("remove", "delete", cx.text("office.remove"));
        let out = menu_item("open-apart", "open_in_new", cx.text("ui.window.apart"));
        let menu = menu.item(act(rename.disabled(!file.may("canEdit")), Self::rename));
        let shared = Shared::new(&file.id, &file.kind, &file.name);
        send_entries(menu, &shared, false, cx)
            .item(act(remove.disabled(!file.may("canTrash")), Self::remove))
            .item(act(out, |_, file, window, cx| {
                Workspace::expect_file(&file.id, &file.name, &file.kind, cx);
                apart::opens(&Route::of(["file", &file.id]), window, cx);
            }))
    }

    fn rename(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        let name = file.name.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        // The name that is there is written over, unless one goes on from it.
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        let (shown, this, id) = (field.clone(), cx.entity(), file.id.clone());
        Ask::new(cx.text("office.rename"), cx.text("office.ok"))
            .width(420.)
            .open(
                move |_, cx| input(&shown, cx).into_any_element(),
                move |window, cx| {
                    let name = field.read(cx).value().trim().to_owned();
                    if name.is_empty() {
                        return false;
                    }
                    let input = FileUpdateInput {
                        id: id.clone(),
                        name: Some(name),
                        ..Default::default()
                    };
                    this.update(cx, |_, cx| {
                        cx.call_in::<FileUpdate>(window, input, |this, answer, window, cx| {
                            this.took(answer.map(|_| ()), "office.renamed", window, cx);
                        });
                    });
                    true
                },
                window,
                cx,
            );
    }
    /// Takes a file away at once, as the page does, and offers it back.
    fn remove(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        let id = file.id.clone();
        let input = FileTrashInput { id: id.clone() };
        cx.call_in::<FileTrash>(window, input, move |this, answer, window, cx| {
            if let Err(error) = answer {
                return toast_problem(&error, window, cx);
            }
            this.read(cx);
            let view = cx.entity();
            let (said, undo) = (cx.text("office.trashed"), cx.text("ui.undo"));
            let back = move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.restore(&id, window, cx));
            };
            toast_with(said, undo, back, window, cx);
        });
    }
    fn restore(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let path = format!("/workspace-api/files/{}", ows_ui::route::encode(id));
        cx.work_in(
            window,
            move |api| api.patch::<Value>(&path, &json!({ "trashedAt": null })),
            |this, answer, window, cx| {
                this.took(answer.map(|_| ()), "office.restored", window, cx);
            },
        );
    }
    fn took(
        &mut self,
        answer: Answer<()>,
        said: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(()) => toast(cx.text(said), window, cx),
            Err(error) => toast_problem(&error, window, cx),
        }
        self.read(cx);
    }

    /// Opens a file of this kind out of the whole Drive.
    pub fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (title, kinds) = (cx.text("office.openFile"), self.office.routes);
        let open = |_: &mut Self,
                    files: Vec<ows_api::drive::file_search::File>,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            if let Some(file) = files.first() {
                Workspace::expect_file(&file.id, &file.name, &file.kind, cx);
                ows_ui::open(Route::of(["file", &file.id]), window, cx);
            }
        };
        ask_files(title, false, kinds, vec![], window, cx, open);
    }

    /// The way to begin with a file of another program, from this computer or from Drive.
    pub fn draw_import(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let brings = self.office.brings?;
        let words = match self.bringing {
            true => "office.importing",
            false => "office.import",
        };
        let refusal = self.start.refusal();
        let button = button("import")
            .icon(glyph("upload_file"))
            .label(cx.text(words))
            .disabled(self.bringing || refusal.is_some());
        let this = cx.entity();
        let button = match refusal {
            Some(reason) => button.tip(reason).into_any_element(),
            None => button
                .dropdown_menu(move |menu, _, cx| {
                    let (computer, drive) = (this.clone(), this.clone());
                    let from = cx.text("office.importFrom.computer");
                    let computer = menu_item("import-computer", "upload_file", from).on_click(
                        move |_, window, cx| {
                            computer.update(cx, |this, cx| this.bring_a_file(brings, window, cx));
                        },
                    );
                    let from = cx.text("office.importFrom.files");
                    let drive =
                        menu_item("import-drive", "folder", from).on_click(move |_, window, cx| {
                            drive.update(cx, |this, cx| this.bring_of_drive(brings, window, cx));
                        });
                    menu.item(computer).item(drive)
                })
                .into_any_element(),
        };
        let button = div().relative().flex_none().me(px(20.)).child(button);
        Some(button.named("import").into_any_element())
    }
    fn bring_a_file(&mut self, brings: Brings, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(false, window, cx, move |this, paths, window, cx| {
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !(brings.has)(&name) {
                // The dialog of the system offers every file.
                let ends = format!(".{}", brings.ends.join(", ."));
                let said = cx.text_with("office.formats", &[("formats", ends.as_str().into())]);
                return toast_note(said, window, cx);
            }
            this.bring(Source::Computer(path), window, cx);
        });
    }
    fn bring_of_drive(&mut self, brings: Brings, window: &mut Window, cx: &mut Context<Self>) {
        let shelf = cx.new(|cx| {
            let shelf = Shelf::new(false, &["upload"], vec![], window, cx);
            shelf.named_as("upload", brings.has)
        });
        let app = cx.text(self.office.name);
        let title = cx.text_with("office.importInto", &[("app", app.as_ref().into())]);
        let act = cx.text(&format!("{}.importNew", self.office.about.texts));
        let (shown, this) = (shelf.clone(), cx.entity());
        Ask::new(title, act).width(560.).open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                let Some(file) = shelf.read(cx).chosen().first().cloned() else {
                    return false;
                };
                let source = Source::Drive(file.id, file.name);
                this.update(cx, |this, cx| this.bring(source, window, cx));
                true
            },
            window,
            cx,
        );
    }
    /// Makes a file of this kind out of one of another program, which stays as it is. What is in it is converted when
    /// the new one is opened for the first time.
    fn bring(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.office.kind();
        self.bringing = true;
        cx.notify();
        cx.work_in(
            window,
            move |api| source.make(&api, kind),
            |this, answer: Answer<(String, String)>, window, cx| {
                this.bringing = false;
                this.read(cx);
                let (id, name) = match answer {
                    Ok(made) => made,
                    Err(error) => return toast_problem(&error, window, cx),
                };
                let said = cx.text_with("office.imported", &[("name", name.as_str().into())]);
                let open = move |window: &mut Window, cx: &mut App| {
                    ows_ui::open(Route::of(["file", &id]), window, cx);
                };
                toast_with(said, cx.text("office.open"), open, window, cx);
            },
        );
    }
}

impl Source {
    /// Answers the id of what was made, and what the file is called it was made of.
    fn make(self, api: &ows_client::Api, kind: &str) -> Answer<(String, String)> {
        match self {
            Self::Computer(path) => {
                let text = |part: Option<&std::ffi::OsStr>| {
                    part.unwrap_or_default().to_string_lossy().into_owned()
                };
                let name = text(path.file_name());
                let to = Destination {
                    name: Some(text(path.file_stem())),
                    kind: Some(kind.to_owned()),
                    import_name: Some(name.clone()),
                    ..Default::default()
                };
                let id = transfer::upload(api, &path, &to, |_, _| true)?;
                Ok((id.unwrap_or_default(), name))
            }
            Self::Drive(id, name) => {
                let id = ows_ui::route::encode(&id);
                let path = format!("/workspace-api/files/{id}/conversion");
                let made: Value = api.post(&path, &json!({ "kind": kind }))?;
                let id = made["id"].as_str().unwrap_or_default();
                Ok((id.to_owned(), name))
            }
        }
    }
}
