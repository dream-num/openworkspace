//! The panel the backgrounds are chosen in: how the person looks now, and under it what can stand behind them.

use super::{
    Backgrounds,
    pictures::{COLOURS, PLACES},
    told,
};
use crate::call::picture::{Manner, Picture};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight, ObjectFit,
    Render, Role, SharedString, Window, div, img, linear_color_stop, linear_gradient, prelude::*,
    px, rgb,
};
use gpui_component::{Disableable, scroll::ScrollableElement, tooltip::Tooltip};
use ows_api::meet::PreferencesUpdateInput;
use ows_calls::engine::Track;
use ows_ui::{
    Named, Paints, Words,
    fields::problem,
    parts::{button, column, glyph, quiet, row, switch, symbol},
    pick::small_choice_button,
    pieces::{choice, group, tab, tabs},
};
use std::sync::Arc;

/// What the panel has for its content, beside its edge, and what is between two choices.
const WIDE: f32 = 326.;
const GAP: f32 = 8.;
/// What a choice has around it for the ring of the one in use. The choices themselves stand below their titles.
const RING: f32 = 4.;
const SQUARE: f32 = (WIDE + 2. * RING - 3. * GAP) / 4.;
const TOUCH_UP: [&str; 3] = ["off", "subtle", "smooth"];

pub struct EffectsPanel {
    backgrounds: Entity<Backgrounds>,
    /// Whether it shows the camera itself: it does where nothing beside it does.
    sees: bool,
    /// The person's camera, drawn, and which one that is.
    seen: Option<(String, Entity<Picture>)>,
    /// The other tab: what is changed of the preview.
    appearance: bool,
    focus: FocusHandle,
}

