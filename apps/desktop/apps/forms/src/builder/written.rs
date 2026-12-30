//! The field that a title or a description of a form is written in, with the tools under it: the page's `TextField` in
//! `modules/forms/client/FormText.tsx`. What is written is kept in `Rich`; the field shows it and tells what was typed.

use super::rich::{List, Look, Rich, safe_link};
use crate::{
    model::{Line, Theme},
    said::{self, Role},
    soft::{field, soft},
};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, FontStyle, FontWeight,
    HighlightStyle, Hsla, IntoElement, KeyBinding, Render, SharedString, Subscription,
    UnderlineStyle, Window, actions, div, prelude::*, px,
};
use gpui_component::{
    Sizable,
    button::Button,
    input::{InputEvent, InputState, Redo, TextDecoration, Textarea, TextareaState, Undo},
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    look::{over, pale},
    parts::{Ask, column, icon_button, input, row, symbol},
};
use std::{
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

actions!(form_text, [Bold, Italic, Underline, Link]);
const CONTEXT: &str = "FormText";
/// Typing that goes on without a pause is taken back in one step.
const PAUSE: Duration = Duration::from_millis(700);
const STEPS: usize = 100;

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
    ]);
}

/// Something was written, or formatted.
pub struct Changed;

/// How a text of the form is drawn: by what it is, with the theme's fonts and sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The title of the form, with the size it has where the theme names none.
    Title(u16),
    /// The title of a question, on a ground of its own.
    Question,
    Text,
}
/// What the card says to its field each time it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Dress {
    pub form: Form,
    pub theme: Rc<Theme>,
    /// Only to be read.
    pub off: bool,
    /// Whether its tools are shown.
    pub tools: bool,
}

struct Step {
    rich: Rich,
    chosen: Range<usize>,
}

pub struct Written {
    field: Entity<TextareaState>,
    /// What it is called for the reader of a screen and for the tour.
    label: SharedString,
    name: SharedString,
    dress: Dress,
    rich: Rich,
    /// How the next letter looks where it is not as the one before: chosen in the tools with nothing selected.
    next: Option<(usize, Look)>,
    past: Vec<Step>,
    future: Vec<Step>,
    changed: Option<Instant>,
    /// Holds the field and its tools.
    pub focus: FocusHandle,
    _heard: [Subscription; 2],
}
impl EventEmitter<Changed> for Written {}

