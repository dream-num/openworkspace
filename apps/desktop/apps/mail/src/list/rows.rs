//! The rows of the list: one line each where the list is wide, two where it is narrow, and under them the files.

use super::{files, star, subject};

use crate::known::Listed;
use crate::{
    Mail, View,
    act::{Act, acts},
    pages::{Key, PAGE},
    side::able,
    told,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, IntoElement, Pixels, Role,
    SharedString, Size, div, linear_color_stop, linear_gradient, prelude::*, px, size,
};
use gpui_component::{scroll::ScrollableElement, skeleton::Skeleton, v_virtual_list};
use ows_ui::{
    Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    cut::{self, Said},
    parts::{chip, column, failed, icon_button, row, symbol, waiting_rows},
    who::Knows,
};
use std::rc::Rc;

/// Before the box, and what the box and the star take, each.
const EDGE: f32 = 10.;
const MARK: f32 = 32.;
/// The line of a message, and the two that it has in a narrow list.
const LINE: f32 = 40.;
const LINES: f32 = 56.;

/// How the rows are laid out in the room that the list has.
#[derive(Clone, Copy)]
pub(super) struct Rows {
    pub narrow: bool,
    pub room: f32,
}
impl Rows {
    /// How wide the column of the senders is.
    fn sender(self) -> f32 {
        (self.room * 0.2).clamp(136., 200.)
    }
    /// Where the files begin, and how much room they have.
    fn files(self) -> (f32, f32) {
        let (from, end) = if self.narrow {
            (EDGE + 2. * MARK + 8., 12.)
        } else {
            (EDGE + 2. * MARK + self.sender() + 16., 16.)
        };
        (from, self.room - from - end)
    }
}

/// The virtual list needs one size per row, but only rows with files can vary in height.
#[derive(Default)]
pub(crate) struct Heights {
    sizes: Rc<Vec<Size<Pixels>>>,
    line: Pixels,
    extra: Vec<(usize, Pixels)>,
    ends: Vec<Pixels>,
}

impl Heights {
    pub(super) fn update(&mut self, count: usize, line: Pixels, extra: Vec<(usize, Pixels)>) {
        if self.sizes.len() == count && self.line == line && self.extra == extra {
            return;
        }
        let mut sizes = vec![size(px(0.), line); count];
        self.ends.clear();
        self.ends.resize(count.div_ceil(PAGE), px(0.));
        for &(at, more) in &extra {
            sizes[at].height += more;
            self.ends[at / PAGE] += more;
        }
        let mut added = px(0.);
        for (page, end) in self.ends.iter_mut().enumerate() {
            added += *end;
            *end = line * ((page + 1) * PAGE).min(count) as f32 + added;
        }
        self.line = line;
        self.extra = extra;
        self.sizes = Rc::new(sizes);
    }

    pub(super) fn start(&self, page: usize) -> Pixels {
        page.checked_sub(1)
            .and_then(|i| self.ends.get(i))
            .copied()
            .unwrap_or_default()
    }

    pub(super) fn page(&self, down: Pixels, room: Pixels) -> usize {
        let Some(&bottom) = self.ends.last() else {
            return 0;
        };
        // The final page can be shorter than the viewport. Allow a pixel for rounding at page boundaries.
        if down > px(0.) && down + room >= bottom - px(1.) {
            return self.ends.len() - 1;
        }
        self.ends.partition_point(|end| *end <= down + px(1.))
    }
}

/// How much higher the rows over the room have become that begins so far down.
fn grown(before: &[Size<Pixels>], now: &[Size<Pixels>], down: Pixels) -> Pixels {
    let (mut under, mut more) = (px(0.), px(0.));
    for (before, now) in before.iter().zip(now) {
        under += before.height;
        if under > down + px(1.) {
            break;
        }
        more += now.height - before.height;
    }
    more
}

