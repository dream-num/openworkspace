//! What the agent keeps for a space of Chat or a series of meetings: shared notes, for all who are there.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::copilot::{
    PlaceMemoryAdd, PlaceMemoryAddInput, PlaceMemoryClear, PlaceMemoryClearInput,
    PlaceMemoryForget, PlaceMemoryForgetInput, PlaceMemoryList, PlaceMemoryListInput,
    PlaceMemoryUpdate, PlaceMemoryUpdateInput, place_memory_list::Entry,
};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Calls, Loaded, Named, Sides, Words,
    board::{press, press_first},
    cards::{Tone, block, lines, state},
    parts::{
        bare, column, confirm, failed, field, input, quiet, row, toast, toast_problem, waiting,
    },
    pick::choice_field,
    pieces::{segment, segments},
};
use serde_json::{Value, json};

const SPACE: &str = "space";
const SERIES: &str = "meeting_series";

/// What a note can be, in a space and in a series of meetings.
fn categories(kind: &str, cx: &App) -> Vec<(String, SharedString)> {
    let names: &[&str] = match kind {
        SPACE => &["rule", "open_item", "decision", "faq", "contact", "note"],
        _ => &["decision", "action_item", "parked", "preference", "note"],
    };
    let choice = |name: &&str| {
        let label = cx.text(&format!("copilot.placeMemory.category.{name}"));
        (name.to_string(), label)
    };
    names.iter().map(choice).collect()
}

/// A note of a place while its words are changed.
struct Changed {
    entry: Entry,
    text: Entity<InputState>,
    category: String,
}

pub struct Places {
    kind: &'static str,
    /// The place that is shown. The first there is where none was chosen.
    place: Option<String>,
    read: Loaded<Shown>,
    /// Raised by each reading: an answer to an older one is out of date.
    turn: usize,
    /// The note that is written, and what it is.
    text: Entity<InputState>,
    category: String,
    changed: Option<Changed>,
    busy: bool,
    _follows: Subscription,
}

pub struct Shown {
    places: Vec<(String, SharedString)>,
    place: String,
    entries: Vec<Entry>,
    can_manage: bool,
}

/// The person's spaces or their meetings, by their ids.
fn places(api: &Api, kind: &str) -> Answer<Vec<(String, SharedString)>> {
    let (id, input) = match kind {
        SPACE => ("chat.conversation.list", json!({ "kind": "space" })),
        _ => ("meet.meeting.list", json!({})),
    };
    let found = api.call_value(id, &input)?;
    let found = if kind == SPACE {
        &found
    } else {
        &found["meetings"]
    };
    let named = |one: &Value| {
        let name = one["name"].as_str().or(one["title"].as_str());
        let name = name
            .filter(|name| !name.is_empty())
            .or(one["code"].as_str());
        Some((one["id"].as_str()?.to_owned(), name?.to_owned().into()))
    };
    Ok(found
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(named)
        .collect())
}

/// What is kept for a place, the one that is wanted or the first there is.
fn shown(api: &Api, kind: &str, wanted: Option<String>) -> Answer<Shown> {
    let places = places(api, kind)?;
    let there = |id: &String| places.iter().any(|(place, _)| place == id);
    let place = wanted.filter(there);
    let Some(place) = place.or_else(|| Some(places.first()?.0.clone())) else {
        return Ok(Shown {
            places,
            place: String::new(),
            entries: vec![],
            can_manage: false,
        });
    };
    let kept = api.call::<PlaceMemoryList>(&PlaceMemoryListInput {
        place_kind: kind.into(),
        place_id: place.clone(),
        ..Default::default()
    })?;
    Ok(Shown {
        places,
        place,
        entries: kept.entries,
        can_manage: kept.can_manage,
    })
}

