//! Writing a description with marks, and drawing one.

use crate::marks::{addresses, is_link, plain};
use gpui::{
    Anchor, AppContext, Context, Div, Entity, FontStyle, FontWeight, HighlightStyle,
    InteractiveText, KeyDownEvent, Modifiers, MouseButton, Render, Role, SharedString, StyledText,
    Subscription, UnderlineStyle, Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_component::{
    button::Button,
    input::{Enter, Escape, InputState, MoveDown, MoveUp},
};
use ows_api::calendar::event_create::{DescriptionLine as Line, Run};
use ows_ui::{
    Named, Paints, Sides, Words as _, open_link,
    parts::{
        Ask, Worded, column, glyph, held, icon_button, input, lifted, row, small_button, symbol,
    },
    pen::{self, Act, List, Look, Mark, Pen, To, Wrote},
    people::person,
};

/// How high the list of who may be named grows.
const HIGH: f32 = 280.;

/// Who may be named, once somebody typed `@`.
struct Offers {
    /// Where the sign stands.
    at: usize,
    people: Vec<(String, String)>,
    chosen: usize,
}

pub struct Words {
    pen: Entity<Pen>,
    /// Who may be named with `@`: their id and their name.
    people: Vec<(String, String)>,
    before: Vec<Line>,
    offers: Option<Offers>,
    /// How high the field is at least, where there is room for more than it holds.
    pub least: f32,
    _heard: Subscription,
}

/// The lines of the server as those of the field.
fn shown(lines: &[Line]) -> Vec<pen::Line> {
    let run = |run: &Run| {
        let link = run.href.clone().filter(|address| is_link(address));
        let person = run.person.clone().map(|id| To::Person(id.into()));
        let look = Look {
            bold: run.bold == Some(true),
            italic: run.italic == Some(true),
            underline: run.underline == Some(true),
            heading: false,
            to: person.or(link.map(|address| To::Link(address.into()))),
        };
        (run.text.clone(), look)
    };
    let lines = lines.iter().map(|line| pen::Line {
        list: line.list.as_deref().map(|list| match list {
            "ordered" => List::Numbers,
            _ => List::Dots,
        }),
        runs: line.runs.iter().map(run).collect(),
    });
    lines.collect()
}
fn kept(lines: Vec<pen::Line>) -> Vec<Line> {
    let on = |on: bool| on.then_some(true);
    let run = |(text, look): (String, Look)| Run {
        text,
        bold: on(look.bold),
        italic: on(look.italic),
        underline: on(look.underline),
        href: match &look.to {
            Some(To::Link(address)) => Some(address.to_string()),
            _ => None,
        },
        person: match look.to {
            Some(To::Person(id)) => Some(id.to_string()),
            _ => None,
        },
    };
    let mut lines: Vec<_> = lines
        .into_iter()
        .map(|line| Line {
            list: line.list.map(|list| {
                let name = match list {
                    List::Dots => "bullet",
                    List::Numbers => "ordered",
                };
                name.to_owned()
            }),
            runs: line.runs.into_iter().map(run).collect(),
        })
        .collect();
    // Nothing is said by empty lines at the end.
    while lines.last().is_some_and(|line| {
        line.list.is_none() && line.runs.iter().all(|run| run.text.trim().is_empty())
    }) {
        lines.pop();
    }
    lines
}

/// Where the `@` stands that somebody writes a name behind, and what is written of it.
fn asked(before: &str) -> Option<(usize, &str)> {
    let at = before.rfind('@')?;
    let begins = before[..at].chars().next_back();
    let name = &before[at + 1..];
    let fits = begins.is_none_or(char::is_whitespace) && !name.contains(char::is_whitespace);
    fits.then_some((at, name))
}

impl Words {
    pub fn new(lines: &[Line], text: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let plain = |line: &str| pen::Line {
            runs: vec![(line.to_owned(), Look::default())],
            ..Default::default()
        };
        let lines = match lines.is_empty() {
            true => text.split('\n').map(plain).collect(),
            false => shown(lines),
        };
        let hint = cx.text("calendar.addDescription");
        let label = hint.clone();
        let pen = cx.new(|cx| Pen::new(&lines, (2, 10), label, hint, window, cx));
        let heard = cx.subscribe(&pen, |this: &mut Self, _, event: &Wrote, cx| match event {
            Wrote::Changed => this.offer(cx),
            Wrote::Left => {
                this.offers = None;
                cx.notify();
            }
        });
        cx.observe(&pen, |_, _, cx| cx.notify()).detach();
        let before = kept(pen.read(cx).lines());
        Self {
            pen,
            people: vec![],
            before,
            offers: None,
            least: 0.,
            _heard: heard,
        }
    }
    /// Who is invited, and may be named.
    pub fn name(&mut self, people: impl IntoIterator<Item = (String, String)>) {
        for one in people {
            if !self.people.contains(&one) {
                self.people.push(one);
            }
        }
    }
    pub fn changed(&self, cx: &gpui::App) -> bool {
        self.lines(cx) != self.before
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.pen.update(cx, |pen, cx| pen.focus(window, cx));
    }
    pub fn plain(&self, cx: &gpui::App) -> String {
        plain(&self.lines(cx))
    }
    pub fn lines(&self, cx: &gpui::App) -> Vec<Line> {
        kept(self.pen.read(cx).lines())
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.pen.update(cx, |pen, cx| {
            if act == Act::Clear {
                pen.unlink(window, cx);
            }
            pen.act(act, window, cx);
        });
    }

    /// Looks at what is written before the cursor, and offers whose name it may become.
    fn offer(&mut self, cx: &mut Context<Self>) {
        let before = self.pen.read(cx).before();
        self.offers = asked(before).and_then(|(at, name)| {
            let name = name.to_lowercase();
            let fits = |one: &&(String, String)| one.1.to_lowercase().contains(&name);
            let people: Vec<_> = self.people.iter().filter(fits).cloned().collect();
            (!people.is_empty()).then_some(Offers {
                at,
                people,
                chosen: 0,
            })
        });
        cx.notify();
    }
    fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offers) = &mut self.offers {
            let count = offers.people.len() as isize;
            offers.chosen = (offers.chosen as isize + by).rem_euclid(count) as usize;
            cx.stop_propagation();
            cx.notify();
        }
    }
    /// Names whom the list has at `at`, or whoever is chosen in it.
    fn take(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut offers) = self.offers.take() else {
            return;
        };
        let (id, name) = offers.people.swap_remove(at.unwrap_or(offers.chosen));
        self.pen.update(cx, |pen, cx| {
            pen.choose_from(offers.at, cx);
            pen.lead(&format!("@{name}"), To::Person(id.into()), window, cx);
            pen.go_on(" ", window, cx);
        });
        self.offers = None;
        cx.notify();
    }

    fn ask_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (chosen, address) = self.pen.update(cx, |pen, cx| pen.begin_link(cx));
        let (say_text, say_address) = (
            cx.text("calendar.schedule.linkText"),
            cx.text("calendar.schedule.address"),
        );
        let label = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(say_text)
                .default_value(chosen)
        });
        let address = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(say_address)
                .default_value(address)
        });
        let (shown_label, shown_address) = (label.clone(), address.clone());
        let pen = self.pen.clone();
        let ask = Ask::new(
            cx.text("calendar.schedule.link"),
            cx.text("calendar.schedule.apply"),
        );
        ask.width(420.).open(
            move |_, cx| {
                column()
                    .gap(px(10.))
                    .child(input(&shown_label, cx))
                    .child(
                        div()
                            .relative()
                            .child(input(&shown_address, cx))
                            .named("link-address"),
                    )
                    .into_any_element()
            },
            move |window, cx| {
                let address = address.read(cx).value().trim().to_owned();
                if !is_link(&address) {
                    return false;
                }
                let label = label.read(cx).value().trim().to_owned();
                let label = match label.is_empty() {
                    true => address.clone(),
                    false => label,
                };
                let to = To::Link(address.into());
                pen.update(cx, |pen, cx| pen.lead(&label, to, window, cx));
                true
            },
            window,
            cx,
        );
    }

    /// The list under the field while a name is written.
    fn offered(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let offers = self.offers.as_ref()?;
        let line = self.pen.read(cx).stands_at(offers.at, cx)?;
        // Low in the window the list stands over the line.
        let below = window.viewport_size().height - line.bottom() > px(HIGH + 12.);
        let paint = cx.paint();
        let rows = offers.people.iter().enumerate().map(|(at, (id, name))| {
            row()
                .id(at)
                .role(Role::ListBoxOption)
                .aria_label(name.clone())
                .aria_selected(at == offers.chosen)
                .relative()
                .flex_none()
                .gap(px(10.))
                .px(px(12.))
                .h(px(44.))
                .cursor_pointer()
                .when(at == offers.chosen, |row| row.bg(paint.state_hover))
                .hover(|row| row.bg(paint.state_hover))
                .child(person(id, name.clone(), None, 32., cx).plain())
                .child(div().min_w_0().truncate().says(name.clone()))
                // The field keeps the focus: losing it would close the list before the click arrives.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.take(Some(at), window, cx);
                    }),
                )
                .named(format!("mention {name}"))
        });
        let list = column()
            .id("mentions")
            .role(Role::ListBox)
            .aria_label(cx.text("calendar.guests"))
            .occlude()
            .w(px(320.))
            .max_h(px(HIGH))
            .overflow_y_scroll()
            .py(px(6.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(12.))
            .shadow(lifted())
            .children(rows);
        let (corner, at) = match below {
            true => (Anchor::TopLeft, line.bottom_left() + point(px(0.), px(4.))),
            false => (Anchor::BottomLeft, line.origin - point(px(0.), px(4.))),
        };
        let list = anchored().anchor(corner).position(at).child(list);
        Some(deferred(list).with_priority(1))
    }
}

