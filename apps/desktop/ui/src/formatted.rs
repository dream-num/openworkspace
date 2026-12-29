//! Text with a little form: the page's `FormattedText`, which answers to a form and an approval's message are written
//! in. It is plain text with marks a person can read as they are: `**bold**`, `_italic_`, `++underlined++`, `## ` for a
//! heading, `- ` and `1. ` for lists, and a backslash before a mark that is meant as itself. Each line stands alone.

use crate::{
    MEDIUM,
    look::Paints,
    parts::{Named, base_button, column, framed, glyph, row},
    pen::{self, Act, List, Look, Mark, Pen, Wrote, styled},
    workspace::Words,
};
use crate::{sides::Sides, tip::Tip};
use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div, prelude::*, px, relative,
};
use gpui_component::{
    Disableable, Selectable, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};

#[derive(Debug, PartialEq)]
enum Kind {
    Plain,
    Heading,
    Item(String),
}
struct Line {
    kind: Kind,
    runs: Vec<(String, Look)>,
}
impl Line {
    fn words(&self) -> String {
        self.runs.iter().map(|(words, _)| words.as_str()).collect()
    }
}

/// The page's: how large its letters are, and how many times that a line is high.
const SIZE: f32 = 15.;
const LINE: f32 = 1.65;
const DOT: &str = "\u{2022}";
/// The italic sign stands within the others: the page takes it for one only behind them or behind a space.
const SIGNS: [(&str, Mark); 3] = [
    ("**", Mark::Bold),
    ("++", Mark::Underline),
    ("_", Mark::Italic),
];

