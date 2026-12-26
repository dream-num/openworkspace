//! What narrows a scope, as a row of pills under the scopes: some open a menu, and a person, a conversation and days of
//! one's own are chosen in a field under the row.

use super::{
    Search,
    ask::{app_of, source},
    filters::{Chip, Span},
    scope::Scope,
};
use gpui::{AnyElement, App, Context, Focusable, Role, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_ui::{
    Named, Paints, When, Words,
    cut::cut,
    kind,
    parts::{Worded, glyph, row, small_button, symbol},
    pieces::{app_mark, pill},
};

/// What stands before a choice.
#[derive(Clone)]
enum Mark {
    Nothing,
    Sign(&'static str),
    /// A file's own picture.
    File(String),
    App(&'static str),
}
impl Mark {
    fn draw(&self, size: f32, cx: &App) -> Option<AnyElement> {
        match self {
            Self::Nothing => None,
            Self::Sign(sign) => Some(symbol(sign).size(px(size)).into_any_element()),
            Self::File(kind) => Some(kind::mark(kind, size, cx).into_any_element()),
            Self::App(app) => Some(app_mark(app, size, cx)),
        }
    }
}

/// One of the choices of a menu.
#[derive(Clone)]
struct Choice<T> {
    name: String,
    mark: Mark,
    label: SharedString,
    value: T,
    chosen: bool,
}
impl<T> Choice<T> {
    fn item(&self) -> PopupMenuItem {
        let (name, mark, label) = (self.name.clone(), self.mark.clone(), self.label.clone());
        let chosen = self.chosen;
        PopupMenuItem::element(move |_, cx| {
            let place = div().flex_none().size(px(18.));
            row()
                .relative()
                .w_full()
                .gap(px(10.))
                .children(mark.draw(18., cx).map(|mark| place.child(mark)))
                .child(div().flex_1().whitespace_nowrap().child(label.clone()))
                .child(
                    div()
                        .flex_none()
                        .w(px(18.))
                        .children(chosen.then(|| symbol("check").size(px(16.)))),
                )
                .named(name.clone())
        })
        .accessibility_label(self.label.clone())
    }
}

impl Search {
    pub(super) fn draw_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chips = self.scope.chips();
        if chips.is_empty() {
            return None;
        }
        let pills: Vec<_> = chips.iter().map(|chip| self.draw_chip(*chip, cx)).collect();
        let clear = self.filters().are_set().then(|| {
            small_button("clear-filters")
                .ghost()
                .flex_none()
                // Its words end where the lines end.
                .mr(px(-10.))
                .worded(cx.text("shell.find.clearFilters"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.fill(|filters| *filters = Default::default(), window, cx);
                }))
                .named("clear filters")
        });
        let line = row()
            .id("filters")
            .role(Role::Group)
            .aria_label(cx.text("shell.find.filters"))
            .track_focus(&self.chips)
            .flex_none()
            .items_start()
            .gap(px(8.))
            .px(px(16.))
            .py(px(8.))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(pills),
            )
            .children(clear);
        Some(line.into_any_element())
    }

    fn draw_chip(&self, chip: Chip, cx: &mut Context<Self>) -> AnyElement {
        let filters = self.filters();
        match chip {
            Chip::Person => {
                let (label, sign) = match self.scope {
                    Scope::Files => ("shell.find.owner", "person"),
                    Scope::Contents => ("shell.find.someone", "person"),
                    _ => ("shell.find.from", "person"),
                };
                let name = filters.person.map(|person| person.name);
                self.draw_pick(chip, label, sign, name, cx)
            }
            Chip::Room => {
                let name = filters.room.map(|room| room.name);
                self.draw_pick(chip, "shell.find.in", "forum", name, cx)
            }
            Chip::Span => self.draw_spans(filters.span, cx),
            Chip::Kind => self.draw_kinds(&filters.kind, cx),
            Chip::Only => {
                let (label, sign) = match self.scope {
                    Scope::Mail => ("shell.find.attached", "attach_file"),
                    _ => ("shell.find.titleOnly", "title"),
                };
                let sign = if filters.only { "check" } else { sign };
                pill("only", filters.only, cx)
                    .icon(glyph(sign))
                    .label(cx.text(label))
                    .toggled(filters.only)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.fill(|filters| filters.only = !filters.only, window, cx);
                    }))
                    .named("filter only")
                    .into_any_element()
            }
        }
    }

    /// Someone or a conversation: what was chosen stands in the pill, with a cross that takes it out.
    fn draw_pick(
        &self,
        chip: Chip,
        label: &'static str,
        sign: &'static str,
        chosen: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = if chip == Chip::Person {
            "person"
        } else {
            "room"
        };
        let label = cx.text(label);
        let on = chosen.is_some();
        let without = cx.text_with(
            "shell.find.without",
            &[("name", chosen.clone().unwrap_or_default().into())],
        );
        let cross = on.then(|| {
            div()
                .id("without")
                .role(Role::Button)
                .aria_label(without)
                .relative()
                .flex_none()
                .size(px(16.))
                .mr(px(-4.))
                .rounded_full()
                .hover(|cross| cross.bg(cx.paint().state_hover))
                .child(symbol("close").size(px(16.)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.fill(
                        |filters| match chip {
                            Chip::Person => filters.person = None,
                            _ => filters.room = None,
                        },
                        window,
                        cx,
                    );
                }))
                .named(format!("without {id}"))
        });
        let said = chosen.map(|name| {
            let colon = cx.text_with(
                "shell.find.is",
                &[
                    ("what", label.as_ref().into()),
                    ("name", name.as_str().into()),
                ],
            );
            div().max_w(px(200.)).child(cut(colon))
        });
        let word = said.unwrap_or_else(|| div().child(label));
        pill(id, on, cx)
            .when(self.filling == Some(chip), |pill| {
                pill.border_color(cx.paint().primary)
            })
            .child(symbol(sign).size(px(16.)))
            .child(word)
            .children(cross)
            .on_click(cx.listener(move |this, _, window, cx| this.fill_in(chip, window, cx)))
            .named(format!("filter {id}"))
            .into_any_element()
    }
    /// Opens the field of a filter, or closes it again.
    fn fill_in(&mut self, chip: Chip, window: &mut Window, cx: &mut Context<Self>) {
        self.filling = (self.filling != Some(chip)).then_some(chip);
        match self.filling {
            Some(Chip::Person) => self.person.focus_handle(cx).focus(window, cx),
            Some(Chip::Room) => self.room.focus_handle(cx).focus(window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn draw_spans(&self, now: Span, cx: &mut Context<Self>) -> AnyElement {
        let is_own = matches!(now, Span::Between(..));
        let own = Span::Between(None, None);
        let spans = self.scope.spans().iter().copied().chain([own]);
        let choices = spans.map(|span| Choice {
            name: format!(
                "date {}",
                span.name().rsplit('.').next().unwrap_or_default()
            ),
            mark: Mark::Nothing,
            label: cx.text(span.name()),
            value: span,
            chosen: span == now || (is_own && matches!(span, Span::Between(..))),
        });
        let label = match now {
            Span::Any => cx.text("shell.find.date"),
            Span::Between(first, last) => {
                let day = |day: Option<_>| day.map(|day| cx.clock().date_of(day));
                match (day(first), day(last)) {
                    (Some(first), Some(last)) => format!("{first} \u{2013} {last}").into(),
                    (Some(first), None) => format!("{first} \u{2013}").into(),
                    (None, Some(last)) => format!("\u{2013} {last}").into(),
                    (None, None) => cx.text("shell.find.date"),
                }
            }
            span => cx.text(span.name()),
        };
        let button = pill("date", now != Span::Any, cx)
            .child(symbol("calendar_month").size(px(16.)))
            .child(label);
        self.draw_menu(
            "date",
            button,
            choices.collect(),
            cx,
            move |this, span, window, cx| {
                if span == own {
                    this.filling = Some(Chip::Span);
                    return cx.notify();
                }
                this.fill(|filters| filters.span = span, window, cx);
            },
        )
    }

    fn draw_kinds(&self, now: &str, cx: &mut Context<Self>) -> AnyElement {
        let own = self.scope.kinds().iter();
        let own = own.map(|(kind, name)| (kind.to_string(), *name));
        let all: Vec<_> = match self.scope {
            Scope::Contents => {
                let sources = self.sources.iter();
                let sources = sources.map(|kind| (kind.clone(), source(kind)));
                sources.collect()
            }
            _ => own.collect(),
        };
        let mark = |kind: &str| match self.scope {
            Scope::Files => match kind {
                "pdf" | "image" | "video" | "audio" | "archive" => {
                    Mark::File(format!("file-{kind}"))
                }
                kind => Mark::File(kind.to_owned()),
            },
            Scope::Contents => Mark::App(app_of(kind.split('.').next().unwrap_or_default())),
            Scope::Tasks if kind == "done" => Mark::Sign("check_circle"),
            Scope::Tasks => Mark::Sign("radio_button_unchecked"),
            _ => Mark::Sign(match kind {
                "link" => "link",
                "image" => "image",
                "video" => "videocam",
                _ => "attach_file",
            }),
        };
        let (what, any, sign) = match self.scope {
            Scope::Messages => ("shell.find.has", "shell.find.has.any", "attach_file"),
            Scope::Tasks => ("shell.find.state", "shell.find.state.any", "task_alt"),
            Scope::Contents => ("shell.find.source", "shell.find.source.any", "folder"),
            _ => ("shell.find.type", "shell.find.type.any", "description"),
        };
        let first = Choice {
            name: "kind any".into(),
            mark: Mark::Nothing,
            label: cx.text(any),
            value: String::new(),
            chosen: now.is_empty(),
        };
        let mut choices = vec![first];
        choices.extend(all.iter().map(|(kind, name)| Choice {
            name: format!("kind {kind}"),
            mark: mark(kind),
            label: cx.text(name),
            value: kind.clone(),
            chosen: kind == now,
        }));
        let chosen = choices.iter().find(|choice| choice.chosen);
        let chosen = chosen.filter(|choice| !choice.value.is_empty());
        let label = chosen.map_or_else(|| cx.text(what), |choice| choice.label.clone());
        let mark = chosen.map_or(Mark::Sign(sign), |choice| choice.mark.clone());
        let button = pill("kind", chosen.is_some(), cx)
            .children(mark.draw(16., cx))
            .child(label);
        self.draw_menu("kind", button, choices, cx, |this, kind, window, cx| {
            this.fill(|filters| filters.kind = kind, window, cx);
        })
    }

    fn draw_menu<T: Clone + 'static>(
        &self,
        name: &str,
        button: Button,
        choices: Vec<Choice<T>>,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, T, &mut Window, &mut Context<Self>) + Copy + 'static,
    ) -> AnyElement {
        let view = cx.entity();
        let menu = button
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let menu = menu.min_w(px(200.)).max_h(px(360.)).scrollable(true);
                choices.iter().fold(menu, |menu, choice| {
                    let (view, value) = (view.clone(), choice.value.clone());
                    menu.item(choice.item().on_click(move |_, window, cx| {
                        let value = value.clone();
                        view.update(cx, |this, cx| then(this, value, window, cx));
                    }))
                })
            });
        let menu = div().relative().child(menu);
        menu.named(format!("filter {name}")).into_any_element()
    }

    /// The field of the filter that is being filled in.
    pub(super) fn draw_filling(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let field = match self.filling? {
            Chip::Person => div().w(px(320.)).child(self.person.clone()),
            Chip::Room => div().w(px(320.)).child(self.room.clone()),
            Chip::Span => {
                let ready = self.days.are_in_order(cx) && self.days.read(cx) != (None, None);
                let take = small_button("take-days")
                    .primary()
                    .worded(cx.text("shell.find.apply"))
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let (first, last) = this.days.read(cx);
                        let span = Span::Between(first, last);
                        this.fill(|filters| filters.span = span, window, cx);
                    }))
                    .named("take days");
                row()
                    .items_end()
                    .gap(px(12.))
                    .child(div().w(px(360.)).child(self.days.draw(cx)))
                    .child(take)
            }
            Chip::Kind | Chip::Only => return None,
        };
        let field = div()
            .relative()
            .flex_none()
            .px(px(16.))
            .pb(px(10.))
            .child(field);
        Some(field.named("filling").into_any_element())
    }
}
