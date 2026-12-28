//! What can be made at once of the projects a notice names: a table to follow them up with, and slides for the talk about
//! them. The person sees every row and slide first; nothing is written before they keep it.

use crate::{
    attach,
    notices::{Notices, named},
    panel::{dated, detail},
    proposed::ordered,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use ows_api::{
    copilot::{
        AgentConversationGet, AgentConversationGetInput,
        agent_conversation_get::{AgendaItem, Project},
    },
    office::{DocumentCreate, DocumentCreateInput},
};
use ows_ui::{
    Language, MEDIUM, Named, Paints, Route, When, Words,
    parts::{Pressed, button, column, framed, row, symbol, tonal},
    workspace::open_link,
};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    title: String,
    body: Vec<String>,
    notes: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Draft {
    Table(Vec<Vec<String>>),
    Slides(Vec<Slide>),
}

/// The time the agent suggests for a task, or why there is none. The times are said in the zone they are meant in, which
/// is named where `zone` says so.
pub fn time(slot: &AgendaItem, zone: bool, cx: &App) -> String {
    let Some(block) = &slot.block else {
        let why = if slot.blocked == Some(true) {
            "blocked"
        } else {
            "noTime"
        };
        return cx.text(&format!("copilot.projectAlert.{why}")).to_string();
    };
    let at = |text: &str| text.parse::<jiff::civil::DateTime>().ok();
    let clock = cx.clock();
    let said = match (at(&block.start), at(&block.end)) {
        (Some(start), Some(end)) => {
            let join = match cx.language() {
                Language::English => ", ",
                Language::Chinese => " ",
            };
            let day = clock.date_of(start.date());
            let (start, end) = (clock.time_as(start.time()), clock.time_as(end.time()));
            format!("{day}{join}{start} \u{2013} {end}")
        }
        _ => format!("{} \u{2013} {}", block.start, block.end),
    };
    match zone {
        true => format!("{said} ({})", block.time_zone),
        false => said,
    }
}
fn on_one_line(text: &str) -> String {
    text.split(['\r', '\n'])
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}
/// Words of a person stay words in a table, also where they look like a formula.
fn literal(text: String) -> String {
    match text.trim_start().starts_with(['=', '+', '@', '-']) {
        true => format!("'{text}"),
        false => text,
    }
}

/// `asked`: the kind that is wanted whether the projects press or not.
fn drafts(
    projects: &[Project],
    agenda: &[AgendaItem],
    asked: Option<&str>,
    cx: &App,
) -> Vec<Draft> {
    let head = ["project", "issue", "target", "action", "time", "source"];
    let head = head.map(|name| cx.text(&format!("copilot.material.{name}")).to_string());
    let mut rows = vec![head.to_vec()];
    let mut slides = vec![];
    let mut covered: HashSet<&str> = HashSet::new();
    let titled = |id: &str, title: &str| cx.text_with(id, &[("title", title.into())]).to_string();
    let task = |id: &str| Route::of(["calendar", "tasks", "item", id]).to_string();
    for project in projects {
        let page = Route::of(["projects", "p", &project.id]).with("section", "progress");
        let (mut body, mut notes) = (vec![], vec![]);
        for item in &project.items {
            let date = dated(&item.date, cx);
            let given = [("title", (&item.title).into()), ("date", date.into())];
            let issue = format!("copilot.projectAlert.{}", item.kind);
            let mut issue = cx.text_with(&issue, &given).to_string();
            if item.count > 1 {
                let more = [("count", (item.count - 1).into())];
                issue.push(' ');
                issue.push_str(&cx.text_with("copilot.projectAlert.more", &more));
            }
            let action = match (&item.overlap_with, &item.prerequisite, &item.open_task) {
                (Some(next), ..) => titled("copilot.material.compare", &next.title),
                (_, Some(next), _) => titled("copilot.material.verify", &next.title),
                (.., Some(next)) => titled("copilot.material.check", &next.title),
                _ if item.task_id.is_some() => titled("copilot.material.check", &item.title),
                _ => cx.text("copilot.material.confirm").to_string(),
            };
            let first = item.prerequisite.as_ref().or(item.open_task.as_ref());
            let first = first.map(|task| &task.id).or(item.task_id.as_ref());
            let slot = agenda.iter().find(|slot| Some(&slot.task_id) == first);
            let when = slot.map_or(String::new(), |slot| {
                match covered.insert(slot.task_id.as_str()) {
                    true => time(slot, true, cx),
                    false => titled("copilot.material.sameBlock", &slot.title),
                }
            });
            let source = item.task_id.as_deref().map_or(page.to_string(), task);
            let cells = [&project.title, &issue, &item.date, &action, &when, &source];
            rows.push(cells.into_iter().cloned().map(literal).collect());
            body.push(on_one_line(&issue));
            let said = [on_one_line(&action), when];
            let said: Vec<_> = said.into_iter().filter(|text| !text.is_empty()).collect();
            notes.push(said.join(" \u{b7} "));
        }
        for slot in agenda.iter().filter(|slot| slot.project_id == project.id) {
            if covered.insert(slot.task_id.as_str()) {
                let action = titled("copilot.material.check", &slot.title);
                let cells = [
                    &project.title,
                    &slot.title,
                    "",
                    &action,
                    &time(slot, true, cx),
                    &task(&slot.task_id),
                ];
                rows.push(cells.map(|cell| literal(cell.to_owned())).to_vec());
            }
        }
        if !body.is_empty() {
            let rest = body.split_off(body.len().min(3));
            slides.push(Slide {
                title: on_one_line(&project.title),
                body,
                notes: rest
                    .into_iter()
                    .chain(notes)
                    .filter(|note| !note.is_empty())
                    .collect(),
            });
        }
    }
    // One task that is late needs no talk. A deadline, or more than one project, does.
    let pressing = ["deadline", "approaching", "today", "milestone", "missed"];
    let mut items = projects.iter().flat_map(|project| &project.items);
    let review = projects.len() > 1 || items.any(|item| pressing.contains(&item.kind.as_str()));
    let mut drafts = vec![];
    if rows.len() > 2 || review || asked == Some("sheet") {
        drafts.push(Draft::Table(rows));
    }
    let talk = review || asked == Some("slide");
    if talk && (1..100).contains(&slides.len()) {
        let first = |slide: &Slide| format!("{} \u{b7} {}", slide.title, slide.body[0]);
        let order: Vec<_> = slides.iter().map(first).collect();
        let times = agenda.iter().filter(|slot| slot.block.is_some()).take(3);
        let times = times.map(|slot| {
            format!(
                "{} \u{b7} {}",
                on_one_line(&slot.title),
                time(slot, true, cx)
            )
        });
        let times: Vec<_> = times.collect();
        let body = match times.is_empty() {
            true => order.iter().take(3).cloned().collect(),
            false => {
                let lead = cx.text("copilot.material.suggested").to_string();
                std::iter::once(lead).chain(times).collect()
            }
        };
        let title = cx.text("copilot.material.brief").to_string();
        let cover = Slide {
            title,
            body,
            notes: order,
        };
        drafts.push(Draft::Slides(
            std::iter::once(cover).chain(slides).collect(),
        ));
    }
    drafts
}

impl Draft {
    fn name(&self, cx: &App) -> SharedString {
        cx.text(match self {
            Self::Table(_) => "copilot.material.tracker",
            Self::Slides(_) => "copilot.material.brief",
        })
    }
    fn count(&self, cx: &App) -> SharedString {
        match self {
            Self::Table(rows) => {
                let count = [("count", (rows.len() - 1).into())];
                cx.text_with("copilot.material.rows", &count)
            }
            Self::Slides(slides) => {
                let count = [("count", slides.len().into())];
                cx.text_with("copilot.material.slides", &count)
            }
        }
    }
    /// The draft as the workspace makes a file of it.
    fn file(&self, name: &str) -> Value {
        match self {
            Self::Table(rows) => json!({ "kind": "sheet", "name": name, "rows": rows }),
            Self::Slides(slides) => {
                let slides = slides.iter().map(|slide| {
                    let (body, notes) = (slide.body.join("\n"), slide.notes.join("\n"));
                    json!({ "title": slide.title, "body": body, "notes": notes })
                });
                let slides: Vec<_> = slides.collect();
                json!({ "kind": "slide", "name": name, "slides": slides })
            }
        }
    }
    /// What it is told by, so that another draft of the same kind begins anew.
    fn key(&self) -> String {
        let mut hasher = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&format!("{self:?}"), &mut hasher);
        format!("draft {:x}", std::hash::Hasher::finish(&hasher))
    }
}

