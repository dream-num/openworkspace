//! What the search field means: `from:`, `to:`, `subject:`, `body:`, `after:` and `before:` with a date,
//! `has:attachment`, and `in:` with a folder. A value in quotes or parentheses keeps its spaces, and every other word
//! is looked for anywhere. Without `in:`, the whole mailbox is searched.

use crate::Mail;
use crate::known::Condition;
use gpui::{AnyElement, App, Context, Entity, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Disableable, button::ButtonVariants, date_picker::DatePickerState, input::InputState,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use ows_api::mail::MessageSearchInput;
use ows_ui::{
    Named, Off, Paints, Sides, When, Words,
    checkbox::Checkbox,
    parts::{HEAD, bare, button, column, icon_button, input, quiet, row},
    pick::{Day, choice_field, date_field},
    pieces::finder,
};

/// How wide the names of the conditions are, beside their fields.
const NAMES: f32 = 120.;
/// Further than any window goes, for what hears a press beside the form.
const AROUND: f32 = 4000.;

const FOLDERS: [(&str, &str); 6] = [
    ("inbox", "inbox"),
    ("sent", "sent"),
    ("drafts", "drafts"),
    ("draft", "drafts"),
    ("anywhere", "all"),
    ("all", "all"),
];

/// A day as it is written in a search, `2024/01/31` or `2024-01-31`.
fn day(written: &str) -> Option<Date> {
    let mut parts = written
        .split(['/', '-'])
        .map(|part| part.parse::<i16>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || year < 1000 {
        return None;
    }
    Date::new(year, month as i8, day as i8).ok()
}
fn begins(day: Date, zone: &TimeZone) -> Option<i64> {
    Some(
        day.to_zoned_datetime(zone.clone())
            .ok()?
            .timestamp()
            .as_millisecond(),
    )
}
fn written(at: i64, zone: &TimeZone) -> String {
    let time = jiff::Timestamp::from_millisecond(at).unwrap_or_default();
    time.to_zoned_datetime(zone.clone())
        .strftime("%Y/%m/%d")
        .to_string()
}

/// The words of a search, each with its quotes or parentheses still on.
fn pieces(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut piece = String::new();
    let mut until = None;
    for letter in text.chars() {
        if let Some(end) = until {
            piece.push(letter);
            if letter == end {
                until = None;
            }
        } else if letter.is_whitespace() {
            out.push(std::mem::take(&mut piece));
        } else {
            let opens = piece.is_empty() || piece.ends_with(':');
            until = match letter {
                '"' if opens => Some('"'),
                '(' if piece.ends_with(':') => Some(')'),
                _ => None,
            };
            piece.push(letter);
        }
    }
    out.push(piece);
    out.retain(|piece| !piece.is_empty());
    out
}
fn unquoted(value: &str) -> &str {
    let within = |open, close| value.strip_prefix(open)?.strip_suffix(close);
    within('"', '"')
        .or_else(|| within('(', ')'))
        .unwrap_or(value)
        .trim()
}

/// Reads what a person typed into what the server is asked.
pub fn parse(text: &str, zone: &TimeZone) -> MessageSearchInput {
    let mut query = MessageSearchInput {
        folder: Some("all".into()),
        ..Default::default()
    };
    let mut words = vec![];
    for piece in pieces(text) {
        let (operator, value) = piece.split_once(':').unwrap_or(("", &piece));
        let operator = operator.to_lowercase();
        let value = unquoted(value);
        let some = || (!value.is_empty()).then(|| value.to_owned());
        match operator.as_str() {
            "from" => query.from = some(),
            "to" => query.to = some(),
            "subject" => query.subject = some(),
            "body" => query.body = some(),
            "after" | "before" if day(value).is_some() => {
                let time = day(value).and_then(|day| begins(day, zone));
                if operator == "after" {
                    query.after = time;
                } else {
                    query.before = time;
                }
            }
            "has" | "-has" if value.eq_ignore_ascii_case("attachment") => {
                query.has_attachment = Some(operator == "has");
            }
            "in" if FOLDERS
                .iter()
                .any(|(name, _)| value.eq_ignore_ascii_case(name)) =>
            {
                let found = FOLDERS
                    .iter()
                    .find(|(name, _)| value.eq_ignore_ascii_case(name));
                query.folder = found.map(|(_, folder)| (*folder).to_owned());
            }
            _ => words.push(unquoted(&piece).to_owned()),
        }
    }
    if !words.is_empty() {
        query.text = Some(words.join(" "));
    }
    query
}

/// Writes a search back as the field shows it, so that the form and the field say the same.
pub fn text(query: &MessageSearchInput, zone: &TimeZone) -> String {
    let quoted = |value: &str| {
        if value.contains(char::is_whitespace) {
            format!("({value})")
        } else {
            value.to_owned()
        }
    };
    let mut parts = vec![];
    let named = [
        ("from", &query.from),
        ("to", &query.to),
        ("subject", &query.subject),
        ("body", &query.body),
    ];
    for (name, value) in named {
        if let Some(value) = value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            parts.push(format!("{name}:{}", quoted(value)));
        }
    }
    for (name, at) in [("after", query.after), ("before", query.before)] {
        parts.extend(at.map(|at| format!("{name}:{}", written(at, zone))));
    }
    if let Some(has) = query.has_attachment {
        parts.push(
            if has {
                "has:attachment"
            } else {
                "-has:attachment"
            }
            .into(),
        );
    }
    if let Some(folder) = query.folder.as_deref().filter(|folder| *folder != "all") {
        parts.push(format!("in:{folder}"));
    }
    parts.extend(
        query
            .text
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned),
    );
    parts.join(" ")
}