impl Places {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&text, window, |this, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.add(window, cx),
            _ => {}
        })
        .detach();
        let follows = cx.follow(&["copilot.place."], Self::read);
        let mut places = Self {
            kind: SPACE,
            place: None,
            read: Loaded::Waiting,
            turn: 0,
            text,
            category: String::new(),
            changed: None,
            busy: false,
            _follows: follows,
        };
        places.turn_to(SPACE, window, cx);
        places
    }
    fn turn_to(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        (self.kind, self.place) = (kind, None);
        (self.read, self.changed) = (Loaded::Waiting, None);
        self.category = categories(kind, cx).remove(0).0;
        let hint = cx.text(&format!("copilot.placeMemory.placeholder.{kind}"));
        self.text
            .update(cx, |text, cx| text.set_placeholder(hint, window, cx));
        self.read(cx);
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let (turn, kind, place) = (self.turn, self.kind, self.place.clone());
        cx.notify();
        cx.work(
            move |api| shown(&api, kind, place),
            move |this, answer, cx| {
                if this.turn == turn {
                    this.read.take(answer);
                    cx.notify();
                }
            },
        );
    }
    /// Does something with the notes, says that it was done, and reads them again.
    fn act<T: Send + 'static>(
        &mut self,
        said: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.busy = true;
        cx.notify();
        cx.work_in(
            window,
            move |api| work(&api),
            move |this, answer, window, cx| {
                this.busy = false;
                match answer {
                    Ok(_) => {
                        then(this, window, cx);
                        toast(cx.text(said), window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                }
                this.read(cx);
            },
        );
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = self.read.ready().filter(|read| read.can_manage) else {
            return;
        };
        let text = self.text.read(cx).value().trim().to_owned();
        if text.is_empty() || self.busy {
            return;
        }
        let input = PlaceMemoryAddInput {
            place_kind: self.kind.into(),
            place_id: read.place.clone(),
            text,
            category: Some(self.category.clone()),
            ..Default::default()
        };
        let work = move |api: &Api| api.call::<PlaceMemoryAdd>(&input);
        self.act(
            "copilot.own.noteSaved",
            window,
            cx,
            work,
            |this, window, cx| {
                this.text
                    .update(cx, |text, cx| text.set_value("", window, cx));
            },
        );
    }
    fn change(&mut self, entry: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.new(|cx| InputState::new(window, cx).default_value(entry.text.clone()));
        text.update(cx, |text, cx| text.focus(window, cx));
        cx.subscribe_in(&text, window, |this, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.save(window, cx),
            _ => {}
        })
        .detach();
        self.changed = Some(Changed {
            text,
            category: entry.category.clone(),
            entry: entry.clone(),
        });
        cx.notify();
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(changed) = &self.changed else {
            return;
        };
        let text = changed.text.read(cx).value().trim().to_owned();
        if text.is_empty() || self.busy {
            return;
        }
        let entry = &changed.entry;
        let input = PlaceMemoryUpdateInput {
            place_kind: entry.place_kind.clone(),
            place_id: entry.place_id.clone(),
            id: entry.id.clone(),
            expected_version: Some(entry.version),
            text: Some(text),
            category: Some(changed.category.clone()),
            ..Default::default()
        };
        let work = move |api: &Api| api.call::<PlaceMemoryUpdate>(&input);
        self.act("copilot.own.noteSaved", window, cx, work, |this, _, _| {
            this.changed = None;
        });
    }
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(read) = self.read.ready() else {
            return;
        };
        let input = PlaceMemoryClearInput {
            place_kind: self.kind.into(),
            place_id: read.place.clone(),
            category: None,
        };
        let view = cx.entity();
        confirm(
            cx.text("copilot.placeMemory.clear"),
            cx.text("copilot.own.clearPlace.lead"),
            cx.text("copilot.placeMemory.clear"),
            true,
            move |window, cx| {
                let input = input.clone();
                let work = move |api: &Api| api.call::<PlaceMemoryClear>(&input);
                view.update(cx, |this, cx| {
                    this.act("copilot.own.notesCleared", window, cx, work, |_, _, _| {});
                });
            },
            window,
            cx,
        );
    }

    /// What a note is, to choose.
    fn category(
        &self,
        name: &'static str,
        value: &String,
        set: fn(&mut Self, String),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let categories = categories(self.kind, cx);
        let field = choice_field(name, value, categories, move |value, _, cx| {
            view.update(cx, |this, cx| {
                set(this, value);
                cx.notify();
            });
        });
        div().w(px(160.)).flex_none().child(field)
    }

    fn entry(
        &self,
        at: usize,
        entry: &Entry,
        can_manage: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let changed = self.changed.as_ref();
        if let Some(changed) = changed.filter(|changed| changed.entry.id == entry.id) {
            return self.changing(changed, cx);
        }
        let category = cx.text(&format!("copilot.placeMemory.category.{}", entry.category));
        let said = row()
            .flex_1()
            .min_w(px(200.))
            .flex_wrap()
            .gap(px(8.))
            .child(state(category, Tone::Plain, cx))
            .child(div().min_w_0().says(entry.text.clone()));
        let presses = can_manage.then(|| {
            let again = entry.clone();
            let edit = press("edit-entry", "copilot.placeMemory.edit", cx)
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| this.change(&again, window, cx)))
                .named(format!("edit entry {at}"));
            let input = PlaceMemoryForgetInput {
                place_kind: entry.place_kind.clone(),
                place_id: entry.place_id.clone(),
                id: entry.id.clone(),
            };
            let forget = press("forget-entry", "copilot.placeMemory.forget", cx)
                .disabled(self.busy)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let input = input.clone();
                    let work = move |api: &Api| api.call::<PlaceMemoryForget>(&input);
                    this.act("copilot.own.noteRemoved", window, cx, work, |_, _, _| {});
                }))
                .named(format!("forget entry {at}"));
            row().flex_none().gap(px(8.)).child(edit).child(forget)
        });
        row()
            .flex_wrap()
            .py(px(8.))
            .gap(px(8.))
            .child(said)
            .children(presses)
            .into_any_element()
    }
    fn changing(&self, changed: &Changed, cx: &mut Context<Self>) -> AnyElement {
        let empty = changed.text.read(cx).value().trim().is_empty();
        let label = cx.text("copilot.placeMemory.editText");
        let text = input(&changed.text, cx).aria_label(label);
        let text = div().relative().child(text).named("entry-text");
        let category = |this: &mut Self, category| {
            if let Some(changed) = &mut this.changed {
                changed.category = category;
            }
        };
        let category = self.category("entry-category", &changed.category, category, cx);
        let save = press_first("save-entry", "copilot.placeMemory.save", cx)
            .disabled(self.busy || empty)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        let leave = bare(press("leave-entry", "copilot.placeMemory.cancel", cx), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.changed = None;
                cx.notify();
            }));
        column()
            .py(px(8.))
            .gap(px(8.))
            .child(category)
            .child(text)
            .child(row().gap(px(8.)).child(save).child(leave))
            .into_any_element()
    }

    fn notes(&self, read: &Shown, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let kind = self.kind;
        if read.places.is_empty() {
            let none = cx.text(&format!("copilot.placeMemory.noPlaces.{kind}"));
            return vec![quiet(none, cx).into_any_element()];
        }
        let view = cx.entity();
        let places = read.places.clone();
        let place = choice_field("place", &read.place, places, move |place, _, cx| {
            view.update(cx, |this, cx| {
                (this.place, this.changed) = (Some(place), None);
                this.read(cx);
            });
        });
        let label = cx.text(&format!("copilot.placeMemory.select.{kind}"));
        let mut parts = vec![field(label, place, cx).into_any_element()];
        let rows = read.entries.iter().enumerate();
        let rows: Vec<_> = rows
            .map(|(at, entry)| self.entry(at, entry, read.can_manage, cx))
            .collect();
        parts.push(match rows.is_empty() {
            true => quiet(cx.text("copilot.placeMemory.empty"), cx).into_any_element(),
            false => lines(rows, cx).into_any_element(),
        });
        if read.can_manage {
            let category = |this: &mut Self, category| this.category = category;
            let category = self.category("place-category", &self.category, category, cx);
            let label = cx.text("copilot.placeMemory.add");
            let text = input(&self.text, cx).aria_label(label);
            let text = div().relative().flex_1().min_w(px(180.)).child(text);
            let empty = self.text.read(cx).value().trim().is_empty();
            let add = press("add-place-note", "copilot.placeMemory.add", cx)
                .disabled(self.busy || empty)
                .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)));
            let line = row().flex_wrap().gap(px(8.)).child(category);
            let line = line.child(text.named("place-note")).child(add);
            parts.push(line.into_any_element());
        }
        if read.can_manage && !read.entries.is_empty() {
            let clear = press("clear-place", "copilot.placeMemory.clear", cx)
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)));
            parts.push(row().child(clear).into_any_element());
        }
        parts
    }
}

impl Render for Places {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = [SPACE, SERIES].map(|kind| {
            let words = cx.text(&format!("copilot.placeMemory.tab.{kind}"));
            segment(kind, words, self.kind == kind, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.turn_to(kind, window, cx)))
                .named(format!("places {kind}"))
        });
        let parts = match &self.read {
            Loaded::Waiting => vec![waiting(cx).into_any_element()],
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.read = Loaded::Waiting;
                    this.read(cx);
                });
                vec![failed(error, again, cx).into_any_element()]
            }
            Loaded::Ready(read) => self.notes(read, cx),
        };
        let title = cx.text("copilot.placeMemory.title");
        let lead = cx.text("copilot.placeMemory.intro");
        block(title, Some(lead), vec![], cx)
            .child(row().child(segments(cx).children(kinds)))
            .children(parts)
    }
}
