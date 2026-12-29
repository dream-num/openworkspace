//! What would become of each thing, what became of it, and the imports of before.

use super::{Cancel, Import, Start};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, Role, ScrollEvent, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};
use gpui_component::{ActiveTheme, Disableable, button::ButtonVariants, scroll::ScrollableElement};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, When, Words,
    cards::{Tone, meter, note, state, table, words},
    cut::{cut, cut_in},
    fields::hint,
    parts::{Waits, Worded, bare, button, column, heading, quiet, row, small_button},
    pieces::filter,
    said::Kind,
    tip::Tip,
};
use serde::Deserialize;

/// A thing of the import, on two lines at most.
const ITEM: f32 = 54.;
/// As many as are seen at once. The half says that there are more.
const SEEN: f32 = 5.5;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    name: String,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Counts {
    will_import: i64,
    will_skip: i64,
    drive_files: i64,
    calendar_events: i64,
    contacts: i64,
    succeeded: i64,
    skipped: i64,
    failed: i64,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    source_path: String,
    target_app: String,
    target_path: Option<String>,
    status: String,
    reason: Option<String>,
    created_count: Option<i64>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct Room {
    allowed: bool,
    reason: Option<String>,
}
impl Default for Room {
    fn default() -> Self {
        Self {
            allowed: true,
            reason: None,
        }
    }
}
/// An import: one that was looked through, one that runs, or one that ended.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub archive_name: String,
    pub requested_by: Person,
    pub items: Option<Vec<Item>>,
    status: String,
    source_detected: String,
    target_user: Person,
    counts: Counts,
    quota_check: Room,
    error: Option<String>,
    warnings: Vec<String>,
    created_at: i64,
}

impl Job {
    /// Nothing was written yet, and the person decides.
    pub fn is_preview(&self) -> bool {
        self.status == "preview"
    }
    pub fn runs(&self) -> bool {
        matches!(&self.status[..], "queued" | "running")
    }
    /// How it is told to somebody who does something else.
    pub fn kind(&self) -> Kind {
        match &self.status[..] {
            "completed" => Kind::Done,
            "failed" | "completed_with_errors" => Kind::Problem,
            _ => Kind::Note,
        }
    }
    /// How many things came and did not come of it, or would.
    pub fn counted(&self, cx: &App) -> SharedString {
        let counts = self.so_far();
        let said = |count: i64| count.to_string().into();
        if self.is_preview() {
            let words = [
                ("willImport", said(counts.will_import)),
                ("willSkip", said(counts.will_skip)),
            ];
            return cx.text_with("drive.import.historyPreviewCounts", &words);
        }
        let words = [
            ("succeeded", said(counts.succeeded)),
            ("skipped", said(counts.skipped)),
            ("failed", said(counts.failed)),
        ];
        cx.text_with("drive.import.historyDoneCounts", &words)
    }
    fn stands(&self, cx: &App) -> Div {
        let tone = match &self.status[..] {
            "completed" => Tone::Good,
            "failed" | "completed_with_errors" => Tone::Bad,
            _ => Tone::Plain,
        };
        let text = cx.text(&format!("drive.import.status.{}", self.status));
        state(text, tone, cx).flex_none()
    }
    /// The counts of a run come with its end, and never for one that was cancelled, but its items come one by one:
    /// they are counted here.
    fn so_far(&self) -> Counts {
        let mut counts = self.counts.clone();
        if self.runs() || self.status == "cancelled" {
            let items = self.items.as_deref().unwrap_or_default();
            let count = |status| items.iter().filter(|item| item.status == status).count() as i64;
            (counts.succeeded, counts.skipped) = (count("succeeded"), count("skipped"));
            counts.failed = count("failed");
        }
        counts
    }
    /// How much of a run is done.
    fn done(&self) -> f64 {
        let items = self.items.as_deref().unwrap_or_default();
        let left = items.iter().filter(|item| item.waits()).count();
        1. - left as f64 / items.len().max(1) as f64
    }
}
impl Item {
    fn waits(&self) -> bool {
        self.status.starts_with("will_")
    }
}

