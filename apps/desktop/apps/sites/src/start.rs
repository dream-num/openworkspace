//! Starting a site: from nothing or from a template, with the pictures the page shows of them.

use crate::Sites;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Image, ImageFormat, IntoElement, ObjectFit,
    PathBuilder, Role, SharedString, Stateful, Window, canvas, div, img, point, prelude::*, px,
    rgb,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_api::{
    drive::PolicyCreationGet,
    office::{TemplateBuiltinGalleryOutput, template_builtin_gallery::Category},
};
use ows_ui::{
    Calls, Named, Paints, Route, Words, Workspace,
    parts::{
        Waits, Worded, button, column, framed, icon_button, input, lifted, quiet, row,
        small_button, symbol, toast_problem,
    },
    pieces::pill,
    tip::Tip,
};
use serde_json::{Value, json};
use std::{
    rc::Rc,
    sync::{Arc, LazyLock},
};

/// The space between what stands beside each other.
pub const GAP: f32 = 16.;
/// The least room a template needs, and a card of a site, and the most that is good for a card.
const TILE: f32 = 140.;
const CARD: f32 = 226.;
const WIDEST: f32 = 360.;

/// The width of a template's picture where it is looked at.
const LOOK: f32 = 572.;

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
    /// The height of what stands over the sites, until it was drawn and is known.
    pub fn strip(&self) -> f32 {
        16. + 28. + 12. + high(self.tile) + 46. + 12. + 1.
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

/// A template's id, its category and its picture. The names and what is said of them are the client's texts.
macro_rules! templates {
    ($($id:literal $category:literal),* $(,)?) => {
        [$(($id, $category, include_bytes!(concat!(
            "../../../../../modules/sites/client/covers/", $id, ".webp"
        )).as_slice())),*]
    };
}
type Template = (&'static str, &'static str, Arc<Image>);
static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(|| {
    let all = templates![
        "growth" "reports",
        "revenue" "reports",
        "studio" "business",
        "folio" "portfolio",
        "hub" "team",
        "services" "team",
        "negative" "portfolio",
        "lightbox" "portfolio",
        "type" "personal",
        "cinema" "portfolio",
        "projects" "portfolio",
        "advisor" "business",
        "tower" "business",
        "mood" "portfolio",
        "crimson" "portfolio",
        "puppet" "portfolio",
        "valley" "products",
        "blueprint" "products",
        "citrus" "team",
        "launch" "products",
    ];
    all.into_iter()
        .map(|(id, category, picture)| {
            let picture = Image::from_bytes(ImageFormat::Webp, picture.to_vec());
            (id, category, Arc::new(picture))
        })
        .collect()
});

impl Sites {
    /// Makes a site and opens its editor, which begins it with the template. The file remembers which one that was.
    fn make(
        &mut self,
        template: Option<&'static str>,
        name: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.making {
            return;
        }
        self.making = true;
        let mut input = json!({ "kind": "site", "name": name.as_ref(), "parentId": null });
        if let Some(template) = template {
            input["templateId"] = template.into();
        }
        cx.work_in(
            window,
            move |api| api.post::<Value>("/workspace-api/files", &input),
            move |this, answer, window, cx| {
                this.making = false;
                match answer {
                    Ok(site) => {
                        let id = site["id"].as_str().unwrap_or_default();
                        Workspace::expect_file(id, &name, "site", cx);
                        ows_ui::open(Route::of(["file", id]), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
                this.read(cx);
            },
        );
    }

    pub(crate) fn make_blank(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.make(None, cx.text("sites.untitled"), window, cx);
    }

    /// A blank site and the first templates, over the person's own sites. In the gallery there are all that are looked
    /// for.
    pub(crate) fn draw_start(
        &self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (grid, paint) = (Grid::of(width), cx.paint());
        let (whole, own) = (self.whole_gallery, self.organization.shown);
        let words = match whole {
            true => self.seek.read(cx).value().trim().to_lowercase(),
            false => String::new(),
        };
        let kind = self.chosen_kind(cx);
        let most = if whole { usize::MAX } else { grid.tiles };
        let cards = if own {
            let sought = (words.as_str(), kind.as_deref());
            self.draw_organization(sought, most, grid.tile, window, cx)
        } else {
            let blank = kind.is_none() && words.is_empty();
            let mut cards: Vec<_> = blank
                .then(|| self.draw_blank(grid.tile, cx))
                .into_iter()
                .collect();
            let rest = self.offered(&words, kind.as_deref(), cx).into_iter();
            for template in rest.take(most.saturating_sub(cards.len())) {
                cards.push(self.draw_template(template, grid.tile, cx));
            }
            cards
        };
        let none = cards
            .is_empty()
            .then(|| quiet(cx.text("sites.templates.noMatches"), cx).named("no-templates"));
        let note = self.refusal.clone().map(|reason| {
            div()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .child(reason)
                .named("no-creation")
        });
        column()
            .relative()
            .flex_none()
            .w_full()
            .px(px(crate::home::EDGE))
            .pt(px(16.))
            .pb(px(12.))
            .gap(px(12.))
            .bg(paint.surface_tonal)
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(self.draw_start_head(cx))
            .children(note)
            .children(whole.then(|| self.draw_filters(cx).pb(px(4.))))
            .children(none)
            .child(lines(grid.tiles, cards))
    }

    /// The kind that is chosen in the gallery. One that is gone shows them all again.
    fn chosen_kind(&self, cx: &App) -> Option<String> {
        let chosen = self.kind.clone().filter(|_| self.whole_gallery)?;
        let kinds = self.shown_kinds(cx);
        kinds
            .iter()
            .any(|(one, _)| *one == chosen)
            .then_some(chosen)
    }
    fn shown_kinds(&self, cx: &App) -> Vec<(String, SharedString)> {
        match self.organization.shown {
            true => self.kinds_of_organization(cx),
            false => self.kinds(cx),
        }
    }

    /// The templates that administrators left, of a kind and with these words where they are given.
    fn offered(&self, words: &str, chosen: Option<&str>, cx: &App) -> Vec<&'static Template> {
        let kinds = self.kinds(cx);
        let shown = |template: &&Template| {
            let id = kind_of(&self.gallery, template);
            let kind = kinds.iter().find(|(one, _)| *one == id);
            let kind = kind.map(|(_, name)| name.clone()).unwrap_or_default();
            let says = said_of(template.0, cx);
            !self.gallery.hidden.iter().any(|one| one == template.0)
                && chosen.is_none_or(|chosen| chosen == id)
                && [says.0, says.1, kind]
                    .iter()
                    .any(|text| text.to_lowercase().contains(words))
        };
        TEMPLATES.iter().filter(shown).collect()
    }
    /// The kinds of the shown templates, in the order of the page: where administrators put theirs, and the usual ones
    /// as they come.
    fn kinds(&self, cx: &App) -> Vec<(String, SharedString)> {
        let mut usual: Vec<&str> = vec![];
        for (_, category, _) in TEMPLATES.iter() {
            if !usual.contains(category) {
                usual.push(category);
            }
        }
        let mut kinds: Vec<(i64, String, SharedString)> = vec![];
        for template in TEMPLATES.iter() {
            let id = kind_of(&self.gallery, template);
            let hidden = self.gallery.hidden.iter().any(|one| one == template.0);
            if hidden || kinds.iter().any(|(_, own, _)| *own == id) {
                continue;
            }
            let group = self.gallery.categories.iter().find(|one| one.id == id);
            let (place, name) = match group {
                Some(group) => (group.position.unwrap_or(100), named(group, cx)),
                None => {
                    let at = usual.iter().position(|one| *one == template.1);
                    let name = cx.text(&format!("sites.category.{}", template.1));
                    (1000 + at.unwrap_or_default() as i64 * 10, name)
                }
            };
            kinds.push((place, id, name));
        }
        kinds.sort_by_key(|(place, ..)| *place);
        kinds.into_iter().map(|(_, id, name)| (id, name)).collect()
    }

    /// What is looked for in the gallery, and the kinds of templates.
    fn draw_filters(&self, cx: &mut Context<Self>) -> Div {
        let line = cx.paint().outline_variant;
        let label = cx.text("sites.templates.search");
        let seek = input(&self.seek, cx).border_color(line).aria_label(label);
        let (kinds, chosen) = (self.shown_kinds(cx), self.chosen_kind(cx));
        let scope = self.organization.shown.then(|| self.draw_scope(cx));
        let all = (None, cx.text("sites.templates.allTypes"));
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
        let seek = div().relative().flex_none().w(px(230.)).child(seek);
        row()
            .flex_wrap()
            .gap(px(8.))
            .child(seek.named("seek"))
            .children(scope)
            .children(pills)
    }

    /// A template as it is, before a site is made of it.
    fn look_at(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picture) = picture_of(id) else {
            return;
        };
        let (name, about) = said_of(id, cx);
        let shown = Shown {
            name: name.clone(),
            about,
            more: vec![],
        };
        self.show(
            shown,
            move |width, _, _| {
                let picture = img(picture.clone())
                    .w(px(width - 2.))
                    .h(px(high(width) - 2.))
                    .rounded(px(7.))
                    .object_fit(ObjectFit::Fill);
                div().child(picture)
            },
            move |this, window, cx| this.make(Some(id), name.clone(), window, cx),
            window,
            cx,
        );
    }
    /// Shows one, with `sheet` as its picture at the width it is given. `make` starts a site with it.
    pub(crate) fn show(
        &self,
        shown: Shown,
        sheet: impl Fn(f32, &mut Window, &mut App) -> Div + 'static,
        make: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (view, make) = (cx.entity(), Rc::new(make));
        let refused = self.refusal.is_some();
        window.open_dialog(cx, move |dialog, window, cx| {
            let sheet = div()
                .w_full()
                .h(px(high(LOOK)))
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(cx.paint().outline_variant)
                .child(sheet(LOOK, window, cx));
            let more = shown.more.iter();
            let more = more.map(|text| quiet(text.clone(), cx).whitespace_normal());
            let more: Vec<_> = more.collect();
            let close = button("cancel")
                .ghost()
                .label(cx.text("sites.closeDetail"))
                .on_click(|_, window, cx| window.close_dialog(cx));
            let (maker, make) = (view.clone(), make.clone());
            let make = button("confirm")
                .primary()
                .label(cx.text("sites.templates.use"))
                .waits(refused, cx)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    maker.update(cx, |this, cx| make(this, window, cx));
                });
            framed(dialog, shown.name.clone(), 620.)
                .child(
                    column()
                        .gap(px(16.))
                        .child(quiet(shown.about.clone(), cx))
                        .child(sheet)
                        .children(more)
                        .named("template-look"),
                )
                .footer(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .justify_end()
                        .child(crate::place("cancel", close))
                        .child(crate::place("confirm", make)),
                )
        });
    }

    /// Shows the gallery, or the other templates, from the beginning.
    pub(crate) fn look_anew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.seek
            .update(cx, |field, cx| field.set_value("", window, cx));
        (self.kind, self.organization.scope) = (None, None);
        cx.notify();
    }

    /// Why nobody may make a site here, where the organization forbids it.
    pub(crate) fn read_policy(&self, cx: &mut Context<Self>) {
        cx.call::<PolicyCreationGet>(Default::default(), |this, answer, cx| {
            let Ok(policy) = answer else {
                return;
            };
            let off = || cx.text("sites.creationOff");
            this.refusal = if policy.allow_file_creation {
                let mut disabled = policy.disabled_kinds;
                disabled.remove("site").map(Into::into)
            } else {
                Some(policy.reason.map_or_else(off, Into::into))
            };
            cx.notify();
        });
    }
    /// What a card does when it is pressed, or why it does nothing.
    pub(crate) fn starts(
        &self,
        card: Stateful<Div>,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        match self.refusal.clone() {
            None => card.on_click(cx.listener(move |this, _, window, cx| act(this, window, cx))),
            Some(reason) => card.opacity(0.45).cursor_not_allowed().tip(reason),
        }
    }

    fn draw_start_head(&self, cx: &mut Context<Self>) -> Div {
        let icon = if self.whole_gallery {
            "unfold_less"
        } else {
            "unfold_more"
        };
        row()
            .h(px(28.))
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .child(ows_ui::cut::cut(cx.text("sites.startNew"))),
            )
            .children(self.draw_sources(cx))
            .child(
                small_button("gallery")
                    .border_color(cx.paint().outline_variant)
                    .worded(cx.text("sites.templateGallery"))
                    .child(symbol(icon).size(px(16.)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.whole_gallery = !this.whole_gallery;
                        this.look_anew(window, cx);
                    }))
                    .named("gallery"),
            )
            .child(div().w(px(1.)).h(px(24.)).bg(cx.paint().outline_variant))
            .child(self.draw_templates_menu(cx))
    }

    fn draw_blank(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let sheet = column()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            // A sheet is white in every look, as on the page.
            .bg(gpui::white())
            .child(new_mark(56.));
        let says = (cx.text("sites.blank"), SharedString::default());
        let card = card("blank".into(), sheet, says, width, cx);
        self.starts(card, cx, |this, window, cx| this.make_blank(window, cx))
            .named("template blank")
            .into_any_element()
    }

    fn draw_template(
        &self,
        (id, _, picture): &'static Template,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = *id;
        let (name, about) = said_of(id, cx);
        let look = self.whole_gallery.then(|| {
            self.draw_look(&name, id, cx, move |this, window, cx| {
                this.look_at(id, window, cx);
            })
        });
        // What overflows is cut off straight: the picture has the round corners itself, and just the size of its frame.
        let picture = img(picture.clone())
            .w(px(width - 2.))
            .h(px(high(width) - 2.))
            .rounded(px(7.))
            .object_fit(ObjectFit::Fill);
        let sheet = div().size_full().child(picture);
        let card = card(id.into(), sheet, (name.clone(), about), width, cx).children(look);
        self.starts(card, cx, move |this, window, cx| {
            this.make(Some(id), name.clone(), window, cx);
        })
        .named(format!("template {id}"))
        .into_any_element()
    }
    /// The eye on a card of the gallery, which shows the template larger.
    pub(crate) fn draw_look(
        &self,
        name: &str,
        id: &str,
        cx: &mut Context<Self>,
        look: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let label = cx.text_with("sites.templates.preview", &[("name", name.into())]);
        let paint = cx.paint();
        let button = icon_button(
            SharedString::from(format!("look {id}")),
            "visibility",
            label,
        )
        .size(px(32.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .on_click(cx.listener(move |this, _, window, cx| look(this, window, cx)));
        div()
            .absolute()
            .top(px(6.))
            .right(px(6.))
            .occlude()
            .opacity(0.)
            .group_hover("template", |look| look.opacity(1.))
            .child(button)
            .named(format!("look {id}"))
    }
}

/// What is said of a template that is looked at.
pub struct Shown {
    pub name: SharedString,
    pub about: SharedString,
    pub more: Vec<SharedString>,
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

/// The picture of one of the templates.
pub fn picture_of(id: &str) -> Option<Arc<Image>> {
    let mut all = TEMPLATES.iter();
    all.find(|one| one.0 == id).map(|one| one.2.clone())
}
/// The name of a template, and what is said of it.
fn said_of(id: &str, cx: &App) -> (SharedString, SharedString) {
    let text = |of: &str| cx.text(&format!("sites.{of}.{id}"));
    (text("template"), text("subtitle"))
}
/// Before the name of a kind that no administrator made.
const USUAL: &str = "default:";
/// The kind of a template: the group administrators put it in, or its own.
fn kind_of(gallery: &TemplateBuiltinGalleryOutput, (id, category, _): &Template) -> String {
    // The last group that names it has it, as on the page.
    let mut groups = gallery.categories.iter().rev();
    let group = groups.find(|group| group.starter_ids.iter().any(|one| one == id));
    match group {
        Some(group) => group.id.clone(),
        None => format!("{USUAL}{category}"),
    }
}
/// What a group is called: a kind of the product in the reader's language, with whose it is.
fn named(group: &Category, cx: &App) -> SharedString {
    let name = match &group.default_category {
        Some(usual) if *usual == group.name => cx.text(&format!("sites.category.{usual}")),
        _ => group.name.clone().into(),
    };
    let whose = match &group.department_name {
        Some(department) => department.clone().into(),
        None => cx.text(match group.scope.as_str() {
            "deployment" => "sites.templates.scope.deployment",
            "department" => "sites.templates.scope.department",
            _ => "sites.templates.scope.organization",
        }),
    };
    format!("{name} \u{b7} {whose}").into()
}

/// A picture with its name under it, on the ground of the page.
pub fn card(
    id: SharedString,
    sheet: Div,
    (name, about): (SharedString, SharedString),
    width: f32,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    column()
        .id(id)
        .role(Role::Button)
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
                .child(sheet),
        )
        .child(
            column()
                .h(px(46.))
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

    #[test]
    fn templates_are_the_pages() {
        let page = include_str!("../../../../../modules/sites/client/starter-titles.ts");
        let ids: Vec<_> = page
            .lines()
            .filter_map(|line| line.trim().strip_prefix("{ id: \"")?.split('"').next())
            .collect();
        let ours: Vec<_> = TEMPLATES.iter().map(|template| template.0).collect();
        assert_eq!(ours, ids);
        for (id, category, _) in TEMPLATES.iter() {
            for text in [
                format!("sites.template.{id}"),
                format!("sites.subtitle.{id}"),
                format!("sites.category.{category}"),
            ] {
                assert!(include_str!("../texts/en.json").contains(&format!("\"{text}\"")));
            }
        }
    }
}