impl Focusable for EffectsPanel {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EffectsPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let backgrounds = Backgrounds::of(cx);
        cx.observe(&backgrounds, |_, _, cx| cx.notify()).detach();
        Self {
            backgrounds,
            sees: false,
            seen: None,
            appearance: false,
            focus: cx.focus_handle(),
        }
    }

    /// Shows this camera from now on, or that there is none.
    pub fn follow(&mut self, camera: Option<&Arc<dyn Track>>, cx: &mut Context<Self>) {
        self.sees = true;
        let now = camera.map(|track| track.id());
        if self.seen.as_ref().map(|(id, _)| id) == now.as_ref() {
            return;
        }
        let manner = Manner {
            mirrored: true,
            whole: false,
            corner: 12.,
        };
        let drawn = camera.map(|track| cx.new(|cx| Picture::new(track, manner, cx)));
        self.seen = now.zip(drawn);
        cx.notify();
    }

    /// Shows no camera, where one stands beside it already.
    pub fn look_away(&mut self) {
        (self.sees, self.seen) = (false, None);
    }

    fn draw_preview(&self, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        let place = div()
            .relative()
            .flex_none()
            .w(px(WIDE))
            .h(px(WIDE * 9. / 16.))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(paint.on_surface.opacity(0.07));
        match &self.seen {
            Some((_, picture)) => place.child(picture.clone()).named("effects preview"),
            None => place.child(
                column()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .text_color(paint.on_surface_variant)
                    .child(symbol("videocam_off-fill").size(px(24.)))
                    .child(cx.text("meet.green.cameraOff")),
            ),
        }
    }

    /// One choice, with a mark where it is the one in use.
    fn tile(
        &self,
        mode: &'static str,
        (width, height): (f32, f32),
        inside: AnyElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let backgrounds = self.backgrounds.read(cx);
        let (chosen, busy) = (backgrounds.mode() == mode, backgrounds.reading.is_some());
        let label = cx.text(&format!("meet.effects.{mode}"));
        let tip = label.clone();
        let mark = chosen.then(|| {
            row()
                .absolute()
                .top(px(6.))
                .right(px(6.))
                .size(px(20.))
                .justify_center()
                .rounded_full()
                .bg(paint.primary)
                .text_color(paint.on_primary)
                .child(symbol("check").size(px(14.)))
        });
        // The ring lies outside of the choice, with a line of the ground between them.
        let ring = if chosen {
            paint.primary
        } else {
            gpui::transparent_black()
        };
        div()
            .relative()
            .flex_none()
            .id(mode)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_selected(chosen)
            .tab_index(0)
            .w(px(width))
            .h(px(height))
            .p(px(2.))
            .rounded(px(12.))
            .border_2()
            .border_color(ring)
            .focus_visible(|tile| tile.border_color(paint.focus_ring))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .when(!busy, |tile| {
                tile.cursor_pointer()
                    .hover(|tile| tile.opacity(0.86))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.backgrounds
                            .update(cx, |backgrounds, cx| backgrounds.choose(mode, cx));
                    }))
            })
            .child(inside)
            .children(mark)
            .named(format!("effect {mode}"))
    }

    /// A choice that is told by an icon.
    fn plain(
        &self,
        mode: &'static str,
        icon: &str,
        size: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let inside = row()
            .size_full()
            .justify_center()
            .rounded(px(8.))
            // The panel itself has the colour of a surface, so this one lies on it.
            .bg(paint.on_surface.opacity(0.07))
            .text_color(paint.on_surface)
            .child(symbol(icon).size(px(size)));
        self.tile(mode, (SQUARE, SQUARE), inside.into_any_element(), cx)
    }

    fn draw_personal(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let backgrounds = self.backgrounds.read(cx);
        let (busy, wrong) = (backgrounds.reading.is_some(), backgrounds.problem);
        let own = backgrounds.own.as_ref().map(|own| own.small.clone());
        let off = self.plain("off", "undo", 24., cx);
        let soft = self.plain("soft", "blur_on", 20., cx);
        let blur = self.plain("blur", "blur_on", 28., cx);
        let label = cx.text("meet.effects.upload");
        let add = div()
            .relative()
            .flex_none()
            .w(px(SQUARE))
            .h(px(SQUARE))
            .p(px(RING))
            .child(
                button("own-background")
                    .icon(glyph("add_photo_alternate").size(px(24.)))
                    .size_full()
                    .p_0()
                    .rounded(px(8.))
                    .disabled(busy)
                    .accessibility_label(label.clone())
                    .tooltip(label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.backgrounds
                            .update(cx, |backgrounds, cx| backgrounds.ask(window, cx));
                    })),
            )
            .named("own-background");
        let own = own.map(|small| {
            let inside = img(small)
                .size_full()
                .rounded(px(8.))
                .object_fit(ObjectFit::Cover);
            self.tile("custom", (SQUARE, SQUARE), inside.into_any_element(), cx)
        });
        let choices = tiles().child(off).child(soft).child(blur).child(add);
        section(cx.text("meet.effects.personal"), cx)
            .child(choices.children(own))
            .children(wrong.map(|wrong| problem(cx.text(&format!("meet.effects.{wrong}")), cx)))
            .child(quiet(cx.text("meet.effects.private"), cx).text_color(paint.on_surface_variant))
    }

    fn draw_backgrounds(&self, cx: &mut Context<Self>) -> Div {
        let personal = self.draw_personal(cx);
        let wide = (WIDE + 2. * RING - GAP) / 2.;
        let places = PLACES.iter().map(|(group, photos)| {
            let photos = photos.iter().map(|photo| {
                let inside = img(photo.small())
                    .size_full()
                    .rounded(px(8.))
                    .object_fit(ObjectFit::Cover);
                let size = (wide, wide * 9. / 16.);
                self.tile(photo.id, size, inside.into_any_element(), cx)
                    .into_any_element()
            });
            let photos: Vec<_> = photos.collect();
            section(cx.text(&format!("meet.effects.{group}")), cx).child(tiles().children(photos))
        });
        let places: Vec<_> = places.collect();
        let colours = COLOURS.iter().map(|(id, colours)| {
            let of = |[red, green, blue]: [u8; 3]| {
                rgb(u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue))
            };
            // The window draws between two colours, so each half is drawn for itself, and the corners tell the way.
            let half = |from, to| {
                let (from, to) = (
                    linear_color_stop(of(from), 0.),
                    linear_color_stop(of(to), 1.),
                );
                div().flex_1().bg(linear_gradient(0., from, to))
            };
            let inside = column()
                .size_full()
                .rounded(px(8.))
                .overflow_hidden()
                .child(half(colours[1], colours[2]).rounded_t(px(8.)))
                .child(half(colours[0], colours[1]).rounded_b(px(8.)));
            self.tile(id, (SQUARE, SQUARE), inside.into_any_element(), cx)
                .into_any_element()
        });
        let colours: Vec<_> = colours.collect();
        column()
            .gap(px(20.))
            .child(personal)
            .children(places)
            .child(section(cx.text("meet.effects.colors"), cx).child(tiles().children(colours)))
    }

    /// What is changed of the preview alone.
    fn draw_appearance(&self, cx: &mut Context<Self>) -> Div {
        let preferences = self.backgrounds.read(cx).preferences.clone();
        let Some(kept) = preferences else {
            return column().child(ows_ui::parts::waiting_rows(2));
        };
        let lighting = cx.text("meet.enhance.lighting");
        let light = switch("lighting", cx)
            .checked(kept.lighting_adjustment)
            .accessibility_label(lighting.clone())
            .on_click(cx.listener(|this, on: &bool, window, cx| {
                let input = PreferencesUpdateInput {
                    lighting_adjustment: Some(*on),
                    ..Default::default()
                };
                this.change(input, window, cx);
            }));
        let light = div().relative().named("lighting").child(light);
        let levels = TOUCH_UP.map(|level| {
            let label = cx.text(&format!("meet.enhance.appearance.{level}"));
            (level.to_owned(), label)
        });
        let this = cx.entity();
        let touch = small_choice_button(
            "touch-up",
            &kept.appearance_touch_up,
            levels.into(),
            move |level, window, cx| {
                this.update(cx, |this, cx| {
                    let input = PreferencesUpdateInput {
                        appearance_touch_up: Some(level),
                        ..Default::default()
                    };
                    this.change(input, window, cx);
                });
            },
        );
        let touching = cx.text("meet.enhance.appearance");
        let lines = vec![
            choice(lighting, None, light, cx).into_any_element(),
            choice(touching, None, touch, cx).into_any_element(),
        ];
        group(Some(cx.text("meet.effects.previewOnly")), lines, cx)
    }
    fn change(
        &mut self,
        input: PreferencesUpdateInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.backgrounds.update(cx, |backgrounds, cx| {
            backgrounds.change(input, window, cx);
        });
    }
}

