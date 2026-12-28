//! What a search found: files by their names, the sources with their places, and the answer drawn from them. The lists
//! are cards of lines in the same columns, as `.ws-hit` of the page: the mark, what it is called, what it is, the day.

use super::{Again, Busy, CLOSE, NAMES, Results, Search, TIGHT, files::File};
use crate::kind;
use gpui::{
    AnyElement, App, Context, Div, FocusHandle, FontWeight, HighlightStyle, IntoElement, Role,
    SharedString, Stateful, StyledText, div, prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_ui::{
    Named, Paints, Route, When, Words, cut,
    look::over,
    open,
    parts::{Pressed, Waits, bare, button, card, column, large, row, small_button, symbol},
    passage::{Passage, marks, source_name},
    pieces::{app_color, app_mark, app_tile, star},
    report::report_button,
};

/// A line of a card of results.
struct Hit {
    mark: AnyElement,
    title: SharedString,
    starred: bool,
    /// Where in it the words stand, such as the page.
    position: Option<SharedString>,
    snippet: Option<String>,
    kind: SharedString,
    changed: i64,
    route: Option<Route>,
}

/// Where a line stands, and how it is drawn there.
struct Place<'a> {
    id: String,
    first: bool,
    last: bool,
    words: &'a str,
    wide: f32,
    /// What the arrows lead to.
    focus: Option<&'a FocusHandle>,
    /// Whether it can be opened: what was found before the last change cannot.
    live: bool,
}

impl Hit {
    fn draw(self, place: Place, cx: &App) -> Stateful<Div> {
        let paint = cx.paint();
        let (tight, close) = (place.wide <= TIGHT, place.wide <= CLOSE);
        let (side, gap) = if close { (14., 12.) } else { (20., 16.) };
        // The page's columns are parts of the line without what is at its sides.
        let inner = place.wide - 2. - 2. * side;
        let small = |size: f32| {
            div()
                .flex_none()
                .text_size(px(size))
                .line_height(px(19.))
                .text_color(paint.on_surface_variant)
        };
        let group = SharedString::from(place.id.clone());
        let route = self.route.filter(|_| place.live);
        let opens = route.is_some();
        let title = cut::cut_lit(&self.title, marks(&self.title, place.words), |found| {
            found.weight(FontWeight::BOLD)
        });
        let title = row()
            .min_w_0()
            .gap(px(8.))
            .child(
                div()
                    // Only what has an id knows of the pointer when its words are laid out.
                    .id("title")
                    .min_w_0()
                    .truncate()
                    .font_weight(ows_ui::MEDIUM)
                    .when(opens, |title| {
                        title.group_hover(group.clone(), |title| title.text_color(paint.primary))
                    })
                    .child(title),
            )
            .children(
                self.starred
                    .then(|| symbol("star-fill").size(px(16.)).flex_none()),
            )
            .children(self.position.map(|at| small(13.).child(at)));
        let day = (self.changed > 0).then(|| {
            let date = cx.clock().at(self.changed).date();
            SharedString::from(cx.clock().dated(date))
        });
        let copy = column()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(title)
            .children(self.snippet.map(|text| {
                div()
                    .text_color(paint.on_surface_variant)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(found_in(text, place.words))
            }));
        let line = row()
            .id(group.clone())
            .group(group)
            .role(Role::Link)
            .aria_label(self.title)
            .relative()
            .min_h(px(56.))
            .gap(px(gap))
            .px(px(side))
            .py(px(if tight { 12. } else { 14. }))
            .text_size(px(14.))
            .line_height(px(20.3))
            .when(!place.first, |line| {
                line.border_t_1().border_color(paint.outline_variant)
            })
            // The corners of the card, which cuts nothing off.
            .when(place.first, |line| line.rounded_t(px(15.)))
            .when(place.last, |line| line.rounded_b(px(15.)))
            .when_some(route, |line, route| {
                // Its name: every line has it.
                line.pressed(paint.focus_ring)
                    .hover(|line| line.bg(paint.state_hover))
                    .on_click(move |_, window, cx| open(route.clone(), window, cx))
            });
        let line = match place.focus.filter(|_| opens) {
            Some(focus) => line.track_focus(focus),
            None => line,
        };
        if tight {
            // What it is and its day stand under it.
            let under = row()
                .gap(px(12.))
                .child(small(12.).flex_1().min_w_0().child(cut::cut(self.kind)))
                .children(day.map(|day| small(12.).child(day)));
            return line
                .child(div().flex_none().w(px(20.)).child(self.mark))
                .child(copy.child(under));
        }
        line.child(row().flex_none().w(px(24.)).child(self.mark))
            .child(copy)
            .child(
                small(13.)
                    .w(px((inner * 0.16).max(110.)))
                    .min_w_0()
                    .child(cut::cut(self.kind)),
            )
            .child(
                small(13.)
                    // A day in Chinese needs a little more than the page gives it.
                    .w(px((inner * 0.13).max(108.)))
                    .whitespace_nowrap()
                    .text_right()
                    .children(day),
            )
    }
}

