//! What narrows a search, as the page's `SearchControls.tsx` has it: the apps as tabs, the filters that are used most as
//! chips under them, all of them in a panel, and while that is closed a chip for each other one that is set.

use super::{
    CLOSE, Search, TIGHT,
    rules::{Change, DATES, FIELDS, Filters, LOCATIONS},
};
use crate::kind;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, KeyDownEvent, Role, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    date_picker::DatePickerState,
    menu::{DropdownMenu, PopupMenuItem},
};
use jiff::civil::Date;
use ows_ui::{
    Named, Paints, Sides, When, Words,
    checkbox::Checkbox,
    cut,
    parts::{
        Off, bare, base_button, button, check, column, input, menu_choice, menu_line, row, symbol,
    },
    passage::{Passage, Resource},
    pick::{Day, choice_field, date_field},
    pieces::app_mark,
};

/// The apps that stand beside each other, as on the page. The others are behind "More".
const FIRST: [&str; 6] = ["drive", "calendar", "chat", "mail", "todos", "contacts"];
/// The least width of a field in the panel, and what is between two.
const FIELD: f32 = 195.;
const BETWEEN: f32 = 16.;
/// The least width of a menu, and what stands over that of the types in a window of any width.
const MENU: f32 = 196.;
const OVER_MENU: f32 = 300.;

/// The two fields for days of one's own.
pub(super) struct Days {
    from: Entity<DatePickerState>,
    through: Entity<DatePickerState>,
    _heard: [Subscription; 2],
}
impl Days {
    fn read(&self, cx: &App) -> (Option<Date>, Option<Date>) {
        let day = |field: &Entity<DatePickerState>| field.read(cx).date().start();
        (day(&self.from), day(&self.through))
    }
}

/// What a kind of resource is called.
pub(super) fn named(kind: &str, cx: &App) -> SharedString {
    let passage = Passage {
        resource: Resource {
            kind: kind.to_owned(),
            ..Default::default()
        },
        ..Default::default()
    };
    passage.source(cx)
}
fn date_name(date: &str, cx: &App) -> SharedString {
    cx.text(&format!("knowledge.date.{date}"))
}
fn place_name(place: &str, cx: &App) -> SharedString {
    cx.text(match place {
        "my-files" => "knowledge.search.myFiles",
        "shared-with-me" => "knowledge.search.sharedWithMe",
        _ => "knowledge.search.sharedDrives",
    })
}

/// A chip under the tabs. One that is set has the palette's color, also under the pointer.
fn chip(id: impl Into<SharedString>, on: bool, cx: &App) -> Button {
    let paint = cx.paint();
    let chip = base_button(id.into())
        .h(px(30.))
        .px(px(10.))
        .max_w_full()
        .text_size(px(14.))
        .font_weight(ows_ui::MEDIUM);
    if !on {
        return chip;
    }
    let look = ButtonCustomVariant::new(cx)
        .color(paint.primary)
        .foreground(paint.on_primary)
        .hover(paint.primary)
        .active(paint.primary);
    // Of a color of one's own the components draw a fifth, and no line.
    chip.custom(look)
        .bg(paint.primary)
        .border_1()
        .border_color(paint.primary)
}
/// What stands in a chip: its sign, its words, and what a press opens or takes away.
fn inside(sign: Option<AnyElement>, words: SharedString, after: Option<&str>) -> gpui::Div {
    row()
        .min_w_0()
        .gap(px(6.))
        .children(sign)
        .child(div().min_w_0().child(cut::cut(words)))
        .children(after.map(|icon| symbol(icon).size(px(16.)).flex_none()))
}
fn sign(icon: &str, size: f32) -> AnyElement {
    symbol(icon).size(px(size)).flex_none().into_any_element()
}

