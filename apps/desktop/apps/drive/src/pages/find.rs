//! Looks for words in a PDF, over all of its pages: the ones nobody has seen are read for it.

use super::{
    Pages,
    text::{Reader, Words},
};
use futures_channel::mpsc;
use futures_util::StreamExt;
use gpui::{AnyElement, AppContext, Context, Entity, Subscription, Window, div, prelude::*, px};
use gpui_component::{
    Disableable,
    input::{Escape, InputEvent, InputState},
};
use ows_ui::{
    Named, Paints, Sides, Words as _,
    parts::{icon_button, quiet, row, small_input},
    work,
    written::seeks,
};
use std::{ops::Range, sync::Arc};

/// How far from the top a word that was found stands.
const TOP: f32 = 120.;

pub(super) struct Find {
    words: Entity<InputState>,
    /// The page and the letters of each place, in the order of the file.
    hits: Vec<(usize, Range<usize>)>,
    /// Which of them is shown.
    at: usize,
    _typed: Subscription,
}

impl Pages {
    pub(super) fn is_finding(&self) -> bool {
        self.find.is_some()
    }
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = match &self.find {
            Some(find) => find.words.clone(),
            None => {
                let hint = cx.text("drive.pages.findWords");
                let words = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
                let typed = cx.subscribe(&words, |this: &mut Self, _, event, cx| match event {
                    InputEvent::Change => this.look(cx),
                    InputEvent::PressEnter { shift, .. } => {
                        this.go_on(if *shift { -1 } else { 1 }, cx);
                    }
                    _ => {}
                });
                self.find = Some(Find {
                    words: words.clone(),
                    hits: vec![],
                    at: 0,
                    _typed: typed,
                });
                words
            }
        };
        words.update(cx, |words, cx| words.focus(window, cx));
        cx.notify();
    }
    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The places found on a page, and whether one is the one that is shown.
    pub(super) fn hits_on(&self, page: usize) -> impl Iterator<Item = (Range<usize>, bool)> {
        let find = self.find.as_ref();
        let hits = find
            .into_iter()
            .flat_map(|find| find.hits.iter().enumerate());
        let at = find.map_or(0, |find| find.at);
        hits.filter(move |(_, hit)| hit.0 == page)
            .map(move |(turn, hit)| (hit.1.clone(), turn == at))
    }

    /// Looks through the pages that are read, and has the others read.
    fn look(&mut self, cx: &mut Context<Self>) {
        let first = self.page();
        let Some(find) = &mut self.find else {
            return;
        };
        let asked = find.words.read(cx).value();
        let mut pages: Vec<_> = self.words.iter().collect();
        pages.sort_by_key(|(page, _)| **page);
        let hits = pages
            .into_iter()
            .flat_map(|(page, words)| words.find(&asked).into_iter().map(move |of| (*page, of)));
        find.hits = hits.collect();
        // One goes on from where one reads.
        find.at = find.hits.iter().position(|hit| hit.0 >= first).unwrap_or(0);
        self.show_hit(cx);
        if !asked.trim().is_empty() {
            self.read_rest(cx);
        }
        cx.notify();
    }
    /// Shows the next place, or the one before.
    fn go_on(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(find) = self.find.as_mut().filter(|find| !find.hits.is_empty()) {
            let count = find.hits.len() as isize;
            find.at = (find.at as isize + by).rem_euclid(count) as usize;
            self.show_hit(cx);
        }
    }
    fn show_hit(&mut self, cx: &mut Context<Self>) {
        let hit = self.find.as_ref().and_then(|find| find.hits.get(find.at));
        if let Some((page, of)) = hit.cloned()
            && let Some(words) = self.words.get(&page)
            && let Some(spot) = words.spots(of).first().copied()
        {
            self.show(page, spot, TOP, cx);
        }
        cx.notify();
    }

    /// Takes the words of a page. What is looked for may stand among them.
    pub(super) fn take_words(&mut self, page: usize, words: Arc<Words>, cx: &mut Context<Self>) {
        if self.words.insert(page, words.clone()).is_some() {
            return;
        }
        if let Some(find) = &mut self.find {
            let asked = find.words.read(cx).value();
            let was_empty = find.hits.is_empty();
            let shown = find.hits.get(find.at).cloned();
            let found = words.find(&asked);
            find.hits.extend(found.into_iter().map(|of| (page, of)));
            find.hits.sort_by_key(|(page, of)| (*page, of.start));
            // What is shown stays what is shown.
            find.at = find
                .hits
                .iter()
                .position(|hit| Some(hit) == shown.as_ref())
                .unwrap_or(0);
            if was_empty && !find.hits.is_empty() {
                self.show_hit(cx);
            }
        }
    }

    /// Reads the pages nobody has seen, on a thread of its own: a book takes its time.
    pub(super) fn read_rest(&mut self, cx: &mut Context<Self>) {
        let all = 0..self.sizes.len();
        let rest: Vec<usize> = all.filter(|page| !self.words.contains_key(page)).collect();
        if self.reads.is_some() {
            return;
        }
        if rest.is_empty() {
            return self.copy_late(cx);
        }
        let pdf = self.pdf.clone();
        let (send, mut words) = mpsc::unbounded();
        // It ends with the last page, or once nobody listens.
        drop(work::apart(move || {
            let reader = Reader::new(&pdf);
            for page in rest {
                if send.unbounded_send((page, reader.read(page))).is_err() {
                    break;
                }
            }
        }));
        self.reads = Some(cx.spawn(async move |this, cx| {
            while let Some((page, words)) = words.next().await {
                let taken = this.update(cx, |this, cx| {
                    this.take_words(page, Arc::new(words), cx);
                    cx.notify();
                });
                if taken.is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.reads = None;
                this.copy_late(cx);
                cx.notify();
            });
        }));
    }

    /// The field that is typed in, how many places there are, and the ways from one to the next.
    pub(super) fn draw_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (find, paint) = (self.find.as_ref()?, cx.paint());
        let count = find.hits.len();
        let is_asked = !find.words.read(cx).value().trim().is_empty();
        let is_read = self.words.len() == self.sizes.len();
        let said = if count > 0 {
            let given = [("at", (find.at + 1).into()), ("count", count.into())];
            Some(cx.text_with("drive.pages.found", &given))
        } else if !is_asked {
            None
        } else if !is_read {
            Some(cx.text("drive.pages.finding"))
        } else if self.words.values().all(|words| words.len() == 0) {
            Some(cx.text("drive.pages.noText"))
        } else {
            Some(cx.text("drive.pages.notFound"))
        };
        let step =
            |name: &'static str, icon: &str, text: &str, by: isize, cx: &mut Context<Self>| {
                icon_button(name, icon, cx.text(text))
                    .disabled(count == 0)
                    .on_click(cx.listener(move |this, _, _, cx| this.go_on(by, cx)))
                    .named(name)
            };
        let before = step(
            "find-before",
            "keyboard_arrow_up",
            "drive.pages.findBefore",
            -1,
            cx,
        );
        let after = step(
            "find-after",
            "keyboard_arrow_down",
            "drive.pages.findAfter",
            1,
            cx,
        );
        let close = icon_button("find-close", "close", cx.text("drive.close"))
            .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx)))
            .named("find-close");
        let field = div()
            .relative()
            .w(px(200.))
            .child(small_input(seeks(&find.words, cx), cx))
            .named("find-words");
        let bar = row()
            .absolute()
            .top(px(12.))
            .ends_at(px(20.))
            .gap(px(4.))
            .p(px(6.))
            .rounded(px(8.))
            .occlude()
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .shadow_md()
            // Before the panel it stands in hears of it, which would close.
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_find(window, cx)))
            .child(field)
            .children(said.map(|said| {
                div()
                    .px(px(4.))
                    .relative()
                    .child(quiet(said, cx))
                    .named("found")
            }))
            .child(before)
            .child(after)
            .child(close);
        Some(bar.named("find-bar").into_any_element())
    }
}