/// A text of several lines with the words that were searched for in bold.
fn found_in(text: String, words: &str) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let places: Vec<_> = marks(&text, words)
        .into_iter()
        .map(|place| (place, bold))
        .collect();
    StyledText::new(text).with_highlights(places)
}

/// A file that was found by its name.
fn of_file(file: &File, cx: &App) -> Hit {
    Hit {
        mark: kind::mark_of_file(file, 20., cx),
        title: file.name.clone().into(),
        starred: file.is_starred(),
        position: None,
        snippet: None,
        kind: kind::name(file, cx).unwrap_or_else(|| cx.text("knowledge.kind.file")),
        changed: file.changed(),
        route: Some(file.route()),
    }
}
/// The passage as a line. The title is the file's name, else the first words where they are short enough for one, and
/// what the title says is not said again under it.
fn of_passage(passage: &Passage, file: Option<&File>, cx: &App) -> Hit {
    let text = passage.text.trim();
    let first = text.lines().next().unwrap_or_default().trim();
    let short = !first.is_empty() && first.chars().count() <= 120;
    let title: SharedString = match file {
        Some(file) => file.name.clone().into(),
        None if short => first.to_owned().into(),
        None => passage.source(cx),
    };
    let rest = if first == title.as_ref() {
        &text[first.len()..]
    } else {
        text
    };
    let snippet = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    let kind = file.and_then(|file| kind::name(file, cx));
    Hit {
        mark: match file {
            Some(file) => kind::mark_of_file(file, 20., cx),
            None => app_mark(passage.module(), 20., cx),
        },
        title,
        starred: file.is_some_and(File::is_starred),
        position: passage.position(cx),
        snippet: (!snippet.is_empty()).then_some(snippet),
        kind: kind.unwrap_or_else(|| passage.source(cx)),
        changed: passage.updated_at,
        route: match file.filter(|file| file.is_folder()) {
            Some(folder) => Some(folder.route()),
            None => passage.route(),
        },
    }
}

/// The card around the lines.
fn list(lines: Vec<AnyElement>, cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .rounded(px(16.))
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .children(lines)
}
/// What a list holds and how much of it, with what else stands in its head.
fn title(text: &str, count: usize, more: bool, cx: &App) -> Div {
    let count = format!("{count}{}", if more { "+" } else { "" });
    row()
        .mt(px(14.))
        .mb(px(6.))
        .min_h(px(36.))
        .flex_wrap()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(20.))
                .font_weight(FontWeight::BOLD)
                .child(cx.text(text)),
        )
        .child(
            div()
                .text_size(px(14.))
                .text_color(cx.paint().on_surface_variant)
                .child(count),
        )
}
/// A line of words between the filters and what was found.
fn said(role: Role, name: &'static str, text: SharedString) -> Stateful<Div> {
    row()
        .id(name)
        .role(role)
        .relative()
        .mt(px(16.))
        .text_size(px(16.))
        .line_height(px(20.))
        .child(div().min_w_0().child(text))
        .named(name)
}
/// Where nothing stands, and what to do about it.
fn nothing(cx: &App) -> Div {
    column()
        .relative()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(52.))
        .text_size(px(14.))
        .text_center()
        .text_color(cx.paint().on_surface_variant)
}

