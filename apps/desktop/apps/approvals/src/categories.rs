//! The categories requests are sorted by, for whoever keeps them: their names and icons, their order, and what happens
//! to one that is not wanted any more.

use crate::{
    about::About,
    chooser::category_symbol,
    model::{Category, CategoryChange},
    tone::cards,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable, WindowExt, button::ButtonVariants, input::InputState,
};
use ows_api::approvals as api;
use ows_client::CallError;
use ows_ui::{
    Calls, Loaded, Named, Paints, Words,
    fields::problem,
    parts::{
        Ask, Waits, Worded, button, card, column, failed, field, glyph, heading, icon_button,
        input, main_head, quiet, row, small_button, symbol, toast, toast_problem, waiting_rows,
    },
    pick::choice_field,
    pieces::page,
};

/// The width of the dialogs about a category.
const WIDTH: f32 = 640.;
const ICONS: [&str; 10] = [
    "folder", "people", "money", "cart", "office", "shield", "travel", "project", "key", "tag",
];

pub struct Categories {
    about: Entity<About>,
    busy: bool,
    _heard: Subscription,
}

/// What is asked for while a category is made or changed, and what else can be done with one there is.
struct Editor {
    page: WeakEntity<Categories>,
    known: Option<Category>,
    name: Entity<InputState>,
    icon: &'static str,
    /// Whether another one is left that is in use.
    others: bool,
    answer: Answered,
}
/// What the workspace said to a change: it is on its way, or was refused.
#[derive(Default)]
struct Answered {
    busy: bool,
    error: Option<SharedString>,
}
impl Answered {
    fn draw(&self, cx: &App) -> Option<Div> {
        let words = self.error.clone()?;
        Some(div().relative().child(problem(words, cx)))
    }
}
/// A dialog that waits for the workspace and stays open with what it refused.
trait Waiting: Sized + 'static {
    fn answer(&mut self) -> &mut Answered;
    fn send(
        view: &Entity<Self>,
        page: &WeakEntity<Categories>,
        input: api::CategoryChangeInput,
        window: &mut Window,
        cx: &mut App,
    ) {
        view.update(cx, |this, cx| {
            *this.answer() = Answered {
                busy: true,
                error: None,
            };
            cx.notify();
        });
        let view = view.downgrade();
        let _ = page.update(cx, |page, cx| {
            page.change(
                input,
                move |refused, window, cx| match refused {
                    None => window.close_dialog(cx),
                    Some(error) => {
                        let words = cx.problem(error);
                        let _ = view.update(cx, |this, cx| {
                            *this.answer() = Answered {
                                busy: false,
                                error: Some(words),
                            };
                            cx.notify();
                        });
                    }
                },
                window,
                cx,
            );
        });
    }
}
impl Waiting for Editor {
    fn answer(&mut self) -> &mut Answered {
        &mut self.answer
    }
}
impl Editor {
    /// Opens another question about the category in the place of this one.
    fn instead(
        &self,
        ask: fn(&mut Categories, &Category, &mut Window, &mut Context<Categories>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (page, known) = (self.page.clone(), self.known.clone());
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            if let Some(known) = known {
                let _ = page.update(cx, |page, cx| ask(page, &known, window, cx));
            }
        });
    }
    fn draw_more(&self, known: &Category, cx: &mut Context<Self>) -> Div {
        let count = known.template_count.unwrap_or_default();
        let word = if known.enabled {
            "approvals.catalog.disable"
        } else {
            "approvals.catalog.enable"
        };
        // One that templates use stays, and so does the last one.
        let stays = known.enabled && (count > 0 || !self.others);
        let ink = cx.paint().primary;
        let merge = button("merge")
            .ghost()
            .text_color(ink)
            .icon(glyph("cell_merge"))
            .label(cx.text("approvals.catalog.merge"))
            .disabled(self.answer.busy || !self.others)
            .on_click(
                cx.listener(|this, _, window, cx| this.instead(Categories::merge, window, cx)),
            )
            .named(format!("merge {}", known.name));
        let switch = button("switch")
            .ghost()
            .text_color(ink)
            .label(cx.text(word))
            .disabled(self.answer.busy || stays)
            .on_click(
                cx.listener(|this, _, window, cx| this.instead(Categories::switch, window, cx)),
            )
            .named(format!("switch {}", known.name));
        let used = (count > 0).then(|| {
            let words = cx.text_with("approvals.catalog.inUse", &[("count", count.into())]);
            quiet(words, cx).text_size(px(14.))
        });
        column()
            .gap(px(12.))
            .pt(px(12.))
            .border_t_1()
            .border_color(cx.paint().outline_variant)
            .child(quiet(cx.text("approvals.catalog.history"), cx).text_size(px(14.)))
            .child(row().flex_wrap().gap(px(8.)).child(merge).child(switch))
            .children(used)
    }
}
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let icons = ICONS.map(|icon| {
            let on = self.icon == icon;
            icon_button(
                icon,
                category_symbol(icon),
                cx.text(&format!("approvals.icon.{icon}")),
            )
            .size(px(44.))
            .rounded(px(22.))
            .when(on, |button| {
                button
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .selected(on)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.icon = icon;
                cx.notify();
            }))
            .named(format!("icon {icon}"))
        });
        let name = div()
            .relative()
            .child(input(&self.name, cx))
            .named("category-name");
        let known = self.known.clone();
        column()
            .gap(px(16.))
            .child(field(cx.text("approvals.catalog.name"), name, cx))
            .child(
                column()
                    .gap(px(12.))
                    .child(cx.text("approvals.catalog.icon"))
                    .child(row().flex_wrap().gap(px(8.)).children(icons)),
            )
            .children(known.map(|known| self.draw_more(&known, cx)))
            .children(self.answer.draw(cx))
    }
}

