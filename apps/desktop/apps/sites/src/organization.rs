//! The templates the organization published for sites, beside those of the product. The page's `TemplateRow.tsx`.

use crate::{
    Sites, cover,
    start::{Shown, card, high},
};
use gpui::{AnyElement, App, Context, Div, ObjectFit, SharedString, Window, div, prelude::*, px};
use ows_api::office::{
    TemplateOrgCover, TemplateOrgCoverInput, TemplateOrgList, TemplateOrgListInput, TemplateOrgUse,
    TemplateOrgUseInput, template_org_list::Org as Template,
};
use ows_ui::{
    Calls, Named, Paints, Words, Workspace,
    parts::{row, toast_problem},
    pick::choice_button,
    picture::picture,
};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

/// Whom a template is for, in the order of the page's choices.
const SCOPES: [&str; 3] = ["deployment", "organization", "department"];
/// How many seconds later a picture that is still being made is asked for again: at first, and at most.
const WAITS: (u64, u64) = (1, 15);

#[derive(Default)]
pub struct Organization {
    templates: Vec<Template>,
    /// Whether they are shown in the place of the product's.
    pub shown: bool,
    /// Whom the shown ones are for.
    pub scope: Option<String>,
    /// The pictures that came, and the templates one was asked for.
    pictures: HashMap<String, SharedString>,
    asked: HashSet<String>,
}
impl Organization {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }
    /// Those that are for the chosen people.
    fn scoped(&self) -> impl Iterator<Item = &Template> {
        let chosen = self.scope.as_deref();
        let all = self.templates.iter();
        all.filter(move |one| chosen.is_none_or(|scope| scope == scope_of(one)))
    }
}

fn scope_of(template: &Template) -> &str {
    template.scope.as_deref().unwrap_or("organization")
}
fn kind_of(template: &Template) -> String {
    match &template.type_id {
        Some(kind) => kind.clone(),
        None => format!("category:{}", template.category),
    }
}
/// A picture is of one version of a template.
fn key(template: &Template) -> String {
    format!("{} {}", template.id, template.version)
}
/// What stands under its name: its category, and whose it is.
fn about(template: &Template, cx: &App) -> SharedString {
    let whose = match &template.department_name {
        Some(department) => department.clone().into(),
        None => cx.text(&format!("sites.templates.scope.{}", scope_of(template))),
    };
    format!("{} \u{b7} {whose}", template.category).into()
}

impl Sites {
    pub(crate) fn read_templates(&self, cx: &mut Context<Self>) {
        let input = TemplateOrgListInput {
            kind: Some("site".into()),
            ..Default::default()
        };
        cx.read::<TemplateOrgList>("site", input, |this, answer, cx| {
            if let Ok(templates) = answer {
                this.organization.templates = templates;
                this.organization.shown &= !this.organization.is_empty();
                cx.notify();
            }
        });
    }

    /// The product's templates or the organization's. There is no choice without any of the organization.
    pub(crate) fn draw_sources(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.organization.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let sources = [("general", false), ("organization", true)].map(|(name, own)| {
            let shown = self.organization.shown == own;
            let count = own.then(|| {
                row()
                    .justify_center()
                    .min_w(px(18.))
                    .h(px(18.))
                    .px(px(5.))
                    .rounded(px(6.))
                    .bg(paint.surface)
                    .text_color(paint.on_surface)
                    .text_size(px(11.))
                    .child(self.organization.templates.len().to_string())
            });
            row()
                .id(name)
                .role(gpui::Role::Tab)
                .aria_selected(shown)
                .tab_index(0)
                .gap(px(6.))
                .h(px(30.))
                .px(px(10.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_size(px(13.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.on_surface_variant)
                .map(|tab| match shown {
                    true => tab.bg(paint.primary).text_color(paint.on_primary),
                    false => tab
                        .hover(|tab| tab.bg(paint.state_hover))
                        .focus_visible(|tab| tab.bg(paint.state_hover)),
                })
                .child(cx.text(&format!("sites.templates.{name}")))
                .children(count)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.organization.shown = own;
                    this.look_anew(window, cx);
                }))
                .named(format!("templates {name}"))
        });
        Some(row().flex_none().gap(px(4.)).mr(px(2.)).children(sources))
    }

    /// Whom the shown templates are published for.
    pub(crate) fn draw_scope(&self, cx: &mut Context<Self>) -> Div {
        let of = |scope: &str| {
            let mut all = self.organization.templates.iter();
            all.any(|one| scope_of(one) == scope)
        };
        let there = SCOPES.into_iter().filter(|scope| of(scope));
        let there = there.map(|scope| {
            let text = cx.text(&format!("sites.templates.scope.{scope}"));
            (Some(scope.to_owned()), text)
        });
        let all = (None, cx.text("sites.templates.allScopes"));
        let choices = std::iter::once(all).chain(there).collect();
        let this = cx.entity();
        choice_button(
            "scope",
            &self.organization.scope,
            choices,
            move |scope, _, cx| {
                this.update(cx, |this, cx| {
                    this.organization.scope = scope;
                    this.kind = None;
                    cx.notify();
                });
            },
        )
    }

    /// The kinds of the templates for those people, as they come.
    pub(crate) fn kinds_of_organization(&self, cx: &App) -> Vec<(String, SharedString)> {
        let mut kinds: Vec<(String, SharedString)> = vec![];
        for template in self.organization.scoped() {
            let id = kind_of(template);
            if !kinds.iter().any(|(one, _)| *one == id) {
                kinds.push((id, about(template, cx)));
            }
        }
        kinds
    }

