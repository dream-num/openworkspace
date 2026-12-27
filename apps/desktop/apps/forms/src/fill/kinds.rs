//! The answer to each kind of question, as it is asked for. What is pressed is reached with Tab, and the arrows go
//! through the choices of one question.

use super::{Control, Fill, control};
use crate::{
    engine,
    model::{Asked, Choice, Question, Sort, Theme},
    said,
    soft::{choice, soft},
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, KeyDownEvent, Role, SharedString, Stateful, Window,
    div, prelude::*, px, relative,
};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Words,
    cut::cut,
    kind,
    money::money,
    parts::{
        Pressed, Worded, area, button, column, glyph, input, row, small_button, symbol,
        tiny_icon_button,
    },
    pick::Day,
};
use serde_json::Value;

/// The least room of a table of rows with the button at its end, and of each of its columns.
const END: f32 = 30.;
const TEXT: f32 = 92.;
const NUMBER: f32 = 64.;
const AMOUNT: f32 = 76.;
/// How large a mark is that says whether something is chosen.
const MARK: f32 = 18.;
/// The least room of a column of a grid, and of its rows' names.
const COLUMN: f32 = 72.;
const NAMES: f32 = 110.;

/// A short word on a ground of its own, such as a currency.
pub(super) fn badge(words: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .flex_none()
        .px(px(9.))
        .py(px(3.))
        .rounded_full()
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .text_size(px(11.))
        .font_weight(ows_ui::MEDIUM)
        .child(words.into())
}

/// The mark before a choice, the workspace's own as on the page and not in the form's color: round where only one can be.
fn mark(on: bool, round: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let mark = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MARK))
        .map(|mark| match on {
            true => mark.border_2().border_color(paint.primary),
            false => mark.border_1().border_color(paint.outline),
        });
    match (round, on) {
        (true, true) => mark
            .rounded_full()
            .child(div().size(px(9.)).rounded_full().bg(paint.primary)),
        (true, false) => mark.rounded_full(),
        (false, true) => mark
            .rounded(px(4.))
            .bg(paint.primary)
            .child(symbol("check").size(px(14.)).text_color(paint.on_primary)),
        (false, false) => mark.rounded(px(4.)),
    }
}

/// What can be chosen among others.
struct Offer {
    /// The name of its focus, which is its id as well.
    name: String,
    label: SharedString,
    on: bool,
    /// Only one of them can be chosen.
    one: bool,
    /// Tab stops here. Of those only one of which can be chosen, it stops at one.
    stops: bool,
}

/// What a drop-down holds.
#[derive(Clone, PartialEq)]
enum Held {
    Nothing,
    Label(String),
    Own,
}

