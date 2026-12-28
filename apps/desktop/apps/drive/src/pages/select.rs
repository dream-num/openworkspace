//! What is chosen of the words of a PDF, over as many pages as the person drags, and the links on its pages.

use super::{
    Pages,
    text::{self, Link, To, Words},
};
use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window, canvas, div,
    fill, prelude::*, px, rgba,
};
use ows_ui::{Named, Paints, Words as _, open_link, parts::Pressed, tip::Tip};
use std::{ops::Range, sync::Arc};

/// How far the pages move with each step of a pointer that has left them.
const STEP: f32 = 24.;
/// Beyond the last letter of any page.
const END: usize = usize::MAX;

/// A place between two letters of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Caret {
    page: usize,
    at: usize,
}

/// What is chosen: from where the person began to where they are.
#[derive(Default)]
pub(super) struct Choice {
    pub ends: Option<(Caret, Caret)>,
    /// The pointer is held, and what is chosen follows it.
    held: bool,
    /// It goes to the clipboard as soon as all of its pages are read.
    copies: bool,
}
impl Choice {
    fn sorted(&self) -> Option<(Caret, Caret)> {
        let (a, b) = self.ends?;
        (a != b).then(|| (a.min(b), a.max(b)))
    }
    /// The letters that are chosen of a page.
    fn of(&self, page: usize, words: &Words) -> Range<usize> {
        let Some((from, to)) = self.sorted() else {
            return 0..0;
        };
        if !(from.page..=to.page).contains(&page) {
            return 0..0;
        }
        let start = if page == from.page { from.at } else { 0 };
        let end = if page == to.page { to.at } else { END };
        let end = end.min(words.len());
        start.min(end)..end
    }
}

