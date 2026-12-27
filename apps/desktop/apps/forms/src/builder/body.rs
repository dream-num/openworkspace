//! What stands in the middle of a question while it is built: how its answer will look, or the choices, rows, numbers
//! and limits that its author sets.

use super::{
    Builder,
    cards::{quiet_button, tool},
    edit::{self, Spot},
};
use crate::{
    model::{Cell, Choice, Picture, Question, Sort},
    said::{self, Role},
    soft::{field, soft},
};
use gpui::{
    AnyElement, App, Context, Div, Hsla, IntoElement, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Sizable, button::ButtonVariants, checkbox::Checkbox, input::Input,
};
use ows_ui::{
    MEDIUM, Named, Off, Paints, Words,
    parts::{Worded, column, input, row, sized, small_button, switch, symbol},
};

/// A round or square place to tick, as an answer has one. It is only looked at here.
pub(super) fn mark(sort: &Sort, number: usize, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let place = row()
        .flex_none()
        .size(px(18.))
        .justify_center()
        .text_size(px(13.))
        .text_color(paint.on_surface_variant);
    let box_of = |round: f32| {
        div()
            .size(px(16.))
            .border_2()
            .border_color(paint.outline)
            .rounded(px(round))
    };
    match sort {
        Sort::MultipleChoice | Sort::MultipleChoiceGrid => place.child(box_of(8.)),
        Sort::Checkboxes | Sort::CheckboxGrid => place.child(box_of(3.)),
        _ => place.child(format!("{number}.")),
    }
    .into_any_element()
}
/// The colors of the page for the signs of a rating.
fn rating_ink(icon: &str, accent: Hsla) -> Hsla {
    match icon {
        "heart" => said::color("#d93025"),
        "thumb" => Some(accent),
        _ => said::color(said::STAR),
    }
    .unwrap_or(accent)
}

