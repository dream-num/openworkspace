//! Forms: the person's forms, starting a new one from nothing, a template, a table or a description, and publishing
//! them. One form stands at their right (`one`): it is built (`builder`), filled in (`fill`), and its answers are read
//! (`responses`), all of it drawn here and on the page's own model (`model`). The page's app is `modules/forms/client/`.

mod builder;
mod cover;
pub use cover::header_bytes;
mod delivery;
mod draft;
mod engine;
mod fill;
mod home;
mod model;
mod one;
mod publish;
mod responses;
mod said;
mod settings;
mod soft;
mod start;
mod table;

use gpui::{
    App, AppContext, ClipboardItem, Context, Div, Entity, IntoElement, ParentElement, Pixels,
    Render, Styled, Subscription, Window, div, px,
};
use gpui_component::{
    VirtualListScrollHandle,
    input::{InputEvent, InputState},
};
use one::One;
use ows_api::{
    Capability,
    forms::{
        AiDraft, FormDelete, FormDeleteInput, FormList, FormListInput, FormUpdate, FormUpdateInput,
        form_list::Form,
    },
    office::{TemplateBuiltinGallery, TemplateBuiltinGalleryInput, TemplateBuiltinGalleryOutput},
};
use ows_ui::{
    Calls, Entry, Loaded, Named, Page, Route, Words, Workspace,
    apart::{self, Alone, Drawn, Kind},
    edge::Limits,
    lists::Lists,
    page,
    parts::{Ask, confirm, toast, toast_problem},
    workspace::Neighbor,
};
use start::Template;

/// What a form is built in before the groups have room beside it as well.
const CONTENT: f32 = 660.;

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    // A form opens at the right of the forms, and in a window of its own by a double click.
    for under in [&["forms"][..], &["public-forms"]] {
        apart::alone(Alone {
            under,
            module: "forms",
            kind: Kind::FILE,
            page: page!(One),
        });
    }
    // The same where its file is opened, as in Drive.
    apart::draws(Drawn {
        kind: "form",
        under: "forms",
        page: page!(One),
    });
    // Sending one leads to where it is answered, or to its answers.
    ows_ui::share::delivers("form", delivery::delivery);
    Entry {
        id: "forms",
        name: "forms.name",
        module: "forms",
        routes: &["forms"],
        pinned: true,
        page: page!(Forms),
    }
}

pub struct Forms {
    forms: Loaded<Vec<Form>>,
    templates: Vec<Template>,
    /// Which templates administrators took out of the gallery, and the groups they made.
    gallery: TemplateBuiltinGalleryOutput,
    /// What is looked for in the gallery, and the kind that is shown.
    seek: Entity<InputState>,
    kind: Option<String>,
    /// What a model is asked to draft, and whether as a quiz.
    describe: Entity<InputState>,
    quiz: bool,
    /// Whether a model can draft a form here.
    drafts: bool,
    view: &'static str,
    search: Entity<InputState>,
    whole_gallery: bool,
    /// Whether the forms stand in lines, and not as cards with their pictures.
    in_lines: bool,
    width: Pixels,
    scroll: VirtualListScrollHandle,
    lists: Lists,
    /// The form that is open at the right.
    open: Option<String>,
    /// A form is being made: a second click makes no second one.
    making: bool,
    _subscriptions: Vec<Subscription>,
}

