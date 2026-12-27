//! Starting a form: from nothing, from a template, from the fields of a table, or from a description.

use crate::{
    Forms,
    cover::{self, Asked, Cover},
    draft,
    soft::soft,
};
use gpui::{
    AnyElement, App, Context, Div, Hsla, PathBuilder, SharedString, Stateful, Window, canvas, div,
    hsla, point, prelude::*, px, rgb,
};
use gpui_component::{WindowExt, button::ButtonVariants, checkbox::Checkbox};
use ows_api::{
    forms::{FormCreate, FormCreateInput, TemplatesList, TemplatesListInput, TemplatesListOutput},
    office::{TemplateBuiltinGalleryOutput, template_builtin_gallery::Category},
};
use ows_ui::{
    Calls, Named, Paints, Route, Words,
    parts::{
        Worded, button, column, framed, icon_button, input, lifted, quiet, row, symbol,
        toast_problem,
    },
    pieces::{pill, star},
};
use serde_json::Value;

/// The head over the templates, and from which width on it is one line.
const HEAD: f32 = 40.;
const ROOMY: f32 = 960.;
/// What stands under the picture of a template.
const NAMES: f32 = 46.;

/// The space between what stands beside each other.
pub const GAP: f32 = 16.;
/// The least room a template needs, and a card of a form, and the most that is good for a card.
const TILE: f32 = 140.;
const CARD: f32 = 226.;
const WIDEST: f32 = 360.;

