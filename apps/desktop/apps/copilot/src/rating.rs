//! What the person thinks of something the assistant wrote: good or bad, and what was wrong if they want to say
//! (`platform/client-core/src/AiFeedbackControls.tsx`).

use crate::{
    wanted::{About, Wanted},
    wrong::{Details, Said, Wrong},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, ElementId, Entity, IntoElement, ParentElement,
    Render, Role, SharedString, Stateful, Styled, Subscription, Window, div, prelude::*, px,
};
use ows_api::copilot::{FeedbackDelete, FeedbackDeleteInput, FeedbackSubmit, FeedbackSubmitInput};
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Sides, Words,
    parts::{column, row, symbol},
};
use std::time::Duration;

/// How long a word of thanks stands there.
const THANKS: Duration = Duration::from_secs(4);

/// How a small round button looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// Without an edge until the pointer is there.
    Quiet,
    Edged,
    Chosen,
    /// The one that is pressed as a rule.
    First,
}
/// A small round button (`.ow-fb-btn` and those beside it). Off, it takes no press.
pub fn round(id: impl Into<ElementId>, look: Look, off: bool, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let clear = gpui::transparent_black();
    let (ground, edge, ink) = match look {
        Look::Quiet => (clear, clear, paint.on_surface_variant),
        Look::Edged => (paint.surface, paint.outline_variant, paint.on_surface),
        Look::Chosen => (
            paint.primary_container,
            paint.primary,
            paint.on_primary_container,
        ),
        Look::First => (paint.primary, paint.primary, paint.on_primary),
    };
    row()
        .id(id.into())
        .relative()
        // Its name: who calls this gives it.
        .role(Role::Button)
        .tab_index(0)
        .flex_none()
        .justify_center()
        .gap(px(4.))
        .min_h(px(28.))
        .px(px(10.))
        .py(px(2.))
        .rounded_full()
        .border_1()
        .border_color(edge)
        .bg(ground)
        .text_color(ink)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .when(off, |button| button.opacity(0.55))
        .when(!off, |button| {
            button.cursor_pointer().hover(|button| match look {
                Look::Quiet => button
                    .bg(paint.surface_hover)
                    .border_color(paint.outline_variant)
                    .text_color(paint.on_surface),
                Look::Edged => button.bg(paint.surface_hover).border_color(paint.outline),
                _ => button,
            })
        })
}

pub struct Rating {
    output: String,
    /// What kind of thing it is, as the workspace calls it.
    kind: &'static str,
    verdict: &'static str,
    /// The kept record, which the next one replaces.
    record: Option<String>,
    busy: bool,
    /// A word of thanks, for some seconds. The number tells it from the one before.
    thanks: Option<(usize, SharedString)>,
    problem: Option<CallError>,
    /// While it asks what was wrong.
    wrong: Option<(Entity<Wrong>, Vec<Subscription>)>,
    /// Whether somebody collects what people think of this.
    wanted: Option<(Entity<Wanted>, Subscription)>,
}

impl Rating {
    pub fn new(output: String, kind: &'static str) -> Self {
        Self {
            output,
            kind,
            verdict: "",
            record: None,
            busy: false,
            thanks: None,
            problem: None,
            wrong: None,
            wanted: None,
        }
    }

