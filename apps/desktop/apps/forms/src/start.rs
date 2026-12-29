//! Starting a form: from nothing, from a template, from the fields of a table, or from a description.

use crate::{
    Forms,
    cover::{self, Asked, Cover},
    draft,
    soft::soft,
};
use gpui::{
    AnyElement, App, Context, Div, Hsla, SharedString, Window, div, hsla, prelude::*, px, rgb,
};
use gpui_component::button::ButtonVariants;
use ows_api::forms::{
    FormCreate, FormCreateInput, TemplatesList, TemplatesListInput, TemplatesListOutput,
};
use ows_ui::{
    Calls, Named, Route, Sides, Words,
    checkbox::Checkbox,
    parts::{Worded, button, column, input, quiet, row, symbol, toast_problem},
    pieces::star,
    start::{
        GAP, Grid, NAMES, Shown, card, eye, high, is_hidden, kind_of, kinds, lines, new_mark,
        over_card, pills,
    },
};
use serde_json::Value;

/// The head over the templates, and from which width on it is one line.
const HEAD: f32 = 40.;
const ROOMY: f32 = 960.;
/// How wide the picture of a template is where it is looked at.
const LOOK: f32 = 422.;

/// What the gallery shows of a template.
pub struct Template {
    pub id: String,
    pub name: String,
    pub category: String,
    pub count: usize,
    pub cover: Cover,
}

impl Template {
    fn named(&self, cx: &App) -> SharedString {
        called(&self.id, &self.name, cx)
    }

    pub fn read(cx: &mut Context<Forms>) {
        cx.read::<TemplatesList>("", TemplatesListInput {}, |this, answer, cx| {
            if let Ok(TemplatesListOutput { templates }) = answer {
                let known = templates.iter().filter_map(|one| Self::of(one, cx));
                this.templates = known.collect();
                cx.notify();
            }
        });
    }

    fn of(template: &Value, cx: &App) -> Option<Self> {
        let text = |at: &str| template.pointer(at)?.as_str().map(str::to_owned);
        let questions = template["questions"].as_array()?;
        let (id, name) = (text("/id")?, text("/name")?);
        let asks = questions.iter().take(2);
        let asks = asks.filter_map(|one| Asked::of(one, |part, words| said(&id, part, words, cx)));
        Some(Self {
            category: text("/category")?,
            count: questions.len(),
            cover: Cover {
                title: called(&id, &name, cx),
                accent: color(text("/theme/accentColor")).unwrap_or(hsla(0.75, 0.42, 0.46, 1.)),
                ground: color(text("/theme/backgroundColor")).unwrap_or(hsla(0.75, 0.3, 0.96, 1.)),
                picture: text("/theme/headerArtwork").and_then(|name| cover::picture(&name)),
                asks: asks.collect(),
            },
            name,
            id,
        })
    }
}

/// `#7440ad` as a color.
pub fn color(text: Option<String>) -> Option<Hsla> {
    let digits = text?.strip_prefix('#')?.to_owned();
    let whole = (digits.len() == 6).then(|| u32::from_str_radix(&digits, 16).ok())??;
    Some(rgb(whole).into())
}

