//! Traces: what one run, decision or call set off, inside the workspace and outside it, in the order it happened.

use crate::{
    draw::{flow_tabs, place, state_of, typed, unread},
    editor::form::lead,
    record, words,
};
use gpui::{
    App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::automation::{
    TraceList, TraceListInput, TraceTimeline, TraceTimelineInput, TraceTimelineOutput,
    trace_list::Trace, trace_timeline::Span,
};
use ows_ui::{
    CallError, Calls, Loaded, Named, Paints, Sides, Words, open,
    parts::{button, chip, column, failed, quiet, row, signed, symbol, waiting_rows},
    texts::grouped,
};

/// Which trace is meant: by its own id, by a correlation, or by the run it began with.
#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Trace(String),
    Correlation(String),
    Run(String),
}

pub struct Traces {
    of: Option<Of>,
    /// Nobody asked for the one that is shown: it is the newest that is known, until the list was read.
    is_newest: bool,
    list: Loaded<Vec<Trace>>,
    timeline: Option<Loaded<TraceTimelineOutput>>,
    search: Entity<InputState>,
    /// It stands under the run it is about: no other can be looked for there.
    compact: bool,
    _subscriptions: Vec<Subscription>,
}

/// A time in the unit it is read best in, rounded to a tenth of it as the page writes it. Nothing below a second.
fn measured(ms: i64) -> Option<(&'static str, String)> {
    let units = [("hours", 3_600_000), ("minutes", 60_000), ("seconds", 1000)];
    let (unit, whole) = units.into_iter().find(|(_, whole)| ms >= *whole)?;
    let tenths = (ms * 10 + whole / 2) / whole;
    Some((unit, format!("{}.{}", grouped(tenths / 10), tenths % 10)))
}
fn long(ms: i64, cx: &App) -> SharedString {
    match measured(ms) {
        Some((unit, count)) => {
            cx.text_with(&format!("flows.took.{unit}"), &[("count", count.into())])
        }
        None => cx.text_with("flows.took.milliseconds", &[("count", ms.into())]),
    }
}