impl Forms {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = cx.text("forms.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let field = |hint: &str, window: &mut Window, cx: &mut Context<Self>| {
            let hint = cx.text(hint);
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let seek = field("ui.start.search", window, cx);
        let describe = field("forms.home.aiPromptPlaceholder", window, cx);
        let typed = |field: &Entity<InputState>, cx: &mut Context<Self>| {
            cx.subscribe(field, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            })
        };
        let (typed, sought) = (typed(&search, cx), typed(&seek, cx));
        let described = cx.subscribe_in(&describe, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.draft(window, cx);
            }
        });
        let changed = cx.follow(
            &[
                "forms.form.",
                "forms.response.",
                "files.file.",
                "authorization.access.",
            ],
            Self::read,
        );
        let offered = cx.follow(&["models."], Self::ask_for_drafts);
        let mut this = Self {
            forms: Loaded::Waiting,
            templates: vec![],
            gallery: Default::default(),
            seek,
            kind: None,
            describe,
            quiz: false,
            drafts: false,
            view: "all",
            search,
            whole_gallery: false,
            in_lines: Workspace::of(cx)
                .store
                .choice(home::IN_LINES)
                .unwrap_or(false),
            width: px(0.),
            scroll: VirtualListScrollHandle::new(),
            lists: Lists::kept("forms", CONTENT, cx),
            open: None,
            making: false,
            _subscriptions: vec![typed, sought, described, changed, offered],
        };
        this.read(cx);
        this.read_templates(cx);
        this.ask_for_drafts(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<FormList>("", FormListInput::default(), |this, answer, cx| {
            this.forms.take(answer.map(|answer| {
                let mut forms = answer.forms;
                forms.sort_by_key(|form| std::cmp::Reverse(form.updated_at));
                forms
            }));
            cx.notify();
        });
    }

    fn read_templates(&mut self, cx: &mut Context<Self>) {
        Template::read(cx);
        let input = TemplateBuiltinGalleryInput {
            kind: "form".into(),
        };
        cx.read::<TemplateBuiltinGallery>("form", input, |this, answer, cx| {
            if let Ok(gallery) = answer {
                this.gallery = gallery;
                cx.notify();
            }
        });
    }

    fn ask_for_drafts(&mut self, cx: &mut Context<Self>) {
        cx.usable(AiDraft::ID, |this, is_there, cx| {
            this.drafts = is_there;
            cx.notify();
        });
    }

    fn open(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        // The way back is the client's: every form that is opened is a place of its own.
        ows_ui::open(place_of(form), window, cx);
    }

    fn rename(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        let title = form.title.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        // The name that is there is written over, unless one goes on from it.
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let (shown, this, id) = (input.clone(), cx.entity(), form.id.clone());
        Ask::new(cx.text("forms.rename"), cx.text("forms.save"))
            .width(420.)
            .open(
                move |_, cx| ows_ui::parts::input(&shown, cx).into_any_element(),
                move |window, cx| {
                    let title = input.read(cx).value().trim().to_owned();
                    if title.is_empty() {
                        return false;
                    }
                    let input = FormUpdateInput {
                        id: id.clone(),
                        title: Some(title),
                        ..Default::default()
                    };
                    this.update(cx, |_, cx| {
                        cx.call_in::<FormUpdate>(window, input, |this, answer, window, cx| {
                            this.took(answer.map(|_| ()), "forms.renamed", window, cx);
                        });
                    });
                    true
                },
                window,
                cx,
            );
    }

    fn delete(&mut self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        let (this, id) = (cx.entity(), form.id.clone());
        confirm(
            cx.text_with("forms.deleteNamed", &[("name", (&form.title).into())]),
            cx.text("forms.deleteLead"),
            cx.text("forms.delete"),
            true,
            move |window, cx| {
                let input = FormDeleteInput { id: id.clone() };
                this.update(cx, |_, cx| {
                    cx.call_in::<FormDelete>(window, input, |this, answer, window, cx| {
                        this.took(answer.map(|_| ()), "forms.deleted", window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    fn copy_link(&self, form: &Form, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(link_of(form, cx)));
        toast(cx.text("forms.linkCopied"), window, cx);
    }

    fn took(
        &mut self,
        answer: ows_ui::Answer<()>,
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
}

/// Where the form is opened: to be changed by those who may, and to be filled in by everyone else.
fn place_of(form: &Form) -> Route {
    let route = Route::of(["forms", &form.id]);
    if form.role == "respondent" {
        filling(route)
    } else {
        route
    }
}
fn filling(mut route: Route) -> Route {
    route.path.push("respond".into());
    route
}

/// The address that is given to those who fill the form in.
fn link_of(form: &Form, cx: &App) -> String {
    let route = match &form.public_token {
        Some(token) if form.status == "published" => Route::of(["public-forms", token]),
        _ => filling(Route::of(["forms", &form.id])),
    };
    format!("{}/{route}", Workspace::of(cx).api.address())
}

/// The same for a form that was read as a whole.
fn link_to(form: &model::Definition, cx: &App) -> String {
    let public =
        form.publishing.audience.kind == "public" && form.status == model::Status::Published;
    let route = match form.public_token.as_ref().filter(|_| public) {
        Some(token) => Route::of(["public-forms", token]),
        None => filling(Route::of(["forms", &form.id])),
    };
    format!("{}/{route}", Workspace::of(cx).api.address())
}

impl Page for Forms {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(base) = route.get("baseFileId") {
            let table = route.get("tableId").map(str::to_owned);
            self.ask_for_table(Some(base.to_owned()), table, window, cx);
        }
        cx.notify();
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        // Beside something else, such as the table a form led to, the forms have no place.
        let own = |other: &Neighbor| matches!(other.place.part(0), Some("forms" | "public-forms"));
        let other = other.filter(own);
        let open = other.and_then(|other| other.place.part(1).map(str::to_owned));
        let stands = self.lists.beside(other.as_ref(), cx);
        if self.open != open || was != stands.is_some() {
            self.open = open;
            let forms = self.listed(cx);
            if let Some(line) = forms.iter().position(|form| self.is_open(form)) {
                self.lists.sees(line);
            }
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        route.path.len() == 1
    }
}

impl Render for Forms {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.lists.is_beside() {
            self.draw_list(cx)
        } else {
            self.draw_home(cx)
        };
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists.draw(|this| &mut this.lists, side, content, cx)
    }
}

/// A control the tour finds by its name.
fn place(name: impl Into<String>, control: impl IntoElement) -> Div {
    div().relative().child(control).named(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("lib.rs"),
                include_str!("builder/assistant.rs"),
                include_str!("builder/body.rs"),
                include_str!("builder/cards.rs"),
                include_str!("builder/dialogs.rs"),
                include_str!("builder/edit.rs"),
                include_str!("builder/header.rs"),
                include_str!("builder/media.rs"),
                include_str!("builder/mod.rs"),
                include_str!("builder/rail.rs"),
                include_str!("builder/rules.rs"),
                include_str!("builder/theme.rs"),
                include_str!("builder/written.rs"),
                include_str!("cover.rs"),
                include_str!("delivery.rs"),
                include_str!("draft.rs"),
                include_str!("engine.rs"),
                include_str!("fill/control.rs"),
                include_str!("fill/draw.rs"),
                include_str!("fill/kinds.rs"),
                include_str!("fill/mod.rs"),
                include_str!("fill/send.rs"),
                include_str!("home.rs"),
                include_str!("one.rs"),
                include_str!("publish.rs"),
                include_str!("responses/answer.rs"),
                include_str!("responses/charts.rs"),
                include_str!("responses/each.rs"),
                include_str!("responses/grading.rs"),
                include_str!("responses/head.rs"),
                include_str!("responses/look.rs"),
                include_str!("responses/mod.rs"),
                include_str!("responses/summary.rs"),
                include_str!("responses/value.rs"),
                include_str!("said.rs"),
                include_str!("settings.rs"),
                include_str!("soft.rs"),
                include_str!("start.rs"),
                include_str!("table.rs"),
            ],
            &["forms."],
        );
    }

    #[test]
    fn a_form_opens_where_the_person_may_work_on_it() {
        let mut form = Form {
            id: "f1".into(),
            role: "editor".into(),
            ..Default::default()
        };
        assert_eq!(place_of(&form).to_string(), "#/forms/f1");
        form.role = "respondent".into();
        assert_eq!(place_of(&form).to_string(), "#/forms/f1/respond");
    }
}
