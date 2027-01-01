//! What stands over the days or instead of them, and how it is opened and closed: a card beside its place, a form as a
//! dialog, and a form, a search or the booking pages in place of the days.

use crate::{
    Calendar,
    details::{Details, Left},
    dialogs::{CalendarsChanged, Discover, NewCalendar},
    drag::Ghost,
    form::{Form, Kind, Meet, Plan, Project, Said, Stand, Start, USUAL_MEETING},
    hours::{HOUR, noted},
    insights::Insights,
    layout,
    mail::FromMail,
    model::{Shown, may_write},
    place::{PlaceChanged, WorkPlace},
    sharing::{Sharing, SharingSaid},
    slot::{Slot, next_start},
};
use gpui::{
    AnyElement, AnyView, App, AppContext, Bounds, Context, Entity, Focusable, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Subscription, Window, anchored,
    canvas, deferred, div, point, prelude::*, px,
};
use gpui_component::{WindowExt, dialog::DialogId};
use jiff::civil::Date;
use ows_api::calendar::event_get::Event;
use ows_ui::{
    Paints, When, Words, Workspace,
    parts::{confirm, toast},
    pick::Someone,
    sides,
    surface::{Happened, Surface},
};
use std::{cell::Cell, rc::Rc};

/// Whom of a project one press invites.
fn invited(project: &Surface) -> Vec<Someone> {
    let people = project.people.iter();
    people.map(|(id, name)| Someone::person(id, name)).collect()
}

/// A card over the days, beside what it is about.
pub(crate) struct Float {
    body: Card,
    /// The left and right edge of what it is about, and where it begins.
    beside: (f32, f32),
    top: f32,
    /// Where it is drawn, and where to the person moved it.
    drawn: Rc<Cell<Bounds<Pixels>>>,
    moved: Option<Point<Pixels>>,
    /// Where in it the pointer has hold of it.
    held: Option<Point<Pixels>>,
    _heard: Subscription,
}
impl Float {
    fn new(body: Card, beside: (f32, f32), top: f32, heard: Subscription) -> Self {
        Self {
            body,
            beside,
            top,
            drawn: Rc::default(),
            moved: None,
            held: None,
            _heard: heard,
        }
    }
}
enum Card {
    Form(Entity<Form>),
    Details(Entity<Details>),
}

/// A form in the middle of the window, or an event that has no place among the days.
pub(crate) struct Middle {
    /// None where an event is read there.
    form: Option<Entity<Form>>,
    id: DialogId,
    _heard: Subscription,
}

type Back = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// What takes the place of the days.
pub(crate) struct Full {
    pub(crate) view: AnyView,
    form: Option<Entity<Form>>,
    /// A step back inside of the view, before it closes as a whole.
    back: Option<Back>,
    /// Whether it stays when a card that was opened from it closes.
    stays: bool,
    _heard: Subscription,
}
impl Full {
    pub(crate) fn of<V: Render>(view: Entity<V>, heard: Subscription) -> Self {
        Self {
            view: view.into(),
            form: None,
            back: None,
            stays: false,
            _heard: heard,
        }
    }
    pub(crate) fn staying(mut self) -> Self {
        self.stays = true;
        self
    }
    pub(crate) fn back(mut self, back: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.back = Some(Rc::new(back));
        self
    }
}

const DETAILS: f32 = 496.;
/// What stays free around a card that is as high as the window.
pub const MARGIN: f32 = 16.;
/// The most and the least the card of the form takes, where its place leaves room.
const FORM: (f32, f32) = (700., 448.);
/// What it takes besides while it shows who is free.
const LANES: f32 = 420.;

impl Calendar {
    /// The edges of the day a place of the window is on.
    fn column_of(&self, at: Point<Pixels>) -> (f32, f32) {
        let here = f32::from(at.x);
        let (bounds, across) = match self.view {
            layout::View::Month => (self.places.month.get(), self.month_columns()),
            _ if self.view.has_hours() => (self.places.hours.get(), self.drawn.days.len()),
            _ => return (here, here),
        };
        let width = f32::from(bounds.size.width) / across.max(1) as f32;
        let left = f32::from(bounds.left());
        if width <= 0. {
            return (here, here);
        }
        let column = ((here - left) / width).floor();
        // The only day of a view takes all of it: the card stands beside the pointer.
        if across == 1 {
            return (here, here);
        }
        (left + column * width, left + (column + 1.) * width)
    }

    /// Whether the card of an event is open.
    pub(crate) fn is_open(&self, id: &str, cx: &App) -> bool {
        let card = self.float.as_ref().map(|float| &float.body);
        matches!(card, Some(Card::Details(details)) if details.read(cx).shown.it.id == id)
    }