/// The search as a form, for whoever does not know the words for it.
pub struct Options {
    from: Entity<InputState>,
    to: Entity<InputState>,
    subject: Entity<InputState>,
    words: Entity<InputState>,
    after: Entity<DatePickerState>,
    before: Entity<DatePickerState>,
    folder: String,
    attachment: Option<bool>,
    /// What the mailbox's provider cannot look for, and why.
    refused: Vec<Condition>,
    body: Option<String>,
}

impl Options {
    pub fn new(
        typed: &str,
        refused: Vec<Condition>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zone = cx.clock().zone.clone();
        let query = parse(typed, &zone);
        // The form names the last day that counts, the words the first that does not.
        let last = query.before.map(|before| before - 1);
        let mut date = |at: Option<i64>| {
            let day = at.and_then(|at| day(&written(at, &zone)));
            date_field(day, window, cx)
        };
        let (after, before) = (date(query.after), date(last));
        let mut input = |value: Option<String>| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx);
                state.set_value(value.unwrap_or_default(), window, cx);
                state
            })
        };
        Self {
            from: input(query.from),
            to: input(query.to),
            subject: input(query.subject),
            words: input(query.text),
            after,
            before,
            folder: query.folder.unwrap_or_else(|| "all".into()),
            attachment: query.has_attachment,
            refused,
            body: query.body,
        }
    }

    /// The search as words.
    fn text(&self, cx: &App) -> String {
        let zone = cx.clock().zone.clone();
        let read = |field: &Entity<InputState>| {
            let value = field.read(cx).value().trim().to_owned();
            (!value.is_empty()).then_some(value)
        };
        let time = |field: &Entity<DatePickerState>, later: i64| {
            let day = field.read(cx).date().start()?;
            begins(day.checked_add(later.days()).ok()?, &zone)
        };
        let query = MessageSearchInput {
            from: read(&self.from),
            to: read(&self.to),
            subject: read(&self.subject),
            text: read(&self.words),
            body: self.body.clone(),
            after: time(&self.after, 0),
            before: time(&self.before, 1),
            has_attachment: self.attachment,
            folder: Some(self.folder.clone()),
            ..Default::default()
        };
        text(&query, &zone)
    }

    fn reason(&self, condition: &str) -> Option<SharedString> {
        let refused = self
            .refused
            .iter()
            .find(|one| one.condition == condition && !one.available)?;
        Some(refused.reason.clone().unwrap_or_default().into())
    }
}

