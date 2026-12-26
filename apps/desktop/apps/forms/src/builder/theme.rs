//! The panel at the right that changes how a form looks: its color, the picture over it, and its letters.

use super::{
    Builder,
    header::{Look, has_art},
};
use crate::{
    model::{Letters, Typography},
    said::{self, Role},
};
use gpui::{AnyElement, App, Context, Div, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_component::{button::ButtonVariants, scroll::ScrollableElement};
use ows_api::forms::TemplatesList;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Words,
    fields::hint,
    parts::{button, column, field, icon_button, row, symbol},
    pick,
};

/// The page's colors, each with the ground that goes with it.
const COLORS: [(&str, &str); 8] = [
    ("#673ab7", "#f0ebf8"),
    ("#1a73e8", "#e8f0fe"),
    ("#00897b", "#e0f2f1"),
    ("#d93025", "#fce8e6"),
    ("#e37400", "#fef7e0"),
    ("#188038", "#e6f4ea"),
    ("#3f51b5", "#e8eaf6"),
    ("#ad1457", "#fce4ec"),
];
/// `textSizes` of `modules/forms/contracts/types.ts`.
const SIZES: [u32; 14] = [10, 12, 14, 15, 16, 18, 20, 22, 24, 26, 28, 30, 32, 36];
const FONTS: [(&str, &str); 3] = [
    ("default", "forms.builder.fontDefault"),
    ("formal", "forms.builder.fontFormal"),
    ("playful", "forms.builder.fontPlayful"),
];
const ROLES: [(Role, &str, &str); 3] = [
    (Role::Header, "header", "forms.style.header"),
    (Role::Question, "question", "forms.style.question"),
    (Role::Body, "body", "forms.style.body"),
];

/// The colors that are offered: those of the template that a form was made from come first.
fn palette(own: Option<&Look>) -> Vec<(String, String)> {
    let usual = COLORS.map(|(accent, ground)| (accent.to_owned(), ground.to_owned()));
    let mut all: Vec<_> = own
        .map(|look| (look.accent.clone(), look.ground.clone()))
        .into_iter()
        .collect();
    all.extend(usual);
    let mut seen = vec![];
    all.retain(|(accent, _)| {
        let accent = accent.to_lowercase();
        let is_new = !seen.contains(&accent);
        seen.push(accent);
        is_new
    });
    all
}
fn letters(typography: &mut Typography, role: Role) -> &mut Letters {
    match role {
        Role::Header => typography.header.get_or_insert_default(),
        Role::Question => typography.question.get_or_insert_default(),
        Role::Body => typography.body.get_or_insert_default(),
    }
}

impl Builder {
    /// The colors of the template that the form was made from.
    pub(super) fn read_own_look(&mut self, cx: &mut Context<Self>) {
        let Some(own) = self.held.read(cx).form.template_id.clone() else {
            return;
        };
        cx.call::<TemplatesList>(Default::default(), move |this, answer, cx| {
            if let Ok(answer) = answer {
                let mut looks = answer.templates.iter().filter_map(Look::of);
                this.own_look = looks.find(|look| look.id == own);
                cx.notify();
            }
        });
    }