/// Choices beside each other, as many as there is room for.
fn tiles() -> Div {
    row().flex_wrap().gap(px(GAP)).mx(px(-RING))
}
fn section(title: SharedString, cx: &gpui::App) -> Div {
    column().gap(px(GAP)).child(
        div()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.paint().on_surface_variant)
            .child(title),
    )
}

impl Render for EffectsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let backgrounds = self.backgrounds.read(cx);
        let says = backgrounds.told();
        let says = says.map(|what| told(what, paint.on_surface, paint.error, cx));
        let places = [
            (false, "backgrounds", "meet.effects.backgrounds"),
            (true, "appearance", "meet.effects.appearance"),
        ];
        let places = places.map(|(appearance, id, text)| {
            let open = self.appearance == appearance;
            tab(id, cx.text(text), open, cx)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.appearance = appearance;
                    cx.notify();
                }))
                .named(format!("tab {id}"))
        });
        let body = if self.appearance {
            self.draw_appearance(cx)
        } else {
            self.draw_backgrounds(cx)
        };
        column()
            .size_full()
            .track_focus(&self.focus)
            .child(
                column()
                    .flex_none()
                    .px(px(16.))
                    .gap(px(12.))
                    .children(self.sees.then(|| self.draw_preview(cx)))
                    .children(says),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(4.))
                    .child(tabs(cx).children(places)),
            )
            .child(
                // Each of them is a place of its own, and begins at its top.
                div()
                    .id(("effects", usize::from(self.appearance)))
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .size_full()
                            .overflow_y_scrollbar()
                            .child(body.px(px(16.)).pt(px(16.)).pb(px(20.))),
                    ),
            )
    }
}
