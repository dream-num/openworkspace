//! An uploaded file as it is, to look at: pictures, text, code, Markdown, PDF and what is in an archive are drawn here.
//! Sound and video play in place. An Office file is shown by the editors, where Drive opens it. The page's `Preview.tsx`.

mod play;
mod zoom;

use crate::{
    Drive,
    acts::open_in_the_browser,
    content::{Archive, Content, Packed, SELECTABLE, Way, fenced, fetch, path_of, read, way_of},
    convert::{ask_for_copy, edit_in},
    disk::name_on_disk,
    file::{File, documents, editors},
    menus,
    pages::Pages,
    place::{Cited, Place, Seen},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Image, IntoElement, ObjectFit,
    Pixels, Render, Role, SharedString, UniformListScrollHandle, Window, div, img, prelude::*, px,
    uniform_list,
};
use gpui_component::{
    ActiveTheme, Disableable, button::ButtonVariants, menu::DropdownMenu, scroll::ScrollableElement,
};
use ows_api::{Capability, drive::ArchiveRead, knowledge::PassageGet};
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Sides, Words, Workspace, apart,
    beside::Leaves,
    capture::capture,
    fields::{hint, problem},
    markdown::markdown,
    parts::{
        Waits, Worded, banner, button, chip, column, failed, glyph, heading, icon_button, large,
        main_head, quiet, row, signed, small_button, symbol, waiting,
    },
    passage::Passage,
    when,
};
use serde_json::json;
use std::{collections::HashMap, rc::Rc, sync::Arc};

enum Shown {
    Picture(Arc<Image>),
    Markdown(SharedString),
    /// Text that can be selected, as Markdown draws code.
    Code(SharedString),
    Lines(Rc<Vec<SharedString>>),
    Pages(Entity<Pages>),
    Archive(Archive),
    Played(play::Played),
    Nothing,
}

pub struct Preview {
    pub file: File,
    pub seen: Seen,
    /// The page of a PDF a citation points to.
    page: Option<usize>,
    /// The cited passage is no longer what the file says.
    outdated: bool,
    drive: Entity<Drive>,
    shown: Loaded<Shown>,
    more: bool,
    /// A picture is drawn at its own size, and not as large as there is room.
    whole: bool,
    /// Set where it stands in a review, which has the name and the version over it: how large a picture is, in percent
    /// of the size it fits in.
    zoom: Option<u32>,
    /// How large the picture is, where it says so, and the room for it.
    natural: Option<(f32, f32)>,
    room: gpui::Size<Pixels>,
    /// The files of an archive whose text is shown, or nothing for one that has none.
    unfolded: HashMap<String, Loaded<Option<SharedString>>>,
    lines: UniformListScrollHandle,
    /// The file is on its way to the system's player.
    fetching: bool,
    problem: Option<SharedString>,
    focus: FocusHandle,
}