/// A draft as it will be, in its dialog.
pub struct Preview {
    draft: Draft,
    /// The slides whose notes are unfolded.
    open: HashSet<usize>,
}
impl Preview {
    fn slides(&self, slides: &[Slide], cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let count = slides.len();
        let slides = slides.iter().enumerate().map(|(at, slide)| {
            let points = slide.body.iter().map(|point| {
                let words = div().flex_1().min_w_0().child(SharedString::from(point));
                row()
                    .items_start()
                    .child(crate::panel::point(cx))
                    .child(words)
            });
            let open = self.open.contains(&at);
            let words = cx.text("copilot.slideDraft.notes");
            let fold = crate::panel::fold(format!("notes-{at}"), words, open, cx);
            let fold = fold.py(px(6.)).on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&at) {
                    this.open.insert(at);
                }
                cx.notify();
            }));
            let title = row()
                .gap(px(12.))
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(MEDIUM)
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(paint.on_surface_variant)
                        .child(format!("{} / {count}", at + 1)),
                )
                .child(SharedString::from(&slide.title));
            column()
                .p(px(16.))
                .gap(px(8.))
                .bg(paint.surface)
                .border_1()
                .border_color(paint.outline_variant)
                .rounded(px(16.))
                .child(title)
                .children(points)
                .child(fold)
                .children(open.then(|| detail(slide.notes.join("\n"), cx)))
        });
        column().gap(px(12.)).children(slides).into_any_element()
    }
}
/// The columns of the table, as wide as the page has them.
const WIDTHS: [f32; 6] = [1.2, 2.7, 1.1, 2.2, 1.8, 1.2];

