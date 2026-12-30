//! What a home shows: its templates over the last files, or the files alone beside the one that is open.

use crate::{Home, IN_LINES, SORT, kinds, mini};
use gpui::{
    AnyElement, App, Context, Div, ObjectFit, Role, SharedString, Stateful, Window, div, img,
    prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, menu::ContextMenuExt};
use ows_ui::{
    Loaded, Named, Paints, Route, Words, Workspace,
    kind::mark,
    lists,
    marks::{app_symbol, app_tile},
    parts::{
        Waits, Worded, column, empty, failed, heading, icon_button, main_head, measured,
        small_button, waiting_rows,
    },
    picture::picture,
    pieces::finder,
    start::{
        Start, Starts, cover,
        recent::{
            File, Owner, Row, Says, Sort, draw_card, draw_layout, draw_line, draw_owner, draw_page,
            draw_sort, draw_title, rows, section_of, strip, tool, when,
        },
    },
    tip::Tip,
};

impl Home {
    /// A text of this kind of file.
    fn text(&self, of: &str, cx: &App) -> SharedString {
        cx.text(&format!("{}.{of}", self.office.about.texts))
    }

    pub fn draw_home(&self, cx: &mut Context<Self>) -> AnyElement {
        let local = matches!(self.office.kind(), "sheet" | "doc" | "slide")
            && cx.has_global::<ows_ui::files::LocalFiles>();
        let name = heading(cx.text(self.office.name));
        let search = div().relative().child(finder(&self.search, cx));
        // With the templates the blank file is away as well.
        let make = (self.start.is_away() && self.words(cx).is_empty()).then(|| self.draw_make(cx));
        let head = main_head(cx)
            .child(self.draw_menu(cx))
            .child(app_tile(self.office.kind(), 36., cx))
            .child(div().flex_1().min_w_0().child(name))
            .when(local, |head| {
                let button = small_button("open-local")
                    .ghost()
                    .worded(cx.text("office.local.open"))
                    .on_click(cx.listener(|_, _, window, cx| {
                        ows_ui::files::choose(true, window, cx, |_, paths, window, cx| {
                            for path in paths {
                                ows_ui::files::preview(path, window, cx);
                            }
                        })
                    }));
                head.child(button)
            })
            .child(search.named("search"))
            .children(make);
        // How many cards stand beside each other is a matter of the width there is.
        let measured = measured(
            |this: &mut Self, room, cx| {
                if (this.width - room.width).abs() > px(1.) {
                    this.width = room.width;
                    cx.notify();
                }
            },
            cx,
        );
        let width = kinds::width(self.width.into());
        let page = (width > 0.).then(|| self.draw_page(width, cx));
        let content = div().relative().flex_1().min_h_0();
        column()
            .size_full()
            .bg(cx.paint().content)
            .child(head)
            .child(content.child(measured).children(page))
            .id("office-local-drop")
            .when(local, |home| {
                home.drag_over::<gpui::ExternalPaths>(|area, _, _, cx| {
                    area.border_2().border_color(cx.paint().primary)
                })
                .on_drop(cx.listener(
                    |_, drop: &gpui::ExternalPaths, window, cx| {
                        cx.stop_propagation();
                        for path in drop.paths() {
                            ows_ui::files::preview(path.clone(), window, cx);
                        }
                    },
                ))
            })
            .into_any_element()
    }
    /// The way to a new file where no templates are: the page's round button at the foot.
    fn draw_make(&self, cx: &mut Context<Self>) -> Div {
        let refusal = self.start.refusal();
        let make = small_button("make")
            .primary()
            .worded(self.text("create", cx))
            .waits(refusal.is_some(), cx)
            .when_some(refusal, |make, reason| make.tip(reason))
            .on_click(cx.listener(|this, _, window, cx| Start::make_blank(this, window, cx)));
        div().relative().child(make).named("make")
    }