impl Preview {
    pub fn new(
        file: File,
        seen: Seen,
        drive: Entity<Drive>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            file,
            seen,
            page: None,
            outdated: false,
            drive,
            shown: Loaded::Waiting,
            more: false,
            whole: false,
            zoom: None,
            natural: None,
            room: gpui::Size::default(),
            unfolded: HashMap::new(),
            lines: UniformListScrollHandle::new(),
            fetching: false,
            problem: None,
            focus: cx.focus_handle(),
        };
        this.focus.focus(window, cx);
        match this.seen.cited.clone() {
            Some(cited) => this.look_up(cited, cx),
            None => this.read(cx),
        }
        this
    }

    /// Takes what the list says of the file now, and reads it again where its content changed.
    pub fn tell(&mut self, file: File, cx: &mut Context<Self>) {
        let changed = self.file.saved_at != file.saved_at;
        if self.file != file {
            self.file = file;
            cx.notify();
        }
        if changed && self.seen.version.is_none() {
            self.read(cx);
        }
    }

    /// Finds the page a citation points to, and whether the file still says what was cited.
    fn look_up(&mut self, cited: Cited, cx: &mut Context<Self>) {
        cx.work(
            move |api| {
                let input = json!({ "id": cited.passage });
                let passage = api.call_value(PassageGet::ID, &input)?;
                let passage: Passage = serde_json::from_value(passage)
                    .map_err(|error| CallError::Unreadable(error.to_string()))?;
                Ok((passage.revision == cited.revision).then_some(passage))
            },
            |this, answer: Answer<Option<Passage>>, cx| {
                match answer {
                    Ok(Some(passage)) if passage.resource.id == this.file.id => {
                        this.page = passage.page();
                    }
                    _ => this.outdated = true,
                }
                this.read(cx);
            },
        );
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        if !self.file.capabilities.can_download && self.file.source.is_none() {
            return;
        }
        if way_of(&self.file) == Way::Play {
            return self.open_to_play(cx);
        }
        let (file, version) = (self.file.clone(), self.seen.version.clone());
        let system = capture(cx);
        cx.work(
            move |api| read(&api, &file, version.as_deref(), system.as_deref()),
            |this, content, cx| {
                let shown = content.map(|content| this.show(content, cx));
                this.shown.take(shown);
                cx.notify();
            },
        );
    }
    fn show(&mut self, content: Content, cx: &mut Context<Self>) -> Shown {
        match content {
            Content::Picture(picture) => {
                self.natural = zoom::natural(picture.bytes());
                Shown::Picture(Arc::new(picture))
            }
            Content::Text(text, more) => {
                self.more = more;
                if text.len() > SELECTABLE {
                    let lines = text.lines().map(|line| line.to_owned().into());
                    Shown::Lines(Rc::new(lines.collect()))
                } else if way_of(&self.file) == Way::Markdown {
                    Shown::Markdown(text.into())
                } else {
                    Shown::Code(fenced(&text, &self.file.extension()).into())
                }
            }
            Content::Pages(pdf) => {
                let first = self.page.map(|page| page.saturating_sub(1));
                let focus = self.focus.clone();
                Shown::Pages(cx.new(|_| Pages::new(pdf, first, focus)))
            }
            Content::Archive(archive) => Shown::Archive(archive),
            Content::Nothing => Shown::Nothing,
        }
    }

    /// Its head, which is the bar of its window where it has one of its own.
    pub fn draw_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let file = &self.file;
        let format = file.extension().to_uppercase();
        let made: Vec<&'static str> = match self.seen.version {
            None => editors(file, cx).to_vec(),
            Some(_) => vec![],
        };
        let can_copy = file.capabilities.can_duplicate && file.capabilities.can_download;
        let version = self.seen.version.as_ref().map(|version| {
            chip(
                cx.text_with(
                    "drive.preview.version",
                    &[("number", version.as_str().into())],
                ),
                paint.surface_container_high,
                paint.on_surface,
            )
        });
        let edit = made.first().copied().map(|first| {
            let several = made.len() > 1;
            row()
                .gap(px(2.))
                .child(
                    small_button("edit-copy")
                        .primary()
                        .icon(glyph("edit"))
                        .worded(cx.text("drive.preview.edit"))
                        .waits(!can_copy, cx)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            ask_for_copy(&this.file, first, window, cx);
                        }))
                        .named("edit-copy"),
                )
                .when(several, |edit| {
                    let file = file.clone();
                    edit.child(
                        div()
                            .relative()
                            .child(
                                icon_button(
                                    "edit-with",
                                    "keyboard_arrow_down",
                                    cx.text("drive.preview.editOptions"),
                                )
                                .disabled(!can_copy)
                                .dropdown_menu(
                                    move |menu, _, cx| {
                                        made.iter().fold(menu, |menu, kind| {
                                            let (file, kind) = (file.clone(), *kind);
                                            menu.item(
                                                ows_ui::parts::menu_item(
                                                    format!("edit-in {kind}"),
                                                    ows_ui::kind::look(kind, cx).0,
                                                    edit_in(kind, cx),
                                                )
                                                .on_click(move |_, window, cx| {
                                                    ask_for_copy(&file, kind, window, cx);
                                                }),
                                            )
                                        })
                                    },
                                ),
                            )
                            .named("edit-with"),
                    )
                })
        });
        let (drive, chosen) = (self.drive.clone(), file.clone());
        let front = row()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(file.mark(20., cx))
            .child(div().min_w_0().truncate().child(heading(file.name.clone())))
            .children(version)
            .when(!documents(file).is_empty(), |bar| {
                let text =
                    cx.text_with("drive.preview.originalBadge", &[("format", format.into())]);
                bar.child(signed(
                    chip(text, paint.surface_container_high, paint.on_surface),
                    "lock",
                ))
            });
        let end = row()
            .flex_none()
            .occlude()
            .gap(px(4.))
            .children(edit)
            .child(
                icon_button("fetch", "download", cx.text("drive.download"))
                    .disabled(!file.capabilities.can_download)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let file = this.file.clone();
                        this.drive
                            .update(cx, |drive, cx| drive.download(vec![file], window, cx));
                    }))
                    .named("fetch"),
            )
            .children(
                matches!(&self.shown, Loaded::Ready(Shown::Pages(_))).then(|| {
                    icon_button("print", "print", cx.text("drive.preview.print"))
                        .disabled(self.fetching)
                        .on_click(cx.listener(|this, _, window, cx| this.print(window, cx)))
                        .named("print")
                }),
            )
            .child(
                icon_button("browser", "open_in_new", cx.text("drive.openInBrowser"))
                    .on_click(cx.listener(|this, _, _, cx| open_in_the_browser(&this.file, cx)))
                    .named("browser"),
            )
            .child(
                div()
                    .relative()
                    .child(
                        icon_button("preview-more", "more_vert", cx.text("drive.moreActions"))
                            .dropdown_menu(move |menu, window, cx| {
                                let chosen = std::slice::from_ref(&chosen);
                                menus::on_files(menu, &drive, chosen, window, cx)
                            }),
                    )
                    .named("preview-more"),
            )
            .children(apart::marks(false, window, cx))
            .children(apart::leave(false, window, cx));
        if apart::is_apart(window, cx) {
            let bar = apart::bar(cx).child(front).child(end.pe(px(8.)));
            return bar.into_any_element();
        }
        let head = main_head(cx).pe(px(8.)).child(front).child(end);
        head.into_any_element()
    }

    fn is_forbidden(&self) -> bool {
        !self.file.capabilities.can_download && self.file.source.is_none()
    }

    /// In place of what cannot be shown: what it is, and what else can be done with it.
    fn draw_card(&self, title: &str, action: Option<AnyElement>, cx: &App) -> AnyElement {
        column()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(if self.is_forbidden() {
                large("lock").size(px(48.)).into_any_element()
            } else {
                self.file.mark(56., cx).into_any_element()
            })
            .child(heading(cx.text(title)))
            .child(quiet(when::size(self.file.bytes()), cx))
            .children(action)
            .children(self.problem.clone().map(|text| problem(text, cx)))
            .named("preview-card")
            .into_any_element()
    }

    /// Shows the text of a file of the archive, or hides it again.
    fn unfold(&mut self, entry: &Packed, cx: &mut Context<Self>) {
        let path = entry.path.clone();
        if self.unfolded.remove(&path).is_none() {
            let text = entry.text.clone().map(|text| written(&path, &text));
            let has_text = text.is_some();
            let shown = if has_text {
                Loaded::Ready(text)
            } else {
                Loaded::Waiting
            };
            self.unfolded.insert(path.clone(), shown);
            // The list of a large archive comes without the text of every file in it.
            if !has_text {
                let (id, asked) = (self.file.id.clone(), path.clone());
                cx.work(
                    move |api| {
                        let input = json!({ "id": id, "path": asked });
                        let answer = api.call_value(ArchiveRead::ID, &input)?;
                        let archive: Archive = serde_json::from_value(answer).unwrap_or_default();
                        let entry = archive.entries.into_iter().find(|it| it.path == asked);
                        Ok(entry.and_then(|entry| entry.text))
                    },
                    move |this, answer: Answer<Option<String>>, cx| {
                        if let Some(shown) = this.unfolded.get_mut(&path) {
                            shown.take(answer.map(|text| text.map(|text| written(&path, &text))));
                            cx.notify();
                        }
                    },
                );
            }
        }
        cx.notify();
    }

    fn draw_entry(&self, at: usize, entry: &Packed, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let (is_folder, pressed) = (entry.path.ends_with('/'), entry.clone());
        let icon = if is_folder { "folder" } else { "draft" };
        let line = row()
            .id(("entry", at))
            .role(Role::ListItem)
            .aria_label(entry.path.clone())
            .relative()
            .gap(px(10.))
            .h(px(34.))
            .px(px(8.))
            .rounded(px(6.))
            .when(!is_folder, |line| {
                line.cursor_pointer()
                    .hover(|line| line.bg(paint.surface_container))
                    .on_click(cx.listener(move |this, _, _, cx| this.unfold(&pressed, cx)))
            })
            .child(symbol(icon).size(px(18.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(entry.path.clone())),
            )
            .child(quiet(when::size(entry.size), cx))
            .named(format!("entry {}", entry.path));
        let text = self.unfolded.get(&entry.path).map(|shown| {
            let content = match shown {
                Loaded::Waiting => waiting(cx).into_any_element(),
                Loaded::Failed(error) => quiet(cx.problem(error), cx).into_any_element(),
                Loaded::Ready(None) => {
                    quiet(cx.text("drive.noPreviewAvailable"), cx).into_any_element()
                }
                Loaded::Ready(Some(text)) => {
                    let id = SharedString::from(format!("text {}", entry.path));
                    markdown(id, text.clone(), cx).into_any_element()
                }
            };
            div()
                .relative()
                .ms(px(36.))
                .my(px(4.))
                .text_size(px(12.))
                .child(content)
                .named(format!("inside {}", entry.path))
        });
        column().child(line).children(text).into_any_element()
    }

    fn draw_archive(&self, archive: &Archive, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<_> = archive
            .entries
            .iter()
            .enumerate()
            .map(|(at, entry)| self.draw_entry(at, entry, cx))
            .collect();
        let count = cx.text_with("drive.preview.entries", &[("count", archive.total.into())]);
        div()
            .id("archive")
            .size_full()
            .overflow_y_scroll()
            .p(px(20.))
            .child(
                column()
                    .child(quiet(count, cx).pb(px(8.)))
                    .children(rows)
                    .when(archive.truncated, |list| {
                        list.child(hint(cx.text("drive.preview.moreEntries"), cx))
                    }),
            )
            .named("archive")
            .into_any_element()
    }

    fn draw_lines(&self, lines: Rc<Vec<SharedString>>, cx: &App) -> AnyElement {
        let faint = cx.paint().on_surface_variant;
        let font = cx.theme().mono_font_family.clone();
        div()
            .size_full()
            .relative()
            .child(
                uniform_list("lines", lines.len(), move |range, _, _| {
                    range
                        .map(|at| {
                            // The text of a program, with its numbers before it, in every language.
                            let _fixed = ows_ui::sides::fixed();
                            row()
                                .items_start()
                                .gap(px(16.))
                                .px(px(16.))
                                .font_family(font.clone())
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .child(
                                    div()
                                        .w(px(48.))
                                        .flex_none()
                                        .text_end()
                                        .text_color(faint)
                                        .child((at + 1).to_string()),
                                )
                                .child(div().whitespace_nowrap().child(lines[at].clone()))
                        })
                        .collect()
                })
                .track_scroll(&self.lines)
                .size_full(),
            )
            .vertical_scrollbar(&self.lines)
            .named("text")
            .into_any_element()
    }

    fn draw_content(&self, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        match shown {
            Shown::Picture(picture) if self.zoom.is_some() => self.draw_zoomed(picture, cx),
            Shown::Picture(picture) => {
                let whole = self.whole;
                div()
                    .id("picture")
                    .size_full()
                    .bg(paint.surface_container)
                    .p(px(16.))
                    .cursor_pointer()
                    .when(whole, |area| area.overflow_scroll())
                    .child(if whole {
                        img(picture.clone()).flex_none().into_any_element()
                    } else {
                        img(picture.clone())
                            .size_full()
                            .object_fit(ObjectFit::ScaleDown)
                            .into_any_element()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.whole = !this.whole;
                        cx.notify();
                    }))
                    .named("picture")
                    .into_any_element()
            }
            Shown::Markdown(text) | Shown::Code(text) => div()
                .id("text")
                .size_full()
                .overflow_y_scroll()
                .child(div().max_w(px(860.)).mx_auto().p(px(24.)).child(markdown(
                    "text-view",
                    text.clone(),
                    cx,
                )))
                .named("text")
                .into_any_element(),
            Shown::Lines(lines) => self.draw_lines(lines.clone(), cx),
            Shown::Pages(pages) => pages.clone().into_any_element(),
            Shown::Archive(archive) => self.draw_archive(archive, cx),
            Shown::Played(played) => self.draw_played(played, cx),
            Shown::Nothing if way_of(&self.file) == Way::Play => self.draw_outside(cx),
            Shown::Nothing => self.draw_card("drive.noPreviewAvailable", None, cx),
        }
    }
}

