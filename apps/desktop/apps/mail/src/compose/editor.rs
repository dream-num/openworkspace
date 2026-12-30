//! The field a mail is written in, with the bar that formats what is chosen. What is written and how it looks is kept
//! in `Rich`; the field shows it, and tells what was typed.

mod bar;
pub use bar::tool;

use super::rich::{Kind, Look, Rich};
use crate::body::{Align, Style, draw};
use crate::reading::letter::{Letter, Source};
use gpui::{
    App, AppContext, ClipboardEntry, Context, Div, Entity, EventEmitter, ExternalPaths, Image,
    IntoElement, KeyBinding, Render, SharedString, Subscription, Window, actions, div, prelude::*,
    px,
};
use gpui_component::input::{
    InlineToken, InputContent, InputEvent, InputState, InputToken, Redo, TextDecoration,
    TextareaState, Undo,
};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    parts::{bare_area, column, glyph, icon_button, quiet_cut, row, symbol},
    picture,
};
use std::{
    ops::Range,
    path::PathBuf,
    time::{Duration, Instant},
};

actions!(
    mail_text,
    [
        Bold, Italic, Underline, Strike, Bullets, Numbers, Quote, Link
    ]
);
const CONTEXT: &str = "MailText";
/// Whether the bar was open last.
const BAR: &str = "mail/format-bar";
/// Typing that goes on without a pause is taken back in one step.
const PAUSE: Duration = Duration::from_millis(700);
/// What the ids of the pieces begin with that stand for a layout.
const LAYOUT: &str = "layout ";
const STEPS: usize = 200;

pub fn keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(ows_ui::shortcuts::Key::Bold.binding(), Bold, Some(CONTEXT)),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Italic.binding(),
            Italic,
            Some(CONTEXT),
        ),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Underline.binding(),
            Underline,
            Some(CONTEXT),
        ),
        KeyBinding::new(ows_ui::shortcuts::Key::Link.binding(), Link, Some(CONTEXT)),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Strike.binding(),
            Strike,
            Some(CONTEXT),
        ),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Numbers.binding(),
            Numbers,
            Some(CONTEXT),
        ),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Bullets.binding(),
            Bullets,
            Some(CONTEXT),
        ),
        KeyBinding::new(
            ows_ui::shortcuts::Key::Quote.binding(),
            Quote,
            Some(CONTEXT),
        ),
    ]);
}

/// What happens in the field.
pub enum Happened {
    /// Something was written or formatted.
    Changed,
    /// Files were dropped on it, or pasted.
    Files(Vec<PathBuf>),
    Pictures(Vec<Image>),
}

/// How the text stood before a change.
struct Step {
    rich: Rich,
    chosen: Range<usize>,
}

/// Which of the bar's menus is open.
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Colors,
    Link,
    Emoji,
}
/// A link before it is put in.
struct Linking {
    words: Entity<InputState>,
    address: Entity<InputState>,
    /// What was chosen, which it takes the place of.
    over: Range<usize>,
    /// Whether the address leads nowhere.
    bad: bool,
    /// Whether anything was written in it: a press beside it then leaves it open.
    is_changed: bool,
    /// Whether the popover has just been opened, and the address waits for the focus.
    begins: bool,
    _heard: [Subscription; 2],
}

pub struct Editor {
    field: Entity<TextareaState>,
    rich: Rich,
    /// What the field cannot edit, as it is read.
    layouts: Vec<Entity<Letter>>,
    /// How the next letter looks where it is not as the one before: chosen in the bar with nothing selected.
    next: Option<(usize, Look)>,
    past: Vec<Step>,
    future: Vec<Step>,
    changed: Option<Instant>,
    bar: bool,
    menu: Option<Menu>,
    linking: Option<Linking>,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Happened> for Editor {}

impl Editor {
    pub fn new(rich: Rich, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&field, window, |this, _, event, window, cx| {
                if let InputEvent::Change = event {
                    this.typed(window, cx);
                }
            }),
            // The bar shows how what is chosen looks.
            cx.observe(&field, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            field,
            rich: Rich::plain(""),
            layouts: vec![],
            next: None,
            past: vec![],
            future: vec![],
            changed: None,
            bar: Workspace::of(cx).store.choice(BAR).unwrap_or(false),
            menu: None,
            linking: None,
            _subscriptions: subscriptions,
        };
        this.set(rich, window, cx);
        this
    }

