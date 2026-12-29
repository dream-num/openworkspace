//! Cards that are carried to another place: `modules/forms/client/useBuilderDrag.ts` of the page. By keyboard a card
//! goes a step at a time, in the menu of a question.

use super::{Builder, Line};
use gpui::{
    Context, DragMoveEvent, Hsla, IntoElement, Pixels, Render, SharedString, Task, Window, div,
    prelude::*, px,
};
use ows_ui::{
    Paints, Sides,
    parts::{lifted, row, symbol},
};
use std::time::Duration;

/// What the pointer carries.
#[derive(Clone, Debug)]
pub(super) struct Carried {
    pub id: String,
    pub title: SharedString,
    pub accent: Hsla,
}
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        // At the right of the pointer and under it, so that the place it is let go at is seen.
        div().ps(px(12.)).pt(px(12.)).child(
            row()
                .h(px(44.))
                .max_w(px(320.))
                .ps(px(12.))
                .pe(px(18.))
                .gap(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(self.accent)
                .bg(paint.surface)
                .text_color(paint.on_surface)
                .text_size(px(14.))
                .shadow(lifted())
                .child(symbol("drag_indicator").size(px(20.)).flex_none())
                .child(div().min_w_0().truncate().says(self.title.clone())),
        )
    }
}

pub(super) struct Drag {
    pub id: String,
    from: (usize, usize),
    /// Where the card would go: the section, and the card there that it would stand before.
    to: Option<(usize, usize)>,
    /// The line of the list that the mark stands over.
    over: Option<usize>,
    pointer: Pixels,
    /// Scrolls while the pointer is near an edge.
    _scrolls: Task<()>,
}
impl Drag {
    pub fn line(&self, at: usize) -> Option<()> {
        (self.over == Some(at)).then_some(())
    }
}

/// How fast the list runs while the pointer is near its edge: nothing in the middle, and more the nearer it comes.
fn speed(pointer: f32, top: f32, bottom: f32) -> f32 {
    let zone = ((bottom - top) / 4.).min(96.);
    if zone <= 0. {
        return 0.;
    }
    let near = |depth: f32| (depth / zone).clamp(0., 1.);
    let (up, down) = (near(top + zone - pointer), near(pointer - bottom + zone));
    1200. * (down * down - up * up)
}

/// A line of the list that a card can go to, and the part of the window it has. None is out of sight.
struct Seen<'a> {
    line: &'a Line,
    middle: Option<f32>,
    bottom: Option<f32>,
}
/// The place among the cards that the pointer is at, and the line of the list that the card would stand before.
fn place(seen: &[Seen], pointer: f32) -> Option<((usize, usize), usize)> {
    // Every section ends with the line that adds to it.
    let ends = seen.iter().enumerate();
    let ends = ends.filter(|(_, seen)| matches!(seen.line, Line::Add(_)));
    let ends: Vec<_> = ends.map(|(at, _)| at).collect();
    let first_seen = seen.iter().position(|one| one.bottom.is_some())?;
    let is_under = |at: usize| match seen[at].bottom {
        Some(bottom) => bottom >= pointer,
        None => at > first_seen,
    };
    let section = ends.iter().position(|&end| is_under(end));
    let section = section.unwrap_or(ends.len().checked_sub(1)?);
    let begins = if section == 0 {
        0
    } else {
        ends[section - 1] + 1
    };
    let mut slot = 0;
    for (at, one) in seen.iter().enumerate().take(ends[section]).skip(begins) {
        if !matches!(one.line, Line::Card(..)) {
            continue;
        }
        let is_over = match one.middle {
            Some(middle) => middle < pointer,
            None => at < first_seen,
        };
        if !is_over {
            return Some(((section, slot), at));
        }
        slot += 1;
    }
    Some(((section, slot), ends[section]))
}

