//! What a list and a row offer: the order, the name and the end of a list, and for a to-do its next step, another list,
//! and the way out of the person's own.

use crate::{
    Place, Todos,
    filter::{list_name, may_delete, project_of},
    order::Sort,
};
use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    input::{InputEvent, InputState},
    menu::{DropdownMenu, PopupMenu},
};
use ows_api::todos::{
    ItemCreate, ItemCreateInput, ItemDelete, ItemDeleteInput, ItemFollow, ItemFollowInput,
    ItemUpdate, ItemUpdateInput, item_list::Item,
};
use ows_ui::{
    Calls, Named, Route, Sides, Words, Workspace,
    collect::collect_task,
    open,
    parts::{
        check, confirm, icon_button, menu_choice, menu_danger, menu_item, menu_words, on_row,
        symbol, toast_problem,
    },
};

/// The step that is written under a row.
pub(super) struct NewStep {
    pub parent: String,
    pub title: Entity<InputState>,
    _heard: gpui::Subscription,
}

impl Todos {
    /// The order in which a place shows its to-dos. A list keeps the person's own; the views go by the day.
    pub(super) fn sort_of(&self, place: &Place) -> Sort {
        let usual = match place {
            Place::List(_) => Sort::Own,
            Place::View(_) => Sort::Date,
        };
        self.kept.sort(&place.key(), usual)
    }

    /// The finished to-dos that go when a place is cleared. Clearing the person's own list leaves what is finished in the
    /// lists of spaces and projects where it is.
    fn clearable(&self, place: &Place, cx: &App) -> Vec<String> {
        let me = &Workspace::of(cx).me.user.id;
        let (_, done) = self.in_place(place, cx);
        let goes = |item: &&&Item| match place {
            Place::List(list) if item.list != *list => false,
            _ => may_delete(item, self.list(&item.list), me),
        };
        let done = done.iter().filter(goes);
        done.map(|item| item.id.clone()).collect()
    }