    /// Whether it holds what the field cannot show: words of another size, lines that stand elsewhere, a picture, a
    /// table.
    pub fn hides(&self) -> bool {
        let mut marks = self.rich.marks();
        marks.any(|(_, look)| {
            look.scale.is_some()
                || look.align != Align::Start
                || look.heading.is_some()
                || look.picture.is_some()
                || look.kept.is_some()
        })
    }
    pub fn rich(&self) -> &Rich {
        &self.rich
    }
    /// Shows another text, as when a draft was read. The cursor stands at its beginning.
    pub fn set(&mut self, rich: Rich, window: &mut Window, cx: &mut Context<Self>) {
        self.rich = rich;
        self.layouts = (0..self.rich.layouts())
            .map(|at| {
                let (html, words) = self.rich.layout(at);
                cx.new(|_| Letter::new(Source::default(), Some(html), words, 0))
            })
            .collect();
        self.past.clear();
        self.future.clear();
        self.show(0..0, window, cx);
    }
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }
    /// What is selected. The field may be a letter ahead: what was typed is heard only after the frame is drawn.
    pub fn chosen(&self, cx: &App) -> Range<usize> {
        let chosen = self.field.read(cx).selected_range();
        let within = |at: usize| {
            let mut at = at.min(self.rich.text.len());
            while !self.rich.text.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        within(chosen.start)..within(chosen.end)
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (now, cursor) = {
            let field = self.field.read(cx);
            (field.value(), field.cursor())
        };
        if now == self.rich.text.as_str() {
            return;
        }
        let paused = self.changed.is_none_or(|changed| changed.elapsed() > PAUSE);
        if paused || now.len().abs_diff(self.rich.text.len()) > 8 {
            self.remember(cursor);
        }
        self.changed = Some(Instant::now());
        self.future.clear();
        let next = self.next.take();
        let begins = cursor.saturating_sub(now.len().saturating_sub(self.rich.text.len()));
        let look = next.filter(|(at, _)| *at == begins).map(|(_, look)| look);
        let place = self.rich.follow(&now, cursor, look);
        let line = place.filter(|place| &now[place.clone()] == "\n" && place.end == cursor);
        match line.and_then(|place| self.rich.go_on(place.end)) {
            Some(at) => self.show(at..at, window, cx),
            None => self.show_looks(cx),
        }
        cx.emit(Happened::Changed);
        cx.notify();
    }

    fn remember(&mut self, cursor: usize) {
        let end = cursor.min(self.rich.text.len());
        let at = (0..=end)
            .rev()
            .find(|at| self.rich.text.is_char_boundary(*at))
            .unwrap_or(0);
        self.past.push(Step {
            rich: self.rich.clone(),
            chosen: at..at,
        });
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    /// Changes the text or its look as one step that can be taken back.
    pub fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Rich, Range<usize>) -> Range<usize>,
    ) {
        let chosen = self.chosen(cx);
        self.past.push(Step {
            rich: self.rich.clone(),
            chosen: chosen.clone(),
        });
        self.future.clear();
        self.changed = None;
        self.next = None;
        let before = self.rich.text.clone();
        let chosen = change(&mut self.rich, chosen);
        if self.rich.text == before {
            self.show_looks(cx);
            self.field
                .update(cx, |field, cx| field.set_selected_range(chosen, cx));
        } else {
            self.show(chosen, window, cx);
        }
        self.focus(window, cx);
        cx.emit(Happened::Changed);
        cx.notify();
    }

    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let now = Step {
            rich: self.rich.clone(),
            chosen: self.chosen(cx),
        };
        let (from, to) = if back {
            (&mut self.past, &mut self.future)
        } else {
            (&mut self.future, &mut self.past)
        };
        let Some(step) = from.pop() else { return };
        to.push(now);
        self.changed = None;
        self.rich = step.rich;
        self.show(step.chosen, window, cx);
        self.focus(window, cx);
        cx.emit(Happened::Changed);
        cx.notify();
    }

    /// Puts the text into the field.
    fn show(&mut self, chosen: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let mut content = InputContent::new(self.rich.text.clone());
        for (place, look) in self.rich.marks() {
            let id = match (look.picture, look.kept) {
                (Some(at), _) => at.to_string(),
                (_, Some(at)) => format!("{LAYOUT}{at}"),
                _ => continue,
            };
            let token = InlineToken::new(id, self.rich.text[place.clone()].to_owned());
            if let Ok(with) = content.clone().with_token(place, token) {
                content = with;
            }
        }
        self.field.update(cx, |field, cx| {
            field.set_value(content, window, cx);
            field.set_selected_range(chosen, cx);
        });
        self.show_looks(cx);
    }
    fn show_looks(&self, cx: &mut Context<Self>) {
        let looks = self
            .rich
            .marks()
            .filter(|(_, look)| look.picture.is_none() && look.kept.is_none());
        let looks: Vec<_> = looks
            .map(|(range, look)| {
                let style = Style {
                    bold: look.bold || look.heading.is_some(),
                    italic: look.italic,
                    underline: look.underline,
                    strike: look.strike,
                    color: look.color,
                    ground: look.ground,
                    link: look.link.clone(),
                    ..Style::default()
                };
                TextDecoration {
                    range,
                    style: draw::dressed(&style, cx),
                }
            })
            .collect();
        self.field
            .update(cx, |field, cx| field.set_decorations(looks, cx));
    }

    /// Whether what is chosen looks so, or what would be typed.
    fn looks(&self, so: impl Fn(&Look) -> bool, cx: &App) -> bool {
        let chosen = self.chosen(cx);
        if !chosen.is_empty() {
            return self.rich.is(&chosen, so);
        }
        match &self.next {
            Some((at, look)) if *at == chosen.start => so(look),
            _ => so(&self.rich.look_at(chosen.start)),
        }
    }
    /// Makes what is chosen look so. With nothing chosen, what is typed next does.
    fn dress(&mut self, window: &mut Window, cx: &mut Context<Self>, change: impl Fn(&mut Look)) {
        let chosen = self.chosen(cx);
        if chosen.is_empty() {
            let known = self.next.take().filter(|(at, _)| *at == chosen.start);
            let mut look = known.map_or_else(|| self.rich.look_at(chosen.start), |(_, look)| look);
            change(&mut look);
            self.next = Some((chosen.start, look));
            self.focus(window, cx);
            return cx.notify();
        }
        self.change(window, cx, |rich, chosen| {
            rich.set(chosen.clone(), change);
            chosen
        });
    }
    fn turn(
        &mut self,
        part: fn(&mut Look) -> &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on = self.looks(|look| *part(&mut look.clone()), cx);
        self.dress(window, cx, |look| *part(look) = !on);
    }
    fn turn_lines(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |rich, chosen| rich.turn_lines(chosen, kind));
    }

    pub fn insert(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |rich, chosen| {
            let look = rich.look_at(chosen.start);
            let end = chosen.start + words.len();
            rich.replace(chosen, words, look);
            end..end
        });
    }
    pub fn insert_picture(
        &mut self,
        name: &str,
        data: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(window, cx, |rich, chosen| {
            let end = rich.put_picture(chosen, name, data);
            end..end
        });
    }
    pub fn choose(&self, chosen: Range<usize>, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_selected_range(chosen, cx));
    }
    pub fn put_first(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |rich, _| {
            rich.replace(0..0, words, Look::default());
            words.len()..words.len()
        });
    }
    /// Puts a text in the place of all that is written, as an assistant's draft is taken.
    pub fn write_anew(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |rich, _| {
            rich.write_anew(text);
            rich.text.len()..rich.text.len()
        });
    }

    /// The pictures among the words, for the field shows only their names.
    pub fn draw_pictures(&self, window: &mut Window, cx: &mut App) -> Option<Div> {
        let shown = self.rich.marks().filter_map(|(_, look)| look.picture);
        let shown: Vec<_> = shown
            .filter_map(|at| self.rich.pictures.get(at))
            .cloned()
            .collect();
        let outline = cx.paint().outline_variant;
        let pictures: Vec<_> = shown
            .iter()
            .filter_map(|one| {
                let picture = ows_ui::picture::picture(&format!("data:{}", one.data), window, cx)?;
                Some(
                    div()
                        .relative()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(outline)
                        .overflow_hidden()
                        .child(picture.h(px(72.)).max_w(px(160.)))
                        .named(format!("inline {}", one.name)),
                )
            })
            .collect();
        (!pictures.is_empty()).then(|| row().flex_wrap().gap(px(8.)).children(pictures))
    }

    /// What the field cannot edit, as those who get the mail see it, each with the way to leave it out.
    fn draw_layouts(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let paint = cx.paint();
        let kept: Vec<_> = self
            .rich
            .kept()
            .map(|(_, at, kept)| (at, SharedString::from(kept.name.clone())))
            .collect();
        let boxes = kept.into_iter().filter_map(|(at, name)| {
            let letter = self.layouts.get(at)?.clone();
            let label = cx.text_with("mail.compose.removeFile", &[("name", (&*name).into())]);
            let away = icon_button(("take-layout", at), "close", label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.change(window, cx, |rich, chosen| {
                        rich.take_out(at).map_or(chosen, |at| at..at)
                    });
                }))
                .named(format!("take-out {name}"));
            let head = row()
                .gap(px(8.))
                .ps(px(12.))
                .pe(px(4.))
                .child(symbol("table").size(px(16.)))
                .child(quiet_cut(name.clone(), cx).flex_1())
                .child(away);
            Some(
                column()
                    .relative()
                    .flex_none()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .child(head)
                    .child(div().min_w_0().px(px(12.)).pb(px(12.)).child(letter))
                    .named(format!("layout {name}")),
            )
        });
        boxes.collect()
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pasted = cx.entity().downgrade();
        let area = bare_area(&self.field, cx)
            .appearance(false)
            .bordered(false)
            .h(gpui::relative(1.))
            .aria_label(cx.text("mail.compose.body"))
            .token(|token, _, _| {
                let is_layout = token.token().id().starts_with(LAYOUT);
                InputToken::new(token).icon(glyph(if is_layout { "table" } else { "image" }))
            })
            .on_paste(move |item, _, cx| {
                let files = item.entries().iter().filter_map(|entry| match entry {
                    ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
                    _ => None,
                });
                let files: Vec<_> = files.flatten().collect();
                let happened = if !files.is_empty() {
                    Happened::Files(files)
                } else {
                    let pictures = picture::pasted(item);
                    if pictures.is_empty() {
                        return false;
                    }
                    Happened::Pictures(pictures)
                };
                pasted.update(cx, |_, cx| cx.emit(happened)).is_ok()
            });
        let pictures = self.draw_pictures(window, cx);
        let layouts = self.draw_layouts(cx);
        let shown = pictures.is_some() || !layouts.is_empty();
        column()
            .size_full()
            .key_context(CONTEXT)
            .capture_action(cx.listener(|this, _: &Undo, window, cx| {
                cx.stop_propagation();
                this.step(true, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Redo, window, cx| {
                cx.stop_propagation();
                this.step(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Bold, window, cx| {
                this.turn(|look| &mut look.bold, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Italic, window, cx| {
                this.turn(|look| &mut look.italic, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Underline, window, cx| {
                this.turn(|look| &mut look.underline, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Strike, window, cx| {
                this.turn(|look| &mut look.strike, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Numbers, window, cx| {
                this.turn_lines(Kind::Number, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Bullets, window, cx| {
                this.turn_lines(Kind::Bullet, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Quote, window, cx| {
                this.turn_lines(Kind::Quote, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Link, window, cx| {
                if this.field.read(cx).selected_range().is_empty() {
                    window.dispatch_action(Box::new(ows_ui::shortcuts::Key::Search), cx);
                } else {
                    this.ask_link(window, cx);
                }
            }))
            .on_drop(cx.listener(|_, paths: &ExternalPaths, _, cx| {
                cx.emit(Happened::Files(paths.paths().to_vec()));
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(80.))
                    .child(area)
                    .named("body"),
            )
            .children(shown.then(|| {
                // The words keep most of the room.
                column()
                    .id("among-words")
                    .flex_none()
                    .mt(px(8.))
                    .max_h(gpui::relative(0.45))
                    .overflow_y_scroll()
                    .gap(px(8.))
                    .px(px(12.))
                    .pb(px(8.))
                    .children(pictures)
                    .children(layouts)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_told_from_ordinary_ones() {
        let mut rich = Rich::plain("ab");
        rich.set(0..1, |look| look.align = crate::body::Align::Center);
        assert_eq!(rich.marks().count(), 1);
    }
}