/// The text of a file in an archive, as it is drawn.
fn written(path: &str, text: &str) -> SharedString {
    fenced(text, &crate::file::extension(path)).into()
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let apart = apart::is_apart(window, cx);
        let body = if self.is_forbidden() {
            self.draw_card("drive.preview.restricted", None, cx)
        } else {
            match &self.shown {
                Loaded::Waiting => waiting(cx).into_any_element(),
                Loaded::Failed(_) if self.zoom.is_some() => self.draw_unread(cx),
                Loaded::Failed(error) => {
                    failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx)
                        .into_any_element()
                }
                Loaded::Ready(shown) => self.draw_content(shown, cx),
            }
        };
        let has_bar = !apart && self.zoom.is_none();
        column()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if let Loaded::Ready(Shown::Pages(pages)) = &this.shown
                        && pages
                            .clone()
                            .update(cx, |pages, cx| pages.key(event, window, cx))
                    {
                        return cx.stop_propagation();
                    }
                    if event.keystroke.key == "escape" && !apart {
                        Workspace::now(cx).update(cx, |_, cx| cx.emit(Leaves));
                    }
                }),
            )
            .children(has_bar.then(|| self.draw_bar(window, cx)))
            .when(self.outdated, |view| {
                view.child(banner("info", cx.text("drive.citationChanged"), cx).named("outdated"))
            })
            .when(self.more, |view| {
                view.child(
                    hint(cx.text("drive.thePreviewShowsTheBeginningOf"), cx)
                        .px(px(16.))
                        .py(px(6.)),
                )
            })
            .child(div().flex_1().min_h_0().child(body))
            .named("preview")
    }
}

impl Drive {
    /// Opens a file as it is.
    pub fn preview(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_opened(file, cx);
        crate::go(&Place::Preview(Seen::now(file)), window, cx);
    }

    /// The page of one file that is shown here: what is in it, with its details beside it.
    pub(crate) fn draw_alone(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let preview = self.preview.clone().filter(|_| self.asking.is_none());
        let has_head = preview.is_some() || apart::is_apart(window, cx);
        let body = match (&self.asking, preview, &self.catalog) {
            (Some(asking), ..) => asking.clone().into_any_element(),
            (None, Some(preview), _) => preview.into_any_element(),
            (None, None, Loaded::Failed(error)) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            _ => waiting(cx).into_any_element(),
        };
        let file = column()
            .relative()
            .size_full()
            .children((!has_head).then(|| {
                let head = main_head(cx).pe(px(8.)).child(div().flex_1());
                head.children(apart::leave(false, window, cx))
            }))
            .child(div().flex_1().min_h_0().child(body))
            .child(self.transfers.clone());
        let details = self.details.clone().map(IntoElement::into_any_element);
        self.details_at
            .draw(|this: &mut Self| &mut this.details_at, file, details, cx)
            .bg(cx.paint().surface)
            .into_any_element()
    }
}