    fn draw_page(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let files = self.listed(cx);
        let (many, card) = self.office.frame.cards(width);
        let rows = rows(
            self.words(cx).is_empty() && !self.start.is_away(),
            files.len(),
            (!self.in_lines).then_some(many),
            // By their names they stand under no day.
            |at| (self.sort != Sort::Title).then(|| section_of(files[at].activity(self.sort), cx)),
        );
        let draw = move |this: &Self,
                         row: &Row,
                         at: usize,
                         window: &mut Window,
                         cx: &mut Context<Self>| match row {
            Row::Title => this.draw_title(width, cx).into_any_element(),
            Row::Cards(_) => this.draw_card(&files[at], card, window, cx),
            Row::Line(_) => this.draw_line(&files[at], width, cx),
            _ => div()
                .size_full()
                .children(this.draw_state(&files, cx))
                .into_any_element(),
        };
        let measures = (width, card.1, strip(self.tiles(width)));
        draw_page(self, rows, measures, &self.scroll, draw, cx)
    }

    /// The line over the files: the way to begin with one from elsewhere, whose they are, how they stand and in which
    /// order, and the way to one that is not among them.
    fn draw_title(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let title = match self.words(cx).is_empty() {
            true => self.text("recent", cx),
            false => cx.text("ui.start.searchResults"),
        };
        let owner = draw_owner(self.owner, |this: &mut Self, owner| this.owner = owner, cx);
        let layout = |this: &mut Self, in_lines, cx: &App| {
            this.in_lines = in_lines;
            Workspace::of(cx).store.choose(IN_LINES, &in_lines);
        };
        let sort = |this: &mut Self, sort: Sort, cx: &App| {
            this.sort = sort;
            sort.keep(SORT, cx);
        };
        let pick = tool("picker", "folder", cx.text("office.picker"))
            .on_click(cx.listener(|this, _, window, cx| this.pick(window, cx)));
        let pick = div().relative().child(pick).named("picker");
        let mut tools = vec![
            draw_layout(self.in_lines, layout, cx).into_any_element(),
            draw_sort(self.sort, sort, cx).into_any_element(),
            pick.into_any_element(),
        ];
        // Without the templates there is no line of theirs for it.
        if self.start.is_away() {
            tools.push(Start::draw_menu(self, cx).into_any_element());
        }
        let by = self.in_lines.then(|| self.sort.text(cx));
        let import = self.draw_import(cx);
        draw_title(title, import, owner, by, tools, (width, self.edge()), cx)
    }

