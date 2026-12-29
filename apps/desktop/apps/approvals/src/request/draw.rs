//! How one request is drawn: its head, what it asks for beside its way, the discussion, and what may be done.

use super::RequestView;
use crate::{
    answers, chain,
    hold::Holds,
    inbox::state_chip,
    model::{Request, Summary},
    tone::{box_title, boxed, dated, inked, unfolds},
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Pixels, Render, SharedString, Window,
    div, prelude::*, px, relative,
};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_ui::{
    CallError, Loaded, Named, Off, Paints, Route, Sides, Words, apart,
    cut::cut,
    open,
    parts::{
        Pressed, Waits, Worded, area, button, chip, column, empty, failed, field, glyph, input,
        measured, quiet, row, small_button, symbol, tiny_icon_button, waiting,
    },
    people::person,
    pieces::{segment, segments, star},
    place::Head,
};

/// From how wide what is asked for and its way stand beside each other. In less room one of them is shown.
const BESIDE: f32 = 740.;
/// From how wide the head says how the request stands.
const STANDS: f32 = 480.;
const EDGE: f32 = 16.;
/// How wide a request grows in a window of its own.
const MOST: f32 = 1100.;

type Act = fn(&mut RequestView, &mut Window, &mut Context<RequestView>);

impl RequestView {
    /// Its title and where it stands.
    pub fn head(&mut self, room: Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        self.room = room;
        let title = self.called().unwrap_or_default();
        let mut head = Head::of("approvals", title.clone());
        head.route = Some(Route::of(["approvals", &self.id]));
        head.field = self.request.ready().map(|request| {
            let paint = cx.paint();
            let plain = |words: SharedString| {
                chip(
                    words,
                    paint.secondary_container,
                    paint.on_secondary_container,
                )
            };
            let version = request.template_version.map(|version| {
                plain(cx.text_with("approvals.versionBadge", &[("version", version.into())]))
            });
            let again = (request.resubmission_count > 0).then(|| {
                plain(cx.text_with(
                    "approvals.detail.resubmittedCount",
                    &[("count", request.resubmission_count.into())],
                ))
            });
            let stands = (room >= px(STANDS)).then(|| {
                row()
                    .flex_none()
                    .gap(px(6.))
                    .child(state_chip(&request.status, cx))
                    .children(version)
                    .children(again)
            });
            row()
                .min_w_0()
                .gap(px(10.))
                .child(
                    div()
                        .relative()
                        .min_w_0()
                        .text_size(px(16.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(cut(title.clone()))
                        .named(format!("name {title}")),
                )
                .children(stands)
                .into_any_element()
        });
        head.draw(room, window, cx)
    }

    /// Who asks, under what, and when.
    fn draw_facts(&self, request: &Request, cx: &App) -> Div {
        let name = request.requester_name.clone();
        let who = row()
            .gap(px(6.))
            .child(person(&request.requester_id, name.clone(), None, 22., cx))
            .child(div().font_weight(ows_ui::MEDIUM).says(name));
        let who = ows_ui::who::told("approvals.detail.requester", "name", who, vec![], cx);
        let category = request
            .classification
            .as_ref()
            .map(|one| SharedString::from(&one.name));
        let category = category.unwrap_or_else(|| cx.text("approvals.unclassified"));
        let category = cx.text_with(
            "approvals.categoryLabel",
            &[("name", category.as_str().into())],
        );
        let template = request.template_name.as_ref().map(|name| {
            cx.text_with(
                "approvals.detail.template",
                &[("name", name.as_str().into())],
            )
        });
        row()
            .flex_wrap()
            .gap(px(10.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(cx.paint().on_surface_variant)
            .child(who)
            .relative()
            .child(category)
            .children(template)
            .child(dated(request.created_at, cx))
            .named("facts")
    }

    /// Which of the two is shown where there is no room for both.
    fn draw_halves(&self, cx: &mut Context<Self>) -> Div {
        let half = |id: &'static str, label: &str, way: bool, cx: &mut Context<Self>| {
            segment(id, cx.text(label), self.way == way, cx)
                .flex_1()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    (this.way, this.more) = (way, false);
                    cx.notify();
                }))
                .named(id)
        };
        segments(cx)
            .w_full()
            .child(half("details", "approvals.detail.formHeading", false, cx))
            .child(half("chain", "approvals.detail.chainHeading", true, cx))
    }