/// Where the requests of a merged category go, or whether one is switched on or off.
struct Target {
    lead: SharedString,
    choices: Vec<(String, SharedString)>,
    chosen: String,
    answer: Answered,
}
impl Waiting for Target {
    fn answer(&mut self) -> &mut Answered {
        &mut self.answer
    }
}
impl Render for Target {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let into = (!self.choices.is_empty()).then(|| {
            let button = choice_field(
                "merge-into",
                &self.chosen,
                self.choices.clone(),
                move |chosen, _, cx| {
                    this.update(cx, |this, cx| {
                        this.chosen = chosen;
                        cx.notify();
                    });
                },
            );
            field(cx.text("approvals.catalog.target"), button, cx)
        });
        column()
            .gap(px(16.))
            .child(div().child(self.lead.clone()))
            .children(into)
            .children(self.answer.draw(cx))
    }
}

impl Categories {
    pub fn new(about: Entity<About>, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&about, |_, _, cx| cx.notify());
        Self {
            about,
            busy: false,
            _heard: heard,
        }
    }

    /// Asks the workspace for a change. `then` hears what it refused, if it did.
    fn change(
        &mut self,
        input: api::CategoryChangeInput,
        then: impl FnOnce(Option<&CallError>, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let revision = self
            .about
            .read(cx)
            .catalog
            .ready()
            .map(|catalog| catalog.revision);
        let input = api::CategoryChangeInput {
            revision: revision.unwrap_or_default(),
            ..input
        };
        let moves = matches!(input.action.as_str(), "up" | "down");
        self.busy = true;
        cx.notify();
        cx.call_in::<CategoryChange>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(catalog) => {
                    this.about.update(cx, |about, cx| {
                        about.catalog = Loaded::Ready(catalog);
                        cx.notify();
                    });
                    then(None, window, cx);
                    if !moves {
                        toast(cx.text("approvals.catalog.saved"), window, cx);
                    }
                }
                Err(error) => {
                    then(Some(&error), window, cx);
                    // Someone else may have changed them meanwhile.
                    this.about.update(cx, |about, cx| about.read(cx));
                }
            }
            cx.notify();
        });
    }
    /// Whether another category than this one is in use.
    fn has_others(&self, id: &str, cx: &App) -> bool {
        let all = self.about.read(cx).categories();
        all.iter().any(|one| one.enabled && one.id != id)
    }

    fn write(&mut self, known: Option<&Category>, window: &mut Window, cx: &mut Context<Self>) {
        let icon = known
            .and_then(|known| ICONS.iter().find(|icon| **icon == known.icon))
            .unwrap_or(&"tag");
        let name = known.map(|known| known.name.clone()).unwrap_or_default();
        let others = known.is_some_and(|known| self.has_others(&known.id, cx));
        let page = cx.weak_entity();
        let editor = cx.new(|cx| Editor {
            page: page.clone(),
            known: known.cloned(),
            name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
            icon,
            others,
            answer: Answered::default(),
        });
        let name = editor.read(cx).name.clone();
        name.update(cx, |name, cx| name.focus(window, cx));
        let id = known.map(|known| known.id.clone());
        let title = if known.is_some() {
            "approvals.catalog.edit"
        } else {
            "approvals.catalog.create"
        };
        let (drawn, asked) = (editor.clone(), editor.clone());
        Ask::new(cx.text(title), cx.text("approvals.action.save"))
            .width(WIDTH)
            .ready(move |cx| {
                let editor = asked.read(cx);
                !editor.answer.busy && !editor.name.read(cx).value().trim().is_empty()
            })
            .open(
                move |_, _| drawn.clone().into_any_element(),
                move |window, cx| {
                    let fields = editor.read(cx);
                    // The page takes as many characters.
                    let name = fields.name.read(cx).value();
                    let name: String = name.trim().chars().take(80).collect();
                    let action = if id.is_some() { "edit" } else { "create" };
                    let input = api::CategoryChangeInput {
                        id: id.clone(),
                        name: Some(name),
                        icon: Some(fields.icon.into()),
                        action: action.into(),
                        ..Default::default()
                    };
                    Editor::send(&editor, &page, input, window, cx);
                    false
                },
                window,
                cx,
            );
    }
    fn merge(&mut self, category: &Category, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.about.read(cx).categories();
        let others = all
            .iter()
            .filter(|one| one.enabled && one.id != category.id);
        let mut choices = vec![(String::new(), cx.text("approvals.catalog.choose"))];
        choices.extend(others.map(|one| (one.id.clone(), SharedString::from(&one.name))));
        let count = category.template_count.unwrap_or_default();
        let lead = cx.text_with(
            "approvals.catalog.mergeHint",
            &[
                ("name", category.name.as_str().into()),
                ("count", count.into()),
            ],
        );
        self.ask(category, "merge", lead, choices, window, cx);
    }
    fn switch(&mut self, category: &Category, window: &mut Window, cx: &mut Context<Self>) {
        let (action, lead) = match category.enabled {
            true => ("disable", "approvals.catalog.confirmDisable"),
            false => ("enable", "approvals.catalog.confirmEnable"),
        };
        let lead = cx.text_with(lead, &[("name", category.name.as_str().into())]);
        self.ask(category, action, lead, vec![], window, cx);
    }
    /// Asks before a category is merged or switched, and what it is merged into where there are `choices`.
    fn ask(
        &mut self,
        category: &Category,
        action: &'static str,
        lead: SharedString,
        choices: Vec<(String, SharedString)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = cx.new(|_| Target {
            lead,
            choices,
            chosen: String::new(),
            answer: Answered::default(),
        });
        let (page, id) = (cx.weak_entity(), category.id.clone());
        let (drawn, asked) = (target.clone(), target.clone());
        let title = cx.text(&format!("approvals.catalog.{action}"));
        Ask::new(title.clone(), title)
            .width(WIDTH)
            .careful()
            .ready(move |cx| {
                let target = asked.read(cx);
                !target.answer.busy && (target.choices.is_empty() || !target.chosen.is_empty())
            })
            .open(
                move |_, _| drawn.clone().into_any_element(),
                move |window, cx| {
                    let chosen = target.read(cx).chosen.clone();
                    let input = api::CategoryChangeInput {
                        id: Some(id.clone()),
                        target: (!chosen.is_empty()).then_some(chosen),
                        action: action.into(),
                        ..Default::default()
                    };
                    Target::send(&target, &page, input, window, cx);
                    false
                },
                window,
                cx,
            );
    }

    fn draw_category(&self, at: usize, all: &[Category], cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let category = all[at].clone();
        let name = category.name.clone();
        let named = |id: &str| cx.text_with(id, &[("name", name.as_str().into())]);
        let merged = all
            .iter()
            .find(|one| Some(&one.id) == category.merged_into.as_ref());
        let count = category.template_count.unwrap_or_default();
        let state = match merged {
            Some(target) => cx.text_with(
                "approvals.catalog.merged",
                &[("name", target.name.as_str().into())],
            ),
            None if category.enabled => {
                cx.text_with("approvals.catalog.usage", &[("count", count.into())])
            }
            None => cx.text("approvals.catalog.inactive"),
        };
        let (up, down, edit) = (
            named("approvals.catalog.up"),
            named("approvals.catalog.down"),
            named("approvals.catalog.editName"),
        );
        let acts = merged.is_none().then(|| {
            let step = |icon: &'static str,
                        label: SharedString,
                        action: &'static str,
                        off: bool,
                        cx: &mut Context<Self>| {
                let id = category.id.clone();
                icon_button(SharedString::from(format!("{action} {id}")), icon, label)
                    .disabled(self.busy || off)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let input = api::CategoryChangeInput {
                            id: Some(id.clone()),
                            action: action.into(),
                            ..Default::default()
                        };
                        let then =
                            |refused: Option<&CallError>, window: &mut Window, cx: &mut App| {
                                if let Some(error) = refused {
                                    toast_problem(error, window, cx);
                                }
                            };
                        this.change(input, then, window, cx);
                    }))
                    .named(format!("{action} {name}"))
            };
            let (first, last) = (at == 0, at + 1 == all.len());
            let change = category.clone();
            let id = SharedString::from(format!("edit {}", category.id));
            row()
                .gap(px(8.))
                .child(step("arrow_upward", up, "up", first, cx))
                .child(step("arrow_downward", down, "down", last, cx))
                .child(
                    icon_button(id, "edit", edit)
                        .disabled(self.busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.write(Some(&change), window, cx)
                        }))
                        .named(format!("edit {name}")),
                )
        });
        let off = !category.enabled;
        row()
            .gap(px(8.))
            .px(px(16.))
            .py(px(10.))
            .when(at > 0, |line| {
                line.border_t_1().border_color(paint.outline_variant)
            })
            .child(
                row()
                    .justify_center()
                    .flex_none()
                    .size(px(40.))
                    .rounded(px(8.))
                    .bg(paint.surface_tonal)
                    .child(
                        symbol(category_symbol(&category.icon))
                            .size(px(20.))
                            .text_color(if off {
                                paint.on_surface_variant
                            } else {
                                paint.primary
                            }),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .pl(px(6.))
                    .gap(px(4.))
                    .child(
                        div()
                            .map(|name| match off {
                                true => {
                                    name.text_size(px(13.)).text_color(paint.on_surface_variant)
                                }
                                false => name.text_size(px(16.)).line_height(px(22.)),
                            })
                            .font_weight(ows_ui::MEDIUM)
                            .child(SharedString::from(category.name.clone())),
                    )
                    .child(quiet(state, cx).text_size(px(13.))),
            )
            .children(acts)
            .relative()
            .named(format!("category {}", category.name))
    }
}

impl Render for Categories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = match &self.about.read(cx).catalog {
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                let again =
                    cx.listener(|this, _, _, cx| this.about.update(cx, |about, cx| about.read(cx)));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(catalog) => {
                let all = catalog.categories.clone();
                let lines: Vec<_> = (0..all.len())
                    .map(|at| self.draw_category(at, &all, cx))
                    .collect();
                card(cx)
                    .overflow_hidden()
                    .children(lines)
                    .into_any_element()
            }
        };
        let create = small_button("new-category")
            .primary()
            .icon(glyph("add"))
            .worded(cx.text("approvals.catalog.create"))
            .waits(self.busy, cx)
            .on_click(cx.listener(|this, _, window, cx| this.write(None, window, cx)))
            .named("new-category");
        let page = page(1200.)
            .child(quiet(cx.text("approvals.catalog.lead"), cx).text_size(px(14.)))
            .child(body)
            .child(quiet(cx.text("approvals.catalog.history"), cx).text_size(px(14.)));
        column()
            .size_full()
            .child(
                main_head(cx)
                    .child(
                        div()
                            .flex_1()
                            .child(heading(cx.text("approvals.categories"))),
                    )
                    .child(create),
            )
            .child(cards("categories-page", page, cx))
    }
}