impl Mail {
    pub(crate) fn turn_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.take().is_none() {
            let typed = self.search.read(cx).value().to_string();
            let refused = self
                .current()
                .and_then(|mailbox| mailbox.conditions.clone());
            let options =
                cx.new(|cx| Options::new(&typed, refused.unwrap_or_default(), window, cx));
            options
                .read(cx)
                .from
                .clone()
                .update(cx, |from, cx| from.focus(window, cx));
            self.options = Some(options);
        }
        cx.notify();
    }

    fn search_by_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(options) = self.options.clone() else {
            return;
        };
        let text = options.read(cx).text(cx);
        self.options = None;
        self.search_for(&text, window, cx);
    }

    /// The form under the search field.
    pub(crate) fn draw_options(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let options = self.options.clone()?;
        let paint = cx.paint();
        let form = options.read(cx);
        // Every condition is a line: its name, then its field, and why a mailbox cannot look for it.
        let line = |text: &str, condition: &str, inside: AnyElement| {
            row()
                .items_start()
                .gap(px(12.))
                .child(
                    div()
                        .flex_none()
                        .w(px(NAMES))
                        .line_height(px(36.))
                        .text_color(paint.on_surface_variant)
                        .says(cx.text(text)),
                )
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(inside)
                        .children(form.reason(condition).map(|reason| quiet(reason, cx))),
                )
        };
        let words = |name: &'static str, text: &str, condition: &str, of: &Entity<InputState>| {
            let input = input(of, cx)
                .aria_label(cx.text(text))
                .off(form.reason(condition).is_some(), cx);
            let input = div().relative().child(input);
            let input = input.named(format!("option {name}")).into_any_element();
            line(text, condition, input)
        };
        let day = |name: &'static str, text: &str, of: &Entity<DatePickerState>| {
            let day = Day::new(of)
                .placeholder(cx.text("mail.web.chooseDate"))
                .accessibility_label(cx.text(text))
                .cleanable(true)
                .disabled(form.reason(name).is_some());
            let day = div().relative().child(day);
            let day = day.named(format!("option {name}")).into_any_element();
            line(text, name, day)
        };
        let folders = [
            ("all", "mail.folder.all"),
            ("inbox", "mail.folder.inbox"),
            ("sent", "mail.folder.sent"),
            ("drafts", "mail.folder.drafts"),
        ];
        let folders = folders.map(|(folder, text)| (folder.to_owned(), cx.text(text)));
        let (folder, attachment) = (options.clone(), options.clone());
        let folder = choice_field(
            "option-folder",
            &form.folder,
            folders.into(),
            move |chosen, _, cx| {
                folder.update(cx, |options, cx| {
                    options.folder = chosen;
                    cx.notify();
                });
            },
        );
        let refused = form.reason("hasAttachment");
        let attachment = div().relative().named("option-attachment").child(
            Checkbox::new("option-attachment")
                .label(cx.text("mail.web.hasAttachment"))
                .disabled(refused.is_some())
                .checked(form.attachment == Some(true))
                .on_change(move |on: &bool, _, cx| {
                    attachment.update(cx, |options, cx| {
                        options.attachment = on.then_some(true);
                        cx.notify();
                    });
                }),
        );
        let form = column()
            .gap(px(8.))
            .child(words("from", "mail.web.from", "from", &form.from))
            .child(words("to", "mail.web.to", "to", &form.to))
            .child(words(
                "subject",
                "mail.web.subject",
                "subject",
                &form.subject,
            ))
            .child(words("words", "mail.web.hasWords", "text", &form.words))
            .child(day("after", "mail.web.after", &form.after))
            .child(day("before", "mail.web.before", &form.before))
            .child(line(
                "mail.web.searchIn",
                "folder",
                folder.into_any_element(),
            ))
            .child(row().min_h(px(36.)).child(attachment))
            .children(refused.map(|reason| quiet(reason, cx)))
            .child(
                row()
                    .justify_to_end()
                    .pt(px(8.))
                    .gap(px(8.))
                    .child(
                        bare(button("options-cancel"), cx)
                            .label(cx.text("mail.web.cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.options = None;
                                cx.notify();
                            }))
                            .named("options-cancel"),
                    )
                    .child(
                        button("options-search")
                            .primary()
                            .label(cx.text("mail.web.search"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.search_by_options(window, cx);
                            }))
                            .named("options-search"),
                    ),
            );
        let panel = div()
            .id("options")
            .occlude()
            .absolute()
            // Under the field it belongs to.
            .top(px(HEAD - 7.))
            .ends_at(px(16.))
            .w(px(480.))
            .max_w_full()
            .p(px(20.))
            .rounded(px(12.))
            .bg(paint.surface)
            .text_color(paint.on_surface)
            .border_1()
            .border_color(paint.outline_variant)
            .shadow_lg()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => this.search_by_options(window, cx),
                    "escape" => {
                        this.options = None;
                        cx.notify();
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(form);
        // A press beside it closes it: under the head, which has the field and the button of the form, and at both
        // sides of the list. One on what the form itself opens, a month or a list, does not come here.
        let around = [
            div().w(px(2. * AROUND)),
            div().ends_at(gpui::relative(1.)),
            div().starts_at(gpui::relative(1.)),
        ];
        let around = around.into_iter().enumerate().map(|(at, part)| {
            part.absolute()
                .map(|part| match at {
                    0 => part.top(px(HEAD)).starts_at(px(-AROUND)),
                    _ => part.top_0().w(px(AROUND)),
                })
                .h(px(AROUND))
                .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                    this.options = None;
                    cx.notify();
                }))
        });
        let around: Vec<_> = around.collect();
        let all = div().absolute().inset_0().children(around).child(panel);
        Some(gpui::deferred(all).with_priority(2))
    }

    /// The search field, with what clears it and what opens the form.
    pub(crate) fn draw_search(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options = icon_button("search-options", "tune", cx.text("mail.web.searchOptions"))
            .on_click(cx.listener(|this, _, window, cx| this.turn_options(window, cx)))
            .named("search-options");
        row()
            .gap(px(4.))
            .flex_1()
            .max_w(px(400.))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .named("search")
                    .child(finder(&self.search, cx).w_full().cleanable(true)),
            )
            .child(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokyo() -> TimeZone {
        TimeZone::get("Asia/Tokyo").unwrap()
    }

    #[test]
    fn the_words_of_a_search_are_understood() {
        let query = parse(
            "from:ada subject:(year end) after:2026/01/01 -has:attachment in:sent \"exact words\" plan -has:x",
            &tokyo(),
        );
        assert_eq!(query.from.as_deref(), Some("ada"));
        assert_eq!(query.subject.as_deref(), Some("year end"));
        assert_eq!(query.after, Some(1_767_193_200_000));
        assert_eq!(query.has_attachment, Some(false));
        assert_eq!(query.folder.as_deref(), Some("sent"));
        assert_eq!(query.text.as_deref(), Some("exact words plan -has:x"));
        assert_eq!(
            parse("after:soon", &tokyo()).text.as_deref(),
            Some("after:soon")
        );
        assert_eq!(parse("in:nowhere", &tokyo()).folder.as_deref(), Some("all"));
        assert_eq!(
            parse("a:b http://x.example/", &tokyo()).text.as_deref(),
            Some("a:b http://x.example/")
        );
    }

    #[test]
    fn a_search_is_written_as_it_is_read() {
        let typed = "from:ada subject:(year end) after:2026/01/01 before:2026/02/01 has:attachment in:inbox two words";
        assert_eq!(text(&parse(typed, &tokyo()), &tokyo()), typed);
    }
}