/// Which of the things are listed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shows {
    All,
    Importable,
    Skipped,
    Failed,
}
impl Shows {
    const EACH: [(Self, &str); 4] = [
        (Self::All, "all"),
        (Self::Importable, "importable"),
        (Self::Skipped, "skipped"),
        (Self::Failed, "failed"),
    ];
    fn has(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Importable => matches!(&item.status[..], "will_import" | "succeeded"),
            Self::Skipped => matches!(&item.status[..], "will_skip" | "skipped"),
            Self::Failed => item.status == "failed",
        }
    }
}

impl Import {
    pub fn draw_report(&self, job: &Job, cx: &mut Context<Self>) -> Div {
        let source = cx.text(&format!("drive.import.source.{}", job.source_detected));
        let meta = [
            ("source", source.into()),
            ("target", (&job.target_user.name).into()),
        ];
        let head = row()
            .items_start()
            .gap(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(MEDIUM)
                            .child(cut_in(job.archive_name.clone(), 2)),
                    )
                    .child(hint(cx.text_with("drive.import.jobMeta", &meta), cx)),
            )
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(job.stands(cx))
                    .named(format!("import is {}", job.status)),
            );
        // The page names what keeps the files out in one strip, and what is to be known in another.
        let room = (!job.quota_check.allowed).then(|| {
            let why = job.quota_check.reason.clone().map(SharedString::from);
            why.unwrap_or_else(|| cx.text("drive.import.quotaExceededFallback"))
        });
        let wrong = room.into_iter().chain(job.error.clone().map(Into::into));
        let wrong: Vec<_> = wrong.map(|why| note("error", why, Tone::Bad, cx)).collect();
        let warned = (!job.warnings.is_empty())
            .then(|| note("warning", job.warnings.join(" • "), Tone::Look, cx));
        column()
            .gap(px(14.))
            .child(head)
            .children(job.runs().then(|| meter(job.done(), Tone::Plain, cx)))
            .child(draw_counts(job, cx))
            .children(wrong)
            .children(warned)
            .child(self.draw_acts(job, cx))
            .child(self.draw_filters(cx))
            .child(self.draw_items(job, cx))
    }

    fn draw_acts(&self, job: &Job, cx: &mut Context<Self>) -> Div {
        let busy = self.doing.is_some();
        const CANCELLED: &str = "drive.import.cancelledNotice";
        let cancel = |text: &str, cx: &mut Context<Self>| {
            button("import-cancel")
                .label(cx.text(text))
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.act::<Cancel>(CANCELLED, window, cx);
                }))
                .named("import-cancel")
        };
        let acts = row().gap(px(8.));
        let acts = if job.is_preview() {
            acts.child(
                button("import-start")
                    .primary()
                    .label(cx.text("drive.import.startQueuedImport"))
                    .waits(busy || job.counts.will_import == 0, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.act::<Start>("drive.import.startedNotice", window, cx);
                    }))
                    .named("import-start"),
            )
            .child(cancel("drive.import.cancelPreview", cx))
        } else if job.runs() {
            acts.child(cancel("drive.import.cancelJob", cx))
        } else {
            acts
        };
        // It is the quiet one beside others, and a button where it is alone.
        let anew = button("import-anew");
        let anew = if job.is_preview() || job.runs() {
            bare(anew, cx)
        } else {
            anew
        };
        acts.child(
            anew.label(cx.text("drive.import.reset"))
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| this.begin_anew(cx)))
                .named("import-anew"),
        )
    }

    fn draw_filters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filters = Shows::EACH.map(|(shows, name)| {
            let text = cx.text(&format!("drive.import.filter.{name}"));
            filter(name, text, self.shows == shows, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.shows = shows;
                    this.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
                    cx.notify();
                }))
                .named(format!("import-shows {name}"))
        });
        row()
            .id("import-filters")
            .role(Role::Group)
            .aria_label(cx.text("drive.import.filterItems"))
            .flex_wrap()
            .gap(px(6.))
            .children(filters)
    }

    /// The things that the filter lets through. There may be two thousand: only those in sight are drawn.
    fn draw_items(&self, job: &Job, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let shows = self.shows;
        let items = job.items.iter().flatten();
        let shown = items.filter(|item| shows.has(item)).count();
        let titles = ["colSourcePath", "colDestination", "colStatus", "colReason"];
        let titles =
            titles.map(|title| cx.text(&format!("drive.import.{title}")).into_any_element());
        let body = if shown == 0 {
            quiet(cx.text("drive.import.noMatchingItems"), cx)
                .px(px(12.))
                .py(px(10.))
                .into_any_element()
        } else {
            let list = uniform_list(
                "import-list",
                shown,
                cx.processor(
                    move |this: &mut Self, range: std::ops::Range<usize>, _, cx| {
                        let job = this.job.as_ref();
                        let items = job.and_then(|job| job.items.as_deref()).unwrap_or_default();
                        let items = items.iter().filter(|item| shows.has(item)).enumerate();
                        let items = items.skip(range.start).take(range.len());
                        items
                            .map(|(at, item)| draw_item(at, item, cx))
                            .collect::<Vec<_>>()
                    },
                ),
            )
            .track_scroll(&self.scroll)
            .size_full();
            div()
                .relative()
                .h(px(ITEM * (shown as f32).min(SEEN)))
                .on_scroll(scrolls_alone(&self.scroll))
                .child(list)
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };
        column()
            .id("import-items")
            .role(Role::Table)
            .aria_label(cx.text("drive.import.itemsTable"))
            .relative()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .overflow_hidden()
            .child(
                cells(titles)
                    .py(px(8.))
                    .bg(paint.surface_container)
                    .text_size(px(12.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface_variant),
            )
            .child(body)
            .named("import-items")
    }

    pub fn draw_earlier(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let titles = [
            ("colDate", Some(130.)),
            ("colArchive", None),
            ("colTarget", Some(110.)),
            ("colStatus", Some(140.)),
            ("colSummary", Some(160.)),
            ("colActions", Some(84.)),
        ];
        let titles = titles.map(|(title, width)| {
            let title = cx.text(&format!("drive.import.{title}"));
            (title, width)
        });
        let busy = self.doing.is_some();
        let rows = self.earlier.iter().enumerate().map(|(at, job)| {
            let id = job.id.clone();
            let name = format!("import-report {}", at + 1);
            vec![
                words(cx.long(job.created_at)),
                column()
                    .child(cut_in(job.archive_name.clone(), 2))
                    .child(hint(
                        cx.text(&format!("drive.import.source.{}", job.source_detected)),
                        cx,
                    ))
                    .into_any_element(),
                div()
                    .child(cut_in(job.target_user.name.clone(), 2))
                    .into_any_element(),
                row().child(job.stands(cx)).into_any_element(),
                words(job.counted(cx)),
                // Its words stand under those of the head and beside those of the line.
                row()
                    .ms(px(-10.))
                    .mt(px(-4.))
                    .child(
                        bare(small_button(name.clone()), cx)
                            .worded(cx.text("drive.import.viewReport"))
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.show(id.clone(), window, cx);
                            }))
                            .named(name),
                    )
                    .into_any_element(),
            ]
        });
        let rows = rows.collect();
        column()
            .relative()
            .gap(px(4.))
            .child(heading(cx.text("drive.import.historyTitle")))
            .child(table(titles.into(), rows, cx))
            .named("import-earlier")
    }
}