impl Render for Words {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let writes = self.pen.read(cx).writes(window, cx);
        let acts = [
            ("bold", "format_bold", "bold", Act::Mark(Mark::Bold)),
            ("italic", "format_italic", "italic", Act::Mark(Mark::Italic)),
            (
                "underline",
                "format_underlined",
                "underline",
                Act::Mark(Mark::Underline),
            ),
            (
                "numbers",
                "format_list_numbered",
                "numbered",
                Act::List(List::Numbers),
            ),
            (
                "bullets",
                "format_list_bulleted",
                "bullets",
                Act::List(List::Dots),
            ),
        ];
        let tool = |name: &'static str, icon: &str, text: &str, cx: &gpui::App| {
            icon_button(name, icon, cx.text(&format!("calendar.schedule.{text}")))
                .icon(symbol(icon).min_size(px(18.)))
        };
        let acts = acts.map(|(name, icon, text, act)| {
            let on = writes && self.pen.read(cx).is_on(act);
            held(tool(name, icon, text, cx), on, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.act(act, window, cx)))
                .named(name)
        });
        let mut looks = Vec::from(acts);
        let lists = looks.split_off(3);
        let line = || {
            div()
                .w(px(1.))
                .h(px(20.))
                .mx(px(2.5))
                .bg(paint.outline_variant)
        };
        let link = tool("link", "link", "link", cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_link(window, cx)));
        let clear = tool("clear", "format_clear", "clear", cx)
            .on_click(cx.listener(|this, _, window, cx| this.act(Act::Clear, window, cx)));
        let pen = self.pen.clone();
        column()
            .relative()
            .rounded(px(4.))
            .bg(match writes {
                true => paint.state_hover,
                false => paint.surface_container,
            })
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.walk(-1, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.walk(1, cx)))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                if this.offers.is_some() {
                    this.take(None, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.offers.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if key.key == "k" && key.modifiers == Modifiers::secondary_key(cx) {
                    this.ask_link(window, cx);
                    cx.stop_propagation();
                }
            }))
            .when(writes, |frame| {
                let line = div().absolute().bottom_0().at_start().at_end().h(px(2.));
                frame.child(line.rounded_b(px(4.)).bg(paint.primary))
            })
            .child(
                row()
                    .gap(px(2.))
                    .px(px(16.))
                    .pt(px(4.))
                    .text_color(paint.on_surface_variant)
                    .children(looks)
                    .child(line())
                    .children(lists)
                    .child(line())
                    .child(link.named("link"))
                    .child(clear.named("clear")),
            )
            .child(
                div()
                    .id("room")
                    .relative()
                    .min_h(px(self.least))
                    .px(px(16.))
                    .pt(px(4.))
                    .pb(px(14.))
                    .cursor_text()
                    // The field is as high as its words: a click under them writes on all the same.
                    .on_click(move |_, window, cx| pen.update(cx, |pen, cx| pen.focus(window, cx)))
                    .child(self.pen.clone())
                    .children(self.offered(window, cx))
                    .named("description"),
            )
    }
}