impl Mail {
    /// Finds how high each row is, which says as well which of them stand on the screen.
    pub(super) fn lay_out(&mut self, rows: Rows, cx: &App) {
        let line = px(if rows.narrow { LINES } else { LINE });
        let width = rows.files().1;
        let extra = self
            .pages
            .loaded()
            .filter_map(|at| {
                let (mailbox, message) = self.pages.get(at)?;
                if message.attachments.is_none() && message.cards.is_none() {
                    return None;
                }
                let unrolled = !self.unrolled.is_empty()
                    && self
                        .unrolled
                        .contains(&(mailbox.to_owned(), message.id.clone()));
                let high = files::high(message, unrolled, width, cx);
                (high > 0.).then_some((at, px(high)))
            })
            .collect();
        let before = self.heights.sizes.clone();
        self.heights.update(self.pages.len(), line, extra);
        let heights = &self.heights.sizes;
        // The rows on the screen stay where they are when those over them turn out to have files, and are higher then.
        if !Rc::ptr_eq(&before, heights) && heights.len() == before.len() {
            let mut at = self.scroll.offset();
            let grown = grown(&before, heights, -at.y);
            if grown != px(0.) {
                at.y -= grown;
                self.scroll.set_offset(at);
            }
        }
    }

    pub(super) fn draw_rows(&mut self, rows: Rows, cx: &mut Context<Self>) -> AnyElement {
        if self.pages.len() == 0 {
            if let Some(error) = &self.problem {
                let again = cx.listener(|this, _, _, cx| {
                    this.problem = None;
                    this.refresh(cx);
                });
                return failed(error, again, cx).into_any_element();
            }
            if !self.pages.is_known() {
                return waiting_rows(8).into_any_element();
            }
            let text = match &self.view {
                View::Search(_) => "mail.web.nothingFound".to_owned(),
                View::Label(_) => "mail.web.empty.label".to_owned(),
                view => format!("mail.web.empty.{}", view.folder().unwrap_or("inbox")),
            };
            return div()
                .relative()
                .w_full()
                .pt(px(48.))
                .px(px(16.))
                .child(
                    div()
                        .mx_auto()
                        .max_w(px(560.))
                        .text_center()
                        .text_color(cx.paint().on_surface_variant)
                        .says(cx.text(&text)),
                )
                .named("nothing")
                .into_any_element();
        }
        let list = v_virtual_list(
            cx.entity(),
            "messages",
            self.heights.sizes.clone(),
            move |this: &mut Self, range, _, cx| {
                this.read_rows(range.clone(), cx);
                range
                    .map(|at| this.draw_row(at, rows, cx))
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id("rows")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(list)
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn draw_row(&self, at: usize, rows: Rows, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let height = self
            .heights
            .sizes
            .get(at)
            .map_or(px(LINE), |size| size.height);
        // The hairline between two rows is drawn in the row above it.
        let line = div()
            .id(at)
            .relative()
            .w_full()
            .h(height)
            .border_b_1()
            .border_color(paint.divider_soft);
        let Some((mailbox, message)) = self.pages.get(at) else {
            let bar = |width: f32| Skeleton::new().w(px(width)).h(px(12.)).rounded(px(4.));
            return line
                .bg(paint.surface_tonal)
                .along()
                .items_center()
                .gap(px(24.))
                .px(px(16.))
                .child(bar(120.))
                .child(bar(if rows.narrow { 160. } else { 420. }))
                .into_any_element();
        };
        let key: Key = (mailbox.to_owned(), message.id.clone());
        let chosen = self.chosen.contains(&key);
        let open = self
            .reading
            .as_ref()
            .is_some_and(|reading| reading.read(cx).is_of(&key));
        let under = self.cursor == Some(at) && self.reading.is_none();
        let held = self.view == View::Drafts && self.held.contains(&message.id);
        let subject = subject(&message.subject, cx);
        let label = format!("{} {subject}", self.who(message, cx));
        let lit = chosen || open;
        // What is read stands back a little behind what is not.
        let (ground, ink) = if lit {
            (paint.primary_container, paint.on_primary_container)
        } else if message.unread {
            (paint.surface, paint.on_surface)
        } else {
            (
                paint.surface.blend(paint.on_surface.opacity(0.025)),
                paint.on_surface,
            )
        };
        let line = line
            .group("message")
            .role(Role::Button)
            .aria_label(SharedString::from(label))
            .cursor_pointer()
            .bg(ground)
            .text_color(ink)
            .when(held, |line| line.opacity(0.5))
            .on_click(cx.listener({
                let key = key.clone();
                move |this, event: &ClickEvent, window, cx| {
                    let keys = event.modifiers();
                    if keys.shift {
                        this.choose_to(at, cx);
                    } else if keys.platform || keys.control {
                        this.turn_chosen(key.clone(), cx);
                        this.cursor = Some(at);
                    } else {
                        this.press_message(key.clone(), window, cx);
                    }
                }
            }));
        // Under the pointer the row has a line around it, and the one the keys act on has it in the color of the focus.
        let around = div().absolute().top_0().at_start().at_end().bottom(px(-1.));
        let around = if under {
            around.border_1().border_color(paint.focus_ring)
        } else {
            around
                .border_1()
                .border_color(gpui::transparent_black())
                .group_hover("message", |line| line.border_color(paint.outline_variant))
        };
        let words = if rows.narrow {
            self.draw_narrow(message, lit, cx)
        } else {
            self.draw_wide(&key, message, rows, lit, cx)
        };
        let high = if rows.narrow { LINES } else { LINE };
        // What is not pointed at shows its box and its star paler.
        let pale = |mark: Div, holds: bool, share: f32| {
            mark.w(px(MARK))
                .h(px(LINE))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .when(!holds, |mark| {
                    mark.opacity(share)
                        .group_hover("message", |mark| mark.opacity(1.))
                })
        };
        let starred = message.starred == Some(true);
        let (from, room) = rows.files();
        let files = self.draw_files(&key, message, lit, cx);
        line.child(around)
            .child(
                row()
                    .h(px(high))
                    .ps(px(EDGE))
                    .when(rows.narrow, |line| line.items_start())
                    .child(pale(
                        self.draw_tick(&key, message, chosen, cx),
                        chosen,
                        0.64,
                    ))
                    .children(
                        self.draw_star(&key, message, cx)
                            .map(|star| pale(star, starred, 0.66)),
                    )
                    .child(words)
                    .relative()
                    .named(format!("message {}", message.subject)),
            )
            .children(files.map(|files| files.ms(px(from)).w(px(room))))
            .child(self.draw_quick(&key, message, ground, high, cx))
            .into_any_element()
    }

    /// Who a line is about: who wrote it, or whom it was written to.
    fn who(&self, message: &Listed, cx: &App) -> String {
        if !matches!(self.view, View::Sent | View::Drafts) {
            return told::who(&message.from).0;
        }
        let to = if message.to.is_empty() {
            cx.text("mail.web.noRecipients").to_string()
        } else {
            told::names(&message.to)
        };
        cx.text_with("mail.web.toWhom", &[("to", to.into())])
            .to_string()
    }

    /// The sender's name shows their card on hover. A press still opens the message.
    fn draw_who(&self, message: &Listed, cx: &App) -> Div {
        let name = Said::new(&self.who(message, cx)).weight(weight(message));
        if matches!(self.view, View::Sent | View::Drafts) {
            return cut::line([name]);
        }
        let card = told::card(&message.from);
        let shown = row()
            .relative()
            .min_w_0()
            .child(div().min_w_0().child(cut::cut_of([name])))
            .knows(card)
            .named(format!("sender {}", message.subject));
        row().flex_1().min_w_0().child(shown)
    }

    fn draw_tick(&self, key: &Key, message: &Listed, chosen: bool, cx: &mut Context<Self>) -> Div {
        let given = [("subject", (&message.subject).into())];
        let own = key.clone();
        div()
            .relative()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Checkbox::new("choose")
                    .accessibility_label(cx.text_with("mail.files.select", &given))
                    .checked(chosen)
                    .on_change(cx.listener(move |this, _: &bool, _, cx| {
                        cx.stop_propagation();
                        this.turn_chosen(own.clone(), cx);
                    })),
            )
            .named(format!("tick {}", message.subject))
    }

    fn draw_star(&self, key: &Key, message: &Listed, cx: &mut Context<Self>) -> Option<Div> {
        let mailbox = self.mailbox_of(&key.0)?;
        let reason = able(mailbox, "stars").err();
        let on = message.starred == Some(true);
        let text = if on {
            "mail.web.unstar"
        } else {
            "mail.web.star"
        };
        let title = reason
            .clone()
            .flatten()
            .map_or(cx.text(text), SharedString::from);
        Some(
            star(on, title, reason.is_some(), cx, {
                let key = key.clone();
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.star(key.clone(), !on, window, cx);
                })
            })
            .named(format!("star {}", message.subject)),
        )
    }

