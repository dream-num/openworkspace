//! A page the assistant wrote: looked at, changed and kept as a site. The page's is
//! `modules/copilot/client/PagePreview.tsx`. It is shown over the conversation, as Mail shows the layout of a letter:
//! in the midst of what scrolls a web view would keep the wheel to itself.

mod clean;

use crate::{panel::fold, prose::code, shown::framed};
use clean::{Page, clean};
use gpui::{
    AppContext, Context, Div, Entity, FontWeight, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    input::TextareaState,
};
use ows_api::sites::{ProjectCreate, ProjectCreateInput, project_create::File};
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, open,
    parts::{self, Worded, area, bare, column, glyph, quiet, row, small_button},
};
use ows_web::{Pictures, WebText};

pub struct Written {
    id: String,
    source: String,
    /// Nothing where it cannot be shown: then there is its code.
    page: Option<Page>,
    /// The code while the person changes it.
    field: Option<Entity<TextareaState>>,
    view: Option<Entity<WebText>>,
    saving: bool,
    failed: bool,
    site: Option<String>,
    /// Whether the workspace has sites, and the person may make one.
    sites: bool,
    shows_source: bool,
}
impl Written {
    pub fn new(id: String, source: String, cx: &mut Context<Self>) -> Self {
        cx.usable("sites.project.create", |this, usable, cx| {
            this.sites = usable;
            cx.notify();
        });
        Self {
            id,
            page: clean(&source),
            source,
            field: None,
            view: None,
            saving: false,
            failed: false,
            site: None,
            sites: false,
            shows_source: false,
        }
    }
    fn title(&self, cx: &gpui::App) -> SharedString {
        let title = self.page.as_ref().map(|page| &page.title);
        match title.filter(|title| !title.is_empty()) {
            Some(title) => title.into(),
            None => cx.text("copilot.visual.page"),
        }
    }

