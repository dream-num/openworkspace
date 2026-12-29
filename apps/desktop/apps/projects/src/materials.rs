//! The files of the project: what was linked, at which version, and what became of it.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, scroll::ScrollableElement};
use ows_api::{Value, projects::project_get::Binding};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, When, Words,
    drive::ask_files,
    kind, open,
    parts::{
        Ask, Pressed, Worded, bare, column, confirm, field, glyph, measured, quiet, row,
        small_button, tiny_button, waiting,
    },
    pick::choice_button,
    picture,
    start::cover,
    tip::Tip,
    workspace::open_in_browser,
};
use serde_json::json;

use crate::{
    bits::{exactly, place, small},
    files::{self, Source, Standing, pin, pinned, standing},
    goal::{Bind, Goal, Record, bound},
    kept,
    sources::{FILE, ms},
};

/// How wide a card is at the least, and what parts one from the next.
const LEAST: f32 = 172.;
const APART: f32 = 14.;

pub struct Materials {
    goal: Entity<Goal>,
    /// How wide the page is, as it was drawn last.
    room: f32,
    _heard: Subscription,
}

impl Materials {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let heard = cx.observe(&goal, |_, _, cx| cx.notify());
        Self {
            goal,
            room: 0.,
            _heard: heard,
        }
    }
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = cx.text("projects.choose");
        ask_files(
            title,
            false,
            &[],
            vec![],
            window,
            cx,
            |this, files, window, cx| {
                let Some(file) = files.into_iter().next() else {
                    return;
                };
                // The first dialog closes once this has returned, and would take the second with it.
                let goal = this.goal.clone();
                window.defer(cx, move |window, cx| {
                    version(&goal, file.id, file.name, window, cx);
                });
            },
        );
    }
    fn unlink(
        &mut self,
        binding: Binding,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let goal = self.goal.clone();
        confirm(
            cx.text("projects.unlink"),
            name,
            cx.text("projects.unlink"),
            true,
            move |window, cx| goal.update(cx, |goal, cx| goal.unlink(&binding, window, cx)),
            window,
            cx,
        );
    }

    fn draw_card(
        &self,
        binding: &Binding,
        held: bool,
        wide: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let goal = self.goal.read(cx);
        let id = binding.resource.id.clone();
        let source = goal.files.ready().and_then(|files| files.get(&id)).cloned();
        let reading = goal.files.ready().is_none();
        let editable = goal.ready().is_some_and(|goal| goal.editable());
        let name = source
            .as_ref()
            .map(|source| source.name.clone())
            .or(binding.title.clone())
            .unwrap_or_else(|| cx.text("projects.file").to_string());
        let added = ms(&binding.added_at);
        let date = added.map(|at| cx.clock().dated(cx.clock().at(at).date()));
        let date: SharedString = date.unwrap_or_default().into();
        let detail = match pin(binding).filter(|_| source.is_some()) {
            Some(number) => cx.text_with(
                "projects.linked",
                &[("revision", number.into()), ("date", date.into())],
            ),
            None => cx.text_with("projects.added", &[("date", date.into())]),
        };
        let how = source.as_ref().map(|source| standing(binding, source));
        let is_kept = binding.retained.unwrap_or(false);
        let of = source.as_ref().map_or("upload", |source| &source.kind);
        let kind = kind::of(of, &name).to_owned();
        let like = kind::like(&kind).to_owned();
        let picture = source.as_ref().filter(|_| how == Some(Standing::Same));
        let picture = picture.and_then(|source| cover_of(&id, &like, source));
        let picture = picture.and_then(|path| picture::picture(&path, window, cx));
        let inside = match picture {
            Some(picture) => cover::kept(&like, picture, true),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(kind::mark(&kind, 40., cx)),
        };
        let act = |label: &str, what: &str, cx: &App| {
            bare(
                tiny_button(SharedString::from(format!("{what} {}", binding.id))),
                cx,
            )
            .px(px(6.))
            .child(div().text_size(px(12.)).says(cx.text(label)))
            .accessibility_label(cx.text(label))
        };
        let graph = |cx: &App| {
            let focus = json!([FILE, id]).to_string();
            let to = place(&binding.project_id, "graph").with("focus", focus);
            act("projects.plan.relations", "ties", cx)
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("ties {name}"))
                .into_any_element()
        };
        let latest = |cx: &App| {
            let to = Route::of(["file", id.as_str()]);
            act("projects.latest", "open", cx)
                .on_click(move |_, window, cx| open(to.clone(), window, cx))
                .named(format!("open {name}"))
                .into_any_element()
        };
        let view = match how {
            Some(Standing::Same) => Some(("projects.view", View::Now)),
            Some(Standing::Behind(number)) => Some(("projects.pinned", View::At(number))),
            Some(Standing::Kept) | None if is_kept => Some(("projects.pinned", View::Kept)),
            _ => None,
        };
        let mut acts: Vec<AnyElement> = vec![];
        match &view {
            _ if reading => acts.push(
                div()
                    .w_full()
                    .h(px(3.))
                    .child(waiting(cx))
                    .into_any_element(),
            ),
            Some((label, view)) => {
                let what = if *view == View::Now { "open" } else { "linked" };
                let (view, of) = (*view, binding.clone());
                acts.push(
                    act(label, what, cx)
                        .on_click(move |_, window, cx| view.open(&of, window, cx))
                        .named(format!("{what} {name}"))
                        .into_any_element(),
                );
            }
            None => acts.push(small(cx.text("projects.unavailable"), false, cx).into_any_element()),
        }
        if let Some(source) = &source {
            acts.push(graph(cx));
            if how != Some(Standing::Same) {
                acts.push(latest(cx));
            }
            // Only what both sides of a comparison can be drawn of is compared, and what is not drawn here is
            // compared in the browser.
            let compares = how == Some(Standing::Kept) && is_kept && !source.native;
            if compares && kept::is_drawn(&name) {
                let (of, source) = (binding.clone(), source.clone());
                acts.push(
                    act("projects.compare", "compare", cx)
                        .on_click(move |_, window, cx| kept::show(&of, Some(&source), window, cx))
                        .named(format!("compare {name}"))
                        .into_any_element(),
                );
            } else if matches!(how, Some(Standing::Behind(_)))
                || (compares && kind::viewer("", &name) == kind::Viewer::Pdf)
            {
                let at = Route::of(["projects", "p", &binding.project_id]);
                let at = at.with("material", &binding.id);
                acts.push(
                    act("projects.compare", "compare", cx)
                        .icon(glyph("open_in_new").size(px(12.)))
                        .on_click(move |_, _, cx| open_in_browser(&at, cx))
                        .named(format!("compare {name}"))
                        .into_any_element(),
                );
            }
        }
        if editable && !(held && is_kept) {
            let (binding, called) = (binding.clone(), name.clone());
            acts.push(div().flex_1().into_any_element());
            acts.push(
                act("projects.unlink", "unlink", cx)
                    .text_color(paint.on_surface_variant)
                    .disabled(self.goal.read(cx).busy)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.unlink(binding.clone(), called.clone(), window, cx);
                    }))
                    .named(format!("unlink {name}"))
                    .into_any_element(),
            );
        }
        let title = row()
            .h(px(44.))
            .px(px(6.))
            .gap(px(9.))
            .child(kind::mark(&kind, 18., cx))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(MEDIUM)
                    .child(ows_ui::cut::cut(name.clone())),
            );
        let high = (wide * 0.52).clamp(114., 206.);
        let inside = div()
            .h(px(high))
            .overflow_hidden()
            .rounded(px(4.))
            .border_1()
            .border_color(paint.card_outline)
            // Paper is white in the dark too.
            .bg(gpui::white())
            .child(inside);
        let face = column()
            .id(SharedString::from(format!("face {}", binding.id)))
            .rounded(px(8.))
            .border_2()
            .border_color(gpui::transparent_black())
            .child(title)
            .child(inside);
        let face = match view {
            Some((_, view)) => {
                let of = binding.clone();
                face.aria_label(name.clone())
                    .hover(|face| face.border_color(paint.primary))
                    .pressed(paint.focus_ring)
                    .on_click(move |_, window, cx| view.open(&of, window, cx))
            }
            None => face,
        };
        let when = added.map(|at| exactly(at, cx)).unwrap_or_default();
        let detail = div()
            .id(SharedString::from(format!("added {}", binding.id)))
            .mx(px(6.))
            .mt(px(8.))
            .mb(px(4.))
            .child(quiet(detail, cx))
            .tip(when);
        column()
            .relative()
            .w(px(wide))
            .flex_none()
            .px(px(6.))
            .pb(px(8.))
            .rounded(px(8.))
            .bg(paint.card)
            .child(face)
            .child(detail)
            .child(row().flex_wrap().gap(px(4.)).children(acts))
            .named(format!("material {name}"))
            .into_any_element()
    }
}
/// What opens when somebody wants to see a file as it was linked.
#[derive(Clone, Copy, PartialEq)]
enum View {
    /// The file as it is now, which is as it was linked.
    Now,
    /// Its editor, at the revision with this number.
    At(i64),
    /// What the project kept of it.
    Kept,
}
impl View {
    fn open(self, binding: &Binding, window: &mut Window, cx: &mut App) {
        let file = Route::of(["file", binding.resource.id.as_str()]);
        match self {
            Self::Now => open(file, window, cx),
            Self::At(number) => {
                let at = file.with("viewSnapshot", "1");
                open(at.with("nativeRevision", number.to_string()), window, cx);
            }
            Self::Kept => kept::show(binding, None, window, cx),
        }
    }
}
/// Where the workspace has the picture of a file: its first page, or what it is itself.
fn cover_of(id: &str, like: &str, source: &Source) -> Option<String> {
    let id = ows_ui::route::encode(id);
    let what = match like {
        "image" if source.kind == "upload" => "content",
        "doc" | "smartdoc" | "sheet" | "slide" | "base" | "board" | "pdf" => "cover",
        _ => return None,
    };
    Some(format!(
        "/workspace-api/files/{id}/{what}?v={}",
        source.saved
    ))
}
impl Render for Materials {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(goal) = self.goal.read(cx).ready() else {
            return column();
        };
        let files = goal.files().into_iter().cloned().collect::<Vec<_>>();
        let held = goal.keeps() == Some(true);
        let add = goal.editable().then(|| {
            bare(small_button("add-file"), cx)
                .icon(glyph("note_add").size(px(18.)))
                .worded(cx.text("projects.add"))
                .disabled(self.goal.read(cx).busy)
                .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
                .named("add-file")
        });
        let count = (!files.is_empty()).then(|| quiet(files.len().to_string(), cx));
        let title = row()
            .gap(px(8.))
            .text_size(px(16.))
            .line_height(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .says(cx.text("projects.files"))
            .children(count);
        let some = held && files.iter().any(|file| file.retained.unwrap_or(false));
        let body = if files.is_empty() {
            quiet(cx.text("projects.noFiles"), cx)
                .py(px(8.))
                .text_size(px(13.))
        } else {
            // Three stand in a line where each of them has room for its name.
            let beside = ((self.room + APART) / (LEAST + APART))
                .floor()
                .clamp(1., 3.);
            let wide = ((self.room - (beside - 1.) * APART) / beside).floor();
            let cards = files
                .iter()
                .map(|file| self.draw_card(file, held, wide, window, cx));
            column().child(
                row()
                    .max_h(px(560.))
                    .overflow_y_scrollbar()
                    .items_start()
                    .flex_wrap()
                    .gap(px(APART))
                    .children(cards.collect::<Vec<_>>()),
            )
        };
        let room = |this: &mut Self, room: gpui::Size<gpui::Pixels>, cx: &mut Context<Self>| {
            let now = f32::from(room.width);
            if std::mem::replace(&mut this.room, now) != now {
                cx.notify();
            }
        };
        column()
            .relative()
            .gap(px(8.))
            .child(measured(room, cx))
            .child(
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(title)
                    .children(add),
            )
            .children(some.then(|| quiet(cx.text("projects.head.protected"), cx)))
            .child(body)
            .named("project-files")
    }
}