    /// Where a card begins: at the top of what begins at this minute of the day, or where it was pressed.
    fn top_of(&self, starts: Option<i32>, at: Point<Pixels>) -> f32 {
        let hours = self.places.hours.get();
        let starts = starts.filter(|_| self.view.has_hours() && hours.contains(&at));
        let there = starts.map(|minutes| hours.top() + px(minutes as f32 / 60. * HOUR));
        let there = there.filter(|there| *there <= at.y).unwrap_or(at.y);
        f32::from(there).max(MARGIN)
    }

    pub(crate) fn draw_float(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let float = self.float.as_ref()?;
        let paint = cx.paint();
        let (view, width): (AnyView, f32) = match &float.body {
            Card::Form(form) => {
                let wide = form.read(cx).finding && form.read(cx).kind != Kind::Task;
                let room = ows_ui::frame::inner(window);
                let (left, right) = float.beside;
                let beside = (left - f32::from(room.left())).max(f32::from(room.right()) - right);
                let width = (beside - 28.).clamp(FORM.1, FORM.0);
                let width = if wide { FORM.1 + LANES } else { width };
                (form.clone().into(), width)
            }
            Card::Details(details) => (details.clone().into(), DETAILS),
        };
        let room = ows_ui::frame::inner(window);
        let width = width.min(f32::from(room.size.width) - 32.);
        let sides = (f32::from(room.left()), f32::from(room.right()));
        let left = layout::beside(float.beside, width, sides);
        let at = float.moved.unwrap_or(point(px(left), px(float.top)));
        let drawn = float.drawn.clone();
        let card = div()
            .relative()
            .w(px(width))
            .occlude()
            .rounded(px(28.))
            .bg(paint.surface_tonal)
            .text_color(paint.on_surface)
            .shadow_xl()
            .overflow_hidden()
            .child(view)
            .child(noted(move |bounds| drawn.set(bounds)))
            .children(float.held.map(|held| Self::draw_hold(held, cx)));
        // What is outside of the card closes it, and hears nothing else. A form that was changed stays.
        let ground = div()
            .occlude()
            .w(room.size.width)
            .h(room.size.height)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    let float = this.float.as_ref();
                    let stays = float.is_some_and(|float| match &float.body {
                        Card::Form(form) => form.read(cx).is_touched(cx),
                        Card::Details(_) => false,
                    });
                    if !stays {
                        this.leave(window, cx);
                    }
                }),
            );
        Some(
            div()
                .child(deferred(anchored().position(room.origin).child(ground)))
                .child(
                    deferred(
                        anchored()
                            .position(at)
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(card),
                    )
                    .with_priority(1),
                )
                .into_any_element(),
        )
    }

    /// Follows the pointer that has hold of a card, wherever it is.
    fn draw_hold(held: Point<Pixels>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        let follow = move |_, _, window: &mut Window, _: &mut App| {
            let moving = this.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() {
                    let at = event.dragging().then(|| event.position - held);
                    moving.update(cx, |this, cx| this.move_card(at, cx));
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() {
                    this.update(cx, |this, cx| this.move_card(None, cx));
                }
            });
        };
        canvas(|_, _, _| (), follow).absolute().size_0()
    }
    /// The card goes there, or is let go.
    fn move_card(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if let Some(float) = &mut self.float {
            match at {
                Some(at) => float.moved = Some(at),
                None => float.held = None,
            }
            cx.notify();
        }
    }

    /// Closes what is open, without a question.
    pub(crate) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = self.dialog.take();
        let card = self.float.take().is_some() || dialog.is_some();
        if let Some(dialog) = dialog {
            window.close_dialog_by_id(dialog.id, cx);
        }
        if (card || self.full.is_some()) && !self.is_alone(cx) {
            window.focus(&self.focus, cx);
        }
        if !(card && self.full.as_ref().is_some_and(|full| full.stays)) {
            self.full = None;
        }
        self.ghost = None;
        self.ghost_title = None;
        self.marked = None;
        cx.notify();
    }
    /// Closes what is open, after asking where something was written.
    pub(crate) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The shell may have closed the dialog, as it does for another place.
        let dialog = self.dialog.as_ref();
        let dialog = dialog.filter(|_| window.has_active_dialog(cx));
        let form = match (dialog, &self.float, &self.full) {
            (Some(dialog), ..) => dialog.form.as_ref(),
            (_, Some(float), _) => match &float.body {
                Card::Form(form) => Some(form),
                Card::Details(_) => None,
            },
            (_, _, Some(full)) => full.form.as_ref(),
            _ => None,
        };
        if !form.is_some_and(|form| form.read(cx).is_dirty(cx)) {
            self.close(window, cx);
            return self.over(cx);
        }
        let this = cx.entity();
        confirm(
            cx.text("calendar.schedule.discardQuestion"),
            cx.text("calendar.discardLead"),
            cx.text("calendar.schedule.discard"),
            true,
            move |window, cx| {
                this.update(cx, |this, cx| {
                    this.close(window, cx);
                    this.over(cx);
                });
            },
            window,
            cx,
        );
    }
    /// Escape closes one thing after the other.
    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.float.is_none() {
            let Some(full) = &self.full else {
                return false;
            };
            if let Some(back) = full.back.clone()
                && back(window, cx)
            {
                return true;
            }
        }
        self.leave(window, cx);
        true
    }

    pub(crate) fn may_create(&self, cx: &App) -> bool {
        self.destinations(cx).iter().any(may_write)
    }
    fn new_form(
        &mut self,
        mut start: Start,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Form> {
        let calendars = self.destinations(cx);
        if let Some(project) = self.project(cx) {
            start.members = invited(project);
            start.project = Some(Project {
                deadline: project.deadline,
            });
        }
        cx.new(|cx| Form::new(start, &calendars, window, cx))
    }
    fn hear_form(
        &self,
        form: &Entity<Form>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(form, window, |this, form, said: &Said, window, cx| {
            let slot = form.read(cx).times.read(cx).slot();
            match said {
                Said::Saved(text) => {
                    let made = form.read(cx).new_event.clone();
                    this.saved(text, made, window, cx);
                }
                Said::Closed => this.leave(window, cx),
                Said::TasksOff => {
                    this.close(window, cx);
                    this.over(cx);
                }
                Said::Held(at) => {
                    if let Some(float) = &mut this.float {
                        float.held = Some(*at - float.drawn.get().origin);
                        cx.notify();
                    }
                }
                Said::InFull => {
                    this.show_page(form.clone(), window, cx);
                }
                Said::Changed => this.follow_form(form, cx),
                Said::WorkLocation => {
                    this.close(window, cx);
                    this.ask_place(slot.first, window, cx);
                }
                Said::Schedule => {
                    this.close(window, cx);
                    this.open_schedules(true, window, cx);
                }
            }
        })
    }
    /// What was written or removed is so: it closes, and the days are read again.
    fn saved(
        &mut self,
        text: &SharedString,
        made: Option<(String, Date)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close(window, cx);
        toast(text.clone(), window, cx);
        if !self.is_alone(cx) {
            self.read_days(cx);
        }
        self.changed(made, window, cx);
    }
    fn show_page(&mut self, form: Entity<Form>, window: &mut Window, cx: &mut Context<Self>) {
        let heard = self.hear_form(&form, window, cx);
        self.float = None;
        self.ghost = None;
        self.full = Some(Full {
            form: Some(form.clone()),
            ..Full::of(form, heard)
        });
        cx.notify();
    }
    /// The dialog is being drawn or answers a key while it asks: what that leads to waits until it is done.
    fn leaving(cx: &Context<Self>) -> impl Fn(&mut Window, &mut App) + 'static {
        let this = cx.entity();
        move |window: &mut Window, cx: &mut App| {
            let this = this.clone();
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| this.leave(window, cx));
            });
        }
    }
    /// An event as a dialog, where its days are not shown.
    pub(crate) fn show_details(
        &mut self,
        (details, heard): (Entity<Details>, Subscription),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let leave = Rc::new(Self::leaving(cx));
        let shown = details.clone();
        let id = window.open_dialog(cx, move |dialog, window, _| {
            let leave = leave.clone();
            let room = ows_ui::frame::inner(window).size.width;
            dialog
                .centered()
                .close_button(false)
                .w(px(DETAILS.min(f32::from(room) - 2. * MARGIN)))
                .p_0()
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, window, cx| {
                    leave(window, cx);
                    false
                })
                .child(shown.clone())
        });
        details.focus_handle(cx).focus(window, cx);
        self.dialog = Some(Middle {
            form: None,
            id,
            _heard: heard,
        });
        cx.notify();
    }
    /// The form as a dialog, over whatever is shown.
    fn show_dialog(&mut self, form: Entity<Form>, window: &mut Window, cx: &mut Context<Self>) {
        let heard = self.hear_form(&form, window, cx);
        self.float = None;
        self.ghost = None;
        let id = Form::show(&form, Self::leaving(cx), window, cx);
        self.dialog = Some(Middle {
            form: Some(form),
            id,
            _heard: heard,
        });
        cx.notify();
    }
    /// The place of what is written shows its time and its title.
    fn follow_form(&mut self, form: &Entity<Form>, cx: &mut Context<Self>) {
        if self.ghost.is_none() {
            return;
        }
        let form = form.read(cx);
        let times = form.times.read(cx);
        let slot = times.slot();
        let here = Self::zone(cx);
        self.ghost = match slot.instants(&times.time_zone(cx)) {
            Some((start, end)) if !slot.all_day => {
                let (start, end) = (here.to_datetime(start), here.to_datetime(end));
                Some(Ghost::Hours {
                    day: start.date(),
                    start: layout::minutes_from(start.date(), start),
                    end: layout::minutes_from(start.date(), end),
                })
            }
            Some(_) => Some(Ghost::Days {
                first: slot.first,
                last: slot.last,
            }),
            None => self.ghost.clone(),
        };
        let title = form.title.read(cx).value().trim().to_owned();
        self.ghost_title = Some(SharedString::from(title)).filter(|title| !title.is_empty());
        cx.notify();
    }

    /// Something new at a place among the days: the small form opens beside it.
    pub(crate) fn begin(
        &mut self,
        ghost: Ghost,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.may_create(cx) {
            return;
        }
        let slot = match &ghost {
            Ghost::Hours { day, start, end } => Slot::of(*day, (*start, *end)),
            Ghost::Days { first, last } => Slot::days(*first, *last),
        };
        self.close(window, cx);
        let start = Start {
            guests: self.met.read(cx).chosen().to_vec(),
            calendar: self.scope().map(|one| one.id.clone()),
            ..Start::at(slot, Self::zone_name(cx))
        };
        let form = self.new_form(start, window, cx);
        let heard = self.hear_form(&form, window, cx);
        self.ghost = Some(ghost);
        let starts = match &self.ghost {
            Some(Ghost::Hours { start, .. }) => Some(*start),
            _ => None,
        };
        let (beside, top) = (self.column_of(position), self.top_of(starts, position));
        self.float = Some(Float::new(Card::Form(form), beside, top, heard));
        cx.notify();
    }

    /// Something new out of the menu: the dialog opens, for the morning of the shown day.
    pub(crate) fn create(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.create_with(kind, Plan::default(), window, cx);
    }
    pub(crate) fn create_with(
        &mut self,
        kind: Kind,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.may_create(cx) || (kind == Kind::Task && !Workspace::of(cx).has("todos")) {
            return;
        }
        // A meeting that was asked for by a link is meant to begin soon, and so is what a project asks for.
        let slot = if plan.meet == Meet::Wanted || self.is_alone(cx) {
            let (day, start) = next_start(self.date, cx.clock().now().datetime());
            let long = if plan.meet == Meet::Wanted {
                USUAL_MEETING
            } else {
                60
            };
            Slot::of(day, (start, start + long))
        } else {
            Slot::of(self.date, (9 * 60, 10 * 60))
        };
        self.close(window, cx);
        let start = Start {
            kind,
            title: plan.title,
            guests: plan.guests,
            members: plan.members,
            finding: plan.finding,
            calendar: self.scope().map(|one| one.id.clone()),
            meet: plan.meet,
            stand: Stand::Middle,
            ..Start::at(slot, Self::zone_name(cx))
        };
        let form = self.new_form(start, window, cx);
        self.show_dialog(form, window, cx);
    }
    /// Opens an event beside where it was pressed, by the id of its occurrence.
    pub(crate) fn look_at(
        &mut self,
        id: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(shown) = self.all().iter().find(|one| one.it.id == id).cloned() {
            self.full = None;
            self.show_event(shown, position, window, cx);
        }
    }
    pub(crate) fn show_event(
        &mut self,
        shown: Shown,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.float = None;
        let start = Self::zone(cx).to_datetime(shown.placed.start);
        let timed = shown.placed.dates.is_none();
        let starts = timed.then(|| layout::minutes_from(start.date(), start));
        let (details, heard) = self.details_of(shown, window, cx);
        let (beside, top) = (self.column_of(position), self.top_of(starts, position));
        self.float = Some(Float::new(Card::Details(details), beside, top, heard));
        cx.notify();
    }
    /// The event that is open.
    pub(crate) fn opened(&self) -> Option<Entity<Details>> {
        match &self.float.as_ref()?.body {
            Card::Details(details) => Some(details.clone()),
            Card::Form(_) => None,
        }
    }
    pub(crate) fn details_of(
        &mut self,
        mut shown: Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<Details>, Subscription) {
        let marked = self.marked.as_ref() == Some(&shown.it.id);
        shown.it.can_edit = self.may_change(&shown.it, cx);
        let featured = self.featured(&shown.it.event, cx);
        let calendar = self.calendar(&shown.it.calendar).cloned();
        let details = cx.new(|cx| {
            let mut details = Details::new(shown, calendar.as_ref(), marked, window, cx);
            details.featured = featured;
            details
        });
        let heard = cx.subscribe_in(
            &details,
            window,
            |this, details, left: &Left, window, cx| match left {
                Left::Closed => this.leave(window, cx),
                Left::Done(text) => this.saved(text, None, window, cx),
                Left::Featured => {
                    let event = details.read(cx).shown.it.event.clone();
                    if this.is_alone(cx) {
                        this.close(window, cx);
                    }
                    this.tell(Happened::Featured(event), cx);
                }
                Left::Edit(event, with_meeting) => {
                    let details = details.read(cx);
                    let occurrence = details.shown.it.recurring.then(|| details.shown.it.clone());
                    this.close(window, cx);
                    this.edit((**event).clone(), occurrence, *with_meeting, window, cx);
                }
            },
        );
        (details, heard)
    }
    fn edit(
        &mut self,
        event: Event,
        occurrence: Option<ows_api::calendar::event_list::Occurrence>,
        with_meeting: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let calendars = self.calendars.ready().cloned().unwrap_or_default();
        let form = cx.new(|cx| Form::of(event, occurrence, &calendars, with_meeting, window, cx));
        if let Some(members) = self.project(cx).map(invited) {
            form.update(cx, |form, _| {
                (form.members, form.project) = (members, Some(Project::default()));
            });
        }
        self.show_dialog(form, window, cx);
    }

    /// Where a day stands in the window, for a card that no press opened.
    pub(crate) fn place_of(&self, day: Date, window: &Window) -> Point<Pixels> {
        let room = ows_ui::frame::inner(window);
        let middle = point(room.center().x, room.top() + room.size.height / 4.);
        let Some(at) = self.drawn.days.iter().position(|one| *one == day) else {
            return middle;
        };
        let (bounds, across) = match self.view {
            layout::View::Month => (self.places.month.get(), self.month_columns()),
            _ if self.view.has_hours() => (self.places.hours.get(), self.drawn.days.len()),
            _ => return middle,
        };
        let width = bounds.size.width / across.max(1) as f32;
        let along = width * ((at % across.max(1)) as f32 + 0.5);
        let left = match sides::from_the_right() {
            false => bounds.left() + along,
            true => bounds.right() - along,
        };
        point(left, middle.y)
    }

    pub(crate) fn may_schedule(&self, cx: &gpui::App) -> bool {
        let workspace = Workspace::of(cx);
        let role = workspace.me.workspace.as_ref().map(|one| one.role.as_str());
        let me = &workspace.me.user.id;
        role != Some("guest")
            && self
                .calendars
                .ready()
                .into_iter()
                .flatten()
                .any(|one| one.owner.id == *me && one.access == "manage")
    }

    pub(crate) fn ask_insights(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Insights::show(self.range(cx), Self::zone_name(cx), window, cx);
    }
    pub(crate) fn ask_discover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = Discover::show(window, cx);
        cx.subscribe(&view, |this, _, _: &CalendarsChanged, cx| this.read(cx))
            .detach();
    }
    pub(crate) fn ask_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = NewCalendar::ask(window, cx);
        cx.subscribe(&view, |this, _, _: &CalendarsChanged, cx| this.read(cx))
            .detach();
    }
    pub(crate) fn ask_settings(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(calendar) = self.calendar(id).cloned() else {
            return;
        };
        let view = Sharing::show(calendar, window, cx);
        cx.subscribe_in(&view, window, |this, _, said, window, cx| {
            if matches!(said, SharingSaid::Deleted) {
                window.close_dialog(cx);
            }
            this.read(cx);
            this.read_days(cx);
        })
        .detach();
    }
    pub(crate) fn ask_mail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = FromMail::show(window, cx);
        cx.subscribe(&view, |this, _, _: &CalendarsChanged, cx| {
            this.read_days(cx)
        })
        .detach();
    }
    pub(crate) fn ask_place(&mut self, date: Date, window: &mut Window, cx: &mut Context<Self>) {
        let view = WorkPlace::ask(date, self.locations.get(&date), window, cx);
        cx.subscribe(&view, |this, _, _: &PlaceChanged, cx| this.read_places(cx))
            .detach();
    }
}
