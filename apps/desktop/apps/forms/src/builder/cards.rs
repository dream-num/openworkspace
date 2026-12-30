//! The cards of a form while it is built: its head, a section, a question with its foot and its menu, and what stands
//! between the questions.

use super::{
    Builder, drag,
    edit::{self, Spot},
    written::Form,
};
use crate::{
    model::{Attachment, BlockKind, Question, Sort},
    said::{self, Removes},
    soft::{choice as pick, soft},
};
use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, Hsla, IntoElement, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
    popover::Popover,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    look::over,
    parts::{
        Pressed, Worded, button, column, icon_button, resting, row, small_button, switch, symbol,
    },
};
use std::rc::Rc;

/// Where a card has the form's color.
pub(super) enum Edge {
    None,
    /// Along its top, so high. Behind the number of a section there is no rounded corner.
    Top(f32, bool),
    Start,
}
/// A card: `content` on the page's ground of a card, with room around it.
pub(super) fn framed(content: Div, edge: Edge, accent: Hsla, cx: &App) -> Div {
    let paint = cx.paint();
    let inner = content
        .bg(paint.surface)
        .border_color(paint.outline_variant);
    let outer = div().relative().w_full().shadow(resting());
    match edge {
        Edge::None => outer
            .rounded(px(12.))
            .child(inner.border_1().rounded(px(12.))),
        Edge::Top(high, square) => {
            let inner = inner.border_x_1().border_b_1().rounded_b(px(12.));
            let inner = inner.rounded_t(px((12. - high).max(0.)));
            outer
                .rounded(px(12.))
                .when(square, |outer| outer.rounded_ts(px(0.)))
                .bg(accent)
                .pt(px(high))
                .child(inner)
        }
        Edge::Start => {
            let inner = inner.border_y_1().border_e_1().rounded_e(px(12.));
            outer
                .rounded(px(12.))
                .bg(accent)
                .ps(px(5.))
                .child(inner.rounded_s(px(7.)))
        }
    }
}
/// The one button of a place that has the form's color.
pub(super) fn accented(button: Button, accent: Hsla, cx: &App) -> Button {
    let ink = said::ink_on(accent);
    let under = over(gpui::black(), 0.08, accent);
    let look = ButtonCustomVariant::new(cx)
        .color(accent)
        .foreground(ink)
        .hover(under)
        .active(under);
    button.custom(look).bg(accent)
}
/// An icon in the page's size, on a button of a card.
pub(super) fn tool(
    id: impl Into<SharedString>,
    icon: &str,
    label: SharedString,
    cx: &App,
) -> Button {
    icon_button(id.into(), icon, label)
        .rounded(px(14.))
        .text_color(cx.paint().on_surface_variant)
        .icon(symbol(icon).min_size(px(20.)))
}
/// The same for what takes something away: red under the pointer.
fn rid(id: impl Into<SharedString>, label: SharedString, cx: &App) -> Button {
    let paint = cx.paint();
    let look = ButtonCustomVariant::new(cx)
        .color(gpui::transparent_black())
        .foreground(paint.on_surface_variant)
        .hover(paint.error_container)
        .active(paint.error_container);
    tool(id, "delete", label, cx).custom(look)
}
/// A line of words with a sign before them, as "+ Add option".
pub(super) fn quiet_button(
    id: impl Into<SharedString>,
    icon: &str,
    words: SharedString,
    cx: &App,
) -> Button {
    small_button(id.into())
        .ghost()
        .text_color(cx.paint().on_surface_variant)
        .child(symbol(icon).size(px(16.)))
        .worded(words)
}