/// Asks at which of its versions a file is linked.
struct Versions {
    name: String,
    source: Loaded<Option<Source>>,
    chosen: i64,
}
fn version(goal: &Entity<Goal>, id: String, name: String, window: &mut Window, cx: &mut App) {
    let versions = cx.new(|cx| {
        let wanted = id.clone();
        cx.work(
            move |api| files::read(&api, &wanted),
            |this: &mut Versions, source, _| {
                this.chosen = source.as_ref().map(|one| one.current).unwrap_or_default();
                this.source = Loaded::Ready(source);
            },
        );
        Versions {
            name,
            source: Loaded::Waiting,
            chosen: 0,
        }
    });
    let (goal, shown, asked) = (goal.clone(), versions.clone(), versions.clone());
    Ask::new(cx.text("projects.add"), cx.text("projects.link"))
        .width(460.)
        .ready(move |cx| matches!(asked.read(cx).source, Loaded::Ready(Some(_))))
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                let versions = versions.read(cx);
                let Some(Some(source)) = versions.source.ready() else {
                    return false;
                };
                let pin = pinned(source, versions.chosen);
                goal.update(cx, |goal, cx| {
                    let mut input = bound(&goal.id, &goal.workspace(), (FILE, "supporting"), &id);
                    if let (Value::Object(input), Value::Object(pin)) = (&mut input, pin) {
                        input.extend(pin);
                    }
                    goal.change::<Bind>(input, window, cx, |_, _, window, cx| {
                        window.close_dialog(cx);
                    });
                });
                false
            },
            window,
            cx,
        );
}
impl Render for Versions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let choice = match &self.source {
            Loaded::Ready(Some(source)) if source.native => {
                let mut all = vec![(
                    source.current,
                    cx.text_with("projects.current", &[("revision", source.current.into())]),
                )];
                all.extend(source.older.iter().map(|number| {
                    let words = cx.text_with("projects.older", &[("revision", (*number).into())]);
                    (*number, words)
                }));
                let choose =
                    choice_button("file-version", &self.chosen, all, move |number, _, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.chosen = number;
                            cx.notify();
                        });
                    });
                field(cx.text("projects.version"), row().child(choose), cx).into_any_element()
            }
            Loaded::Ready(Some(source)) => {
                let date = exactly(source.saved, cx);
                div()
                    .says(cx.text_with("projects.saved", &[("date", date.into())]))
                    .into_any_element()
            }
            Loaded::Ready(None) => div()
                .text_color(cx.paint().error)
                .says(cx.text("projects.unavailable"))
                .into_any_element(),
            _ => waiting(cx).h(px(40.)).into_any_element(),
        };
        column()
            .gap(px(12.))
            .child(div().font_weight(MEDIUM).says(self.name.clone()))
            .child(choice)
            .child(quiet(cx.text("projects.accessNote"), cx))
    }
}