/// How the page is divided. Each card takes the room of two templates, so that both stand on the same lines. Where that
/// would be too much for one, as many cards as fit share the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub tiles: usize,
    pub tile: f32,
    pub cards: usize,
    pub card: f32,
}
impl Grid {
    pub fn of(width: f32) -> Self {
        let fit = |least: f32| (((width + GAP) / (least + GAP)) as usize).max(1);
        // Half pixels are what a screen can draw: the last one ends where the last one of the other line does.
        let wide =
            |many: usize| ((width - GAP * (many - 1) as f32) * 2. / many as f32).floor() / 2.;
        let tiles = fit(TILE).clamp(2, 8);
        let tile = wide(tiles);
        let pair = tile * 2. + GAP;
        let (cards, card) = if tiles.is_multiple_of(2) && pair <= WIDEST {
            (tiles / 2, pair)
        } else {
            let cards = fit(CARD);
            (cards, wide(cards))
        };
        Self {
            tiles,
            tile,
            cards,
            card,
        }
    }
}
/// How high a frame of this width is. All pictures are four to three and are shown whole, inside a line of one pixel.
pub fn high(width: f32) -> f32 {
    (width - 2.) * 0.75 + 2.
}
/// Templates one beside the other, and the next ones under them.
fn lines(tiles: usize, mut cards: Vec<AnyElement>) -> Div {
    let mut lines = column().gap(px(GAP));
    while !cards.is_empty() {
        let rest = cards.split_off(tiles.min(cards.len()));
        lines = lines.child(row().items_start().gap(px(GAP)).children(cards));
        cards = rest;
    }
    lines
}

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
        let own = |template: &Template| kind_of(&self.gallery, template);
        // A kind that is gone shows them all again.
        let chosen = self.kind.as_ref().filter(|_| self.whole_gallery);
        let chosen = chosen.filter(|id| kinds.iter().any(|(one, _)| one == *id));
        let words = match self.whole_gallery {
            true => self.seek.read(cx).value().trim().to_lowercase(),
            false => String::new(),
        };
        let shown = |template: &&Template| {
            let id = own(template);
            let name = kinds.iter().find(|(one, _)| *one == id);
            let name = name
                .map(|(_, name)| name.to_lowercase())
                .unwrap_or_default();
            !self.gallery.hidden.contains(&template.id)
                && chosen.is_none_or(|chosen| *chosen == id)
                && (template.named(cx).to_lowercase().contains(&words) || name.contains(&words))
        };
        self.templates.iter().filter(shown).collect()
    }
    /// The kinds the shown templates are of, in the order of the page: the administrators' where they say it, and
    /// otherwise as the kinds come in the list.
    fn kinds(&self, cx: &App) -> Vec<(String, SharedString)> {
        let usual = |name: &str| cx.text(&format!("forms.category.{name}"));
        let mut usuals: Vec<&str> = vec![];
        for template in &self.templates {
            if !usuals.contains(&template.category.as_str()) {
                usuals.push(&template.category);
            }
        }
        let shown = self.templates.iter();
        let shown: Vec<_> = shown
            .filter(|one| !self.gallery.hidden.contains(&one.id))
            .collect();
        let mut kinds: Vec<(i64, String, SharedString)> = vec![];
        for template in &shown {
            let id = kind_of(&self.gallery, template);
            if kinds.iter().any(|(_, own, _)| *own == id) {
                continue;
            }
            let group = self.gallery.categories.iter().find(|one| one.id == id);
            let (place, name) = match group {
                Some(group) => (group.position.unwrap_or(100), named(group, cx)),
                None => {
                    let at = usuals.iter().position(|one| *one == template.category);
                    let place = 1000 + at.unwrap_or_default() as i64 * 10;
                    (place, usual(&template.category))
                }
            };
            kinds.push((place, id, name));
        }
        kinds.sort_by_key(|(place, ..)| *place);
        kinds.into_iter().map(|(_, id, name)| (id, name)).collect()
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
            quiet(cx.text("forms.templates.noMatches"), cx)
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
            .child(cx.text("forms.startNew"));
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
                .worded(cx.text("forms.templateGallery"))
                .child(symbol(icon).size(px(18.)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.whole_gallery = !this.whole_gallery;
                    cx.notify();
                }))
                .named("gallery")
        });
        let front = row().h(px(HEAD)).w_full().gap(px(16.)).child(title);
        let end = |line: Div| line.children(gallery.map(|gallery| div().ml_auto().child(gallery)));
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
        let label = cx.text("forms.templates.search");
        let seek = soft(input(&self.seek, cx), cx).aria_label(label);
        let kinds = self.kinds(cx);
        let chosen = self.kind.clone();
        let chosen = chosen.filter(|id| kinds.iter().any(|(one, _)| one == id));
        let all = (None, cx.text("forms.templates.allTypes"));
        let kinds = kinds.into_iter().map(|(id, name)| (Some(id), name));
        let pills = std::iter::once(all).chain(kinds).map(|(id, name)| {
            let own = id.clone();
            let key = id.as_deref().unwrap_or("all");
            let key = key.trim_start_matches(USUAL).to_owned();
            pill(SharedString::from(format!("kind {key}")), chosen == id, cx)
                .label(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kind = own.clone();
                    cx.notify();
                }))
                .named(format!("kind {key}"))
        });
        let pills: Vec<_> = pills.collect();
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
                    .child(row().gap(px(8.)).children(pills)),
            )
    }
    /// A template as it is, before a form is made of it.
    fn look_at(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = self.templates.iter().find(|one| one.id == id) else {
            return;
        };
        let (about, view) = (self.about_template(template, cx), cx.entity());
        let (title, input, id) = (template.named(cx), template.makes(cx), id.to_owned());
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = view.read(cx);
            let shown = of.templates.iter().find(|one| one.id == id);
            let sheet = shown.map(|one| one.cover.draw(420.));
            let sheet = div()
                .mx_auto()
                .w(px(422.))
                .h(px(high(422.)))
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(cx.paint().outline_variant)
                .children(sheet);
            let close = button("cancel")
                .ghost()
                .label(cx.text("forms.action.close"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            let (maker, input) = (view.clone(), input.clone());
            let make = button("confirm")
                .primary()
                .label(cx.text("forms.templates.use"))
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    maker.update(cx, |this, cx| this.make(input.clone(), window, cx));
                });
            framed(dialog, title.clone(), 620.)
                .child(
                    column()
                        .gap(px(16.))
                        .child(quiet(about.clone(), cx))
                        .child(sheet)
                        .named("template-look"),
                )
                .footer(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .justify_end()
                        .child(div().relative().child(close).named("cancel"))
                        .child(div().relative().child(make).named("confirm")),
                )
        });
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
            .child(new_mark(56.));
        // The whole gallery says nothing under it, as on the page.
        let about = (!self.whole_gallery).then(|| cx.text("forms.blankLead"));
        let about = about.unwrap_or_default();
        card("blank", sheet, (title, about), width, cx)
            .on_click(cx.listener(|this, _, window, cx| this.make_blank(window, cx)))
            .named("template blank")
            .into_any_element()
    }

    /// What kind of template it is, and how much it asks.
    fn about_template(&self, template: &Template, cx: &App) -> SharedString {
        let id = kind_of(&self.gallery, template);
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
        let sheet = template.cover.draw(width - 2.);
        let name = template.named(cx);
        let look = self.whole_gallery.then(|| {
            let words = &[("name", name.as_ref().into())];
            let label = cx.text_with("forms.templates.preview", words);
            let id = template.id.clone();
            let look = soft(
                icon_button(
                    SharedString::from(format!("look {id}")),
                    "visibility",
                    label,
                ),
                cx,
            )
            .size(px(32.))
            .border_1()
            .bg(cx.paint().surface)
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, window, cx| this.look_at(&id, window, cx)
            }));
            div()
                .absolute()
                .top(px(6.))
                .right(px(6.))
                .occlude()
                .opacity(0.)
                .group_hover("template", |look| look.opacity(1.))
                .child(look)
                .named(format!("look {id}"))
        });
        card(&template.id, sheet, (name, about), width, cx)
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

