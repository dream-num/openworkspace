//! The reminders of a project: at a time, or when a file of it changes.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use jiff::civil::Time;
use ows_api::projects::{self as api, project_watch_list::Watch};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Sides, When, Words,
    parts::{Worded, column, glyph, row, small_button, tiny_button},
    pick::{Day, choice_button, date_field, time_button},
};
use serde_json::{Value, json};

use crate::{
    bits::{badge, on_day, soft_card},
    form::written,
    goal::{Goal, Record, WatchCreate, follow, zone},
    overview::{item, side_head},
    sources::{FILE, ms, stamp},
};

pub struct Reminders {
    goal: Entity<Goal>,
    watches: Loaded<Vec<Watch>>,
    form: Option<Form>,
    _heard: [Subscription; 2],
}
impl Reminders {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            follow(&goal, cx, Self::read),
        ];
        let mut reminders = Self {
            goal,
            watches: Loaded::Waiting,
            form: None,
            _heard: heard,
        };
        reminders.read(cx);
        reminders
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::ProjectWatchListInput {
            project_id: self.goal.read(cx).id.clone(),
            status: None,
        };
        cx.call::<api::ProjectWatchList>(input, |this, answer, _| {
            this.watches.take(answer.map(|answer| answer.watches));
        });
    }
    /// Those that came true and wait for someone to act.
    pub fn due(&self) -> Vec<Watch> {
        let all = self.watches.ready().into_iter().flatten();
        all.filter(|watch| watch.status == "triggered")
            .cloned()
            .collect()
    }
    fn dismiss(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.goal.update(cx, |goal, cx| {
            let input = api::ProjectWatchDismissInput {
                project_id: goal.id.clone(),
                watch_id: id,
            };
            goal.change::<api::ProjectWatchDismiss>(input, window, cx, |_, _, _, _| {});
        });
    }
    fn draw_watch(&self, watch: &Watch, edits: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let is_due = watch.status == "triggered";
        let at = watch.target["triggerAt"].as_str().and_then(ms);
        let kind = cx.text(&format!("projects.workspace.watchKind.{}", watch.kind));
        let status = cx.text(&format!("projects.workspace.watchStatus.{}", watch.status));
        let (ground, ink) = match watch.status.as_str() {
            "triggered" => (paint.error_container, paint.on_error_container),
            "watching" => (paint.success_container, paint.on_success_container),
            _ => (paint.surface_tonal, paint.on_surface_variant),
        };
        let id = watch.id.clone();
        let dismiss = (edits && watch.status == "watching").then(|| {
            tiny_button(SharedString::from(format!("dismiss {id}")))
                .label(cx.text("projects.workspace.dismissWatch"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dismiss(id.clone(), window, cx);
                }))
                .named(format!("dismiss {}", watch.condition_summary))
        });
        let title = div()
            .flex_1()
            .min_w_0()
            .font_weight(MEDIUM)
            .child(watch.condition_summary.clone());
        let top = row()
            .items_start()
            .gap(px(12.))
            .child(title)
            .child(badge(status, ground, ink));
        let under = row()
            .flex_wrap()
            .gap(px(8.))
            .child(badge(kind, paint.surface_tonal, paint.on_surface_variant))
            .children(at.map(|at| div().text_size(px(13.)).child(on_day(at, cx))))
            .children(dismiss);
        item(cx)
            .when(is_due, |item| {
                item.border_s(px(4.)).border_color(paint.error)
            })
            .child(top)
            .child(under)
            .named(format!("reminder {}", watch.condition_summary))
            .into_any_element()
    }
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = match self.form.take() {
            Some(_) => None,
            None => Some(Form::new(window, cx)),
        };
        cx.notify();
    }
    /// The moment the fields say, or the file whose change is waited for.
    fn target(&self, cx: &App) -> Option<(&'static str, Value)> {
        let form = self.form.as_ref()?;
        if form.words.read(cx).value().trim().is_empty() {
            return None;
        }
        if !form.file.is_empty() {
            let target = json!({ "resourceType": FILE, "resourceId": form.file });
            return Some(("file_change", target));
        }
        let day = form.day.read(cx).date().start()?;
        let at = day
            .to_datetime(form.time)
            .to_zoned_datetime(zone(cx))
            .ok()?;
        let at = stamp(at.timestamp().as_millisecond());
        Some(("date", json!({ "triggerAt": at })))
    }
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((kind, target)) = self.target(cx) else {
            return;
        };
        let Some(form) = &self.form else { return };
        let words = form.words.read(cx).value().trim().to_owned();
        let this = cx.entity().downgrade();
        self.goal.update(cx, |goal, cx| {
            let input = json!({
                "projectId": goal.id, "kind": kind, "target": target, "conditionSummary": words,
            });
            goal.change::<WatchCreate>(input, window, cx, move |_, _, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.form = None;
                    cx.notify();
                });
            });
        });
    }
    fn draw_form(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let goal = self.goal.read(cx);
        let is_busy = goal.busy;
        let known = goal.files.ready().cloned().unwrap_or_default();
        let when = (!known.is_empty()).then(|| {
            let mut files = vec![(String::new(), cx.text("projects.watchTime"))];
            files.extend(known.iter().map(|(id, file)| {
                let name = [("name", file.name.clone().into())];
                (id.clone(), cx.text_with("projects.watchChanges", &name))
            }));
            let this = this.clone();
            row().child(choice_button(
                "remind-when",
                &form.file,
                files,
                move |id, _, cx| {
                    let _ = this.update(cx, |this, cx| {
                        if let Some(form) = &mut this.form {
                            form.file = id;
                        }
                        cx.notify();
                    });
                },
            ))
        });
        let time = form.file.is_empty().then(|| {
            let time = time_button("remind-time", Some(form.time), None, move |time, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    if let Some(form) = &mut this.form {
                        form.time = time.unwrap_or(form.time);
                    }
                    cx.notify();
                });
            });
            let label = cx.text("projects.workspace.watchDateLabel");
            let day = Day::new(&form.day)
                .placeholder(label.clone())
                .accessibility_label(label);
            let day = div()
                .relative()
                .flex_1()
                .min_w(px(130.))
                .child(day)
                .named("remind-day");
            row().flex_wrap().gap(px(8.)).child(day).child(time)
        });
        let cancel = small_button("leave-reminder")
            .worded(cx.text("projects.workspace.cancel"))
            .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)))
            .named("leave-reminder");
        let add = small_button("add-reminder")
            .primary()
            .worded(cx.text("projects.workspace.addWatchSubmit"))
            .loading(is_busy)
            .disabled(is_busy || self.target(cx).is_none())
            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
            .named("add-reminder");
        column()
            .relative()
            .mt(px(4.))
            .gap(px(10.))
            .child(written(&form.words, "remind-words", is_busy, cx))
            .children(when)
            .children(time)
            .child(row().justify_to_end().gap(px(8.)).child(cancel).child(add))
            .named("reminder-form")
    }
}
impl Render for Reminders {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let goal = self.goal.read(cx).ready();
        let edits = goal.is_some_and(|goal| goal.editable());
        let add = edits.then(|| {
            small_button("new-reminder")
                .icon(glyph("add").size(px(16.)))
                .worded(cx.text("projects.workspace.addWatchToggle"))
                .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)))
                .named("new-reminder")
        });
        let watches = self.watches.ready().map_or(&[][..], Vec::as_slice);
        let lines = watches.iter().map(|one| self.draw_watch(one, edits, cx));
        let lines = lines.collect::<Vec<_>>();
        let form = self.form.as_ref().filter(|_| edits);
        let form = form.map(|form| self.draw_form(form, cx));
        soft_card(cx)
            .py(px(12.))
            .child(side_head(
                cx.text("projects.watchList"),
                row().children(add),
                cx,
            ))
            .children((!lines.is_empty()).then(|| column().gap(px(12.)).children(lines)))
            .children(form)
            .named("reminders")
    }
}

/// What to be reminded of, and when.
struct Form {
    words: Entity<InputState>,
    /// The file whose change reminds. Without one it is a time.
    file: String,
    day: Entity<DatePickerState>,
    time: Time,
    _heard: [Subscription; 2],
}
impl Form {
    fn new(window: &mut Window, cx: &mut Context<Reminders>) -> Self {
        let hint = cx.text("projects.workspace.watchPlaceholder");
        let words = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        words.update(cx, |words, cx| words.focus(window, cx));
        let day = date_field(cx.clock().now().date().tomorrow().ok(), window, cx);
        Self {
            _heard: [
                cx.subscribe(&words, |_, _, _: &InputEvent, cx| cx.notify()),
                cx.observe(&day, |_, _, cx| cx.notify()),
            ],
            words,
            file: String::new(),
            day,
            time: Time::constant(9, 0, 0, 0),
        }
    }
}
