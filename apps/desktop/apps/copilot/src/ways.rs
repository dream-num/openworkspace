//! The ways out of the assistant's page, at the right over whatever is open there: back to the conversation, and to
//! the panel beside the place the person came from. The page's are `cp-back-chat` and `cp-dock-button`.

use crate::{beside::dock, talk::Talk};
use gpui::{App, Entity, IntoElement, ParentElement, RenderOnce, Styled, Window, px};
use gpui_component::button::{Button, ButtonVariants};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Words, apart, open,
    parts::{HEAD, Worded, base_button, glyph, row},
    tip::Tip,
};

/// Under this width of the window the ways are icons alone.
const NARROW: f32 = 1200.;

#[derive(IntoElement)]
pub struct Ways {
    talk: Entity<Talk>,
    /// Whether one of the parts is open, and not the conversation.
    parted: bool,
}
impl Ways {
    pub fn new(talk: &Entity<Talk>, parted: bool) -> Self {
        let talk = talk.clone();
        Self { talk, parted }
    }
}

fn way(id: &'static str, icon: &str, words: &str, narrow: bool, cx: &App) -> Button {
    let words = cx.text(words);
    let way = base_button(id)
        .ghost()
        .h(px(34.))
        .rounded(px(12.))
        .font_weight(MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .icon(glyph(icon));
    match narrow {
        true => way
            .w(px(34.))
            .p_0()
            .accessibility_label(words.clone())
            .tip(words),
        false => way.px(px(10.)).worded(words),
    }
}

impl RenderOnce for Ways {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(NARROW);
        let back = self.parted.then(|| {
            way(
                "back-to-chat",
                "arrow_back",
                "copilot.nav.backToChat",
                narrow,
                cx,
            )
            .on_click(|_, window, cx| open(Route::of(["copilot"]), window, cx))
            .named("back-to-chat")
        });
        // A window of its own has nothing beside which a panel could stand.
        let ground = cx.paint().surface_container_low;
        let talk = self.talk;
        let side = (!apart::is_apart(window, cx)).then(|| {
            way("dock", "fullscreen_exit", "copilot.nav.dock", narrow, cx)
                .bg(ground)
                .on_click(move |_, window, cx| dock(&talk, window, cx))
                .named("dock")
        });
        row()
            .flex_none()
            .h(px(HEAD - 1.))
            .gap(px(8.))
            .children(back)
            .children(side)
    }
}