/// The dialog stays where it is until the list in it is at its end. The framework alone moves both at once.
fn scrolls_alone(
    list: &UniformListScrollHandle,
) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static {
    let list = list.0.borrow().base_handle.clone();
    move |event, window, cx| {
        // The list has heard of it before.
        let by = event.delta.pixel_delta(window.line_height()).y;
        let from = list.offset().y - by;
        let left = if by > px(0.) {
            -from
        } else {
            list.max_offset().y + from
        };
        if by != px(0.) && left > px(1.) {
            cx.stop_propagation();
        }
    }
}

/// The columns of the list, in its head and in each line.
fn cells(cells: [AnyElement; 4]) -> Div {
    let [source, target, status, reason] = cells;
    let wide = |cell| div().flex_1().min_w_0().child(cell);
    row()
        .w_full()
        .px(px(12.))
        .gap(px(12.))
        .child(wide(source))
        .child(wide(target))
        .child(div().flex_none().w(px(110.)).child(status))
        .child(wide(reason))
}

fn draw_item(at: usize, item: &Item, cx: &mut Context<Import>) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let app = cx.text(&format!("drive.import.targetApp.{}", item.target_app));
    let target = item.target_path.clone();
    let tone = match &item.status[..] {
        "succeeded" | "will_import" => Tone::Good,
        "failed" => Tone::Bad,
        _ => Tone::Plain,
    };
    let status = cx.text(&format!("drive.import.itemStatus.{}", item.status));
    let why = item.reason.clone().map(SharedString::from);
    let why = why.or_else(|| {
        let count = [("count", item.created_count?.to_string().into())];
        Some(cx.text_with("drive.import.createdCountLabel", &count))
    });
    let source = div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(12.))
        .line_height(px(18.))
        .child(cut_in(item.source_path.clone(), 2));
    let target = column().child(app).children(target.map(|path| {
        let ink = paint.on_surface_variant;
        div()
            .truncate()
            .text_size(px(12.))
            .text_color(ink)
            .child(cut(path))
    }));
    let reason = div()
        .id("reason")
        .line_height(px(18.))
        .when_some(item.reason.clone(), |cell, why| cell.tip(why))
        .child(cut_in(why.unwrap_or_else(|| "\u{2014}".into()), 2));
    cells([
        source.into_any_element(),
        target.into_any_element(),
        row().child(state(status, tone, cx)).into_any_element(),
        reason.into_any_element(),
    ])
    .id(at)
    .relative()
    .h(px(ITEM))
    .text_size(px(13.))
    .when(at > 0, |line| {
        line.border_t_1().border_color(paint.divider_soft)
    })
    .named(format!("import-item {}", item.source_path))
}