/// Before the name of a kind that no administrator made.
const USUAL: &str = "default:";
/// The kind of a template: the group administrators put it in, or its own.
fn kind_of(gallery: &TemplateBuiltinGalleryOutput, template: &Template) -> String {
    // The last group that names it has it, as on the page.
    let mut groups = gallery.categories.iter().rev();
    let group = groups.find(|group| group.starter_ids.contains(&template.id));
    match group {
        Some(group) => group.id.clone(),
        None => format!("{USUAL}{}", template.category),
    }
}
/// What a group is called: a kind of the product in the reader's language, with whose it is.
fn named(group: &Category, cx: &App) -> SharedString {
    let name = match &group.default_category {
        Some(usual) if *usual == group.name => cx.text(&format!("forms.category.{usual}")),
        _ => group.name.clone().into(),
    };
    let whose = match &group.department_name {
        Some(department) => department.clone().into(),
        None => cx.text(match group.scope.as_str() {
            "deployment" => "forms.templates.scope.deployment",
            "department" => "forms.templates.scope.department",
            _ => "forms.templates.scope.organization",
        }),
    };
    format!("{name} \u{b7} {whose}").into()
}

/// The sign of what is new, in the colors of the workspace: `NewMark` of the page.
fn new_mark(size: f32) -> gpui::Canvas<()> {
    let parts: [(u32, &[(f32, f32)]); 4] = [
        (
            0xfd8b3f,
            &[(0., 23.5), (24., 23.5), (24., 32.5), (0., 32.5)],
        ),
        (
            0x02b6ca,
            &[(23.5, 32.), (32.5, 32.), (32.5, 56.), (23.5, 56.)],
        ),
        (
            0x5c99ff,
            &[(23.5, 23.5), (56., 23.5), (56., 32.5), (23.5, 32.5)],
        ),
        (
            0xb37af6,
            &[(23.5, 0.), (32.5, 0.), (32.5, 23.5), (23.5, 32.5)],
        ),
    ];
    canvas(
        |_, _, _| (),
        move |place, (), window, _| {
            for (color, corners) in parts {
                let at = |(x, y): (f32, f32)| {
                    let one = size / 56.;
                    place.origin + point(px(x * one), px(y * one))
                };
                let mut path = PathBuilder::fill();
                path.move_to(at(corners[0]));
                for corner in &corners[1..] {
                    path.line_to(at(*corner));
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
        },
    )
    .size(px(size))
}

/// A picture with its name under it, on the ground of the page.
fn card(
    id: &str,
    sheet: Div,
    (name, about): (SharedString, SharedString),
    width: f32,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    column()
        .id(SharedString::from(id.to_owned()))
        .role(gpui::Role::Button)
        .aria_label(name.clone())
        .tab_index(0)
        .group("template")
        .relative()
        .flex_none()
        .w(px(width))
        .cursor_pointer()
        .child(
            div()
                .h(px(high(width)))
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(paint.card_outline)
                .bg(paint.card)
                .group_hover("template", |sheet| {
                    sheet.border_color(paint.primary).shadow(lifted())
                })
                .child(sheet.rounded(px(7.))),
        )
        .child(
            column()
                .h(px(NAMES))
                .pt(px(6.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(ows_ui::MEDIUM)
                        .child(ows_ui::cut::cut(name)),
                )
                .child(quiet(about, cx).truncate()),
        )
        .focus_visible(|card| card.rounded(px(8.)).bg(paint.state_hover))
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

    #[test]
    fn cards_stand_on_the_lines_of_the_templates() {
        let grid = Grid::of(1074.);
        assert_eq!((grid.tiles, grid.cards), (6, 3));
        assert_eq!(grid.card, grid.tile * 2. + GAP);
        // Two templates of a narrow window would be too much for one card.
        let narrow = Grid::of(785.);
        assert_eq!((narrow.tiles, narrow.cards), (5, 3));
        assert_eq!((Grid::of(700.).tiles, Grid::of(700.).cards), (4, 2));
        assert_eq!((Grid::of(400.).tiles, Grid::of(60.).cards), (2, 1));
    }
}