/// One of several in a menu, with its mark before its words. `None` where none of them is chosen, so that nothing keeps
/// room for a check.
fn marked_choice(
    name: String,
    label: SharedString,
    mark: impl Fn(&App) -> AnyElement + 'static,
    on: Option<bool>,
) -> PopupMenuItem {
    let shown = label.clone();
    PopupMenuItem::element(move |_, cx| {
        menu_line()
            .child(mark(cx))
            .says(shown.clone())
            .named(name.clone())
    })
    .accessibility_label(label)
    .map(|entry| match on {
        Some(on) => entry.icon(check(on)).checked(on),
        None => entry,
    })
}

/// A field of the panel under its name.
fn labelled(label: SharedString, field: impl IntoElement) -> AnyElement {
    column()
        .min_w_0()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(ows_ui::MEDIUM)
                .says(label),
        )
        .child(field)
        .into_any_element()
}

impl Search {
    /// Shows fields for days of one's own where they are asked for, with the days that hold.
    pub(super) fn keep_days(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filters.date != "custom" {
            self.days = None;
            return;
        }
        let days = (self.filters.from, self.filters.through);
        if self.days.as_ref().is_some_and(|held| held.read(cx) == days) {
            return;
        }
        let (from, through) = (
            date_field(days.0, window, cx),
            date_field(days.1, window, cx),
        );
        let hear = |field: &Entity<DatePickerState>, cx: &mut Context<Self>| {
            cx.subscribe_in(field, window, |this, _, _, window, cx| {
                if let Some((from, through)) = this.days.as_ref().map(|days| days.read(cx)) {
                    this.change([Change::Days(from, through)], window, cx);
                }
            })
        };
        self.days = Some(Days {
            _heard: [hear(&from, cx), hear(&through, cx)],
            from,
            through,
        });
    }