    /// The menu of a list or a view. `name` is what the tour finds it by.
    pub(super) fn draw_list_menu(&self, place: &Place, name: String, cx: &Context<Self>) -> Div {
        let list = match place {
            Place::List(id) => self.list(id).cloned(),
            Place::View(_) => None,
        };
        let (this, place) = (cx.entity(), place.clone());
        let now = self.sort_of(&place);
        let sorts = place != Place::View("done");
        let clears = !self.clearable(&place, cx).is_empty();
        let id = SharedString::from(format!("menu {}", place.key()));
        let button = icon_button(id, "more_vert", cx.text("todos.listOptions"));
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let mut menu = menu;
            // Its words begin where those of the choices do, which have room for a tick.
            let words = |name, text| menu_words(name, text).icon(check(false));
            if sorts {
                menu = menu.label(cx.text("todos.sortBy"));
                for sort in Sort::ALL {
                    let (this, place) = (this.clone(), place.clone());
                    let label = cx.text(&format!("todos.sort.{}", sort.name()));
                    let item = menu_choice(format!("sort {}", sort.name()), label, sort == now);
                    menu = menu.item(item.on_click(move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.kept.choose(&place.key(), sort, cx);
                            cx.notify();
                        });
                    }));
                }
                menu = menu.separator();
            }
            if let Some(list) = list.clone() {
                let manages = list.access == "manage";
                let (first, second) = (this.clone(), this.clone());
                let (rename, delete) = (list.clone(), list.clone());
                // The person's own list stays, and a space's goes with the space.
                let ends = manages && !list.primary && !crate::filter::is_space(&list.id);
                let end = if list.primary {
                    "todos.defaultList"
                } else {
                    "todos.deleteThisList"
                };
                menu = menu
                    .item(
                        words("rename-list", cx.text("todos.renameList"))
                            .disabled(!manages)
                            .on_click(move |_, window, cx| {
                                first.update(cx, |this, cx| {
                                    this.name_list(Some(rename.clone()), window, cx);
                                });
                            }),
                    )
                    .item(words("delete-list", cx.text(end)).disabled(!ends).on_click(
                        move |_, window, cx| {
                            second.update(cx, |this, cx| {
                                this.delete_list(&delete, window, cx);
                            });
                        },
                    ))
                    .separator();
            }
            let (this, place) = (this.clone(), place.clone());
            menu.item(
                words("delete-completed", cx.text("todos.deleteCompleted"))
                    .disabled(!clears)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.ask_clear(&place, window, cx));
                    }),
            )
        };
        div()
            .relative()
            .named(name)
            .child(button.dropdown_menu(menu))
    }

    /// Asks before what is finished is deleted. The page does so at once, and nothing brings it back.
    fn ask_clear(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.clearable(place, cx);
        let this = cx.entity();
        confirm(
            cx.text("todos.deleteCompleted"),
            cx.text_with(
                "todos.deleteCompletedLead",
                &[("count", items.len().into())],
            ),
            cx.text("todos.delete"),
            true,
            move |window, cx| {
                let items = items.clone();
                this.update(cx, |_, cx| {
                    cx.work_in(
                        window,
                        move |api| {
                            let all = items.into_iter().map(|item| {
                                let input = ItemDeleteInput { item };
                                api.call::<ItemDelete>(&input).map(|_| ())
                            });
                            // One that cannot be deleted keeps none of the others.
                            let all: Vec<_> = all.collect();
                            all.into_iter().collect::<Result<(), _>>()
                        },
                        |this, answer, window, cx| {
                            this.took(answer, Some("todos.completedDeleted"), window, cx);
                        },
                    );
                });
            },
            window,
            cx,
        );
    }

    /// What a row offers, under the pointer and by the keyboard. `group` is the row's.
    pub(super) fn draw_row_menu(
        &self,
        item: &Item,
        within: Option<&str>,
        group: SharedString,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let me = Workspace::of(cx).me.user.id.clone();
        let step = item.parent.is_some();
        let may_edit = item.access != "read";
        // It is in the person's own list for as long as they follow it.
        let follows = within.is_some_and(|within| within != item.list)
            && item.following == Some(true)
            && item.owner.id != me;
        let deletes = may_delete(item, self.list(&item.list), &me);
        let lists: Vec<_> = self.lists.ready().into_iter().flatten().collect();
        let lists = lists.into_iter().filter(|list| list.access != "read");
        let lists: Vec<_> = lists
            .filter(|list| list.id != item.list)
            .map(|list| (list.id.clone(), list_name(list, cx)))
            .collect();
        // To which list or to-do it belongs is for its owner to say.
        let manages = item.access == "manage";
        let moves = manages && !step && !lists.is_empty();
        // A project's own work is seen there, and any task can be linked with another. A step goes with its to-do.
        let project = Workspace::of(cx).has("projects") && !step;
        let project = project_of(&item.list)
            .filter(|_| project)
            .map(str::to_owned);
        let collects = self.collects && !step;
        if !(may_edit || follows || deletes || collects || project.is_some()) {
            return None;
        }
        let (this, item) = (cx.entity(), item.clone());
        let id = SharedString::from(format!("options {}", item.id));
        let button = icon_button(id.clone(), "more_vert", cx.text("todos.options"));
        let title = item.title.clone();
        let menu = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
            let of = item.id.clone();
            let mut menu = menu;
            if let Some(project) = &project {
                let there = Route::of(["projects", "p", project]).with("section", "progress");
                let there = there.with("task", &item.id);
                let label = cx.text("todos.openProject");
                menu = menu.item(
                    menu_item("open-project", "folder_special", label)
                        .on_click(move |_, window, cx| open(there.clone(), window, cx)),
                );
            }
            if collects {
                let (id, title) = (item.id.clone(), item.title.clone());
                let label = cx.text("todos.addToProject");
                menu = menu.item(
                    menu_item("add-to-project", "folder_special", label)
                        .on_click(move |_, window, cx| collect_task(&id, &title, window, cx)),
                );
            }
            if may_edit && !step {
                let (this, of) = (this.clone(), of.clone());
                let label = cx.text("todos.addStep");
                menu = menu.item(menu_item("add-step", "add", label).on_click(
                    move |_, window, cx| {
                        this.update(cx, |this, cx| this.begin_step(&of, window, cx));
                    },
                ));
            }
            if manages && step {
                let (this, item) = (this.clone(), item.clone());
                let label = cx.text("todos.makeTask");
                menu = menu.item(menu_item("make-task", "check_circle", label).on_click(
                    move |_, window, cx| {
                        let changes = ItemUpdateInput {
                            parent: Some(None),
                            ..changes(&item)
                        };
                        this.update(cx, |this, cx| {
                            this.change(changes, "todos.madeTask", window, cx);
                        });
                    },
                ));
            }
            if moves {
                let icon = symbol("drive_file_move")
                    .size(px(18.))
                    .my(px(6.))
                    .me(px(6.));
                let (this, item, lists) = (this.clone(), item.clone(), lists.clone());
                let label = cx.text("todos.moveToList");
                let to = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                    let menu = menu.scrollable(true).max_h(px(320.));
                    lists.iter().fold(menu, |menu, (list, name)| {
                        let changes = ItemUpdateInput {
                            list: Some(list.clone()),
                            ..changes(&item)
                        };
                        let this = this.clone();
                        menu.item(menu_words(format!("to {name}"), name.clone()).on_click(
                            move |_, window, cx| {
                                let changes = changes.clone();
                                this.update(cx, |this, cx| {
                                    this.change(changes, "todos.moved", window, cx);
                                });
                            },
                        ))
                    })
                };
                menu = menu.submenu_with_icon(Some(icon), label, window, cx, to);
            }
            if follows {
                let (this, of) = (this.clone(), of.clone());
                let label = cx.text("todos.unfollow");
                menu = menu.item(menu_item("unfollow", "close", label).on_click(
                    move |_, window, cx| {
                        this.update(cx, |this, cx| this.unfollow(&of, window, cx));
                    },
                ));
            }
            if deletes {
                let this = this.clone();
                let label = cx.text("todos.deleteTask");
                menu = menu.separator().item(
                    menu_danger("delete-item", "delete", label, cx).on_click(
                        move |_, window, cx| {
                            this.update(cx, |this, cx| this.ask_delete(&of, window, cx));
                        },
                    ),
                );
            }
            menu
        };
        Some(on_row(id, group, move |focus| {
            let button = button.track_focus(focus).dropdown_menu(menu);
            div()
                .relative()
                .child(button)
                // What is pressed here does not open the row.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .named(format!("options {title}"))
                .into_any_element()
        }))
    }

    /// Changes a to-do where it stands and says so.
    pub(super) fn change(
        &mut self,
        changes: ItemUpdateInput,
        said: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.call_in::<ItemUpdate>(window, changes, |this, answer, window, cx| {
            this.took(answer.map(|_| ()), Some(said), window, cx);
        });
    }
    fn unfollow(&mut self, id: &str, window: &Window, cx: &mut Context<Self>) {
        let input = ItemFollowInput {
            item: id.to_owned(),
            following: false,
            message: None,
        };
        cx.call_in::<ItemFollow>(window, input, |this, answer, window, cx| {
            this.took(answer.map(|_| ()), Some("todos.unfollowed"), window, cx);
        });
    }
    fn ask_delete(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (this, id) = (cx.entity(), id.to_owned());
        confirm(
            cx.text("todos.deleteTask"),
            cx.text("todos.deleteLead"),
            cx.text("todos.delete"),
            true,
            move |window, cx| {
                this.update(cx, |_, cx| {
                    let input = ItemDeleteInput { item: id.clone() };
                    cx.call_in::<ItemDelete>(window, input, |this, answer, window, cx| {
                        this.took(answer.map(|_| ()), Some("todos.deleted"), window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    /// Opens a line under a to-do for its next step.
    fn begin_step(&mut self, parent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let hint = cx.text("todos.addStep");
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe_in(&title, window, |this, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => this.add_step(window, cx),
                // What was written waits for Enter, wherever somebody presses meanwhile. Without a word it goes.
                InputEvent::Blur if this.is_step_empty(cx) => this.drop_step(cx),
                _ => {}
            }
        });
        // The menu gives the focus back as it closes.
        let field = title.clone();
        window.defer(cx, move |window, cx| {
            field.focus_handle(cx).focus(window, cx);
        });
        self.step = Some(NewStep {
            parent: parent.to_owned(),
            title,
            _heard: heard,
        });
        cx.notify();
    }
    fn is_step_empty(&self, cx: &App) -> bool {
        let step = self.step.as_ref();
        step.is_some_and(|step| step.title.read(cx).value().trim().is_empty())
    }
    pub(super) fn drop_step(&mut self, cx: &mut Context<Self>) {
        self.step = None;
        cx.notify();
    }
    fn add_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.step.take() else { return };
        cx.notify();
        let title = step.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            return;
        }
        let input = ItemCreateInput {
            title,
            parent: Some(step.parent),
            ..Default::default()
        };
        cx.call_in::<ItemCreate>(window, input, |this, answer, window, cx| match answer {
            Ok(_) => this.took(Ok(()), None, window, cx),
            Err(error) => toast_problem(&error, window, cx),
        });
    }
}

/// What nobody changed meanwhile.
fn changes(item: &Item) -> ItemUpdateInput {
    ItemUpdateInput {
        item: item.id.clone(),
        expected_version: Some(item.version),
        ..Default::default()
    }
}