/// Draws a description. A link opens where it leads.
pub fn draw(name: &'static str, lines: &[Line], cx: &gpui::App) -> Div {
    let paint = cx.paint();
    let mut number = 0;
    let lines: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let sign = match line.list.as_deref() {
                Some("ordered") => {
                    number += 1;
                    Some(SharedString::from(format!("{number}.")))
                }
                other => {
                    number = 0;
                    other.map(|_| "\u{2022}".into())
                }
            };
            let mut text = String::new();
            let (mut marks, mut ranges, mut links) = (vec![], vec![], vec![]);
            let pieces = line.runs.iter().flat_map(|run| {
                let cut = match run.href {
                    Some(_) => vec![(run.text.as_str(), false)],
                    None => addresses(&run.text),
                };
                cut.into_iter().map(move |piece| (run, piece))
            });
            for (run, (piece, is_address)) in pieces {
                let range = text.len()..text.len() + piece.len();
                text.push_str(piece);
                let typed = is_address.then(|| piece.to_owned());
                let link = run.href.clone().or(typed);
                let link = link.filter(|address| is_link(address));
                let colored = link.is_some() || run.person.is_some();
                marks.push((
                    range.clone(),
                    HighlightStyle {
                        color: colored.then_some(paint.primary),
                        font_weight: (run.bold == Some(true)).then_some(FontWeight::BOLD),
                        font_style: (run.italic == Some(true)).then_some(FontStyle::Italic),
                        underline: (run.underline == Some(true) || link.is_some()).then_some(
                            UnderlineStyle {
                                thickness: px(1.),
                                ..Default::default()
                            },
                        ),
                        ..Default::default()
                    },
                ));
                if let Some(address) = link {
                    ranges.push(range);
                    links.push(address);
                }
            }
            if text.is_empty() {
                text.push(' ');
            }
            let text =
                InteractiveText::new((name, at), StyledText::new(text).with_highlights(marks))
                    .on_click(ranges, move |at, window, cx| {
                        open_link(&links[at], window, cx)
                    });
            row()
                .items_start()
                .gap(px(6.))
                .children(sign.map(|sign| div().w(px(16.)).flex_none().says(sign)))
                .child(div().flex_1().min_w_0().child(text))
        })
        .collect();
    column().children(lines)
}

