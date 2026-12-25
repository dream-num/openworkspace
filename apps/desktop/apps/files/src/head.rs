//! The bar of a file's window: its mark and its name, which is written there, the menus of its editor, who is there,
//! what is done with the file, and what a browser would have around the page.

use crate::File;
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{
    input::{Escape, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use ows_ui::{
    Named, Paints, Words, apart, kind,
    parts::{icon_button, menu_item, row, small_input},
    pieces::mark,
    workspace::open_in_browser,
};
use ows_web::{WebPage, Zoom, frame::Command};

/// How wide the name may be, and the field it is written in.
const NAME: f32 = 260.;
/// The room at the left that is not the page's: the system's buttons on a Mac, and the file's mark.
const LEFT: f32 = 80. + 30.;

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
        let marks = apart::marks(false, window, cx);
        let name = f32::from(self.name_width(window, cx));
        let taken = LEFT + name + (marks.len() + 1) as f32 * 32. + 24.;
        let wide = f32::from(window.viewport_size().width) - taken;
        let editor = self.editor.clone();
        let (menus, acts) = editor
            .map(|editor| editor.update(cx, |editor, cx| editor.bar(wide, cx)))
            .unwrap_or_default();
        let tools = self.editor.as_ref();
        let tools = tools.is_some_and(|editor| editor.read(cx).has_tools(cx));
        apart::bar(cx)
            // The row of the tools ends the bar.
            .when(tools, |bar| bar.border_color(cx.paint().surface))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(8.))
                    .child(mark(icon, color, 20., cx))
                    .child(self.name(cx))
                    .children(menus),
            )
            .child(
                row()
                    .flex_none()
                    .pr(px(8.))
                    .gap(px(4.))
                    .children(acts)
                    .children(marks)
                    .child(self.more(cx)),
            )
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
                // What is pressed in the field is not the window's.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(small_input(field, cx).aria_label(label))
                .on_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.renamed(false, window, cx);
                }))
                .named("rename-field")
                .into_any_element();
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
                name.cursor_text()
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

    fn more(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let file = cx.entity();
        icon_button("more", "more_vert", cx.text("files.more"))
            .named("more")
            .dropdown_menu(move |menu, _, cx| {
                let page = file.read(cx).page.clone();
                let menu = match &page {
                    Some(page) => of_page(menu, page, cx).separator(),
                    None => menu,
                };
                of_file(menu, &file, cx)
            })
    }
}

/// What can be done with the file besides what its page offers.
fn of_file(menu: PopupMenu, file: &Entity<File>, cx: &App) -> PopupMenu {
    type Act = fn(&mut File, &mut Window, &mut Context<File>);
    let item = |name: &'static str, icon, text, act: Act| -> PopupMenuItem {
        let file = file.clone();
        menu_item(name, icon, cx.text(text)).on_click(move |_, window, cx| {
            file.update(cx, |file, cx| act(file, window, cx));
        })
    };
    let menu = if file.read(cx).can_rename(cx) {
        menu.item(item("rename", "edit", "files.rename", File::rename))
    } else {
        menu
    };
    menu.item(item(
        "copy-link",
        "content_copy",
        "files.copyLink",
        |file, window, cx| file.copy_link(window, cx),
    ))
    .item(item(
        "browser",
        "open_in_new",
        "files.browser",
        |file, _, cx| open_in_browser(&file.route, cx),
    ))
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
        .item(item("reload", "refresh", "files.reload", WebPage::reload))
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
