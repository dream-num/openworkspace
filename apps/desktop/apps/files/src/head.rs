//! The bar over a file, which is the one of its window where it has one of its own: its mark and its name, which is written there, the menus of its editor, who is there,
//! what is done with the file, and what a browser would have around the page.

use crate::{
    File,
    editor::{Bar, MENUS, has_menus},
    outline::{breathing, pill},
};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    input::{Escape, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use ows_ui::{
    Named, Paints, Words, Workspace, apart, kind,
    parts::{bar_button, column, icon_button, main_head, menu_item, row, small_input},
    pieces::mark,
    workspace::open_in_browser,
};
use ows_web::{WebPage, Zoom, frame::Command};

/// How wide the name may be, and the field it is written in.
const NAME: f32 = 260.;
/// The room at the left that is not the page's: the system's buttons on a Mac, and the file's mark.
const LEFT: f32 = 80. + 30.;
/// The same in the client's window: the mark alone.
const LEFT_INSIDE: f32 = 16. + 28.;
/// How high it is with the menus under the name.
const LINES: f32 = 28. + MENUS + 8.;

/// The name that is being written.
pub(crate) struct Renames {
    field: Entity<InputState>,
    _typing: Subscription,
}

impl File {
    pub(crate) fn called(&self, cx: &App) -> SharedString {
        if self.name.is_empty() {
            cx.text("files.untitled")
        } else {
            self.name.clone()
        }
    }

    /// Whether its name can be written here.
    fn can_rename(&self, cx: &App) -> bool {
        let page = self.page.as_ref().map(|page| page.read(cx));
        let head = page.and_then(|page| page.frame().head.as_ref());
        head.is_some_and(|head| head.off.rename.is_none())
    }

    /// Lets the person write the file's name in the bar.
    pub(crate) fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_rename(cx) || self.renames.is_some() {
            return;
        }
        let name = self.name.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let _typing = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } | InputEvent::Blur => this.renamed(true, window, cx),
            _ => {}
        });
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        self.renames = Some(Renames { field, _typing });
        cx.notify();
    }
    fn renamed(&mut self, takes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Renames { field, .. }) = self.renames.take() else {
            return;
        };
        let name = field.read(cx).value().trim().to_owned();
        if let Some(page) = &self.page {
            if takes && !name.is_empty() && *name != *self.name {
                page.read(cx).tell(&Command::Rename { name });
            }
            page.update(cx, |page, cx| page.take_keyboard(window, cx));
        }
        cx.notify();
    }

    pub(crate) fn head(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let icon = kind::of(&self.kind, &self.name);
        let (icon, color) = kind::look(icon, cx);
        // What of the bar is left for the menus and what stands beside them.
        let apart = apart::is_apart(window, cx);
        let mut marks = apart::marks(false, window, cx);
        marks.extend(apart::back(false, window, cx));
        // The menus stand under the name, or beside it where there is one button for all of them.
        let editor = self.editor.clone();
        let lines = editor.as_ref().is_some_and(|it| it.read(cx).has_line(cx));
        let name = match lines {
            true => 0.,
            false => f32::from(self.name_width(window, cx)),
        };
        let left = if apart { LEFT } else { LEFT_INSIDE };
        let buttons = marks.len() + if apart { 1 } else { 2 };
        let taken = left + name + buttons as f32 * 32. + 24.;
        let whole = f32::from(ows_ui::frame::inner(window).size.width);
        let wide = match f32::from(self.wide) {
            _ if apart => whole,
            // It was not drawn yet.
            0. => f32::from(Workspace::now(cx).read(cx).wide),
            wide => wide,
        };
        let wide = wide - taken;
        let has = editor.map(|editor| editor.update(cx, |editor, cx| editor.bar(wide, cx)));
        let Bar {
            beside,
            menus,
            acts,
        } = has.unwrap_or_default();
        let tools = self.editor.as_ref();
        let tools = tools.is_some_and(|editor| editor.read(cx).has_tools(cx));
        let surface = cx.paint().surface;
        // The page says the name itself: it stands there once.
        if self.heads_itself(cx) {
            let end = row().occlude().pr(px(8.)).gap(px(4.)).children(marks);
            let bar = apart::bar(cx).border_color(surface).child(div().flex_1());
            return bar
                .child(end.child(self.more(false, cx)))
                .into_any_element();
        }
        let front = row()
            .flex_1()
            .min_w_0()
            .h_full()
            .gap(px(8.))
            .child(mark(icon, color, if lines { 26. } else { 20. }, cx))
            .child(if lines {
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        row()
                            .h(px(28.))
                            .gap(px(4.))
                            .child(self.name(cx))
                            .children(beside),
                    )
                    // The words of the menus stand under those of the name.
                    .child(row().ml(px(-11.)).children(menus))
            } else {
                let name = row().flex_1().min_w_0().gap(px(6.)).child(self.name(cx));
                name.children(beside).children(menus)
            });
        let end = row()
            .flex_none()
            .occlude()
            .pr(px(8.))
            .gap(px(4.))
            .children(acts)
            .children(marks)
            .child(self.more(false, cx))
            .children(apart::leave(false, window, cx));
        // The row of the tools ends the bar.
        if apart {
            let bar = apart::bar(cx)
                .when(lines, |bar| bar.h(px(LINES)))
                .when(tools, |bar| bar.border_color(surface));
            return bar.child(front).child(end).into_any_element();
        }
        main_head(cx)
            .pr_0()
            .gap_0()
            .when(lines, |bar| bar.h(px(LINES)))
            .when(tools, |bar| bar.border_color(surface))
            .child(front)
            .child(end)
            .into_any_element()
    }

    /// How wide the name is drawn: as wide as its letters, up to where it is cut.
    fn name_width(&self, window: &Window, cx: &App) -> gpui::Pixels {
        if self.renames.is_some() {
            return px(NAME);
        }
        let name = self.called(cx);
        let mut font = window.text_style().font();
        font.weight = FontWeight::MEDIUM;
        let run = gpui::TextRun {
            len: name.len(),
            font,
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = window.text_system();
        let line = text.shape_line(name.replace('\n', " ").into(), px(14.), &[run], None);
        (line.width + px(14.)).min(px(NAME))
    }

    fn name(&self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        if let Some(Renames { field, .. }) = &self.renames {
            let label = cx.text("files.rename");
            return div()
                .relative()
                .flex_none()
                .w(px(NAME))
                .occlude()
                .child(small_input(field, cx).aria_label(label))
                .on_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.renamed(false, window, cx);
                }))
                .named("rename-field")
                .into_any_element();
        }
        if self.name.is_empty() && self.page.is_none() {
            return breathing("name-comes", row().px(px(6.)).child(pill(140., 12., cx)));
        }
        let (name, can) = (self.called(cx), self.can_rename(cx));
        let whole = name.clone();
        div()
            .id("name")
            .relative()
            .flex_none()
            .max_w(px(NAME))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(4.))
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .child(ows_ui::cut::cut(name.clone()))
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .when(can, |name| {
                name.occlude()
                    .cursor_text()
                    .hover(|name| name.bg(paint.state_hover))
                    .on_click(cx.listener(|this, click: &ClickEvent, window, cx| {
                        if click.standard_click() {
                            this.rename(window, cx);
                        }
                    }))
            })
            .named(format!("name {name}"))
            .into_any_element()
    }

    /// What it has in the client's bar where the page has a head of its own.
    pub(crate) fn buttons(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        row()
            .gap(px(4.))
            .child(self.more(true, cx))
            .children(apart::leave(true, window, cx))
            .into_any_element()
    }

    fn more(&self, chrome: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let file = cx.entity();
        let label = cx.text("files.more");
        let more = if chrome {
            bar_button("more", "more_vert", label, cx)
        } else {
            icon_button("more", "more_vert", label)
        };
        more.named("more").dropdown_menu(move |menu, _, cx| {
            let (page, edited) = {
                let file = file.read(cx);
                (file.page.clone(), has_menus(&file.kind))
            };
            // An editor's own menus have its name, its link, the search, printing and how large it is drawn.
            let menu = match &page {
                Some(page) if edited => menu.item(reload(page, cx)),
                Some(page) => of_page(menu, page, cx).separator(),
                None => menu,
            };
            of_file(menu, &file, edited, cx)
        })
    }
}