/// A small button with an icon and words, for what a form offers.
pub fn offer(name: &'static str, icon: &str, label: impl Into<SharedString>) -> Button {
    small_button(name)
        .icon(glyph(icon).size(px(16.)))
        .worded(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_comes_back_as_it_was() {
        let run = |text: &str| Run {
            text: text.into(),
            ..Default::default()
        };
        let lines = vec![
            Line {
                list: None,
                runs: vec![
                    run("See "),
                    Run {
                        href: Some("https://example.com".into()),
                        bold: Some(true),
                        ..run("the page")
                    },
                    Run {
                        person: Some("grace".into()),
                        ..run("@Grace Hopper")
                    },
                ],
            },
            Line {
                list: Some("ordered".into()),
                runs: vec![run("First")],
            },
        ];
        assert_eq!(kept(shown(&lines)), lines);
        let empty = [&lines[..], &[Line::default(), Line::default()]].concat();
        assert_eq!(kept(shown(&empty)), lines);
    }

    #[test]
    fn a_name_is_asked_for_behind_its_sign() {
        assert_eq!(asked("with @Gra"), Some((5, "Gra")));
        assert_eq!(asked("@"), Some((0, "")));
        assert_eq!(asked("me@example"), None);
        assert_eq!(asked("@Grace is"), None);
    }
}