fn table(rows: &[Vec<String>], cx: &App) -> AnyElement {
    let paint = cx.paint();
    let rows = rows.iter().enumerate().map(|(at, cells)| {
        let first = cells.first().cloned().unwrap_or_default();
        let cells = cells.iter().enumerate().map(|(column, cell)| {
            let cell = match at > 0 && column + 1 == cells.len() {
                true => {
                    let to = cell.clone();
                    div()
                        .id(("source", at))
                        .text_color(paint.primary)
                        .aria_label(first.clone())
                        .pressed(cx.paint().focus_ring)
                        .hover(|source| source.underline())
                        .child(first.clone())
                        .on_click(move |_, window, cx| open_link(&to, window, cx))
                        .into_any_element()
                }
                false => SharedString::from(cell).into_any_element(),
            };
            div()
                .flex_grow(WIDTHS[column.min(5)])
                .flex_basis(px(0.))
                .min_w_0()
                .px(px(12.))
                .py(px(12.))
                .child(cell)
        });
        let line = row().items_start().children(cells);
        match at {
            0 => line.bg(paint.surface_container_low).font_weight(MEDIUM),
            _ => line.border_t_1().border_color(paint.outline_variant),
        }
    });
    let rows: Vec<_> = rows.collect();
    column()
        .overflow_hidden()
        .border_1()
        .border_color(paint.outline_variant)
        .rounded(px(12.))
        .children(rows)
        .into_any_element()
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = match &self.draft {
            Draft::Table(rows) => table(rows, cx),
            Draft::Slides(slides) => self.slides(&slides.clone(), cx),
        };
        div().text_size(px(14.)).line_height(px(22.)).child(shown)
    }
}

