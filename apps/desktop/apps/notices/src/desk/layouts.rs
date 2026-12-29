//! How the decisions stand in each size of their widget. The measures are those of the page's `decisions-widget.css`.

use super::{
    asks::Ask,
    decisions::{Decisions, LANES},
    drawn,
};
use crate::words::sentence;
use gpui::{AnyElement, App, Context, Div, Role, SharedString, Stateful, Window, div, prelude::*};
use gpui_component::{
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
};
use ows_api::notifications::attention_list::Action;
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    desk::{Act, Size, Tints, act, does, empty, figure, note, says, text, title as titled, u},
    parts::{column, large, menu_words, row, symbol},
    people::person,
    texts::grouped,
    tip::Tip,
    who::{self, Card},
};

const HOUR: i64 = 3_600_000;

impl Decisions {
    pub fn lay(
        &self,
        asks: &[Ask],
        at: usize,
        fresh: bool,
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(ask) = asks.get(at) else {
            return self.nothing(tints, cx);
        };
        match self.frame.size {
            Size::Icon => self.icon(asks.len(), ask, tints, cx),
            Size::Small => self.small(ask, fresh, tints, window, cx),
            Size::Medium => self.medium(asks, at, fresh, tints, window, cx),
            Size::Xlarge if asks.len() > 1 => self.lanes(asks, fresh, tints, window, cx),
            Size::Large | Size::Xlarge => self.full(asks, at, fresh, tints, window, cx),
        }
    }

    fn nothing(&self, tints: &Tints, cx: &App) -> AnyElement {
        let frame = &self.frame;
        if frame.size == Size::Icon {
            return column()
                .flex_1()
                .items_center()
                .justify_center()
                .child(large("check").size(u(24.)).text_color(cx.paint().success))
                .into_any_element();
        }
        let small = frame.size == Size::Small && frame.compact;
        let more = (!small).then(|| cx.text("notices.desk.noneText"));
        empty(cx.text("notices.desk.none"), more, None, frame, tints).into_any_element()
    }

