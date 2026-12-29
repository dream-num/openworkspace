//! Looking back: what the project came to in numbers, what the team learned, and the documents that say so.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants, input::TextareaState};
use ows_api::projects::{
    self as api, project_get::Project, project_report_generate::Report,
    project_report_list::Report as Report2,
};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Off, Paints, Sides, Words,
    cut::cut,
    open_link,
    parts::{
        Ask, Waits, button, column, failed, field, glyph, measured, quiet, row, toast_problem,
        waiting_rows,
    },
    share::{Shared, manage},
};
use serde_json::json;

use crate::{
    bits::{badge, counted, exactly, section_head, small, tool},
    goal::{Goal, Record, ReportGenerate, follow},
    reference::Counts,
    report::ask_models,
    sources::{FILE, ms},
};

pub struct Review {
    goal: Entity<Goal>,
    notes: Entity<TextareaState>,
    reports: Loaded<Vec<Report2>>,
    models: bool,
    busy: bool,
    made: Option<Report>,
    /// How wide the section is, as it was drawn last.
    room: f32,
    _heard: [Subscription; 2],
}
impl Review {
    pub fn new(goal: Entity<Goal>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("projects.panel.notesHint");
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .placeholder(hint)
        });
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            follow(&goal, cx, Self::read),
        ];
        ask_models(cx, |this: &mut Self, set_up| this.models = set_up);
        let mut review = Self {
            goal,
            notes,
            reports: Loaded::Waiting,
            models: false,
            busy: false,
            made: None,
            room: 0.,
            _heard: heard,
        };
        review.read(cx);
        review
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProjectReportListInput {
            project_id: self.goal.read(cx).id.clone(),
        };
        cx.call::<api::ProjectReportList>(input, |this, answer, _| {
            this.reports.take(answer.map(|answer| answer.reports));
        });
    }
    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let notes = self.notes.read(cx).value();
        let notes = notes.trim().chars().take(1500).collect::<String>();
        self.busy = true;
        let input = json!({
            "projectId": self.goal.read(cx).id, "format": "doc", "purpose": "retrospective",
            "useModel": self.models, "reviewNotes": notes,
        });
        cx.call_in::<ReportGenerate>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(report) => {
                    // The notes stay where no model could use them, so that they can be tried again.
                    if !fell_back(&report) {
                        this.notes
                            .update(cx, |notes, cx| notes.set_value("", window, cx));
                    }
                    this.made = Some(report);
                    this.goal.update(cx, |goal, cx| goal.saved(cx));
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
        cx.notify();
    }
}

/// Whether the model gave nothing and the project's records alone made it.
fn fell_back(report: &Report) -> bool {
    report.model_fallback.unwrap_or(false)
}

/// Sharing a review shares its document alone. Who reads it is chosen in Drive.
fn share(report: &Report2, window: &mut Window, cx: &mut App) {
    let (title, link) = (
        SharedString::from(report.title.clone()),
        report.href.clone(),
    );
    let shared =
        Shared::new(report.resource.id.clone(), "doc", report.title.clone()).role("viewer");
    Ask::new(
        cx.text("projects.review.shareTitle"),
        cx.text("projects.review.audience"),
    )
    .width(520.)
    .open(
        move |_, cx| {
            let link = link.clone();
            column()
                .gap(px(12.))
                .child(
                    row().child(
                        button("read-review")
                            .icon(glyph("description").size(px(16.)))
                            .label(title.clone())
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                open_link(&link, window, cx);
                            }),
                    ),
                )
                .child(div().says(cx.text("projects.review.check")))
                .child(quiet(cx.text("projects.review.access"), cx))
                .into_any_element()
        },
        move |window, cx| {
            manage(shared.clone(), window, cx);
            true
        },
        window,
        cx,
    );
}

