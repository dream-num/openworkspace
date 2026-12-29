//! Which template a new request is made from: what was begun, what the person marked or used last, and all the others.
//! It is the first half of the dialog in `ask`.

use crate::{about::About, draft, model::Template};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Pressed, column, field, glyph, icon_button, input, quiet, row},
    pick::choice_field,
    written::seeks,
};

/// How wide a template is at least, and the room between two.
const CARD: f32 = 250.;
const GAP: f32 = 12.;

pub struct Chosen(pub Box<Template>);

pub struct Chooser {
    about: Entity<About>,
    search: Entity<InputState>,
    category: Option<String>,
    _heard: [Subscription; 2],
}
impl EventEmitter<Chosen> for Chooser {}

/// The symbol of a category's icon.
pub fn category_symbol(icon: &str) -> &'static str {
    match icon {
        "people" => "group",
        "money" => "attach_money",
        "cart" => "assignment",
        "office" => "corporate_fare",
        "shield" => "admin_panel_settings",
        "travel" => "language",
        "project" => "folder_special",
        "key" => "key",
        "tag" => "label",
        _ => "folder",
    }
}

impl Chooser {
    pub fn new(about: Entity<About>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("approvals.chooser.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let first = search.clone();
        // What opened this gives the focus back after it.
        window.defer(cx, move |window, cx| {
            first.update(cx, |search, cx| search.focus(window, cx));
        });
        let heard = [
            cx.observe(&about, |_, _, cx| cx.notify()),
            cx.subscribe_in(&search, window, |this, _, event, _, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    if let [only] = this.found(cx).as_slice() {
                        cx.emit(Chosen(Box::new(only.clone())));
                    }
                }
                _ => {}
            }),
        ];
        Self {
            about,
            search,
            category: None,
            _heard: heard,
        }
    }

    fn found(&self, cx: &Context<Self>) -> Vec<Template> {
        let words = self.search.read(cx).value().trim().to_lowercase();
        let fits = |template: &Template| {
            let category = template
                .published_category
                .as_ref()
                .unwrap_or(&template.category);
            let within = self
                .category
                .as_ref()
                .is_none_or(|chosen| chosen == category);
            let text = [
                template.title(cx),
                template.about(cx),
                self.about.read(cx).category(category),
            ]
            .join(" ")
            .to_lowercase();
            within && words.split_whitespace().all(|word| text.contains(word))
        };
        self.about
            .read(cx)
            .published()
            .into_iter()
            .filter(|template| fits(template))
            .collect()
    }

    fn draw_card(&self, template: &Template, starred: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let name = template.title(cx);
        let (id, chosen) = (template.id.clone(), template.clone());
        let word = if starred {
            "approvals.chooser.unstar"
        } else {
            "approvals.chooser.star"
        };
        let star = icon_button(
            SharedString::from(format!("star {id}")),
            "star",
            cx.text_with(word, &[("name", name.as_str().into())]),
        )
        .icon(glyph(if starred { "star-fill" } else { "star" }).size(px(20.)))
        .text_color(paint.primary)
        .on_click(cx.listener(move |_, _, _, cx| {
            draft::star(&id, cx);
            cx.notify();
        }))
        .named(format!("star {name}"));
        let hover = paint.state_hover;
        let choice = column()
            .id(SharedString::from(template.id.clone()))
            .role(Role::Button)
            .aria_label(name.clone())
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |choice| choice.bg(hover))
            .pressed(paint.focus_ring)
            .child(div().font_weight(ows_ui::MEDIUM).child(name.clone()))
            .child(
                quiet(template.about(cx), cx)
                    .text_size(px(13.))
                    .line_height(px(20.)),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Chosen(Box::new(chosen.clone())))))
            .named(format!("template {name}"));
        row()
            .items_start()
            .gap(px(4.))
            .p(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .hover(move |card| card.border_color(paint.primary))
            .child(choice.self_stretch())
            .child(star)
    }

    fn draw_groups(&self, beside: u16, cx: &mut Context<Self>) -> AnyElement {
        let mut rest = self.found(cx);
        if rest.is_empty() {
            return div()
                .id("no-match")
                .role(Role::Status)
                .py(px(12.))
                .says(cx.text("approvals.chooser.noMatch"))
                .into_any_element();
        }
        let (favorites, recent) = (draft::favorites(cx), draft::recent(cx));
        let mut groups: Vec<(&str, Vec<Template>)> = vec![];
        // A template stands once, in the first group it belongs to.
        let mut take = |title, fits: &dyn Fn(&Template) -> bool| {
            let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut rest)
                .into_iter()
                .partition(|template| fits(template));
            rest = others;
            if !mine.is_empty() {
                groups.push((title, mine));
            }
        };
        take("approvals.chooser.drafts", &|template| {
            draft::of(template, cx).is_some()
        });
        take("approvals.chooser.favorites", &|template| {
            favorites.contains(&template.id)
        });
        take("approvals.chooser.recent", &|template| {
            recent.contains(&template.id)
        });
        take("approvals.chooser.other", &|_| true);
        let groups = groups.into_iter().map(|(title, templates)| {
            let cards: Vec<_> = templates
                .iter()
                .map(|one| self.draw_card(one, favorites.contains(&one.id), cx))
                .collect();
            let title = div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(ows_ui::MEDIUM)
                .says(cx.text(title));
            column()
                .gap(px(10.))
                .child(title)
                // Fewer than there is room for share the whole width.
                .child(
                    div()
                        .grid()
                        .grid_cols(beside.min(templates.len() as u16))
                        .gap(px(GAP))
                        .children(cards),
                )
        });
        let groups: Vec<_> = groups.collect();
        column().gap(px(GAP)).children(groups).into_any_element()
    }

    /// The categories that have templates, where there is more than one.
    fn draw_categories(&self, cx: &mut Context<Self>) -> Option<Div> {
        let about = self.about.read(cx);
        let published = about.published();
        let used = |id: &str| {
            published.iter().any(|template| {
                template
                    .published_category
                    .as_ref()
                    .unwrap_or(&template.category)
                    == id
            })
        };
        let known = about.categories().iter().filter(|one| used(&one.id));
        let known = known.map(|one| (Some(one.id.clone()), SharedString::from(&one.name)));
        let all = (None, cx.text("approvals.filter.all"));
        let categories: Vec<_> = std::iter::once(all).chain(known).collect();
        if categories.len() < 3 {
            return None;
        }
        let this = cx.entity();
        let list = choice_field(
            "chooser-category",
            &self.category,
            categories,
            move |category, _, cx| {
                this.update(cx, |this, cx| {
                    this.category = category;
                    cx.notify();
                });
            },
        );
        Some(field(cx.text("approvals.classification"), list, cx))
    }
}

impl Render for Chooser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The dialog is as wide as the window lets it, up to its own width, with its room at both sides.
        let width = f32::from(ows_ui::frame::inner(window).size.width);
        let width = (width - 32.).min(960.) - 48.;
        let beside = ((width + GAP) / (CARD + GAP)).max(1.) as u16;
        let search = div().relative().child(input(seeks(&self.search, cx), cx));
        column()
            .relative()
            .gap(px(GAP))
            .child(search.named("find-template"))
            .children(self.draw_categories(cx))
            .child(self.draw_groups(beside, cx))
            .named("chooser")
    }
}
