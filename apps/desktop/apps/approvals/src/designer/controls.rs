//! The controls a design is written with, each at its place in the design.

use super::{Designer, Kind};
use crate::{
    departments::{self, Asks},
    edit::{self, ids, text, twin_of},
    starters,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState, TextareaState},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{Pressed, area, column, input, pointed, row, symbol},
    pick::{Chosen, People, Someone, choice_field},
};

impl Designer {
    /// What a place says in the person's language, where its words are those of a starter.
    pub(super) fn shown(&self, path: &str, kind: Kind, cx: &Context<Self>) -> String {
        let twin = || self.design.pointer(&twin_of(path)?);
        let value = self.design.pointer(path).filter(|value| !value.is_null());
        let raw = kind.write(value.or_else(twin));
        let part = match path {
            "/name" | "/description" => path[1..].to_owned(),
            _ if path.ends_with("/label") => {
                let owner = path.trim_end_matches("/label");
                let id = text(&self.design, &format!("{owner}/id"));
                match path.contains("/chainSpec") {
                    true => format!("node.{id}"),
                    false if path.contains("/options/") => {
                        let field = path.split("/options/").next().unwrap_or_default();
                        let field = text(&self.design, &format!("{field}/id"));
                        return starters::choice(&self.slug, field, &raw, cx);
                    }
                    false => format!("field.{id}"),
                }
            }
            _ => return raw,
        };
        starters::say(&self.slug, &part, &raw, cx)
    }
    /// The field that writes to a place of the design.
    pub fn line(
        &mut self,
        path: &str,
        kind: Kind,
        hint: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // What a condition compares with has a name to be read aloud, and none on the screen, as on the page.
        let hint = hint.into();
        let (hint, name) = match kind {
            Kind::Compared { .. } => (SharedString::default(), Some(hint)),
            _ => (hint, None),
        };
        let state = match self.lines.get(path) {
            Some((state, _)) => state.clone(),
            None => {
                let shown = self.shown(path, kind, cx);
                let state = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(hint)
                        .default_value(shown)
                });
                let to = path.to_owned();
                let heard = cx.subscribe(
                    &state,
                    move |this: &mut Self, state, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            let value = kind.read(&state.read(cx).value());
                            this.type_in(&to, value, cx);
                        } else if matches!(event, InputEvent::Focus | InputEvent::Blur) {
                            cx.notify();
                        }
                    },
                );
                self.lines.insert(path.to_owned(), (state.clone(), heard));
                state
            }
        };
        let control = match name {
            Some(name) => input(&state, cx).aria_label(name),
            None => input(&state, cx),
        };
        let control = if path.starts_with("/specialCases/timeouts/") {
            let error = (!self.valid_timing()).then(|| cx.text("approvals.author.timing"));
            ows_ui::parts::validated_input(&state, control, error, cx)
        } else {
            control.into_any_element()
        };
        div().relative().child(control).named(format!("at {path}"))
    }
    /// What the template is for, in several lines.
    pub fn description(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const PATH: &str = "/description";
        let state = match &self.words {
            Some((state, _)) => state.clone(),
            None => {
                let shown = self.shown(PATH, Kind::Text, cx);
                let state =
                    cx.new(|cx| TextareaState::new(window, cx).rows(3).default_value(shown));
                let heard =
                    cx.subscribe(&state, |this: &mut Self, state, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            let words = state.read(cx).value().to_string();
                            this.type_in(PATH, Some(words.into()), cx);
                        }
                    });
                self.words = Some((state.clone(), heard));
                state
            }
        };
        div()
            .relative()
            .child(area(&state, cx))
            .named(format!("at {PATH}"))
    }
    /// The field that writes people to a place of the design.
    pub fn people(
        &mut self,
        path: &str,
        hint: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let people = match self.people.get(path) {
            Some((people, _, _)) => people.clone(),
            None => {
                let ids = ids(&self.design, path);
                self.about
                    .update(cx, |about, cx| about.learn(ids.clone(), cx));
                let about = self.about.read(cx);
                let nameless = ids.iter().any(|id| about.person(id).is_none());
                let chosen = ids.iter().map(|id| {
                    let name = about
                        .person(id)
                        .cloned()
                        .unwrap_or_else(|| "\u{2026}".into());
                    Someone::person(id.clone(), name)
                });
                let chosen: Vec<_> = chosen.collect();
                let people = cx.new(|cx| People::new(hint, window, cx).patient().having(chosen));
                let to = path.to_owned();
                let heard =
                    cx.subscribe(&people, move |this: &mut Self, people, _: &Chosen, cx| {
                        let ids = people.read(cx).ids();
                        this.type_in(&to, Some(ids.into()), cx);
                    });
                self.people
                    .insert(path.to_owned(), (people.clone(), nameless, heard));
                people
            }
        };
        div().relative().child(people).named(format!("at {path}"))
    }
    /// A field with choices, and what a choice does.
    pub fn choice(
        &self,
        name: impl Into<SharedString>,
        value: &str,
        choices: Vec<(String, SharedString)>,
        act: impl Fn(&mut Self, String, &mut Context<Self>) + Clone + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let this = cx.entity();
        choice_field(name, &value.to_owned(), choices, move |chosen, _, cx| {
            this.update(cx, |this, cx| act(this, chosen, cx))
        })
    }
    /// The same for a place of the design that holds one of a few words.
    pub fn word(&self, path: &str, value: &str, words: &[(&str, &str)], cx: &Context<Self>) -> Div {
        let choices = words
            .iter()
            .map(|(word, id)| (word.to_string(), cx.text(id)))
            .collect();
        let to = path.to_owned();
        self.choice(
            format!("at {path}"),
            value,
            choices,
            move |this, chosen, cx| this.put(&to, chosen, cx),
            cx,
        )
    }
    pub fn tick(
        &self,
        path: &str,
        label: impl Into<SharedString>,
        on: bool,
        cx: &Context<Self>,
    ) -> Div {
        self.tick_off(path, label, on, false, cx)
    }
    /// The same where it may be that it cannot be changed.
    pub fn tick_off(
        &self,
        path: &str,
        label: impl Into<SharedString>,
        on: bool,
        off: bool,
        cx: &Context<Self>,
    ) -> Div {
        let (to, id) = (path.to_owned(), SharedString::from(path.to_owned()));
        let tick = Checkbox::new(id)
            .label(label.into())
            .checked(on)
            .disabled(off)
            .on_click(cx.listener(move |this, on: &bool, _, cx| this.put(&to, *on, cx)));
        pointed(tick, format!("at {path}"))
    }
}