fn draw_counts(job: &Job, cx: &App) -> Div {
    let paint = cx.paint();
    let counts = job.so_far();
    let mut shown = vec![
        ("statDriveFiles", counts.drive_files),
        ("statCalendarEvents", counts.calendar_events),
        ("statContacts", counts.contacts),
    ];
    if job.is_preview() {
        shown.push(("statSkipped", counts.will_skip));
    } else {
        shown.extend([
            ("statSkipped", counts.skipped),
            ("statSucceeded", counts.succeeded),
            ("statFailed", counts.failed),
        ]);
    }
    let shown = shown.into_iter().map(|(name, count)| {
        column()
            .flex_1()
            .min_w(px(110.))
            .px(px(12.))
            .py(px(10.))
            .gap(px(2.))
            .rounded(px(8.))
            .bg(paint.surface_container)
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(MEDIUM)
                    .says(count.to_string()),
            )
            .child(hint(cx.text(&format!("drive.import.{name}")), cx))
    });
    row()
        .w_full()
        .flex_wrap()
        .items_stretch()
        .gap(px(10.))
        .children(shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job(value: serde_json::Value) -> Job {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_run_is_followed_by_its_items_and_a_preview_waits() {
        let items = |statuses: &[&str]| {
            let items = statuses.iter().map(|status| json!({ "status": status }));
            items.collect::<Vec<_>>()
        };
        let runs = job(json!({
            "status": "running", "items": items(&["succeeded", "skipped", "will_import", "will_skip"])
        }));
        assert!(runs.runs() && !runs.is_preview());
        assert!((runs.done() - 0.5).abs() < 1e-9);
        let counts = runs.so_far();
        assert_eq!((counts.succeeded, counts.skipped, counts.failed), (1, 1, 0));
        let stopped =
            job(json!({ "status": "cancelled", "items": items(&["succeeded", "will_import"]) }));
        assert_eq!(stopped.so_far().succeeded, 1);
        let begins = job(json!({ "status": "preview" }));
        assert!(begins.is_preview() && !begins.runs());
        // What the workspace says nothing about does not count as refused.
        assert!(begins.quota_check.allowed);
        assert_eq!(job(json!({ "status": "completed" })).kind(), Kind::Done);
        assert_eq!(job(json!({ "status": "expired" })).kind(), Kind::Note);
    }

    #[test]
    fn a_filter_takes_things_before_and_after_the_import() {
        let listed = |shows: Shows| {
            let each = ["will_import", "will_skip", "succeeded", "skipped", "failed"];
            let each = each.into_iter().filter(|status| {
                shows.has(&Item {
                    status: (*status).to_owned(),
                    ..Item::default()
                })
            });
            each.collect::<Vec<_>>()
        };
        assert_eq!(listed(Shows::All).len(), 5);
        assert_eq!(listed(Shows::Importable), ["will_import", "succeeded"]);
        assert_eq!(listed(Shows::Skipped), ["will_skip", "skipped"]);
        assert_eq!(listed(Shows::Failed), ["failed"]);
    }
}