impl Builder {
    pub(super) fn draw_body(
        &mut self,
        question: &Question,
        group: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let line = |text: &str, wide: Option<f32>, icon: Option<(&str, f32)>, cx: &App| {
            let paint = cx.paint();
            let line = row()
                .justify_between()
                .gap(px(12.))
                .pt(px(8.))
                .pb(px(6.))
                .border_b_1()
                .border_color(paint.outline_variant)
                .text_size(px(13.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .child(cx.text(&format!("forms.builder.{text}")))
                .children(icon.map(|(icon, size)| sized(icon, size)));
            match (icon, wide) {
                // Where nothing but words is asked for the line is dotted, as on paper.
                (None, _) => line.border_dashed(),
                _ => line,
            }
            .w_full()
            .when_some(wide, |line, wide| line.max_w(px(wide)))
        };
        let answer = match question.sort {
            Sort::ShortAnswer => line("shortAnswerPreview", Some(340.), None, cx),
            Sort::Paragraph => line("longAnswerPreview", None, None, cx),
            Sort::Date => {
                let day = line("datePreview", Some(240.), Some(("calendar_month", 18.)), cx);
                let time = question.include_time == Some(true);
                let time =
                    time.then(|| line("timePreview", Some(180.), Some(("schedule", 18.)), cx));
                row().flex_wrap().gap(px(20.)).child(day).children(time)
            }
            Sort::Time => line("timePreview", Some(180.), Some(("schedule", 18.)), cx),
            Sort::Email => line("emailPreview", Some(240.), Some(("mail", 16.)), cx),
            Sort::Phone => line("phonePreview", Some(240.), Some(("call", 16.)), cx),
            Sort::Number => line("numberPreview", Some(180.), Some(("123", 16.)), cx),
            Sort::Person => line("personPreview", Some(240.), Some(("group", 16.)), cx),
            Sort::Department => {
                let icon = Some(("corporate_fare", 16.));
                line("departmentPreview", Some(240.), icon, cx)
            }
            Sort::MultipleChoice | Sort::Checkboxes | Sort::Dropdown => {
                self.draw_choices(question, group, window, cx)
            }
            Sort::MultipleChoiceGrid | Sort::CheckboxGrid => self.draw_grid(question, window, cx),
            Sort::LinearScale => self.draw_scale(question, window, cx),
            Sort::Rating => self.draw_rating(question, cx),
            Sort::Currency => {
                let spot = Spot::Currency(question.id.clone());
                let code = self.line(
                    spot,
                    ("currency", "forms.builder.currencyCode"),
                    (120., 140.),
                    window,
                    cx,
                );
                row().child(code)
            }
            Sort::LineItems => self.draw_lines(question, window, cx),
            Sort::FileUpload => self.draw_upload(question, cx),
            Sort::Other(_) => return None,
        };
        Some(answer.into_any_element())
    }

    /// A field with its name over it, as wide as `least` to `most`. It is called `name` by the tour.
    pub(super) fn line(
        &mut self,
        spot: Spot,
        (name, label): (&str, &str),
        (least, most): (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = self.plain(&spot, window, cx);
        let label = cx.text(label);
        let name = self.name(name, spot.card().unwrap_or_default());
        let control = soft(input(&state, cx), cx)
            .bg(cx.paint().surface)
            .aria_label(label.clone())
            .off(!self.can_edit, cx);
        let control = div().relative().child(control).named(name);
        let most = if most > 0. { px(most) } else { px(2000.) };
        field(label, control, cx)
            .flex_1()
            .min_w(px(least))
            .max_w(most)
    }
    /// The bare field of a choice, a row or a column. Its line is seen under the pointer and while it is written in.
    fn bare(
        &mut self,
        spot: Spot,
        name: String,
        label: SharedString,
        off: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.plain(&spot, window, cx);
        let writes = gpui::Focusable::focus_handle(state.read(cx), cx).is_focused(window);
        let (paint, theme) = (cx.paint(), self.look.clone());
        let size = said::size(&theme, Role::Body, Role::Body.usual());
        let view = cx.entity();
        let (of, field) = (spot.clone(), state.clone());
        let control = Styled::h(Input::new(&state), px((size * 1.45).round()))
            .xsmall()
            .appearance(false)
            .bordered(false)
            .px_0()
            .py_0()
            .text_size(px(size))
            .when_some(said::font(&theme, Role::Body), |field, font| {
                field.font_family(font)
            })
            .aria_label(label)
            .readonly(off || !self.can_edit)
            .on_paste(move |pasted, window, cx| {
                let words = pasted.text().unwrap_or_default();
                let lines: Vec<String> = words
                    .lines()
                    .map(|line| line.trim().to_owned())
                    .filter(|line| !line.is_empty())
                    .collect();
                if lines.len() < 2 || off {
                    return false;
                }
                let chosen = field.read(cx).selected_range();
                let (of, view) = (of.clone(), view.clone());
                // The field is in the middle of hearing the key.
                window.defer(cx, move |window, cx| {
                    view.update(cx, |this, cx| this.paste(&of, chosen, lines, window, cx));
                });
                true
            });
        let accent = said::accent(&theme);
        let line = if writes { 2. } else { 1. };
        div()
            .id(SharedString::from(format!("line {name}")))
            .relative()
            .flex_1()
            .min_w_0()
            .px(px(2.))
            .pt(px(7.))
            .pb(px(9. - line))
            .border_b(px(line))
            .border_color(if writes {
                accent
            } else {
                gpui::transparent_black()
            })
            .when(!writes && !off && self.can_edit, |line| {
                line.hover(|line| line.border_color(paint.outline_variant))
            })
            .child(control)
            .named(name)
    }
    /// Several lines at once are as many choices, rows or columns: the first goes on in the field, the others follow.
    fn paste(
        &mut self,
        spot: &Spot,
        chosen: std::ops::Range<usize>,
        lines: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = spot.card().unwrap_or_default().to_owned();
        if let Some((super::Field::Plain(field), _)) = self.fields.get(spot) {
            let field = field.clone();
            field.update(cx, |field, cx| {
                let mut words = field.value().to_string();
                let end = chosen.end.min(words.len());
                words.replace_range(chosen.start.min(end)..end, &lines[0]);
                field.set_value(words, window, cx);
            });
        }
        let first = self.fields.get(spot).map(|(field, _)| match field {
            super::Field::Plain(field) => field.read(cx).value().to_string(),
            super::Field::Written(_) => String::new(),
        });
        self.assistant = self.assistant.take().filter(|one| !one.is_for(&id));
        self.change(window, cx, |draft| {
            draft.write(spot, &first.unwrap_or_default());
            draft.add_lines(spot, &lines[1..]);
        });
    }

    // ------------------------------------------------------------------------------------------------ choices

    fn draw_choices(
        &mut self,
        question: &Question,
        group: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = question.id.as_str();
        let options = question.options.as_deref().unwrap_or_default();
        let linked = question.linked_field == Some(true);
        let writes = self.can_edit && !linked;
        let pictured = question.sort != Sort::Dropdown;
        let unfolds = self.unfolds.get(id).copied().unwrap_or_default();
        let leads = edit::branches(&question.sort)
            && self.draft.sections.len() > 1
            && unfolds.branches.unwrap_or(edit::leads(question));
        let targets = leads.then(|| self.targets(&question.section_id, cx));
        let narrow = self.is_narrow();
        let mut lines = vec![];
        for (at, option) in options.iter().enumerate() {
            let number = at + 1;
            let label = Self::says(cx)("forms.builder.optionDefault", number);
            let words = self.bare(
                Spot::Choice(id.into(), option.id.clone()),
                self.name(&format!("option {number}"), id),
                label.into(),
                linked,
                window,
                cx,
            );
            let picture = option.image.as_ref().filter(|_| pictured);
            let picture = picture.and_then(|image| said::picture(image, Some(72.), window, cx));
            let buttons = pictured
                .then(|| self.picture_buttons(id, Some(option), option.image.as_ref(), cx))
                .flatten();
            let leads = targets.clone().map(|targets| {
                let (view, of, own) = (cx.entity(), id.to_owned(), option.id.clone());
                let value = edit::target_word(option.branch.as_ref());
                let choose = move |word: String, window: &mut Window, cx: &mut App| {
                    view.update(cx, |this, cx| {
                        this.change_question(&of, window, cx, |question| {
                            if let Some(option) = edit::option_mut(question, &own) {
                                option.branch = Some(edit::target_of(&word));
                            }
                        });
                    });
                };
                let part = format!("leads {number}");
                let field = self.choice((&part, id), &value, targets, choose, cx);
                div().w(px(224.)).max_w_full().child(field)
            });
            let (of, own) = (id.to_owned(), option.id.clone());
            let cross = (writes && options.len() > 1).then(|| {
                let label = cx.text("forms.builder.removeOption");
                tool(format!("remove {id} {}", option.id), "close", label, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_question(&of, window, cx, |question| {
                            let options = question.options.iter_mut();
                            options.for_each(|options| options.retain(|one| one.id != own));
                        });
                    }))
                    .named(self.name(&format!("remove-option {number}"), id))
            });
            lines.push(
                row()
                    .when(narrow, Styled::flex_wrap)
                    .gap(px(8.))
                    .child(mark(&question.sort, number, cx))
                    .child(words)
                    .children(
                        picture.map(|picture| div().flex_none().max_w(px(88.)).child(picture)),
                    )
                    .children(buttons)
                    .children(leads)
                    .children(cross),
            );
        }
        let other = (question.allow_other == Some(true)).then(|| {
            let paint = cx.paint();
            let of = id.to_owned();
            let cross = self.can_edit.then(|| {
                let label = cx.text("forms.builder.removeOther");
                tool(format!("remove-other {id}"), "close", label, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_question(&of, window, cx, |one| one.allow_other = Some(false));
                    }))
                    .named(self.name("remove-other", id))
            });
            row()
                .gap(px(8.))
                .child(mark(&question.sort, options.len() + 1, cx))
                .child(
                    div()
                        .flex_1()
                        .py(px(6.))
                        .border_b_1()
                        .border_dashed()
                        .border_color(paint.outline)
                        .text_color(paint.on_surface_variant)
                        .child(cx.text("forms.runner.otherOption")),
                )
                .children(cross)
        });
        let asked = matches!(&self.assistant, Some(one) if one.is_for(id));
        let tools = writes.then(|| {
            let (more, any, ask) = (id.to_owned(), id.to_owned(), id.to_owned());
            let number = options.len() + 1;
            let more = quiet_button(
                format!("option {id}"),
                "add",
                cx.text("forms.builder.addOption"),
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                let label = Self::says(cx)("forms.builder.optionDefault", number);
                this.change_question(&more, window, cx, |question| {
                    let options = question.options.get_or_insert_default();
                    options.push(edit::choice(label));
                });
            }))
            .named(self.name("add-option", id));
            let ink = cx.paint().primary;
            let any = (question.allow_other != Some(true)).then(|| {
                small_button(SharedString::from(format!("other {id}")))
                    .ghost()
                    .text_color(ink)
                    .worded(cx.text("forms.builder.addOther"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_question(&any, window, cx, |one| one.allow_other = Some(true));
                    }))
                    .named(self.name("add-other", id))
            });
            let ask = (self.can_suggest && !asked).then(|| {
                small_button(SharedString::from(format!("suggest {id}")))
                    .ghost()
                    .text_color(ink)
                    .child(symbol("auto_awesome").size(px(16.)))
                    .worded(cx.text("forms.builder.aiOptions"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.suggest_options(&ask, window, cx);
                    }))
                    .named(self.name("suggest-options", id))
            });
            row()
                .flex_wrap()
                .gap(px(10.))
                .pt(px(4.))
                .child(more)
                .children(any)
                .children(ask)
        });
        let _ = group;
        column()
            .gap(px(6.))
            .children(lines)
            .children(other)
            .children(tools)
            .children((writes && asked).then(|| self.draw_options(window, cx)))
    }

    /// Puts a picture beside a question or a choice, and takes it away again.
    pub(super) fn picture_buttons(
        &self,
        id: &str,
        option: Option<&Choice>,
        picture: Option<&Picture>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.can_edit {
            return None;
        }
        let own = option.map(|option| option.id.clone());
        let part = |what: &str| match option {
            None => what.to_owned(),
            Some(option) => format!("{what} {}", option.label),
        };
        let key = own.clone().unwrap_or_default();
        let label = cx.text(match picture {
            Some(_) => "forms.builder.editMedia",
            None => "forms.media.insertImage",
        });
        let (of, choice, now) = (id.to_owned(), own.clone(), picture.cloned());
        let add = tool(format!("image {id} {key}"), "image", label, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_picture(of.clone(), choice.clone(), now.clone(), window, cx);
            }))
            .named(self.name(&part("image"), id));
        let of = id.to_owned();
        let cross = picture.map(|_| {
            let label = cx.text("forms.media.removeImage");
            tool(format!("no-image {id} {key}"), "close", label, cx)
                .icon(symbol("close").min_size(px(16.)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_picture(&of, own.as_deref(), None, window, cx);
                }))
                .named(self.name(&part("remove-image"), id))
        });
        let buttons = row().flex_none().min_h(px(44.)).child(add).children(cross);
        Some(buttons.into_any_element())
    }

    // ------------------------------------------------------------------------------------------------ grids

    fn draw_grid(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = question.id.as_str();
        let mut sides = vec![];
        for is_row in [true, false] {
            let cells = if is_row {
                &question.grid_rows
            } else {
                &question.grid_columns
            };
            let cells = cells.as_deref().unwrap_or_default();
            let part = if is_row { "row" } else { "column" };
            let (heading, usual, add, gone) = match is_row {
                true => ("gridRows", "gridRowDefault", "addGridRow", "removeGridRow"),
                false => (
                    "gridColumns",
                    "gridColDefault",
                    "addGridCol",
                    "removeGridCol",
                ),
            };
            let mut lines = vec![];
            for (at, cell) in cells.iter().enumerate() {
                let number = at + 1;
                let spot = match is_row {
                    true => Spot::Row(id.into(), cell.id.clone()),
                    false => Spot::Column(id.into(), cell.id.clone()),
                };
                let label = Self::says(cx)(&format!("forms.builder.{usual}"), number);
                let name = self.name(&format!("{part} {number}"), id);
                let words = self.bare(spot, name, label.into(), false, window, cx);
                let sign = if is_row {
                    &Sort::Dropdown
                } else {
                    &question.sort
                };
                let (of, own) = (id.to_owned(), cell.id.clone());
                let cross = (self.can_edit && cells.len() > 1).then(|| {
                    let label = cx.text(&format!("forms.builder.{gone}"));
                    tool(
                        format!("remove {part} {id} {}", cell.id),
                        "close",
                        label,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_question(&of, window, cx, |question| {
                            let cells = edit::cells_mut(question, is_row);
                            cells.retain(|cell| cell.id != own);
                        });
                    }))
                    .named(self.name(&format!("remove-{part} {number}"), id))
                });
                lines.push(
                    row()
                        .gap(px(6.))
                        .child(mark(sign, number, cx))
                        .child(words)
                        .children(cross),
                );
            }
            let (of, number) = (id.to_owned(), cells.len() + 1);
            let more = self.can_edit.then(|| {
                let words = cx.text(&format!("forms.builder.{add}"));
                let more = quiet_button(format!("{part} {id}"), "add", words, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let label = Self::says(cx)(&format!("forms.builder.{usual}"), number);
                        this.change_question(&of, window, cx, |question| {
                            edit::cells_mut(question, is_row).push(Cell {
                                id: edit::new_id(if is_row { "row" } else { "col" }),
                                label,
                                ..Cell::default()
                            });
                        });
                    }))
                    .named(self.name(&format!("add-{part}"), id));
                row().child(more)
            });
            let heading = div()
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(cx.paint().on_surface_variant)
                .child(cx.text(&format!("forms.builder.{heading}")));
            sides.push(
                column()
                    .flex_1()
                    .min_w(px(180.))
                    .gap(px(6.))
                    .child(heading)
                    .children(lines)
                    .children(more),
            );
        }
        let rules = question.validation.as_ref();
        let all = rules.and_then(|rules| rules.require_one_per_row) == Some(true);
        let of = id.to_owned();
        let each = self.can_edit.then(|| {
            let each = switch(SharedString::from(format!("each {id}")), cx)
                .label(cx.text("forms.builder.requireOnePerRow"))
                .checked(all)
                .on_click(cx.listener(move |this, on: &bool, window, cx| {
                    this.change_question(&of, window, cx, |question| {
                        question
                            .validation
                            .get_or_insert_default()
                            .require_one_per_row = Some(*on);
                    });
                }));
            let each = div()
                .relative()
                .child(each)
                .named(self.name("each-row", id));
            row().child(each)
        });
        column()
            .gap(px(10.))
            .child(row().flex_wrap().items_start().gap(px(20.)).children(sides))
            .children(each)
    }

    // ------------------------------------------------------------------------------------------------ numbers

    fn draw_scale(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = || question.id.clone();
        let fields = [
            (Spot::ScaleMin(id()), "scale-min", "scaleMin", (110., 110.)),
            (Spot::ScaleMax(id()), "scale-max", "scaleMax", (110., 110.)),
            (Spot::Low(id()), "low", "scaleMinLabel", (140., 0.)),
            (Spot::High(id()), "high", "scaleMaxLabel", (140., 0.)),
        ];
        let mut lines = vec![];
        for (spot, name, label, wide) in fields {
            let label = format!("forms.builder.{label}");
            lines.push(self.line(spot, (name, &label), wide, window, cx));
        }
        row().flex_wrap().items_start().gap(px(10.)).children(lines)
    }

    fn draw_rating(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let id = question.id.as_str();
        let most = question.rating_max.unwrap_or(5);
        let own = question
            .rating_icon
            .clone()
            .unwrap_or_else(|| "star".into());
        let (view, of) = (cx.entity(), id.to_owned());
        let set = move |most: u32, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.change_question(&of, window, cx, |one| one.rating_max = Some(most));
            });
        };
        let levels = (3..=10).map(|count| (count, count.to_string().into()));
        let levels = self.choice(("levels", id), &most, levels.collect(), set, cx);
        let (view, of) = (cx.entity(), id.to_owned());
        let set = move |icon: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.change_question(&of, window, cx, |one| one.rating_icon = Some(icon));
            });
        };
        let icons = [("star", "Star"), ("thumb", "Thumb"), ("heart", "Heart")];
        let icons = icons.map(|(icon, name)| {
            let label = cx.text(&format!("forms.builder.ratingIcon{name}"));
            (icon.to_owned(), label)
        });
        let icons = self.choice(("rating-icon", id), &own, icons.into(), set, cx);
        let sign = match own.as_str() {
            "heart" => "favorite",
            "thumb" => "thumb_up",
            _ => "star",
        };
        let ink = rating_ink(&own, said::accent(&self.look));
        let signs = (0..most.min(10)).map(|_| symbol(sign).size(px(20.)).text_color(ink));
        let place = |label: &str, field_of: AnyElement, most: f32| {
            let label = cx.text(&format!("forms.builder.{label}"));
            field(label, field_of, cx)
                .flex_1()
                .min_w(px(120.))
                .max_w(px(most))
        };
        column()
            .gap(px(8.))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(place("ratingMax", levels, 120.))
                    .child(place("ratingIcon", icons, 160.)),
            )
            .child(row().flex_wrap().gap(px(6.)).children(signs))
    }

    fn draw_lines(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let spot = Spot::LineCurrency(question.id.clone());
        let words = ("currency", "forms.builder.lineItemsCurrency");
        let currency = self.line(spot, words, (120., 130.), window, cx);
        let paint = cx.paint();
        let columns = match &question.line_item_columns {
            Some(columns) => columns.clone(),
            None => edit::line_columns(&Self::says(cx)),
        };
        let amount = question
            .line_item_amount_column
            .as_deref()
            .unwrap_or("amount");
        let shown = columns.into_iter().filter(|column| column.id != amount);
        let mut heads: Vec<SharedString> = shown.map(|column| column.label.into()).collect();
        heads.push(cx.text("forms.lineItems.amount"));
        let heads = heads.into_iter().map(|head| {
            div()
                .flex_1()
                .min_w_0()
                .px(px(8.))
                .py(px(10.))
                .font_weight(MEDIUM)
                .child(ows_ui::cut::cut(head))
        });
        let hint = div()
            .pb(px(8.))
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .child(cx.text("forms.builder.lineItemsColumnsHint"));
        column()
            .gap(px(8.))
            .child(row().items_end().gap(px(10.)).child(currency).child(hint))
            .child(
                row()
                    .bg(paint.surface_container_low)
                    .border_b_1()
                    .border_color(paint.divider_soft)
                    .text_size(px(13.))
                    .text_color(paint.on_surface_variant)
                    .children(heads),
            )
    }

    // ------------------------------------------------------------------------------------------------ files

    fn draw_upload(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let id = question.id.as_str();
        let rules = question.validation.as_ref();
        let any = edit::UPLOADS
            .iter()
            .any(|(kind, _)| edit::takes(rules, kind));
        let unfolds = self.unfolds.get(id).copied().unwrap_or_default();
        let only = unfolds.uploads.unwrap_or(any);
        let of = id.to_owned();
        let specific = switch(SharedString::from(format!("specific {id}")), cx)
            .accessibility_label(cx.text("forms.builder.uploadAllowSpecific"))
            .checked(only)
            .disabled(!self.can_edit)
            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                this.unfolds.entry(of.clone()).or_default().uploads = Some(*on);
                if *on {
                    return cx.notify();
                }
                this.change_question(&of, window, cx, |question| {
                    question
                        .validation
                        .get_or_insert_default()
                        .allowed_extensions = None;
                });
            }));
        let line = |label: SharedString, control: AnyElement| {
            row()
                .flex_wrap()
                .justify_between()
                .gap(px(8.))
                .max_w(px(420.))
                .text_size(px(14.))
                .child(label)
                .child(control)
        };
        let specific = div()
            .relative()
            .child(specific)
            .named(self.name("specific", id));
        let specific = line(
            cx.text("forms.builder.uploadAllowSpecific"),
            specific.into_any_element(),
        );
        let kinds = only.then(|| {
            let kinds = edit::UPLOADS.iter().map(|&(kind, _)| {
                let of = id.to_owned();
                let tick = Checkbox::new(SharedString::from(format!("{kind} {id}")))
                    .label(cx.text(&format!("forms.builder.uploadType.{kind}")))
                    .checked(edit::takes(rules, kind))
                    .disabled(!self.can_edit)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.change_question(&of, window, cx, |question| {
                            let rules = question.validation.get_or_insert_default();
                            edit::turn_upload(rules, kind, *on);
                        });
                    }));
                div()
                    .relative()
                    .w(px(198.))
                    .child(tick)
                    .named(self.name(&format!("files {kind}"), id))
            });
            row()
                .flex_wrap()
                .gap_x(px(24.))
                .gap_y(px(12.))
                .max_w(px(420.))
                .pt(px(2.))
                .pb(px(4.))
                .children(kinds)
        });
        let count = rules.and_then(|rules| rules.max_files).unwrap_or(1);
        let size = rules
            .and_then(|rules| rules.max_file_size_mb)
            .unwrap_or(10.);
        let offer = |usual: &[f64], own: f64, unit: &str| {
            let all = edit::offered(usual, own).into_iter();
            let all = all.map(|one| {
                (
                    one.to_string(),
                    format!("{}{unit}", edit::number(one)).into(),
                )
            });
            all.collect::<Vec<_>>()
        };
        let select = |part: &str, value: f64, choices, is_count: bool| {
            let (view, of) = (cx.entity(), id.to_owned());
            let set = move |typed: String, window: &mut Window, cx: &mut App| {
                let Ok(most) = typed.parse::<f64>() else {
                    return;
                };
                view.update(cx, |this, cx| {
                    this.change_question(&of, window, cx, |question| {
                        let rules = question.validation.get_or_insert_default();
                        match is_count {
                            true => rules.max_files = Some(most as u32),
                            false => rules.max_file_size_mb = Some(most),
                        }
                    });
                });
            };
            let field = self.choice((part, id), &value.to_string(), choices, set, cx);
            div().w(px(120.)).child(field).into_any_element()
        };
        let counts = offer(&[1., 5., 10.], f64::from(count), "");
        let counts = select("most-files", f64::from(count), counts, true);
        let sizes = offer(&[1., 5., 10., 25., 50., 100.], size, " MB");
        let sizes = select("most-size", size, sizes, false);
        let hint = self.largest.map(|largest| {
            let size = &[("size", largest.to_string().into())];
            div()
                .text_size(px(12.))
                .text_color(cx.paint().on_surface_variant)
                .child(cx.text_with("forms.builder.uploadPolicyHint", size))
        });
        column()
            .gap(px(14.))
            .pt(px(6.))
            .pb(px(2.))
            .child(specific)
            .children(kinds)
            .child(line(cx.text("forms.builder.valMaxFiles"), counts))
            .child(line(cx.text("forms.builder.uploadMaxSize"), sizes))
            .children(hint)
    }
}
