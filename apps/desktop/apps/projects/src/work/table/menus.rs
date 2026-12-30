//! What can be done with a row and with a column, under the other button and under the sign beside its name.

use gpui::{App, ClipboardItem, Context, SharedString, Window, div, prelude::*, px};
use gpui_component::{Side, menu::PopupMenu, menu::PopupMenuItem};
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    parts::{menu_item, menu_line, row, symbol},
    tip::Tip,
};

use super::{Spot, WorkTable};
use crate::work::{
    Filters, label,
    model::{self, Filter, Sort, View},
};

/// The address of a task in its project, for whoever may open that.
pub fn address(project: &str, task: &str, cx: &App) -> String {
    let route = crate::bits::place(project, "progress").with("task", task);
    format!("{}/{route}", Workspace::of(cx).api.address())
}
/// An entry with the key that does the same.
fn keyed(
    name: &'static str,
    icon: &'static str,
    words: SharedString,
    key: &'static str,
) -> PopupMenuItem {
    let shown = words.clone();
    PopupMenuItem::element(move |_, cx| {
        menu_line()
            .child(div().flex_1().min_w_0().says(shown.clone()))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.paint().on_surface_variant)
                    .says(key),
            )
            .named(name)
    })
    .accessibility_label(words)
    .icon(symbol(icon).size(px(18.)))
}