    /// Looks once whether somebody asks what people think of it, and gives the question.
    pub fn wanted(
        &mut self,
        feature: &'static str,
        skill: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Wanted>> {
        let (output, kind) = (self.output.clone(), self.kind);
        let (wanted, _) = self.wanted.get_or_insert_with(|| {
            let about = About {
                output,
                kind,
                feature,
                skill,
            };
            let wanted = cx.new(|cx| Wanted::new(about, cx));
            let changed = cx.observe(&wanted, |_, _, cx| cx.notify());
            (wanted, changed)
        });
        Some(wanted.clone()).filter(|wanted| !wanted.read(cx).is_empty())
    }

    fn thank(&mut self, words: &str, cx: &mut Context<Self>) {
        let turn = self.thanks.as_ref().map_or(0, |(turn, _)| turn + 1);
        self.thanks = Some((turn, cx.text(words)));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(THANKS).await;
            _ = this.update(cx, |this, cx| {
                if this.thanks.as_ref().is_some_and(|(of, _)| *of == turn) {
                    this.thanks = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn rate(&mut self, verdict: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.problem = None;
        if self.verdict != verdict {
            self.wrong = None;
            return self.keep(verdict, None, window, cx);
        }
        match self.wrong.take() {
            _ if verdict == "good" => self.thank("copilot.rating.thanks", cx),
            None => self.ask_why(window, cx),
            Some(_) => {}
        }
        cx.notify();
    }

    fn ask_why(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wrong = cx.new(|cx| Wrong::new(window, cx));
        let said = cx.subscribe_in(&wrong, window, |this, _, said, window, cx| {
            if let Said::Told(details) = said
                && *details != Details::default()
            {
                return this.keep("bad", Some(details.clone()), window, cx);
            }
            this.wrong = None;
            this.thank("copilot.rating.thanks", cx);
        });
        let grown = cx.observe(&wrong, |_, _, cx| cx.notify());
        self.wrong = Some((wrong, vec![said, grown]));
    }

    fn busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        self.busy = busy;
        if let Some((wrong, _)) = &self.wrong {
            wrong.update(cx, |wrong, cx| {
                wrong.busy = busy;
                cx.notify();
            });
        }
        cx.notify();
    }

    /// Keeps what the person thinks. The new record takes the place of the one before. Without `details` it asks what
    /// was wrong next.
    fn keep(
        &mut self,
        verdict: &'static str,
        details: Option<Details>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let told = details.is_some();
        let details = details.unwrap_or_default();
        let input = FeedbackSubmitInput {
            output_id: self.output.clone(),
            output_kind: Some(self.kind.into()),
            level: Some(2),
            channel: Some("page".into()),
            verdict: verdict.into(),
            reasons: details.reasons,
            note: details.note,
            ..Default::default()
        };
        let before = self.record.clone();
        self.problem = None;
        self.busy(true, cx);
        cx.work_in(
            window,
            move |api| {
                let record = api.call::<FeedbackSubmit>(&input)?.id;
                if let Some(id) = before.filter(|before| *before != record) {
                    // The older one is only superfluous: it may stay.
                    drop(api.call::<FeedbackDelete>(&FeedbackDeleteInput { id }));
                }
                Ok(record)
            },
            move |this, answer: Answer<String>, window, cx| {
                this.busy(false, cx);
                match answer {
                    Ok(record) => {
                        this.record = Some(record);
                        this.verdict = verdict;
                        if let Some((wanted, _)) = &this.wanted {
                            wanted.update(cx, |wanted, cx| wanted.rated(cx));
                        }
                        let asks = verdict == "bad" && !told;
                        this.wrong = None;
                        if asks {
                            this.ask_why(window, cx);
                        }
                        this.thank(
                            match asks {
                                true => "copilot.rating.recorded",
                                false => "copilot.rating.thanks",
                            },
                            cx,
                        );
                    }
                    Err(error) => this.problem = Some(error),
                }
                cx.notify();
            },
        );
    }

    /// Whether something of it is to be seen without the pointer.
    pub fn is_active(&self) -> bool {
        !self.verdict.is_empty() || self.wrong.is_some() || self.thanks.is_some()
    }

    /// The two buttons, for where other actions stand beside them, and what came of the last press.
    pub fn thumbs(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let marks = [
            ("good", "thumb_up", "copilot.rating.good"),
            ("bad", "thumb_down", "copilot.rating.bad"),
        ];
        let of = cx.entity_id();
        let marks = marks.map(|(verdict, icon, words)| {
            let chosen = self.verdict == verdict;
            let (look, icon) = match chosen {
                true => (Look::Chosen, format!("{icon}-fill")),
                false => (Look::Quiet, icon.to_owned()),
            };
            let words = cx.text(words);
            round((verdict, of), look, self.busy, cx)
                .aria_label(words.clone())
                .aria_selected(chosen)
                .child(symbol(&icon).size(px(16.)))
                .says(words)
                .on_click(cx.listener(move |this, _, window, cx| this.rate(verdict, window, cx)))
                .named(verdict)
                .into_any_element()
        });
        let line = |words: SharedString, id: &'static str, role: Role| {
            div()
                .id(id)
                .relative()
                .role(role)
                .text_size(px(12.))
                .line_height(px(16.))
                .says(words)
        };
        let thanks = self.thanks.as_ref().map(|(_, words)| {
            line(words.clone(), "rated", Role::Status)
                .ms(px(4.))
                .text_color(cx.paint().on_surface_variant)
                .named("rated")
                .into_any_element()
        });
        let problem = self.problem.as_ref().map(|error| {
            line(cx.problem(error), "rating-failed", Role::Alert)
                .ms(px(4.))
                .text_color(cx.paint().error)
                .named("rating-failed")
                .into_any_element()
        });
        marks.into_iter().chain(thanks).chain(problem).collect()
    }

    /// What was wrong, while it is asked.
    pub fn wrong(&self) -> Option<Entity<Wrong>> {
        self.wrong.as_ref().map(|(wrong, _)| wrong.clone())
    }
}

/// On its own, under something that has no other actions.
impl Render for Rating {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        column()
            .gap(px(8.))
            .child(row().flex_wrap().gap(px(6.)).children(self.thumbs(cx)))
            .children(self.wrong())
    }
}
