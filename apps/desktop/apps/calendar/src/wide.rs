//! The form with everything there is: as a dialog, for what is made without a place and what is changed, and in place of
//! the days, behind "More options" of the card.

use crate::{
    calm::choice,
    facts::draw_history,
    form::{Form, Kind, Stand},
    hours::noted,
    lanes::{OVER, high_of},
    times::FAR,
};
use gpui::{
    App, Context, Div, Entity, Focusable, Role, Stateful, Window, div, point, prelude::*, px,
};
use gpui_component::{WindowExt, dialog::DialogId, scroll::ScrollableElement};
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    frame,
    parts::{SIDE, bare, button, column, framed, main_head, row, symbol, tiny_icon_button},
    pieces::{star, tab, tabs},
    written::Keeps,
};
use std::rc::Rc;

/// From this width on the guests stand beside the rest.
const ROOM: f32 = 900.;
/// What stands beside the page of the form: the apps and the list of the calendars.
const BESIDE: f32 = 74. + SIDE;
/// Between what is told of the event and its guests, and how wide these are at least.
const BETWEEN: f32 = 32.;
const GUESTS: f32 = 260.;

/// The title and the foot of the dialog, with the room around them. A little more than they take: were the dialog's own
/// body too long by a line, it would keep the wheel from what scrolls in it.
const AROUND: f32 = 144.;

/// How wide the dialog is, and the room at its sides.
fn sizes(window: &Window) -> (f32, f32) {
    let room = f32::from(frame::inner(window).size.width);
    if room >= ROOM {
        ((room - 64.).min(1040.), 32.)
    } else {
        ((room - 32.).min(448.), 24.)
    }
}

