//! One project: what it is called and how it stands, what may be done with all of it, and its sections.

use std::collections::HashMap;

use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Div, Entity, IntoElement, KeyDownEvent, Pixels,
    Render, SharedString, Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{button::ButtonVariants, menu::DropdownMenu, scroll::ScrollableElement};
use ows_api::projects::project_get::Project;
use ows_ui::{
    Loaded, MEDIUM, Named, Paints, Route, Words, apart,
    cards::Tone,
    open,
    parts::{
        Worded, column, empty, failed, glyph, icon_button, measured, menu_item, quiet, row,
        small_button, waiting_rows,
    },
    pieces::{ground, page, tab, tabs},
    place::Head,
};

use crate::{
    actions,
    approvals::Requests,
    bits::{face_of, place},
    communication::Communication,
    form,
    goal::{self, Goal, Record, me, name_of, role_text, state_text},
    graph::Graph,
    links::{Links, Which},
    materials::keep_shown,
    overview::Overview,
    prefs::Prefs,
    progress::Progressing,
    report,
    review::Review,
    share,
    team::Team,
    work::Work,
};

pub const SECTIONS: [&str; 6] = [
    "overview",
    "communication",
    "people",
    "progress",
    "approvals",
    "graph",
];
pub const MORE: [&str; 4] = ["related", "reference", "review", "automation"];
/// How many faces stand at the end of the sections, and from how much room on.
const FACES: usize = 4;
const FACES_FROM: f32 = 860.;
/// From how wide the head has the words on its buttons.
const WORDS_FROM: f32 = 600.;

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
    gone: bool,
    /// How much room it has at the right of the list, or in a window of its own.
    pub room: Pixels,
    _heard: [Subscription; 2],
}

impl Dashboard {
    pub fn new(id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = cx.new(|cx| Prefs::new(&id, cx));
        let goal = cx.new(|cx| Goal::new(id, cx));
        let work = cx.new(|cx| Work::new(goal.clone(), prefs, cx));
        let heard = [
            cx.observe_in(&goal, window, |this, _, window, cx| {
                this.show_material(window, cx);
                cx.notify();
            }),
            cx.subscribe(&goal, |this, _, said, cx| match said {
                goal::Said::Gone => {
                    this.gone = true;
                    this.sections.clear();
                    (this.progress, this.graph) = (None, None);
                    cx.notify();
                }
                goal::Said::Saved => {}
            }),
        ];
        Self {
            goal,
            work,
            section: SECTIONS[0],
            sections: HashMap::new(),
            progress: None,
            graph: None,
            material: None,
            gone: false,
            room: px(0.),
            _heard: heard,
        }
    }
    pub fn id(&self, cx: &App) -> String {
        self.goal.read(cx).id.clone()
    }
    pub fn called(&self, cx: &App) -> SharedString {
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
        self.section = known.copied().unwrap_or(if day.is_some() {
            "progress"
        } else {
            SECTIONS[0]
        });
        self.prepare(window, cx);
        if let (Some(day), Some(progress)) = (day, &self.progress) {
            progress.update(cx, |progress, cx| progress.show_day(day, cx));
        }
        if let (Some(key), Some(graph)) = (route.get("focus"), &self.graph) {
            graph.update(cx, |graph, cx| graph.focus(key, cx));
        }
        self.material = route.get("material").map(str::to_owned);
        self.show_material(window, cx);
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
            "communication" => cx.new(|cx| Communication::new(goal, cx)).into(),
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
        if let Some(binding) = goal.bindings.iter().find(|one| one.id == id).cloned() {
            window.defer(cx, move |window, cx| keep_shown(&binding, window, cx));
        }
    }

