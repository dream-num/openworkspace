//! To-dos: the person's lists and views on the left, the to-dos of the one that is open, and the open to-do's details
//! beside them. The page's app is `modules/calendar/client/Tasks.tsx`; the to-dos are the module `todos`.

mod board;
mod composer;
mod desk;
mod detail;
mod filter;
mod menus;
mod order;
mod rows;
mod rules;

use composer::{Composer, New, Wrote};
use detail::{Changed, Detail};
use filter::{VIEWS, is_in, is_shown, list_name};
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, Render, Role, SharedString, Stateful,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{input::InputState, scroll::ScrollableElement};
use menus::NewStep;
use order::Kept;
use ows_api::notifications::mention_pending::Mention;
use ows_api::todos::{
    ItemComplete, ItemCompleteInput, ItemCreate, ItemCreateInput, ItemGet, ItemGetInput, ItemList,
    ItemListInput, ItemReopen, ItemReopenInput, ItemUpdate, ItemUpdateInput, ListCreate,
    ListCreateInput, ListDelete, ListDeleteInput, ListList, ListListInput, ListUpdate,
    ListUpdateInput, item_list::Item, list_list::List,
};
use ows_ui::{
    Calls, Entry, Loaded, Named, Page, Paints, Route, Sides, When, Words, Workspace,
    collect::ask_collects,
    lists::Lists,
    mention::Notice,
    page,
    pane::{Pane, Room},
    parts::{
        Ask, button, column, confirm, count, heading, main_head, row, side, side_button, side_head,
        side_row, side_section, symbol, toast, toast_problem, toast_with,
    },
};
use rules::Rules;
use std::collections::BTreeSet;

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    desk::widgets();
    Entry {
        id: "tasks",
        name: "todos.name",
        module: "todos",
        routes: &["tasks"],
        pinned: false,
        page: page!(Todos),
    }
}

/// What the middle shows: one of the views, or a list.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    View(&'static str),
    List(String),
}
impl Place {
    /// What is kept of it goes by this name.
    fn key(&self) -> String {
        match self {
            Place::View(view) => format!("view:{view}"),
            Place::List(id) => id.clone(),
        }
    }
}

pub struct Todos {
    lists: Loaded<Vec<List>>,
    items: Loaded<Vec<Item>>,
    place: Place,
    composer: Entity<Composer>,
    /// The list of the board that is written into.
    adding: Option<String>,
    /// The step that is written under a row.
    step: Option<NewStep>,
    open: Option<(String, Entity<Detail>)>,
    /// The person's lists and the details are each as wide as they draw them.
    lists_at: Lists,
    detail_at: Pane,
    /// A to-do a link names, opened once the to-dos are read.
    wanted: Option<String>,
    /// The places that show what is done.
    done_shown: BTreeSet<String>,
    /// Which lists the board leaves out, and the order of each.
    kept: Kept,
    /// How much room the list has, as it was measured for this drawing.
    room: f32,
    rules: Entity<Rules>,
    /// Says who will be told that they were named in a to-do, with Undo.
    _mentions: Entity<Notice>,
    /// Whether the person has a project that takes tasks.
    collects: bool,
    /// Raised by each change made here and by each question. An answer that was asked for before it is out of date, and
    /// another follows.
    turn: usize,
    _detail: Option<Subscription>,
    _heard: [Subscription; 3],
}

