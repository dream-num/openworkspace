//! What the person sets once: how fast bytes may go, whether they come from computers nearby, which names stay out, and
//! until when it rests. And where the versions are that a newer one took the place of.

use super::view::SyncFolder;
use gpui::{Anchor, App, Context, Div, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    WindowExt,
    input::TextareaState,
    menu::{DropdownMenu, PopupMenu},
};
use ows_sync::{nearby::State, pace::Limits, run::Shown, versions};
use ows_ui::{
    Named, Route, Sides, When, Words, open,
    parts::{
        Ask, Worded, area, column, glyph, holds, menu_choice, menu_item, quiet, small_button,
        switch, toast_note,
    },
    pieces::{choice, group},
    when::size,
};

const KB: u64 = 1024;
/// The limits that are offered, in bytes a second.
const SPEEDS: [u64; 5] = [100 * KB, 500 * KB, 1024 * KB, 5 * 1024 * KB, 20 * 1024 * KB];
/// When a day begins that a pause ends with.
const MORNING: i8 = 9;

/// A speed in the person's words.
pub(crate) fn speed(bytes: u64, cx: &App) -> SharedString {
    cx.text_with("drive.sync.speed", &[("size", size(bytes as i64).into())])
}

/// The next morning on the clock the person reads, in milliseconds since 1970.
fn morning(cx: &App) -> Option<i64> {
    let clock = cx.clock();
    let day = clock.now().date().tomorrow().ok()?;
    let at = day
        .at(MORNING, 0, 0, 0)
        .to_zoned_datetime(clock.zone.clone())
        .ok()?;
    Some(at.timestamp().as_millisecond())
}

impl SyncFolder {
    /// Where nothing is synced: the way to begin.
    pub(crate) fn set_up(&self, cx: &mut Context<Self>) -> Div {
        let begin = small_button("set-up")
            .worded(cx.text("drive.sync.setUp"))
            .named("set-up")
            .on_click(|_, window, cx| {
                window.close_dialog(cx);
                open(Route::of(["sync"]), window, cx);
            });
        let lead = Some(cx.text("drive.sync.setup.lead"));
        let line = choice(cx.text("drive.sync.name"), lead, begin, cx);
        group(None, vec![line.into_any_element()], cx)
    }

    pub(crate) fn settings(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let limits = shown.limits;
        let up = self.limit("limit-up", limits.up, move |up| Limits { up, ..limits }, cx);
        let down = move |down| Limits { down, ..limits };
        let down = self.limit("limit-down", limits.down, down, cx);
        let names = small_button("ignored")
            .worded(cx.text("drive.sync.ignored.change"))
            .named("ignored")
            .on_click(cx.listener(|this, _, window, cx| this.ignored(window, cx)));
        let ignored = if shown.ignored.is_empty() {
            cx.text("drive.sync.ignored.none")
        } else {
            shown.ignored.join(", ").into()
        };
        let old = versions::folder(&shown.folder);
        let old = small_button("replaced")
            .icon(glyph("folder_open"))
            .worded(cx.text("drive.sync.openFolder"))
            .named("replaced")
            .on_click(move |_, window, cx| {
                if old.exists() {
                    cx.open_with_system(&old);
                } else {
                    toast_note(cx.text("drive.sync.replaced.none"), window, cx);
                }
            });
        let mut lines = vec![
            choice(cx.text("drive.sync.limit.up"), None, up, cx).into_any_element(),
            choice(cx.text("drive.sync.limit.down"), None, down, cx).into_any_element(),
        ];
        lines.extend(self.nearby(shown, cx).map(IntoElement::into_any_element));
        lines.extend([
            choice(cx.text("drive.sync.ignored"), Some(ignored), names, cx).into_any_element(),
            choice(
                cx.text("drive.sync.replaced"),
                Some(cx.text("drive.sync.replaced.lead")),
                old,
                cx,
            )
            .into_any_element(),
        ]);
        group(None, lines, cx)
    }