    /// Shows the page over the window.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draw(window, cx);
        let this = cx.entity();
        ows_ui::said::done(window, cx);
        window.open_dialog(cx, move |dialog, window, cx| {
            let room = ows_ui::frame::inner(window).size;
            let height = (f32::from(room.height) - 240.).max(240.);
            let width = (f32::from(room.width) * 0.96).min(1220.);
            let title = this.read(cx).title(cx);
            let closed = this.downgrade();
            parts::framed(dialog, title, width)
                .on_close(move |_, _, cx| {
                    _ = closed.update(cx, |this, cx| {
                        // A view that nobody sees is let go, and what was not applied is not kept.
                        (this.view, this.field, this.failed) = (None, None, false);
                        cx.notify();
                    });
                })
                .child(this.update(cx, |this, cx| this.over(height, cx)))
        });
    }
    /// The page as it is now, in a view that runs no script and shares nothing with the workspace.
    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let html = self.page.as_ref().map(|page| page.html.clone());
        // It holds no link: there is nothing to follow.
        self.view = html.map(|html| {
            cx.new(|cx| WebText::new(html, Pictures::Blocked, |_, _, _| {}, window, cx))
        });
        cx.notify();
    }
    fn change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.source.clone();
        self.failed = false;
        self.field = Some(cx.new(|cx| TextareaState::new(window, cx).default_value(source)));
        cx.notify();
    }
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = &self.field else {
            return;
        };
        let source = field.read(cx).value().to_string();
        let Some(page) = clean(&source) else {
            self.failed = true;
            return cx.notify();
        };
        if source != self.source {
            self.site = None;
        }
        (self.source, self.page, self.field, self.failed) = (source, Some(page), None, false);
        self.draw(window, cx);
    }
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page.clone().filter(|_| !self.saving) else {
            return;
        };
        (self.saving, self.failed) = (true, false);
        cx.notify();
        let input = ProjectCreateInput {
            name: self.title(cx).into(),
            files: Some(vec![File {
                path: "index.html".into(),
                content: Some(page.html),
                ..Default::default()
            }]),
            ..Default::default()
        };
        cx.call::<ProjectCreate>(input, |this, answer, cx| {
            this.saving = false;
            match answer {
                Ok(site) => this.site = Some(site.id),
                Err(_) => this.failed = true,
            }
            cx.notify();
        });
    }

    /// Keeps the page as a draft of a site, or leads to the one that was made of it.
    fn keeps(&self, cx: &mut Context<Self>) -> Option<Button> {
        let keep = match &self.site {
            Some(site) => {
                let place = Route::of(["file", site]);
                small_button("open-site")
                    .primary()
                    .worded(cx.text("copilot.visual.open"))
                    .on_click(move |_, window, cx| {
                        window.close_all_dialogs(cx);
                        open(place.clone(), window, cx);
                    })
                    .named("open-site")
            }
            None => small_button("save-site")
                .primary()
                .worded(cx.text("copilot.visual.save"))
                .loading(self.saving)
                .disabled(self.saving)
                .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
                .named("save-site"),
        };
        (self.sites || self.site.is_some()).then_some(keep)
    }
    fn note(&self, cx: &gpui::App) -> Div {
        let filtered = self.page.as_ref().is_some_and(|page| page.filtered);
        let words = match filtered {
            true => "copilot.visual.filtered",
            false => "copilot.visual.sandbox",
        };
        quiet(cx.text(words), cx)
            .text_size(px(12.))
            .line_height(px(18.))
    }
    fn trouble(&self, cx: &gpui::App) -> Option<impl IntoElement + use<>> {
        let words = match self.field {
            Some(_) => "copilot.visual.invalid",
            None => "copilot.visual.saveFailed",
        };
        self.failed.then(|| {
            div()
                .id("page-trouble")
                .relative()
                .role(Role::Status)
                .text_color(cx.paint().error)
                .says(cx.text(words))
                .named("page-trouble")
        })
    }

    fn over(&mut self, height: f32, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let body = match (&self.field, &self.view) {
            (Some(field), _) => div()
                .h(px(height))
                .child(
                    area(field, cx)
                        .h_full()
                        .font_family(gpui_component::Theme::global(cx).mono_font_family.clone())
                        .text_size(px(13.)),
                )
                .relative()
                .named("page-code"),
            (None, view) => div()
                .relative()
                .h(px(height))
                // Its corners are the web view's, which are square.
                .border_1()
                .border_color(paint.outline_variant)
                .children(view.clone())
                .named("page-shown"),
        };
        let acts = match self.field {
            Some(_) => {
                let leave = small_button("leave-code").worded(cx.text("copilot.visual.cancel"));
                let leave = bare(leave, cx).on_click(cx.listener(|this, _, _, cx| {
                    (this.field, this.failed) = (None, false);
                    cx.notify();
                }));
                let apply = small_button("apply-code")
                    .primary()
                    .worded(cx.text("copilot.visual.apply"))
                    .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx)));
                row()
                    .gap(px(8.))
                    .child(leave.named("leave-code"))
                    .child(apply.named("apply-code"))
            }
            None => {
                let change = small_button("edit-page")
                    .icon(glyph("edit"))
                    .worded(cx.text("copilot.visual.edit"))
                    .disabled(self.saving)
                    .on_click(cx.listener(|this, _, window, cx| this.change(window, cx)));
                row()
                    .gap(px(8.))
                    .child(change.named("edit-page"))
                    .children(self.keeps(cx))
            }
        };
        column()
            .gap(px(12.))
            .child(body)
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(12.))
                    .child(self.note(cx))
                    .child(acts),
            )
            .children(self.trouble(cx))
    }
}

impl Render for Written {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.page.is_none() {
            return div().child(code(&self.id, "html", &self.source, true, cx));
        }
        let shows = small_button("show-page")
            .icon(glyph("visibility"))
            .worded(cx.text("copilot.visual.page"))
            .on_click(cx.listener(|this, _, window, cx| this.show(window, cx)))
            .named("show-page");
        let open = self.shows_source;
        let source = fold("page-source", cx.text("copilot.visual.source"), open, cx)
            .text_color(cx.paint().on_surface_variant)
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_source = !this.shows_source;
                cx.notify();
            }))
            .named("page-source");
        framed(cx)
            .gap(px(14.))
            .child(div().font_weight(FontWeight::BOLD).child(self.title(cx)))
            .child(self.note(cx))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(shows)
                    .children(self.keeps(cx)),
            )
            // What went wrong in the window over the conversation is said there.
            .children(self.view.is_none().then(|| self.trouble(cx)).flatten())
            .child(source)
            .children(open.then(|| {
                div()
                    .id(SharedString::from(format!("{} code", self.id)))
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .child(code(&self.id, "html", &self.source, true, cx))
            }))
    }
}