/// A kind of question in the menu of them all, which are as high as on the page: the present one has a ground.
fn kind_entry(name: &str, icon: &'static str, label: SharedString, is_own: bool) -> PopupMenuItem {
    let (name, said) = (format!("kind {name}"), label.clone());
    PopupMenuItem::element(move |_, cx| {
        let paint = cx.paint();
        row()
            .relative()
            .flex_1()
            .min_h(px(48.))
            .mx(px(-8.))
            .px(px(14.))
            .gap(px(12.))
            .rounded(px(4.))
            .when(is_own, |line| {
                line.bg(over(paint.primary_container, 0.42, paint.surface))
            })
            .child(
                symbol(icon)
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .says(label.clone())
            .named(name.clone())
    })
    .accessibility_label(said)
}
/// Something that a menu of a card does.
fn menu_line(name: &'static str, icon: &str, words: SharedString, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    div()
        .id(name)
        .relative()
        .along()
        .items_center()
        .h(px(48.))
        .px(px(16.))
        .gap(px(12.))
        .text_size(px(14.))
        .role(gpui::Role::MenuItem)
        .aria_label(words.clone())
        .tab_index(0)
        .cursor_pointer()
        .hover(|line| line.bg(paint.state_hover))
        .focus_visible(|line| line.bg(paint.state_hover))
        .child(
            symbol(icon)
                .size(px(20.))
                .text_color(paint.on_surface_variant),
        )
        .says(words)
        .named(name)
}

impl Builder {
    /// What the tour calls a part of a card. In the active one it has no more than its own name.
    pub(super) fn name(&self, part: &str, id: &str) -> String {
        match self.is_active(id) {
            true => part.to_owned(),
            false => format!("{part} of {id}"),
        }
    }
    fn padded(&self, content: Div) -> Div {
        match self.is_narrow() {
            true => content.p(px(16.)),
            false => content.px(px(24.)).py(px(22.)),
        }
    }

    pub(super) fn draw_head(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let accent = said::accent(&self.look);
        let art = said::header(&self.draft.theme, window, cx);
        let has_art = art.is_some();
        let art = art.map(|art| {
            let change = soft(button("change-header"), cx)
                .child(symbol("drive_file_rename_outline").size(px(16.)))
                .worded(cx.text("forms.builder.changeArt"))
                .rounded_full()
                .bg(cx.paint().surface)
                .shadow(resting())
                .on_click(cx.listener(|this, _, window, cx| this.ask_header(window, cx)))
                .named("change-header");
            div()
                .relative()
                .w_full()
                .child(art)
                .children(self.can_edit.then(|| {
                    div()
                        .absolute()
                        .ends_at(px(12.))
                        .bottom(px(12.))
                        .child(change)
                }))
        });
        let title = self.title(
            Spot::FormTitle,
            ("form-title".into(), "forms.builder.formTitleLabel", None),
            Form::Title(if self.is_narrow() { 22 } else { 28 }),
            window,
            cx,
        );
        let text = self.title(
            Spot::FormText,
            (
                "form-text".into(),
                "forms.builder.formDescLabel",
                Some("forms.builder.formDescPlaceholder"),
            ),
            Form::Text,
            window,
            cx,
        );
        let add = (self.can_edit && !has_art).then(|| {
            let words = cx.text("forms.builder.chooseArt");
            let add = quiet_button("add-header", "image", words, cx)
                .on_click(cx.listener(|this, _, window, cx| this.ask_header(window, cx)))
                .named("add-header");
            row().child(add)
        });
        let said = self.said.clone().map(|said| {
            let paint = cx.paint();
            let (is_done, words) = match said {
                Ok(words) => (true, words),
                Err(words) => (false, words),
            };
            let (ground, ink) = match is_done {
                true => (paint.success_container, paint.on_success_container),
                false => (paint.error_container, paint.on_error_container),
            };
            div()
                .relative()
                .id("form-said")
                .role(match is_done {
                    true => gpui::Role::Status,
                    false => gpui::Role::Alert,
                })
                .px(px(16.))
                .py(px(12.))
                .rounded(px(8.))
                .bg(ground)
                .text_color(ink)
                .text_size(px(13.))
                .says(words)
                .named(if is_done {
                    "form-saved"
                } else {
                    "form-problem"
                })
        });
        let group = SharedString::from("card of the form");
        let head = row()
            .items_start()
            .gap(px(10.))
            .child(title)
            .children(self.attach_button(None, &group, cx));
        let content = column()
            .gap(px(10.))
            .child(head)
            .child(text)
            .children(self.draw_files(None, cx))
            .children(add)
            .children(said);
        let card = framed(self.padded(content), Edge::Top(10., false), accent, cx);
        column()
            .gap(px(14.))
            .children(art)
            .child(card.group(group))
            .into_any_element()
    }

    pub(super) fn draw_section(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (Some(at), Some(section)) = (self.draft.section_at(id), self.draft.section(id)) else {
            return div().into_any_element();
        };
        let (count, next) = (self.draft.sections.len(), section.next_action.clone());
        let accent = said::accent(&self.look);
        let tab = (count > 1).then(|| {
            let words = cx.text_with(
                "forms.builder.sectionIndex",
                &[
                    ("current", (at + 1).to_string().into()),
                    ("total", count.to_string().into()),
                ],
            );
            row().items_end().child(said::tab(words, true, &self.look))
        });
        let group = SharedString::from(format!("card {id}"));
        let title = self.title(
            Spot::Title(id.into()),
            (
                self.name("title", id),
                "forms.builder.sectionTitleLabel",
                None,
            ),
            Form::Title(19),
            window,
            cx,
        );
        let text = self.title(
            Spot::Text(id.into()),
            (
                self.name("text", id),
                "forms.builder.sectionDescPlaceholder",
                Some("forms.builder.sectionDescPlaceholder"),
            ),
            Form::Text,
            window,
            cx,
        );
        let gone = id.to_owned();
        let delete = (self.can_edit && count > 1).then(|| {
            let label = cx.text("forms.builder.deleteSection");
            rid(format!("delete {id}"), label, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.remove_section(&gone, window, cx);
                }))
                .named(self.name("delete", id))
        });
        let after = (count > 1).then(|| {
            let of = id.to_owned();
            let view = cx.entity();
            let choices = self.targets(id, cx);
            let value = edit::target_word(Some(&next));
            let choose = move |word: String, window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.change(window, cx, |draft| {
                        if let Some(section) = draft.section_mut(&of) {
                            section.next_action = edit::target_of(&word);
                        }
                    });
                });
            };
            let field = self.choice(("after", id), &value, choices, choose, cx);
            row()
                .flex_wrap()
                .gap(px(10.))
                .pt(px(4.))
                .child(
                    row()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .text_color(cx.paint().on_surface_variant)
                        .child(symbol("call_split").size(px(16.)))
                        .says(cx.text("forms.builder.afterSection")),
                )
                .child(div().w(px(260.)).max_w_full().child(field))
        });
        let head = row()
            .items_start()
            .gap(px(10.))
            .child(title)
            .children(self.attach_button(Some(id), &group, cx))
            .children(delete);
        let content = column()
            .gap(px(10.))
            .child(head)
            .child(text)
            .children(self.draw_files(Some(id), cx))
            .children(after);
        let card = framed(
            self.padded(content),
            Edge::Top(3., tab.is_some()),
            accent,
            cx,
        );
        let card = card.group(group);
        self.pressable(id, column().children(tab).child(card), cx)
            .named(format!("section {}", at + 1))
            .into_any_element()
    }

    pub(super) fn draw_card(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let accent = said::accent(&self.look);
        let is_active = self.is_active(id);
        let group = SharedString::from(format!("card {id}"));
        let question = self.draft.question(id).cloned();
        let name = question.as_ref().map(|one| one.title.clone());
        let is_question = question.is_some();
        let content = match question {
            Some(question) => self.draw_question(&question, &group, window, cx),
            None => self.draw_block(id, &group, window, cx),
        };
        let grip = self
            .can_edit
            .then(|| self.grip(id, is_question, &group, cx));
        let narrow = self.is_narrow();
        let side = if narrow { 16. } else { 24. };
        let content = content
            .ps(px(if is_active { side } else { side + 4. }))
            .pe(px(side))
            .pb(px(if narrow { 16. } else { 22. }))
            .pt(px(match grip.is_some() {
                true => 32.,
                false if narrow => 16.,
                false => 22.,
            }));
        let edge = if is_active { Edge::Start } else { Edge::None };
        let card = framed(content, edge, accent, cx)
            .group(group)
            .children(grip);
        let is_dragged = matches!(&self.drag, Some(drag) if drag.id == id);
        let card = self
            .pressable(id, card, cx)
            .when(is_dragged, |card| card.opacity(0.45));
        let name = name.or_else(|| self.draft.block(id).and_then(|one| one.title.clone()));
        card.named(format!("card {}", name.unwrap_or_default()))
            .into_any_element()
    }
    /// A press anywhere on a card makes it the active one, once the pointer is let go.
    fn pressable(&self, id: &str, card: Div, cx: &mut Context<Self>) -> Div {
        let id = id.to_owned();
        let press = cx.listener(move |this, _: &gpui::MouseDownEvent, _, _| {
            this.touched = Some(id.clone());
        });
        card.relative().capture_any_mouse_down(press)
    }
    /// What a card is taken by, along the whole of its top.
    fn grip(
        &self,
        id: &str,
        is_question: bool,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = cx.text(match is_question {
            true => "forms.builder.dragToReorder",
            false => "forms.builder.dragBlock",
        });
        let title = match is_question {
            true => self.draft.question(id).map(|one| one.title.clone()),
            false => self.draft.block(id).and_then(|one| one.title.clone()),
        };
        let title = title.filter(|title| !title.is_empty());
        let carried = drag::Carried {
            id: id.to_owned(),
            title: title.map_or(label.clone(), SharedString::from),
            accent: said::accent(&self.look),
        };
        let shows = self.is_active(id);
        div()
            .id(SharedString::from(format!("grip {id}")))
            .absolute()
            .top_0()
            .at_start()
            .at_end()
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_grab()
            .aria_label(label)
            .text_color(cx.paint().on_surface_variant)
            .opacity(if shows { 0.85 } else { 0.35 })
            .group_hover(group.clone(), |grip| grip.opacity(0.85))
            .child(symbol("drag_indicator-upright").size(px(20.)))
            .on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
            .named(self.name("grip", id))
            .into_any_element()
    }

    fn draw_block(
        &mut self,
        id: &str,
        group: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(block) = self.draft.block(id).cloned() else {
            return div();
        };
        let title = self.title(
            Spot::Title(id.into()),
            (
                self.name("title", id),
                "forms.builder.blockTitlePlaceholder",
                Some("forms.builder.blockTitlePlaceholder"),
            ),
            Form::Title(17),
            window,
            cx,
        );
        let text = self.title(
            Spot::Text(id.into()),
            (
                self.name("text", id),
                "forms.builder.blockDescPlaceholder",
                Some("forms.builder.blockDescPlaceholder"),
            ),
            Form::Text,
            window,
            cx,
        );
        let has_media = matches!(block.kind, BlockKind::Image | BlockKind::Video);
        let of = block.clone();
        let change = (self.can_edit && has_media).then(|| {
            let label = cx.text("forms.builder.editMedia");
            tool(
                format!("media {id}"),
                "drive_file_rename_outline",
                label,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_block(of.clone(), window, cx);
            }))
            .named(self.name("edit-media", id))
        });
        let gone = id.to_owned();
        let delete = self.can_edit.then(|| {
            let label = cx.text("forms.builder.deleteBlock");
            rid(format!("delete {id}"), label, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.remove(&gone, window, cx)))
                .named(self.name("delete", id))
        });
        let head = row()
            .items_start()
            .gap(px(10.))
            .child(title)
            .children(self.attach_button(Some(id), group, cx))
            .children(change)
            .children(delete);
        column()
            .gap(px(10.))
            .child(head)
            .child(text)
            .children(self.draw_files(Some(id), cx))
            .children(said::media(id, &block, window, cx))
    }

    fn draw_question(
        &mut self,
        question: &Question,
        group: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = question.id.as_str();
        let unfolds = self.unfolds.get(id).copied().unwrap_or_default();
        let title = self.title(
            Spot::Title(id.into()),
            (
                self.name("title", id),
                "forms.builder.questionTitleLabel",
                None,
            ),
            Form::Question,
            window,
            cx,
        );
        let prompt = row()
            .items_start()
            .gap(px(8.))
            .flex_1()
            .min_w_0()
            .child(title)
            .children(self.picture_buttons(id, None, question.image.as_ref(), cx));
        let kind = self.kind_button(question, cx);
        let head = match self.is_narrow() {
            true => column().gap(px(12.)).child(prompt).child(kind),
            false => row().items_start().gap(px(12.)).child(prompt).child(kind),
        };
        let linked = (question.linked_field == Some(true)).then(|| {
            div()
                .text_size(px(12.))
                .text_color(cx.paint().on_surface_variant)
                .says(cx.text("forms.fields.linked"))
        });
        let has_text = question
            .description
            .as_ref()
            .is_some_and(|text| !text.is_empty());
        let text = unfolds.text.unwrap_or(has_text).then(|| {
            self.title(
                Spot::Text(id.into()),
                (
                    self.name("text", id),
                    "forms.builder.questionDescLabel",
                    Some("forms.builder.questionDescPlaceholder"),
                ),
                Form::Text,
                window,
                cx,
            )
        });
        let picture = question.image.as_ref();
        let picture = picture.and_then(|picture| said::picture(picture, Some(420.), window, cx));
        let rules = self.can_edit
            && edit::has_rules(&question.sort)
            && unfolds.rules.unwrap_or(question.validation.is_some());
        let is_quiz = self.held.read(cx).form.quiz_config.enabled;
        let quiz = is_quiz && (unfolds.key || self.is_active(id));
        let body = self.draw_body(question, group, window, cx);
        column()
            .gap(px(10.))
            .child(head)
            .children(linked)
            .children(text)
            .children(picture)
            .children(self.draw_files(Some(id), cx))
            .children(body)
            .children(rules.then(|| self.draw_rules(question, window, cx)))
            .children(quiz.then(|| self.draw_key(question, window, cx)))
            .children(self.can_edit.then(|| self.draw_foot(question, is_quiz, cx)))
    }

    /// The field of a title or of a description.
    fn title(
        &mut self,
        spot: Spot,
        words: (String, &str, Option<&str>),
        form: Form,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<super::Written> {
        self.written(&spot, words, form, window, cx)
    }

    /// The kinds of a question in a menu, each with its icon.
    fn kind_button(&self, question: &Question, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let kinds = edit::kinds_for(question);
        let (word, icon) = edit::look(&question.sort);
        let label = cx.text(&format!("forms.qtype.{word}"));
        let read = format!("{}: {label}", cx.text("forms.builder.questionTypeLabel"));
        let alone = !self.can_edit || kinds.len() == 1;
        let (view, id, own) = (cx.entity(), question.id.clone(), question.sort.clone());
        let shown = row()
            .w_full()
            .gap(px(12.))
            .child(
                symbol(icon)
                    .size(px(20.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            )
            .child(div().flex_1().min_w_0().child(ows_ui::cut::cut(label)))
            .child(
                symbol("arrow_drop_down")
                    .size(px(16.))
                    .flex_none()
                    .text_color(paint.on_surface_variant),
            );
        let field = soft(button(SharedString::from(format!("kind {id}"))), cx)
            .w_full()
            .h(px(50.))
            .ps(px(14.))
            .pe(px(10.))
            .rounded(px(4.))
            .font_weight(gpui::FontWeight::NORMAL)
            .accessibility_label(read)
            .disabled(alone)
            .child(shown);
        let menu = field.dropdown_menu(move |menu, window, cx| {
            let most = (window.viewport_size().height * 0.8).min(px(720.));
            let menu = menu.min_w(px(224.)).max_h(most).scrollable(true);
            kinds.iter().fold(menu, |menu, (kind, begins)| {
                let (word, icon) = edit::look(kind);
                let menu = if *begins { menu.separator() } else { menu };
                let (view, id, into) = (view.clone(), id.clone(), kind.clone());
                let label = cx.text(&format!("forms.qtype.{word}"));
                let item = kind_entry(kind.word(), icon, label, *kind == own);
                menu.item(item.on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| this.turn_kind(&id, into.clone(), window, cx));
                }))
            })
        });
        div()
            .relative()
            .flex_none()
            .w(px(224.))
            .max_w_full()
            .child(menu)
            .named(self.name("kind", &question.id))
    }
    pub(super) fn turn_kind(
        &mut self,
        id: &str,
        into: Sort,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit || self.draft.question(id).is_none_or(|one| one.sort == into) {
            return;
        }
        let currency = self.currency.clone();
        self.draft.turn(id, into, &currency, &Self::says(cx));
        self.unfolds.remove(id);
        self.assistant = None;
        self.activate(Some(id.to_owned()));
        self.changed(window, cx);
    }

    /// A field that offers a few values. Who may not edit only reads what is chosen. Its id stays the same when the
    /// press on it makes its card the active one: the menu would not open otherwise.
    pub(super) fn choice<T: Clone + PartialEq + 'static>(
        &self,
        (part, id): (&str, &str),
        value: &T,
        choices: Vec<(T, SharedString)>,
        chosen: impl Fn(T, &mut Window, &mut App) + Clone + 'static,
        cx: &App,
    ) -> AnyElement {
        if self.can_edit {
            let field = pick(format!("{part} of {id}"), value, choices, cx, chosen);
            let field = div().relative().w_full().child(field);
            return field.named(self.name(part, id)).into_any_element();
        }
        let own = choices.into_iter().find(|(one, _)| one == value);
        let paint = cx.paint();
        row()
            .h(px(36.))
            .px(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .children(own.map(|(_, name)| ows_ui::cut::cut(name))),
            )
            .into_any_element()
    }
    /// Where a section or an answer may lead.
    pub(super) fn targets(&self, own: &str, cx: &App) -> Vec<(String, SharedString)> {
        let mut all = vec![
            (
                "continue".to_owned(),
                cx.text("forms.builder.actionContinue"),
            ),
            ("submit".to_owned(), cx.text("forms.builder.actionSubmit")),
        ];
        let others = self.draft.sections.iter().filter(|one| one.id != own);
        all.extend(others.map(|one| {
            let words = &[("section", one.title.as_str().into())];
            let words = cx.text_with("forms.builder.actionGoTo", words);
            (format!("goto:{}", one.id), words)
        }));
        all
    }

    // ------------------------------------------------------------------------------------------------ files

    fn attach_button(
        &self,
        card: Option<&str>,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let of = card.map(str::to_owned);
        let id = card.unwrap_or("form");
        let attach = self.can_edit.then(|| {
            let label = cx.text("forms.media.attach");
            tool(format!("attach {id}"), "attach_file", label, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_attachments(of.clone(), window, cx);
                }))
                .named(match card {
                    None => "attach-form".to_owned(),
                    Some(id) => self.name("attach", id),
                })
        })?;
        Some(
            div()
                .opacity(0.45)
                .group_hover(group.clone(), |attach| attach.opacity(1.))
                .child(attach),
        )
    }
    fn draw_files(&self, card: Option<&str>, cx: &mut Context<Self>) -> Option<Div> {
        let files = self.draft.files(card)?;
        let (view, of) = (cx.entity(), card.map(str::to_owned));
        let removes: Removes = Rc::new(move |id, window, cx| {
            let id = id.to_owned();
            view.update(cx, |this, cx| {
                let files = this.draft.files(of.as_deref()).map(<[Attachment]>::to_vec);
                let mut files = files.unwrap_or_default();
                files.retain(|file| file.id != id);
                this.change(window, cx, |draft| draft.set_files(of.as_deref(), files));
            });
        });
        said::attachments(Some(files), self.can_edit.then_some(removes), cx)
    }

    // ------------------------------------------------------------------------------------------------ foot

    fn draw_foot(&self, question: &Question, is_quiz: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let id = question.id.clone();
        let of = || question.id.clone();
        let key = is_quiz.then(|| {
            let points = question.quiz.as_ref().map_or(0., |quiz| quiz.points);
            let words = cx.text("forms.builder.answerKeyToggle");
            let words = format!("{words} ({})", edit::number(points));
            let of = of();
            quiet_button(format!("key {id}"), "key", words.into(), cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let unfolds = this.unfolds.entry(of.clone()).or_default();
                    unfolds.key = !unfolds.key;
                    cx.notify();
                }))
                .named(self.name("answer-key", &id))
        });
        let copied = of();
        let label = cx.text("forms.builder.duplicateQuestion");
        let copy = tool(format!("copy {id}"), "file_copy", label, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.duplicate(&copied, window, cx)))
            .named(self.name("duplicate", &id));
        let gone = of();
        let label = cx.text("forms.builder.deleteQuestion");
        let delete = rid(format!("delete {id}"), label, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.remove(&gone, window, cx)))
            .named(self.name("delete", &id));
        let (must, pressed, is_required) = (of(), of(), question.required);
        let label = cx.text("forms.builder.requiredToggle");
        let required = switch(SharedString::from(format!("required {id}")), cx)
            .accessibility_label(label.clone())
            .checked(is_required)
            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                this.change_question(&must, window, cx, |one| one.required = *on);
            }));
        // Its words stand before it, and are pressed with it.
        let words = div()
            .id(SharedString::from(format!("required words {id}")))
            .aria_label(label.clone())
            .pressed(cx.paint().focus_ring)
            .text_size(px(13.))
            .says(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.change_question(&pressed, window, cx, |one| one.required = !is_required);
            }));
        let required = div().relative().child(required);
        let required = required.named(self.name("required", &id));
        let left = row().flex_1().children(key);
        row()
            .flex_wrap()
            .gap(px(12.))
            .mt(px(4.))
            .pt(px(12.))
            .border_t_1()
            .border_color(paint.divider_soft)
            .child(left)
            .child(
                row()
                    .gap(px(4.))
                    .child(copy)
                    .child(delete)
                    .child(div().w(px(1.)).h(px(22.)).mx(px(6.)).bg(paint.divider_soft))
                    .child(row().gap(px(10.)).child(words).child(required))
                    .child(self.more_button(&id, cx)),
            )
    }
    /// What else a question can show and do.
    fn more_button(&self, id: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let of = id.to_owned();
        let turn = cx.listener(move |this: &mut Self, open: &bool, _, cx| {
            this.menu = open.then(|| of.clone());
            cx.notify();
        });
        let (view, of) = (cx.entity(), id.to_owned());
        let label = cx.text("forms.builder.more");
        let menu = Popover::new(SharedString::from(format!("more {id}")))
            .anchor(Anchor::TopRight)
            .open(self.menu.as_deref() == Some(id))
            .on_open_change(turn)
            .p_0()
            .trigger(tool(format!("more-button {id}"), "more_vert", label, cx))
            .content(move |_, _, cx| {
                let of = of.clone();
                view.update(cx, |this, cx| this.draw_more(&of, cx))
            });
        div().relative().child(menu).named(self.name("more", id))
    }
    fn draw_more(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(question) = self.draft.question(id).cloned() else {
            return div().into_any_element();
        };
        let paint = cx.paint();
        let (sort, unfolds) = (
            &question.sort,
            self.unfolds.get(id).copied().unwrap_or_default(),
        );
        let line = |name: &'static str, text: &str, on: bool, cx: &App| {
            let label = cx.text(&format!("forms.builder.{text}"));
            (
                switch(name, cx)
                    .checked(on)
                    .accessibility_label(label.clone()),
                label,
            )
        };
        let lay = |(switch, label): (ows_ui::switch::Switch, SharedString), name: &'static str| {
            row()
                .relative()
                .h(px(48.))
                .px(px(16.))
                .gap(px(12.))
                .justify_between()
                .text_size(px(14.))
                .says(label)
                .child(div().relative().child(switch).named(name))
        };
        let mut lines: Vec<AnyElement> = vec![];
        let has_text = question
            .description
            .as_ref()
            .is_some_and(|text| !text.is_empty());
        let shown = unfolds.text.unwrap_or(has_text);
        let of = id.to_owned();
        let (one, label) = line("show-text", "showDescription", shown, cx);
        let one = one.on_click(cx.listener(move |this, on: &bool, _, cx| {
            this.unfolds.entry(of.clone()).or_default().text = Some(*on);
            cx.notify();
        }));
        lines.push(lay((one, label), "show-text").into_any_element());
        if edit::has_rules(sort) {
            let of = id.to_owned();
            let shown = unfolds.rules.unwrap_or(question.validation.is_some());
            let (one, label) = line("show-rules", "validationHeading", shown, cx);
            let one = one.on_click(cx.listener(move |this, on: &bool, _, cx| {
                this.unfolds.entry(of.clone()).or_default().rules = Some(*on);
                cx.notify();
            }));
            lines.push(lay((one, label), "show-rules").into_any_element());
        }
        if edit::branches(sort) && self.draft.sections.len() > 1 {
            let of = id.to_owned();
            let shown = unfolds.branches.unwrap_or(edit::leads(&question));
            let (one, label) = line("show-branches", "showBranches", shown, cx);
            let one = one.on_click(cx.listener(move |this, on: &bool, _, cx| {
                this.unfolds.entry(of.clone()).or_default().branches = Some(*on);
                cx.notify();
            }));
            lines.push(lay((one, label), "show-branches").into_any_element());
        }
        if *sort == Sort::Date {
            let (of, on) = (id.to_owned(), question.include_time == Some(true));
            let (one, label) = line("include-time", "includeTime", on, cx);
            let one = one.on_click(cx.listener(move |this, on: &bool, window, cx| {
                this.change_question(&of, window, cx, |one| one.include_time = Some(*on));
            }));
            lines.push(lay((one, label), "include-time").into_any_element());
        }
        if edit::chooses(sort) {
            let (of, on) = (id.to_owned(), question.shuffle_options == Some(true));
            let (one, label) = line("shuffle", "shuffleOptions", on, cx);
            let one = one.on_click(cx.listener(move |this, on: &bool, window, cx| {
                this.change_question(&of, window, cx, |one| one.shuffle_options = Some(*on));
            }));
            let one = lay((one, label), "shuffle");
            let one = one.border_t_1().border_color(paint.outline_variant);
            lines.push(one.into_any_element());
        }
        let action =
            |name: &'static str, icon: &str, words: SharedString| menu_line(name, icon, words, cx);
        let of = id.to_owned();
        let attach = action("attach-files", "attach_file", cx.text("forms.media.attach"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.menu = None;
                this.ask_attachments(Some(of.clone()), window, cx);
            }))
            .border_t_1()
            .border_color(paint.outline_variant);
        lines.push(attach.into_any_element());
        let place = self.draft.place(id);
        let alone = place.is_some_and(|(section, _)| {
            self.draft.sections.len() == 1 && self.draft.ids(section).len() == 1
        });
        for (name, icon, text, down) in [
            ("move-up", "arrow_upward", "moveUp", false),
            ("move-down", "arrow_downward", "moveDown", true),
        ] {
            if alone {
                continue;
            }
            let of = id.to_owned();
            let can = self.draft.next(id, down).is_some();
            let one = action(name, icon, cx.text(&format!("forms.builder.{text}")));
            let one = match can {
                true => one.on_click(cx.listener(move |this, _, window, cx| {
                    this.step(&of, down, window, cx);
                })),
                false => one.opacity(0.46),
            };
            lines.push(one.into_any_element());
        }
        let heading = div()
            .px(px(16.))
            .py(px(6.))
            .text_size(px(12.))
            .text_color(paint.on_surface_variant)
            .says(cx.text("forms.builder.menuShow"));
        column()
            .relative()
            .w(px(320.))
            .py(px(8.))
            .child(heading)
            .children(lines)
            .named("question-menu")
            .into_any_element()
    }

    // ------------------------------------------------------------------------------------------------ below

    pub(super) fn draw_add(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(at) = self.draft.section_at(id) else {
            return div().into_any_element();
        };
        let question = soft(small_button(SharedString::from(format!("add {id}"))), cx)
            .child(symbol("add").size(px(16.)))
            .worded(cx.text("forms.builder.addQuestion"))
            .on_click(cx.listener(move |this, _, window, cx| this.add_question(at, window, cx)))
            .named(format!("add-question {}", at + 1));
        let fields = soft(small_button(SharedString::from(format!("fields {id}"))), cx)
            .child(symbol("table").size(px(16.)))
            .worded(cx.text("forms.fields.add"))
            .on_click(cx.listener(move |this, _, window, cx| this.ask_fields(at, window, cx)))
            .named(format!("add-fields {}", at + 1));
        row()
            .flex_wrap()
            .gap(px(10.))
            .child(question)
            .child(fields)
            .into_any_element()
    }
    pub(super) fn draw_end(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.can_edit {
            return div().into_any_element();
        }
        let section = soft(button("add-section-end"), cx)
            .child(symbol("flip_to_front").size(px(16.)))
            .worded(cx.text("forms.builder.addSection"))
            .on_click(cx.listener(|this, _, window, cx| this.add_section(window, cx)))
            .named("add-section-end");
        let suggests = self.can_suggest
            && self.draft.questions.len() >= 2
            && !self.draft.title.trim().is_empty()
            && self.assistant.is_none();
        let suggest = suggests.then(|| {
            soft(button("suggest-questions"), cx)
                .rounded_full()
                .child(symbol("auto_awesome").size(px(16.)))
                .worded(cx.text("forms.builder.aiSuggest"))
                .on_click(cx.listener(|this, _, window, cx| this.suggest_questions(window, cx)))
                .named("suggest-questions")
        });
        let save = accented(button("save-form"), said::accent(&self.look), cx)
            .rounded_full()
            .px(px(16.))
            .child(symbol("check").size(px(16.)))
            .worded(cx.text("forms.action.save"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.save_now(window, cx)))
            .named("save-form");
        row()
            .flex_wrap()
            .gap(px(10.))
            .pt(px(4.))
            .justify_between()
            .child(section)
            .children(suggest)
            .child(save)
            .into_any_element()
    }
}
