//! The templates the organization published for a kind of file, beside those of the product.

use super::{
    Shown, card, eye,
    gallery::{Start, Starts, whose},
    over_card,
};
use crate::{
    Calls, Named, Paints, Words, parts::row, pick::choice_button, picture::picture, sides::Sides,
};
use gpui::{AnyElement, App, Context, Div, ObjectFit, SharedString, Window, div, prelude::*, px};
use ows_api::office::{
    TemplateOrgCover, TemplateOrgCoverInput, TemplateOrgList, TemplateOrgListInput, TemplateOrgUse,
    TemplateOrgUseInput, template_org_list::Org as Template,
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
pub struct Published {
    templates: Vec<Template>,
    /// Whether they are shown in the place of the product's.
    pub shown: bool,
    /// Whom the shown ones are for.
    pub scope: Option<String>,
    /// The pictures that came, and the templates one was asked for.
    pictures: HashMap<String, SharedString>,
    asked: HashSet<String>,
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
    let whose = whose(template.department_name.as_deref(), scope_of(template), cx);
    format!("{} \u{b7} {whose}", template.category).into()
}

/// The picture of a template in a frame of this size, once it is there.
fn kept(
    data: Option<&SharedString>,
    (width, high): (f32, f32),
    window: &mut Window,
    cx: &mut App,
) -> Option<Div> {
    let picture = picture(data?, window, cx)?;
    let picture = picture
        .w(px(width - 2.))
        .h(px(high - 2.))
        .rounded(px(7.))
        .object_fit(ObjectFit::Cover);
    Some(div().size_full().child(picture))
}

impl Published {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }
    /// Those that are for the chosen people.
    fn scoped(&self) -> impl Iterator<Item = &Template> {
        let chosen = self.scope.as_deref();
        let all = self.templates.iter();
        all.filter(move |one| chosen.is_none_or(|scope| scope == scope_of(one)))
    }

    pub fn read<V: Starts>(&self, kind: &str, cx: &mut Context<V>) {
        let input = TemplateOrgListInput {
            kind: Some(kind.into()),
            ..Default::default()
        };
        cx.read::<TemplateOrgList>(kind, input, |view, answer, cx| {
            if let Ok(templates) = answer {
                let this = &mut view.start_mut().published;
                this.shown &= !templates.is_empty();
                this.templates = templates;
                cx.notify();
            }
        });
    }

    /// The product's templates or the organization's. There is no choice without any of the organization.
    pub fn draw_tabs<V: Starts>(view: &V, cx: &mut Context<V>) -> Option<Div> {
        let this = &view.start().published;
        if this.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let tabs = [("general", false), ("organization", true)].map(|(name, own)| {
            let shown = this.shown == own;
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
                    .child(this.templates.len().to_string())
            });
            let words = cx.text(&format!("ui.start.{name}"));
            let said = match own {
                true => format!("{words}, {}", this.templates.len()).into(),
                false => words.clone(),
            };
            row()
                .id(name)
                .role(gpui::Role::Tab)
                .aria_label(said)
                .aria_selected(shown)
                .tab_index(0)
                .gap(px(6.))
                .h(px(30.))
                .px(px(10.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_size(px(13.))
                .font_weight(crate::MEDIUM)
                .text_color(paint.on_surface_variant)
                .map(|tab| match shown {
                    true => tab.bg(paint.primary).text_color(paint.on_primary),
                    false => tab
                        .hover(|tab| tab.bg(paint.state_hover))
                        .focus_visible(|tab| tab.bg(paint.state_hover)),
                })
                .says(words)
                .children(count)
                .on_click(cx.listener(move |view, _, window, cx| {
                    let start = view.start_mut();
                    start.published.shown = own;
                    start.look_anew(window, cx);
                    cx.notify();
                }))
                .named(format!("templates {name}"))
        });
        Some(row().flex_none().gap(px(4.)).me(px(2.)).children(tabs))
    }

    /// Whom the shown templates are published for.
    pub fn draw_scope<V: Starts>(view: &V, cx: &mut Context<V>) -> Div {
        let this = &view.start().published;
        let of = |scope: &str| this.templates.iter().any(|one| scope_of(one) == scope);
        let there = SCOPES.into_iter().filter(|scope| of(scope));
        let there = there.map(|scope| {
            let text = cx.text(&format!("ui.start.scope.{scope}"));
            (Some(scope.to_owned()), text)
        });
        let all = (None, cx.text("ui.start.allScopes"));
        let choices = std::iter::once(all).chain(there).collect();
        let view = cx.entity();
        choice_button("scope", &this.scope, choices, move |scope, _, cx| {
            view.update(cx, |view, cx| {
                let start = view.start_mut();
                (start.published.scope, start.kind) = (scope, None);
                cx.notify();
            });
        })
    }

    /// The kinds of the templates for those people, as they come.
    pub fn kinds(&self, cx: &App) -> Vec<(String, SharedString)> {
        let mut kinds: Vec<(String, SharedString)> = vec![];
        for template in self.scoped() {
            let id = kind_of(template);
            if !kinds.iter().any(|(one, _)| *one == id) {
                kinds.push((id, about(template, cx)));
            }
        }
        kinds
    }

    /// Their cards, at most `most`. `words` and `kind` are what is looked for in the gallery.
    pub fn draw<V: Starts>(
        view: &V,
        (words, kind): (&str, Option<&str>),
        most: usize,
        frame: (f32, f32),
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Vec<AnyElement> {
        let all = view.start().published.scoped();
        let shown: Vec<_> = all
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
            .map(|template| Self::draw_card(view, template, frame, window, cx))
            .collect()
    }

    fn draw_card<V: Starts>(
        view: &V,
        template: Template,
        frame: (f32, f32),
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let start = view.start();
        if !start.published.asked.contains(&key(&template)) {
            let asked = template.clone();
            cx.defer_in(window, move |view, _, cx| {
                if view.start_mut().published.asked.insert(key(&asked)) {
                    Self::read_picture(asked, WAITS.0, cx);
                }
            });
        }
        let says = (template.title.clone().into(), about(&template, cx));
        let known = start.published.pictures.get(&key(&template));
        let sheet = kept(known, frame, window, cx)
            .unwrap_or_else(|| view.unseen(&template.preview, frame, cx));
        let title = template.title.clone();
        let look = start.whole.then(|| {
            let of = template.clone();
            let look = cx.listener(move |view, _, window, cx| Self::look_at(view, &of, window, cx));
            over_card(&template.id, eye(&template.id, &title, cx).on_click(look))
        });
        let card = card(template.id.clone(), sheet, says, frame, cx).children(look);
        start
            .offers(card, cx, move |view, window, cx| {
                Self::make(view, &template.id, window, cx);
            })
            .named(format!("template {title}"))
            .into_any_element()
    }
    /// Asks for the picture of a template, and again as long as the workspace is making it and the templates are shown.
    fn read_picture<V: Starts>(template: Template, wait: u64, cx: &mut Context<V>) {
        let input = TemplateOrgCoverInput {
            id: template.id.clone(),
            version: template.version,
            managed_only: None,
        };
        cx.call::<TemplateOrgCover>(input, move |view, answer, cx| {
            let Ok(answer) = answer else {
                return;
            };
            match (answer.state.as_str(), answer.image) {
                ("ready", Some(image)) => {
                    let pictures = &mut view.start_mut().published.pictures;
                    pictures.insert(key(&template), image.into());
                    cx.notify();
                }
                ("queued", _) => {
                    cx.spawn(async move |view, cx| {
                        let timer = cx.background_executor().timer(Duration::from_secs(wait));
                        timer.await;
                        let _ = view.update(cx, |view, cx| {
                            let this = &mut view.start_mut().published;
                            if this.shown {
                                Self::read_picture(template, (wait * 2).min(WAITS.1), cx);
                            } else {
                                this.asked.remove(&key(&template));
                            }
                        });
                    })
                    .detach();
                }
                _ => {}
            }
        });
    }

    fn look_at<V: Starts>(view: &V, template: &Template, window: &mut Window, cx: &mut Context<V>) {
        let more = [&template.preview, &template.description];
        let more = more.into_iter().filter(|text| !text.trim().is_empty());
        let (frame, of) = (view.look(window), template.clone());
        let shown = Shown {
            name: template.title.clone().into(),
            about: about(template, cx),
            more: more.map(|text| text.clone().into()).collect(),
            frame,
            refused: view.start().refusal().is_some(),
        };
        let (drawn, maker, id) = (cx.entity(), cx.entity(), template.id.clone());
        shown.show(
            move |window, cx| {
                let pictures = &drawn.read(cx).start().published.pictures;
                let known = pictures.get(&key(&of)).cloned();
                let sheet = kept(known.as_ref(), frame, window, cx);
                sheet.unwrap_or_else(|| drawn.read(cx).unseen(&of.preview, frame, cx))
            },
            move |window, cx| {
                maker.update(cx, |view, cx| Self::make(view, &id, window, cx));
            },
            window,
            cx,
        );
    }

    /// Makes a file of a published template and opens its editor.
    fn make<V: Starts>(view: &mut V, id: &str, window: &mut Window, cx: &mut Context<V>) {
        let input = TemplateOrgUseInput {
            id: id.to_owned(),
            ..Default::default()
        };
        Start::begin(view, window, cx, move |api| {
            let file = api.call::<TemplateOrgUse>(&input)?;
            Ok((file.id, file.name))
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
        let mut all = Published {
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