impl Traces {
    pub fn new(of: Option<Of>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::beginning(of, false, window, cx)
    }
    fn beginning(
        of: Option<Of>,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = cx.text("flows.trace.searchPlaceholder");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.find(cx);
                }
            }),
            cx.follow(&["automation."], |this: &mut Self, cx| {
                // What somebody reads is not taken from them.
                this.is_newest &= this.of.is_none();
                this.read(cx);
            }),
        ];
        let mut this = Self {
            is_newest: of.is_none(),
            of,
            list: Loaded::Waiting,
            timeline: None,
            search,
            compact,
            _subscriptions: subscriptions,
        };
        this.read(cx);
        this
    }
    /// The trace of one run, for the page of that run.
    pub fn of_run(run: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::beginning(Some(Of::Run(run.to_owned())), true, window, cx)
    }
    /// The workspace answers again: what it could not be asked for is read now.
    pub fn answered(&mut self, cx: &mut Context<Self>) {
        if let Some(Loaded::Failed(CallError::Offline)) = self.timeline {
            self.read(cx);
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        if let Some(of) = self.of.clone() {
            let is_newest = self.is_newest;
            self.show(of, cx);
            self.is_newest = is_newest;
        }
        if self.compact {
            return;
        }
        let input = TraceListInput {
            limit: Some(30),
            ..Default::default()
        };
        cx.read::<TraceList>("", input, |this, answer, cx| {
            this.list.take(answer.map(|answer| answer.traces));
            // What is kept from before comes first, and may lack the newest.
            let newest = this.list.ready().and_then(|list| list.first());
            let newest = newest.map(|first| Of::Trace(first.trace_id.clone()));
            if this.is_newest
                && this.of != newest
                && let Some(newest) = newest
            {
                this.show(newest, cx);
                this.is_newest = true;
            }
        });
    }
    pub fn show(&mut self, of: Of, cx: &mut Context<Self>) {
        let mut input = TraceTimelineInput::default();
        match &of {
            Of::Trace(id) => input.trace_id = Some(id.clone()),
            Of::Correlation(id) => input.correlation_id = Some(id.clone()),
            Of::Run(id) => input.flow_run_id = Some(id.clone()),
        }
        if self.of.as_ref() != Some(&of) || self.timeline.is_none() {
            self.timeline = Some(Loaded::Waiting);
        }
        self.of = Some(of.clone());
        self.is_newest = false;
        cx.call::<TraceTimeline>(input, move |this, answer, cx| {
            if this.of.as_ref() == Some(&of) {
                this.timeline.get_or_insert(Loaded::Waiting).take(answer);
                cx.notify();
            }
        });
        cx.notify();
    }
    /// A trace's id, a whole `traceparent`, or anything else as a correlation.
    fn find(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let is_id =
            |text: &str| text.len() == 32 && text.chars().all(|letter| letter.is_ascii_hexdigit());
        let parts: Vec<_> = text.split('-').collect();
        let of = match &parts[..] {
            [only] if is_id(only) => Of::Trace(text),
            ["00", id, _, _] if is_id(id) => Of::Trace((*id).to_owned()),
            _ => Of::Correlation(text),
        };
        self.show(of, cx);
    }

    /// One hop: which way it went, what it was, how it ended and how long it took, and under it where it stands.
    fn hop(&self, span: &Span, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        let name = match span.operation_name.as_str() {
            name if name.starts_with("flow.run.started:") => cx.text("flows.trace.started"),
            name if span.channel == "flow" && name.contains(':') => words::step(name, cx),
            name => name.to_owned().into(),
        };
        let class = span.stage_time_class.as_deref();
        let class = class.map(|class| stage(class, None, cx));
        let failed = span.failure_class.as_ref().map(|class| {
            let words = cx.text(&format!("flows.stages.failure.{class}"));
            state_of("failed", words, cx)
        });
        let line = if span.status == "error" {
            paint.error
        } else {
            paint.primary
        };
        let record = span.external_record.as_ref().map(|record| {
            let place = record.connection_id.as_ref().zip(record.record_id.as_ref());
            let place = place.map(|(connection, id)| record::place(connection, id, None));
            let line = row()
                .id(SharedString::from(format!("hop {} record", span.id)))
                .gap(px(4.))
                .child(symbol("language").size(px(16.)))
                .says(record.label.clone());
            match place {
                Some(place) => line
                    .role(Role::Link)
                    .aria_label(record.label.clone())
                    .cursor_pointer()
                    .text_color(paint.primary)
                    .on_click(move |_, window, cx| open(place.clone(), window, cx)),
                None => line,
            }
        });
        let direction = cx.text(&format!("flows.trace.direction.{}", span.direction));
        let channel = cx.text(&format!("flows.trace.channel.{}", span.channel));
        let head = row()
            .flex_wrap()
            .gap(px(8.))
            .child(plain(direction, cx))
            .child(plain(channel, cx))
            .child(div().font_weight(FontWeight::BOLD).says(name))
            .child(ended(&span.status, cx))
            .children(span.duration_ms.map(|ms| quiet(long(ms, cx), cx)));
        let about = row()
            .flex_wrap()
            .gap(px(10.))
            .text_size(px(12.))
            .line_height(px(16.))
            .child(mono(span.traceparent.clone()))
            .child(quiet(words::when(span.started_at, cx), cx))
            .children(class)
            .children(failed)
            .children(record);
        div()
            .along()
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container_low)
            .child(div().w(px(3.)).flex_none().bg(line))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(10.))
                    .child(head)
                    .child(about),
            )
    }

    fn timeline(&self, whole: &TraceTimelineOutput, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        let part = |id: &str| {
            let title = div().font_weight(ows_ui::MEDIUM).says(cx.text(id));
            column().gap(px(8.)).child(title)
        };
        let hops = [("count", whole.summary.total_spans.into())];
        let hidden = whole.summary.redacted_span_count;
        let stages = whole.summary.by_stage_time_class.iter();
        let stages: Vec<_> = stages
            .filter(|stage| stage.count > 0 || stage.total_duration_ms > 0)
            .map(|one| {
                let took = long(one.total_duration_ms, cx);
                stage(&one.stage_time_class, Some(took), cx)
            })
            .collect();
        let drivers = whole.drivers.iter().map(|driver| {
            let system = driver.driver_system_name.clone();
            let system = system.unwrap_or_else(|| cx.text("flows.driver.outsideFallback").into());
            let (by, note) = if driver.driver_kind == "outside" {
                (
                    "flows.driver.drivenByOutside",
                    "flows.driver.outsideBoundaryHint",
                )
            } else {
                (
                    "flows.driver.drivenByWorkspace",
                    "flows.driver.workspaceBoundaryHint",
                )
            };
            let given = [("system", (&system).into())];
            let points = [
                ("flows.driver.startPoint", &driver.start_handover),
                ("flows.driver.endPoint", &driver.end_handover),
            ];
            column()
                .gap(px(6.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(paint.surface_container_low)
                .child(
                    row()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_weight(ows_ui::MEDIUM)
                                .says(cx.text_with(by, &given)),
                        )
                        .child(plain(
                            cx.text(&format!("flows.driver.state.{}", driver.handover_state)),
                            cx,
                        )),
                )
                .child(format!(
                    "{} \u{b7} {}",
                    cx.text(&format!("flows.driver.target.{}", driver.target_kind)),
                    driver.target_id
                ))
                .child(quiet(cx.text_with(note, &given), cx))
                .children(points.into_iter().filter_map(|(label, point)| {
                    let point = point.as_ref()?;
                    Some(quiet(format!("{}: {}", cx.text(label), point.name), cx))
                }))
        });
        let drivers: Vec<_> = drivers.collect();
        let records: Vec<_> = whole
            .external_references
            .iter()
            .map(|record| {
                let field = record.field.as_deref();
                let place = record::place(&record.connection_id, &record.record_id, field);
                row()
                    .id(SharedString::from(format!("record {}", record.id)))
                    .role(Role::Link)
                    .aria_label(record.display_label.clone())
                    .relative()
                    .flex_wrap()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .mx(px(-12.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|line| line.bg(paint.state_hover))
                    .on_click(move |_, window, cx| open(place.clone(), window, cx))
                    .child(symbol("language").size(px(18.)))
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .child(record.display_label.clone()),
                    )
                    .child(quiet(record.status_as_of_text.clone(), cx))
                    .child(symbol("open_in_new").size(px(14.)))
                    .named(format!("record {}", record.record_id))
            })
            .collect();
        let spans: Vec<_> = whole.spans.iter().map(|span| self.hop(span, cx)).collect();
        let took = long(whole.summary.total_duration_ms, cx);
        let summary = row()
            .flex_wrap()
            .gap(px(6.))
            .child(plain(cx.text_with("flows.trace.hopCount", &hops), cx))
            .child(signed(plain(took, cx), "schedule"))
            .children(whole.correlation_ids.iter().map(|id| {
                let id = [("id", id.into())];
                plain(cx.text_with("flows.trace.correlationChip", &id), cx)
            }))
            .when(hidden > 0, |chips| {
                let hidden = [("count", hidden.into())];
                let hidden = cx.text_with("flows.trace.redactedCount", &hidden);
                chips.child(chip(
                    hidden,
                    paint.warning_container,
                    paint.on_warning_container,
                ))
            });
        let parent = row()
            .flex_wrap()
            .gap(px(8.))
            .child(quiet(cx.text("flows.trace.traceparentLabel"), cx))
            .child(
                mono(whole.traceparent.clone())
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(8.))
                    .bg(paint.surface_tonal),
            );
        column()
            .relative()
            .gap(px(16.))
            .child(
                column()
                    .relative()
                    .px(px(14.))
                    .py(px(12.))
                    .gap(px(10.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface_container_low)
                    .child(parent)
                    .child(summary)
                    .named(format!("trace {}", whole.trace_id)),
            )
            .child(
                part("flows.trace.stageBreakdown")
                    .child(row().flex_wrap().gap(px(6.)).children(stages)),
            )
            .when(!drivers.is_empty(), |body| {
                body.child(part("flows.trace.driversHeading").children(drivers))
            })
            .when(!records.is_empty(), |body| {
                let records = row().flex_wrap().gap(px(8.)).children(records);
                body.child(part("flows.trace.externalRefsHeading").child(records))
            })
            .child(
                part("flows.trace.hopsHeading")
                    .children(spans)
                    .when(whole.spans.is_empty(), |body| {
                        body.child(lead(cx.text("flows.trace.noHops"), cx))
                    }),
            )
            .named("timeline")
    }

    /// The last ones, each by the beginning of its id, how it ended, and how many hops it had in what time.
    fn recent(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let open_id = match &self.timeline {
            Some(Loaded::Ready(timeline)) => timeline.trace_id.clone(),
            _ => String::new(),
        };
        let recent = self.list.ready().cloned().unwrap_or_default();
        let recent: Vec<_> = recent
            .into_iter()
            .map(|trace| {
                let id = trace.trace_id;
                let hops = [("count", trace.span_count.into())];
                let hops = cx.text_with("flows.trace.hopCount", &hops);
                let said = format!("{hops} \u{b7} {}", long(trace.total_duration_ms, cx));
                let short: String = id.chars().take(12).collect();
                let is_open = id == open_id;
                row()
                    .id(SharedString::from(format!("trace {id}")))
                    .role(Role::Button)
                    .aria_selected(is_open)
                    .aria_label(short.clone())
                    .tab_index(0)
                    .relative()
                    .flex_none()
                    .h(px(36.))
                    .px(px(12.))
                    .gap(px(8.))
                    .rounded_full()
                    .border_1()
                    .cursor_pointer()
                    .focus_visible(|pill| pill.border_color(paint.primary))
                    .map(|pill| {
                        if is_open {
                            pill.border_color(paint.primary)
                                .bg(paint.secondary_container)
                                .text_color(paint.on_secondary_container)
                        } else {
                            pill.border_color(paint.outline_variant)
                                .bg(paint.surface_container_low)
                                .hover(|pill| pill.border_color(paint.outline))
                        }
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search
                            .update(cx, |search, cx| search.set_value(&id, window, cx));
                        this.show(Of::Trace(id.clone()), cx);
                    }))
                    .child(mono(short))
                    .child(ended(&trace.status, cx))
                    .child(quiet(said, cx))
                    .named("trace")
            })
            .collect();
        row().flex_wrap().gap(px(8.)).children(recent)
    }
}

