//! Who has read what one wrote. The messages in sight are asked about together, every few seconds while the window is
//! in front, and the mark at a message opens the list of its readers.

use crate::{
    marks::outside,
    new::reach,
    style::Fill,
    timeline::{Row, Timeline},
    wire::Post,
};
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, EventEmitter, FocusHandle, IntoElement, KeyDownEvent,
    ParentElement, PathBuilder, Pixels, Point, Render, ScrollHandle, SharedString, Styled, Window,
    canvas, div, point, prelude::*, px,
};
use gpui_component::{scroll::ScrollableElement, tooltip::Tooltip};
use ows_api::chat;
use ows_ui::{
    Calls, Loaded, Named, Paints, Words, Workspace,
    frame::inner,
    parts::{Pressed, column, failed, lifted, row, symbol, waiting},
    people::person,
    pieces::{tab, tabs},
    who::{self, Card},
};
use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

const AGAIN: Duration = Duration::from_secs(5);
/// The workspace answers for this many messages at once.
const TOGETHER: usize = 100;

#[derive(Default)]
pub struct Receipts {
    /// How many read each message. In a conversation of two it is one or none.
    counts: HashMap<String, i64>,
    off: bool,
}

impl Timeline {
    /// Keeps asking while the timeline is there. A conversation whose organization has no receipts is left alone.
    pub fn watch_receipts(&mut self, window: &Window, cx: &mut Context<Self>) {
        let kinds = matches!(self.room.kind(), "direct" | "group" | "space");
        if !kinds || self.room.receipts_available == Some(false) {
            self.receipts.off = true;
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let asked = this.update_in(cx, |this, window, cx| {
                    if window.is_window_active() {
                        this.ask_receipts(cx);
                    }
                    this.receipts.off
                });
                if asked.unwrap_or(true) {
                    return;
                }
                cx.background_executor().timer(AGAIN).await;
            }
        })
        .detach();
    }
    pub fn ask_receipts(&mut self, cx: &mut Context<Self>) {
        let me = &Workspace::of(cx).me.user.id;
        // A list that stands at its end says that it begins after its last row.
        let last = self.rows.len().saturating_sub(TOGETHER);
        let first = self.list.logical_scroll_top().item_ix.min(last);
        let shown = self.rows.iter().skip(first).take(TOGETHER);
        let shown = shown.filter_map(|row| match row {
            Row::Post { id, .. } => self.post(id),
            _ => None,
        });
        let shown = shown.filter(|post| post.is_mine(me) && post.is_whole());
        let messages: Vec<_> = shown.map(|post| post.id.clone()).collect();
        if messages.is_empty() {
            return;
        }
        let direct = self.room.kind() == "direct";
        let input = chat::ReceiptListInput {
            conversation: self.room.id.clone(),
            messages,
            summary: (!direct).then_some(true),
            ..Default::default()
        };
        cx.call::<chat::ReceiptList>(input, |this, answer, cx| {
            let Ok(found) = answer else { return };
            this.receipts.off = found.disabled;
            let seen = found.seen.into_iter().map(|id| (id, 1));
            let counted = found
                .counts
                .into_iter()
                .flatten()
                .map(|one| (one.message, one.count));
            this.receipts.counts.extend(seen.chain(counted));
            cx.notify();
        });
    }

    /// The mark at a message of one's own, as quiet as the time it stands beside: a ring once it is sent, with a check
    /// in it once everyone has read it, and between them how many did.
    pub fn receipt(&self, post: &Post, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let mine = post.is_mine(&Workspace::of(cx).me.user.id) && post.is_whole();
        if !mine || self.receipts.off || self.room.kind() == "self" {
            return None;
        }
        let count = self.receipts.counts.get(&post.id).copied();
        let direct = self.room.kind() == "direct";
        let read = count.is_some_and(|count| count > 0);
        let color = if read {
            paint.success
        } else {
            paint.on_surface_variant
        };
        // A ring, in which stands how many have read it or, between two people, that the other one has.
        let ring = row()
            .flex_none()
            .justify_center()
            .rounded_full()
            .border(px(1.5))
            .border_color(color);
        let ring = if direct {
            let check = read.then(|| symbol("check").size(px(12.)));
            ring.size(px(16.)).children(check)
        } else {
            let count = count.map_or_else(|| "\u{2026}".to_owned(), |count| count.to_string());
            ring.min_w(px(20.))
                .h(px(20.))
                .px(px(2.))
                .text_size(px(11.))
                .line_height(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(count)
        };
        // It is as high as a line of words with its bubble. Beside words alone it stands in their line.
        let bare = self.layout().style.own == Fill::None && !post.text.is_empty();
        let mark = row()
            .id(SharedString::from(format!("receipt {}", post.id)))
            .relative()
            .flex_none()
            .justify_center()
            .size(px(if direct { 28. } else { 32. }))
            .when(bare, |mark| mark.my(px(-6.)))
            .text_color(color)
            .child(ring);
        if direct {
            let label = cx.text(if read {
                "chat.receipts.read"
            } else {
                "chat.receipts.pending"
            });
            let mark =
                mark.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx));
            return Some(
                mark.named(if read { "read" } else { "not-read" })
                    .into_any_element(),
            );
        }
        let label = match count {
            Some(count) => cx.text_with("chat.receipts.count", &[("count", count.into())]),
            None => cx.text("chat.receipts.show"),
        };
        let id = post.id.clone();
        // Where the mark stands, for the list that points at it.
        let place: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let kept = place.clone();
        let measure = canvas(move |place, _, _| kept.set(place), |_, _, _, _| {});
        let mark = mark
            .child(measure.absolute().size_full())
            .rounded_full()
            .cursor_pointer()
            .hover(|mark| mark.bg(paint.state_hover))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                let stand = Stand::at(place.get(), inner(window));
                this.open_readers(&id, stand, window, cx);
            }));
        // While the list is open it says as much as the hint.
        let mark = if self.holds(&post.id) {
            mark
        } else {
            mark.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        };
        let name = count.map_or_else(|| "readers".to_owned(), |count| format!("readers {count}"));
        Some(mark.named(name).into_any_element())
    }

    pub fn open_readers(
        &mut self,
        id: &str,
        stand: Stand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (room, message) = (self.room.id.clone(), id.to_owned());
        let readers = cx.new(|cx| Readers::new(room, message, stand, cx));
        readers.read(cx).focus.clone().focus(window, cx);
        let gone = cx.subscribe(&readers, |this, _, _: &gpui::DismissEvent, cx| {
            this.let_go(cx)
        });
        self.hold(id, stand.at, readers.into(), vec![gone], cx);
        self.held_by(stand.by);
    }
}