impl Builder {
    pub(super) fn drag_to(
        &mut self,
        event: &DragMoveEvent<Carried>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pointer = event.event.position.y;
        if self.drag.is_none() {
            let id = event.drag(cx).id.clone();
            let Some(from) = self.draft.place(&id) else {
                return;
            };
            self.assistant = None;
            self.lay(window, cx);
            self.drag = Some(Drag {
                id,
                from,
                to: None,
                over: None,
                pointer,
                _scrolls: self.scrolls(window, cx),
            });
        }
        self.aim(pointer);
        cx.notify();
    }
    fn aim(&mut self, pointer: Pixels) {
        let seen: Vec<_> = self
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| {
                let bounds = self.list.bounds_for_item(at);
                Seen {
                    line,
                    middle: bounds.map(|one| f32::from(one.center().y)),
                    bottom: bounds.map(|one| f32::from(one.bottom())),
                }
            })
            .collect();
        let found = place(&seen, f32::from(pointer));
        if let Some(drag) = &mut self.drag {
            drag.pointer = pointer;
            drag.to = found.map(|(to, _)| to);
            drag.over = found.map(|(_, over)| over);
        }
    }
    /// Runs as long as a card is carried. When it was let go somewhere else, or given up, that ends here as well.
    fn scrolls(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        const STEP: Duration = Duration::from_millis(16);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(STEP).await;
                let goes_on = this.update(cx, |this, cx| {
                    if !cx.has_active_drag() {
                        this.drag = None;
                        cx.notify();
                        return false;
                    }
                    let Some(pointer) = this.drag.as_ref().map(|drag| drag.pointer) else {
                        return false;
                    };
                    let seen = this.list.viewport_bounds();
                    let (top, bottom) = (f32::from(seen.top()), f32::from(seen.bottom()));
                    let by = speed(f32::from(pointer), top, bottom) * STEP.as_secs_f32();
                    if by.abs() > 0.01 {
                        this.list.scroll_by(px(by));
                        this.aim(pointer);
                        cx.notify();
                    }
                    true
                });
                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        })
    }
    pub(super) fn drop_here(
        &mut self,
        carried: &Carried,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pressed = false;
        let Some(drag) = self.drag.take().filter(|drag| drag.id == carried.id) else {
            return;
        };
        self.touched = None;
        if let Some(to) = drag.to {
            self.take(drag.from, to, window, cx);
        }
        // What was typed before waited for the card.
        if self.dirty {
            self.wait(window, cx);
        }
        cx.notify();
    }
    /// Escape leaves the card where it was.
    pub(super) fn stop_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let carries = self.drag.take().is_some();
        if carries {
            cx.stop_active_drag(window);
            if self.dirty {
                self.wait(window, cx);
            }
            cx.notify();
        }
        carries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two sections of cards 100 high, the first with two and the second with none.
    fn lines() -> Vec<Line> {
        let card = |id: &str| Line::Card("one".into(), id.into());
        vec![
            Line::Head,
            card("a"),
            card("b"),
            Line::Add("one".into()),
            Line::Section("two".into()),
            Line::Add("two".into()),
            Line::End,
        ]
    }
    fn at(pointer: f32, hidden: usize) -> Option<((usize, usize), usize)> {
        let lines = lines();
        let seen: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(at, line)| Seen {
                line,
                middle: (at >= hidden).then_some(at as f32 * 100. + 50.),
                bottom: (at >= hidden).then_some(at as f32 * 100. + 100.),
            })
            .collect();
        place(&seen, pointer)
    }
    #[test]
    fn a_card_goes_before_the_one_whose_middle_is_under_the_pointer() {
        assert_eq!(at(20., 0), Some(((0, 0), 1)));
        assert_eq!(at(149., 0), Some(((0, 0), 1)));
        assert_eq!(at(160., 0), Some(((0, 1), 2)));
        assert_eq!(at(260., 0), Some(((0, 2), 3)));
        assert_eq!(at(450., 0), Some(((1, 0), 5)));
        assert_eq!(at(9999., 0), Some(((1, 0), 5)));
        // What was scrolled away stays above.
        assert_eq!(at(220., 2), Some(((0, 1), 2)));
        assert_eq!(at(480., 4), Some(((1, 0), 5)));
    }
    #[test]
    fn the_list_runs_only_near_its_edges() {
        assert_eq!(speed(300., 0., 600.), 0.);
        assert_eq!(speed(0., 0., 600.), -1200.);
        assert_eq!(speed(700., 0., 600.), 1200.);
        assert!(speed(560., 0., 600.) > 0. && speed(560., 0., 600.) < 1200.);
        assert_eq!(speed(3., 0., 0.), 0.);
    }
}