impl Form {
    /// Shows it as a dialog. What closes that asks `leave` first.
    pub(crate) fn show(
        form: &Entity<Self>,
        leave: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> DialogId {
        // It is as high as the window, where what goes by itself would lie over its button.
        ows_ui::said::done(window, cx);
        let (shown, leave) = (form.clone(), Rc::new(leave));
        let id = window.open_dialog(cx, move |dialog, window, cx| {
            let (width, side) = sizes(window);
            let (head, foot) = shown.update(cx, |form, cx| {
                let title = form.draw_title(window, cx).max_w(px(808.));
                let head = div().on_key_down(cx.listener(Self::key)).child(title);
                (head, form.draw_foot(side, window, cx))
            });
            let leave = leave.clone();
            framed(dialog, head, width)
                .px(px(side))
                .pt(px(if side > 24. { 21. } else { 12. }))
                .pb_0()
                .gap_0()
                .leaves(move |window, cx| {
                    leave(window, cx);
                    false
                })
                .child(shown.clone())
                .footer(foot)
        });
        form.read(cx).title.focus_handle(cx).focus(window, cx);
        id
    }

    /// What the dialog ends with.
    fn draw_foot(&self, side: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        // The guests are further down where there is no room beside the hours.
        let far = self.finding && f32::from(frame::inner(window).size.width) < ROOM;
        let jump = far.then(|| {
            let icon = symbol("group").size(px(18.));
            bare(button("to-guests"), cx)
                .icon(icon)
                .label(cx.text("calendar.addGuests"))
                .on_click(cx.listener(|this, _, window, cx| {
                    let (seen, now) = (this.scroll.bounds(), this.scroll.offset());
                    let down = now.y + seen.top() - this.below.get().top();
                    let most = this.scroll.max_offset().y;
                    this.scroll
                        .set_offset(point(now.x, down.clamp(-most, px(0.))));
                    cx.notify();
                    this.finder.focus_handle(cx).focus(window, cx);
                }))
                .named("to-guests")
        });
        row()
            .mx(px(-side))
            .px(px(side))
            .pt(px(12.))
            .pb(px(20.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.paint().divider_soft)
            .children(jump)
            .child(div().flex_1())
            .child(self.draw_save(cx))
    }

    pub(crate) fn draw_middle(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let task = self.kind == Kind::Task;
        let (width, side) = sizes(window);
        let words = |body: Div| body.ps(px(FAR + 4.));
        let kinds = (!task && self.project.is_none()).then(|| words(self.draw_kinds(cx)));
        let decline = self.draw_decline(window, cx).map(words);
        let body = column()
            .pt(px(4.))
            .pb(px(18.))
            .gap(px(8.))
            .children(kinds)
            .children(decline.map(|decline| decline.pb(px(5.))))
            .child(self.draw_times(cx).pt(px(5.)));
        let body = if task {
            body.child(self.draw_todo(cx))
        } else if side > 24. {
            // The line of the dialog itself takes a point at each side.
            let room = width - 2. * side - 2. - BETWEEN;
            let guests = (room / 3.).max(GUESTS);
            let line = cx.paint().divider_soft;
            body.child(
                row()
                    .items_stretch()
                    .mt(px(9.))
                    .gap(px(BETWEEN))
                    .child(self.draw_event(window, cx).w(px(room - guests)))
                    .child(
                        self.draw_who(window, cx)
                            .pt(px(5.))
                            .w(px(guests))
                            .ps(px(24.))
                            .border_s_1()
                            .border_color(line),
                    ),
            )
        } else {
            let below = self.below.clone();
            let place = noted(move |at| below.set(at));
            body.child(self.draw_event(window, cx))
                .child(self.draw_who(window, cx).relative().child(place))
        };
        let body = body.children(self.draw_problem(cx));
        // The title and Save stay where they are: what is between them scrolls where the window is low.
        let most = f32::from(frame::inner(window).size.height) - 32. - AROUND;
        let body = div()
            .id("form-body")
            .max_h(px(most))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(side))
            .child(body);
        div()
            .relative()
            .mx(px(-side))
            .child(body)
            .vertical_scrollbar(&self.scroll)
    }

    pub(crate) fn draw_page(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        // Its words begin where the title does, behind the cross.
        const AT: f32 = 16. + 28. + 10.;
        let head = main_head(cx)
            .border_color(gpui::transparent_black())
            .child(self.draw_close(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(808.))
                    .me(px(22.))
                    .child(self.draw_title(window, cx)),
            )
            .child(self.draw_save(cx));
        let guests = self.draw_who(window, cx);
        let event = self
            .draw_event(window, cx)
            .flex_1()
            .min_w_0()
            .pt(px(4.))
            .pb(px(22.))
            .ps(px(24.))
            .pe(px(16.))
            .rounded(px(28.))
            .bg(cx.paint().surface);
        // Beside the list of the calendars there is less room than in a window of the page's.
        let room = f32::from(frame::inner(window).size.width) - BESIDE;
        let columns = if room >= ROOM {
            row()
                .items_start()
                .max_w(px(1222.))
                .gap(px(36.))
                .child(event)
                .child(guests.w(gpui::relative(0.275)).min_w(px(280.)).pt(px(4.)))
        } else {
            column()
                .gap(px(36.))
                .child(event.flex_none())
                .child(guests.pt(px(12.)))
        };
        let body = column()
            .gap(px(25.))
            .px(px(16.))
            .pt(px(10.))
            .pb(px(24.))
            .child(
                column()
                    .ps(px(AT - 16.))
                    .max_w(px(1000.))
                    .gap(px(8.))
                    .children(self.draw_decline(window, cx))
                    .child(self.draw_times(cx))
                    .children(self.draw_problem(cx)),
            )
            .child(columns);
        let body = div()
            .id("form-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(body);
        column().size_full().child(head).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(body)
                .vertical_scrollbar(&self.scroll),
        )
    }

    fn draw_tab(
        name: &'static str,
        id: &str,
        on: bool,
        turn: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        tab(name, cx.text(id), on, cx)
            .h_full()
            .on_click(cx.listener(move |this, _, window, cx| turn(this, window, cx)))
            .named(name)
            .into_any_element()
    }
    fn draw_tabs(cx: &App) -> Stateful<Div> {
        tabs(cx).h(px(49.)).px(px(10.)).mb(px(13.))
    }

    /// Everything about the event but its time and its guests, or a time that suits them.
    fn draw_event(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let some = !self.finding && !self.guests.is_empty();
        let free = some.then(|| self.lanes.update(cx, |lanes, cx| lanes.summary(cx)));
        let head = Self::draw_tabs(cx)
            .child(Self::draw_tab(
                "tab-details",
                "calendar.eventDetails",
                !self.finding,
                |this, window, cx| this.find_time(false, window, cx),
                cx,
            ))
            .child(Self::draw_tab(
                "tab-find",
                "calendar.findTime",
                self.finding,
                |this, window, cx| this.find_time(true, window, cx),
                cx,
            ))
            .children(free.flatten().map(|free| free.ms_auto()));
        let body = if self.finding {
            let high = high_of(self.stand, window);
            self.lanes.update(cx, |lanes, _| lanes.high = Some(high));
            // The person's own hours take as much room as those of several do.
            let alone = self.is_alone(cx);
            div()
                .when(alone, |hours| hours.h(px(high + OVER)))
                .child(self.draw_finding(cx))
        } else {
            self.draw_facts(window, cx)
        };
        column().child(head).child(body)
    }
    fn is_alone(&self, cx: &App) -> bool {
        self.guests.is_empty() && !self.has_meeting(cx)
    }
    /// Who is free when: the person alone, and everybody once there are others.
    pub(crate) fn draw_finding(&self, cx: &Context<Self>) -> gpui::AnyElement {
        if self.is_alone(cx) {
            self.free.clone().into_any_element()
        } else {
            self.lanes.clone().into_any_element()
        }
    }

    fn draw_facts(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let turn = cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
            this.telling = !this.telling;
            cx.notify();
        });
        let history = self.event.as_ref();
        let history = history.and_then(|(event, _)| draw_history(event, self.telling, turn, cx));
        let account = self.accounts.first().filter(|_| self.event.is_none());
        let outside = account.map(|account| {
            let label = cx.text_with(
                "calendar.coex.alsoWriteExternal",
                &[("label", account.external_account_label.as_str().into())],
            );
            let check = Checkbox::new("write-outside")
                .checked(self.write_outside)
                .label(label)
                .on_change(cx.listener(|this, on: &bool, _, cx| {
                    this.write_outside = *on;
                    cx.notify();
                }));
            let check = div().relative().child(check).named("write-outside");
            self.line("language", div().py(px(8.)).child(check), cx)
        });
        column()
            .gap(px(10.))
            .children(self.draw_meet(cx))
            .child(self.draw_location(window, cx))
            .child(self.draw_settings(window, cx))
            .children(history.map(|history| history.mt(px(6.)).mb(px(-4.)).mx(px(16.))))
            .child(self.draw_words(cx))
            .children(self.draw_files(cx))
            .children(outside)
    }

    /// A line beside the event, which has its icon where the dialog has them all.
    fn beside(&self, icon: &str, body: impl IntoElement, cx: &App) -> Div {
        if self.stand == Stand::Page {
            div().child(body)
        } else {
            self.line(icon, body, cx)
        }
    }

    /// Those who come, a time for them, and what they may do.
    fn draw_who(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let page = self.stand == Stand::Page;
        let timed = !self.times.read(cx).slot().all_day;
        let suggest = self.services.suggest;
        let suggesting = page && suggest && self.helping;
        let head = page.then(|| {
            Self::draw_tabs(cx)
                .mb(px(5.))
                .child(Self::draw_tab(
                    "tab-guests",
                    "calendar.guests",
                    !suggesting,
                    |this, _, cx| {
                        this.helping = false;
                        cx.notify();
                    },
                    cx,
                ))
                .children(suggest.then(|| {
                    Self::draw_tab(
                        "tab-suggest",
                        "calendar.suggestedTimes",
                        suggesting,
                        |this, _, cx| {
                            this.helping = true;
                            cx.notify();
                        },
                        cx,
                    )
                }))
        });
        let wish = self.wish(cx);
        let simple = suggest && wish.simple && (!page || suggesting);
        let simple = self.helper.update(cx, |helper, cx| {
            helper.follow(wish);
            simple.then(|| helper.draw_simple(cx))
        });
        let toggle = (suggest && !page && timed).then(|| {
            let label = if self.helping {
                "calendar.ai.hideAssistant"
            } else {
                "calendar.ai.openAssistant"
            };
            let open = bare(button("assistant"), cx)
                .px(px(10.))
                .child(row().gap(px(8.)).child(star(16.)).says(cx.text(label)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.helping = !this.helping;
                    cx.notify();
                }))
                .named("assistant");
            row().child(open)
        });
        let helper = (suggest && self.helping && timed).then(|| self.helper.clone());
        // What suits everybody is no question for whole days.
        let whole = (suggesting && !timed).then(|| cx.text("calendar.noAvailability"));
        let guests = column()
            .gap(px(6.))
            .child(self.draw_finder(window, cx))
            .children(self.draw_members(cx))
            .children(self.draw_invited(cx))
            .children(whole.map(|text| div().py(px(8.)).says(text)))
            .children(simple)
            .children(toggle)
            .children(helper);
        let own = self.event.as_ref();
        let own = own.is_some_and(|(event, _)| event.guest_permissions.is_some());
        let may = !suggesting
            && !self.calendar.starts_with("google-")
            && (page || own || !self.guests.is_empty());
        let permissions = may.then(|| self.draw_permissions(cx));
        column()
            .gap(px(8.))
            .children(head)
            .child(self.beside("group", guests, cx))
            .children(permissions)
            .children(self.draw_rooms(cx))
    }

    /// What guests may do with it.
    fn draw_permissions(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let own = &self.permissions;
        let checks = [
            ("modify", "calendar.guestModify", own.modify),
            ("invite", "calendar.guestInvite", own.invite),
            ("see-list", "calendar.guestList", own.see_list),
        ];
        let checks: Vec<_> = checks
            .into_iter()
            .map(|(name, id, on)| {
                let check = Checkbox::new(name)
                    .checked(on)
                    .label(cx.text(id))
                    .on_change(cx.listener(move |this, on: &bool, _, cx| {
                        let own = &mut this.permissions;
                        match name {
                            "modify" => own.modify = *on,
                            "invite" => own.invite = *on,
                            _ => own.see_list = *on,
                        }
                        cx.notify();
                    }));
                div()
                    .relative()
                    .child(check)
                    .named(format!("guests-{name}"))
            })
            .collect();
        column()
            .id("guest-permissions")
            .role(Role::Group)
            .aria_label(cx.text("calendar.guestPermissions"))
            .pt(px(16.))
            .pb(px(12.))
            .gap(px(8.))
            .says(cx.text("calendar.guestPermissions"))
            .children(
                checks
                    .into_iter()
                    .map(|check| row().h(px(32.)).child(check)),
            )
    }

    /// The rooms and the equipment that can be booked, and those that are.
    fn draw_rooms(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.rooms.is_empty() && self.booked.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let free = |available: Option<bool>| {
            cx.text(if available == Some(false) {
                "calendar.resource.busyTag"
            } else {
                "calendar.resource.freeTag"
            })
        };
        let mut options = vec![(None, cx.text("calendar.resource.addPrompt"))];
        for room in &self.rooms {
            if self.booked.contains(&room.id) {
                continue;
            }
            let seats = room.capacity.map(|count| format!(" ({count})"));
            let mut said = vec![format!("{}{}", room.name, seats.unwrap_or_default())];
            said.extend(room.building_name.clone());
            said.push(free(room.available).to_string());
            options.push((Some(room.id.clone()), said.join(" · ").into()));
        }
        let this = cx.entity();
        let menu = choice(
            "rooms",
            cx.text("calendar.resource.picker"),
            options,
            &None,
            true,
            move |room: Option<String>, _, cx| {
                this.update(cx, |this, cx| {
                    this.booked.extend(room);
                    cx.notify();
                });
            },
            cx,
        );
        let known = self
            .event
            .iter()
            .flat_map(|(event, _)| event.resources.iter().flatten());
        let known: Vec<_> = known
            .map(|room| (room.id.clone(), room.name.clone()))
            .collect();
        let booked: Vec<_> = self
            .booked
            .iter()
            .map(|id| {
                let room = self.rooms.iter().find(|room| room.id == *id);
                let name = room
                    .map(|room| room.name.clone())
                    .or_else(|| {
                        known
                            .iter()
                            .find(|room| room.0 == *id)
                            .map(|room| room.1.clone())
                    })
                    .unwrap_or_else(|| id.clone());
                let taken = room.is_some_and(|room| room.available == Some(false));
                let gone = id.clone();
                let label = [("name", name.as_str().into())];
                let label = cx.text_with("calendar.resource.removeNamed", &label);
                row()
                    .relative()
                    .gap(px(8.))
                    .h(px(28.))
                    .child(div().min_w_0().child(ows_ui::cut::cut(name.clone())))
                    .children(taken.then(|| {
                        div()
                            .text_size(px(12.))
                            .text_color(paint.error)
                            .says(cx.text("calendar.resource.busyTag"))
                    }))
                    .child(
                        tiny_icon_button(
                            gpui::SharedString::from(format!("free {id}")),
                            "close",
                            label,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.booked.retain(|id| *id != gone);
                            cx.notify();
                        }))
                        .named(format!("unbook {name}")),
                    )
                    .named(format!("booked {name}"))
            })
            .collect();
        let body = column()
            .gap(px(6.))
            .child(row().child(menu))
            .children(booked);
        Some(self.beside("computer", body, cx))
    }
}