/// How wide the list is, how high at most, and how far it stands from what it points at.
const WIDE: f32 = 320.;
const HIGH: f32 = 480.;
const AWAY: f32 = 10.;
/// How high its head is, one of its lines, and the room around them.
const HEAD: f32 = 52.;
const LINE: f32 = 44.;
const ROUND: f32 = 8.;

/// Where the list stands: beside the mark it belongs to, and points at it; or where a menu was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    at: Point<Pixels>,
    by: Anchor,
    most: Pixels,
    /// The mark's middle.
    mark: Option<Point<Pixels>>,
}
impl Stand {
    /// At the left of the mark. Without room there, under it, or over it where more is free.
    fn at(mark: Bounds<Pixels>, window: Bounds<Pixels>) -> Self {
        let middle = mark.center();
        let here = |at, by, most: Pixels| Self {
            at,
            by,
            most: most.min(px(HIGH)),
            mark: Some(middle),
        };
        if mark.left() - window.left() >= px(WIDE + AWAY + 8.) {
            let at = point(mark.left() - px(AWAY), middle.y);
            return here(at, Anchor::RightCenter, window.size.height - px(16.));
        }
        let gap = px(AWAY + 8.);
        let (over, under) = (
            mark.top() - window.top() - gap,
            window.bottom() - mark.bottom() - gap,
        );
        if under >= px(240.) || under >= over {
            let at = point(middle.x, mark.bottom() + px(AWAY));
            here(at, Anchor::TopCenter, under)
        } else {
            let at = point(middle.x, mark.top() - px(AWAY));
            here(at, Anchor::BottomCenter, over)
        }
    }
    /// Where a menu stood, whose entry led to it.
    pub fn there(at: Point<Pixels>) -> Self {
        Self {
            at,
            by: Anchor::TopLeft,
            most: px(HIGH),
            mark: None,
        }
    }
}