impl Written {
    pub fn new(
        (label, hint): (SharedString, Option<SharedString>),
        dress: Dress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let field = TextareaState::new(window, cx).auto_grow(1, 200);
            field.placeholder(hint.unwrap_or_default())
        });
        let heard = [
            cx.subscribe_in(&field, window, |this, _, event, window, cx| {
                if let InputEvent::Change = event {
                    this.typed(window, cx);
                }
            }),
            // The tools show how what is chosen looks.
            cx.observe(&field, |_, _, cx| cx.notify()),
        ];
        Self {
            field,
            label,
            name: SharedString::default(),
            dress,
            rich: Rich::default(),
            next: None,
            past: vec![],
            future: vec![],
            changed: None,
            focus: cx.focus_handle(),
            _heard: heard,
        }
    }

    pub fn said(&self) -> (String, Option<Vec<Line>>) {
        self.rich.said()
    }
    /// Shows another text, as when the server had it otherwise.
    pub fn set(
        &mut self,
        (words, format): &(String, Option<Vec<Line>>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lists = self.dress.form == Form::Text;
        self.rich = Rich::new(words, format.as_deref(), lists);
        self.past.clear();
        self.future.clear();
        let end = self.rich.text.len();
        self.show(end..end, window, cx);
    }
    /// It is called while its card is drawn, so that nobody else has to hear of it. `name` is the tour's.
    pub fn dress(&mut self, name: String, dress: Dress) {
        self.name = name.into();
        self.dress = dress;
    }
    /// Begins to write in it, with all of it chosen where it is to be written anew.
    pub fn begin(&self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.rich.text.len();
        self.field.update(cx, |field, cx| {
            field.set_selected_range(if all { 0 } else { end }..end, cx);
            field.focus(window, cx);
        });
    }

    /// What is selected. The field may be a letter ahead: what was typed is heard only after the frame is drawn.
    fn chosen(&self, cx: &App) -> Range<usize> {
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
            let at = self.chosen(cx).end;
            self.remember(at..at);
        }
        self.changed = Some(Instant::now());
        self.future.clear();
        let begins = cursor.saturating_sub(now.len().saturating_sub(self.rich.text.len()));
        let next = self.next.take().filter(|(at, _)| *at == begins);
        match self.rich.follow(&now, cursor, next.map(|(_, look)| look)) {
            Some(at) => self.show(at..at, window, cx),
            None => self.show_looks(cx),
        }
        cx.emit(Changed);
        cx.notify();
    }
    fn remember(&mut self, chosen: Range<usize>) {
        self.past.push(Step {
            rich: self.rich.clone(),
            chosen,
        });
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
    }

    /// Changes the text or its look as one step that can be taken back.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Rich, Range<usize>) -> Range<usize>,
    ) {
        if self.dress.off {
            return;
        }
        let chosen = self.chosen(cx);
        self.remember(chosen.clone());
        self.future.clear();
        self.changed = None;
        self.next = None;
        let chosen = change(&mut self.rich, chosen);
        self.show(chosen, window, cx);
        self.focus_field(window, cx);
        cx.emit(Changed);
        cx.notify();
    }
    fn focus_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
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
        cx.emit(Changed);
        cx.notify();
    }

    /// Puts the text into the field.
    fn show(&mut self, chosen: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let text = SharedString::from(self.rich.text.clone());
        self.field.update(cx, |field, cx| {
            if field.value() != text {
                field.set_value(text, window, cx);
            }
            field.set_selected_range(chosen, cx);
        });
        self.show_looks(cx);
    }
    fn show_looks(&self, cx: &mut Context<Self>) {
        let link = cx.paint().primary;
        let looks = self.rich.marks().into_iter().map(|(range, look)| {
            let is_link = look.link.is_some();
            let line = (look.underline || is_link).then(|| UnderlineStyle {
                thickness: px(1.),
                ..UnderlineStyle::default()
            });
            let style = HighlightStyle {
                color: is_link.then_some(link),
                font_weight: look.bold.then_some(FontWeight::BOLD),
                font_style: look.italic.then_some(FontStyle::Italic),
                underline: line,
                ..HighlightStyle::default()
            };
            TextDecoration { range, style }
        });
        let looks: Vec<_> = looks.collect();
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
    /// Turns one part of the look of what is chosen. With nothing chosen, what is typed next has it.
    fn turn(
        &mut self,
        part: fn(&mut Look) -> &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on = self.looks(|look| *part(&mut look.clone()), cx);
        let chosen = self.chosen(cx);
        if chosen.is_empty() {
            let known = self.next.take().filter(|(at, _)| *at == chosen.start);
            let mut look = known.map_or_else(|| self.rich.look_at(chosen.start), |(_, look)| look);
            *part(&mut look) = !on;
            self.next = Some((chosen.start, look));
            self.focus_field(window, cx);
            return cx.notify();
        }
        self.change(window, cx, |rich, chosen| {
            rich.dress(chosen.clone(), |look| *part(look) = !on);
            chosen
        });
    }

    fn ask_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dress.off {
            return;
        }
        let mut chosen = self.chosen(cx);
        let known = self.rich.link_at(chosen.end);
        if let Some((all, _)) = &known
            && chosen.is_empty()
        {
            chosen = all.clone();
        }
        let known = known.map(|(_, link)| link).unwrap_or_default();
        let link = cx.new(|cx| InputState::new(window, cx).default_value(known));
        link.update(cx, |link, cx| link.focus(window, cx));
        let (shown, asked, view) = (link.clone(), link.clone(), cx.entity());
        Ask::new(
            cx.text("forms.format.link"),
            cx.text("forms.builder.insert"),
        )
        .ready(move |cx| safe_link(&asked.read(cx).value()).is_some())
        .open(
            move |_, cx| {
                let typed = shown.read(cx).value();
                let wrong = !typed.is_empty() && safe_link(&typed).is_none();
                let link = row()
                    .relative()
                    .child(soft(input(&shown, cx), cx))
                    .named("link-address");
                column()
                    .gap(px(12.))
                    .child(field(cx.text("forms.format.url"), link, cx))
                    .children(wrong.then(|| {
                        div()
                            .text_color(cx.paint().error)
                            .says(cx.text("forms.builder.invalidUrl"))
                    }))
                    .into_any_element()
            },
            move |window, cx| {
                let Some(address) = safe_link(&link.read(cx).value()) else {
                    return false;
                };
                let (view, chosen) = (view.clone(), chosen.clone());
                // The dialog gives the focus back as it closes, and the field takes it after that.
                window.defer(cx, move |window, cx| {
                    view.update(cx, |this, cx| this.link(chosen, address, window, cx));
                });
                true
            },
            window,
            cx,
        );
    }
    /// Makes a part a link. With nothing chosen the address itself is written.
    fn link(
        &mut self,
        part: Range<usize>,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(window, cx, |rich, _| {
            let end = rich.text.len();
            let mut part = part.start.min(end)..part.end.min(end);
            if part.is_empty() {
                let look = rich.look_at(part.start);
                rich.replace(part.clone(), &address, look);
                part.end = part.start + address.len();
            }
            rich.dress(part.clone(), |look| look.link = Some(address.clone()));
            part.end..part.end
        });
    }

    fn tool(
        &self,
        (name, icon): (&'static str, &'static str),
        on: bool,
        accent: Hsla,
        cx: &App,
    ) -> Button {
        let paint = cx.paint();
        let button = icon_button(name, icon, cx.text(&format!("forms.format.{name}")))
            .size(px(36.))
            .icon(symbol(icon).min_size(px(20.)));
        if !on {
            return button.text_color(paint.on_surface_variant);
        }
        let (ink, ground) = match pale(paint.surface) {
            true => (
                over(accent, 0.65, paint.on_surface),
                over(accent, 0.12, paint.surface),
            ),
            false => (paint.primary, paint.primary_container),
        };
        button.bg(ground).text_color(ink)
    }
    fn draw_tools(&self, accent: Hsla, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        type Part = fn(&mut Look) -> &mut bool;
        let at = self.chosen(cx).start;
        let list = self.rich.list_at(at);
        let is_text = self.dress.form == Form::Text;
        let marks: [(&str, &str, Part); 3] = [
            ("bold", "format_bold", |look| &mut look.bold),
            ("italic", "format_italic", |look| &mut look.italic),
            ("underline", "format_underlined", |look| &mut look.underline),
        ];
        let mut tools = vec![];
        for (name, icon, part) in marks {
            let on = self.looks(|look| *part(&mut look.clone()), cx);
            let turn = cx.listener(move |this, _, window, cx| this.turn(part, window, cx));
            tools.push(
                self.tool((name, icon), on, accent, cx)
                    .on_click(turn)
                    .named(name),
            );
        }
        let links = self.rich.link_at(at).is_some();
        let ask = cx.listener(|this, _, window, cx| this.ask_link(window, cx));
        let link = self.tool(("link", "link"), links, accent, cx);
        tools.push(link.on_click(ask).named("link"));
        let lists = [
            ("numbered", "format_list_numbered", List::Numbers),
            ("bullets", "format_list_bulleted", List::Dots),
        ];
        for (name, icon, kind) in lists.into_iter().filter(|_| is_text) {
            let turn = cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                this.change(window, cx, |rich, part| rich.turn(part, Some(kind)));
            });
            let button = self.tool((name, icon), list == Some(kind), accent, cx);
            tools.push(button.on_click(turn).named(name));
        }
        let clear = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, window, cx| {
            this.change(window, cx, Rich::clear);
        });
        let button = self.tool(("clear", "format_clear"), false, accent, cx);
        tools.push(button.on_click(clear).named("clear"));
        row()
            .id("tools")
            .relative()
            .role(gpui::Role::Toolbar)
            .aria_label(cx.text("forms.format.tools"))
            .flex_wrap()
            .gap(px(4.))
            .p(px(2.))
            .children(tools)
            .named("format-tools")
    }
}