    /// What can be done with the message lies over the time while the pointer is on its row.
    fn draw_quick(
        &self,
        key: &Key,
        message: &Listed,
        ground: Hsla,
        high: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        // They lie over the time. In two lines the second one, which begins right below, stays whole.
        let (top, high) = if high > LINE {
            (4., 28.)
        } else {
            (1., LINE - 2.)
        };
        let quick = acts(self.mailbox_of(&key.0), &self.view, message.unread);
        let quick: Vec<_> = quick
            .into_iter()
            .filter(|act| *act != Act::Spam)
            .map(|act| {
                let (name, icon, text) = act.looks();
                let key = key.clone();
                icon_button(name, icon, cx.text(text))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.act(vec![key.clone()], act, window, cx);
                    }))
                    .named(format!("quick {name}"))
            })
            .collect();
        let clear = linear_color_stop(ground.opacity(0.), 0.);
        let shade = linear_gradient(90., clear, linear_color_stop(ground, 1.));
        row()
            .absolute()
            .top(px(top))
            .ends_at(px(8.))
            .h(px(high))
            .opacity(0.)
            .when(!quick.is_empty(), |place| {
                place.group_hover("message", |quick| quick.opacity(1.))
            })
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().h_full().w(px(24.)).bg(shade))
            .child(
                row()
                    .h_full()
                    .gap(px(8.))
                    .pe(px(4.))
                    .bg(ground)
                    .children(quick),
            )
    }

    fn draw_wide(
        &self,
        key: &Key,
        message: &Listed,
        rows: Rows,
        lit: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let weight = weight(message);
        let quiet = if lit {
            paint.on_primary_container
        } else {
            paint.on_surface_muted
        };
        let draft = self.view == View::Drafts;
        let clip = message.has_attachment == Some(true) && !files::has(message);
        let badge = (self.pages.parts.len() > 1).then(|| badge(&key.0, lit, cx));
        row()
            .flex_1()
            .min_w_0()
            .h_full()
            .ps(px(8.))
            .pe(px(20.))
            .gap(px(8.))
            .child(
                row()
                    .w(px(rows.sender()))
                    .flex_none()
                    .pe(px(12.))
                    .gap(px(8.))
                    .children(draft.then(|| {
                        div()
                            .flex_none()
                            .text_color(if lit { quiet } else { paint.error })
                            .says(cx.text("mail.web.draftMark"))
                    }))
                    .child(self.draw_who(message, cx)),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(badge)
                    .children(self.draw_label_chips(message, lit, cx))
                    .child(cut::line([
                        Said::new(&subject(&message.subject, cx)).weight(weight),
                        Said::new(&preview(message)).ink(quiet),
                    ])),
            )
            .children(clip.then(|| {
                symbol("attach_file")
                    .size(px(16.))
                    .text_color(paint.on_surface_variant)
            }))
            .child(self.draw_time(message, quiet, cx).min_w(px(65.)))
    }

    fn draw_time(&self, message: &Listed, quiet: Hsla, cx: &App) -> Div {
        row()
            .flex_none()
            .justify_to_end()
            .text_size(px(12.))
            .font_weight(weight(message))
            .when(!message.unread, |time| time.text_color(quiet))
            .child(told::list_time(message.received_at, cx.clock()))
    }

    fn draw_narrow(&self, message: &Listed, lit: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let quiet = if lit {
            paint.on_primary_container
        } else {
            paint.on_surface_muted
        };
        let weight = weight(message);
        let draft = (self.view == View::Drafts).then(|| {
            div()
                .flex_none()
                .text_color(if lit { quiet } else { paint.error })
                .says(cx.text("mail.web.draftMark"))
        });
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .pt(px(8.))
            .ps(px(8.))
            .pe(px(16.))
            .child(
                row()
                    .h(px(24.))
                    .gap(px(8.))
                    .children(draft)
                    .child(self.draw_who(message, cx))
                    .child(self.draw_time(message, quiet, cx)),
            )
            .child(
                row()
                    .h(px(20.))
                    .overflow_hidden()
                    .children(self.draw_label_chips(message, lit, cx))
                    .child(cut::line([
                        Said::new(&subject(&message.subject, cx)).weight(weight),
                        Said::new(&preview(message)).ink(quiet),
                    ])),
            )
    }

    fn draw_label_chips(&self, message: &Listed, lit: bool, cx: &App) -> Vec<Div> {
        let paint = cx.paint();
        let carried = message.labels.as_deref().unwrap_or_default();
        let shown = self
            .labels
            .iter()
            .filter(|label| carried.contains(&label.id));
        shown
            .map(|label| {
                let ink = if lit {
                    paint.on_surface
                } else {
                    paint.on_surface_variant
                };
                chip(label.name.clone(), paint.surface_container_highest, ink)
                    .h(px(18.))
                    .px(px(4.))
                    .me(px(6.))
                    .font_weight(FontWeight::NORMAL)
                    .max_w(px(160.))
                    .truncate()
            })
            .collect()
    }
}

