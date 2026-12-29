//! What the assistant did on the way to an answer: each call as a line with how it ended, as the page has them
//! (`Step` and `ToolSteps` in `modules/copilot/client/Conversation.tsx`).

use crate::{drawn::capability_title, panel::triangle, talk::Talk, turn::Part};
use gpui::{
    AnyElement, App, Context, Hsla, IntoElement, ParentElement, Role, SharedString, Styled,
    Transformation, div, percentage, prelude::*, px, relative,
};
use gpui_component::{ActiveTheme, Sizable, spinner::Spinner};
use ows_api::copilot::run_read::Step;
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    parts::{column, row, symbol},
};
use std::ops::Range;

/// As many calls as are one line once all of them went well.
const MANY: usize = 3;

/// What a step does, in the words of the page.
pub fn step_words(
    capability: &str,
    title: &str,
    variant: &str,
    scoped: bool,
    cx: &App,
) -> SharedString {
    let own = match capability {
        "office.document.create" => "copilot.step.createOffice",
        "office.document.export" => "copilot.step.exportOffice",
        "office.doc.read" => "copilot.step.readDoc",
        "office.doc.write" => "copilot.step.writeDoc",
        "office.sheet.read" => "copilot.step.readSheet",
        "office.sheet.write" => "copilot.step.writeSheet",
        "office.slide.read" => "copilot.step.readSlides",
        "office.slide.change" => "copilot.step.changeSlides",
        "office.slide.add" => "copilot.step.addSlides",
        "workspace.task.get" => "copilot.step.checkTask",
        "sites.part.read" => "copilot.sitePart.read",
        "sites.part.replace" => "copilot.sitePart.replace",
        "automation.connection.read" if scoped => "copilot.source.read",
        "knowledge.passage.search" if scoped => "copilot.source.search",
        _ => "",
    };
    // What a program did on the person's computer is said by the step itself, as the command it ran.
    if capability == crate::computer::ACTS[0] && !title.is_empty() {
        return title.to_owned().into();
    }
    if own.is_empty() {
        capability_title(capability, variant, title, cx)
    } else {
        cx.text(own)
    }
}

/// How a step stands, as a sign and its color.
pub fn sign(outcome: &str, cx: &App) -> (AnyElement, Hsla) {
    let paint = cx.paint();
    let (icon, ink) = match outcome {
        "done" => ("check_circle", paint.success),
        "waiting" => ("schedule", paint.on_surface_variant),
        "conflict" => ("warning", paint.error),
        "failed" | "refused" | "declined" => ("error", paint.error),
        _ => ("error", paint.on_surface_variant),
    };
    let mark = if outcome == "running" {
        Spinner::new().small().into_any_element()
    } else {
        symbol(icon).size(px(18.)).into_any_element()
    };
    // As wide as the others while it turns, so that the words beside it stay where they are.
    let mark = row().size(px(18.)).flex_none().justify_center().child(mark);
    (mark.into_any_element(), ink)
}

/// Why it ended as it did: what the person reads at once, and what stands with the name of the capability. What a tool
/// that failed says can be a whole report. A refusal says what to do.
fn why(step: &Step, cx: &App) -> (Option<SharedString>, Option<SharedString>) {
    let Some(why) = step.reason.as_ref().filter(|why| !why.is_empty()) else {
        return (None, None);
    };
    let flow = match step.capability.as_str() {
        "automation.flow.run" => "copilot.step.flowFailed",
        "automation.flow.get" => "copilot.step.flowUnavailable",
        _ => "",
    };
    match step.outcome.as_str() {
        "done" => (None, None),
        "failed" if !flow.is_empty() => (Some(cx.text(flow)), None),
        "failed" => (None, Some(why.into())),
        _ => (Some(why.into()), None),
    }
}