    pub(super) fn draw_sources(&self, cx: &mut Context<Self>) -> AnyElement {
        let (paint, chosen) = (cx.paint(), self.filters.source.as_str());
        let (tight, close) = (self.wide <= TIGHT, self.wide <= CLOSE);
        let (side, gap) = if close { (8., 5.) } else { (14., 8.) };
        let (side, size) = if tight { (7., 13.) } else { (side, 14.) };
        // What a tab holds: with little room the marks go first.
        let held = move |mark: Option<AnyElement>, words: SharedString, more: bool| {
            row()
                .gap(px(gap))
                .text_size(px(size))
                .font_weight(ows_ui::MEDIUM)
                .children(mark.filter(|_| !tight))
                .says(words)
                .children(more.then(|| sign("keyboard_arrow_down", 16.)))
        };
        let tab = move |id: String, on: bool, words: SharedString, cx: &App| {
            let paint = cx.paint();
            let ink = if on {
                paint.primary
            } else {
                paint.on_surface_variant
            };
            let look = ButtonCustomVariant::new(cx)
                .color(gpui::transparent_black())
                .foreground(ink)
                .hover(paint.state_hover)
                .active(paint.state_hover);
            base_button(SharedString::from(id))
                .custom(look)
                .h(px(44.))
                .px(px(side))
                .rounded_t(px(8.))
                .rounded_b(px(0.))
                .accessibility_label(words)
                .toggled(on)
        };
        // The line under the chosen one lies on that of the whole row.
        let stand = move |tab: AnyElement, on: bool, name: String| {
            let line = div()
                .absolute()
                .bottom_0()
                .starts_at(px(12.))
                .ends_at(px(12.))
                .h(px(3.))
                .rounded_t(px(4.))
                .bg(paint.primary);
            div()
                .relative()
                .flex_none()
                .when(tight, |tab| tab.flex_grow_1())
                .child(tab)
                .children(on.then_some(line))
                .named(name)
        };
        let one = |kind: &str, mark: AnyElement, words: SharedString, cx: &mut Context<Self>| {
            let name = format!("source {}", if kind.is_empty() { "all" } else { kind });
            let (on, kind) = (chosen == kind, kind.to_owned());
            let tab = tab(name.clone(), on, words.clone(), cx)
                .child(held(Some(mark), words, false))
                .on_click(cx.listener(move |this, _, window, cx| {
                    // The chosen one again takes the choice back.
                    let kind = if on { String::new() } else { kind.clone() };
                    this.change([Change::Source(kind)], window, cx);
                }));
            stand(tab.into_any_element(), on, name)
        };
        let all = cx.text("knowledge.search.allSources");
        let mut tabs = vec![one("", sign("grid_view", 18.), all, cx)];
        for first in FIRST {
            for (kind, module) in self.sources.iter().filter(|(_, module)| module == first) {
                tabs.push(one(kind, app_mark(module, 18., cx), named(kind, cx), cx));
            }
        }
        let others = self.sources.iter();
        let others = others.filter(|(_, module)| !FIRST.contains(&module.as_str()));
        let others: Vec<_> = others.cloned().collect();
        if !others.is_empty() {
            let shown = others.iter().find(|(kind, _)| kind == chosen);
            let on = shown.is_some();
            let words = shown.map(|(kind, _)| named(kind, cx));
            let words = words.unwrap_or_else(|| cx.text("knowledge.search.moreApps"));
            let mark = shown.map(|(_, module)| app_mark(module, 18., cx));
            let (view, chosen) = (cx.entity(), chosen.to_owned());
            let more = tab("more-apps".into(), on, words.clone(), cx)
                .child(held(mark, words, true))
                .dropdown_menu(move |menu, _, cx| {
                    let menu = menu.min_w(px(MENU));
                    others.iter().fold(menu, |menu, (kind, module)| {
                        let (view, kind, module) = (view.clone(), kind.clone(), module.clone());
                        let mark = move |cx: &App| app_mark(&module, 18., cx);
                        let name = format!("source {kind}");
                        let on = on.then(|| kind == chosen);
                        menu.item(marked_choice(name, named(&kind, cx), mark, on).on_click(
                            move |_, window, cx| {
                                let change = Change::Source(kind.clone());
                                view.update(cx, |this, cx| this.change([change], window, cx));
                            },
                        ))
                    })
                });
            tabs.push(stand(more.into_any_element(), on, "more-apps".into()));
        }
        div()
            .id("apps")
            .role(Role::Group)
            .aria_label(cx.text("knowledge.search.appFilters"))
            .mt(px(12.))
            .along()
            .flex_none()
            .gap(px(if tight { 0. } else { 4. }))
            .in_order()
            .overflow_x_scroll()
            .border_b_1()
            .border_color(paint.outline_variant)
            .children(tabs)
            .into_any_element()
    }

