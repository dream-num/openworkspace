//! Sources of a project the person links to a document that waits for their review, for themselves alone.

use crate::panel::{detail, link};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, Sizable, spinner::Spinner};
use ows_api::copilot::{
    PendingchangeReference, PendingchangeReferenceInput, PendingchangeReferences,
    PendingchangeReferencesInput, PendingchangeReferencesOutput, pendingchange_references::Choice,
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Route, Sides, Words, open, open_link,
    parts::{Parts, Worded, column, row, small_button, symbol},
    pick::choice_button,
};

pub struct References {
    /// The change the document waits with.
    id: String,
    project: Option<String>,
    read: Option<PendingchangeReferencesOutput>,
    failed: bool,
    busy: bool,
    said: Option<&'static str>,
}

impl References {
    pub fn new(id: String, cx: &mut Context<Self>) -> Self {
        let mut references = Self {
            id,
            project: None,
            read: None,
            failed: false,
            busy: false,
            said: None,
        };
        references.again(cx);
        references
    }
    pub fn is_of(&self, id: &str) -> bool {
        self.id == id
    }
    fn again(&mut self, cx: &mut Context<Self>) {
        self.failed = false;
        let input = PendingchangeReferencesInput {
            id: Some(self.id.clone()),
            project_id: self.project.clone(),
        };
        let asked = self.project.clone();
        cx.call::<PendingchangeReferences>(input, move |this, answer, cx| {
            if this.project != asked {
                return;
            }
            match answer {
                Ok(read) => this.read = Some(read),
                Err(_) => this.failed = true,
            }
            cx.notify();
        });
        cx.notify();
    }
    fn set(
        &mut self,
        input: PendingchangeReferenceInput,
        said: &'static str,
        cx: &mut Context<Self>,
    ) {
        (self.busy, self.said) = (true, None);
        cx.call::<PendingchangeReference>(input, move |this, answer, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    this.said = Some(said);
                    this.again(cx);
                }
                Err(_) => this.failed = true,
            }
            cx.notify();
        });
        cx.notify();
    }

    fn removes(&self, saved: &str, cx: &mut Context<Self>) -> AnyElement {
        let input = PendingchangeReferenceInput {
            remove: Some(saved.to_owned()),
            ..Default::default()
        };
        small_button(SharedString::from(format!("remove {saved}")))
            .worded(cx.text("copilot.reference.remove"))
            .disabled(self.busy)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set(input.clone(), "copilot.reference.removed", cx);
            }))
            .named("remove-reference")
            .into_any_element()
    }

    fn choice(
        &self,
        choice: &Choice,
        read: &PendingchangeReferencesOutput,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let version = choice.version.as_ref().map(|version| {
            cx.text_with("copilot.reference.version", &[("version", version.into())])
        });
        let document = format!("{}{}", choice.document, version.unwrap_or_default());
        let see = if choice.kind == "approval" {
            "copilot.reference.approval"
        } else {
            "copilot.reference.excerpt"
        };
        let key = format!("{}/{}", choice.document_binding, choice.source_binding);
        let href = choice.href.clone();
        let see = link(format!("see {key}"), Some("open_in_new"), cx.text(see), cx)
            .on_click(move |_, window, cx| open_link(&href, window, cx))
            .named("see-reference");
        let act = match &choice.saved_id {
            Some(saved) => self.removes(saved, cx),
            None => {
                let input = PendingchangeReferenceInput {
                    id: Some(self.id.clone()),
                    project_id: read.project_id.clone(),
                    document_binding: Some(choice.document_binding.clone()),
                    source_binding: Some(choice.source_binding.clone()),
                    remove: None,
                };
                small_button(SharedString::from(format!("save {key}")))
                    .worded(cx.text("copilot.reference.save"))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set(input.clone(), "copilot.reference.saved", cx);
                    }))
                    .named("link-reference")
                    .into_any_element()
            }
        };
        let said = column()
            .flex_1()
            .min_w(px(180.))
            .child(detail(document, cx))
            .child(div().my(px(4.)).says(choice.title.clone()))
            .child(see);
        source(said, act, cx)
    }
}