/// The name of something in the workspace's own language.
pub fn code(words: impl Into<SharedString>, cx: &App) -> gpui::Div {
    div()
        .text_size(px(12.))
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(cx.paint().on_surface_variant)
        .says(words.into())
}
/// What a tool said, as it said it.
pub fn report(id: impl Into<gpui::ElementId>, words: SharedString, cx: &App) -> AnyElement {
    let paint = cx.paint();
    code(words, cx)
        .id(id)
        .mt(px(4.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(paint.surface_container_low)
        .line_height(px(20.))
        .max_h(px(168.))
        .overflow_y_scroll()
        .into_any_element()
}

/// Whether calls that followed each other are one line, which opens. What was decided on the way and what went wrong
/// stays in sight, and so does everything while the run works.
fn folds(state: &str, calls: &[Part]) -> bool {
    let went_well = |part: &Part| matches!(part, Part::Step { step, .. } if step.outcome == "done");
    state == "done" && calls.len() >= MANY && calls.iter().all(went_well)
}

impl Talk {
    /// Calls that followed each other, by their places among the parts of the turn.
    pub fn steps(
        &self,
        at: usize,
        places: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let turn = &self.rows[at].turn;
        let calls = &turn.parts[places.clone()];
        let (
            Some(Part::Step { step: first, .. }),
            Some(Part::Step {
                step: last,
                variant,
            }),
        ) = (calls.first(), calls.last())
        else {
            return None;
        };
        let paint = cx.paint();
        let key = format!("steps {}", first.call);
        let open = self.open.contains(&key);
        let head = folds(&turn.run.state, calls).then(|| {
            let title = step_words(&last.capability, &last.title, variant, turn.scoped(), cx);
            let count = [("count", calls.len().into())];
            let count = cx.text_with("copilot.steps.completed", &count);
            let turned = if open { 0.5 } else { 0. };
            row()
                .id(SharedString::from(&key))
                .relative()
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{title}, {count}")))
                .aria_expanded(open)
                .tab_index(0)
                .w_full()
                .gap(px(10.))
                .px(px(13.))
                .py(px(9.))
                .rounded(px(16.))
                .border_1()
                .border_color(gpui::transparent_black())
                .font_weight(MEDIUM)
                .cursor_pointer()
                .hover(|head| head.bg(paint.surface_container))
                .focus_visible(|head| head.border_color(paint.focus_ring))
                .child(
                    symbol("check_circle")
                        .size(px(18.))
                        .flex_none()
                        .text_color(paint.success),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(paint.on_surface)
                        .child(cut(title)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .says(count),
                )
                .child(
                    symbol("keyboard_arrow_down")
                        .size(px(16.))
                        .flex_none()
                        .transform(Transformation::rotate(percentage(turned))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.open.remove(&key) {
                        this.open.insert(key.clone());
                    }
                    this.grew(at, cx);
                }))
                .named("steps")
        });
        let lines = (head.is_none() || open).then(|| {
            let end = places.end;
            let lines = places.filter_map(|place| self.step(at, place, place + 1 == end, cx));
            let lines: Vec<_> = lines.collect();
            column().py(px(4.)).children(lines)
        });
        let steps = column()
            .w_full()
            .rounded(px(16.))
            .bg(paint.surface_container_low)
            .text_size(px(13.))
            .line_height(px(24.))
            .text_color(paint.on_surface_variant)
            .children(head)
            .children(lines);
        Some(steps.into_any_element())
    }

    /// One of them. A line leads from its sign to that of the next.
    fn step(
        &self,
        at: usize,
        place: usize,
        ends: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let turn = &self.rows[at].turn;
        let Part::Step { step, variant } = &turn.parts[place] else {
            return None;
        };
        let paint = cx.paint();
        let (mark, ink) = sign(&step.outcome, cx);
        let word = cx.text(&format!("copilot.step.{}", step.outcome));
        let (reason, detail) = why(step, cx);
        let open = self.open.contains(&step.call);
        let call = step.call.clone();
        let title = step_words(&step.capability, &step.title, variant, turn.scoped(), cx);
        let head = row()
            .id(("step", place))
            .relative()
            .role(Role::Button)
            .aria_label(title.clone())
            .aria_expanded(open)
            .tab_index(0)
            .self_to_start()
            .max_w_full()
            .items_start()
            .cursor_pointer()
            .gap(px(3.))
            .ms(px(-5.))
            .child(triangle(open).mt(px(4.)))
            .child(div().min_w_0().says(title))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&call) {
                    this.open.insert(call.clone());
                }
                this.grew(at, cx);
            }))
            .named(format!("step {}", step.capability));
        let more = open.then(|| {
            let detail = detail.map(|words| report(("report", place), words, cx));
            column()
                .child(code(step.capability.clone(), cx))
                .children(detail)
        });
        let words = column()
            .flex_1()
            .min_w_0()
            .child(head)
            .children(more)
            .children(reason.map(|reason| {
                div()
                    .mt(px(2.))
                    .text_color(paint.on_error_container)
                    .says(reason)
            }));
        let leads = (!ends).then(|| {
            div()
                .absolute()
                .starts_at(px(23.))
                .top(px(29.))
                .bottom(px(-6.))
                .w(px(1.))
                .bg(paint.outline_variant)
        });
        let mark = div()
            .flex_none()
            .mt(px(3.))
            .text_color(match step.outcome.as_str() {
                "running" => paint.primary,
                _ => ink,
            })
            .child(mark);
        let line = row()
            .relative()
            .items_start()
            .w_full()
            .gap(px(10.))
            .px(px(14.))
            .py(px(6.))
            .children(leads)
            .child(mark)
            .child(words)
            .child(
                div()
                    .flex_none()
                    .max_w(relative(0.5))
                    .text_color(ink)
                    .child(word),
            );
        Some(line.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(outcomes: &[&str]) -> Vec<Part> {
        let calls = outcomes.iter().map(|outcome| Part::Step {
            variant: "",
            step: Box::new(Step {
                outcome: (*outcome).into(),
                ..Default::default()
            }),
        });
        calls.collect()
    }

    #[test]
    fn calls_that_all_went_well_are_one_line_once_the_run_is_done() {
        let well = calls(&["done", "done", "done"]);
        assert!(folds("done", &well));
        assert!(!folds("running", &well) && !folds("failed", &well));
        assert!(!folds("done", &well[..2]));
        assert!(!folds("done", &calls(&["done", "failed", "done"])));
        assert!(!folds(
            "done",
            &calls(&["done", "done", "done", "proposed"])
        ));
    }
}