impl Todos {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| Composer::new(window, cx));
        let wrote = cx.subscribe_in(
            &composer,
            window,
            |this, _, event, window, cx| match event {
                Wrote::Add(new) => this.add(new, window, cx),
                Wrote::Closed => {
                    this.adding = None;
                    cx.notify();
                }
            },
        );
        // Who belongs to a project or a space, and what they may there, says what is shown of its list.
        let changed = cx.follow(
            &["todos.", "projects.project.", "authorization.access."],
            Self::read,
        );
        let projects = cx.follow(&["projects.project."], Self::ask_collects);
        let here = cx.weak_entity();
        let mentions = cx.new(|cx| {
            Notice::new("todos", window, cx).on_undone(move |undone, window, cx| {
                let _ = here.update(cx, |this, cx| this.unname(undone, window, cx));
            })
        });
        let mut this = Self {
            lists: Loaded::Waiting,
            items: Loaded::Waiting,
            place: Place::View("all"),
            composer,
            adding: None,
            step: None,
            open: None,
            lists_at: Lists::kept("todos", 0., cx),
            detail_at: Pane::kept("todos", Room::DETAILS, cx),
            wanted: None,
            done_shown: BTreeSet::new(),
            kept: Kept::read(cx),
            room: 0.,
            rules: cx.new(Rules::new),
            _mentions: mentions,
            collects: false,
            turn: 0,
            _detail: None,
            _heard: [wrote, changed, projects],
        };
        this.read(cx);
        this.ask_collects(cx);
        this
    }

    fn ask_collects(&mut self, cx: &mut Context<Self>) {
        if Workspace::of(cx).has("projects") {
            ask_collects(cx, |this, collects, cx| {
                this.collects = collects;
                cx.notify();
            });
        }
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        // Two may be on their way at once, and the older one may come last.
        self.turn += 1;
        let turn = self.turn;
        cx.read::<ListList>("", ListListInput {}, move |this, lists, _| {
            if this.turn == turn {
                this.lists.take(lists);
            }
        });
        let zone = cx.clock().zone.iana_name().map(str::to_owned);
        let input = ItemListInput {
            time_zone: zone,
            ..Default::default()
        };
        cx.read::<ItemList>("", input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            this.items.take(answer.map(|answer| answer.items));
            // The open to-do follows what changed, and closes when it is gone.
            if let Some((id, detail)) = &this.open {
                match this.item(id).cloned() {
                    Some(item) => {
                        let steps = this.steps(id);
                        detail.update(cx, |detail, cx| detail.fresh(item, steps, cx));
                    }
                    None => this.open = None,
                }
            }
        });
    }

    fn all(&self) -> &[Item] {
        self.items.ready().map_or(&[], Vec::as_slice)
    }
    fn item(&self, id: &str) -> Option<&Item> {
        self.all().iter().find(|item| item.id == id)
    }
    fn steps(&self, of: &str) -> Vec<Item> {
        let mut steps: Vec<_> = self
            .all()
            .iter()
            .filter(|item| item.parent.as_deref() == Some(of))
            .cloned()
            .collect();
        steps.sort_by(|a, b| a.position.total_cmp(&b.position));
        steps
    }
    fn list(&self, id: &str) -> Option<&List> {
        self.lists.ready()?.iter().find(|list| list.id == id)
    }
    fn how_many(&self, view: &str, cx: &App) -> usize {
        let count = |item: &&Item| is_shown(item, view, cx) && item.parent.is_none();
        self.all().iter().filter(count).count()
    }

    /// The to-dos of a place: those to do, and those that are done.
    fn in_place(&self, place: &Place, cx: &App) -> (Vec<&Item>, Vec<&Item>) {
        let me = &Workspace::of(cx).me.user.id;
        let list = match place {
            Place::List(id) => self.list(id),
            Place::View(_) => None,
        };
        let fits = |item: &&Item| match place {
            Place::View(view) => is_shown(item, view, cx),
            Place::List(id) => {
                let here = list.map_or(item.list == *id, |list| is_in(item, list, me));
                here && matches!(item.state.as_str(), "open" | "done")
            }
        };
        let whole: Vec<_> = self.all().iter().filter(fits).collect();
        // A step stands under its to-do, and alone only where its to-do is not shown.
        let alone = |item: &&&Item| match &item.parent {
            None => true,
            Some(parent) => list.is_none() && !whole.iter().any(|other| other.id == *parent),
        };
        let (mut open, mut done): (Vec<_>, Vec<_>) = whole
            .iter()
            .filter(alone)
            .copied()
            .partition(|item| item.state != "done");
        let own = list.filter(|list| list.primary);
        order::sort(
            &mut open,
            self.sort_of(place),
            own.map(|list| list.id.as_str()),
        );
        done.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        (open, done)
    }
    /// How many to-dos a list has that are not done.
    fn left(&self, list: &List, cx: &App) -> usize {
        let me = &Workspace::of(cx).me.user.id;
        let left =
            |item: &&Item| item.parent.is_none() && item.state == "open" && is_in(item, list, me);
        self.all().iter().filter(left).count()
    }

    fn show(&mut self, place: Place, cx: &mut Context<Self>) {
        self.place = place;
        self.open = None;
        self.adding = None;
        cx.notify();
    }

    fn look_at(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.item(id).cloned() else {
            self.wanted = Some(id.to_owned());
            return;
        };
        let steps = self.steps(id);
        let lists = self.lists.ready().cloned().unwrap_or_default();
        let detail = cx.new(|cx| Detail::new(item, steps, lists, window, cx));
        self._detail = Some(
            cx.subscribe_in(&detail, window, |this, _, event, window, cx| match event {
                Changed::Saved => this.read(cx),
                Changed::Closed => {
                    this.open = None;
                    cx.notify();
                }
                Changed::Open(id) => this.look_at(&id.clone(), window, cx),
                Changed::Done(id) => this.finish(&id.clone(), None, window, cx),
            }),
        );
        self.open = Some((id.to_owned(), detail));
        cx.notify();
    }

    fn add(&mut self, new: &New, window: &Window, cx: &mut Context<Self>) {
        let timed = new.due.as_ref().is_some_and(|due| due.contains('T'));
        let zone = cx.clock().zone.iana_name().map(str::to_owned);
        let mut input = ItemCreateInput {
            title: new.title.clone(),
            notes: new.notes.clone(),
            due: new.due.clone().map(Some),
            due_time_zone: zone.filter(|_| timed),
            list: self.adding.clone(),
            ..Default::default()
        };
        match &self.place {
            Place::List(list) => input.list = Some(list.clone()),
            Place::View("today") if input.due.is_none() => {
                input.due = Some(Some(cx.clock().now().date().to_string()));
            }
            Place::View("starred") => input.starred = Some(true),
            Place::View(_) => {}
        }
        cx.call_in::<ItemCreate>(window, input, |this, answer, window, cx| match answer {
            Ok(item) => {
                this.turn += 1;
                if let Some(items) = this.items.ready_mut() {
                    items.push(item);
                }
            }
            Err(error) => toast_problem(&error, window, cx),
        });
    }

    /// Finishes a to-do, or opens it again. One with open steps asks about them first.
    fn finish(
        &mut self,
        id: &str,
        steps: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.item(id) else { return };
        let id = id.to_owned();
        if item.state == "done" {
            return self.reopen(vec![id], true, window, cx);
        }
        let open = (item.steps.total - item.steps.done).max(0);
        if open > 0 && steps.is_none() {
            return self.ask_steps(id, open, window, cx);
        }
        // What was open with it is open again when it is taken back.
        let mut with = vec![id.clone()];
        if steps == Some("complete") {
            let steps = self.steps(&id);
            let open = steps.into_iter().filter(|step| step.state == "open");
            with.extend(open.map(|step| step.id));
        }
        self.complete(id, steps, Some(with), window, cx);
    }
    /// `back` is what Undo opens again, or none where this is an undo itself.
    fn complete(
        &mut self,
        item: String,
        steps: Option<&'static str>,
        back: Option<Vec<String>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let input = ItemCompleteInput {
            item,
            steps: steps.map(str::to_owned),
            skip: None,
        };
        cx.call_in::<ItemComplete>(window, input, |this, answer, window, cx| {
            let Some(back) = back.filter(|_| answer.is_ok()) else {
                return this.took(answer.map(|_| ()), Some("todos.completed"), window, cx);
            };
            this.took(Ok(()), None, window, cx);
            let undo = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.reopen(back.clone(), false, window, cx);
            };
            Self::offer_back("todos.completed", undo, window, cx);
        });
    }
    /// Opens to-dos again: one, and the steps that were finished with it.
    fn reopen(
        &mut self,
        items: Vec<String>,
        offers: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let first = items.first().cloned().filter(|_| offers);
        cx.work_in(
            window,
            move |api| {
                items.into_iter().try_for_each(|item| {
                    api.call::<ItemReopen>(&ItemReopenInput { item })?;
                    Ok(())
                })
            },
            |this, answer, window, cx| {
                let Some(first) = first.filter(|_| answer.is_ok()) else {
                    return this.took(answer, Some("todos.reopened"), window, cx);
                };
                this.took(Ok(()), None, window, cx);
                let undo = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    this.complete(first.clone(), None, None, window, cx);
                };
                Self::offer_back("todos.reopened", undo, window, cx);
            },
        );
    }
    /// Says what was done, with a way back.
    fn offer_back(
        said: &str,
        back: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        let undo = move |window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| back(this, window, cx));
        };
        toast_with(cx.text(said), cx.text("ui.undo"), undo, window, cx);
    }

    /// Whoever was named and is not told after all does not belong to the to-do either: that was all the name did.
    fn unname(&mut self, undone: &[Mention], window: &Window, cx: &mut Context<Self>) {
        let of_todos = |one: &&Mention| {
            let to = one.resource.as_ref();
            to.is_some_and(|to| to.r#type == concat!("todos", ".item"))
        };
        let undone: Vec<_> = undone.iter().filter(of_todos).cloned().collect();
        cx.work_in(
            window,
            move |api| {
                undone.into_iter().try_for_each(|one| {
                    let Some(to) = one.resource else {
                        return Ok(());
                    };
                    let item = api.call::<ItemGet>(&ItemGetInput {
                        item: to.id,
                        ..Default::default()
                    })?;
                    let all = item.related.iter().map(|one| one.id.clone());
                    let others: Vec<_> = all.filter(|id| *id != one.person.id).collect();
                    if others.len() < item.related.len() {
                        api.call::<ItemUpdate>(&ItemUpdateInput {
                            item: item.id,
                            related: Some(others),
                            ..Default::default()
                        })?;
                    }
                    Ok(())
                })
            },
            |this, answer, window, cx| this.took(answer, None, window, cx),
        );
    }

    fn ask_steps(&mut self, id: String, open: i64, window: &mut Window, cx: &mut Context<Self>) {
        let question = cx.text_with("todos.openSteps", &[("count", open.into())]);
        let ask = Ask::new(cx.text("todos.complete"), cx.text("todos.finishSteps")).width(440.);
        let (this, other) = (cx.entity(), cx.entity());
        let (whole, only) = (id.clone(), id);
        ask.open(
            move |_, cx| {
                let (other, only) = (other.clone(), only.clone());
                column()
                    .gap(px(12.))
                    .says(question.clone())
                    .child(
                        row().child(
                            button("only-this")
                                .label(cx.text("todos.leaveSteps"))
                                .on_click(move |_, window, cx| {
                                    gpui_component::WindowExt::close_dialog(window, cx);
                                    other.update(cx, |this, cx| {
                                        this.finish(&only, Some("leave"), window, cx);
                                    });
                                })
                                .named("only-this"),
                        ),
                    )
                    .into_any_element()
            },
            move |window, cx| {
                this.update(cx, |this, cx| {
                    this.finish(&whole, Some("complete"), window, cx);
                });
                true
            },
            window,
            cx,
        );
    }

    fn took(
        &mut self,
        answer: ows_ui::Answer<()>,
        said: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (answer, said) {
            (Ok(()), Some(said)) => toast(cx.text(said), window, cx),
            (Ok(()), None) => {}
            (Err(error), _) => toast_problem(&error, window, cx),
        }
        self.read(cx);
    }

    fn star(&mut self, item: &Item, window: &Window, cx: &mut Context<Self>) {
        let starred = !item.starred;
        self.turn += 1;
        if let Some(kept) = self
            .items
            .ready_mut()
            .and_then(|items| items.iter_mut().find(|kept| kept.id == item.id))
        {
            kept.starred = starred;
        }
        let input = ItemUpdateInput {
            item: item.id.clone(),
            starred: Some(starred),
            ..Default::default()
        };
        cx.call_in::<ItemUpdate>(window, input, |this, answer, window, cx| {
            this.took(answer.map(|_| ()), None, window, cx);
        });
    }

    /// Puts a to-do at another place in its list. It stands there at once.
    fn place(&mut self, id: &str, position: f64, window: &Window, cx: &mut Context<Self>) {
        self.turn += 1;
        let items = self.items.ready_mut().into_iter().flatten();
        for item in items.filter(|item| item.id == id) {
            item.position = position;
        }
        cx.notify();
        let input = ItemUpdateInput {
            item: id.to_owned(),
            position: Some(position),
            ..Default::default()
        };
        self.change(input, "todos.moved", window, cx);
    }

    /// Asks for a list's name, to make one or to rename the open one.
    fn name_list(&mut self, of: Option<List>, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = cx.text("todos.listName");
        let name = of.as_ref().map(|list| list.title.clone());
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(name.unwrap_or_default())
        });
        let (title, action) = match of {
            Some(_) => ("todos.renameList", "todos.save"),
            None => ("todos.newList", "todos.create"),
        };
        let (shown, this) = (input.clone(), cx.entity());
        Ask::new(cx.text(title), cx.text(action)).width(420.).open(
            move |_, cx| ows_ui::parts::input(&shown, cx).into_any_element(),
            move |window, cx| {
                let title = input.read(cx).value().trim().to_owned();
                if title.is_empty() {
                    return false;
                }
                this.update(cx, |this, cx| {
                    this.save_list(of.as_ref(), title, window, cx)
                });
                true
            },
            window,
            cx,
        );
    }

    fn save_list(
        &mut self,
        of: Option<&List>,
        title: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(list) = of else {
            let input = ListCreateInput { title };
            return cx.call_in::<ListCreate>(window, input, |this, answer, window, cx| {
                if let Ok(list) = &answer {
                    this.place = Place::List(list.id.clone());
                }
                this.took(answer.map(|_| ()), None, window, cx);
            });
        };
        let input = ListUpdateInput {
            list: list.id.clone(),
            title,
            expected_version: Some(list.version),
        };
        cx.call_in::<ListUpdate>(window, input, |this, answer, window, cx| {
            this.took(answer.map(|_| ()), Some("todos.listRenamed"), window, cx);
        });
    }

    fn delete_list(&mut self, list: &List, window: &mut Window, cx: &mut Context<Self>) {
        let (this, id) = (cx.entity(), list.id.clone());
        confirm(
            cx.text_with("todos.deleteList", &[("name", (&list.title).into())]),
            cx.text("todos.deleteListLead"),
            cx.text("todos.delete"),
            true,
            move |window, cx| {
                this.update(cx, |_, cx| {
                    let input = ListDeleteInput { list: id.clone() };
                    cx.call_in::<ListDelete>(window, input, |this, answer, window, cx| {
                        if answer.is_ok() {
                            this.place = Place::View("all");
                        }
                        this.took(answer.map(|_| ()), Some("todos.listDeleted"), window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        let views: Vec<_> = VIEWS
            .iter()
            .map(|(view, icon)| {
                let open = self.place == Place::View(view);
                let waits = match *view {
                    "pending" | "overdue" | "today" | "starred" => self.how_many(view, cx),
                    _ => 0,
                };
                let icon = if open && *view == "starred" {
                    "star-fill"
                } else {
                    *icon
                };
                side_row(*view, cx.text(&format!("todos.view.{view}")), open, cx)
                    .child(symbol(icon).size(px(18.)))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(ows_ui::cut::cut(cx.text(&format!("todos.view.{view}")))),
                    )
                    .children(
                        (waits > 0 && *view == "pending")
                            .then(|| count(waits, cx))
                            .flatten(),
                    )
                    .children((waits > 0 && *view != "pending").then(|| {
                        div()
                            .text_size(px(12.))
                            .opacity(0.8)
                            .says(waits.to_string())
                    }))
                    .on_click(cx.listener(|this, _, _, cx| this.show(Place::View(view), cx)))
                    .named(format!("view {view}"))
            })
            .collect();
        let lists: Vec<_> = self
            .lists
            .ready()
            .into_iter()
            .flatten()
            .map(|list| self.draw_side_list(list, cx))
            .collect();
        let new_list = side_button("new-list", "add", cx.text("todos.newList"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.name_list(None, window, cx)))
            .named("new-list");
        let scroll = self.rules.read(cx).scroll.clone();
        side(cx)
            .child(side_head(cx.text("todos.name"), div()))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .vertical_scrollbar(&scroll)
                    .child(
                        column()
                            .id("side")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .pb(px(12.))
                            .children(views)
                            .child(
                                row()
                                    .justify_between()
                                    .pt(px(8.))
                                    .pe(px(8.))
                                    .child(side_section(cx.text("todos.lists")))
                                    .child(new_list),
                            )
                            .children(lists)
                            .child(self.rules.clone()),
                    ),
            )
    }

    /// A list at the left: whether "All tasks" shows it, its name, which opens it alone, and how much is left in it.
    fn draw_side_list(&self, list: &List, cx: &mut Context<Self>) -> Stateful<Div> {
        let place = Place::List(list.id.clone());
        let open = self.place == place;
        let shown = !self.kept.is_hidden(&list.id);
        let paint = cx.paint();
        let (ink, ground) = match open {
            true => (paint.on_side_selected, paint.side_selected),
            false => (paint.on_chrome_container, paint.chrome_container),
        };
        let name = list_name(list, cx);
        let id = list.id.clone();
        let says = cx.text_with("todos.showList", &[("name", name.as_ref().into())]);
        let check = row()
            .id("shown")
            .role(Role::CheckBox)
            .aria_toggled(shown.into())
            .aria_label(says)
            .relative()
            .flex_none()
            .justify_center()
            .size(px(18.))
            .rounded(px(4.))
            .tab_index(0)
            .cursor_pointer()
            .focus_visible(|check| check.bg(paint.chrome_hover))
            .child(
                row()
                    .justify_center()
                    .size(px(16.))
                    .rounded(px(4.))
                    .border_2()
                    .border_color(ink.opacity(if shown { 1. } else { 0.7 }))
                    .when(shown, |check| {
                        check
                            .bg(ink)
                            .child(symbol("check").size(px(14.)).text_color(ground))
                    }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.kept.hide(&id, shown, cx);
                cx.notify();
            }))
            .named(format!("{} {name}", if shown { "hide" } else { "unhide" }));
        let left = self.left(list, cx);
        side_row(SharedString::from(list.id.clone()), name.clone(), open, cx)
            .child(check)
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(ows_ui::cut::cut(name.clone())),
            )
            .children((left > 0).then(|| {
                div()
                    .relative()
                    .text_size(px(12.))
                    .opacity(0.8)
                    .says(left.to_string())
                    .named(format!("left {name} {left}"))
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.show(place.clone(), cx)))
            .named(format!("list {}", list.title))
    }

    /// Whether what is written in the line that adds would show where the person is.
    fn may_add(&self) -> bool {
        !matches!(
            self.place,
            Place::View("all" | "done" | "pending" | "overdue" | "assigned" | "shared")
        ) && match &self.place {
            Place::List(id) => self.list(id).is_some_and(|list| list.access != "read"),
            Place::View(_) => true,
        }
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let list = match &self.place {
            Place::List(id) => self.list(id).cloned(),
            Place::View(_) => None,
        };
        let title = match (&self.place, &list) {
            (Place::View(view), _) => cx.text(&format!("todos.view.{view}")),
            (Place::List(_), Some(list)) => list_name(list, cx),
            (Place::List(_), None) => "".into(),
        };
        // On the board each list has its own.
        let menu = self.place != Place::View("all");
        let menu = menu.then(|| self.draw_list_menu(&self.place, "list-menu".into(), cx));
        main_head(cx)
            .child(div().flex_1().min_w_0().child(heading(title)))
            .children(menu)
    }
}

impl Page for Todos {
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_add() {
            self.show(Place::View("undated"), cx);
        }
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// `#/tasks`, `#/tasks/item/<id>`, `#/tasks/list/<id>`.
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        match (route.part(1), route.part(2)) {
            (Some("item"), Some(id)) => self.look_at(id, window, cx),
            (Some("list"), Some(id)) => self.show(Place::List(id.to_owned()), cx),
            (Some(view), None) => {
                if let Some((view, _)) = VIEWS.iter().find(|(known, _)| *known == view) {
                    self.show(Place::View(view), cx);
                }
            }
            _ => {}
        }
    }
    fn waiting(&self, cx: &App) -> Option<usize> {
        Some(self.how_many("pending", cx))
    }
}

impl Render for Todos {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.items.ready().is_some()
            && let Some(id) = self.wanted.take()
            && self.item(&id).is_some()
        {
            self.look_at(&id, window, cx);
        }
        self.room = self.measure(window);
        let adds = self.may_add().then(|| {
            let line = div().flex_none().px(px(8.)).pt(px(8.));
            line.child(self.composer.clone())
        });
        let list = column()
            .size_full()
            .child(self.draw_head(cx))
            .children(adds)
            .child(div().flex_1().min_h_0().child(self.draw_list(cx)));
        let detail = self.open.as_ref();
        let detail = detail.map(|(_, detail)| detail.clone().into_any_element());
        let content = self
            .detail_at
            .draw(|this: &mut Self| &mut this.detail_at, list, detail, cx);
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists_at
            .draw(|this| &mut this.lists_at, side, content, cx)
    }
}

#[cfg(test)]
mod tests {
    /// Every text the code names is there, in both languages.
    #[test]
    fn texts_are_complete() {
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &[
                include_str!("lib.rs"),
                include_str!("board.rs"),
                include_str!("composer.rs"),
                include_str!("desk/acts.rs"),
                include_str!("desk/draw.rs"),
                include_str!("desk/lists.rs"),
                include_str!("desk/mod.rs"),
                include_str!("desk/tasks.rs"),
                include_str!("detail.rs"),
                include_str!("detail/assistant.rs"),
                include_str!("detail/draw.rs"),
                include_str!("detail/links.rs"),
                include_str!("detail/names.rs"),
                include_str!("detail/steps.rs"),
                include_str!("filter.rs"),
                include_str!("menus.rs"),
                include_str!("order.rs"),
                include_str!("rows.rs"),
                include_str!("rules.rs"),
            ],
            &["todos."],
        );
    }
}