/// The drafts under a notice. None where there is nothing worth a file.
pub fn material(
    notices: &mut Notices,
    projects: &[Project],
    agenda: &[AgendaItem],
    cx: &mut Context<Notices>,
) -> Option<AnyElement> {
    let drafts = drafts(projects, agenda, None, cx);
    if drafts.is_empty() {
        return None;
    }
    let files = drafts.into_iter().map(|draft| {
        let file = div().flex_grow(1.).flex_basis(px(232.)).min_w_0();
        file.child(notices.material(draft, cx))
    });
    let files: Vec<_> = files.collect();
    let title = cx.text("copilot.material.prepared");
    let prepared = column()
        .gap(px(8.))
        .child(div().font_weight(FontWeight::BOLD).child(title))
        .child(row().flex_wrap().items_start().gap(px(12.)).children(files));
    Some(prepared.into_any_element())
}

impl Notices {
    /// Makes a draft a file, unless what it was made of is different by now.
    fn keep(&mut self, key: &str, file: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let (about, file) = (key.to_owned(), file.clone());
        self.act(
            key,
            window,
            cx,
            |api| {
                let now = api.call::<AgentConversationGet>(&AgentConversationGetInput::default());
                Ok(now.ok())
            },
            move |this, now, window, cx| {
                let Some(now) = now else {
                    let failed = cx.text("copilot.material.failed");
                    this.wrong.insert(about, failed);
                    return;
                };
                let mut told = now.notices;
                told.sort_by_key(|notice| notice.at);
                let latest = told.iter().enumerate().find_map(|(at, notice)| {
                    Some((named(&told, at)?, notice.agenda.clone().unwrap_or_default()))
                });
                let (projects, agenda) = latest.unwrap_or_default();
                let projects = ordered(projects.iter(), &agenda);
                let mut current = drafts(&projects, &agenda, None, cx).into_iter();
                if !current.any(|draft| draft.file(&draft.name(cx)) == file) {
                    let changed = cx.text("copilot.material.changed");
                    this.wrong.insert(about, changed);
                    return;
                }
                this.write(about, file, window, cx);
            },
        );
    }
    fn write(&mut self, about: String, file: Value, window: &mut Window, cx: &mut Context<Self>) {
        let once = self.once(&about);
        let key = about.clone();
        self.act(
            &about,
            window,
            cx,
            move |api| {
                let input = serde_json::from_value::<DocumentCreateInput>(file);
                let made = input.map(|input| api.call_once::<DocumentCreate>(&input, &once));
                Ok(made.ok().and_then(Result::ok))
            },
            move |this, made, _, cx| match made {
                Some(made) => drop(this.made.insert(key, made.id)),
                None => {
                    let failed = cx.text("copilot.material.failed");
                    this.wrong.insert(key, failed);
                }
            },
        );
    }