/// In which mailbox a message is, where several are shown together.
fn badge(mailbox: &str, lit: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let ink = if lit {
        paint.on_surface
    } else {
        paint.on_surface_variant
    };
    chip(mailbox.to_owned(), paint.surface_container_high, ink)
        .h(px(18.))
        .px(px(6.))
        .me(px(6.))
        .text_size(px(11.))
        .max_w(px(160.))
        .truncate()
}

fn weight(message: &Listed) -> FontWeight {
    if message.unread {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    }
}

/// The first words of a message as they follow its subject, on one line.
fn preview(message: &Listed) -> String {
    let words: Vec<_> = message.preview.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    format!(" \u{2013} {}", words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_lists_reuse_their_sizes_and_account_for_files_across_page_breaks() {
        let mut heights = Heights::default();
        heights.update(100_000, px(LINE), vec![]);
        let sizes = heights.sizes.clone();
        heights.update(100_000, px(LINE), vec![]);
        assert!(Rc::ptr_eq(&sizes, &heights.sizes));
        assert_eq!(heights.start(1999), px(3_998_000.));
        heights.update(100_000, px(LINE), vec![(49, px(40.)), (50, px(60.))]);
        assert_eq!(heights.start(1), px(2040.));
        assert_eq!(heights.start(2), px(4100.));
        assert_eq!(heights.page(px(2038.), px(800.)), 0);
        assert_eq!(heights.page(px(2040.), px(800.)), 1);
        assert_eq!(heights.page(px(3_998_100.), px(800.)), 1999);
        heights.update(100_000, px(LINES), vec![]);
        assert_eq!(heights.start(1), px(2800.));
    }

    #[test]
    fn rows_over_the_room_do_not_push_it_down() {
        let rows = |high: [f32; 4]| high.map(|high| size(px(0.), px(high)));
        let (before, now) = (rows([40.; 4]), rows([40., 78., 40., 78.]));
        assert_eq!(grown(&before, &now, px(0.)), px(0.));
        assert_eq!(grown(&before, &now, px(60.)), px(0.));
        assert_eq!(grown(&before, &now, px(80.)), px(38.));
        assert_eq!(grown(&now, &before, px(118.)), px(-38.));
    }
}
