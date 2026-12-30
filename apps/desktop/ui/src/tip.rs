//! What a control says under a pointer that rests on it: the page's dark strip under the control (`TooltipHost.tsx`).
//! The components' own is a small menu, and stands at the pointer where a plain element shows it.

use crate::Paints;
use gpui::{
    Anchor, AnyView, App, AppContext, Bounds, Context, EntityId, Global, InteractiveElement,
    Interactivity, IntoElement, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Window, WindowId, anchored, canvas, div, point, prelude::*, px,
};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

/// How far under the control it stands, and from the window's edges.
const APART: Pixels = px(6.);
const MARGIN: Pixels = px(8.);

/// How long a control that was pressed says nothing, unless another one was pointed at since.
const SILENT: Duration = Duration::from_secs(10);

/// The control that was pressed last. What it opened stands under it, where its words would lie.
struct Pressed(Bounds<Pixels>, Instant);
impl Global for Pressed {}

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
        let pressed = place.clone();
        self.capture_any_mouse_down(move |_, _, cx| {
            cx.set_global(Pressed(pressed.bounds(), Instant::now()));
        });
        self.tooltip(move |_, cx| {
            let at = place.bounds();
            let last = cx.try_global::<Pressed>();
            if last.is_some_and(|last| last.0 == at && last.1.elapsed() < SILENT) {
                return AnyView::from(cx.new(|_| Silent));
            }
            if last.is_some() {
                cx.remove_global::<Pressed>();
            }
            let words = words(cx);
            AnyView::from(cx.new(|cx| Strip {
                own: cx.entity_id(),
                at,
                words,
            }))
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

struct Silent;
impl Render for Silent {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

thread_local! {
    /// Where the strip stands that is seen now, in which window, and which one it is.
    static SHOWN: Cell<Option<(EntityId, WindowId, Bounds<Pixels>)>> = const { Cell::new(None) };
}
/// Where the strip of this window stands. It keeps no press from what lies under it, so this is the way to know of it.
pub fn shown(window: &Window) -> Option<Bounds<Pixels>> {
    let (_, within, place) = SHOWN.get()?;
    (within == window.window_handle().window_id()).then_some(place)
}

struct Strip {
    own: EntityId,
    at: Bounds<Pixels>,
    words: SharedString,
}
impl Drop for Strip {
    fn drop(&mut self) {
        if SHOWN.get().is_some_and(|(shown, ..)| shown == self.own) {
            SHOWN.set(None);
        }
    }
}
impl Render for Strip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        // Nothing wraps by itself in what the window lays out without a size: a long one gets the page's width.
        let letters = |letter: char| {
            if crate::cut::is_broad(letter) {
                12.
            } else {
                6.2
            }
        };
        let long = self.words.chars().map(letters).sum::<f32>() > 264.;
        let own = self.own;
        let notes = move |place, window: &mut Window, _: &mut App| {
            SHOWN.set(Some((own, window.window_handle().window_id(), place)));
        };
        let strip = div()
            .relative()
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
            .child(self.words.clone())
            .child(canvas(notes, |_, (), _, _| {}).absolute().inset_0());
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

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
    use std::{cell::Cell, rc::Rc};

    /// Two controls beside each other, and how often each said something.
    struct Two(Rc<[Cell<usize>; 2]>);
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().children([0, 1].map(|one| {
                let said = self.0.clone();
                div().id(one).size(px(40.)).tip_with(move |_| {
                    said[one].set(said[one].get() + 1);
                    "Sort".into()
                })
            }))
        }
    }

    #[gpui::test]
    fn what_was_pressed_says_nothing_over_what_it_opened(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            let look = crate::look::Look::parse("clear:light");
            look.expect("a palette and a mode").apply(cx);
        });
        let said = Rc::new([Cell::new(0), Cell::new(0)]);
        let (_, cx) = cx.add_window_view(|_, _| Two(said.clone()));
        let rests = |x: f32, cx: &mut VisualTestContext| {
            cx.simulate_mouse_move(point(px(x), px(20.)), None, Modifiers::default());
            cx.executor().advance_clock(Duration::from_millis(300));
            cx.run_until_parked();
        };
        rests(20., cx);
        assert_eq!(said[0].get(), 1);
        cx.simulate_mouse_down(
            point(px(20.), px(20.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(px(20.), px(20.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        rests(21., cx);
        assert_eq!(said[0].get(), 1);
        // Another control was pointed at meanwhile.
        rests(60., cx);
        assert_eq!(said[1].get(), 1);
        rests(20., cx);
        assert_eq!(said[0].get(), 2);
    }
}