    fn icon(&self, count: usize, ask: &Ask, tints: &Tints, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.frame.compact;
        let id = ask.id.clone();
        let words = cx.text_with("notices.desk.waiting", &[("count", count.into())]);
        column()
            .id("decisions-icon")
            .role(Role::Button)
            .aria_label(words)
            .flex_1()
            .m(u(-10.))
            .items_center()
            .justify_center()
            .gap(u(if compact { 4. } else { 8. }))
            .cursor_pointer()
            .child(figure(
                grouped(count as i64),
                if compact { 58. } else { 100. },
                &self.frame,
            ))
            .child(
                div()
                    .text_size(u(13.))
                    .line_height(u(18.))
                    .font_weight(MEDIUM)
                    .text_color(tints.on)
                    .says(cx.text("notices.desk.short")),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx)))
            .named("decisions-icon")
            .into_any_element()
    }

    fn small(
        &self,
        ask: &Ask,
        fresh: bool,
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let frame = &self.frame;
        let compact = frame.compact;
        let content = column().flex_1().min_h_0();
        let content = match &ask.figure {
            Some((value, label)) => content
                .child(note(label.clone(), 1, tints))
                .child(
                    figure(value.clone(), frame.room().0, frame)
                        .mt(u(9.))
                        .mb(u(10.)),
                )
                .child(
                    self.question(
                        ask,
                        says(ask.question.clone(), if compact { 2 } else { 1 }, 14., 20.)
                            .font_weight(MEDIUM),
                        0,
                        cx,
                    ),
                ),
            None => content
                .child(by(ask, if compact { 0. } else { 24. }, tints, window, cx))
                .child(self.question(
                    ask,
                    titled(ask.question.clone(), if compact { 3 } else { 2 }, frame),
                    0,
                    cx,
                )),
        };
        content
            .child(self.buttons(ask, 0, fresh, (true, vec![]), tints, cx))
            .into_any_element()
    }

    /// On one side what it is about, a figure where there is one and else the person who asks; on the other the question
    /// and its answers.
    fn medium(
        &self,
        asks: &[Ask],
        at: usize,
        fresh: bool,
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let frame = &self.frame;
        let compact = frame.compact;
        let room = frame.room().0;
        let ask = &asks[at];
        let about = match (&ask.figure, &ask.by) {
            (Some((value, label)), _) => {
                let wide = if compact { room } else { room * 0.38 };
                let (over, under) = if compact { (8., 8.) } else { (10., 12.) };
                Some(
                    column()
                        .flex_none()
                        .w(u(wide))
                        .child(note(label.clone(), 1, tints))
                        .child(figure(value.clone(), wide, frame).mt(u(over)).mb(u(under)))
                        .when(!compact, |about| {
                            about.child(by(ask, 24., tints, window, cx))
                        }),
                )
            }
            (None, Some(_)) if !compact => Some(
                column()
                    .flex_none()
                    .items_center()
                    .gap(u(8.))
                    .max_w(u(200.))
                    .ps(u(10.))
                    .child(face(ask, 72., tints, window, cx))
                    .child(by(ask, 0., tints, window, cx)),
            ),
            _ => None,
        };
        let has_figure = ask.figure.is_some();
        let lines = if compact && has_figure { 1 } else { 2 };
        let told = ask.text.clone().filter(|_| !(compact && has_figure));
        let others = self.next(asks, at, tints, cx);
        let say = column()
            .min_w_0()
            .gap(u(4.))
            .when(!compact && !has_figure && ask.by.is_none(), |say| {
                say.child(by(ask, 0., tints, window, cx))
            })
            .child(self.question(ask, titled(ask.question.clone(), lines, frame), 0, cx))
            .children(told.map(|told| text(told, if compact { 1 } else { 2 }, tints).mt(u(5.))))
            .child(
                self.buttons(ask, 0, fresh, (compact, others), tints, cx)
                    .mt(u(4.)),
            );
        let whole = if compact { column() } else { row() };
        whole
            .flex_1()
            .min_h_0()
            .when(compact, |whole| whole.justify_center())
            .when(!compact, |whole| {
                whole.gap(if has_figure { u(room * 0.04) } else { u(32.) })
            })
            .children(about)
            .child(if compact { say } else { say.flex_1() })
            .into_any_element()
    }

    /// The only one, or the first of several, with all that is said about it, and a few of the others below.
    fn full(
        &self,
        asks: &[Ask],
        at: usize,
        fresh: bool,
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let frame = &self.frame;
        let compact = frame.compact;
        let ask = &asks[at];
        let top = column().flex_1().min_h_0();
        let top = match &ask.figure {
            Some((value, label)) => top.child(note(label.clone(), 1, tints)).child(
                figure(value.clone(), frame.room().0, frame)
                    .mt(u(12.))
                    .mb(u(16.)),
            ),
            None if ask.by.is_some() && !compact => top.child(
                row()
                    .mt(u(4.))
                    .mb(u(16.))
                    .child(face(ask, 72., tints, window, cx)),
            ),
            None => top,
        };
        let small = ask.figure.is_some() || compact;
        let later = (!frame.sample).then(|| self.later_menu(ask, tints, cx));
        let later = (compact, later.into_iter().collect());
        let top = top
            .child(by(ask, if small { 24. } else { 0. }, tints, window, cx))
            .child(
                self.question(ask, titled(ask.question.clone(), 2, frame), 0, cx)
                    .mt(u(6.)),
            )
            .children(
                (ask.text.clone())
                    .map(|told| text(told, if compact { 2 } else { 3 }, tints).mt(u(5.))),
            )
            .child(self.buttons(ask, 0, fresh, later, tints, cx));
        let columns = if compact { 2 } else { 3 };
        let others = (asks.iter().enumerate()).filter(|(other, _)| *other != at);
        let others = others.take(columns).map(|(_, other)| {
            let id = other.id.clone();
            let bold = match &other.figure {
                Some((value, _)) => value.clone(),
                None => other.source.clone(),
            };
            let words = [("title", other.question.as_ref().into())];
            let fill = tints.fill;
            div().child(
                column()
                    .id(SharedString::from(format!("first {id}")))
                    .role(Role::Button)
                    .aria_label(cx.text_with("notices.desk.first", &words))
                    .when(!tints.sample, |other| other.tab_index(0))
                    .gap(u(1.))
                    .ms(u(-8.))
                    .me(u(8.))
                    .px(u(8.))
                    .py(u(6.))
                    .rounded(u(12.))
                    .cursor_pointer()
                    .hover(move |other| other.bg(fill))
                    .focus_visible(move |other| other.bg(fill))
                    .child(says(bold, 1, 14., 20.).font_weight(MEDIUM))
                    .child(note(other.question.clone(), 1, tints))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.frame.sample {
                            this.turn_to(&id, cx);
                        }
                    }))
                    .named(format!("decide-first {}", other.id)),
            )
        });
        let others: Vec<_> = others.collect();
        column()
            .flex_1()
            .min_h_0()
            .gap(u(14.))
            .child(top)
            .when(!others.is_empty(), |whole| {
                whole.child(
                    div()
                        .flex_none()
                        .grid()
                        .grid_cols(columns as u16)
                        .gap_x(u(if compact { 10. } else { 18. }))
                        .border_t_1()
                        .border_color(tints.line)
                        .pt(u(10.))
                        .children(others),
                )
            })
            .into_any_element()
    }

    /// Side by side, divided by a line.
    fn lanes(
        &self,
        asks: &[Ask],
        fresh: bool,
        tints: &Tints,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let frame = &self.frame;
        let compact = frame.compact;
        let shown = &asks[..asks.len().min(LANES)];
        let columns = if frame.columns == 4 { 2 } else { shown.len() };
        let (across, down) = if compact { (28., 14.) } else { (48., 20.) };
        let wide = (frame.room().0 - across * (columns - 1) as f32) / columns as f32;
        let (over, under) = if compact { (8., 8.) } else { (10., 14.) };
        let lanes = shown.iter().enumerate().map(|(at, ask)| {
            let lane = column()
                .relative()
                .w(u(wide))
                .h_full()
                .min_h_0()
                .flex_none()
                // The line stands in the middle between two.
                .when(at % columns > 0, |lane| {
                    lane.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .starts_at(u(-across / 2.))
                            .border_s_1()
                            .border_color(tints.line),
                    )
                })
                .child(note(ask.about(), 1, tints));
            let lane = match (&ask.figure, &ask.by) {
                (Some((value, _)), _) => {
                    lane.child(figure(value.clone(), wide, frame).mt(u(over)).mb(u(under)))
                }
                (None, Some(_)) => lane.child(row().flex_none().mt(u(over)).mb(u(under)).child(
                    face(ask, if compact { 34. } else { 48. }, tints, window, cx),
                )),
                _ => lane,
            };
            let lines = if compact { 2 } else { 3 };
            lane.child(self.question(ask, titled(ask.question.clone(), lines, frame), at, cx))
                .children(
                    (ask.text.clone().filter(|_| !compact))
                        .map(|told| text(told, 4, tints).mt(u(5.))),
                )
                .child(
                    column()
                        .mt_auto()
                        .pt(u(12.))
                        .child(by(
                            ask,
                            if ask.figure.is_some() { 24. } else { 0. },
                            tints,
                            window,
                            cx,
                        ))
                        .child(self.buttons(ask, at, fresh, (true, vec![]), tints, cx)),
                )
        });
        let lanes: Vec<Div> = lanes.collect();
        let mut rows: Vec<Vec<Div>> = vec![];
        for (at, lane) in lanes.into_iter().enumerate() {
            if at % columns == 0 {
                rows.push(vec![]);
            }
            if let Some(line) = rows.last_mut() {
                line.push(lane);
            }
        }
        column()
            .flex_1()
            .min_h_0()
            .gap(u(down))
            .children(rows.into_iter().map(|line| {
                div()
                    .along()
                    .flex_1()
                    .min_h_0()
                    .gap(u(across))
                    .children(line)
            }))
            .into_any_element()
    }

    /// The question, which leads to everything about it.
    fn question(&self, ask: &Ask, words: Div, at: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = ask.id.clone();
        let tip = cx.text("notices.desk.open");
        words
            .id(("question", at))
            .role(Role::Button)
            .aria_label(ask.question.clone())
            .flex_none()
            .when(!self.frame.sample, |words| words.tab_index(0))
            .cursor_pointer()
            .hover(|words| words.underline())
            .focus_visible(|words| words.underline())
            .tip(tip)
            .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx)))
            .named(format!("decision {}", ask.id))
    }

    /// The answers, and what else stands in their line. Where they have the room they are a little wider.
    fn buttons(
        &self,
        ask: &Ask,
        at: usize,
        fresh: bool,
        (small, more): (bool, Vec<AnyElement>),
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Div {
        let frame = &self.frame;
        let noting = self.noting.as_ref().filter(|noting| noting.ask == ask.id);
        if let Some(noting) = noting {
            return does(frame).child(noting.write.clone());
        }
        let (first, second) = ask.actions();
        let button = |name: &'static str, kind: Act, action: &Action, cx: &mut Context<Self>| {
            let label = sentence(cx.language(), &action.label);
            let busy = self.busy.as_ref();
            let busy = busy.is_some_and(|(one, done)| *one == ask.id && *done == action.id);
            let (asked, pressed) = (ask.clone(), action.clone());
            act(name, label, kind, frame, tints)
                .at(at)
                .wide(!small)
                .busy(busy)
                .off(!busy && (self.busy.is_some() || fresh))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.press(&asked, &pressed, window, cx);
                }))
        };
        let first = if ask.review {
            let id = ask.id.clone();
            let read = cx.text("notices.desk.read");
            Some(
                act("decide-read", read, Act::Filled, frame, tints)
                    .at(at)
                    .wide(!small)
                    .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx))),
            )
        } else {
            first.map(|action| button("decide-yes", Act::Filled, action, cx))
        };
        let second = second.filter(|_| !(frame.compact && frame.size == Size::Small));
        let second = second.map(|action| button("decide-no", Act::Tonal, action, cx));
        does(frame).children(first).children(second).children(more)
    }

    /// How many more there are, which shows the next.
    fn next(
        &self,
        asks: &[Ask],
        at: usize,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let others = asks.len() - 1;
        if others == 0 {
            return vec![];
        }
        let id = asks[(at + 1) % asks.len()].id.clone();
        let words = cx.text_with("notices.desk.more", &[("count", others.into())]);
        let next = act("decide-next", words, Act::Text, &self.frame, tints)
            .after("chevron_right")
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.frame.sample {
                    this.turn_to(&id, cx);
                }
            }));
        vec![next.into_any_element()]
    }

    fn later_menu(&self, ask: &Ask, tints: &Tints, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity();
        let id = ask.id.clone();
        Button::new("decide-later")
            .ghost()
            .size(u(40.))
            .rounded(gpui::px(20.))
            .text_color(tints.soft)
            .accessibility_label(cx.text("notices.attention.later"))
            .tip(cx.text("notices.attention.later"))
            .child(symbol("schedule").size(u(20.)))
            .named("decide-later")
            .dropdown_menu(move |menu, _, cx| {
                let times = [
                    ("decide-in-hour", "notices.desk.inHour", HOUR),
                    ("decide-in-day", "notices.desk.inDay", 24 * HOUR),
                ];
                times.into_iter().fold(menu, |menu, (name, label, after)| {
                    let (this, id) = (this.clone(), id.clone());
                    menu.item(
                        menu_words(name, cx.text(label)).on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.later(&id, after, window, cx));
                        }),
                    )
                })
            })
            .into_any_element()
    }
}

