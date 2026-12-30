//! The secretary in its largest size: the day it had, and beside it the draft it brings, as a page of it.

use super::{
    Loaded, MINUTE, Running, Secretary, View, Waiting,
    draw::{APART, leads, led, quiet},
    midnight,
    reckon::{Deed, Excerpt, Kind, Way},
    tasks,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, SharedString, Window, div, linear_color_stop,
    linear_gradient, prelude::*, relative,
};
use ows_ui::{
    MEDIUM, Named, Sides, When, Words,
    desk::{Tints, body, head, note, says, text, title, u},
    parts::{column, row},
};

/// What the dialogs show, where nothing is asked for.
pub(super) fn sample(cx: &App) -> View {
    let say = |id: &str| cx.text(&format!("copilot.desk.sample.{id}"));
    let today = midnight(cx);
    let at = |hour: f64, minute: f64| today + (hour * 60. + minute) * MINUTE;
    let deed = |id: &str, at: f64, can_undo: bool| Deed {
        id: id.to_owned(),
        at,
        text: say(id).to_string(),
        asked: Some(say(&format!("{id}Asked")).to_string()),
        failed: false,
        route: None,
        ways: (can_undo.then(|| Way::Operation(id.to_owned())))
            .into_iter()
            .collect(),
        undone: false,
        waits: None,
    };
    let waiting = |id: &str, kind: Kind| Waiting {
        id: id.to_owned(),
        kind,
        title: say(id),
        route: tasks(),
        facts: vec![],
        name: None,
        at: 0.,
        legible: false,
        can_undo: false,
        review: false,
    };
    let draft = Waiting {
        name: Some(say("draftName")),
        facts: vec![say("draftFacts")],
        legible: true,
        ..waiting("draft", Kind::Draft)
    };
    View {
        open: true,
        stopped: false,
        waiting: vec![draft, waiting("wish", Kind::Wish)],
        deeds: vec![
            deed("todos", at(9., 12.), true),
            deed("reply", at(10., 40.), false),
            deed("notes", at(11., 25.), true),
        ],
        running: Some(Running {
            id: None,
            title: say("running"),
            step: Some(say("step")),
            more: 0,
        }),
    }
}
fn sample_page(cx: &App) -> Excerpt {
    let lines = ["draftName", "draftOne", "draftTwo", "draftThree"].map(|id| {
        let text = cx.text(&format!("copilot.desk.sample.{id}"));
        (text.to_string(), id == "draftOne")
    });
    Excerpt {
        lines: lines.into(),
        rows: vec![],
    }
}

impl Secretary {
    pub(super) fn draw_large(
        &self,
        view: &View,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (frame, tints) = (self.frame, self.frame.tints(cx));
        let item = view.front(self.front.as_deref());
        let me = self.me(view.running.is_some(), window, cx);
        let free = if view.stopped {
            "copilot.desk.paused"
        } else {
            "copilot.desk.free"
        };
        let done = match view.deeds.len() {
            0 => cx.text(free),
            count => cx.text_with("copilot.desk.today", &[("count", count.into())]),
        };
        let waits = match view.waiting.len() {
            0 if view.stopped => cx.text("copilot.desk.pausedText"),
            0 if view.deeds.is_empty() => cx.text("copilot.desk.freeText"),
            0 => cx.text("copilot.desk.nothingWaits"),
            count => cx.text_with("copilot.desk.toCheck", &[("count", count.into())]),
        };
        let said = column()
            .child(title(done, 3, &frame))
            .child(text(waits, 2, &tints).mt(u(2.)));
        // The small card has no room for more than one deed above them; the page lets the line under them go there.
        let fits = item.is_none() && (!frame.compact || view.deeds.len() < 2);
        let ideas = fits.then(|| self.ideas(view, cx)).flatten();
        let field = self.field(view, cx).map(|field| field.pt(u(0.)));
        // The first of the two goes to the lower edge and takes the other with it.
        let led = ideas.is_some();
        let today = column()
            .min_h_0()
            .gap(u(if frame.compact { 12. } else { 14. }))
            .child(self.lead(me, said));
        let give = item.map(|item| self.give(view, item, window, cx));
        let list = self.list(view, item.is_some(), &tints, cx);
        let foot = |today: Div| {
            today
                .children(list)
                .children(ideas.map(gpui::Styled::mt_auto))
                .children(field.map(|field| if led { field.mt(u(0.)) } else { field }))
        };
        let content = body(&frame, &tints, false);
        if frame.compact {
            let give = give.map(|give| {
                let give = give.flex_none().pt(u(12.));
                give.border_t_1().border_color(tints.line)
            });
            return content
                .child(foot(today.children(give)).flex_1())
                .into_any_element();
        }
        if give.is_none() {
            return content.child(foot(today).flex_1()).into_any_element();
        }
        content
            .child(self.halves(foot(today), give, &tints))
            .into_any_element()
    }