    pub(super) fn draw_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let head = row()
            .justify_between()
            .pb(px(12.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .child(
                row()
                    .gap(px(8.))
                    .text_size(px(16.))
                    .font_weight(MEDIUM)
                    .child(symbol("palette").size(px(20.)))
                    .child(cx.text("forms.builder.themeDrawerTitle")),
            )
            .child(
                icon_button("close-theme", "close", cx.text("ui.close"))
                    .on_click(cx.listener(|this, _, window, cx| this.turn_theme(window, cx)))
                    .named("close-theme"),
            );
        let content = column()
            .gap(px(18.))
            .p(px(20.))
            .child(head.relative())
            .child(self.draw_colors(cx))
            .child(self.draw_header_setting(window, cx))
            .child(self.draw_letters(cx));
        div()
            .id("theme")
            .role(gpui::Role::Complementary)
            .aria_label(cx.text("forms.builder.themeDrawerTitle"))
            .size_full()
            .relative()
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .child(div().size_full().overflow_y_scrollbar().child(content))
            .named("theme-panel")
            .into_any_element()
    }
    fn draw_colors(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let now = self.draft.theme.accent_color.to_lowercase();
        let swatches = palette(self.own_look.as_ref()).into_iter().enumerate();
        let swatches = swatches.filter_map(|(at, (accent, ground))| {
            let color = said::color(&accent)?;
            let is_now = accent.to_lowercase() == now;
            let ink = said::ink_on(color);
            let name = accent.clone();
            Some(
                div()
                    .id(SharedString::from(format!("color {at}")))
                    .relative()
                    .size(px(34.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(if is_now {
                        paint.on_surface
                    } else {
                        gpui::transparent_black()
                    })
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(accent.clone())
                    .tab_index(0)
                    .focus_visible(|swatch| swatch.border_color(paint.focus_ring))
                    .child(
                        div()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(color)
                            .text_color(ink)
                            .children(is_now.then(|| symbol("check").size(px(16.)))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change(window, cx, |draft| {
                            draft.theme.accent_color = accent.clone();
                            draft.theme.background_color = ground.clone();
                        });
                    }))
                    .named(format!("color {name}")),
            )
        });
        let swatches: Vec<_> = swatches.collect();
        column()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(MEDIUM)
                    .child(cx.text("forms.builder.themeColor")),
            )
            .child(row().flex_wrap().gap(px(4.)).ml(px(-3.)).children(swatches))
    }
    fn draw_header_setting(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = &self.draft.theme;
        let has = has_art(theme);
        let outside = theme
            .header_image_url
            .as_ref()
            .is_some_and(|url| !url.is_empty());
        let art = said::header(theme, window, cx);
        let edit = button("header-setting")
            .rounded_full()
            .label(cx.text(match has {
                true => "forms.builder.changeArt",
                false => "forms.builder.chooseArt",
            }))
            .icon(ows_ui::parts::glyph("image"))
            .on_click(cx.listener(|this, _, window, cx| this.ask_header(window, cx)))
            .named("header-setting");
        let remove = has.then(|| {
            button("header-remove")
                .ghost()
                .label(cx.text("forms.builder.removeArt"))
                .on_click(cx.listener(|this, _, window, cx| this.remove_header(window, cx)))
                .named("header-remove")
        });
        column()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(MEDIUM)
                    .child(cx.text("forms.header.title")),
            )
            .children(art)
            .child(hint(
                cx.text(match outside {
                    true => "forms.header.external",
                    false => "forms.header.hint",
                }),
                cx,
            ))
            .child(
                row()
                    .relative()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(edit)
                    .children(remove),
            )
    }
    fn draw_letters(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.draft.theme;
        let typography = theme.typography.clone().unwrap_or_default();
        let lines = ROLES.map(|(role, word, label)| {
            let own = match role {
                Role::Header => &typography.header,
                Role::Question => &typography.question,
                Role::Body => &typography.body,
            };
            let font = own.as_ref().and_then(|own| own.font.clone());
            let font = font.or_else(|| theme.font_style.clone());
            let font = font.unwrap_or_else(|| "default".into());
            let size = own.as_ref().and_then(|own| own.size);
            let size = size.map_or(role.usual() as u32, |size| size as u32);
            let label = cx.text(label);
            let set = |change: fn(&mut Letters, String)| {
                let view = cx.entity();
                move |value: String, window: &mut Window, cx: &mut App| {
                    view.update(cx, |this, cx| {
                        this.change(window, cx, |draft| {
                            let typography = draft.theme.typography.get_or_insert_default();
                            change(letters(typography, role), value);
                        });
                    });
                }
            };
            let fonts = FONTS.map(|(font, name)| (font.to_owned(), cx.text(name)));
            let sizes = SIZES.map(|size| (size.to_string(), size.to_string().into()));
            let set_font = set(|letters, font| letters.font = Some(font));
            let set_size = set(|letters, size| letters.size = size.parse().ok());
            let font = pick::choice_field(format!("font {word}"), &font, fonts.into(), set_font);
            let read = cx.text_with("forms.style.size", &[("role", label.clone().into())]);
            let size = size.to_string();
            let size = pick::choice_field(format!("size {word}"), &size, sizes.into(), set_size);
            let size = div()
                .id(SharedString::from(format!("size of {word}")))
                .aria_label(read)
                .child(size);
            let both = row()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().child(font))
                .child(div().w(px(84.)).child(size));
            field(label, both, cx)
        });
        column()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(MEDIUM)
                    .child(cx.text("forms.builder.fontStyle")),
            )
            .children(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colors_of_a_form_s_template_come_first_and_once() {
        let look = |accent: &str| Look {
            id: "a".into(),
            name: "A".into(),
            accent: accent.into(),
            ground: "#ffffff".into(),
        };
        assert_eq!(palette(None).len(), 8);
        let all = palette(Some(&look("#123456")));
        assert_eq!((all.len(), all[0].0.as_str()), (9, "#123456"));
        let all = palette(Some(&look("#D93025")));
        assert_eq!((all.len(), all[0].1.as_str()), (8, "#ffffff"));
    }
}
