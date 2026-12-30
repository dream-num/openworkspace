//! One project: what it is called and how it stands, what may be done with all of it, and its sections.

use std::collections::HashMap;

use gpui::{
    Anchor, AnyElement, AnyView, App, AppContext, Context, Div, Entity, FontWeight, IntoElement,
    KeyDownEvent, Pixels, Render, ScrollHandle, SharedString, Styled, Subscription, Window, div,
    percentage, prelude::*, px, transparent_black,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenuItem},
    popover::Popover,
    scroll::ScrollableElement,
};
use ows_api::projects::project_get::{Binding, Project};
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Route, Sides, Words, apart,
    cards::{self, Tone},
    cut::cut,
    open,
    parts::{
        Pressed, Worded, bare, base_button, column, failed, glyph, hinted_button, icon_button,
        icon_mark, measured, menu_item, quiet, row, small_button, symbol, waiting_rows,
    },
    pieces::{ground, page, tab, tabs},
    place::Head,
    tip::Tip,
};

use crate::{
    actions,
    approvals::Requests,
    bits::{face_of, on_day, place, plain_chip},
    communication::Communication,
    days, details, form,
    goal::{self, Goal, Record, me, people_of, role_text, state_text},
    graph::Graph,
    kept,
    links::{Links, Which},
    overview::Overview,
    prefs::{Own, Prefs},
    progress::Progressing,
    pulse::Published,
    report,
    review::Review,
    share,
    sources::Kind,
    team::Team,
    work::Work,
};

/// The sections everybody has in the line.
pub const SECTIONS: [&str; 3] = ["overview", "progress", "communication"];
/// Those behind the menu, which each person keeps in the line or not. The order is the page's `projectOptionalTabs`.
pub const MORE: [&str; 7] = [
    "people",
    "approvals",
    "graph",
    "related",
    "reference",
    "review",
    "automation",
];
/// How many faces stand on the button that says who may open the project.
const FACES: usize = 3;
/// From how much room on the sections stand beside the name, and from how much the head has everything.
const ONE_LINE: f32 = 960.;
pub const WHOLE: f32 = 1200.;
/// Up to here the head over the tasks has signs and numbers alone.
pub const TIGHT: f32 = 760.;
/// The width under which the sections stand closer.
const NARROW: f32 = 540.;
/// Up to here the button for the access is a sign alone.
const SMALL: f32 = 680.;

/// Opens the dialog that changes what the project says of itself.
pub fn change(goal: &Entity<Goal>, window: &mut Window, cx: &mut App) {
    let of = goal.read(cx).ready();
    let goal = goal.clone();
    let again = move |_: &mut Window, cx: &mut App| goal.update(cx, |goal, cx| goal.read(cx));
    form::edit(of, again, window, cx);
}

pub struct Dashboard {
    goal: Entity<Goal>,
    /// Its tasks and events with their views, and in it what the person keeps of the project.
    work: Entity<Work>,
    pub section: &'static str,
    /// What was opened stays as it was: notes that are being written, a place on the timeline.
    sections: HashMap<&'static str, AnyView>,
    progress: Option<Entity<Progressing>>,
    graph: Option<Entity<Graph>>,
    /// A linked version of a file a route asks for, until the project is there.
    material: Option<String>,
    /// A task a route asks for, until the project is there.
    task: Option<String>,
    /// An event a route asks for, with its day and which of its times, until the project is there.
    event: Option<(jiff::civil::Date, String, Option<String>)>,
    /// What is left for somebody who may not open the project: what was published of its progress.
    published: Option<Entity<Published>>,
    /// The line of the sections moves where they have no room, and the menu behind it is open or not.
    strip: ScrollHandle,
    more: bool,
    /// How much room it has at the right of the list, or in a window of its own.
    pub room: Pixels,
    _heard: [Subscription; 4],
}