    /// What it did last, one under the other, and what it is on at the end.
    fn list(
        &self,
        view: &View,
        brings: bool,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let compact = self.frame.compact;
        let running = usize::from(view.running.is_some());
        let most = if compact && brings { 3 } else { 4 };
        let from = view.deeds.len().saturating_sub((most - running).max(1));
        let shown = &view.deeds[from..];
        let count = shown.len() + running;
        let few = count < 3;
        let place = |line: Div| match (compact, few) {
            // On the small card they give way, so that the line under them stays whole.
            (true, _) => line.h(u(52.)).min_h(u(43.)).flex_shrink(1.),
            (_, true) => line.flex_none().h(u(58.)),
            // They come closer where the starting points under them take two lines.
            _ => line.flex_1().min_h(u(38.)),
        };
        let rows = shown.iter().enumerate().map(|(at, deed)| {
            let time = cx.clock().time(deed.at as i64);
            let route = deed.route.clone().unwrap_or_else(tasks);
            let words = head(deed.text.clone()).when(deed.undone, |words| {
                words.text_color(tints.soft).line_through()
            });
            let say = |id: &str| note(cx.text(id), 1, tints);
            let more = match deed.waits {
                _ if deed.undone => say("copilot.desk.wasUndone"),
                Some(Kind::Wish) => say("copilot.desk.asks").text_color(tints.ink),
                Some(Kind::Draft) => say("copilot.desk.brought").text_color(tints.ink),
                None if deed.failed => say("copilot.desk.failed"),
                None => note(deed.asked.clone().unwrap_or_default(), 1, tints),
            };
            let link = leads(("deed", at), deed.text.clone(), route, tints).child(led(words));
            let said = column().child(link.named(format!("deed-{at}"))).child(more);
            place(line(time, said, tints)).children(self.undo(at, deed, tints, cx))
        });
        let mut rows: Vec<_> = rows.collect();
        if let Some(running) = &view.running {
            let step = running.step.clone();
            let step = step.unwrap_or_else(|| cx.text("copilot.desk.starting"));
            let title = running.title.clone();
            let link = leads("now", title.clone(), tasks(), tints).child(led(head(title)));
            let said = column().child(link).child(note(step, 1, tints));
            let line = place(line(cx.text("copilot.desk.now"), said, tints));
            let halt = self.halt(running, tints, cx);
            rows.push(line.children(halt.filter(|_| !self.frame.sample)));
        }
        (count > 0).then(|| {
            let list = column().children(rows);
            if compact {
                list.flex_shrink(1.).min_h_0()
            } else if few {
                list.flex_none()
            } else {
                list.flex_1().min_h_0()
            }
        })
    }
    fn undo(
        &self,
        at: usize,
        deed: &Deed,
        tints: &Tints,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if deed.ways.is_empty() {
            return None;
        }
        let (off, said) = (self.busy.is_some(), cx.text("copilot.desk.undo"));
        let given = [("title", deed.text.clone().into())];
        let called = cx.text_with("copilot.desk.undoThis", &given);
        let (ways, told) = (deed.ways.clone(), (deed.id.clone(), deed.text.clone()));
        let undo = quiet(("undo", at), "undo", said, called, off, tints);
        let undo = undo.when(!off, |undo| {
            undo.on_click(cx.listener(move |this, _, window, cx| {
                this.go_back(ways.clone(), Some(told.clone()), window, cx);
            }))
        });
        Some(undo.named(format!("undo-{at}")))
    }