impl Pages {
    /// Where a point of the window is on the pages, the nearest one if it is on none.
    fn point(&self, at: Point<Pixels>) -> Option<(usize, f32, f32)> {
        let places = self.places.borrow();
        let far = |place: &Bounds<Pixels>| {
            let far = (place.top() - at.y).max(at.y - place.bottom());
            f32::from(far).max(0.)
        };
        let (page, place) = places
            .iter()
            .min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))?;
        let (inside, zoom) = (at - place.origin, self.zoom());
        Some((
            *page,
            f32::from(inside.x) / zoom,
            f32::from(inside.y) / zoom,
        ))
    }
    fn caret(&self, at: Point<Pixels>) -> Option<Caret> {
        let (page, x, y) = self.point(at)?;
        let at = self.words.get(&page).map_or(0, |words| words.caret(x, y));
        Some(Caret { page, at })
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some((page, x, y)) = self.point(event.position) else {
            return;
        };
        if event.click_count > 1 {
            // Twice takes a word, three times its line.
            if let Some(words) = self.words.get(&page) {
                let of = words.around(x, y, event.click_count > 2);
                let caret = |at| Caret { page, at };
                self.choice.ends = Some((caret(of.start), caret(of.end)));
            }
        } else if let Some(caret) = self.caret(event.position) {
            let from = self.choice.ends.filter(|_| event.modifiers.shift);
            self.choice.ends = Some((from.map_or(caret, |(from, _)| from), caret));
            self.choice.held = true;
        }
        cx.notify();
    }
    fn follow(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let seen = self.scroll.bounds();
        let beyond = (event.position.y - seen.bottom()).max(px(0.))
            - (seen.top() - event.position.y).max(px(0.));
        if beyond != px(0.) {
            let step = f32::from(beyond).clamp(-STEP, STEP);
            self.scroll_by(step);
        }
        if let (Some((from, _)), Some(to)) = (self.choice.ends, self.caret(event.position)) {
            self.choice.ends = Some((from, to));
        }
        cx.notify();
    }

    /// The keys of a page: what is chosen is copied, everything is chosen, and words are looked for. Says whether it was
    /// one of them.
    pub fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            let was_there = self.is_finding() || self.choice.sorted().is_some();
            if self.is_finding() {
                self.close_find(window, cx);
            } else {
                self.choice.ends = None;
            }
            cx.notify();
            return was_there;
        }
        if !event.keystroke.modifiers.secondary(cx) {
            return false;
        }
        match key {
            "c" => self.copy(cx),
            "a" => {
                let last = self.sizes.len().saturating_sub(1);
                self.choice.ends = Some((
                    Caret { page: 0, at: 0 },
                    Caret {
                        page: last,
                        at: END,
                    },
                ));
                cx.notify();
            }
            "f" => self.open_find(window, cx),
            _ => return false,
        }
        true
    }

    /// Copies what is chosen. Pages that nobody has seen yet are read first.
    fn copy(&mut self, cx: &mut Context<Self>) {
        let Some((from, to)) = self.choice.sorted() else {
            return;
        };
        if (from.page..=to.page).any(|page| !self.words.contains_key(&page)) {
            self.choice.copies = true;
            return self.read_rest(cx);
        }
        let said = |page: usize| {
            let words = &self.words[&page];
            words.said(self.choice.of(page, words))
        };
        let text = (from.page..=to.page)
            .map(said)
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text.trim().to_owned()));
    }
    /// All pages are read now.
    pub(super) fn copy_late(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.choice.copies) {
            self.copy(cx);
        }
    }

    fn follow_link(&mut self, to: &To, window: &mut Window, cx: &mut Context<Self>) {
        // One who drags over a link chooses its words.
        if self.choice.sorted().is_some() {
            return;
        }
        let page = match to {
            To::Address(address) => return open_link(address, window, cx),
            To::Page(page) => Some(*page),
            To::Named(name) => text::named(&self.pdf, name),
        };
        if let Some(page) = page {
            self.go_to(page, cx);
        }
    }

    /// What lies over the picture of a page: what is chosen and found, and its links.
    pub(super) fn draw_over(&self, page: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let words = self.words.get(&page).cloned();
        let zoom = self.zoom();
        let marks = words
            .iter()
            .flat_map(|words| self.marks(page, words))
            .collect::<Vec<_>>();
        let places = self.places.clone();
        let over = canvas(
            move |bounds, _, _| places.borrow_mut().push((page, bounds)),
            move |bounds, _, window, _| {
                for (spot, color) in marks {
                    window.paint_quad(fill(on(bounds, spot, zoom), color));
                }
            },
        );
        let links = words
            .iter()
            .flat_map(|words| words.links.iter().enumerate());
        let links: Vec<_> = links
            .map(|(at, link)| self.draw_link(page, at, link, zoom, cx))
            .collect();
        let has_text = words.as_ref().is_some_and(|words| words.len() > 0);
        let ground = div()
            .id(("words", page))
            .absolute()
            .inset_0()
            .when(has_text, |area| area.cursor_text())
            .child(over.size_full())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press));
        std::iter::once(ground.into_any_element())
            .chain(links)
            .collect()
    }

    fn marks(&self, page: usize, words: &Arc<Words>) -> Vec<(text::Spot, Hsla)> {
        // Paper is white, in the dark as well, and what is marked on it looks the same in both.
        let (found, here, chosen) = (rgba(0xfbbc0466), rgba(0xfa7b1773), rgba(0x1a73e84d));
        let hits = self.hits_on(page).flat_map(|(of, is_here)| {
            let color = if is_here { here } else { found };
            words
                .spots(of)
                .into_iter()
                .map(move |spot| (spot, color.into()))
        });
        let chosen_of = words.spots(self.choice.of(page, words)).into_iter();
        hits.chain(chosen_of.map(|spot| (spot, chosen.into())))
            .collect()
    }

    fn draw_link(
        &self,
        page: usize,
        at: usize,
        link: &Link,
        zoom: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (spot, to) = (link.spot, link.to.clone());
        let name = format!("link {} {}", page + 1, at + 1);
        let page_of = |page: usize| {
            let number = [("number", (page + 1).into())];
            cx.text_with("ui.passage.page", &number)
        };
        // A picture that leads somewhere has no words of its own.
        let said = match &link.to {
            _ if !link.words.is_empty() => link.words.clone().into(),
            To::Address(address) => address.clone().into(),
            To::Page(page) => page_of(*page),
            To::Named(name) => text::named(&self.pdf, name)
                .map(page_of)
                .unwrap_or_default(),
        };
        let area = div()
            .id(SharedString::from(name.clone()))
            .absolute()
            .left(px(spot.left * zoom))
            .top(px(spot.top * zoom))
            .w(px((spot.right - spot.left) * zoom))
            .h(px((spot.bottom - spot.top) * zoom))
            .aria_label(said)
            .pressed(cx.paint().focus_ring)
            .on_click(cx.listener(move |this, _, window, cx| this.follow_link(&to, window, cx)));
        // It is seen where it leads before it is followed.
        let area = match &link.to {
            To::Address(address) => area.tip(address.clone()),
            _ => area,
        };
        area.named(name).into_any_element()
    }

    /// Follows the pointer while it is held, wherever it goes.
    pub(super) fn draw_hold(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let view = cx.entity();
        self.choice.held.then(|| {
            let follows = move |_, _, window: &mut Window, _: &mut App| {
                let moving = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moving.update(cx, |this, cx| this.follow(event, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    // A link asks whether something was chosen, so it is let go before.
                    if phase.capture() {
                        view.update(cx, |this, _| this.choice.held = false);
                    }
                });
            };
            canvas(|_, _, _| {}, follows)
                .absolute()
                .size_0()
                .into_any_element()
        })
    }
}

/// A place of a page in the window.
fn on(page: Bounds<Pixels>, spot: text::Spot, zoom: f32) -> Bounds<Pixels> {
    let corner = |x: f32, y: f32| page.origin + gpui::point(px(x * zoom), px(y * zoom));
    Bounds::from_corners(corner(spot.left, spot.top), corner(spot.right, spot.bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_chosen_goes_over_pages_and_either_way() {
        let caret = |page, at| Caret { page, at };
        let words = super::super::tests::words();
        let choice = Choice {
            ends: Some((caret(2, 3), caret(0, 1))),
            ..Default::default()
        };
        let all = words.len();
        assert_eq!(choice.of(0, &words), 1..all);
        assert_eq!(choice.of(1, &words), 0..all);
        assert_eq!(choice.of(2, &words), 0..3);
        assert_eq!(choice.of(3, &words), 0..0);
        assert_eq!(Choice::default().of(0, &words), 0..0);
    }
}
