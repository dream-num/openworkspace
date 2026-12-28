//! What stands around an answer: how the times in the question were read, and what the answer comes from. The page has
//! them in `TimeNote.tsx` and `TurnSources.tsx` of `modules/copilot/client`.

use crate::{
    panel::{self, dated, fold},
    sources,
    talk::Talk,
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Role, SharedString, Styled,
    StyledText, div, prelude::*, px,
};
use jiff::civil::{Date, DateTime, Time, Weekday};
use ows_api::copilot::run_read::{SourceCitation, Value2};
use ows_ui::{
    MEDIUM, Named, Paints, Route, When, Words, open, open_link,
    parts::{column, row, symbol},
    passage::Passage,
    pieces::app_mark,
};
use std::collections::HashSet;

/// `Fri, Jan 1, 2027`, as the page writes a day that was read.
fn day(date: Date, cx: &App) -> String {
    let named = cx.clock().weekday(date.weekday(), false);
    let dated = dated(&date.to_string(), cx);
    match cx.language() {
        ows_ui::Language::English => format!("{named}, {dated}"),
        ows_ui::Language::Chinese => format!("{dated}{named}"),
    }
}
/// A reading of a time, as the person writes dates.
fn shown(value: &Value2, cx: &App) -> String {
    let text = |text: &Option<String>| text.clone().unwrap_or_default();
    let on = |date: &Option<String>| {
        let date = text(date);
        date.parse::<Date>().map_or(date, |date| day(date, cx))
    };
    match value.kind.as_str() {
        "date" => on(&value.date),
        "range" => {
            // The end is the day after the last one: next week ends on its Sunday.
            let last = text(&value.end).parse::<Date>().ok();
            let last = last.and_then(|end| end.yesterday().ok());
            let first = text(&value.start).parse::<Date>().ok();
            match (first, last) {
                (Some(first), Some(last)) if last > first => {
                    format!("{} \u{2013} {}", day(first, cx), day(last, cx))
                }
                _ => on(&value.start),
            }
        }
        "time" => {
            let time = text(&value.time);
            let read = time.parse::<Time>();
            read.map_or(time, |time| cx.clock().time_as(time))
        }
        _ => {
            let at = text(&value.local);
            let read = at.parse::<DateTime>().map_or(at, |at| {
                let join = match cx.language() {
                    ows_ui::Language::English => ", ",
                    ows_ui::Language::Chinese => " ",
                };
                let time = cx.clock().time_as(at.time());
                format!("{}{join}{time}", day(at.date(), cx))
            });
            format!("{read} ({})", text(&value.time_zone))
        }
    }
}
/// The day a choice says, written out so that it can be read in one way only.
fn plain(value: &Value2) -> String {
    let text = match value.kind.as_str() {
        "date" => value.date.clone(),
        "range" => value.start.clone(),
        "time" => value.time.clone(),
        _ => (value.local.as_ref()).map(|local| local.chars().take(10).collect()),
    };
    text.unwrap_or_default()
}

/// A quiet box around what belongs to an answer.
fn well(cx: &App) -> gpui::Div {
    column()
        .w_full()
        .px(px(16.))
        .py(px(12.))
        .rounded(px(16.))
        .bg(cx.paint().surface_container_low)
}