    /// Its head at the right of the list, or the bar of a window of its own.
    pub fn head(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let mut head = Head::of("projects", self.called(cx));
        let goal = self.goal.read(cx).ready().filter(|_| !self.gone);
        if let Some(goal) = goal {
            let tone = match goal.state.as_str() {
                "active" => Tone::Good,
                "archived" => Tone::Plain,
                _ => Tone::Bad,
            };
            head.badges.push((state_text(&goal.state, cx), tone));
            if let Some(person) = goal.person(&me(cx)) {
                head.badges.push((role_text(&person.role, cx), Tone::Plain));
            }
            head.actions = self.actions(&goal, cx);
            head.route = Some(place(&goal.id, self.section));
        }
        head.draw(self.room, window, cx)
    }
    fn actions(&self, goal: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (owns, manages, active) = (goal.owner_id == me(cx), goal.manages(), goal.active());
        let held = goal.keeps() == Some(true);
        let worded = self.room >= px(WORDS_FROM);
        let shared = self.goal.clone();
        let label = if manages {
            "projects.workspace.shareButton"
        } else {
            "projects.workspace.accessButton"
        };
        let access = icon_button("share-project", "share", cx.text(label))
            .on_click(move |_, window, cx| share::open(&shared, window, cx))
            .named("share-project");
        let changed = self.goal.clone();
        let edit = (manages && active).then(|| {
            icon_button("edit-project", "edit", cx.text("projects.edit"))
                .on_click(move |_, window, cx| change(&changed, window, cx))
                .named("edit-project")
        });
        let told = self.goal.clone();
        let tell = goal.editable().then(|| {
            let words = cx.text("projects.workspace.generateReportCta");
            let tell = if worded {
                let tell = small_button("make-report").primary().icon(glyph("web"));
                tell.worded(words)
            } else {
                icon_button("make-report", "web", words)
            };
            tell.on_click(move |_, window, cx| report::open(&told, window, cx))
                .named("make-report")
        });
        let (entity, id) = (self.goal.clone(), goal.id.clone());
        let removes = owns && goal.state == "archived" && !held;
        let menu = icon_button(
            "project-more",
            "more_vert",
            cx.text("projects.workspace.actions"),
        )
        .dropdown_menu(move |menu, _, cx| {
            let act = |then: fn(&Entity<Goal>, &mut Window, &mut App)| {
                let goal = entity.clone();
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    then(&goal, window, cx)
                }
            };
            let id = id.clone();
            let menu = menu.item(
                menu_item(
                    "copy-project-link",
                    "content_copy",
                    cx.text("projects.workspace.shareCopyLink"),
                )
                .on_click(move |_, window, cx| share::copy_link(&id, window, cx)),
            );
            let menu = menu.when(manages && active, |menu| {
                menu.item(
                    menu_item("archive-project", "archive", cx.text("projects.archive"))
                        .on_click(act(actions::archive)),
                )
            });
            let menu = menu.when(manages && !active, |menu| {
                menu.item(
                    menu_item("reopen-project", "refresh", cx.text("projects.reopen"))
                        .on_click(act(actions::reopen)),
                )
            });
            menu.when(removes, |menu| {
                menu.item(
                    menu_item("delete-project", "delete", cx.text("projects.delete"))
                        .on_click(act(actions::remove)),
                )
            })
        });
        let menu = div().relative().child(menu).named("project-more");
        let mut all: Vec<AnyElement> = vec![];
        all.extend(edit.map(IntoElement::into_any_element));
        all.extend([access.into_any_element(), menu.into_any_element()]);
        all.extend(tell.map(IntoElement::into_any_element));
        all
    }
    /// Who takes part, at the end of the sections.
    fn faces(&self, goal: &Project, cx: &App) -> Option<Div> {
        if self.room < px(FACES_FROM) {
            return None;
        }
        let more = goal.participants.len().saturating_sub(FACES);
        let faces = goal.participants.iter().take(FACES).enumerate();
        let faces = faces
            .map(|(at, one)| face_of(("who", at), (&one.user_id, &name_of(one)), None, 24., cx));
        let faces = row().flex_none().gap(px(4.)).children(faces);
        Some(faces.children((more > 0).then(|| quiet(format!("+{more}"), cx))))
    }
    /// How many of the sections stand in the line. Those that would be cut at its end are in the menu instead,
    /// which has the name of the open one where that is among them.
    fn fits(&self, window: &Window, cx: &App) -> usize {
        let long = |section: &str| {
            let label = cx.text(&format!("projects.nav.{section}"));
            let mut run = window.text_style().to_run(label.len());
            run.font.weight = MEDIUM;
            let text = window.text_system();
            f32::from(text.shape_line(label, px(14.), &[run], None).width)
        };
        let faces = if self.room < px(FACES_FROM) {
            0.
        } else {
            FACES as f32 * 28. + 40.
        };
        let room = f32::from(self.room) - 32. - faces;
        let fit = |count: &usize| {
            let (shown, folded) = SECTIONS.split_at(*count);
            let open = folded.iter().chain(&MORE).find(|one| **one == self.section);
            // The edges of a tab and the gap after it, and the sign at the end of the menu.
            let menu = long(open.copied().unwrap_or("more")) + 24.;
            shown.iter().map(|one| long(one) + 24.).sum::<f32>() + menu <= room
        };
        (2..=SECTIONS.len()).rev().find(fit).unwrap_or(1)
    }
    fn draw_sections(&self, goal: &Project, window: &Window, cx: &App) -> Stateful<Div> {
        let paint = cx.paint();
        let id = goal.id.clone();
        let one = |section: &'static str| {
            let to = place(&id, section);
            let label = cx.text(&format!("projects.nav.{section}"));
            tab(section, label, self.section == section, cx)
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("section {section}"))
        };
        let (shown, folded) = SECTIONS.split_at(self.fits(window, cx));
        let rest: Vec<_> = folded.iter().chain(&MORE).copied().collect();
        let extra = rest.contains(&self.section);
        let label = if extra {
            cx.text(&format!("projects.nav.{}", self.section))
        } else {
            cx.text("projects.nav.more")
        };
        let project = id.clone();
        let more = small_button("more-sections")
            .ghost()
            .text_color(if extra {
                paint.primary
            } else {
                paint.on_surface_variant
            })
            .worded(label)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                rest.iter().fold(menu, |menu, section| {
                    let to = place(&project, section);
                    let icon = match *section {
                        "progress" => "checklist",
                        "approvals" => "approval",
                        "graph" => "radar",
                        "related" => "link",
                        "reference" => "history",
                        "review" => "fact_check",
                        _ => "flowchart",
                    };
                    menu.item(
                        menu_item(
                            format!("section {section}"),
                            icon,
                            cx.text(&format!("projects.nav.{section}")),
                        )
                        .on_click(move |_, window, cx| open(to.clone(), window, cx)),
                    )
                })
            });
        let more = div().relative().child(more).named("more-sections");
        // The menu stands in the line like the tabs beside it, and is underlined like them.
        let more = row()
            .h(px(39.))
            .mx(px(-10.))
            .border_b_2()
            .border_color(if extra {
                paint.primary
            } else {
                gpui::transparent_black()
            })
            .child(more);
        // In a small room the sections move under the pointer.
        tabs(cx)
            .overflow_x_scroll()
            .children(shown.iter().map(|section| one(section)))
            .child(more.flex_none())
            .child(div().flex_1())
            .children(self.faces(goal, cx))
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
        if self.gone {
            let gone = cx.text("projects.workspace.notFound");
            return page.child(empty("folder_special", gone, None, cx));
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
        if wide {
            let narrow = cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.goal.update(cx, |goal, cx| goal.widen(false, cx));
                }
            });
            return page
                .on_key_down(narrow)
                .child(sheet(self.section, f32::MAX, section));
        }
        page.child(self.draw_sections(&goal, window, cx))
            .child(ground(cx).child(sheet(self.section, 1180., section)))
    }
}

/// The section that is open, under the head: both begin at the same edge. Under its last line stays room, so that a
/// message in the corner never lies over its buttons.
fn sheet(name: &str, width: f32, section: Option<AnyView>) -> Div {
    let page = page(width).pb(px(88.)).children(section);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(div().size_full().overflow_y_scrollbar().child(page))
        .named(format!("project {name}"))
}