impl Render for Written {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let Dress {
            form,
            theme,
            off,
            tools,
        } = &self.dress;
        let (form, off) = (*form, *off);
        let accent = said::accent(theme);
        let (role, usual, high) = match form {
            Form::Title(usual) => (Role::Header, f32::from(usual), 1.3),
            Form::Question => (Role::Question, Role::Question.usual(), 1.4),
            Form::Text => (Role::Body, Role::Body.usual(), 1.5),
        };
        let size = said::size(theme, role, usual);
        let writes = self.focus.contains_focused(window, cx);
        let shows_tools = *tools && !off;
        let ink = match form {
            Form::Text => paint.on_surface_variant,
            _ => paint.on_surface,
        };
        // The field keeps four pixels at both sides of its words.
        let area = Textarea::new(&self.field)
            .xsmall()
            .appearance(false)
            .bordered(false)
            .readonly(off)
            .aria_label(self.label.clone())
            .text_size(px(size))
            .line_height(px((size * high).round()))
            .text_color(ink)
            .when(form != Form::Text, |area| area.font_weight(MEDIUM))
            .when_some(said::font(theme, role), |area, font| area.font_family(font));
        let area = div().mx(px(-4.)).child(area);
        let line = if writes { 2. } else { 1. };
        let rest = match form {
            Form::Question => paint.outline_variant,
            _ => gpui::transparent_black(),
        };
        let frame = div()
            .id("words")
            .relative()
            .w_full()
            .border_color(if writes { accent } else { rest })
            .border_b(px(line))
            .when(!writes && !off, |frame| {
                frame.hover(|frame| frame.border_color(paint.outline_variant))
            });
        let frame = match form {
            Form::Question => {
                let ground = paint.surface_container_low;
                let ground = match writes {
                    true => over(accent, 0.06, ground),
                    false => ground,
                };
                frame
                    .min_h(px(42.))
                    .rounded_t(px(6.))
                    .bg(ground)
                    .px(px(12.))
                    .pt(px(10.))
                    .pb(px(11. - line))
            }
            Form::Title(_) => frame.pt(px(4.)).pb(px(7. - line)),
            Form::Text => frame.pt(px(4.)).pb(px(5. - line)),
        };
        column()
            .flex_1()
            .min_w_0()
            .track_focus(&self.focus)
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
            .on_action(cx.listener(|this, _: &Link, window, cx| {
                if this.field.read(cx).selected_range().is_empty() {
                    window.dispatch_action(Box::new(ows_ui::shortcuts::Key::Search), cx);
                } else {
                    this.ask_link(window, cx);
                }
            }))
            .child(frame.child(area).named(self.name.to_string()))
            .children(shows_tools.then(|| self.draw_tools(accent, cx)))
    }
}