    /// The files beside the one that is open.
    pub fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let make = icon_button("make", "add", self.text("create", cx))
            .disabled(self.start.refusal().is_some())
            .on_click(cx.listener(|this, _, window, cx| Start::make_blank(this, window, cx)))
            .named("make");
        let title = self.text("recent", cx);
        let head = self.lists.head(|this| &mut this.lists, title, make, cx);
        let files = self.listed(cx);
        let list = if let Some(state) = self.draw_state(&files, cx) {
            div().flex_1().min_h_0().child(state)
        } else {
            let count = files.len();
            let line = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
                this.draw_short(&files[at], cx)
            };
            self.lists.lines(count, line, cx)
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(lists::search(&self.search, cx))
            .child(list)
            .into_any_element()
    }
    fn draw_short(&self, file: &File, cx: &mut Context<Self>) -> AnyElement {
        let open = self.open.as_deref() == Some(&file.id);
        let said = file.happened(self.sort, cx);
        // Its name: `active` gives it.
        let item = lists::item(SharedString::from(file.id.clone()), open, cx)
            .child(mark(&file.kind, 24., cx))
            .child(lists::words(file.name.clone(), said, cx));
        self.active(item, file, cx)
    }

    /// What stands in the place of the files where there are none.
    fn draw_state(&self, files: &[File], cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.files {
            Loaded::Waiting => Some(waiting_rows(6).into_any_element()),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.files = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                Some(failed(error, retry, cx).into_any_element())
            }
            Loaded::Ready(_) if !files.is_empty() => None,
            Loaded::Ready(_) => {
                let icon = app_symbol(self.office.kind());
                if self.words(cx).is_empty() {
                    let lead = match self.owner {
                        Owner::Others => "office.noneOfOthers",
                        _ => "office.noneLead",
                    };
                    let empty = empty(icon, self.text("none", cx), Some(cx.text(lead)), cx);
                    return Some(empty.named("empty").into_any_element());
                }
                let clear = small_button("clear-search")
                    .worded(cx.text("ui.start.clearSearch"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search
                            .update(cx, |field, cx| field.set_value("", window, cx));
                        cx.notify();
                    }))
                    .named("clear-search");
                let empty = empty(icon, self.text("noneFound", cx), None, cx);
                let empty = empty.child(div().pt(px(6.)).child(clear));
                Some(empty.named("empty").into_any_element())
            }
        }
    }

    /// What every file does wherever it stands. The second press of a double click takes it out into a window.
    fn active(&self, stands: Stateful<Div>, file: &File, cx: &mut Context<Self>) -> AnyElement {
        let (opened, menu_of) = (file.clone(), file.clone());
        let this = cx.entity();
        stands
            .role(Role::Button)
            .aria_label(file.name.clone())
            .tab_index(0)
            .relative()
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                Workspace::expect_file(&opened.id, &opened.name, &opened.kind, cx);
                ows_ui::open(Route::of(["file", &opened.id]), window, cx);
            })
            .context_menu(move |menu, _, cx| Self::menu_of(menu, &this, &menu_of, cx))
            .named(format!("file {}", file.name))
            .into_any_element()
    }

    fn says(&self, file: &File, when: SharedString, cx: &mut Context<Self>) -> Says {
        let name = Says::name(file.name.clone()).tip(file.name.clone());
        Says {
            id: file.id.clone().into(),
            name: name.into_any_element(),
            mark: mark(&file.kind, 20., cx),
            when,
            more: self.draw_more(file, cx).into_any_element(),
            chosen: false,
        }
    }
    fn draw_card(
        &self,
        file: &File,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sheet = self.draw_sheet(file, size.0 - 2., window, cx);
        let says = self.says(file, file.happened(self.sort, cx), cx);
        let card = draw_card(says, sheet, size, cx);
        self.active(card, file, cx)
    }
    fn draw_line(&self, file: &File, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let says = self.says(file, when(file.activity(self.sort), cx), cx);
        let line = draw_line(says, file.owner(cx), width, cx);
        self.active(line, file, cx)
    }
    /// The picture the workspace keeps of a file or the sign of its kind, and of one that nobody has written in the
    /// picture of its template or its first words.
    fn draw_sheet(&self, file: &File, width: f32, window: &mut Window, cx: &mut App) -> Div {
        let (kind, margins) = (self.office.kind(), self.office.margins);
        if file.is_saved() {
            let picture = file.cover().and_then(|path| picture(&path, window, cx));
            return match picture {
                Some(picture) => {
                    mini::kept(picture, margins, matches!(kind, "slide" | "board"), width)
                }
                None => mini::sign(kind, margins, cx),
            };
        }
        let template = file.template_id.as_deref();
        let template = template.filter(|_| file.preview.is_none());
        if let Some(id) = template.filter(|id| self.office.starts_with(id)) {
            let picture = cover(kind, id, window, cx);
            let picture = picture.flatten().map(|picture| {
                img(picture)
                    .size_full()
                    .rounded_t(px(7.))
                    .object_fit(ObjectFit::Cover)
            });
            return div().size_full().children(picture);
        }
        if let Some((words, colors)) = template.and_then(kinds::sample) {
            return mini::drawn(kind, margins, &cx.text(&words), Some(colors), width, cx);
        }
        let words = file.preview.as_deref().unwrap_or_default();
        mini::drawn(kind, margins, words, None, width, cx)
    }
}