    /// One draft: what it holds behind its name, the file once it was kept, or that it was done away with.
    fn material(&mut self, draft: Draft, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let key = draft.key();
        if let Some(file) = self.made.get(&key).cloned() {
            return self.file(&file, cx);
        }
        let (kind, named) = match draft {
            Draft::Table(_) => ("sheet", "tracker"),
            Draft::Slides(_) => ("slide", "briefing"),
        };
        let (name, count) = (draft.name(cx), draft.count(cx));
        if self.discarded.contains(&key) {
            let again = format!("{} \u{b7} {name}", cx.text("copilot.next.restore"));
            let again = button("prepare-again")
                .ghost()
                .label(again)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.discarded.remove(&key);
                    cx.notify();
                }));
            return column()
                .gap(px(4.))
                .child(cx.text("copilot.next.discarded"))
                .child(row().child(again.named(format!("prepare again {named}"))))
                .into_any_element();
        }
        let wrong = self.wrong(&key, cx);
        let look = row()
            .id(SharedString::from(&key))
            .relative()
            .role(gpui::Role::Button)
            .aria_label(name.clone())
            .tab_index(0)
            .w_full()
            .gap(px(10.))
            .p(px(12.))
            .border_1()
            .border_color(paint.outline)
            .rounded(px(16.))
            .cursor_pointer()
            .hover(|look| look.bg(paint.state_hover))
            .child(attach::sign("", kind, 24., cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(20.))
                    .child(div().font_weight(MEDIUM).child(name))
                    .child(detail(count, cx).line_height(px(20.))),
            )
            .child(
                symbol("chevron_right")
                    .size(px(18.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .on_click(cx.listener(move |_, _, window, cx| keep(draft.clone(), window, cx)))
            .named(format!("look at {named}"));
        column()
            .gap(px(8.))
            .child(look)
            .children(wrong)
            .into_any_element()
    }
}

/// Shows a draft whole. It is made a file, or done away with, once the person says so.
fn keep(draft: Draft, window: &mut Window, cx: &mut Context<Notices>) {
    let (name, key) = (draft.name(cx), draft.key());
    let file = draft.file(&name);
    let shown = cx.new(|_| Preview {
        draft,
        open: HashSet::new(),
    });
    let view = cx.entity();
    let inner = ows_ui::frame::inner(window).size;
    let (width, most) = (inner.width - px(32.), inner.height - px(220.));
    window.open_dialog(cx, move |dialog, _, cx| {
        let (gone, away) = (view.clone(), key.clone());
        let discard = button("discard")
            .ghost()
            .label(cx.text("copilot.next.discard"))
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                gone.update(cx, |this, cx| {
                    this.discarded.insert(away.clone());
                    cx.notify();
                });
            });
        let (saved, about, file) = (view.clone(), key.clone(), file.clone());
        let save = tonal(
            button("confirm").label(cx.text("copilot.material.save")),
            cx,
        );
        let save = save.on_click(move |_, window, cx| {
            window.close_dialog(cx);
            saved.update(cx, |this, cx| this.keep(&about, &file, window, cx));
        });
        framed(dialog, name.clone(), f32::from(width).min(1000.))
            .child(
                div()
                    .max_h(most)
                    .overflow_y_scrollbar()
                    .child(shown.clone()),
            )
            .footer(
                row()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(discard.named("discard"))
                    .child(save.named("confirm")),
            )
    });
}

/// The draft of one project that a step asks for.
pub fn of_project(project: &Project, kind: &str, cx: &App) -> Option<(Draft, Value)> {
    let mut drafts = drafts(std::slice::from_ref(project), &[], Some(kind), cx).into_iter();
    let draft = drafts.find(|draft| match draft {
        Draft::Table(_) => kind == "sheet",
        Draft::Slides(_) => kind == "slide",
    })?;
    let file = draft.file(&draft.name(cx));
    Some((draft, file))
}
/// The same as it is shown.
pub fn shown(draft: Draft, cx: &mut App) -> Entity<Preview> {
    cx.new(|_| Preview {
        draft,
        open: HashSet::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_looks_like_a_formula_stays_words() {
        assert_eq!(literal("=SUM(A1)".into()), "'=SUM(A1)");
        assert_eq!(literal(" -5".into()), "' -5");
        assert_eq!(literal("Line 4".into()), "Line 4");
    }

    #[test]
    fn a_slide_keeps_its_points_and_notes() {
        let slide = Slide {
            title: "Line 4".into(),
            body: vec!["Late".into(), "Open".into()],
            notes: vec!["Ask Lin".into()],
        };
        let file = Draft::Slides(vec![slide]).file("Briefing");
        assert_eq!(file["slides"][0]["body"], "Late\nOpen");
        assert_eq!(file["kind"], "slide");
    }
}