    /// Files from the computers of colleagues in the same network, where the organization allows it.
    fn nearby(&self, shown: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let lead = match shown.nearby.state {
            State::NotAllowed => return None,
            State::NoNetwork => "drive.sync.nearby.noNetwork",
            State::On | State::Off => "drive.sync.nearby.lead",
        };
        let label = cx.text("drive.sync.nearby");
        let turn = switch("nearby", cx)
            .checked(shown.nearby.wanted)
            .accessibility_label(label.clone())
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                if let Some((sync, _)) = this.sync(cx) {
                    sync.nearby(*on);
                }
            }));
        let turn = div().relative().child(turn).named("nearby");
        Some(choice(label, Some(cx.text(lead)), turn, cx))
    }

    /// The limit in one direction, as one of a few speeds.
    fn limit(
        &self,
        name: &'static str,
        now: u64,
        limits: impl Fn(u64) -> Limits + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let said = move |most: u64, cx: &App| match most {
            0 => cx.text("drive.sync.limit.none"),
            most => speed(most, cx),
        };
        let this = cx.entity();
        let button = holds(small_button(name), said(now, cx)).text_size(px(13.));
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            [0].into_iter().chain(SPEEDS).fold(menu, |menu, most| {
                let this = this.clone();
                let item = menu_choice(format!("{name} {most}"), said(most, cx), most == now);
                menu.item(item.on_click(move |_, _, cx| {
                    if let Some((sync, _)) = this.read(cx).sync(cx) {
                        sync.limit(limits(most));
                    }
                }))
            })
        };
        div()
            .relative()
            .child(button.dropdown_menu_with_anchor(Anchor::TopRight, menu))
            .named(name)
    }

    /// The names that stay out, one in each line.
    fn ignored(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, shown)) = self.sync(cx) else {
            return;
        };
        let before = shown.ignored.join("\n");
        let hint = cx.text("drive.sync.ignored.hint");
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(5, 12)
                .placeholder(hint)
                .default_value(before)
        });
        let (drawn, this) = (field.clone(), cx.entity());
        let body = move |_: &mut Window, cx: &mut App| {
            column()
                .gap(px(10.))
                .says(cx.text("drive.sync.ignored.lead"))
                .child(
                    div()
                        .relative()
                        .child(area(&drawn, cx))
                        .named("ignored-names"),
                )
                .child(quiet(cx.text("drive.sync.ignored.how"), cx))
                .into_any_element()
        };
        Ask::new(
            cx.text("drive.sync.ignored.title"),
            cx.text("drive.sync.choose.save"),
        )
        .open(
            body,
            move |_, cx| {
                let rules = field.read(cx).value();
                let rules = rules.lines().map(str::to_owned).collect();
                if let Some((sync, _)) = this.read(cx).sync(cx) {
                    sync.ignore(rules);
                }
                true
            },
            window,
            cx,
        );
    }

    /// Resting: for an hour, until the next morning, or until the person goes on.
    pub(crate) fn pause(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let button = small_button("pause")
            .icon(glyph("pause"))
            .worded(cx.text("drive.sync.pause"))
            .dropdown_caret(true);
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            type Until = fn(&App) -> Option<i64>;
            let lengths: [(&str, &str, &str, Until); 3] = [
                ("pause hour", "schedule", "drive.sync.pause.hour", |_| {
                    Some(ows_sync::run::clock() + 60 * 60 * 1000)
                }),
                (
                    "pause morning",
                    "light_mode",
                    "drive.sync.pause.morning",
                    morning,
                ),
                ("pause open", "pause", "drive.sync.pause.open", |_| None),
            ];
            lengths
                .into_iter()
                .fold(menu, |menu, (name, icon, text, until)| {
                    let this = this.clone();
                    menu.item(
                        menu_item(name, icon, cx.text(text)).on_click(move |_, _, cx| {
                            if let Some((sync, _)) = this.read(cx).sync(cx) {
                                sync.pause_until(true, until(cx));
                            }
                        }),
                    )
                })
        };
        div()
            .relative()
            .child(button.dropdown_menu_with_anchor(Anchor::TopRight, menu))
            .named("pause")
    }
}