/// A word on a small ground.
fn plain(text: SharedString, cx: &App) -> Div {
    let paint = cx.paint();
    chip(text, paint.surface_container, paint.on_surface_variant)
}
fn ended(status: &str, cx: &App) -> Div {
    let kind = if status == "error" { "failed" } else { "done" };
    state_of(kind, cx.text(&format!("flows.trace.status.{status}")), cx)
}
/// An id, in letters of one width.
fn mono(id: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .font_family("Menlo")
        .text_size(px(12.))
        .child(id.into())
}
/// What time was spent on, by the color it has on the page, and how much.
fn stage(class: &str, took: Option<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    let color = match class {
        "model_processing" => paint.primary,
        "outside_call" => paint.tertiary,
        "waiting_for_person" => paint.warning,
        "waiting_for_approval" => paint.error,
        "waiting_for_outside_system" => paint.secondary,
        _ => paint.outline,
    };
    let badge = took.is_some();
    row()
        .flex_none()
        .gap(px(6.))
        .text_size(px(12.))
        .line_height(px(20.))
        .text_color(paint.on_surface_variant)
        .when(badge, |stage| {
            let stage = stage.px(px(8.)).rounded_full();
            stage.bg(paint.surface_container)
        })
        .child(div().size(px(10.)).flex_none().rounded_full().bg(color))
        .says(cx.text(&format!("flows.stages.class.{class}")))
        .children(took.map(|took| div().font_weight(FontWeight::BOLD).child(took)))
}