/// The list of those who read a message, and of those who did not yet.
struct Readers {
    room: String,
    message: String,
    stand: Stand,
    /// Where the list was drawn: whoever is in it has their card beside it.
    sheet: who::Place,
    unread: bool,
    people: Loaded<Vec<chat::receipt_list::Reader>>,
    totals: Option<chat::receipt_list::Totals>,
    next: Option<String>,
    /// More of them are being read.
    busy: bool,
    /// The organization turned receipts off meanwhile.
    off: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
}
impl EventEmitter<gpui::DismissEvent> for Readers {}
impl Readers {
    fn new(room: String, message: String, stand: Stand, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            room,
            message,
            stand,
            sheet: who::Place::default(),
            unread: false,
            people: Loaded::Waiting,
            totals: None,
            next: None,
            busy: false,
            off: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        };
        this.read(None, cx);
        this
    }
    fn read(&mut self, after: Option<String>, cx: &mut Context<Self>) {
        let more = after.is_some();
        if !more {
            self.people = Loaded::Waiting;
        }
        self.busy = true;
        self.next = None;
        let unread = self.unread;
        let input = chat::ReceiptListInput {
            conversation: self.room.clone(),
            messages: vec![self.message.clone()],
            status: Some(if unread { "unread" } else { "read" }.into()),
            after,
            ..Default::default()
        };
        cx.call::<chat::ReceiptList>(input, move |this, answer, _| {
            if this.unread != unread {
                return;
            }
            this.busy = false;
            match answer {
                Ok(found) => {
                    this.off = found.disabled;
                    let page = if unread {
                        found.unread.unwrap_or_default()
                    } else {
                        found.readers
                    };
                    this.totals = found.totals.or(this.totals.take());
                    this.next = found.next;
                    match this.people.ready_mut().filter(|_| more) {
                        Some(people) => people.extend(page),
                        None => this.people = Loaded::Ready(page),
                    }
                }
                Err(error) => this.people = Loaded::Failed(error),
            }
        });
    }
    /// The next of them, as soon as one is near the end of those who are there.
    fn read_on(&mut self, cx: &mut Context<Self>) {
        let left = self.scroll.max_offset().y + self.scroll.offset().y;
        if self.busy || left >= px(100.) {
            return;
        }
        if let Some(next) = self.next.take() {
            self.read(Some(next), cx);
        }
    }
    /// How many of them there are, large, and what they did.
    fn tab(&self, unread: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (name, label) = if unread {
            ("readers-unread", "chat.unread")
        } else {
            ("readers-read", "chat.receipts.read")
        };
        let total = self.totals.as_ref();
        let total = total.map(|totals| if unread { totals.unread } else { totals.read });
        let total = total.map_or_else(|| "\u{2026}".to_owned(), |total| total.to_string());
        let label = cx.text(label);
        let number = div()
            .text_size(px(24.))
            .line_height(px(24.))
            .font_weight(gpui::FontWeight::BOLD)
            .child(total.clone());
        tab(name, "", self.unread == unread, cx)
            .flex_1()
            .h(px(HEAD))
            .justify_center()
            .aria_label(format!("{total} {label}"))
            .child(number)
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.unread = unread;
                this.scroll = ScrollHandle::new();
                this.read(None, cx);
                cx.notify();
            }))
            .named(name)
    }
    fn line(
        &self,
        one: &chat::receipt_list::Reader,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let reader = one.clone();
        let picture = one.picture.clone();
        let outside = (one.external == Some(true)).then(|| outside(cx.text("chat.external"), cx));
        row()
            .id(SharedString::from(one.id.clone()))
            .relative()
            .flex_none()
            .h(px(LINE))
            .px(px(8.))
            .gap(px(12.))
            .rounded(px(8.))
            .pressed(cx.paint().focus_ring)
            .hover(|line| line.bg(cx.paint().state_hover))
            .child(person(&one.id, one.name.clone(), picture.clone(), 32., cx).plain())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(one.name.clone())),
            )
            .children(outside)
            // The whole line is theirs: resting on it opens the card, and a press the conversation with them.
            .child(who::rests_beside(
                Card::person(&one.id, &one.name).picture(picture),
                self.sheet.clone(),
            ))
            .on_click(cx.listener(move |_, _, window, cx| {
                cx.emit(gpui::DismissEvent);
                let own = reader.id == Workspace::of(cx).me.user.id;
                let found = chat::recipient_search::Result {
                    kind: if own { "me" } else { "member" }.into(),
                    name: reader.name.clone(),
                    id: Some(reader.id.clone()),
                    ..Default::default()
                };
                reach(found, window, cx);
            }))
            .named(format!("reader {}", one.name))
    }
    /// The corner of the sheet that points at the mark, painted over its edge.
    fn pointer(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (mark, by) = (self.stand.mark?, self.stand.by);
        let paint = cx.paint();
        let draw = move |sheet: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            const HALF: Pixels = px(7.);
            // Along the edge as far as the sheet is straight there.
            let along = |at: Pixels, from: Pixels, to: Pixels| {
                at.clamp(from + px(19.), (to - px(19.)).max(from + px(19.)))
            };
            let [from, tip, to] = match by {
                Anchor::RightCenter => {
                    let (x, y) = (sheet.right(), along(mark.y, sheet.top(), sheet.bottom()));
                    [point(x, y - HALF), point(x + HALF, y), point(x, y + HALF)]
                }
                Anchor::TopCenter => {
                    let (x, y) = (along(mark.x, sheet.left(), sheet.right()), sheet.top());
                    [point(x - HALF, y), point(x, y - HALF), point(x + HALF, y)]
                }
                _ => {
                    let (x, y) = (along(mark.x, sheet.left(), sheet.right()), sheet.bottom());
                    [point(x - HALF, y), point(x, y + HALF), point(x + HALF, y)]
                }
            };
            // The ground goes one pixel into the sheet, over the line along its edge.
            let into = |at: Point<Pixels>| match by {
                Anchor::RightCenter => point(at.x - px(1.), at.y),
                Anchor::TopCenter => point(at.x, at.y + px(1.)),
                _ => point(at.x, at.y - px(1.)),
            };
            let mut ground = PathBuilder::fill();
            ground.move_to(into(from));
            ground.line_to(from);
            ground.line_to(tip);
            ground.line_to(to);
            ground.line_to(into(to));
            ground.close();
            let mut line = PathBuilder::stroke(px(1.));
            line.move_to(from);
            line.line_to(tip);
            line.line_to(to);
            if let (Ok(ground), Ok(line)) = (ground.build(), line.build()) {
                window.paint_path(ground, paint.surface);
                window.paint_path(line, paint.outline_variant);
            }
        };
        Some(canvas(|_, _, _| {}, draw).absolute().inset_0())
    }
}
impl Render for Readers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.read_on(cx);
        let paint = cx.paint();
        let says = |words: SharedString| {
            div()
                .px(px(16.))
                .py(px(24.))
                .text_center()
                .text_color(paint.on_surface_variant)
                .child(words)
        };
        let body = match &self.people {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(None, cx)), cx)
                    .into_any_element()
            }
            Loaded::Ready(people) if people.is_empty() => says(cx.text(if self.unread {
                "chat.receipts.emptyUnread"
            } else {
                "chat.receipts.empty"
            }))
            .into_any_element(),
            Loaded::Ready(people) => {
                let lines: Vec<_> = people.iter().map(|one| self.line(one, cx)).collect();
                column().p(px(ROUND)).children(lines).into_any_element()
            }
        };
        // Both lists are as high as the longer one, so that nothing jumps from one to the other.
        let lines = self.totals.as_ref();
        let lines = lines.map_or(2, |totals| totals.read.max(totals.unread).clamp(2, 10));
        let high = px(2. * ROUND + lines as f32 * LINE);
        let high = high.min(self.stand.most - px(HEAD + 3.));
        let whole = div()
            .track_focus(&self.focus)
            .relative()
            .occlude()
            .on_mouse_down_out(cx.listener(|_, _, window, cx| {
                if !who::is_on(window, cx) {
                    cx.emit(gpui::DismissEvent);
                }
            }))
            .child({
                let sheet = self.sheet.clone();
                canvas(move |place, _, _| sheet.set(place), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
            })
            .on_key_down(cx.listener(|_, press: &KeyDownEvent, _, cx| {
                if press.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(gpui::DismissEvent);
                }
            }));
        let sheet = column()
            .w(px(WIDE))
            .rounded(px(12.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .shadow(lifted());
        if self.off {
            let words = says(cx.text("chat.receipts.forcedOff"));
            return whole.child(sheet.child(words)).named("readers-list");
        }
        let sheet = sheet
            .child(
                tabs(cx)
                    .h(px(HEAD + 1.))
                    .px(px(ROUND))
                    .gap(px(4.))
                    .aria_label(cx.text("chat.receipts.title"))
                    .child(self.tab(false, cx))
                    .child(self.tab(true, cx)),
            )
            .child(
                div()
                    .relative()
                    .h(high)
                    .child(
                        div()
                            .id("readers-lines")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(body),
                    )
                    .vertical_scrollbar(&self.scroll),
            );
        // The corner lies over the line around the sheet, which is drawn after all that is in it.
        whole
            .child(sheet)
            .children(self.pointer(cx))
            .named("readers-list")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn mark(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(32.), px(32.)))
    }

    #[test]
    fn the_list_stands_beside_the_mark_or_where_there_is_room() {
        let window = Bounds::new(point(px(0.), px(0.)), size(px(900.), px(700.)));
        let stand = Stand::at(mark(500., 300.), window);
        assert_eq!(stand.by, Anchor::RightCenter);
        assert_eq!(stand.at, point(px(490.), px(316.)));
        assert_eq!(stand.most, px(HIGH));
        // No room at its left: under it, and over it near the foot of the window.
        let stand = Stand::at(mark(200., 100.), window);
        assert_eq!((stand.by, stand.at.y), (Anchor::TopCenter, px(142.)));
        let stand = Stand::at(mark(200., 600.), window);
        assert_eq!((stand.by, stand.at.y), (Anchor::BottomCenter, px(590.)));
        let low = Bounds::new(point(px(0.), px(0.)), size(px(900.), px(400.)));
        let stand = Stand::at(mark(200., 100.), low);
        assert_eq!((stand.by, stand.most), (Anchor::TopCenter, px(250.)));
    }
}