impl Talk {
    /// How the times in the question were read. One that can be read in two ways offers both.
    pub fn times(&self, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let run = &self.rows[at].turn.run;
        let time = run.time.as_ref().filter(|time| !time.mentions.is_empty())?;
        let paint = cx.paint();
        let working = !self.rows[at].turn.ended();
        let first = Weekday::from_monday_one_offset(time.frame.week.first_day as i8);
        let first = first.map_or(String::new(), |day| cx.clock().weekday(day, false));
        let frame = [
            ("zone", (&time.frame.time_zone).into()),
            ("day", first.into()),
        ];
        let frame = row()
            .items_start()
            .gap(px(8.))
            .mb(px(6.))
            .child(
                symbol("schedule")
                    .size(px(16.))
                    .flex_none()
                    .text_color(paint.primary),
            )
            .child(
                div()
                    .min_w_0()
                    .child(cx.text_with("copilot.time.frame", &frame)),
            );
        let mentions = time.mentions.iter().filter_map(|mention| {
            let words = ("words", (&mention.text).into());
            match (mention.state.as_str(), &mention.value) {
                ("ambiguous", _) => {
                    let asked = div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(MEDIUM)
                        .child(cx.text_with("copilot.time.which", &[words]));
                    let choices = mention.candidates.iter().flatten();
                    let choices = choices.map(|choice| {
                        let (label, said) = (shown(&choice.value, cx), plain(&choice.value));
                        let name = format!("date {said}");
                        let words = [("value", (&label).into())];
                        chip(name.clone(), cx)
                            .flex_1()
                            .justify_center()
                            .rounded_full()
                            .text_color(paint.primary)
                            .aria_label(cx.text_with("copilot.time.choose", &words))
                            .child(label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.say(said.clone(), window, cx);
                            }))
                            .named(name)
                    });
                    let choices: Vec<_> = choices.collect();
                    let hint = (!working).then(|| cx.text("copilot.time.nextTurn"));
                    let choices = row()
                        .flex_wrap()
                        .gap(px(8.))
                        .my(px(8.))
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .children(choices);
                    let asked = column()
                        .text_color(paint.on_surface)
                        .child(asked)
                        .child(choices)
                        .children(hint);
                    Some(asked)
                }
                ("unresolved", _) => {
                    let asked = cx.text_with("copilot.time.needsMore", &[words]);
                    Some(column().text_color(paint.on_surface).child(asked))
                }
                (_, Some(value)) => {
                    let value = ("value", shown(value, cx).into());
                    let read = cx.text_with("copilot.time.read", &[words, value]);
                    Some(column().child(read))
                }
                _ => None,
            }
        });
        let mentions: Vec<_> = mentions.collect();
        let readings = column()
            .child(frame)
            .child(column().gap(px(4.)).children(mentions));
        let title = cx.text("copilot.time.title");
        let many = run.state == "done" && time.mentions.len() > 2;
        let key = format!("times {}", run.id);
        let open = self.open.contains(&key);
        let head = many.then(|| {
            let words = format!("{title} ({})", time.mentions.len());
            fold("times", words, open, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.open.remove(&key) {
                        this.open.insert(key.clone());
                    }
                    this.grew(at, cx);
                }))
                .named("times")
        });
        let shown = well(cx)
            .id(("read-times", at))
            .role(Role::Group)
            .aria_label(title)
            .gap(px(8.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .children(head)
            .children((!many || open).then_some(readings));
        Some(shown.into_any_element())
    }

    /// What the answer comes from.
    pub fn cited(&self, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let run = &self.rows[at].turn.run;
        let citations = run.source_citations.as_ref()?;
        if citations.is_empty() {
            return None;
        }
        let tags = tags(&run.answer);
        let of = |kind: &'static str| citations.iter().filter(move |one| one.kind == kind);
        let projects: Vec<_> = of("project")
            .map(|citation| self.project(at, citation, &tags, cx))
            .collect();
        let passages: Vec<_> = of("workspace")
            .filter_map(|citation| {
                let passage = serde_json::to_value(citation.passage.as_ref()?).ok()?;
                Some(found(&serde_json::from_value(passage).ok()?, cx))
            })
            .collect();
        let outside: Vec<_> = of("connection").map(|one| outside(one, cx)).collect();
        let title = div()
            .mb(px(8.))
            .line_height(px(20.))
            .font_weight(MEDIUM)
            .child(cx.text("copilot.source.cited"));
        let passages =
            (!passages.is_empty()).then(|| column().my(px(12.)).gap(px(8.)).children(passages));
        let outside =
            (!outside.is_empty()).then(|| column().pl(px(4.)).gap(px(8.)).children(outside));
        let shown = well(cx)
            .child(title)
            .children(projects)
            .children(passages)
            .children(outside);
        Some(shown.into_any_element())
    }

    /// A project's part of an answer: what the answer names first, and the rest behind a line.
    fn project(
        &self,
        at: usize,
        citation: &SourceCitation,
        tags: &HashSet<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let id = citation.project_id.clone().unwrap_or_default();
        let title = citation.title.clone().unwrap_or_default();
        let to = Route::of(["projects", "p", &id]);
        let title = panel::link(format!("cited {title}"), None, title.clone(), cx)
            .font_weight(FontWeight::SEMIBOLD)
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named(format!("cited {title}"));
        let items: Vec<_> = citation.items.iter().flatten().collect();
        let named = |tag: &Option<String>| tag.as_ref().is_some_and(|tag| tags.contains(tag));
        let mut first: Vec<_> = (0..items.len())
            .filter(|place| named(&items[*place].tag))
            .take(2)
            .collect();
        if first.is_empty() {
            first = (0..items.len().min(2)).collect();
        }
        let rest: Vec<_> = (0..items.len())
            .filter(|place| !first.contains(place))
            .collect();
        let draw = |place: &usize| {
            let item = items[*place];
            let tagged = item
                .tag
                .as_deref()
                .filter(|_| item.communication == Some(true));
            let quotes = item.quotes.as_deref().unwrap_or_default();
            let label: SharedString = match tagged.filter(|_| !quotes.is_empty()) {
                Some(tag) => cx.text_with("copilot.source.communication", &[("tag", tag.into())]),
                None => (&item.label).into(),
            };
            let name = format!("cited {}", item.label);
            let to = item.href.clone();
            let icon = (!quotes.is_empty()).then(|| symbol("open_in_new").size(px(14.)));
            let weight = match quotes.is_empty() {
                true => FontWeight::NORMAL,
                false => MEDIUM,
            };
            let link = panel::link(name.clone(), None, label, cx)
                .font_weight(weight)
                .gap(px(6.))
                .children(icon)
                .on_click(move |_, window, cx| open_link(&to, window, cx))
                .named(name);
            let quotes = quotes.iter().enumerate().map(|(quoted, quote)| {
                let text = quote.text.replace("\r\n", "\n");
                let before = if quote.before == Some(true) {
                    "\u{2026}"
                } else {
                    ""
                };
                let after = if quote.after == Some(true) {
                    "\u{2026}"
                } else {
                    ""
                };
                let author = quote.href.clone().map(|to| {
                    let author = quote.author.clone().filter(|name| !name.is_empty());
                    let author: SharedString = match author {
                        Some(author) => author.into(),
                        None => cx.text("copilot.source.message"),
                    };
                    let name = format!("quote {place} {quoted}");
                    panel::link(name.clone(), None, author, cx)
                        .font_weight(FontWeight::NORMAL)
                        .flex_none()
                        .on_click(move |_, window, cx| open_link(&to, window, cx))
                        .named(name)
                });
                row()
                    .items_start()
                    .gap(px(6.))
                    .mt(px(5.))
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(paint.outline_variant)
                    .text_color(paint.on_surface)
                    .children(author)
                    .child(div().min_w_0().child(format!("{before}{text}{after}")))
            });
            let quotes: Vec<_> = quotes.collect();
            column()
                .when(!quotes.is_empty(), |item| item.py(px(4.)))
                .child(link)
                .children(quotes)
                .into_any_element()
        };
        let shown: Vec<_> = first.iter().map(draw).collect();
        let key = format!("sources {} {id}", run_of(self, at));
        let open_rest = self.open.contains(&key);
        let more = (!rest.is_empty()).then(|| {
            let words = [("count", rest.len().into())];
            fold(
                "more-sources",
                cx.text_with("copilot.source.more", &words),
                open_rest,
                cx,
            )
            .py(px(6.))
        });
        let others: Vec<_> = match open_rest {
            true => rest.iter().map(draw).collect(),
            false => vec![],
        };
        let more = more.map(|more| {
            more.on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key.clone());
                }
                this.grew(at, cx);
            }))
            .named("more-sources")
        });
        let own = citation
            .review_references
            .iter()
            .flatten()
            .map(|reference| {
                let words = [
                    ("document", (&reference.document).into()),
                    ("source", (&reference.source).into()),
                ];
                row()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .child(symbol("lock").size(px(14.)).flex_none())
                    .child(
                        div()
                            .min_w_0()
                            .child(cx.text_with("copilot.reference.cited", &words)),
                    )
            });
        let own: Vec<_> = own.collect();
        column()
            .gap(px(5.))
            .py(px(6.))
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(paint.on_surface_variant)
            .child(title)
            .children(shown)
            .children(more)
            .children(others)
            .children(own)
            .into_any_element()
    }
}
fn run_of(talk: &Talk, at: usize) -> &str {
    &talk.rows[at].turn.run.id
}