impl Render for Traces {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.timeline {
            Some(Loaded::Ready(timeline)) => self.timeline(timeline, cx).into_any_element(),
            Some(Loaded::Waiting) => waiting_rows(5).into_any_element(),
            Some(Loaded::Failed(error)) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                unread(error, "flows.gone.trace", again, cx).into_any_element()
            }
            None => match &self.list {
                Loaded::Failed(error) => {
                    let again = cx.listener(|this, _, _, cx| this.read(cx));
                    failed(error, again, cx).into_any_element()
                }
                Loaded::Waiting => waiting_rows(5).into_any_element(),
                Loaded::Ready(_) => quiet(cx.text("flows.trace.empty"), cx).into_any_element(),
            },
        };
        let title = column()
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(ows_ui::MEDIUM)
                    .says(cx.text("flows.trace.heading")),
            )
            .child(quiet(cx.text("flows.trace.lead"), cx));
        let find = row()
            .gap(px(8.))
            .child(typed("trace-search", &self.search, cx).flex_1())
            .child(
                button("open-trace")
                    .primary()
                    .label(cx.text("flows.trace.searchButton"))
                    .on_click(cx.listener(|this, _, _, cx| this.find(cx)))
                    .named("open-trace")
                    .flex_none(),
            );
        let recent = (self.list.ready()).is_some_and(|list| !list.is_empty());
        let recent = recent.then(|| self.recent(cx));
        let card = column()
            .px(px(20.))
            .py(px(18.))
            .gap(px(16.))
            .rounded(px(16.))
            .border_1()
            .border_color(cx.paint().outline_variant)
            .child(title)
            .when(!self.compact, |card| card.child(find).children(recent))
            .child(body);
        if self.compact {
            return card.into_any_element();
        }
        let tabs = flow_tabs("traces", cx);
        place(cx.text("flows.nav.label"), Some(tabs), card, cx).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_as_the_page_writes_it() {
        assert_eq!(measured(999), None);
        for (ms, unit, count) in [
            (1000, "seconds", "1.0"),
            (1249, "seconds", "1.2"),
            (1250, "seconds", "1.3"),
            (90_000, "minutes", "1.5"),
            (4_444_200_000, "hours", "1,234.5"),
        ] {
            assert_eq!(measured(ms), Some((unit, count.to_owned())), "{ms} ms");
        }
    }
}
