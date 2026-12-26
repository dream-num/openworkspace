//! The bar over a file, which is the one of its window where it has one of its own: its mark and its name, which is written there, the menus of its editor, who is there,
//! what is done with the file, and what a browser would have around the page.

use crate::{
    File,
    editor::{Bar, Shape, bare, between, has_menus, tile},
    outline::{breathing, pill},
    projects::Linked,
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
    MEDIUM, Named, Paints, Words, Workspace, apart, kind,
    parts::{bar_button, column, icon_button, main_head, menu_item, row},
    pieces::mark,
    workspace::open_in_browser,
};
use ows_web::{WebPage, Zoom, frame::Command};

/// The room at the left that is not the page's: the system's buttons on a Mac.
const SYSTEM: f32 = 80.;

/// How the name is written: over an editor as the page writes it there, and elsewhere as in the client's other heads.
struct Writes {
    size: f32,
    line: f32,
    weight: FontWeight,
    /// How high it is, how wide at least where there is room, and at most.
    high: f32,
    least: f32,
    most: f32,
}
impl Writes {
    fn of(shape: Option<Shape>, head: f32) -> Self {
        let weight = FontWeight::BOLD;
        match shape {
            Some(Shape::Lines | Shape::Row) => Self {
                size: 16.,
                line: 20.,
                weight,
                high: 24.,
                least: if head > 900. { 206. } else { 0. },
                most: (head * 0.44).min(560.),
            },
            Some(Shape::Board) => Self {
                size: 14.,
                line: 20.,
                weight,
                high: 26.,
                least: if head > 900. { 183. } else { 0. },
                most: (head * 0.24).clamp(160., 240.),
            },
            None => Self {
                size: 14.,
                line: 20.,
                weight: MEDIUM,
                high: 28.,
                least: 0.,
                most: 260.,
            },
        }
    }
}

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
            // The field is as wide as what stands in it.
            InputEvent::Change => cx.notify(),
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
        let apart = apart::is_apart(window, cx);
        let marks = apart::marks(false, window, cx);
        // An editor's own menus have everything else.
        let (browser, more) = (self.browser(false, cx), self.more(false, cx));
        let whole = f32::from(ows_ui::frame::inner(window).size.width);
        let whole = match f32::from(self.wide) {
            _ if apart => whole,
            // It was not drawn yet.
            0. => f32::from(Workspace::now(cx).read(cx).wide),
            wide => wide,
        };
        // What of the bar is left for the menus and what stands beside them.
        let left = if apart { SYSTEM } else { 8. };
        let buttons = marks.len() + 1 + usize::from(more.is_some()) + usize::from(!apart);
        let editor = self.editor.clone();
        let shape = editor.as_ref().and_then(|it| it.read(cx).shape(cx));
        let is_board = shape == Some(Shape::Board);
        let linked = self.projects.clone().filter(|_| shape.is_some());
        let taken = linked
            .as_ref()
            .map(|it| it.read(cx).width(whole, is_board, cx));
        let taken = taken
            .filter(|&taken| taken > 0.)
            .map_or(0., |taken| taken + 6.);
        let linked = linked.and_then(|it| Linked::draw(&it, whole, is_board, cx));
        let wide = whole - left - 42. - buttons as f32 * 32. - 24. - taken;
        let has = editor.map(|editor| editor.update(cx, |editor, cx| editor.bar(wide, cx)));
        let Bar {
            lead,
            beside,
            menus,
            acts,
        } = has.unwrap_or_default();
        // The page says the name itself: it stands there once.
        if self.heads_itself(cx) {
            let surface = cx.paint().surface;
            let end = row().occlude().pr(px(8.)).gap(px(4.)).children(marks);
            let bar = apart::bar(cx).border_color(surface).child(div().flex_1());
            let end = end.child(browser).children(more);
            return bar.child(end).into_any_element();
        }
        let writes = Writes::of(shape, whole);
        let name = self.name(&writes, window, cx);
        let front = row().flex_1().min_w_0().h_full();
        let front = match shape {
            Some(Shape::Lines) => front.child(tile(icon, color, 36., cx).mr(px(6.))).child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(row().h(px(24.)).gap(px(8.)).child(name).children(beside))
                    .children(menus),
            ),
            Some(Shape::Row) => front
                .child(tile(icon, color, 28., cx).ml(px(2.)).mr(px(8.)))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .gap(px(8.))
                        .child(name)
                        .children(beside),
                ),
            Some(Shape::Board) => {
                let mark = || tile(icon, color, 24., cx).mx(px(6.)).into_any_element();
                let lead = lead.unwrap_or_else(mark);
                front
                    .gap(px(4.))
                    .child(lead)
                    .child(between(cx))
                    .child(name)
                    .children(beside)
            }
            None => front
                .gap(px(8.))
                .child(mark(icon, color, 20., cx))
                .child(name),
        };
        let end = row()
            .flex_none()
            .occlude()
            .pr(px(8.))
            .gap(px(4.))
            .children(linked)
            .children(acts)
            .children(marks)
            .child(browser)
            .children(more)
            .children(apart::leave(false, window, cx));
        if apart {
            return apart::bar(cx).child(front).child(end).into_any_element();
        }
        main_head(cx)
            .pr_0()
            .gap(px(12.))
            .when(shape.is_some(), |bar| bar.pl(px(8.)))
            .child(front)
            .child(end)
            .into_any_element()
    }

    /// How wide the name is drawn: as wide as its letters, up to where it is cut.
    fn name_width(&self, writes: &Writes, window: &Window, cx: &App) -> f32 {
        let name = match &self.renames {
            Some(Renames { field, .. }) => field.read(cx).value(),
            None => self.called(cx),
        };
        let mut font = window.text_style().font();
        font.weight = writes.weight;
        let run = gpui::TextRun {
            len: name.len(),
            font,
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = window.text_system();
        let name = name.replace('\n', " ").into();
        let line = text.shape_line(name, px(writes.size), &[run], None);
        // The room and the line around it, and the place of the caret.
        let wide = f32::from(line.width).ceil() + 16.;
        wide.max(writes.least).min(writes.most)
    }

    fn name(&self, writes: &Writes, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        if self.name.is_empty() && self.page.is_none() {
            return breathing("name-comes", row().px(px(6.)).child(pill(140., 12., cx)));
        }
        let place = row()
            .relative()
            .flex_shrink_1()
            .min_w_0()
            .w(px(self.name_width(writes, window, cx)))
            .h(px(writes.high))
            .px(px(6.))
            .rounded(px(4.))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(px(writes.size))
            .line_height(px(writes.line))
            .font_weight(writes.weight);
        if let Some(Renames { field, .. }) = &self.renames {
            let field = bare(field, writes.size, writes.line).font_weight(writes.weight);
            return place
                .occlude()
                .border_color(paint.focus_ring)
                .bg(paint.surface)
                .child(field.aria_label(cx.text("files.rename")))
                .on_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.renamed(false, window, cx);
                }))
                .named("rename-field")
                .into_any_element();
        }
        let (name, can) = (self.called(cx), self.can_rename(cx));
        let whole = name.clone();
        place
            .id("name")
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(name.clone())),
            )
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .when(can, |name| {
                name.occlude()
                    .cursor_text()
                    .hover(|name| name.border_color(paint.outline_variant))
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
            .child(self.browser(true, cx))
            .children(self.more(true, cx))
            .children(apart::leave(true, window, cx))
            .into_any_element()
    }

    fn browser(&self, chrome: bool, cx: &mut Context<Self>) -> AnyElement {
        let label = cx.text("files.browser");
        let browser = if chrome {
            bar_button("browser", "open_in_new", label, cx)
        } else {
            icon_button("browser", "open_in_new", label)
        };
        browser
            .on_click(cx.listener(|this, _, _, cx| open_in_browser(&this.route, cx)))
            .named("browser")
            .into_any_element()
    }

    /// What can be done with a file whose page has no menus of its own.
    fn more(&self, chrome: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if has_menus(&self.kind) {
            return None;
        }
        let file = cx.entity();
        let label = cx.text("files.more");
        let more = if chrome {
            bar_button("more", "more_vert", label, cx)
        } else {
            icon_button("more", "more_vert", label)
        };
        let more = more.named("more").dropdown_menu(move |menu, _, cx| {
            let page = file.read(cx).page.clone();
            let menu = match &page {
                Some(page) => of_page(menu, page, cx).separator(),
                None => menu,
            };
            of_file(menu, &file, cx)
        });
        Some(more.into_any_element())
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
    let can_rename = file.read(cx).can_rename(cx);
    menu.when(can_rename, |menu| {
        menu.item(item("rename", "edit", "files.rename", File::rename))
    })
    .item(item(
        "copy-link",
        "link",
        "files.copyLink",
        |file, window, cx| file.copy_link(window, cx),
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
            "fit_screen",
            "files.zoomNormal",
            |page, _, cx| page.zoom(Zoom::Normal, cx),
        ))
}