/// What can be done with the file besides what its page offers.
fn of_file(menu: PopupMenu, file: &Entity<File>, edited: bool, cx: &App) -> PopupMenu {
    type Act = fn(&mut File, &mut Window, &mut Context<File>);
    let item = |name: &'static str, icon, text, act: Act| -> PopupMenuItem {
        let file = file.clone();
        menu_item(name, icon, cx.text(text)).on_click(move |_, window, cx| {
            file.update(cx, |file, cx| act(file, window, cx));
        })
    };
    let can_rename = file.read(cx).can_rename(cx);
    menu.when(can_rename && !edited, |menu| {
        menu.item(item("rename", "edit", "files.rename", File::rename))
    })
    .when(!edited, |menu| {
        menu.item(item(
            "copy-link",
            "content_copy",
            "files.copyLink",
            |file, window, cx| file.copy_link(window, cx),
        ))
    })
    .item(item(
        "browser",
        "open_in_new",
        "files.browser",
        |file, _, cx| open_in_browser(&file.route, cx),
    ))
}

fn reload(page: &Entity<WebPage>, cx: &App) -> PopupMenuItem {
    let page = page.clone();
    menu_item("reload", "refresh", cx.text("files.reload")).on_click(move |_, window, cx| {
        page.update(cx, |page, cx| page.reload(window, cx));
    })
}

/// What a browser would have around the page.
fn of_page(menu: PopupMenu, page: &Entity<WebPage>, cx: &App) -> PopupMenu {
    type Act = fn(&mut WebPage, &mut Window, &mut Context<WebPage>);
    let item = |name: &'static str, icon, text, act: Act| -> PopupMenuItem {
        let page = page.clone();
        menu_item(name, icon, cx.text(text)).on_click(move |_, window, cx| {
            page.update(cx, |page, cx| act(page, window, cx));
        })
    };
    menu.item(item("find", "search", "files.find", WebPage::find))
        .item(item("print", "print", "files.print", |page, window, _| {
            page.print(window)
        }))
        .item(reload(page, cx))
        .separator()
        .item(item("zoom-in", "zoom_in", "files.zoomIn", |page, _, cx| {
            page.zoom(Zoom::In, cx)
        }))
        .item(item(
            "zoom-out",
            "zoom_out",
            "files.zoomOut",
            |page, _, cx| page.zoom(Zoom::Out, cx),
        ))
        .item(item(
            "zoom-normal",
            "zoom_out_map",
            "files.zoomNormal",
            |page, _, cx| page.zoom(Zoom::Normal, cx),
        ))
}