    /// The way on to what waits next, once this one is decided. Nobody is taken there without asking for it.
    fn draw_next(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let next = self
            .decided
            .then(|| self.about.read(cx).next_after(&self.id));
        let (title, route) = next.flatten()?;
        let paint = cx.paint();
        let words = format!("{} \u{b7} {title}", cx.text("approvals.action.next"));
        Some(
            row()
                .id("next")
                .role(gpui::Role::Link)
                .aria_label(words.clone())
                .relative()
                .self_to_start()
                .max_w_full()
                .min_h(px(28.))
                .gap(px(4.))
                .rounded(px(4.))
                .cursor_pointer()
                .text_color(paint.primary)
                .pressed(paint.focus_ring)
                .hover(|line| line.underline())
                .child(div().min_w_0().truncate().child(cut(words)))
                .child(symbol("chevron_right").size(px(18.)).flex_none())
                .on_click(move |_, window, cx| open(route.clone(), window, cx))
                .named("next"),
        )
    }

    fn draw_summary(&self, summary: &Summary, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let points = |label: &str, points: &[String], cx: &App| {
            (!points.is_empty()).then(|| {
                let lines = points.iter().map(|point| {
                    row()
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .child("\u{2022}")
                        .child(div().min_w_0().flex_1().child(point.clone()))
                });
                column()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::BOLD).says(cx.text(label)))
                    .children(lines)
            })
        };
        let decides = self
            .request
            .ready()
            .is_some_and(|request| request.can_decide);
        let suggested = summary.suggested_comment.clone().map(|words| {
            let taken = self.note == words;
            let button = decides.then(|| {
                let words = words.clone();
                small_button("use-comment")
                    .disabled(taken)
                    .worded(cx.text(if taken {
                        "approvals.secretary.used"
                    } else {
                        "approvals.secretary.useComment"
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.note = words.clone();
                        cx.notify();
                    }))
                    .named("use-comment")
            });
            row()
                .flex_wrap()
                .gap(px(8.))
                .child(div().min_w_0().child(quiet(words, cx)))
                .children(button)
        });
        column()
            .relative()
            .gap(px(8.))
            .px(px(16.))
            .py(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.primary)
            .bg(paint.surface_tonal)
            .child(
                row()
                    .gap(px(6.))
                    .child(star(16.))
                    .child(box_title(cx.text("approvals.secretary.title")))
                    .child(chip(
                        cx.text("approvals.aiDisclosure.badge"),
                        paint.secondary_container,
                        paint.on_secondary_container,
                    ))
                    .child(div().flex_1())
                    .child(
                        tiny_icon_button(
                            "close-summary",
                            "close",
                            cx.text("approvals.action.close"),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.summary = None;
                            cx.notify();
                        }))
                        .named("close-summary"),
                    ),
            )
            .child(div().says(summary.summary.clone()))
            .children(points("approvals.secretary.risks", &summary.risks, cx))
            .children(points(
                "approvals.secretary.checks",
                &summary.policy_checks,
                cx,
            ))
            .children(suggested)
            .child(quiet(summary.decision_notice.clone(), cx))
            .named("summary")
    }

    /// What was submitted: the answers, what they rest on, and who gets a copy.
    fn draw_said(&self, request: &Request, wide: f32, cx: &App) -> Div {
        let about = self.about.read(cx);
        let cover = request.leave_cover.as_ref().map(|cover| {
            let name = about
                .person(&cover.delegate_user_id)
                .cloned()
                .unwrap_or_default();
            row()
                .flex_wrap()
                .gap(px(8.))
                .says(cx.text("approvals.cover.title"))
                .child(chain::someone(&cover.delegate_user_id, &name, None, cx))
        });
        let copied = (!request.copy_to.is_empty()).then(|| {
            let people = request
                .copy_to
                .iter()
                .map(|one| chain::someone(&one.user_id, &one.name, None, cx));
            field(
                cx.text("approvals.preview.copyToList"),
                row().flex_wrap().gap(px(6.)).children(people),
                cx,
            )
        });
        boxed(cx)
            .child(box_title(cx.text("approvals.detail.formHeading")))
            .children(cover)
            .child(answers::draw(request, Some(about), wide, cx))
            .children(self.materials.clone())
            .children(copied)
    }

    /// The discussion, which is out of the way until somebody wants it.
    fn draw_talk(&self, request: &Request, cx: &mut Context<Self>) -> Div {
        let words = format!(
            "{} ({})",
            cx.text("approvals.detail.discussion"),
            request.comments.len()
        );
        let ink = cx.paint().primary;
        let title = unfolds("discussion", Some("comment"), words, self.talking, ink, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.talking = !this.talking;
                cx.notify();
            }))
            .named("discussion");
        let said = self.talking.then(|| {
            if request.comments.is_empty() {
                return quiet(cx.text("approvals.detail.noComments"), cx);
            }
            let comments = request.comments.iter();
            column()
                .gap(px(8.))
                .children(comments.map(|comment| chain::draw_comment(comment, cx)))
        });
        let write = (self.talking && request.can_comment).then(|| {
            let nothing = self.comment.read(cx).value().trim().is_empty();
            row()
                .flex_wrap()
                .gap(px(8.))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(180.))
                        .child(input(&self.comment, cx).off(self.busy, cx))
                        .named("comment"),
                )
                .child(
                    button("post")
                        .primary()
                        .icon(glyph("send"))
                        .label(cx.text("approvals.action.postComment"))
                        .waits(nothing || self.busy, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.post(window, cx)))
                        .named("post"),
                )
        });
        boxed(cx)
            .child(row().child(title))
            .children(said)
            .children(write)
    }

    fn draw_request(&self, request: &Request, cx: &mut Context<Self>) -> AnyElement {
        let room = f32::from(self.room).min(MOST);
        let both = room >= BESIDE;
        let inside = room - 2. * EDGE;
        // The two stand to each other as 1.75 to 1.
        let left = if both {
            (inside - 20.) * 1.75 / 2.75
        } else {
            inside
        };
        let summary = self
            .summary
            .as_ref()
            .map(|summary| self.draw_summary(summary, cx));
        let written = self.paper.as_ref();
        let paper = written.filter(|_| self.writing && request.can_resubmit);
        let paper = paper.map(|(paper, _)| paper.clone());
        let said = column()
            .min_w_0()
            .gap(px(16.))
            .children(summary)
            .children(paper)
            .child(self.draw_said(request, left - 38., cx))
            .child(self.draw_talk(request, cx));
        let on_notes = {
            let view = cx.entity();
            std::rc::Rc::new(move |step: &str, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    if !this.noted.remove(step) {
                        this.noted.insert(step.to_owned());
                    }
                    cx.notify();
                });
            })
        };
        let way = boxed(cx)
            .relative()
            .child(box_title(cx.text("approvals.detail.chainHeading")))
            .child(chain::draw(request, &self.noted, &(on_notes as _), cx))
            .named("way");
        let halves = (!both).then(|| self.draw_halves(cx));
        let body = if both {
            row()
                .items_start()
                .gap(px(20.))
                .child(said.flex_none().w(px(left)))
                .child(way.flex_1().min_w_0())
        } else if self.way {
            column().child(way)
        } else {
            column().child(said)
        };
        // Who only follows it finds what can be done under it. Whoever decides has it before their eyes all the time.
        let acts = (!request.can_decide)
            .then(|| self.draw_acts(request, cx))
            .flatten()
            .map(|acts| boxed(cx).relative().px(px(16.)).child(acts).named("acts"));
        div()
            .id("request")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .child(
                column()
                    // It begins where the title does, also where the window is wider than it grows.
                    .max_w(px(MOST))
                    .gap(px(16.))
                    .px(px(EDGE))
                    .pt(px(16.))
                    .pb(px(32.))
                    .child(self.draw_facts(request, cx))
                    .children(halves)
                    .children(self.draw_next(cx))
                    .child(body)
                    .children(acts),
            )
            .into_any_element()
    }

    /// The decision and everything else this person may do.
    fn draw_acts(&self, request: &Request, cx: &mut Context<Self>) -> Option<Div> {
        let any = request.can_decide
            || request.can_resubmit
            || request.can_withdraw
            || request.can_add_approver
            || request.status == "pending";
        if !any {
            return None;
        }
        let act = |id: &'static str, icon: &str, label: &str, act: Act, cx: &mut Context<Self>| {
            button(id)
                .icon(glyph(icon))
                .label(cx.text(label))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
        };
        let first = (request.can_decide || request.can_resubmit).then(|| {
            row()
                .flex_wrap()
                .justify_to_end()
                .gap(px(8.))
                .children(request.can_decide.then(|| self.draw_more(cx)))
                .children(request.can_resubmit.then(|| {
                    act(
                        "write-again",
                        "edit",
                        "approvals.action.editResubmit",
                        Self::write_again,
                        cx,
                    )
                    .primary()
                    .named("write-again")
                }))
                .when(request.can_decide, |acts| {
                    let label = cx.text("approvals.action.decline");
                    let ink = cx.paint().error;
                    let decline = button("decline")
                        .accessibility_label(label.clone())
                        .child(inked(Some("close"), label, ink, self.busy))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_decision(false, window, cx);
                        }));
                    let approve = act(
                        "approve",
                        "check",
                        "approvals.action.approve",
                        |this, window, cx| this.ask_decision(true, window, cx),
                        cx,
                    );
                    acts.child(decline.named("decline"))
                        .child(approve.primary().loading(self.busy).named("approve"))
                })
        });
        let others = (!request.can_decide || self.more).then(|| {
            let line = row()
                .flex_wrap()
                .gap(px(8.))
                .children(request.can_return.then(|| {
                    act(
                        "return",
                        "undo",
                        "approvals.action.return",
                        Self::turn_return,
                        cx,
                    )
                    .named("return")
                }))
                .children(request.can_add_approver.then(|| {
                    act(
                        "add-approver",
                        "person_add",
                        "approvals.action.addApprover",
                        Self::turn_approver,
                        cx,
                    )
                    .named("add-approver")
                }))
                .children((request.status == "pending").then(|| {
                    act(
                        "remind",
                        "notifications",
                        "approvals.action.remind",
                        Self::ask_remind,
                        cx,
                    )
                    .named("remind")
                }))
                .children(request.can_withdraw.then(|| {
                    button("withdraw")
                        .label(cx.text("approvals.action.withdraw"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.ask_withdraw(window, cx)))
                        .named("withdraw")
                }))
                .child(
                    button("summarize")
                        .loading(self.thinking)
                        .disabled(self.busy || self.thinking)
                        .child(
                            row()
                                .gap(px(6.))
                                .child(star(16.))
                                .says(cx.text("approvals.action.summarize")),
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.summarize(window, cx)))
                        .named("summarize"),
                );
            line.when(first.is_some(), |line| {
                line.pt(px(8.))
                    .border_t_1()
                    .border_color(cx.paint().divider)
            })
        });
        Some(
            column()
                .relative()
                .gap(px(8.))
                .children(first)
                .children(others)
                .children(self.draw_return(cx))
                .children(self.draw_approver(cx))
                .child(ows_ui::clear::foot()),
        )
    }
    /// Shows what else can be done, beside the decision.
    fn draw_more(&self, cx: &mut Context<Self>) -> Div {
        let (word, sign) = if self.more {
            ("approvals.action.less", "keyboard_arrow_up")
        } else {
            ("approvals.action.more", "keyboard_arrow_down")
        };
        let label = cx.text(word);
        let button = button("more-actions")
            .ghost()
            .accessibility_label(label.clone())
            .child(
                inked(None, label, cx.paint().primary, false)
                    .gap(px(4.))
                    .child(symbol(sign).size(px(18.))),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.more = !this.more;
                cx.notify();
            }));
        // It stands at the left, and the decision at the right.
        row().flex_1().child(button.named("more-actions"))
    }

    /// What has to change, while it is written.
    fn draw_return(&self, cx: &mut Context<Self>) -> Option<Div> {
        let words = self.back.as_ref()?;
        let nothing = words.read(cx).value().trim().is_empty();
        let written = div()
            .relative()
            .child(area(words, cx))
            .named("return-words");
        let send = button("send-back")
            .primary()
            .label(cx.text("approvals.action.confirmReturn"))
            .waits(nothing || self.busy, cx)
            .on_click(cx.listener(|this, _, window, cx| this.send_back(window, cx)))
            .named("send-back");
        Some(
            boxed(cx)
                .child(field(
                    cx.text("approvals.detail.returnFeedback"),
                    written,
                    cx,
                ))
                .child(self.draw_answers(send, Self::turn_return, cx)),
        )
    }
    /// Who else is to decide, while they are looked for.
    fn draw_approver(&self, cx: &mut Context<Self>) -> Option<Div> {
        let approver = self.approver.as_ref()?;
        let nobody = approver.read(cx).chosen(cx).is_none();
        let ask = button("ask-approver")
            .primary()
            .label(cx.text("approvals.action.addApprover"))
            .waits(nobody || self.busy, cx)
            .on_click(cx.listener(|this, _, window, cx| this.add_approver(window, cx)))
            .named("ask-approver");
        Some(boxed(cx).child(approver.clone()).child(self.draw_answers(
            ask,
            Self::turn_approver,
            cx,
        )))
    }
    fn draw_answers(&self, agree: impl IntoElement, leave: Act, cx: &mut Context<Self>) -> Div {
        row().gap(px(8.)).child(agree).child(
            button("never-mind")
                .ghost()
                .label(cx.text("approvals.action.cancel"))
                .on_click(cx.listener(move |this, _, window, cx| leave(this, window, cx)))
                .named("never-mind"),
        )
    }
}

impl Render for RequestView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let apart = apart::is_apart(window, cx);
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                cx.notify();
            }
        };
        let page = column()
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .text_color(cx.paint().on_surface)
            .child(measured(room, cx))
            .children((!apart).then(|| self.head(self.room, window, cx)));
        match &self.request {
            Loaded::Waiting => page.child(waiting(cx)),
            Loaded::Failed(CallError::Refused(refused))
                if matches!(refused.code.as_str(), "not_found" | "forbidden") =>
            {
                page.child(empty(
                    "lock",
                    cx.text("approvals.gone.title"),
                    Some(refused.message.clone().into()),
                    cx,
                ))
            }
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.request = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                page.child(failed(error, again, cx))
            }
            Loaded::Ready(request) => {
                let acts = request
                    .can_decide
                    .then(|| self.draw_acts(request, cx))
                    .flatten();
                page.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(self.draw_request(request, cx))
                        .named(format!("open {}", request.title)),
                )
                .children(acts.map(|acts| {
                    div()
                        .id("acts")
                        .relative()
                        .flex_none()
                        .max_h(relative(0.65))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(cx.paint().outline_variant)
                        .child(acts.px(px(EDGE)).py(px(12.)))
                        .named("acts")
                }))
            }
        }
    }
}