    /// Their cards, at most `most`. `words` and `kind` are what is looked for in the gallery.
    pub(crate) fn draw_organization(
        &self,
        (words, kind): (&str, Option<&str>),
        most: usize,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let shown: Vec<_> = self
            .organization
            .scoped()
            .filter(|one| kind.is_none_or(|kind| kind == kind_of(one)))
            .filter(|one| {
                let says = [&one.title, &one.description, about(one, cx).as_ref()]
                    .map(str::to_lowercase)
                    .join(" ");
                says.contains(words)
            })
            .take(most)
            .cloned()
            .collect();
        shown
            .into_iter()
            .map(|template| self.draw_published(template, width, window, cx))
            .collect()
    }

    fn draw_published(
        &self,
        template: Template,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.organization.asked.contains(&key(&template)) {
            let asked = template.clone();
            cx.defer_in(window, move |this, _, cx| {
                if this.organization.asked.insert(key(&asked)) {
                    this.read_picture(asked, WAITS.0, cx);
                }
            });
        }
        let says = (template.title.clone().into(), about(&template, cx));
        let id = SharedString::from(template.id.clone());
        let sheet = self.sheet_of(&template, width - 2., window, cx);
        let title = template.title.clone();
        let look = self.whole_gallery.then(|| {
            let of = template.clone();
            self.draw_look(&title, &template.id, cx, move |this, window, cx| {
                this.look_at_published(&of, window, cx);
            })
        });
        let card = card(id, sheet, says, width, cx).children(look);
        let id = template.id;
        self.starts(card, cx, move |this, window, cx| {
            this.make_published(&id, window, cx);
        })
        .named(format!("template {title}"))
        .into_any_element()
    }
    fn sheet_of(&self, template: &Template, width: f32, window: &mut Window, cx: &mut App) -> Div {
        let known = self.organization.pictures.get(&key(template));
        match known.and_then(|data| picture(data, window, cx)) {
            Some(picture) => div().size_full().child(
                picture
                    .size_full()
                    .rounded(px(7.))
                    .object_fit(ObjectFit::Cover),
            ),
            None => cover::drawn(None, width, (7., 7.)),
        }
    }

    /// Asks for the picture of a template, and again as long as the workspace is making it and the templates are shown.
    fn read_picture(&mut self, template: Template, wait: u64, cx: &mut Context<Self>) {
        let input = TemplateOrgCoverInput {
            id: template.id.clone(),
            version: template.version,
            managed_only: None,
        };
        cx.call::<TemplateOrgCover>(input, move |this, answer, cx| {
            let Ok(answer) = answer else {
                return;
            };
            match (answer.state.as_str(), answer.image) {
                ("ready", Some(image)) => {
                    let pictures = &mut this.organization.pictures;
                    pictures.insert(key(&template), image.into());
                    cx.notify();
                }
                ("queued", _) => {
                    cx.spawn(async move |this, cx| {
                        let timer = cx.background_executor().timer(Duration::from_secs(wait));
                        timer.await;
                        let _ = this.update(cx, |this, cx| {
                            if this.organization.shown {
                                this.read_picture(template, (wait * 2).min(WAITS.1), cx);
                            } else {
                                this.organization.asked.remove(&key(&template));
                            }
                        });
                    })
                    .detach();
                }
                _ => {}
            }
        });
    }

    fn look_at_published(
        &mut self,
        template: &Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let more = [&template.preview, &template.description];
        let more = more.into_iter().filter(|text| !text.trim().is_empty());
        let (of, view, id) = (template.clone(), cx.entity(), template.id.clone());
        let shown = Shown {
            name: template.title.clone().into(),
            about: about(template, cx),
            more: more.map(|text| text.clone().into()).collect(),
        };
        self.show(
            shown,
            move |width, window, cx| {
                let known = view.read(cx).organization.pictures.get(&key(&of)).cloned();
                match known.and_then(|data| picture(&data, window, cx)) {
                    Some(picture) => div().size_full().child(
                        picture
                            .w(px(width - 2.))
                            .h(px(high(width) - 2.))
                            .rounded(px(7.))
                            .object_fit(ObjectFit::Cover),
                    ),
                    None => cover::drawn(None, width - 2., (7., 7.)),
                }
            },
            move |this, window, cx| this.make_published(&id, window, cx),
            window,
            cx,
        );
    }

    /// Makes a site of a published template and opens its editor.
    fn make_published(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.making {
            return;
        }
        self.making = true;
        let input = TemplateOrgUseInput {
            id: id.to_owned(),
            ..Default::default()
        };
        cx.call_in::<TemplateOrgUse>(window, input, |this, answer, window, cx| {
            this.making = false;
            match answer {
                Ok(site) => {
                    Workspace::expect_file(&site.id, &site.name, "site", cx);
                    ows_ui::open(ows_ui::Route::of(["file", &site.id]), window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_told_apart_by_whom_they_are_for() {
        let of = |id: &str, scope: Option<&str>| Template {
            id: id.into(),
            category: "Team".into(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let mut all = Organization {
            templates: vec![of("t1", None), of("t2", Some("department"))],
            ..Default::default()
        };
        assert_eq!(all.scoped().count(), 2);
        all.scope = Some("organization".into());
        let ids: Vec<_> = all.scoped().map(|one| one.id.as_str()).collect();
        assert_eq!(ids, ["t1"]);
        assert_eq!(kind_of(&all.templates[0]), "category:Team");
    }
}