impl WorkTable {
    /// `at` is the row, where the menu came with the other button on a cell of it.
    pub(super) fn row_menu(
        &mut self,
        id: &str,
        at: Option<usize>,
        menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> PopupMenu {
        let work = self.work.read(cx);
        let Some(item) = work.task(id).cloned() else {
            return menu;
        };
        let table = cx.entity();
        let cell = at.zip(self.pressed);
        let act = |then: fn(&mut Self, &str, &mut Window, &mut Context<Self>)| {
            let (table, id) = (table.clone(), id.to_owned());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                table.update(cx, |table, cx| then(table, &id, window, cx));
            }
        };
        let (opens, shown) = (self.opens.clone(), item.clone());
        let mut menu = menu
            .check_side(Side::Right)
            .max_w(px(320.))
            .label(item.title.clone())
            .item(
                keyed(
                    "open",
                    "open_in_new",
                    cx.text("projects.summary.openTask"),
                    "\u{21b5}",
                )
                .on_click(move |_, window, cx| opens(&shown, window, cx)),
            );
        if self.may_write(&item, cx) {
            menu = menu.item(
                keyed("edit", "edit", label("edit", cx), "F2")
                    .on_click(act(|table, id, window, cx| table.rename(id, window, cx))),
            );
        }
        if work.can_edit() && work.list().is_some() {
            menu = menu.item(
                menu_item("add-child", "add", label("addChild", cx)).on_click(act(
                    |table, id, window, cx| table.make(Spot::Under(id.to_owned()), window, cx),
                )),
            );
        }
        menu = menu.separator();
        if let Some(at) = cell {
            let table = table.clone();
            let copy = menu_item("copy", "content_copy", label("copy", cx));
            menu = menu.item(copy.on_click(move |_, _, cx| {
                table.update(cx, |table, cx| table.copied(at, cx));
            }));
        }
        let link = address(&work.current.id, id, cx);
        menu = menu.item(menu_item("copy-link", "link", label("link", cx)).on_click(
            move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            },
        ));
        let filter = cell.and_then(|(_, column)| {
            let field = self.columns.keys[column].clone();
            let mut values = work.model.values(&item, &field);
            let fits =
                values.len() == 1 && work.model.filterable().iter().any(|(id, _)| *id == field);
            fits.then(|| (field, values.remove(0)))
        });
        if let Some((field, value)) = filter {
            let is_it = {
                let (field, value) = (field.clone(), value.clone());
                move |one: &Filter| one.field == field && one.op == "is" && one.value == value
            };
            let is_on = work.view.filters.iter().any(&is_it);
            let words = format!(
                "{} \u{b7} {} \u{b7} {}",
                label(if is_on { "clear" } else { "addFilter" }, cx),
                work.model.name(&field),
                work.model.text(&item, &field),
            );
            let work = self.work.clone();
            let entry = menu_item("filter-value", "filter_list", words)
                .checked(is_on)
                .on_click(move |_, _, cx| {
                    let (field, value) = (field.clone(), value.clone());
                    let is_it = is_it.clone();
                    work.update(cx, |work, cx| {
                        work.update(
                            |view| match is_on {
                                true => view.filters.retain(|one| !is_it(one)),
                                false => view.filters.push(Filter {
                                    field,
                                    op: "is".into(),
                                    value,
                                }),
                            },
                            cx,
                        );
                    });
                });
            menu = menu.separator().item(entry);
        }
        menu
    }

    pub(super) fn column_menu(
        &mut self,
        field: &str,
        menu: PopupMenu,
        cx: &mut Context<Self>,
    ) -> PopupMenu {
        let work = self.work.read(cx);
        let Some(at) = self.columns.keys.iter().position(|key| key == field) else {
            return menu;
        };
        let (table, state) = (cx.entity(), self.work.clone());
        let view = |change: Box<dyn Fn(&mut View)>| {
            let state = state.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |work, cx| work.update(|view| change(view), cx));
            }
        };
        let columns = model::columns_of(&work.view, &work.model.fields);
        let many = columns.len();
        let pinned = columns
            .iter()
            .filter(|one| one.pinned == Some(true))
            .count();
        let sort = work.view.sorts.iter().find(|sort| sort.field == field);
        let sort = sort.map(|sort| sort.desc);
        let choose = {
            let (table, field) = (table.clone(), field.to_owned());
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                table.update(cx, |table, cx| {
                    table.choose_column(&field, false, window, cx);
                });
            }
        };
        let settings = {
            let (state, key) = (state.clone(), field.to_owned());
            menu_item("column-settings", "tune", label("columnSettings", cx)).on_click(
                move |_, window, cx| crate::work::fields::settings(&state, &key, window, cx),
            )
        };
        let mut menu = menu
            .check_side(Side::Right)
            .max_w(px(320.))
            .label(work.model.name(field))
            .item(settings)
            .item(
                menu_item("select-column", "table", label("selectColumn", cx))
                    .disabled(self.lines.rows.is_empty())
                    .on_click(choose),
            )
            .separator();
        for desc in [false, true] {
            let id = field.to_owned();
            let is_on = sort == Some(desc);
            let (name, icon) = match desc {
                true => ("desc", "arrow_downward"),
                false => ("asc", "arrow_upward"),
            };
            menu = menu.item(
                menu_item(format!("sort-{name}"), icon, label(name, cx))
                    .checked(is_on)
                    .on_click(view(Box::new(move |view| {
                        view.sorts.retain(|sort| sort.field != id);
                        if !is_on {
                            let field = id.clone();
                            view.sorts.insert(0, Sort { field, desc });
                        }
                    }))),
            );
        }
        if work.model.filterable().iter().any(|(id, _)| id == field) {
            let (state, field) = (state.clone(), field.to_owned());
            menu = menu.item(
                menu_item("filter-column", "filter_list", label("filterTool", cx)).on_click(
                    move |_, _, cx| {
                        state.update(cx, |_, cx| cx.emit(Filters(field.clone())));
                    },
                ),
            );
        }
        if work.model.grouped.iter().any(|one| one == field) {
            let is_grouped = work.grouped_by(field);
            let mut fields = model::levels(&work.view);
            let full = fields.len() >= model::MAX_LEVELS && !is_grouped;
            if is_grouped {
                fields.retain(|id| id != field);
            } else {
                fields.push(field.to_owned());
            }
            let groups = state.clone();
            let is_cut = work.view.slice_by.as_deref() == Some(field);
            let by = field.to_owned();
            menu = menu
                .item(
                    menu_item("group-by", "toc", label("group", cx))
                        .checked(is_grouped)
                        .disabled(full)
                        .on_click(move |_, _, cx| {
                            groups.update(cx, |work, cx| work.set_groups(fields.clone(), cx))
                        }),
                )
                .item(
                    menu_item("slice-by", "view_column", label("sliceBy", cx))
                        .checked(is_cut)
                        .on_click(view(Box::new(move |view| {
                            view.slice_by = (!is_cut).then(|| by.clone());
                        }))),
                );
        }
        menu = menu.separator();
        if work.can_edit() && work.model.field(field).is_some() {
            let (state, field) = (state.clone(), field.to_owned());
            menu = menu.item(menu_item("edit-field", "edit", label("edit", cx)).on_click(
                move |_, window, cx| {
                    crate::work::fields::open(&state, false, Some(field.clone()), window, cx);
                },
            ));
        }
        let freeze = |count: usize| {
            let columns = columns.clone();
            view(Box::new(move |view| {
                view.columns = model::freeze(&columns, count);
            }))
        };
        if at + 1 != pinned {
            menu = menu.item(
                menu_item("freeze-here", "view_column_2", label("pin", cx))
                    .on_click(freeze(at + 1)),
            );
        }
        if at >= self.columns.limit {
            menu = menu.item(
                PopupMenuItem::element({
                    let words = label("freezeLimited", cx);
                    move |_, cx| {
                        div()
                            .max_w(px(260.))
                            .text_size(px(12.))
                            .text_color(cx.paint().on_surface_variant)
                            .says(words.clone())
                    }
                })
                .disabled(true),
            );
        }
        if pinned > 0 {
            menu = menu.item(
                menu_item("unfreeze", "view_column_2", label("unpinColumn", cx))
                    .on_click(freeze(0)),
            );
        }
        let id = field.to_owned();
        let shown = columns.clone();
        menu = menu
            .item(
                menu_item("hide-column", "visibility_off", label("hideColumn", cx))
                    .disabled(many < 2)
                    .on_click(view(Box::new(move |view| {
                        view.columns = shown.clone();
                        view.columns.retain(|one| one.field != id);
                    }))),
            )
            .separator();
        let moves = [
            ("moveToStart", "chevron_left", Some(0)),
            ("moveEarlier", "chevron_left", at.checked_sub(1)),
            ("moveLater", "chevron_right", Some(at + 1)),
            ("moveToEnd", "chevron_right", Some(many - 1)),
        ];
        let words = moves.map(|(id, icon, to)| {
            let to = to.filter(|to| *to != at && *to < many);
            (id, icon, label(id, cx), to)
        });
        // A press on one of them reaches the entry around it too, which closes the menu.
        menu.item(PopupMenuItem::element(move |_, cx| {
            let paint = cx.paint();
            let buttons = words.iter().map(|(id, icon, words, to)| {
                let (state, columns, to) = (state.clone(), columns.clone(), *to);
                row()
                    .id(*id)
                    .relative()
                    .size(px(32.))
                    .justify_center()
                    .rounded(px(6.))
                    .role(gpui::Role::Button)
                    .aria_label(words.clone())
                    .tip(words.clone())
                    .child(symbol(icon).size(px(18.)))
                    .when(to.is_none(), |button| button.opacity(0.38))
                    .when_some(to, |button, to| {
                        button
                            .cursor_pointer()
                            .hover(|button| button.bg(paint.state_hover))
                            .on_click(move |_, _, cx| {
                                let columns = model::move_column(&columns, at, to);
                                state.update(cx, |work, cx| {
                                    work.update(|view| view.columns = columns, cx);
                                });
                            })
                    })
                    .named(*id)
            });
            row().gap(px(4.)).children(buttons.collect::<Vec<_>>())
        }))
    }
}
