//! What the assistant did on the way to an answer: each call as a line with how it ended, as the page has them
//! (`Step` in `modules/copilot/client/Conversation.tsx`).

use crate::{drawn::capability_title, panel::triangle, talk::Talk, turn::Part};
use gpui::{
    AnyElement, App, Context, Hsla, IntoElement, ParentElement, Role, SharedString, Styled, div,
    prelude::*, px,
};
use gpui_component::{ActiveTheme, Sizable, spinner::Spinner};
use ows_api::copilot::run_read::Step;
use ows_ui::{
    Named, Paints, Words,
    parts::{column, row, symbol},
};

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
        .child(words.into())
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

impl Talk {
    /// A call among the parts of the turn.
    pub fn step(
        &self,
        at: usize,
        place: usize,
        scoped: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Part::Step { step, variant } = &self.rows[at].turn.parts[place] else {
            return None;
        };
        let paint = cx.paint();
        let (mark, ink) = sign(&step.outcome, cx);
        let word = cx.text(&format!("copilot.step.{}", step.outcome));
        let (reason, detail) = why(step, cx);
        let open = self.open.contains(&step.call);
        let call = step.call.clone();
        let title = step_words(&step.capability, &step.title, variant, scoped, cx);
        let head = row()
            .id(("step", place))
            .relative()
            .role(Role::Button)
            .aria_label(title.clone())
            .aria_expanded(open)
            .tab_index(0)
            .self_start()
            .max_w_full()
            .items_start()
            .cursor_pointer()
            .gap(px(3.))
            .ml(px(-5.))
            .child(triangle(open).mt(px(3.)))
            .child(div().min_w_0().child(title))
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
                    .child(reason)
            }));
        let line = row()
            .items_start()
            .w_full()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(paint.page)
            .text_size(px(13.))
            .line_height(px(24.))
            .text_color(paint.on_surface_variant)
            .child(symbol("build").size(px(18.)).flex_none().mt(px(1.)))
            .child(words)
            .child(
                row()
                    .flex_none()
                    .max_w(gpui::relative(0.5))
                    .h(px(24.))
                    .gap(px(4.))
                    .text_color(ink)
                    .child(mark)
                    .child(word),
            );
        Some(line.into_any_element())
    }
}