    /// What it brings: a page of the draft, its name, and the buttons that decide it.
    fn give(&self, view: &View, item: &Waiting, window: &Window, cx: &mut Context<Self>) -> Div {
        let tints = self.frame.tints(cx);
        let page = item.legible && !self.frame.compact;
        let page = page.then(|| self.page(item, &tints, window, cx));
        let verdict = self.verdict(view, item, true, cx);
        let verdict = match page {
            Some(_) => verdict.mt(u(0.)).pt(u(14.)),
            None => verdict,
        };
        column()
            .children(page)
            .child(self.named(item, if item.legible { 1 } else { 3 }, cx))
            .children(self.facts(item, cx))
            .child(verdict)
    }
    fn page(&self, item: &Waiting, tints: &Tints, window: &Window, cx: &App) -> AnyElement {
        let excerpt = if self.frame.sample {
            Some(sample_page(cx))
        } else {
            let read = self.draft.as_ref().filter(|draft| draft.0 == item.id);
            // Without the draft itself, what it changes is said in its place.
            read.and_then(|(_, _, excerpt)| match excerpt {
                Loaded::Waiting => None,
                Loaded::Ready(excerpt) => Some(excerpt.clone()),
                Loaded::Failed(_) => Some(Excerpt::default()),
            })
        };
        let width = self.frame.room().0 - self.half() - APART - 40.;
        let mark = tints.hue(4);
        let strong = |words: SharedString| {
            says(words, 2, 14., 20.)
                .flex_none()
                .mb(u(8.))
                .font_weight(MEDIUM)
        };
        let mut lines = vec![];
        if let Some(excerpt) = excerpt {
            let name = item.name.clone();
            let is_name = |text: &str| name.as_deref() == Some(text);
            let titled = excerpt.lines.first().is_some_and(|(text, _)| is_name(text));
            if excerpt.is_empty() {
                let facts = item.facts.iter().cloned();
                lines.extend(facts.map(|fact| paragraph(fact, false, width, mark, window)));
            } else if excerpt.rows.is_empty() {
                let name = name.clone().filter(|name| !titled && !name.is_empty());
                lines.extend(name.map(strong));
                lines.extend(excerpt.lines.into_iter().map(|(text, fresh)| {
                    if is_name(&text) {
                        strong(text.into())
                    } else {
                        paragraph(text.into(), fresh, width, mark, window)
                    }
                }));
            } else {
                lines.push(table(&excerpt.rows, tints));
            }
        }
        let fades = linear_gradient(
            180.,
            linear_color_stop(tints.tile.opacity(0.), 0.7),
            linear_color_stop(tints.tile, 1.),
        );
        leads("page", item.title.clone(), item.route.clone(), tints)
            .tab_index(-1)
            .flex_1()
            .min_h_0()
            .mb(u(16.))
            .child(
                column()
                    .size_full()
                    .overflow_hidden()
                    .rounded(u(8.))
                    .border_1()
                    .border_color(tints.line)
                    .px(u(19.))
                    .pt(u(15.))
                    .text_size(u(13.))
                    .line_height(u(18.))
                    .children(lines),
            )
            .child(div().absolute().inset_0().bg(fades))
            .into_any_element()
    }
}

/// A line of the day: when, what, and what can be done about it.
fn line(when: impl Into<SharedString>, said: Div, tints: &Tints) -> Div {
    row()
        .gap(u(14.))
        .border_t_1()
        .border_color(tints.line)
        .child(note(when, 2, tints).flex_none().w(u(40.)))
        .child(said.flex_1().min_w_0())
}

/// A paragraph of a draft. What is new in it stands on a ground of its own, line by line, as a pen marks it.
fn paragraph(text: SharedString, fresh: bool, width: f32, mark: Hsla, window: &Window) -> Div {
    let space = column().flex_none().mb(u(7.));
    if !fresh {
        return space.child(div().says(text));
    }
    let lines = wrapped(&text, width, window).into_iter().map(|line| {
        div()
            .ms(u(-3.))
            .px(u(3.))
            .rounded(u(2.))
            .bg(mark.opacity(0.3))
            .whitespace_nowrap()
            .says(line)
    });
    space.items_start().children(lines)
}
/// The lines a text is broken into in a place that wide.
fn wrapped(text: &SharedString, width: f32, window: &Window) -> Vec<String> {
    let rem = window.rem_size();
    let mut style = window.text_style();
    style.font_weight = FontWeight::NORMAL;
    let (size, runs) = (u(13.).to_pixels(rem), [style.to_run(text.len())]);
    let room = Some(u(width).to_pixels(rem));
    let shaped = window.text_system();
    let Ok(shaped) = shaped.shape_text(text.clone(), size, &runs, room, None) else {
        return vec![text.to_string()];
    };
    let mut ends = vec![];
    for line in &shaped {
        let runs = &line.unwrapped_layout.runs;
        ends.extend(line.wrap_boundaries().iter().filter_map(|end| {
            let run = runs.get(end.run_ix)?;
            Some(run.glyphs.get(end.glyph_ix)?.index)
        }));
    }
    ends.push(text.len());
    let mut from = 0;
    let lines = ends.into_iter().map(|end| {
        let line = text[from..end].trim().to_owned();
        from = end;
        line
    });
    lines.collect()
}
/// The rows of a sheet: the first is its head, and figures stand under each other.
fn table(rows: &[(Vec<String>, bool)], tints: &Tints) -> Div {
    let mark = tints.hue(4).opacity(0.26);
    let rows = rows.iter().enumerate().map(|(at, (cells, fresh))| {
        let others = cells.len().saturating_sub(1).max(1) as f32;
        let cells = cells.iter().enumerate().map(|(column, cell)| {
            let share = if column == 0 { 0.31 } else { 0.69 / others };
            let cell = says(cell.clone(), 1, 13., 18.)
                .flex_none()
                .w(relative(share))
                .px(u(7.))
                .py(u(6.));
            cell.when(column > 0, |cell| cell.along().justify_to_end())
        });
        let cells: Vec<_> = cells.collect();
        row()
            .border_b_1()
            .border_color(tints.line)
            .when(at == 0, |row| row.text_color(tints.soft))
            .when(*fresh, |row| row.bg(mark))
            .children(cells)
    });
    let rows: Vec<_> = rows.collect();
    column().flex_none().mx(u(-7.)).children(rows)
}