/// One source, and what can be done with it.
fn source(said: impl IntoElement, act: AnyElement, cx: &gpui::App) -> AnyElement {
    let paint = cx.paint();
    row()
        .flex_wrap()
        .gap(px(8.))
        .p(px(12.))
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .bg(paint.surface)
        .child(said)
        .child(act)
        .into_any_element()
}

impl Render for References {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let whole = column().w_full().gap(px(8.));
        if self.failed {
            let again = small_button("references-again")
                .worded(cx.text("copilot.call.retry"))
                .on_click(cx.listener(|this, _, _, cx| {
                    (this.project, this.read, this.said) = (None, None, None);
                    this.again(cx);
                }))
                .named("references-again");
            let why = cx.text("copilot.reference.failed");
            let why = div().flex_1().min_w_0().text_color(paint.error).says(why);
            return whole.child(row().flex_wrap().gap(px(8.)).child(why).child(again));
        }
        let Some(read) = &self.read else {
            return whole.child(row().child(Spinner::new().small()));
        };
        if read.projects.is_empty() && read.unavailable.is_empty() && self.said.is_none() {
            return whole;
        }
        let mut parts: Parts = vec![
            row()
                .flex_wrap()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(MEDIUM)
                        .says(cx.text("copilot.reference.title")),
                )
                .child(
                    row()
                        .gap(px(4.))
                        .text_color(paint.on_surface_variant)
                        .child(symbol("lock").size(px(14.)).flex_none())
                        .child(detail(cx.text("copilot.reference.private"), cx)),
                )
                .into_any_element(),
        ];
        if read.enabled && !read.projects.is_empty() {
            parts.push(detail(cx.text("copilot.reference.hint"), cx).into_any_element());
        }
        let place = |id: &str| Route::of(["projects", "p", id]);
        if let [project] = &read.projects[..] {
            let to = place(&project.id);
            let name = project.title.clone();
            let line = link("reference-project", Some("open_in_new"), name, cx);
            parts.push(
                line.on_click(move |_, window, cx| open(to.clone(), window, cx))
                    .into_any_element(),
            );
        } else if !read.projects.is_empty() {
            let none = (String::new(), cx.text("copilot.reference.choose"));
            let projects = read.projects.iter();
            let projects = projects.map(|one| (one.id.clone(), one.title.clone().into()));
            let choices = std::iter::once(none).chain(projects).collect();
            let chosen = read.project_id.clone().unwrap_or_default();
            let this = cx.entity();
            let pick = choice_button("reference-project", &chosen, choices, move |id, _, cx| {
                this.update(cx, |this, cx| {
                    this.project = Some(id).filter(|id| !id.is_empty());
                    (this.read, this.said) = (None, None);
                    this.again(cx);
                });
            });
            parts.push(row().child(pick).into_any_element());
        }
        if let Some(project) = &read.project_id
            && read.choices.is_empty()
        {
            let to = place(project);
            let line = link(
                "add-sources",
                None,
                cx.text("copilot.reference.addSources"),
                cx,
            );
            parts.push(
                line.on_click(move |_, window, cx| open(to.clone(), window, cx))
                    .into_any_element(),
            );
        }
        parts.extend(read.choices.iter().map(|one| self.choice(one, read, cx)));
        parts.extend(read.unavailable.iter().map(|saved| {
            let gone = detail(cx.text("copilot.reference.unavailable"), cx).flex_1();
            source(gone, self.removes(saved, cx), cx)
        }));
        parts.extend(
            self.said
                .map(|said| detail(cx.text(said), cx).into_any_element()),
        );
        whole
            .relative()
            .py(px(12.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .children(parts)
    }
}