    fn draw_types(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (view, chosen) = (cx.entity(), self.filters.kind.clone());
        let is_set = !chosen.is_empty();
        let (mark, words) = match is_set {
            true => (kind::mark_of(&chosen, 18., cx), kind::plural(&chosen, cx)),
            false => (
                sign("picture_as_pdf", 18.),
                cx.text("knowledge.search.fileType"),
            ),
        };
        let button = chip("type", is_set, cx)
            .accessibility_label(words.clone())
            .child(inside(Some(mark), words, Some("keyboard_arrow_down")))
            .dropdown_menu(move |menu, window, cx| {
                let room = f32::from(window.viewport_size().height) - OVER_MENU;
                let menu = menu.min_w(px(MENU)).max_h(px(room.max(200.)));
                let menu = menu.scrollable(true);
                let pick = |kind: &str| {
                    let (view, kind) = (view.clone(), kind.to_owned());
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        let change = Change::Kind(kind.clone());
                        view.update(cx, |this, cx| this.change([change], window, cx));
                    }
                };
                let any = cx.text("knowledge.search.anyType");
                let menu = menu.item(menu_choice("type any", any, !is_set).on_click(pick("")));
                kind::types(cx).into_iter().fold(menu, |menu, kind| {
                    let mark = move |cx: &App| kind::mark_of(kind, 20., cx);
                    let (name, on) = (format!("type {kind}"), Some(kind == chosen));
                    menu.item(
                        marked_choice(name, kind::plural(kind, cx), mark, on).on_click(pick(kind)),
                    )
                })
            });
        div().relative().min_w_0().child(button).named("type")
    }

    fn draw_dates(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (view, chosen) = (cx.entity(), self.filters.date.clone());
        let words = date_name(&chosen, cx);
        let button = chip("date", chosen != "any", cx)
            .accessibility_label(words.clone())
            .child(inside(
                Some(sign("calendar_month", 18.)),
                words,
                Some("keyboard_arrow_down"),
            ))
            .dropdown_menu(move |menu, _, cx| {
                DATES.iter().fold(menu.min_w(px(MENU)), |menu, date| {
                    let view = view.clone();
                    let choice = menu_choice(
                        format!("choose {date}"),
                        date_name(date, cx),
                        *date == chosen,
                    );
                    menu.item(choice.on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| {
                            // The days themselves are chosen in the panel.
                            this.advanced |= *date == "custom";
                            this.change([Change::Date((*date).to_owned())], window, cx);
                            cx.notify();
                        });
                    }))
                })
            });
        div().relative().child(button).named("date")
    }

    pub(super) fn draw_chips(&self, cx: &mut Context<Self>) -> AnyElement {
        let drive = self.is_in_drive();
        let names_only = self.filters.names_only;
        let words = cx.text("knowledge.search.titleOnly");
        let names = drive.then(|| {
            chip("names-only", names_only, cx)
                .toggled(names_only)
                .accessibility_label(words.clone())
                .child(inside(names_only.then(|| sign("check", 16.)), words, None))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.change([Change::NamesOnly(!names_only)], window, cx);
                }))
                .named("names-only")
        });
        let words = cx.text("knowledge.search.advanced");
        let more = chip("more-filters", self.advanced, cx)
            .track_focus(&self.toggle)
            .aria_expanded(self.advanced)
            .accessibility_label(words.clone())
            .child(inside(Some(sign("tune", 18.)), words, None))
            .on_click(cx.listener(|this, _, _, cx| {
                this.advanced = !this.advanced;
                cx.notify();
            }))
            .named("more-filters");
        let clear = self.filters.are_set().then(|| {
            bare(button("clear-filters"), cx)
                .px(px(12.))
                .label(cx.text("knowledge.search.clearFilters"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.set(Filters::default(), window, cx);
                }))
                .named("clear-filters")
        });
        row()
            .id("chips")
            .role(Role::Group)
            .aria_label(cx.text("knowledge.search.filters"))
            .mt(px(12.))
            .flex_wrap()
            .gap(px(8.))
            .children(drive.then(|| self.draw_types(cx)))
            .child(self.draw_dates(cx))
            .children(names)
            .child(more)
            .children(clear)
            .into_any_element()
    }

    /// The filters that are set and have no chip of their own above, each to be taken away.
    pub(super) fn draw_set(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let filters = &self.filters;
        let mut set: Vec<(&str, SharedString, Vec<Change>)> = vec![];
        if !filters.person.is_empty() {
            let person = self.person.read(cx).chosen().first();
            let name = person.map_or(&filters.person, |person| &person.name);
            let without = Change::Person(String::new());
            set.push(("person", name.clone().into(), vec![without]));
        }
        if !filters.field.is_empty() {
            let name = cx.text(&format!("knowledge.search.fields.{}", filters.field));
            set.push(("field", name, vec![Change::Field(String::new())]));
        }
        if !filters.owner.is_empty() {
            let owners = self.owners(cx);
            let owner = owners.into_iter().find(|(id, _)| *id == filters.owner);
            let without = Change::Owner(String::new());
            set.extend(owner.map(|(_, name)| ("owner", name, vec![without])));
        }
        if !filters.location.is_empty() {
            let without = Change::Location(String::new());
            set.push(("location", place_name(&filters.location, cx), vec![without]));
        }
        if filters.starred {
            let name = cx.text("knowledge.search.starred");
            set.push(("starred", name, vec![Change::Starred(false)]));
        }
        // Without its last day a span of one's own is none.
        let rest = |from: Option<Date>, through: Option<Date>| {
            let none = (from.is_none() && through.is_none()).then(|| Change::Date("any".into()));
            std::iter::once(Change::Days(from, through)).chain(none)
        };
        let said =
            |id: &str, day: Date| cx.text_with(id, &[("date", cx.clock().dated(day).into())]);
        if let Some(day) = filters.from {
            let name = said("knowledge.search.after", day);
            set.push(("from", name, rest(None, filters.through).collect()));
        }
        if let Some(day) = filters.through {
            let name = said("knowledge.search.through", day);
            set.push(("through", name, rest(filters.from, None).collect()));
        }
        let chips = set.into_iter().map(|(key, label, changes)| {
            let name = format!("without {key}");
            let says = cx.text_with(
                "knowledge.search.remove",
                &[("label", label.clone().into())],
            );
            chip(name.clone(), true, cx)
                .accessibility_label(says)
                .child(inside(None, label, Some("close")))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.change(changes.clone(), window, cx);
                }))
                .named(name)
        });
        let chips: Vec<_> = chips.collect();
        (!chips.is_empty()).then(|| {
            row()
                .mt(px(12.))
                .flex_wrap()
                .gap(px(8.))
                .children(chips)
                .into_any_element()
        })
    }

    /// Whose files can be asked for, beside everyone's.
    fn owners(&self, cx: &App) -> Vec<(String, SharedString)> {
        let own = [
            ("me", "knowledge.search.owner.me"),
            ("-me", "knowledge.search.owner.others"),
        ];
        let own = own.map(|(id, text)| (id.to_owned(), cx.text(text)));
        let others = self.files.iter().flat_map(|files| files.owners());
        own.into_iter()
            .chain(others.map(|(id, name)| (id, name.into())))
            .collect()
    }

    /// A choice of the panel that changes one filter.
    fn choice(
        &self,
        (id, label): (&'static str, &str),
        value: &str,
        choices: Vec<(String, SharedString)>,
        change: fn(String) -> Change,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let value = value.to_owned();
        let choose = move |to: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.change([change(to)], window, cx));
        };
        labelled(cx.text(label), choice_field(id, &value, choices, choose))
    }

    pub(super) fn draw_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let (paint, filters) = (cx.paint(), &self.filters);
        let of = |any: &str, ids: &[&str], name: &dyn Fn(&str) -> SharedString| {
            let any = (String::new(), cx.text(any));
            let ids = ids.iter().map(|id| ((*id).to_owned(), name(id)));
            std::iter::once(any).chain(ids).collect::<Vec<_>>()
        };
        let sources: Vec<_> = self.sources.iter().map(|(kind, _)| kind.as_str()).collect();
        let sources = of("knowledge.search.allSources", &sources, &|kind| {
            named(kind, cx)
        });
        let parts = of("knowledge.search.all", &FIELDS, &|part| {
            cx.text(&format!("knowledge.search.fields.{part}"))
        });
        let dates = DATES.map(|date| (date.to_owned(), date_name(date, cx)));
        let kinds = of("knowledge.search.anyType", &kind::types(cx), &|kind| {
            kind::plural(kind, cx)
        });
        let places = of("knowledge.search.anywhere", &LOCATIONS, &|place| {
            place_name(place, cx)
        });
        let mut owners = of("knowledge.search.owner.anyone", &[], &|_| "".into());
        owners.extend(self.owners(cx));

        let names_only = filters.asks_names_only();
        let person = match names_only {
            true => input(&self.nobody, cx).off(true, cx).into_any_element(),
            false => self.person.clone().into_any_element(),
        };
        let person = div().relative().child(person).named("person");
        let part = match names_only {
            true => labelled(
                cx.text("knowledge.search.field"),
                closed_choice("field", cx.text("knowledge.search.all"), cx),
            ),
            false => self.choice(
                ("field", "knowledge.search.field"),
                &filters.field,
                parts,
                Change::Field,
                cx,
            ),
        };
        let mut fields = vec![
            self.choice(
                ("source-type", "knowledge.search.sourceType"),
                &filters.source,
                sources,
                Change::Source,
                cx,
            ),
            labelled(cx.text("knowledge.search.person"), person),
            part,
            self.choice(
                ("dates", "knowledge.search.dateFilters"),
                &filters.date,
                dates.into(),
                Change::Date,
                cx,
            ),
        ];
        if let Some(days) = &self.days {
            let day = |text: &str, field: &Entity<DatePickerState>, name: &str| {
                let words = cx.text(text);
                let day = Day::new(field)
                    .cleanable(true)
                    .placeholder(cx.text("knowledge.search.chooseDate"))
                    .accessibility_label(words.clone());
                labelled(words, div().relative().child(day).named(name))
            };
            fields.push(day("knowledge.search.from", &days.from, "from"));
            fields.push(day("knowledge.search.to", &days.through, "through"));
        }
        if self.is_in_drive() {
            fields.push(self.choice(
                ("file-type", "knowledge.search.fileType"),
                &filters.kind,
                kinds,
                Change::Kind,
                cx,
            ));
            fields.push(self.choice(
                ("owner", "knowledge.search.owner"),
                &filters.owner,
                owners,
                Change::Owner,
                cx,
            ));
            fields.push(self.choice(
                ("location", "knowledge.search.location"),
                &filters.location,
                places,
                Change::Location,
                cx,
            ));
            fields.push(self.draw_star(cx));
        }
        let run = button("run-filters")
            .primary()
            .px(px(16.))
            .label(cx.text("knowledge.search.run"))
            .on_click(cx.listener(|this, _, window, cx| this.enter(window, cx)));
        let reset = bare(button("reset"), cx)
            .px(px(12.))
            .label(cx.text("knowledge.search.reset"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.set(Filters::default(), window, cx);
            }));
        let side = if self.wide <= TIGHT { 12. } else { 16. };
        // As many beside each other as have room.
        let beside = (self.wide - 2. * side - 2. + BETWEEN) / (FIELD + BETWEEN);
        column()
            .id("filters")
            .relative()
            .mt(px(12.))
            .p(px(side))
            .gap(px(14.))
            .rounded(px(16.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.advanced = false;
                    this.toggle.focus(window, cx);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .grid()
                    .grid_cols(beside.max(1.) as u16)
                    .items_end()
                    .gap_x(px(BETWEEN))
                    .gap_y(px(14.))
                    .children(fields),
            )
            .child(
                row()
                    .justify_to_end()
                    .gap(px(12.))
                    .child(reset.named("reset"))
                    .child(run.named("run-filters")),
            )
            .named("filters")
            .into_any_element()
    }

    fn draw_star(&self, cx: &mut Context<Self>) -> AnyElement {
        let words = cx.text("knowledge.search.starred");
        let tick = Checkbox::new("starred")
            .checked(self.filters.starred)
            .accessibility_label(words.clone())
            .on_click(cx.listener(|this, on: &bool, window, cx| {
                this.change([Change::Starred(*on)], window, cx);
            }))
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(16.))
                    .line_height(px(20.))
                    .child(sign("star", 18.))
                    .says(words),
            );
        row()
            .h(px(40.))
            .child(div().relative().child(tick).named("starred"))
            .into_any_element()
    }
}

/// A choice that is not to be made now, as `choice_field` looks.
fn closed_choice(id: &'static str, label: SharedString, cx: &App) -> impl IntoElement {
    let paint = cx.paint();
    let field = button(id)
        .w_full()
        .font_weight(FontWeight::NORMAL)
        .ps(px(12.))
        .pe(px(10.))
        .accessibility_label(label.clone())
        .disabled(true)
        .bg(paint.surface_container)
        .border_color(paint.line())
        .text_color(paint.on_surface_variant)
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().child(cut::cut(label)))
                .child(sign("arrow_drop_down", 16.)),
        );
    div().relative().child(field).named(id)
}