impl Forms {
    /// Makes a form and opens it in the builder.
    pub(crate) fn make(
        &mut self,
        input: FormCreateInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.making {
            return;
        }
        self.making = true;
        cx.call_in::<FormCreate>(window, input, |this, answer, window, cx| {
            this.making = false;
            match answer {
                Ok(form) => ows_ui::open(Route::of(["forms", &form.id]), window, cx),
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
        });
    }

    /// The templates of the first page, or those of the gallery that are looked for.
    fn offered(&self, cx: &App) -> Vec<&Template> {
        let kinds = self.kinds(cx);
        // A kind that is gone shows them all again.
        let chosen = self.kind.as_ref().filter(|_| self.whole_gallery);
        let chosen = chosen.filter(|id| kinds.iter().any(|(one, _)| one == *id));
        let words = match self.whole_gallery {
            true => self.seek.read(cx).value().trim().to_lowercase(),
            false => String::new(),
        };
        let shown = |template: &&Template| {
            let id = self.kind_of(template);
            let name = kinds.iter().find(|(one, _)| *one == id);
            let name = name
                .map(|(_, name)| name.to_lowercase())
                .unwrap_or_default();
            !is_hidden(&self.gallery, &template.id)
                && chosen.is_none_or(|chosen| *chosen == id)
                && (template.named(cx).to_lowercase().contains(&words) || name.contains(&words))
        };
        self.templates.iter().filter(shown).collect()
    }
    fn kind_of(&self, template: &Template) -> String {
        kind_of(&self.gallery, &template.id, &template.category)
    }
    /// The kinds the shown templates are of, in the order of the page.
    fn kinds(&self, cx: &App) -> Vec<(String, SharedString)> {
        let all = self.templates.iter();
        let all = all.map(|one| (one.id.as_str(), one.category.as_str()));
        kinds(&self.gallery, all, cx)
    }

    /// The height of what [`Self::draw_start`] draws, for the list it stands in.
    pub(crate) fn start_height(&self, width: f32, cx: &App) -> f32 {
        let grid = Grid::of(width);
        let head = match self.drafts && width < ROOMY {
            true => HEAD * 2. + 8.,
            false => HEAD,
        };
        let line = high(grid.tile) + NAMES;
        if !self.whole_gallery {
            return 16. + head + 12. + line + 12.;
        }
        let cards = self.offered(cx).len() + usize::from(self.shows_blank(cx));
        let cards = match cards {
            0 => 36.,
            cards => {
                let lines = cards.div_ceil(grid.tiles) as f32;
                lines * (line + GAP) - GAP
            }
        };
        16. + head + 12. + 36. + 12. + cards + 24.
    }
    /// A blank form is no template that could be looked for.
    fn shows_blank(&self, cx: &App) -> bool {
        !self.whole_gallery || self.kind.is_none() && self.seek.read(cx).value().trim().is_empty()
    }

    /// A blank form and the first templates, over the person's own forms, or the whole gallery.
    pub(crate) fn draw_start(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let grid = Grid::of(width);
        let offered = self.offered(cx);
        let blank = self.shows_blank(cx);
        let most = match self.whole_gallery {
            true => usize::MAX,
            false => grid.tiles - 1,
        };
        let mut cards: Vec<_> = blank
            .then(|| self.draw_blank(grid.tile, cx))
            .into_iter()
            .collect();
        let shown = offered.into_iter().take(most);
        cards.extend(shown.map(|template| self.draw_template(template, grid.tile, cx)));
        let none = cards.is_empty().then(|| {
            quiet(cx.text("ui.start.noMatches"), cx)
                .h(px(36.))
                .relative()
                .named("no-templates")
        });
        column()
            .w_full()
            .h(px(self.start_height(width, cx)))
            .pt(px(16.))
            .gap(px(12.))
            .child(self.draw_start_head(width, cx))
            .children(self.whole_gallery.then(|| self.draw_filters(cx)))
            .child(lines(grid.tiles, cards))
            .children(none)
    }

    fn draw_start_head(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let title = div()
            .flex_none()
            .text_size(px(16.))
            .font_weight(ows_ui::MEDIUM)
            .says(cx.text("forms.startNew"));
        let table = soft(button("from-table"), cx)
            .rounded_full()
            .child(ows_ui::kind::mark("base", 18., cx))
            .worded(cx.text("forms.fromTable"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.ask_for_table(None, None, window, cx);
            }))
            .named("from-table");
        let icon = match self.whole_gallery {
            true => "unfold_less",
            false => "unfold_more",
        };
        let gallery = (!self.templates.is_empty()).then(|| {
            soft(button("gallery"), cx)
                .worded(cx.text("ui.start.gallery"))
                .child(symbol(icon).size(px(18.)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.whole_gallery = !this.whole_gallery;
                    cx.notify();
                }))
                .named("gallery")
        });
        let front = row().h(px(HEAD)).w_full().gap(px(16.)).child(title);
        let end = |line: Div| line.children(gallery.map(|gallery| div().ms_auto().child(gallery)));
        if !self.drafts {
            return end(front.child(table));
        }
        if width < ROOMY {
            let first = end(front.child(table));
            return column()
                .gap(px(8.))
                .child(first)
                .child(self.draw_describe(cx));
        }
        let describe = div()
            .flex_1()
            .min_w_0()
            .max_w(px(640.))
            .child(self.draw_describe(cx));
        end(front.child(table).child(describe))
    }
    /// What the form is to be, for a model that drafts it.
    fn draw_describe(&self, cx: &mut Context<Self>) -> Div {
        let label = cx.text("forms.home.aiPromptPlaceholder");
        let field = soft(input(&self.describe, cx), cx)
            .aria_label(label)
            .rounded_full()
            .px(px(16.));
        let quiz = Checkbox::new("describe-quiz")
            .label(cx.text("forms.quiz"))
            .checked(self.quiz)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.quiz = *on;
                cx.notify();
            }));
        let draft = button("draft")
            .primary()
            .rounded_full()
            .px(px(16.))
            .child(star(16.))
            .worded(cx.text("forms.draftWithAi"))
            .on_click(cx.listener(|this, _, window, cx| this.draft(window, cx)))
            .named("draft");
        row()
            .w_full()
            .h(px(HEAD))
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(field)
                    .named("describe"),
            )
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(quiz)
                    .named("describe-quiz"),
            )
            .child(draft)
    }
    /// Opens the dialog with what is written, and hears what becomes of it there.
    pub(crate) fn draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.describe.read(cx).value().trim().to_owned();
        let view = cx.entity();
        let told = move |words: &str, quiz: bool, window: &mut Window, cx: &mut App| {
            let words = words.replace('\n', " ");
            view.update(cx, |this, cx| {
                this.quiz = quiz;
                let describe = this.describe.clone();
                describe.update(cx, |describe, cx| describe.set_value(words, window, cx));
                cx.notify();
            });
        };
        draft::ask(&words, self.quiz, told, window, cx);
    }

    /// The words that are looked for among the templates, and their kinds.
    fn draw_filters(&self, cx: &mut Context<Self>) -> Div {
        let label = cx.text("ui.start.search");
        let seek = soft(input(&self.seek, cx), cx).aria_label(label);
        let kinds = self.kinds(cx);
        let chosen = self.kind.clone();
        let chosen = chosen.filter(|id| kinds.iter().any(|(one, _)| one == id));
        let pills = pills(kinds, &chosen, |this: &mut Self, kind| this.kind = kind, cx);
        row()
            .h(px(36.))
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(290.))
                    .child(seek)
                    .named("seek"),
            )
            .child(
                div()
                    .id("kinds")
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .child(row().in_order().gap(px(8.)).children(pills)),
            )
    }
    /// A template as it is, before a form is made of it.
    fn look_at(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = self.templates.iter().find(|one| one.id == id) else {
            return;
        };
        let shown = Shown {
            name: template.named(cx),
            about: self.about_template(template, cx),
            more: vec![],
            frame: (LOOK, high(LOOK)),
            refused: false,
        };
        let (drawn, maker) = (cx.entity(), cx.entity());
        let (input, id) = (template.makes(cx), id.to_owned());
        shown.show(
            move |_, cx| {
                let all = &drawn.read(cx).templates;
                let shown = all.iter().find(|one| one.id == id);
                div().children(shown.map(|one| one.cover.draw(LOOK - 2.)))
            },
            move |window, cx| {
                maker.update(cx, |this, cx| this.make(input.clone(), window, cx));
            },
            window,
            cx,
        );
    }

    pub(crate) fn make_blank(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = FormCreateInput {
            title: cx.text("forms.untitled").to_string(),
            ..Default::default()
        };
        self.make(input, window, cx);
    }

    fn draw_blank(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text("forms.blank");
        let sheet = column()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .child(new_mark(56.));
        // The whole gallery says nothing under it, as on the page.
        let about = (!self.whole_gallery).then(|| cx.text("forms.blankLead"));
        let about = about.unwrap_or_default();
        card("blank", sheet, (title, about), (width, high(width)), cx)
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
            .named("template blank")
            .into_any_element()
    }

    /// What kind of template it is, and how much it asks.
    fn about_template(&self, template: &Template, cx: &App) -> SharedString {
        let id = self.kind_of(template);
        let kinds = self.kinds(cx);
        let kind = kinds.into_iter().find(|(one, _)| *one == id);
        let kind = kind.map(|(_, name)| name).unwrap_or_default();
        let parts = &[
            ("category", kind.as_ref().into()),
            ("count", template.count.into()),
        ];
        cx.text_with("forms.templateAbout", parts)
    }
    fn draw_template(&self, template: &Template, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let input = template.makes(cx);
        let about = self.about_template(template, cx);
        let sheet = template.cover.draw(width - 2.).rounded(px(7.));
        let name = template.named(cx);
        let look = self.whole_gallery.then(|| {
            let id = template.id.clone();
            let look = cx.listener({
                let id = id.clone();
                move |this, _, window, cx| this.look_at(&id, window, cx)
            });
            over_card(&id, eye(&id, &name, cx).on_click(look))
        });
        card(
            template.id.clone(),
            sheet,
            (name, about),
            (width, high(width)),
            cx,
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.make(input.clone(), window, cx);
        }))
        .children(look)
        .named(format!("template {}", template.id))
        .into_any_element()
    }
}
impl Template {
    fn makes(&self, cx: &App) -> FormCreateInput {
        FormCreateInput {
            title: self.named(cx).to_string(),
            template_id: Some(self.id.clone()),
            ..Default::default()
        }
    }
}

/// What a template is called in the person's language.
pub(crate) fn called(id: &str, name: &str, cx: &App) -> SharedString {
    said(id, "name", name, cx)
}
/// A part of a template in the person's language. What this client does not know is said as the workspace says it.
fn said(id: &str, part: &str, words: &str, cx: &App) -> SharedString {
    let id = format!("forms.template.form.{id}.{part}");
    match cx.language().has(&id) {
        true => cx.text(&id),
        false => words.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_gives_its_colors() {
        assert_eq!(color(Some("#ffffff".into())), Some(gpui::white()));
        assert_eq!(color(Some("teal".into())), None);
        assert_eq!(color(None), None);
    }

    #[test]
    fn every_template_has_its_name_in_both_languages() {
        for texts in [
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
        ] {
            let texts: Value = serde_json::from_str(texts).unwrap();
            for id in crate::cover::names() {
                let id = format!("forms.template.form.{id}.name");
                assert!(texts[&id].is_string(), "{id}");
            }
        }
    }
}