impl Dashboard {
    pub fn new(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = cx.new(|cx| Prefs::new(&id, cx));
        let goal = cx.new(|cx| Goal::new(id, cx));
        let work = cx.new(|cx| Work::new(goal.clone(), prefs.clone(), cx));
        let heard = [
            cx.observe_in(&goal, window, |this, _, window, cx| {
                this.arrives(window, cx);
                cx.notify();
            }),
            cx.subscribe(&goal, |this, goal, said, cx| match said {
                goal::Said::Gone => {
                    let id = goal.read(cx).id.clone();
                    this.sections.clear();
                    (this.progress, this.graph) = (None, None);
                    if this.published.is_none() {
                        this.published = Some(cx.new(|cx| Published::new(id, cx)));
                    }
                    cx.notify();
                }
                goal::Said::Saved => {}
            }),
            cx.observe(&work, |_, _, cx| cx.notify()),
            cx.observe(&prefs, |_, _, cx| cx.notify()),
        ];
        Self {
            goal,
            work,
            section: SECTIONS[0],
            sections: HashMap::new(),
            progress: None,
            graph: None,
            material: None,
            task: None,
            event: None,
            published: None,
            strip: ScrollHandle::new(),
            more: false,
            room: px(0.),
            _heard: heard,
        }
    }
    /// The project was read: what waited for it is opened, and somebody who has access again sees it again.
    fn arrives(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.goal.read(cx).ready().is_none() {
            return;
        }
        if self.published.take().is_some() {
            self.prepare(window, cx);
        }
        self.show_material(window, cx);
        self.show_task(window, cx);
        self.show_event(window, cx);
    }
    /// An event of the project that a link leads to opens over its day.
    fn show_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let Some((day, event, occurrence)) = self.event.take() else {
            return;
        };
        let linked = goal.of(Kind::Event);
        if linked.iter().any(|one| one.resource.id == event) && days::there(&self.goal, cx) {
            let occurrence = occurrence.as_deref();
            days::look(&self.goal, &event, occurrence, day, window, cx);
        }
    }
    pub fn id(&self, cx: &App) -> String {
        self.goal.read(cx).id.clone()
    }
    pub fn called(&self, cx: &App) -> SharedString {
        let published = self.published.as_ref();
        if let Some(title) = published.and_then(|one| one.read(cx).title()) {
            return title;
        }
        let goal = self.goal.read(cx).ready();
        goal.map_or_else(
            || cx.text("projects.nav.goals"),
            |goal| goal.title.clone().into(),
        )
    }
    /// Whether the schedule or the graph asks for the whole window.
    pub fn wide(&self, cx: &App) -> bool {
        self.goal.read(cx).wide && ["progress", "graph"].contains(&self.section)
    }
    pub fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = route.get("section").unwrap_or_default();
        let known = SECTIONS.iter().chain(&MORE).find(|one| **one == wanted);
        let day = route.get("on").and_then(|day| day.parse().ok());
        let (view, task) = (route.get("view"), route.get("task"));
        let is_schedule = day.is_some() || view.is_some() || task.is_some();
        self.section = known.copied().unwrap_or(SECTIONS[usize::from(is_schedule)]);
        if self.published.is_some() {
            // The access may have changed since it was looked at last.
            self.goal.update(cx, Goal::read);
        } else {
            self.prepare(window, cx);
        }
        if let (Some(day), Some(progress)) = (day, &self.progress) {
            progress.update(cx, |progress, cx| progress.show_day(day, cx));
            self.event = route.get("event").map(|event| {
                let occurrence = route.get("occurrence").map(str::to_owned);
                (day, event.to_owned(), occurrence)
            });
            self.show_event(window, cx);
        }
        if let Some(view) = view {
            self.work.update(cx, |work, cx| work.open_shared(view, cx));
        }
        if let (Some(key), Some(graph)) = (route.get("focus"), &self.graph) {
            graph.update(cx, |graph, cx| graph.focus(key, cx));
        }
        self.material = route.get("material").map(str::to_owned);
        self.show_material(window, cx);
        self.task = task.map(str::to_owned);
        self.show_task(window, cx);
        let shown = self.shown(cx);
        if let Some(at) = shown.iter().position(|one| *one == self.section) {
            self.strip.scroll_to_item(at);
        }
        cx.notify();
    }
    /// Makes the section that is shown, once.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let section = self.section;
        if self.sections.contains_key(section) {
            return;
        }
        let goal = self.goal.clone();
        let view: AnyView = match section {
            "communication" => cx.new(|cx| Communication::new(goal, window, cx)).into(),
            "people" => cx.new(|cx| Team::new(goal, cx)).into(),
            "progress" => {
                let progress = cx.new(|cx| Progressing::new(self.work.clone(), window, cx));
                self.progress = Some(progress.clone());
                progress.into()
            }
            "approvals" => cx.new(|cx| Requests::new(goal, cx)).into(),
            "graph" => {
                let graph = cx.new(|cx| Graph::new(goal, window, cx));
                self.graph = Some(graph.clone());
                graph.into()
            }
            "related" => cx.new(|cx| Links::new(goal, Which::Related, cx)).into(),
            "reference" => cx.new(|cx| Links::new(goal, Which::Reference, cx)).into(),
            "automation" => cx.new(|cx| Links::new(goal, Which::Automation, cx)).into(),
            "review" => cx.new(|cx| Review::new(goal, window, cx)).into(),
            _ => cx.new(|cx| Overview::new(goal, window, cx)).into(),
        };
        self.sections.insert(section, view);
    }
    fn show_material(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goal) = self.goal.read(cx).ready() else {
            return;
        };
        let Some(id) = self.material.take() else {
            return;
        };
        // Only what the project kept is shown over it.
        let kept = |one: &&Binding| one.id == id && one.retained.unwrap_or(false);
        if let Some(binding) = goal.bindings.iter().find(kept).cloned() {
            window.defer(cx, move |window, cx| kept::show(&binding, None, window, cx));
        }
    }

    fn show_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.goal.read(cx).ready().is_none() {
            return;
        }
        let Some(id) = self.task.take() else { return };
        let work = self.work.clone();
        window.defer(cx, move |window, cx| details::open(&work, &id, window, cx));
    }
    /// What the person keeps in the line, in the order they put it there.
    fn pinned(&self, cx: &App) -> Vec<&'static str> {
        let prefs = self.work.read(cx).prefs.read(cx);
        let kept = prefs.value().and_then(|own| own.pinned_tabs.clone());
        let known = |one: String| MORE.into_iter().find(|section| *section == one);
        kept.unwrap_or_default()
            .into_iter()
            .filter_map(known)
            .collect()
    }
    fn shown(&self, cx: &App) -> Vec<&'static str> {
        SECTIONS.into_iter().chain(self.pinned(cx)).collect()
    }
    fn pin(&mut self, section: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let prefs = self.work.read(cx).prefs.clone();
        prefs.update(cx, |prefs, cx| {
            let change = |own: &mut Own| {
                let kept = own.pinned_tabs.get_or_insert_default();
                match kept.iter().position(|one| one == section) {
                    Some(at) => drop(kept.remove(at)),
                    None => kept.push(section.to_owned()),
                }
            };
            prefs.change(change, window, cx, |_, _, _| {});
        });
    }

    /// Its head at the right of the list, or the bar of a window of its own. Where there is room, its sections stand
    /// in it, beside the name.
    pub fn head(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let name = self.called(cx);
        let mut head = Head::of("projects", name.clone());
        let goal = self.goal.read(cx).ready();
        if let Some(goal) = goal.filter(|_| self.published.is_none()) {
            let state = (state_text(&goal.state, cx), tone_of(&goal.state));
            if self.room < px(ONE_LINE) {
                // Over the tasks a small room is for the name and what can be done.
                if self.section != "progress" || self.room > px(TIGHT) {
                    head.badges.push(state);
                }
            } else {
                let share = if self.section == "progress" {
                    0.26
                } else {
                    0.36
                };
                let badge = (self.room >= px(WHOLE)).then(|| cards::state(state.0, state.1, cx));
                let front = row()
                    .flex_none()
                    .max_w(self.room * share)
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            .min_w_0()
                            .text_size(px(16.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(cut(name.clone()))
                            .named(format!("name {name}")),
                    )
                    .children(badge.map(Styled::flex_none));
                let line = div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(22.))
                    .bg(cx.paint().outline_variant);
                let field = row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(16.))
                    .child(front)
                    .child(line)
                    .child(self.draw_sections(&goal, true, cx));
                head.field = Some(field.into_any_element());
            }
            head.actions = self.actions(&goal, cx);
            head.route = Some(place(&goal.id, self.section));
        }
        head.draw(self.room, window, cx)
    }
    fn actions(&self, goal: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut all = vec![];
        if self.section == "progress"
            && let Some(progress) = self.progress.clone()
        {
            all.extend(progress.update(cx, |progress, cx| progress.head(self.room, cx)));
        }
        all.push(self.draw_access(goal, cx));
        all.push(self.draw_menu(goal, cx));
        all
    }
    /// Who may open the project: the first faces, and the button that shows and changes all of it.
    fn draw_access(&self, goal: &Project, cx: &App) -> AnyElement {
        let paint = cx.paint();
        let is_schedule = self.section == "progress";
        let label = cx.text(if goal.manages() {
            "projects.workspace.shareButton"
        } else {
            "projects.workspace.accessButton"
        });
        let goal_of = self.goal.clone();
        let open = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            share::open(&goal_of, window, cx);
        };
        let hint = cx.text("projects.workspace.participantsHeading");
        if self.room < px(SMALL) {
            let sign = hinted_button("share-project", "share", label, hint);
            return sign
                .on_click(open)
                .named("share-project")
                .into_any_element();
        }
        let people = people_of(goal);
        let has_faces = self.room >= px(WHOLE) || (self.room < px(ONE_LINE) && !is_schedule);
        let faces = people.iter().take(FACES).enumerate().map(|(at, one)| {
            let face = face_of(("who", at), (&one.id, &one.name), None, 24., cx);
            // Each lies a little over the one before, with a line of the ground between them.
            div()
                .when(at > 0, |face| face.ms(px(-6.)))
                .rounded_full()
                .border_2()
                .border_color(paint.surface)
                .child(face)
        });
        let faces = has_faces.then(|| row().children(faces.collect::<Vec<_>>()));
        let more = people.len().saturating_sub(FACES);
        let more = (more > 0 && has_faces).then(|| quiet(format!("+{more}"), cx));
        let button = base_button("share-project")
            .ghost()
            .h(px(32.))
            .px(px(8.))
            .children(more)
            .child(symbol("share").size(px(14.)));
        let button = if is_schedule {
            button.accessibility_label(label)
        } else {
            button.font_weight(MEDIUM).worded(label)
        };
        row()
            .flex_none()
            .h(px(34.))
            .ps(px(if has_faces { 6. } else { 0. }))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .children(faces)
            .child(button.tip(hint).on_click(open).named("share-project"))
            .into_any_element()
    }
    /// What may be done with all of the project, in the page's order.
    fn draw_menu(&self, goal: &Project, cx: &App) -> AnyElement {
        let (owns, manages, active) = (goal.owner_id == me(cx), goal.manages(), goal.active());
        let (edits, id) = (goal.editable(), goal.id.clone());
        let removes = owns && goal.state == "archived" && goal.keeps() != Some(true);
        let role = goal.person(&me(cx)).map(|one| one.role.clone());
        let (title, entity) = (SharedString::from(&goal.title), self.goal.clone());
        let button = icon_button(
            "project-more",
            "more_horiz",
            cx.text("projects.workspace.actions"),
        );
        let menu = button.dropdown_menu(move |menu, _, cx| {
            let act = |name: &'static str,
                       icon: &'static str,
                       then: fn(&Entity<Goal>, &mut Window, &mut App)| {
                let goal = entity.clone();
                let label = match name {
                    "edit-project" => "projects.edit",
                    "delete-project" => "projects.delete",
                    "make-report" => "projects.workspace.generateReportCta",
                    "archive-project" => "projects.archive",
                    _ => "projects.reopen",
                };
                menu_item(name, icon, cx.text(label))
                    .on_click(move |_, window, cx| then(&goal, window, cx))
            };
            let (title, role) = (title.clone(), role.clone());
            let about = PopupMenuItem::element(move |_, cx| {
                let role = role
                    .as_deref()
                    .map(|role| plain_chip(role_text(role, cx), cx));
                row()
                    .w_full()
                    .py(px(4.))
                    .gap(px(8.))
                    .text_size(px(13.))
                    .text_color(cx.paint().on_surface)
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::BOLD)
                            .says(title.clone()),
                    )
                    .children(role)
            });
            let mut menu = menu
                .min_w(px(252.))
                .max_w(px(320.))
                .item(about.disabled(true))
                .separator();
            if manages && active {
                menu = menu.item(act("edit-project", "edit", change));
            }
            if removes {
                menu = menu.item(act("delete-project", "", actions::remove));
            }
            if edits {
                menu = menu.item(act("make-report", "web", report::open));
            }
            if manages && active {
                menu = menu.item(act("archive-project", "archive", actions::archive));
            }
            if manages && !active {
                menu = menu.item(act("reopen-project", "refresh", actions::reopen));
            }
            if !owns && !edits {
                let (id, words) = (id.clone(), cx.text("projects.workspace.shareCopyLink"));
                let copy = menu_item("copy-project-link", "content_copy", words);
                menu = menu
                    .item(copy.on_click(move |_, window, cx| share::copy_link(&id, window, cx)));
            }
            menu
        });
        let menu = div().relative().child(menu).named("project-more");
        menu.into_any_element()
    }

    /// The sections: those everybody has, those the person keeps, and the rest behind a menu, which has the name of the
    /// open one where that is not in the line.
    fn draw_sections(&self, goal: &Project, tall: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let high = if tall { 56. } else { 39. };
        // The sections everybody has and the open one fit beside each other in the least room, too.
        let gap = if self.room < px(NARROW) { 10. } else { 20. };
        let shown = self.shown(cx);
        let each = shown.iter().map(|section| {
            let to = place(&goal.id, section);
            let label = cx.text(&format!("projects.nav.{section}"));
            tab(*section, label, self.section == *section, cx)
                .h(px(high))
                .when(tall, |tab| tab.border_b_3())
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("section {section}"))
        });
        let extra = !shown.contains(&self.section);
        let label = if extra {
            cx.text(&format!("projects.nav.{}", self.section))
        } else {
            cx.text("projects.nav.more")
        };
        let ink = if extra {
            paint.primary
        } else {
            paint.on_surface_variant
        };
        let view = cx.entity();
        let trigger = small_button("more-sections")
            .ghost()
            .text_color(ink)
            .px(px(6.))
            .child(
                row()
                    .gap(px(5.))
                    .text_size(px(14.))
                    .says(label.clone())
                    .child(symbol("keyboard_arrow_down").size(px(16.))),
            )
            .accessibility_label(label);
        let menu = Popover::new("all-sections")
            .anchor(Anchor::TopLeft)
            .open(self.more)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.more = *open;
                cx.notify();
            }))
            .p(px(4.))
            .trigger(trigger)
            .content(move |_, _, cx| view.update(cx, |this, cx| this.draw_more(cx)));
        // The menu stands in the line like the tabs beside it, and is underlined like them.
        let menu = row()
            .relative()
            .flex_none()
            .h(px(high))
            .mx(px(-6.))
            .map(|menu| {
                if tall {
                    menu.border_b_3()
                } else {
                    menu.border_b_2()
                }
            })
            .border_color(if extra { ink } else { transparent_black() })
            .child(menu)
            .named("more-sections");
        // In a small room the sections move under the pointer, and the menu stays.
        let strip = tabs(cx)
            .flex_shrink_1()
            .min_w_0()
            .h(px(high))
            .px_0()
            .gap(px(gap))
            .border_b_0()
            // On a line of its own it takes the room, and the menu stands at the other edge.
            .when(!tall, Styled::flex_1)
            .in_order()
            .overflow_x_scroll()
            .track_scroll(&self.strip)
            .children(each.collect::<Vec<_>>());
        let line = row().min_w_0().gap(px(gap)).child(strip).child(menu);
        if tall {
            return line.flex_1().occlude().into_any_element();
        }
        line.flex_none()
            .w_full()
            .px(px(16.))
            .border_b_1()
            .border_color(paint.outline_variant)
            .into_any_element()
    }
    /// Every section a person may keep in the line, with the pin that keeps it.
    fn draw_more(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let pinned = self.pinned(cx);
        let prefs = self.work.read(cx).prefs.read(cx);
        let (known, error) = (prefs.value().is_some(), prefs.error.clone());
        let id = self.id(cx);
        let lines = MORE.map(|section| {
            let label = cx.text(&format!("projects.nav.{section}"));
            let (here, kept) = (self.section == section, pinned.contains(&section));
            let to = place(&id, section);
            let entry = row()
                .id(section)
                .role(gpui::Role::MenuItem)
                .aria_label(label.clone())
                .relative()
                .flex_1()
                .min_w_0()
                .min_h(px(40.))
                .px(px(12.))
                .gap(px(6.))
                .justify_between()
                .rounded(px(6.))
                .when(here, |entry| {
                    entry.bg(paint.surface_tonal).text_color(paint.primary)
                })
                .hover(|entry| entry.bg(paint.surface_tonal).text_color(paint.primary))
                .pressed(paint.focus_ring)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.more = false;
                    open(to.clone(), window, cx);
                    cx.notify();
                }))
                .says(label.clone())
                .children(here.then(|| symbol("check").size(px(16.))))
                .named(format!("section {section}"));
            let words = if kept {
                "projects.nav.unpin"
            } else {
                "projects.nav.pin"
            };
            let words = cx.text_with(words, &[("tab", label.into())]);
            // One that is not kept lies askew, as a pin does that holds nothing.
            let sign = symbol("keep").size(px(18.));
            let sign = if kept {
                sign
            } else {
                sign.rotate(percentage(35. / 360.))
            };
            let pin = icon_mark(format!("pin {section}"), sign, words)
                .size(px(36.))
                .rounded_full()
                .disabled(!known)
                .text_color(if kept {
                    paint.primary
                } else {
                    paint.on_surface_variant
                })
                .when(kept, |pin| pin.bg(paint.surface_tonal))
                .on_click(cx.listener(move |this, _, window, cx| this.pin(section, window, cx)))
                .named(format!("pin {section}"));
            row().gap(px(4.)).child(entry).child(pin)
        });
        let error = error.map(|error| {
            let words = div().px(px(12.)).py(px(8.)).text_size(px(13.));
            words.text_color(paint.error).says(error)
        });
        column()
            .w(px(264.))
            .text_size(px(14.))
            .children(lines)
            .children(error)
            .into_any_element()
    }

    /// What the project is for, as its people wrote it, and until when. It stands over every section but the schedule,
    /// which needs the room.
    fn draw_about(&self, goal: &Project, cx: &App) -> Option<Div> {
        let about = goal.summary.as_deref().unwrap_or_default();
        // Its lines run on: under the head it is one sentence after the other.
        let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
        let about = Some(about).filter(|words| !words.is_empty());
        let due = goal.deadline().map(|at| {
            let when = [("when", on_day(at, cx).into())];
            let words = cx.text_with("projects.workspace.deadlineDue", &when);
            plain_chip(words, cx)
                .h(px(22.))
                .rounded_full()
                .gap(px(4.))
                .against()
                .child(symbol("schedule").size(px(14.)))
        });
        (about.is_some() || due.is_some()).then(|| {
            row()
                .flex_wrap()
                .gap_x(px(12.))
                .gap_y(px(6.))
                .children(about.map(|words| {
                    div()
                        .max_w_full()
                        .text_color(cx.paint().on_surface_variant)
                        .says(words)
                }))
                .children(due)
        })
    }
    /// Leads from what is connected with the project to all of these projects at once.
    fn draw_team_way(&self, goal: &Project, cx: &App) -> AnyElement {
        let to = Route::of(["projects", "team", goal.id.as_str()]);
        let way = bare(small_button("team-overview"), cx)
            .worded(cx.text("projects.pulse.link"))
            .child(glyph("chevron_right").size(px(16.)))
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .named("team-overview");
        row().ms(px(-10.)).child(way).into_any_element()
    }
}
fn tone_of(state: &str) -> Tone {
    match state {
        "active" => Tone::Good,
        "archived" => Tone::Plain,
        _ => Tone::Bad,
    }
}
impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let apart = apart::is_apart(window, cx);
        let room = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.room, room.width) != room.width {
                let goal = this.goal.clone();
                goal.update(cx, |goal, cx| goal.stands_in(room.width, cx));
                cx.notify();
            }
        };
        let page = column()
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .text_color(cx.paint().on_surface)
            .child(measured(room, cx));
        let wide = self.wide(cx);
        let page = page.children((!apart && !wide).then(|| self.head(window, cx)));
        if let Some(published) = self.published.clone() {
            return page.child(plain(cx).child(sheet(
                "published",
                vec![],
                Some(published.into()),
                false,
            )));
        }
        let goal = match &self.goal.read(cx).record {
            Loaded::Waiting => return page.child(waiting_rows(8)),
            Loaded::Failed(error) => {
                let error = error.clone();
                let again =
                    cx.listener(|this, _, _, cx| this.goal.update(cx, |goal, cx| goal.read(cx)));
                return page.child(failed(&error, again, cx));
            }
            Loaded::Ready(goal) => goal.clone(),
        };
        let section = self.sections.get(self.section).cloned();
        let fit = self.section == "progress" && self.work.read(cx).view.layout == "list";
        if wide {
            let narrow = cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.goal.update(cx, |goal, cx| goal.widen(false, cx));
                }
            });
            return page
                .on_key_down(narrow)
                .child(sheet(self.section, vec![], section, fit));
        }
        let sections = (self.room < px(ONE_LINE)).then(|| self.draw_sections(&goal, false, cx));
        let mut above: Vec<AnyElement> = vec![];
        if self.section != "progress" {
            let about = self.draw_about(&goal, cx);
            above.extend(about.map(IntoElement::into_any_element));
        }
        if self.section == "related" {
            above.push(self.draw_team_way(&goal, cx));
        }
        page.children(sections)
            .child(plain(cx).child(sheet(self.section, above, section, fit)))
    }
}

/// The ground of the sections. It is the page's, on which the cards of the overview have colors of their own.
fn plain(cx: &App) -> Div {
    ground(cx).bg(cx.paint().surface)
}
/// The section that is open, under the head: both begin at the same edge. Under its last line stays room, so that a
/// message in the corner never lies over its buttons.
fn sheet(name: &str, above: Vec<AnyElement>, section: Option<AnyView>, fit: bool) -> Div {
    // The graph goes down to the edge itself.
    let below = if name == "graph" { 16. } else { 88. };
    let page = page(f32::MAX)
        .pb(px(below))
        .when(fit, |page| page.h_full().min_h_0().pt(px(8.)).pb(px(10.)))
        .children(above)
        .children(section);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .map(|sheet| {
            if fit {
                sheet.overflow_hidden().child(page)
            } else {
                sheet.child(div().size_full().overflow_y_scrollbar().child(page))
            }
        })
        .named(format!("project {name}"))
}