impl Fill {
    fn offer(&self, offer: &Offer, cx: &App) -> Stateful<Div> {
        let focus = self.focus_of(&offer.name, cx);
        let focus = focus.tab_index(0).tab_stop(offer.stops);
        div()
            .id(SharedString::from(offer.name.clone()))
            .role(if offer.one {
                Role::RadioButton
            } else {
                Role::CheckBox
            })
            .aria_label(offer.label.clone())
            .aria_toggled(offer.on.into())
            .pressed(cx.paint().focus_ring)
            .track_focus(&focus)
            .rounded(px(4.))
    }
    /// The arrows go from one of several to the next, and choose it.
    fn arrows(
        &self,
        names: Vec<String>,
        act: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let step = match event.keystroke.key.as_str() {
                "down" | "right" => 1,
                "up" | "left" => -1,
                _ => return,
            };
            let focused = |name: &String| this.focus_of(name, cx).is_focused(window);
            let Some(at) = names.iter().position(focused) else {
                return;
            };
            let next = (at as isize + step).rem_euclid(names.len() as isize) as usize;
            this.focus_of(&names[next], cx).focus(window, cx);
            act(this, next, window, cx);
            cx.stop_propagation();
        })
    }

    pub(super) fn draw_answer(
        &self,
        question: &Question,
        form: &Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = format!("answer {}", question.title);
        let control = self.controls.get(&question.id);
        let place = |field: AnyElement| div().relative().w_full().child(field);
        match (&question.sort, control) {
            (Sort::MultipleChoice | Sort::Checkboxes, _) => {
                self.draw_choices(question, form, window, cx)
            }
            (Sort::Dropdown, _) => self.draw_list(question, form, cx),
            (Sort::LinearScale, _) => self.draw_scale(question, &form.theme, cx),
            (Sort::Rating, _) => self.draw_rating(question, &form.theme, cx),
            (Sort::MultipleChoiceGrid | Sort::CheckboxGrid, _) => self.draw_grid(question, cx),
            (Sort::FileUpload, _) => self.draw_files(question, cx),
            (Sort::Department, _) if !self.departments.is_empty() => {
                self.draw_departments(question, cx)
            }
            (sort, Some(Control::Line(state))) => {
                let field = soft(input(state, cx), cx).aria_label(question.title.clone());
                let field = place(field.into_any_element());
                match sort {
                    Sort::Currency => {
                        let code = question.currency_code.as_deref();
                        let code = code.filter(|code| !code.is_empty());
                        let code = code.unwrap_or(engine::CURRENCY).to_owned();
                        row()
                            .gap(px(10.))
                            .child(field.max_w(px(200.)).named(name))
                            .child(badge(code, cx))
                            .into_any_element()
                    }
                    Sort::Time => field.max_w(px(180.)).named(name).into_any_element(),
                    _ => field.named(name).into_any_element(),
                }
            }
            (_, Some(Control::Text(state))) => {
                let field = soft(area(state, cx), cx).aria_label(question.title.clone());
                let field = place(field.into_any_element()).named(name);
                // The page's stands on a line of text, which goes on below it.
                div().w_full().pb(px(4.)).child(field).into_any_element()
            }
            (_, Some(Control::Day(day, time))) => {
                let day = Day::new(day)
                    .cleanable(true)
                    .placeholder(cx.text("forms.builder.datePreview"))
                    .accessibility_label(question.title.clone());
                let day = place(day.into_any_element()).max_w(px(220.)).named(name);
                let time = time.as_ref().map(|time| {
                    let label = cx.text("forms.builder.timePreview");
                    let field = soft(input(time, cx), cx).aria_label(label);
                    place(field.into_any_element())
                        .max_w(px(110.))
                        .named(format!("time {}", question.title))
                });
                let both = row().flex_wrap().gap(px(8.));
                both.child(day).children(time).into_any_element()
            }
            (_, Some(Control::Who(people))) => place(people.clone().into_any_element())
                .named(name)
                .into_any_element(),
            (_, Some(Control::Rows(rows))) => self.draw_rows(question, rows, cx),
            _ => div().into_any_element(),
        }
    }

    // -------------------------------------------------------------------------------------------- choices

    /// The words of one's own, beside the choice they belong to.
    fn draw_own(&self, question: &Question, cx: &mut Context<Self>) -> Option<Div> {
        let Some(Control::Line(state)) = self.controls.get(&question.id) else {
            return None;
        };
        let of = question.clone();
        // A click into the words is meant for the choice as well. Tab only passes through.
        let chooses = cx.listener(move |this, _, window, cx| {
            if !this.takes_other(&of) {
                this.choose_other(&of, true, window, cx);
            }
        });
        let label = cx.text("forms.runner.otherOption");
        Some(
            div()
                .relative()
                .flex_1()
                .min_w(px(140.))
                .on_mouse_down(gpui::MouseButton::Left, chooses)
                .child(soft(input(state, cx), cx).aria_label(label))
                .named(format!("other {}", question.title)),
        )
    }
    fn draw_choices(
        &self,
        question: &Question,
        form: &Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let one = question.sort == Sort::MultipleChoice;
        let options: Vec<Choice> = engine::choices(&form.id, question, self.seed)
            .into_iter()
            .cloned()
            .collect();
        let own = question.allow_other == Some(true);
        let other = own && self.takes_other(question);
        let answered = self.answers.get(&question.id).and_then(Value::as_str);
        let ticked = self.ticked(question);
        let is_on = |option: &Choice| match one {
            true => !other && answered == Some(option.label.as_str()),
            false => ticked.contains(&option.label),
        };
        let chosen = options.iter().position(is_on);
        let chosen = chosen.or(other.then_some(options.len())).unwrap_or(0);
        let mut names: Vec<_> = (0..options.len())
            .map(|at| format!("{} choice {at}", question.id))
            .collect();
        if own {
            names.push(format!("{} choice other", question.id));
        }

        let mut lines: Vec<AnyElement> = vec![];
        for (at, option) in options.iter().enumerate() {
            let offer = Offer {
                name: names[at].clone(),
                label: option.label.clone().into(),
                on: is_on(option),
                one,
                stops: !one || at == chosen,
            };
            let picture = option.image.as_ref();
            let picture = picture.and_then(|picture| said::picture(picture, None, window, cx));
            let (of, label) = (question.clone(), option.label.clone());
            let line = self
                .offer(&offer, cx)
                .relative()
                .flex()
                .items_center()
                .gap(px(10.))
                .max_w_full()
                // Room for the ring of the focus, without moving the mark.
                .px(px(4.))
                .ml(px(-4.))
                .child(mark(offer.on, one, cx))
                .child(
                    column()
                        .min_w_0()
                        .gap(px(6.))
                        .child(option.label.clone())
                        .children(picture),
                )
                .on_click(cx.listener(move |this, _, _, cx| match one {
                    true => this.choose(&of.id, &label, cx),
                    false => this.tick(&of, &label, cx),
                }))
                .named(format!("{}: {}", question.title, option.label));
            lines.push(row().child(line).into_any_element());
        }
        if own {
            let words = cx.text("forms.runner.otherOption");
            let offer = Offer {
                name: format!("{} choice other", question.id),
                label: words.clone(),
                on: other,
                one,
                stops: !one || chosen == options.len(),
            };
            let of = question.clone();
            let line = self
                .offer(&offer, cx)
                .relative()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(4.))
                .mx(px(-4.))
                .child(mark(other, one, cx))
                .child(words)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_other(&of, one || !other, window, cx);
                }))
                .named(format!("{}: other", question.title));
            let line = row().flex_wrap().gap(px(8.)).child(line);
            lines.push(
                line.children(self.draw_own(question, cx))
                    .into_any_element(),
            );
        }

        let of = question.clone();
        let act = move |this: &mut Self, at: usize, window: &mut Window, cx: &mut Context<Self>| {
            match options.get(at) {
                _ if !one => {}
                Some(option) => this.choose(&of.id, &option.label, cx),
                None => this.choose_other(&of, true, window, cx),
            }
        };
        column()
            .id(SharedString::from(format!("{} choices", question.id)))
            .role(if one { Role::RadioGroup } else { Role::Group })
            .aria_label(question.title.clone())
            .gap(px(10.))
            .on_key_down(self.arrows(names, act, cx))
            .children(lines)
            .into_any_element()
    }
    fn draw_list(&self, question: &Question, form: &Asked, cx: &mut Context<Self>) -> AnyElement {
        let other = question.allow_other == Some(true) && self.takes_other(question);
        let answered = self.answers.get(&question.id).and_then(Value::as_str);
        let held = match answered {
            _ if other => Held::Own,
            Some(label) if !label.is_empty() => Held::Label(label.to_owned()),
            _ => Held::Nothing,
        };
        let mut choices = vec![(Held::Nothing, cx.text("forms.runner.chooseOption"))];
        let options = engine::choices(&form.id, question, self.seed);
        choices.extend(options.into_iter().map(|option| {
            let label = option.label.clone();
            (Held::Label(label.clone()), label.into())
        }));
        if question.allow_other == Some(true) {
            choices.push((Held::Own, cx.text("forms.runner.otherOption")));
        }
        let (this, of) = (cx.entity(), question.clone());
        let list = choice(
            format!("answer {}", question.title),
            &held,
            choices,
            cx,
            move |held, window, cx| {
                this.update(cx, |this, cx| match held {
                    Held::Nothing => {
                        this.others.remove(&of.id);
                        this.set(&of.id, Value::Null, cx);
                        cx.notify();
                    }
                    Held::Label(label) => this.choose(&of.id, &label, cx),
                    Held::Own => this.choose_other(&of, true, window, cx),
                });
            },
        );
        let own = other.then(|| self.draw_own(question, cx)).flatten();
        let own = own.map(|own| row().child(own));
        column()
            .gap(px(8.))
            .child(list)
            .children(own)
            .into_any_element()
    }
    fn draw_departments(&self, question: &Question, cx: &mut Context<Self>) -> AnyElement {
        let answered = self.answers.get(&question.id).and_then(Value::as_str);
        let answered = answered.unwrap_or_default().to_owned();
        let mut choices = vec![(String::new(), cx.text("forms.runner.selectDepartment"))];
        choices.extend(self.departments.iter().cloned());
        let (this, id) = (cx.entity(), question.id.clone());
        let list = choice(
            format!("answer {}", question.title),
            &answered,
            choices,
            cx,
            move |chosen, _, cx| this.update(cx, |this, cx| this.set(&id, chosen.into(), cx)),
        );
        list.into_any_element()
    }

    // -------------------------------------------------------------------------------------------- numbers

    fn draw_scale(&self, question: &Question, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let accent = said::accent(theme);
        let least = question.scale_min.unwrap_or(1);
        let most = question.scale_max.unwrap_or(5).max(least);
        let answered = self.answers.get(&question.id).and_then(Value::as_i64);
        let steps: Vec<i32> = (least..=most).collect();
        let name = |step: &i32| format!("{} step {step}", question.id);
        let names = steps.iter().map(name).collect();
        let quiet = |words: &Option<String>| {
            let words = words.clone().filter(|words| !words.is_empty());
            words.map(|words| div().text_color(paint.on_surface_variant).child(words))
        };
        let buttons: Vec<_> = steps
            .iter()
            .map(|step| {
                let step = *step;
                let on = answered == Some(step.into());
                let offer = Offer {
                    name: name(&step),
                    label: step.to_string().into(),
                    on,
                    one: true,
                    stops: on || (answered.is_none() && step == least),
                };
                let id = question.id.clone();
                self.offer(&offer, cx)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(38.))
                    .rounded_full()
                    .border_1()
                    .font_weight(ows_ui::MEDIUM)
                    .map(|button| match on {
                        true => button
                            .border_color(accent)
                            .bg(accent)
                            .text_color(said::ink_on(accent)),
                        false => button
                            .border_color(paint.outline_variant)
                            .bg(paint.surface)
                            .hover(|button| button.border_color(accent)),
                    })
                    .child(step.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| this.set(&id, step.into(), cx)))
                    .named(format!("{}: {step}", question.title))
            })
            .collect();
        let id = question.id.clone();
        let act = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
            this.set(&id, steps[at].into(), cx);
        };
        row()
            .id(SharedString::from(format!("{} scale", question.id)))
            .role(Role::RadioGroup)
            .aria_label(question.title.clone())
            .flex_wrap()
            .gap(px(10.))
            .on_key_down(self.arrows(names, act, cx))
            .children(quiet(&question.scale_min_label))
            .children(buttons)
            .children(quiet(&question.scale_max_label))
            .into_any_element()
    }
    fn draw_rating(
        &self,
        question: &Question,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let accent = said::accent(theme);
        let answered = self.answers.get(&question.id).and_then(Value::as_i64);
        let most = question.rating_max.unwrap_or(5);
        let shape = match question.rating_icon.as_deref() {
            Some("thumb") => "thumb_up",
            Some("heart") => "favorite",
            _ => "star",
        };
        let name = |given: u32| format!("{} given {given}", question.id);
        let names = (1..=most).map(name).collect();
        let each: Vec<_> = (1..=most)
            .map(|given| {
                let on = answered.is_some_and(|answered| answered >= i64::from(given));
                let is = answered == Some(given.into());
                let label = [("value", given.to_string().into())];
                let offer = Offer {
                    name: name(given),
                    label: cx.text_with("forms.runner.rateValue", &label),
                    on: is,
                    one: true,
                    stops: is || (answered.is_none() && given == 1),
                };
                let icon = if on {
                    symbol(&format!("{shape}-fill"))
                } else {
                    symbol(shape)
                };
                let id = question.id.clone();
                let button = self
                    .offer(&offer, cx)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(40.))
                    .rounded_full()
                    .hover(|button| button.bg(accent.opacity(0.12)))
                    .child(icon.size(px(24.)).text_color(if on {
                        paint.warning
                    } else {
                        paint.outline
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.set(&id, given.into(), cx)))
                    .named(format!("{}: {given}", question.title));
                column()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(paint.on_surface_variant)
                            .child(given.to_string()),
                    )
                    .child(button)
            })
            .collect();
        let id = question.id.clone();
        let act = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
            this.set(&id, (at + 1).into(), cx);
        };
        row()
            .id(SharedString::from(format!("{} rating", question.id)))
            .role(Role::RadioGroup)
            .aria_label(question.title.clone())
            .flex_wrap()
            .gap(px(8.))
            .on_key_down(self.arrows(names, act, cx))
            .children(each)
            .into_any_element()
    }

    // -------------------------------------------------------------------------------------------- tables

    fn draw_grid(&self, question: &Question, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let one = question.sort == Sort::MultipleChoiceGrid;
        let columns = question.grid_columns.clone().unwrap_or_default();
        let rows = question.grid_rows.clone().unwrap_or_default();
        let answered = self.answers.get(&question.id).and_then(Value::as_object);
        let line = || {
            row()
                .w_full()
                .border_b_1()
                .border_color(paint.divider_soft)
                .text_size(px(13.))
        };
        let cell = || {
            div()
                .flex()
                .flex_1()
                .flex_basis(px(COLUMN))
                .min_w(px(COLUMN))
                .justify_center()
                .text_center()
                .px(px(8.))
                .py(px(10.))
        };
        let named = || {
            div()
                .flex_1()
                .flex_basis(px(NAMES))
                .min_w(px(NAMES))
                .px(px(8.))
                .py(px(10.))
        };
        let head = line()
            .bg(paint.surface_container_low)
            .text_color(paint.on_surface_variant)
            .font_weight(ows_ui::MEDIUM)
            .child(named())
            .children(
                columns
                    .iter()
                    .map(|column| cell().child(column.label.clone())),
            );
        let drawn = rows.iter().enumerate().map(|(nth, of)| {
            let said = answered.and_then(|answered| answered.get(&of.label));
            let is_on = |label: &str| match said {
                Some(Value::String(one)) => one == label,
                Some(Value::Array(all)) => all.iter().any(|one| one == label),
                _ => false,
            };
            let chosen = columns.iter().position(|column| is_on(&column.label));
            let name = |at: usize| format!("{} row {nth} column {at}", question.id);
            let names: Vec<_> = (0..columns.len()).map(name).collect();
            let cells: Vec<_> = columns
                .iter()
                .enumerate()
                .map(|(at, column)| {
                    let offer = Offer {
                        name: names[at].clone(),
                        label: format!("{}: {}", of.label, column.label).into(),
                        on: is_on(&column.label),
                        one,
                        stops: !one || at == chosen.unwrap_or(0),
                    };
                    let (to, line, label) =
                        (question.clone(), of.label.clone(), column.label.clone());
                    let button = self
                        .offer(&offer, cx)
                        .relative()
                        .child(mark(offer.on, one, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.cross(&to, &line, &label, cx);
                        }))
                        .named(format!(
                            "{}: {}: {}",
                            question.title, of.label, column.label
                        ));
                    cell().child(button)
                })
                .collect();
            let (to, label, labels) = (question.clone(), of.label.clone(), columns.clone());
            let act = move |this: &mut Self, at: usize, _: &mut Window, cx: &mut Context<Self>| {
                if one {
                    this.cross(&to, &label, &labels[at].label, cx);
                }
            };
            line()
                .id(SharedString::from(format!("{} row {nth}", question.id)))
                .role(if one { Role::RadioGroup } else { Role::Group })
                .aria_label(of.label.clone())
                .items_center()
                .hover(|row| row.bg(paint.surface_container_low))
                .on_key_down(self.arrows(names, act, cx))
                .child(named().child(of.label.clone()))
                .children(cells)
        });
        let drawn: Vec<_> = drawn.collect();
        // With more columns than there is room for, the table moves sideways and its cells keep their room.
        let least = NAMES + COLUMN * columns.len() as f32;
        div()
            .id(SharedString::from(format!("{} grid", question.id)))
            .w_full()
            .overflow_x_scroll()
            .child(
                column()
                    .w_full()
                    .min_w(px(least))
                    .child(head)
                    .children(drawn),
            )
            .into_any_element()
    }

    fn draw_rows(
        &self,
        question: &Question,
        rows: &[control::Row],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let columns = control::columns(question);
        let (_, _, amount) = engine::sums(question);
        let answered = self.answers.get(&question.id).unwrap_or(&Value::Null);
        let currency = question.line_item_currency.as_deref();
        let currency = currency.filter(|code| !code.is_empty());
        // The page gives a text 44 parts of a hundred, a number 18 and the amount 14.
        let wide = |sort: &str| if sort == "text" { 44. } else { 18. };
        let whole: f32 = columns.iter().map(|column| wide(&column.sort)).sum::<f32>() + 14.;
        let least = |sort: &str| if sort == "text" { TEXT } else { NUMBER };
        let part = move |share: f32, least: f32| {
            div()
                .flex_1()
                .flex_basis(relative(share / whole))
                .min_w(px(least))
                .px(px(4.))
        };
        let line = || {
            row()
                .w_full()
                .px(px(4.))
                .border_b_1()
                .border_color(paint.divider_soft)
                .text_size(px(13.))
        };
        let head = line()
            .py(px(10.))
            .bg(paint.surface_container_low)
            .text_color(paint.on_surface_variant)
            .font_weight(ows_ui::MEDIUM)
            .children(columns.iter().map(|column| {
                part(wide(&column.sort), least(&column.sort)).child(column.label.clone())
            }))
            .child(
                part(14., AMOUNT)
                    .text_right()
                    .child(cx.text("forms.lineItems.amount")),
            )
            .child(div().w(px(END)).flex_none());
        let drawn = rows.iter().enumerate().map(|(at, of)| {
            let sum = answered["rows"][at][amount].as_f64().unwrap_or_default();
            let cells = columns.iter().zip(&of.cells).map(|(column, cell)| {
                let field = soft(input(cell, cx), cx).aria_label(column.label.clone());
                let field = div().relative().child(field.px(px(8.)));
                let name = format!("{} {}: {}", question.title, at + 1, column.label);
                part(wide(&column.sort), least(&column.sort)).child(field.named(name))
            });
            let cells: Vec<_> = cells.collect();
            let (id, row) = (question.id.clone(), of.id);
            let label = cx.text("forms.builder.removeGridRow");
            let remove = tiny_icon_button(("remove-row", of.id), "delete", label)
                .on_click(cx.listener(move |this, _, _, cx| this.remove_row(&id, row, cx)))
                .named(format!("{} {}: remove", question.title, at + 1));
            line()
                .py(px(6.))
                .children(cells)
                .child(
                    part(14., AMOUNT)
                        .text_right()
                        .truncate()
                        .child(money(sum, currency, cx)),
                )
                .child(div().relative().w(px(END)).flex_none().child(remove))
        });
        let drawn: Vec<_> = drawn.collect();
        let total = answered["total"].as_f64().unwrap_or_default();
        let given = [("total", money(total, currency, cx).into())];
        let id = question.id.clone();
        let add = soft(
            small_button(SharedString::from(format!("{} add", question.id))),
            cx,
        )
        .icon(glyph("add"))
        .worded(cx.text("forms.lineItems.addRow"))
        .on_click(cx.listener(move |this, _, window, cx| this.add_row(&id, window, cx)))
        .named(format!("{}: add", question.title));
        // Where there is less room, the table moves sideways, and what is written stays readable.
        let least: f32 = columns.iter().map(|column| least(&column.sort)).sum();
        let table = div()
            .id(SharedString::from(format!("{} table", question.id)))
            .w_full()
            .overflow_x_scroll()
            .child(
                column()
                    .w_full()
                    .min_w(px(least + AMOUNT + END + 8.))
                    .child(head)
                    .children(drawn),
            );
        column()
            .gap(px(10.))
            .child(table)
            .child(
                row()
                    .relative()
                    .justify_between()
                    .gap(px(10.))
                    .child(add)
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(cx.text_with("forms.lineItems.total", &given)),
                    ),
            )
            .into_any_element()
    }

    // -------------------------------------------------------------------------------------------- files

    fn draw_files(&self, question: &Question, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let rules = question.validation.clone().unwrap_or_default();
        let most = rules.max_files.unwrap_or(engine::FILES) as usize;
        let allowed = rules.allowed_extensions.as_deref();
        let kinds = engine::kinds(allowed);
        let types: Vec<String> = if kinds.is_empty() {
            let endings = engine::endings(allowed);
            endings.iter().map(|ending| format!(".{ending}")).collect()
        } else {
            let named = |kind: &&str| cx.text(&format!("forms.builder.uploadType.{kind}"));
            kinds.iter().map(|kind| named(kind).to_string()).collect()
        };
        let mut hints =
            vec![cx.text_with("forms.runner.uploadLimitFiles", &[("count", most.into())])];
        hints.extend(
            rules
                .max_file_size_mb
                .filter(|size| *size > 0.)
                .map(|size| {
                    let given = [("size", engine::said(size).into())];
                    cx.text_with("forms.runner.uploadLimitSize", &given)
                }),
        );
        if !types.is_empty() {
            let given = [("types", types.join(", ").into())];
            hints.push(cx.text_with("forms.runner.uploadLimitTypes", &given));
        }
        let files = self.files_of(&question.id);
        let going = self.going.get(&question.id);
        let words = match going {
            Some(_) => "forms.runner.uploading",
            None => "forms.runner.uploadFile",
        };
        let id = question.id.clone();
        let add = soft(
            button(SharedString::from(format!("{} upload", question.id))),
            cx,
        )
        .icon(glyph("upload"))
        .worded(cx.text(words))
        .disabled(going.is_some() || files.len() >= most)
        .on_click(cx.listener(move |this, _, window, cx| this.ask_files(id.clone(), window, cx)))
        .named(format!("answer {}", question.title));
        let line = |name: String, media: &str| {
            row()
                .relative()
                .gap(px(8.))
                .min_h(px(28.))
                .text_size(px(13.))
                .child(kind::mark(kind::of_media(media, &name), 18., cx))
                .child(div().min_w_0().truncate().child(cut(name)))
        };
        let there = files.iter().map(|file| {
            let name = file["fileName"].as_str().unwrap_or_default().to_owned();
            let upload = file["uploadId"].as_str().unwrap_or_default().to_owned();
            let media = file["mediaType"].as_str().unwrap_or_default();
            let id = question.id.clone();
            let button = SharedString::from(format!("remove {upload}"));
            let remove = tiny_icon_button(button, "delete", cx.text("ui.remove"))
                .on_click(cx.listener(move |this, _, _, cx| this.take_away(&id, &upload, cx)))
                .named(format!("remove {name}"));
            line(name.clone(), media)
                .child(div().relative().child(remove))
                .named(format!("file {name}"))
        });
        let there: Vec<_> = there.collect();
        // Those on their way stand under them, the first of them moving.
        let coming = going.into_iter().flatten().enumerate().map(|(at, name)| {
            let runs = (at == 0).then(|| {
                div()
                    .w(px(120.))
                    .h(px(3.))
                    .flex_none()
                    .child(ows_ui::parts::waiting(cx))
            });
            line(name.to_string(), "")
                .text_color(paint.on_surface_variant)
                .children(runs)
        });
        let coming: Vec<_> = coming.collect();
        column()
            .gap(px(10.))
            .child(row().relative().child(add))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(paint.on_surface_variant)
                    .child(hints.join(" \u{b7} ")),
            )
            .children(there)
            .children(coming)
            .into_any_element()
    }
}