/// Who asks and until when: the two things to know before reading on. Without a `size` there is no face, for it stands
/// larger beside it.
fn by(ask: &Ask, size: f32, tints: &Tints, window: &Window, cx: &App) -> Div {
    let who = match &ask.by {
        Some(by) => SharedString::from(by.name.clone()),
        None => ask.source.clone(),
    };
    let words = match ask.until(cx) {
        Some(until) => format!("{who} \u{b7} {until}").into(),
        None => who,
    };
    row()
        .flex_none()
        .min_w_0()
        .max_w_full()
        .min_h(u(24.))
        .gap(u(8.))
        .text_color(tints.soft)
        .text_size(u(13.))
        .line_height(u(18.))
        .when(size > 0. && ask.by.is_some(), |line| {
            line.child(face(ask, size, tints, window, cx))
        })
        .child(div().min_w_0().child(cut(words)))
}
/// The face of who asks, which opens their card. Nobody is behind a sample.
fn face(ask: &Ask, size: f32, tints: &Tints, window: &Window, cx: &App) -> AnyElement {
    let by = ask.by.clone().unwrap_or_default();
    let card = Card::person(&by.id, &by.name).picture(by.picture.clone());
    let face = person(&by.id, by.name, by.picture, drawn(size, window), cx);
    let face = face.on_card(drawn(1., window)).plain();
    if tints.sample {
        return face.into_any_element();
    }
    let id = SharedString::from(format!("by {}", ask.id));
    who::known(id, card, face).into_any_element()
}