impl Designer {
    /// Several roles or groups at a place, each with a tick.
    pub fn ticks(&self, path: &str, all: &[(String, SharedString)], cx: &Context<Self>) -> Div {
        let chosen = ids(&self.design, path);
        let all = all.iter().map(|(id, name)| {
            let (to, of) = (path.to_owned(), id.clone());
            let tick = Checkbox::new(SharedString::from(format!("{path} {id}")))
                .label(name.clone())
                .checked(chosen.contains(id))
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let (on, of) = (*on, of.clone());
                    this.change(cx, |design| {
                        let all = edit::list_mut(design, &to);
                        all.retain(|id| *id != of.as_str());
                        if on {
                            all.push(of.into());
                        }
                    });
                }));
            pointed(tick, format!("tick {name}"))
        });
        let all: Vec<_> = all.collect();
        row().flex_wrap().gap(px(10.)).children(all)
    }
    /// One department or several at a place, chosen out of the organization.
    pub fn department(
        &self,
        path: &str,
        ids: Vec<String>,
        asks: Asks,
        act: impl Fn(&mut Self, Vec<String>, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let this = cx.entity();
        let asks = Asks {
            name: format!("at {path}").into(),
            ..asks
        };
        let all = &self.about.read(cx).departments;
        let took = move |ids: Vec<String>, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| act(this, ids, cx))
        };
        departments::draw(asks, all, &ids, took, cx)
    }
    pub fn departments(&self, cx: &App) -> Vec<(String, SharedString)> {
        let all = self.about.read(cx).departments.iter();
        all.map(|one| (one.id.clone(), one.path().to_owned().into()))
            .collect()
    }

    /// What is out of the way until it is asked for. It stands open at first where `open` says so.
    pub fn fold(
        &self,
        name: &str,
        title: impl Into<SharedString>,
        open: bool,
        cx: &Context<Self>,
    ) -> (bool, Stateful<Div>) {
        let open = self.folds.get(name).copied().unwrap_or(open);
        let id = name.to_owned();
        let title = title.into();
        let line = summary(title.clone(), open, cx)
            .id(SharedString::from(format!("fold {name}")))
            .role(Role::Button)
            .aria_label(title)
            .aria_expanded(open)
            .relative()
            .pressed(cx.paint().primary)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.folds.insert(id.clone(), !open);
                cx.notify();
            }))
            .named(format!("fold {name}"));
        (open, line)
    }
}

/// The line that opens what is out of the way.
pub fn summary(title: impl Into<SharedString>, open: bool, cx: &App) -> Div {
    let icon = if open {
        "arrow_drop_down"
    } else {
        "arrow_right"
    };
    row()
        .flex_none()
        .py(px(8.))
        .gap(px(2.))
        .text_color(cx.paint().primary)
        .child(symbol(icon).size(px(20.)).ms(px(-4.)))
        .says(title.into())
}
/// What a choice means, on a ground of its own.
pub fn help(words: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .p(px(12.))
        .rounded(px(8.))
        .bg(paint.surface_tonal)
        .text_color(paint.on_surface_variant)
        .line_height(px(22.))
        .says(words.into())
}
/// A part of a row that takes this many shares of it.
pub fn share(shares: f32, child: impl IntoElement) -> Div {
    let mut room = div().flex_1().min_w(px(140.)).child(child);
    room.style().flex_grow = Some(shares);
    room
}
/// A part of the design: its title, what can be done to all of it at the right, and what it holds.
pub fn section(
    title: impl Into<SharedString>,
    acts: Vec<AnyElement>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let title = div()
        .flex_1()
        .min_w_0()
        .text_size(px(15.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .says(title.into());
    column()
        .gap(px(12.))
        .p(px(14.))
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(8.))
        .child(
            row()
                .flex_wrap()
                .min_h(px(28.))
                .gap(px(10.))
                .child(title)
                .children(acts),
        )
        .child(body)
}
/// What is wrong, under what it is about.
pub fn wrong(words: impl Into<SharedString>, cx: &App) -> Div {
    div().text_color(cx.paint().error).says(words.into())
}