fn kind_of(line: &str) -> (Kind, &str) {
    if let Some(rest) = line.strip_prefix("## ") {
        return (Kind::Heading, rest);
    }
    if let Some(rest) = line.strip_prefix("- ") {
        return (Kind::Item(DOT.into()), rest);
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line[digits..].strip_prefix(". ") {
        Some(rest) if digits > 0 => (Kind::Item(format!("{}.", &line[..digits])), rest),
        _ => (Kind::Plain, line),
    }
}

fn read(line: &str) -> Line {
    let (kind, body) = kind_of(line);
    let mut runs: Vec<(String, Look)> = vec![];
    let (mut look, mut at) = (Look::default(), 0);
    look.heading = kind == Kind::Heading;
    let mut push = |letter: char, look: &Look| match runs.last_mut() {
        Some((words, last)) if last == look => words.push(letter),
        _ => runs.push((letter.into(), look.clone())),
    };
    while at < body.len() {
        let rest = &body[at..];
        if let Some(letter) = rest
            .strip_prefix('\\')
            .and_then(|rest| rest.chars().next())
            .filter(|letter| "\\*_+".contains(*letter))
        {
            push(letter, &look);
            at += 2;
            continue;
        }
        if let Some((sign, mark)) = SIGNS.into_iter().find(|(sign, _)| rest.starts_with(sign)) {
            // A mark opens where it closes again, and an underscore only where the page takes it for the beginning.
            let before = body[..at].chars().next_back();
            let begins = |before: char| before.is_whitespace() || "*+".contains(before);
            let begins = mark != Mark::Italic || before.is_none_or(begins);
            if look.has(mark) || (begins && rest[sign.len()..].contains(sign)) {
                look = look.turned(mark);
                at += sign.len();
                continue;
            }
        }
        let letter = rest.chars().next().expect("there is a rest");
        push(letter, &look);
        at += letter.len_utf8();
    }
    Line { kind, runs }
}

/// The text as lines of a [`Pen`].
fn lines(text: &str) -> Vec<pen::Line> {
    let lines = text.split('\n').map(|line| {
        let line = read(line);
        pen::Line {
            list: match &line.kind {
                Kind::Item(sign) if sign == DOT => Some(List::Dots),
                Kind::Item(_) => Some(List::Numbers),
                _ => None,
            },
            runs: line.runs,
        }
    });
    lines.collect()
}
/// The lines of a [`Pen`] as the text that says them. Words without any look are kept as they were typed, and signs
/// among them are read as signs later: the page does the same.
fn written(lines: &[pen::Line]) -> String {
    let is_plain = |line: &pen::Line| {
        line.list.is_none() && line.runs.iter().all(|(_, look)| *look == Look::default())
    };
    let plain = lines.iter().all(is_plain);
    let mut number = 0;
    let lines = lines.iter().map(|line| {
        number = match line.list {
            Some(List::Numbers) => number + 1,
            _ => 0,
        };
        let mut out = match line.list {
            Some(List::Dots) => "- ".to_owned(),
            Some(List::Numbers) => format!("{number}. "),
            None if line.is_heading() => "## ".to_owned(),
            None => String::new(),
        };
        for (words, look) in &line.runs {
            let signs = SIGNS.into_iter().filter(|(_, mark)| look.has(*mark));
            let signs: Vec<_> = signs.map(|(sign, _)| sign).collect();
            out.extend(signs.iter().copied());
            for letter in words.chars() {
                if !plain && "\\*_+".contains(letter) {
                    out.push('\\');
                }
                out.push(letter);
            }
            out.extend(signs.iter().rev().copied());
        }
        out
    });
    let lines: Vec<_> = lines.collect();
    match lines.iter().all(|line| line.trim().is_empty()) {
        true => String::new(),
        false => lines.join("\n"),
    }
}

/// Draws it.
pub fn formatted(text: &str, cx: &App) -> Div {
    let lines: Vec<_> = text.lines().map(read).collect();
    let is_item = |line: Option<&Line>| line.is_some_and(|line| matches!(line.kind, Kind::Item(_)));
    let drawn = lines.iter().enumerate().map(|(at, line)| {
        let words = styled(&line.runs, cx);
        match &line.kind {
            Kind::Plain => div().min_h(px(SIZE * LINE)).child(words),
            Kind::Heading => {
                // The heading's own size and weight say what it is.
                let runs = line.runs.iter().map(|(words, look)| {
                    let look = Look {
                        heading: false,
                        ..look.clone()
                    };
                    (words.clone(), look)
                });
                let size = SIZE * 1.24;
                div()
                    .when(at > 0, |heading| heading.mt(px(size * 0.6)))
                    .mb(px(size * 0.25))
                    .text_size(px(size))
                    .line_height(relative(1.4))
                    .font_weight(MEDIUM)
                    .child(styled(&runs.collect::<Vec<_>>(), cx))
            }
            Kind::Item(mark) => row()
                .items_start()
                .when(at == 0 || !is_item(lines.get(at - 1)), |item| {
                    item.mt(px(6.))
                })
                .when(!is_item(lines.get(at + 1)), |item| item.mb(px(6.)))
                .child(
                    row()
                        .flex_none()
                        .w(px(24.))
                        .justify_to_end()
                        .pe(px(8.))
                        .child(mark.clone()),
                )
                .child(div().min_w_0().flex_1().child(words)),
        }
    });
    column()
        .text_size(px(SIZE))
        .line_height(relative(LINE))
        .children(drawn)
}

/// The same without its marks, for one line of a list.
pub fn unformatted(text: &str) -> String {
    let lines: Vec<_> = text.lines().map(|line| read(line).words()).collect();
    lines.join(" ")
}

/// A field for it, with the bar that gives the words their looks in one frame with them. Its last button gives it the
/// room of a dialog, where a long answer is written.
pub struct Writing {
    pen: Entity<Pen>,
    pub disabled: bool,
    name: SharedString,
    label: SharedString,
    /// It is the one in the dialog.
    large: bool,
    /// What is written in the dialog is written here as well.
    _larger: Option<Subscription>,
    _heard: Subscription,
}
impl EventEmitter<Wrote> for Writing {}

impl Writing {
    /// `name` is the tour's, `label` what the field is called over it.
    pub fn new(
        text: &str,
        rows: (usize, usize),
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        hint: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (lines, label, hint) = (lines(text), label.into(), hint.into());
        let called = label.clone();
        let pen = cx.new(|cx| Pen::new(&lines, rows, called, hint, window, cx).sized(15., LINE));
        Self::over(pen, name.into(), label, cx)
    }
    fn over(
        pen: Entity<Pen>,
        name: SharedString,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> Self {
        let heard = cx.subscribe(&pen, |_, _, event: &Wrote, cx| {
            cx.emit(match event {
                Wrote::Changed => Wrote::Changed,
                Wrote::Left => Wrote::Left,
            });
            cx.notify();
        });
        cx.observe(&pen, |_, _, cx| cx.notify()).detach();
        Self {
            pen,
            disabled: false,
            name,
            label,
            large: false,
            _larger: None,
            _heard: heard,
        }
    }
    /// How many lines are at least and at most `high` with the room around them, as the page says its height.
    pub fn rows(high: (f32, f32)) -> (usize, usize) {
        let rows = |high: f32| ((high - 28.) / (SIZE * LINE)).round().max(1.) as usize;
        (rows(high.0), rows(high.1.max(high.0)))
    }
    /// What is written, as it is kept.
    pub fn text(&self, cx: &App) -> String {
        written(&self.pen.read(cx).lines())
    }
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.pen.update(cx, |pen, cx| pen.focus(window, cx));
    }

    fn enlarge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let room = window.viewport_size();
        let wide = (f32::from(room.width) * 0.96).min(960.);
        // What is left of the dialog under its title, over its edge and beside the bar.
        let high = (f32::from(room.height) * 0.92 - 190.).max(120.);
        let (lines, label) = (self.pen.read(cx).lines(), self.label.clone());
        let name = SharedString::from(format!("{} large", self.name));
        let called = label.clone();
        let pen = cx.new(|cx| Pen::high(&lines, high, called, window, cx).sized(16., LINE));
        let larger = cx.new(|cx| Self {
            large: true,
            ..Self::over(pen.clone(), name, label.clone(), cx)
        });
        self._larger =
            Some(
                cx.subscribe_in(&pen, window, |this, pen, event: &Wrote, window, cx| {
                    if matches!(event, Wrote::Changed) {
                        let lines = pen.read(cx).lines();
                        this.pen.update(cx, |own, cx| own.set(&lines, window, cx));
                        cx.emit(Wrote::Changed);
                    }
                }),
            );
        window.open_dialog(cx, move |dialog, _, _| {
            framed(dialog, label.clone(), wide).child(larger.clone())
        });
        pen.update(cx, |pen, cx| pen.focus(window, cx));
    }
    fn button(&self, icon: &'static str, text: &str, cx: &mut Context<Self>) -> Button {
        let paint = cx.paint();
        let look = ButtonCustomVariant::new(cx)
            .color(paint.surface_container_low)
            .foreground(paint.on_surface_variant)
            .hover(crate::look::over(
                paint.on_surface,
                0.08,
                paint.surface_container_low,
            ))
            .active(paint.primary_container);
        let label = cx.text(text);
        base_button(icon)
            .custom(look)
            .size(px(36.))
            .p_0()
            .rounded(px(18.))
            .icon(glyph(icon))
            .disabled(self.disabled)
            .accessibility_label(label.clone())
            .tip(label)
    }
}
impl Render for Writing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let off = self.disabled;
        self.pen.update(cx, |pen, _| pen.disabled = off);
        let acts = [
            ("format_h2", "ui.heading", Act::Heading),
            ("format_bold", "ui.bold", Act::Mark(Mark::Bold)),
            ("format_italic", "ui.italic", Act::Mark(Mark::Italic)),
            (
                "format_underlined",
                "ui.underline",
                Act::Mark(Mark::Underline),
            ),
            ("format_list_bulleted", "ui.bullets", Act::List(List::Dots)),
            (
                "format_list_numbered",
                "ui.numbers",
                Act::List(List::Numbers),
            ),
            ("format_clear", "ui.clearFormat", Act::Clear),
        ];
        let writes = self.pen.read(cx).writes(window, cx);
        let acts = acts.map(|(icon, text, act)| {
            let on = writes && self.pen.read(cx).is_on(act);
            let paint = cx.paint();
            let button = self.button(icon, text, cx);
            let button = button.when(on, |button| {
                button
                    .selected(true)
                    .bg(paint.primary_container)
                    .icon(glyph(icon).text_color(paint.on_primary_container))
            });
            button
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.pen.update(cx, |pen, cx| pen.act(act, window, cx));
                }))
                .named(format!("{icon} {}", self.name))
        });
        let (icon, text) = match self.large {
            true => ("fullscreen_exit", "ui.collapseEditor"),
            false => ("fullscreen", "ui.expandEditor"),
        };
        let size = self.button(icon, text, cx);
        let size = size.on_click(cx.listener(|this, _, window, cx| match this.large {
            true => window.close_dialog(cx),
            false => this.enlarge(window, cx),
        }));
        let (paint, pen) = (cx.paint(), self.pen.clone());
        let (beside, over) = if self.large { (72., 24.) } else { (16., 14.) };
        column()
            .relative()
            .min_w_0()
            .w_full()
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(match writes {
                true => paint.primary,
                false => paint.outline,
            })
            .child(
                row()
                    .flex_wrap()
                    .p(px(4.))
                    .bg(paint.surface_container_low)
                    .children(acts)
                    .child(div().flex_1())
                    .child(size.named(format!("{icon} {}", self.name))),
            )
            .child(
                div()
                    .id("words")
                    .relative()
                    .px(px(beside))
                    .py(px(over))
                    .cursor_text()
                    .when(off, |words| words.bg(paint.surface_container))
                    // The field is as high as its words: a click under them writes on all the same.
                    .on_click(move |_, window, cx| pen.update(cx, |pen, cx| pen.focus(window, cx)))
                    .child(self.pen.clone())
                    .named(self.name.to_string()),
            )
            .children(writes.then(|| {
                // The page's line around a field that is written in is twice as thick.
                let line = div().absolute().inset_0().rounded(px(11.)).border_1();
                line.border_color(paint.primary)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_as_the_page_reads_them() {
        let line = read("a **b _c_** d");
        let (plain, bold) = (Look::default(), Look::default().turned(Mark::Bold));
        let both = bold.clone().turned(Mark::Italic);
        let runs = [("a ", &plain), ("b ", &bold), ("c", &both), (" d", &plain)];
        let runs = runs.map(|(words, look)| (words.to_owned(), look.clone()));
        assert_eq!(line.runs, runs);
        // A name with underscores is a name, and a mark that never closes is itself.
        assert_eq!(read("file_name_here").words(), "file_name_here");
        assert_eq!(read("2 ** 3 \\*").words(), "2 ** 3 *");
        assert_eq!(read("## Title").kind, Kind::Heading);
        assert_eq!(read("12. x").kind, Kind::Item("12.".into()));
        assert_eq!(unformatted("- one\n- **two**"), "one two");
    }

    #[test]
    fn what_is_written_is_read_back() {
        for text in [
            "",
            "Only words, 2 * 3 and a_name",
            "## Title\n\nMore **bold ****_both_** and ++under++",
            "- one\n- **two**\n1. first\n2. 3 \\* 4",
        ] {
            assert_eq!(written(&lines(text)), text);
        }
        assert_eq!(written(&lines("\n \n")), "");
    }
}