impl Search {
    /// What stands under the filters.
    pub(super) fn draw_found(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        if !self.filters.are_days_in_order() {
            let words = cx.text("knowledge.search.invalidDate");
            parts.push(said(Role::Alert, "problem", words).into_any_element());
        }
        if self.busy == Some(Busy::Answering) {
            let words = cx.text("knowledge.search.answering");
            parts.push(said(Role::Status, "answering", words).into_any_element());
        }
        if let Some((error, again)) = &self.failure
            && (*again != Again::Answer || self.can_answer)
        {
            let retry = bare(button("retry"), cx)
                .px(px(12.))
                .label(cx.text("knowledge.search.retry"))
                .on_click(cx.listener(|this, _, _, cx| this.again(cx)))
                .named("retry");
            let line = said(Role::Alert, "problem", cx.problem(error));
            parts.push(line.gap(px(4.)).child(retry).into_any_element());
        }
        if let Some(results) = &self.results {
            parts.extend(self.draw_answer(results, cx));
            let missing = &results.page.unavailable_modules;
            if !missing.is_empty() {
                let missing: Vec<_> = missing.iter().map(|one| source_name(one, cx)).collect();
                let missing = missing.join(", ");
                let words =
                    cx.text_with("knowledge.search.partial", &[("sources", missing.into())]);
                parts.push(said(Role::Status, "partial", words).into_any_element());
            }
            parts.extend(self.draw_names(results, cx));
            parts.extend(self.draw_passages(results, cx));
            let is_empty = results.names.is_empty()
                && results.passages.is_empty()
                && results.page.next_cursor.is_none();
            if is_empty && self.is_current && self.failure.is_none() {
                let empty = nothing(cx)
                    .child(large("search").size(px(48.)))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.paint().on_surface)
                            .child(cx.text("knowledge.search.empty")),
                    )
                    .child(cx.text("knowledge.search.tryAgain"));
                parts.push(empty.named("empty").into_any_element());
            }
        }
        if self.line.is_empty() && !self.is_browsing() {
            let anywhere = self.has_drive() && self.filters.source.is_empty();
            let words = cx.text(if anywhere {
                "knowledge.search.hint"
            } else {
                "knowledge.search.enter"
            });
            // On the page a line of words has as much again over and under it.
            let hint = nothing(cx).child(words).named("hint");
            parts.push(hint.into_any_element());
        }
        parts
    }

    fn draw_names(&self, results: &Results, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = results.names.len();
        if count == 0 {
            return None;
        }
        let words = results.request["query"].as_str().unwrap_or_default();
        let shown = count.min(self.names);
        let lines = results.names.iter().take(shown).enumerate();
        let lines = lines.map(|(at, file)| {
            let place = Place {
                id: format!("file {}", file.id),
                first: at == 0,
                last: at + 1 == shown,
                words,
                wide: self.wide,
                focus: self.lines.get(at),
                live: self.is_current,
            };
            let line = of_file(file, cx).draw(place, cx);
            line.named(format!("file {}", file.name)).into_any_element()
        });
        let lines = lines.collect();
        let more = (count > shown).then(|| {
            bare(button("more-names"), cx)
                .px(px(12.))
                .label(cx.text("knowledge.search.moreNames"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.names += NAMES.1;
                    cx.notify();
                }))
                .named("more-names")
        });
        Some(
            column()
                .child(title("knowledge.search.names", count, false, cx))
                .child(list(lines, cx))
                .children(more.map(|more| row().child(more)))
                .into_any_element(),
        )
    }

    fn draw_passages(&self, results: &Results, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = results.passages.len();
        let has_more = results.page.next_cursor.is_some();
        if count == 0 && !has_more {
            return None;
        }
        let words = results.request["query"].as_str().unwrap_or_default();
        let before = results.names.len().min(self.names);
        let lines = results.passages.iter().enumerate().map(|(at, passage)| {
            let place = Place {
                id: format!("source {}", passage.id),
                first: at == 0,
                last: at + 1 == count,
                words,
                wide: self.wide,
                focus: self.lines.get(before + at),
                live: self.is_current,
            };
            let line = of_passage(passage, self.file(passage), cx).draw(place, cx);
            line.named(format!("result {}", at + 1)).into_any_element()
        });
        let lines: Vec<_> = lines.collect();
        let waits = self.busy.is_some() || !self.is_current;
        // It is the person's agent who answers, by its name.
        let agent = self.agent.clone();
        let agent = agent.filter(|_| self.can_answer && count > 0);
        let ask = agent.map(|name| {
            let label = cx.text_with("knowledge.search.ask", &[("name", name.into())]);
            small_button("ask")
                .primary()
                .waits(waits, cx)
                .h(px(32.))
                .px(px(14.))
                .accessibility_label(label.clone())
                .child(
                    row()
                        .gap(px(8.))
                        .text_size(px(14.))
                        .child(star(20.))
                        .child(label),
                )
                .on_click(cx.listener(|this, _, _, cx| this.ask(cx)))
                .named("ask")
        });
        let report = (count > 0).then(|| self.draw_report("search", words, cx));
        let head = title("knowledge.search.sources", count, has_more, cx)
            .children(report.flatten())
            .child(div().flex_1())
            .children(ask);
        let more = has_more.then(|| {
            bare(button("more-sources"), cx)
                .px(px(12.))
                .label(cx.text("knowledge.search.more"))
                .when(waits, |button| {
                    gpui_component::Disableable::disabled(button, true)
                })
                .on_click(cx.listener(|this, _, _, cx| this.search(true, cx)))
                .named("more-sources")
        });
        Some(
            column()
                .child(head)
                .children((count > 0).then(|| list(lines, cx)))
                .children(more.map(|more| row().child(more)))
                .into_any_element(),
        )
    }

    /// The file a passage stands in.
    fn file(&self, passage: &Passage) -> Option<&File> {
        let files = self.files.as_ref().filter(|_| passage.is_file());
        files?.get(&passage.resource.id)
    }

    fn draw_report(&self, about: &str, words: &str, cx: &App) -> Option<AnyElement> {
        let words: String = words.chars().take(120).collect();
        let output = format!("{about}:{words}");
        self.reports
            .then(|| report_button(output, "search_result", cx).into_any_element())
    }

    fn draw_answer(&self, results: &Results, cx: &mut Context<Self>) -> Option<AnyElement> {
        let answer = self.answer.as_ref()?;
        if !answer.found {
            let words = cx.text("knowledge.search.noAnswer");
            return Some(said(Role::Status, "answer", words).into_any_element());
        }
        let paint = cx.paint();
        let words = results.request["query"].as_str().unwrap_or_default();
        let count = answer.sources.len();
        let lines = answer.sources.iter().enumerate().map(|(at, passage)| {
            let mut hit = of_passage(passage, self.file(passage), cx);
            // The number is how the answer over it names the source.
            hit.mark = div()
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .child(format!("[{}]", at + 1))
                .into_any_element();
            let place = Place {
                id: format!("answered {at}"),
                first: false,
                last: at + 1 == count,
                words,
                wide: self.wide,
                focus: None,
                live: true,
            };
            hit.draw(place, cx).into_any_element()
        });
        let lines: Vec<_> = lines.collect();
        // The page shows the words as they came. Here their marks are drawn, and their numbers lead to the sources.
        let content = row()
            .items_start()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(answer.draw("search-answer", cx)),
            )
            .children(self.draw_report("search-answer", words, cx));
        let color = app_color("copilot");
        Some(
            card(cx)
                .relative()
                .mt(px(16.))
                .rounded(px(16.))
                .bg(paint.surface)
                .border_color(over(color, 0.35, paint.surface))
                .child(
                    row()
                        .items_start()
                        .gap(px(12.))
                        .p(px(16.))
                        .rounded_t(px(15.))
                        .when(count == 0, |head| head.rounded_b(px(15.)))
                        .bg(over(color, 0.05, paint.surface))
                        .child(app_tile("copilot", 28., cx))
                        .child(div().flex_1().min_w_0().child(content)),
                )
                .children(lines)
                .named("answer")
                .into_any_element(),
        )
    }
}