/// The sources an answer names by their tags: `[S1]`.
fn tags(answer: &str) -> HashSet<String> {
    let parts = answer.split('[').skip(1);
    let named = parts.filter_map(|part| part.split_once(']'));
    let named = named.map(|(tag, _)| tag.trim());
    let is_tag = |tag: &&str| {
        let number = tag.strip_prefix('S').unwrap_or_default();
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    };
    named.filter(is_tag).map(str::to_owned).collect()
}

/// Something small to press, as wide as its words.
pub fn chip(name: impl Into<SharedString>, cx: &App) -> gpui::Stateful<gpui::Div> {
    let paint = cx.paint();
    row()
        .id(name.into())
        .relative()
        // Its name: who calls this gives it.
        .role(Role::Button)
        .tab_index(0)
        .self_start()
        .max_w_full()
        .px(px(14.))
        .py(px(10.))
        .rounded(px(12.))
        .bg(paint.surface)
        .border_1()
        .border_color(paint.outline_variant)
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .cursor_pointer()
        .hover(|chip| {
            chip.bg(paint.surface_container_low)
                .border_color(paint.outline)
        })
}

/// A piece of the workspace an answer comes from, as search shows it.
fn found(passage: &Passage, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let badge = passage.source(cx);
    let (known, _) = sources::name_of(&passage.resource.kind, cx.language());
    let label: SharedString = known.into();
    let title = match passage.position(cx) {
        Some(position) => format!("{label} \u{b7} {position}"),
        None => label.to_string(),
    };
    let first = passage.text.lines().find(|line| !line.trim().is_empty());
    let name = format!("cited {}", first.unwrap_or(&title).trim());
    let title = match passage.route() {
        Some(to) => panel::link(name.clone(), None, title, cx)
            .on_click(move |_, window, cx| open(to.clone(), window, cx)),
        None => row().id(name.clone()).child(title),
    };
    let when = (passage.updated_at > 0).then(|| {
        let date = cx.clock().at(passage.updated_at).date();
        div()
            .ml_auto()
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .child(dated(&date.to_string(), cx))
    });
    let badge = (badge != label).then(|| {
        div()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(4.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .text_size(px(12.))
            .line_height(px(15.))
            .font_weight(MEDIUM)
            .child(badge)
    });
    let head = row()
        .flex_wrap()
        .gap(px(8.))
        .mb(px(6.))
        .child(app_mark(passage.module(), 20., cx))
        .children(badge)
        .child(
            title
                .text_size(px(16.))
                .line_height(px(20.))
                .font_weight(FontWeight::BOLD)
                .named(name),
        )
        .children(when);
    column()
        .px(px(14.))
        .py(px(12.))
        .rounded(px(8.))
        .bg(paint.surface)
        .border_1()
        .border_color(paint.outline_variant)
        .hover(|card| card.bg(paint.surface_hover).border_color(paint.outline))
        .child(head)
        .child(
            div()
                .line_height(px(17.))
                .text_color(paint.on_surface_variant)
                .child(passage.text.clone()),
        )
        .into_any_element()
}

/// A record of a system outside.
fn outside(citation: &SourceCitation, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let label = citation.label.clone().unwrap_or_default();
    let link = citation.href.clone();
    let link = link.filter(|link| link.starts_with("https://"));
    let record = citation.record_id.clone();
    let record = record.filter(|id| Some(id) != link.as_ref() && *id != label);
    let detail = [citation.operation.clone(), record];
    let detail: Vec<_> = detail.into_iter().flatten().collect();
    let name = format!("cited {label}");
    let words = SharedString::from(label);
    let label = div()
        .id(SharedString::from(name.clone()))
        .relative()
        .text_size(px(16.))
        .line_height(px(18.))
        .child(StyledText::new(words.clone()));
    let label = match link {
        Some(link) => label
            .role(Role::Link)
            .aria_label(words.clone())
            .tab_index(0)
            .text_color(paint.primary)
            .underline()
            .cursor_pointer()
            .on_click(move |_, window, cx| open_link(&link, window, cx)),
        None => label,
    };
    row()
        .items_start()
        .gap(px(10.))
        .child(
            div()
                .flex_none()
                .size(px(5.))
                .mt(px(7.))
                .rounded_full()
                .bg(paint.on_surface),
        )
        .child(
            column()
                .min_w_0()
                .items_start()
                .child(label.named(name))
                .child(
                    div()
                        .text_size(px(13.3))
                        .line_height(px(16.))
                        .text_color(paint.on_surface_variant)
                        .child(detail.join(" \u{b7} ")),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::tags;

    #[test]
    fn an_answer_names_its_sources() {
        let named = tags("It holds [S1], see [ S12 ] and [note] or [S].");
        let mut named: Vec<_> = named.into_iter().collect();
        named.sort();
        assert_eq!(named, ["S1", "S12"]);
    }
}