/// Up to which width a report has several lines, in the place of columns with a head.
const NARROW: f32 = 680.;
impl Review {
    fn is_narrow(&self) -> bool {
        self.room > 0. && self.room <= NARROW
    }
    /// How much of everything the project came to.
    fn draw_totals(&self, goal: &Project, cx: &App) -> Div {
        let paint = cx.paint();
        let counts = Counts::of(goal).0;
        let totals = [
            ("tasks", counts[4]),
            ("files", counts[1]),
            ("meetings", counts[2]),
            ("approvals", counts[5]),
            ("findings", goal.open_findings_count as usize),
        ];
        let is_narrow = self.is_narrow();
        let (small, large) = if is_narrow { (12., 18.) } else { (13., 20.) };
        let totals = totals.into_iter().enumerate().map(|(at, (name, count))| {
            column()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(4.))
                .when(at > 0, |part| {
                    part.border_s_1().border_color(paint.outline_variant)
                })
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(px(small))
                        .text_color(paint.on_surface_variant)
                        .child(cut(cx.text(&format!("projects.retro.totals.{name}")))),
                )
                .child(
                    div()
                        .text_size(px(large))
                        .line_height(px(26.))
                        .font_weight(MEDIUM)
                        .says(count.to_string()),
                )
        });
        row()
            .items_stretch()
            .py(px(if is_narrow { 12. } else { 16. }))
            .rounded(px(16.))
            .bg(paint.surface_container_low)
            .children(totals.collect::<Vec<_>>())
    }
    /// The three columns of the reports: what it is called, when it was made, and sharing it.
    fn columns(name: AnyElement, date: AnyElement, act: Option<AnyElement>) -> Div {
        row()
            .gap(px(16.))
            .px(px(12.))
            .py(px(10.))
            .child(div().flex_1().min_w_0().child(name))
            .child(div().flex_none().w(px(174.)).child(date))
            .child(row().flex_none().w(px(160.)).justify_to_end().children(act))
    }
    fn draw_line(&self, report: &Report2, edits: bool, cx: &App) -> Div {
        let paint = cx.paint();
        let (ground, ink) = match report.format.as_str() {
            "site" => (paint.success_container, paint.on_success_container),
            "doc" | "smartdoc" => (paint.primary_container, paint.on_primary_container),
            "slide" => (paint.warning_container, paint.on_warning_container),
            _ => (paint.surface_container, paint.on_surface_variant),
        };
        let format = badge(
            cx.text(&format!("projects.retro.format.{}", report.format)),
            ground,
            ink,
        );
        let by = match report.generated_by_kind.as_str() {
            "secretary" => None,
            "model" => Some("projects.retro.ai"),
            _ => Some("projects.retro.template"),
        };
        let link = report.href.clone();
        let see = tool(
            SharedString::from(format!("report {}", report.id)),
            "",
            report.title.clone(),
            cx,
        )
        .child(glyph("open_in_new").size(px(16.)))
        .on_click(move |_, window, cx| open_link(&link, window, cx))
        .named(format!("report {}", report.title));
        let name = row()
            .min_w_0()
            .gap(px(4.))
            .child(format.flex_none())
            .child(div().min_w_0().overflow_hidden().child(see))
            .children(by.map(|by| quiet(cx.text(by), cx).flex_none()));
        let date = ms(&report.created_at).map(|at| exactly(at, cx));
        let date = quiet(date.unwrap_or_default(), cx).text_size(px(13.));
        let shares = edits && report.format == "doc" && report.resource.r#type == FILE;
        let one = report.clone();
        let share = shares.then(|| {
            let id = SharedString::from(format!("share {}", report.id));
            tool(id, "", cx.text("projects.review.share"), cx)
                .on_click(move |_, window, cx| share(&one, window, cx))
                .named(format!("share {}", report.title))
                .into_any_element()
        });
        let line = if self.is_narrow() {
            column()
                .px(px(8.))
                .py(px(12.))
                .gap(px(8.))
                .child(name)
                .child(row().justify_between().child(date).children(share))
        } else {
            Self::columns(name.into_any_element(), date.into_any_element(), share)
        };
        line.border_b_1().border_color(paint.outline_variant)
    }
    fn draw_reports(&self, edits: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let all = match &self.reports {
            Loaded::Waiting => return waiting_rows(2),
            Loaded::Failed(error) => {
                return failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx);
            }
            Loaded::Ready(all) if all.is_empty() => {
                return quiet(cx.text("projects.panel.noReports"), cx).text_size(px(14.));
            }
            Loaded::Ready(all) => all,
        };
        let head = (!self.is_narrow()).then(|| {
            Self::columns(
                cx.text("projects.retro.name").into_any_element(),
                cx.text("projects.retro.date").into_any_element(),
                None,
            )
            .text_size(px(13.))
            .text_color(paint.on_surface_variant)
            .border_b_1()
            .border_color(paint.outline_variant)
        });
        let lines = all.iter().map(|report| self.draw_line(report, edits, cx));
        column().children(head).children(lines.collect::<Vec<_>>())
    }
    /// What the team learned, and the button that writes a document of it.
    fn draw_writing(&self, goal: &Project, cx: &mut Context<Self>) -> Div {
        let keeps = goal.keeps().map(|held| {
            let words = if held {
                "projects.head.protected"
            } else {
                "projects.head.retention"
            };
            small(cx.text(words), false, cx)
        });
        let hint = if self.models {
            "projects.retro.help"
        } else {
            "projects.head.reviewTemplate"
        };
        let notes = div()
            .relative()
            .child(ows_ui::parts::area(&self.notes, cx).off(self.busy, cx))
            .named("review-notes");
        let refused = self.made.as_ref().is_some_and(fell_back);
        let label = if self.busy {
            "projects.retro.generating"
        } else if self.models && refused {
            "projects.head.retry"
        } else {
            "projects.panel.generate"
        };
        let write = button("write-review")
            .primary()
            .label(cx.text(label))
            .loading(self.busy)
            .waits(self.busy, cx)
            .on_click(cx.listener(|this, _, window, cx| this.write(window, cx)))
            .named("write-review");
        column()
            .gap(px(12.))
            .child(field(cx.text("projects.panel.notes"), notes, cx))
            .children(keeps)
            .child(
                row()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .gap_y(px(6.))
                    .child(write)
                    .child(quiet(cx.text(hint), cx).text_size(px(13.))),
            )
    }
}
impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let note = goal
            .archive_snapshot
            .as_ref()
            .and_then(|kept| kept["note"].as_str());
        let note = note.filter(|note| !note.is_empty()).map(|note| {
            let words = [("note", note.to_owned().into())];
            quiet(cx.text_with("projects.panel.archiveNote", &words), cx).text_size(px(14.))
        });
        let made = self.made.as_ref().map(|report| {
            let (name, words) = if fell_back(report) {
                ("review-fallback", "projects.head.fallback")
            } else if report.generated_by_kind == "model" {
                ("review-made", "projects.head.aiResult")
            } else {
                ("review-made", "projects.head.templateResult")
            };
            let link = report.href.clone();
            row()
                .relative()
                .flex_wrap()
                .gap(px(8.))
                .px(px(16.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(paint.surface_container_low)
                .child(div().min_w_0().says(cx.text(words)))
                .child(
                    tool("open-draft", "", cx.text("projects.panel.openDraft"), cx)
                        .child(glyph("open_in_new").size(px(16.)))
                        .on_click(move |_, window, cx| open_link(&link, window, cx)),
                )
                .named(name)
        });
        let edits = goal.editable();
        let write = edits.then(|| self.draw_writing(&goal, cx));
        let count = self.reports.ready().map(Vec::len);
        let reports = self.draw_reports(edits, cx);
        let measure = measured(
            |this: &mut Self, room, cx| {
                let now = f32::from(room.width);
                if std::mem::replace(&mut this.room, now) != now {
                    cx.notify();
                }
            },
            cx,
        );
        let ask = column()
            .gap(px(4.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .says(cx.text("projects.head.reviewQuestion")),
            )
            .child(quiet(cx.text("projects.head.reviewLead"), cx).text_size(px(13.)));
        column()
            .relative()
            .gap(px(16.))
            .child(measure)
            .child(section_head(cx.text("projects.panel.title.review"), div()))
            .child(ask)
            .child(self.draw_totals(&goal, cx))
            .children(note)
            .children(write)
            .children(made)
            .child(counted(cx.text("projects.panel.reports"), count, cx).mt(px(8.)))
            .child(reports)
    }
}
