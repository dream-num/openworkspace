//! What a control says under a pointer that rests on it: the page's dark strip under the control (`TooltipHost.tsx`).
//! The components' own is a small menu, and stands at the pointer where a plain element shows it.

use crate::Paints;
use gpui::{
    Anchor, AnyView, App, AppContext, Bounds, Context, InteractiveElement, Interactivity,
    IntoElement, Pixels, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Window,
    anchored, div, point, prelude::*, px,
};
use std::time::Duration;

/// How far under the control it stands, and from the window's edges.
const APART: Pixels = px(6.);
const MARGIN: Pixels = px(8.);

pub trait Tip: InteractiveElement {
    /// Says `words` under a pointer that rests here. Whoever hears the control needs a name for it besides.
    fn tip(mut self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        self.interactivity().tells(move |_| words.clone());
        self
    }
    /// The same with words that take some work: they are put together once they are shown.
    fn tip_with(mut self, words: impl Fn(&App) -> SharedString + 'static) -> Self {
        self.interactivity().tells(words);
        self
    }
}
impl<E: InteractiveElement> Tip for E {}

trait Tells {
    fn tells(&mut self, words: impl Fn(&App) -> SharedString + 'static);
}
impl Tells for Interactivity {
    fn tells(&mut self, words: impl Fn(&App) -> SharedString + 'static) {
        // An element says where it is to the one who follows how it scrolls, and to nobody else.
        let place = ScrollHandle::new();
        Reached(self).track_scroll(&place);
        self.tooltip(move |_, cx| {
            let (at, words) = (place.bounds(), words(cx));
            AnyView::from(cx.new(|_| Strip { at, words }))
        });
        self.tooltip_show_delay(Duration::from_millis(200));
    }
}
struct Reached<'a>(&'a mut Interactivity);
impl InteractiveElement for Reached<'_> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0
    }
}
impl StatefulInteractiveElement for Reached<'_> {}

struct Strip {
    at: Bounds<Pixels>,
    words: SharedString,
}
impl Render for Strip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        // Nothing wraps by itself in what the window lays out without a size: a long one gets the page's width.
        let letters = |letter: char| if letter.is_ascii() { 6.2 } else { 12. };
        let long = self.words.chars().map(letters).sum::<f32>() > 264.;
        let strip = div()
            .when(long, |strip| strip.w(px(280.)))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .bg(paint.inverse_surface)
            .text_color(paint.on_inverse_surface)
            .font_family(gpui_component::Theme::global(cx).font_family.clone())
            .font_weight(crate::MEDIUM)
            .text_size(px(12.))
            .line_height(px(16.))
            .child(self.words.clone());
        // It stands over the control where there is no room under it.
        let under = self.at.bottom() + APART + px(24.) + MARGIN < window.viewport_size().height;
        let (corner, from) = if under {
            (Anchor::TopCenter, self.at.bottom() + APART)
        } else {
            (Anchor::BottomCenter, self.at.top() - APART)
        };
        div().child(
            anchored()
                .anchor(corner)
                .position(point(self.at.center().x, from))
                .snap_to_window_with_margin(MARGIN)
                .child(strip),
        )
    }
}
