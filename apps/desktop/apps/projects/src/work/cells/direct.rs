//! Quick edits for lists and task panels. A gesture previews a value and
//! commits once, so that one undo returns to the original percentage.

use super::*;
use gpui::{Bounds, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, canvas};
use gpui_component::menu::DropdownMenu;
use ows_ui::parts::menu_words;
use std::{cell::Cell, rc::Rc};

pub fn can_toggle(work: &Work, item: &Item, key: &str) -> bool {
    item.kind == Kind::Task
        && work.can_edit()
        && match key {
            "state" => item.editable && matches!(item.status.as_str(), "open" | "done"),
            _ => work
                .model
                .field(key)
                .is_some_and(|field| field.kind == "checkbox"),
        }
}

pub fn toggle(work: &mut Work, item: &Item, key: &str, window: &Window, cx: &mut Context<Work>) {
    if !can_toggle(work, item, key) || work.is_busy(cx) {
        return;
    }
    if key == "state" {
        work.complete(item, window, cx);
    } else {
        let checked = work
            .model
            .values(item, key)
            .first()
            .is_some_and(|value| value == "1");
        let value = if checked { "0" } else { "1" };
        work.change(
            vec![item.id.clone()],
            key,
            vec![value.to_owned()],
            Put::Stay,
            None,
            window,
            cx,
            |_, _, _| {},
        );
    }
}

pub(super) fn check(
    work: &Entity<Work>,
    item: &Item,
    key: &str,
    called: SharedString,
    look: Look,
    cx: &App,
) -> AnyElement {
    let read = work.read(cx);
    let values = read.model.values(item, key);
    let checked = if key == "state" {
        item.status == "done"
    } else {
        values.first().is_some_and(|v| v == "1")
    };
    let (state, task, field) = (work.clone(), item.id.clone(), key.to_owned());
    let tick = Checkbox::new(SharedString::from(format!("tick {task} {field}")))
        .checked(checked)
        .indeterminate(values.is_empty())
        .accessibility_label(called)
        .disabled(read.is_busy(cx))
        .on_change(move |_, window, cx| {
            state.update(cx, |work, cx| {
                if let Some(current) = work.task(&task).cloned() {
                    toggle(work, &current, &field, window, cx);
                }
            });
        })
        .child(shown(&read.model, item, key, look, cx));
    div()
        .flex_1()
        .min_w_0()
        .child(tick)
        .named(format!("toggle {key} {}", item.title))
        .into_any_element()
}

pub(super) fn pending(work: &Entity<Work>, item: &Item, look: Look, cx: &App) -> AnyElement {
    let state = work.clone();
    let task = item.id.clone();
    div()
        .relative()
        .child(
            small_button(SharedString::from(format!("pending {task}")))
                .ghost()
                .accessibility_label(label("state", cx))
                .child(shown(&work.read(cx).model, item, "state", look, cx))
                .child(symbol("keyboard_arrow_down").size(px(14.)))
                .dropdown_menu(move |mut menu, _, cx| {
                    for (id, takes) in [("projects.confirm", true), ("projects.decline", false)] {
                        let (state, task) = (state.clone(), task.clone());
                        menu = menu.item(menu_words(id, cx.text(id)).on_click(
                            move |_, window, cx| {
                                state.update(cx, |work, cx| {
                                    if !work.is_busy(cx)
                                        && let Some(current) = work
                                            .task(&task)
                                            .cloned()
                                            .filter(|item| item.status == "pending")
                                    {
                                        work.respond(&current, takes, window, cx);
                                    }
                                })
                            },
                        ));
                    }
                    menu
                }),
        )
        .named(format!("respond {}", item.title))
        .into_any_element()
}

pub(super) struct Preview {
    place: SharedString,
    task: String,
    key: String,
    before: Vec<String>,
    track: Option<Bounds<Pixels>>,
    value: i64,
}

fn percent(x: Pixels, track: Bounds<Pixels>) -> i64 {
    let width = f32::from(track.size.width).max(1.);
    (100. * f32::from(x - track.origin.x) / width)
        .round()
        .clamp(0., 100.) as i64
}

impl Cells {
    fn finish(&mut self, x: Option<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let Some(p) = self.preview.take() else { return };
        cx.notify();
        let value = x
            .zip(p.track)
            .map_or(p.value, |(x, track)| percent(x, track));
        self.work.update(cx, |work, cx| {
            let Some(item) = work.task(&p.task) else {
                return;
            };
            if work.is_busy(cx) || !may_change(work, item, &p.key) {
                return;
            }
            if work.model.values(item, &p.key) != p.before {
                return work.fail(Some(label("unsaved", cx)), cx);
            }
            if p.before.first().and_then(|v| v.parse::<f64>().ok()) != Some(value as f64) {
                work.change(
                    vec![p.task],
                    &p.key,
                    vec![value.to_string()],
                    Put::Stay,
                    None,
                    window,
                    cx,
                    |_, _, _| {},
                );
            }
        });
    }
    pub fn cancel_preview(&mut self, cx: &mut Context<Self>) -> bool {
        if self.preview.take().is_some() {
            cx.notify();
            true
        } else {
            false
        }
    }
}

fn follow(state: Entity<Cells>, window: &mut Window) {
    let moves = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.capture() {
            moves.update(cx, |cells, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    cells.cancel_preview(cx);
                } else if let Some(p) = &mut cells.preview
                    && let Some(track) = p.track
                {
                    let next = percent(event.position.x, track);
                    if next != p.value {
                        p.value = next;
                        cx.notify();
                    }
                }
            });
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase.capture() && event.button == MouseButton::Left {
            state.update(cx, |cells, cx| {
                cells.finish(Some(event.position.x), window, cx)
            });
        }
    });
}

fn step(key: &str, value: i64) -> Option<i64> {
    let next = match key {
        "left" | "down" => value - 1,
        "right" | "up" => value + 1,
        "home" => 0,
        "end" => 100,
        "pageup" => value + 10,
        "pagedown" => value - 10,
        _ => return None,
    };
    Some(next.clamp(0, 100))
}

pub(super) fn progress(
    cells: &Entity<Cells>,
    place: SharedString,
    item: &Item,
    key: &str,
    called: SharedString,
    cx: &App,
) -> (AnyElement, SharedString) {
    let read = cells.read(cx);
    let work = read.work.read(cx);
    let before = work.model.values(item, key);
    let current = before.first().and_then(|v| v.parse::<f64>().ok());
    let active = read.preview.as_ref().filter(|p| p.place == place);
    let value = active.map(|p| p.value as f64).or(current);
    let words = value
        .map(|v| number(v, work.model.field(key), 2))
        .unwrap_or_else(|| "\u{2014}".into());
    let share = (value.unwrap_or_default() as f32 / 100.).clamp(0., 1.);
    let paint = cx.paint();
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let measured = bounds.clone();
    let tracking = active.is_some_and(|p| p.track.is_some());
    let state = cells.clone();
    let listener = canvas(
        move |bounds, _, _| measured.set(bounds),
        move |_, (), window, _| {
            if tracking {
                follow(state.clone(), window);
            }
        },
    )
    .absolute()
    .inset_0();
    let (task, field) = (item.id.clone(), key.to_owned());
    let here = place.clone();
    let begin = move |track: Option<Bounds<Pixels>>, value: i64| Preview {
        place: here.clone(),
        task: task.clone(),
        key: field.clone(),
        before: before.clone(),
        track,
        value,
    };
    let click = begin.clone();
    let (mouse, keys, release) = (cells.clone(), cells.clone(), cells.clone());
    let enabled = !work.is_busy(cx);
    // The thumb and the fill share the pointer's scale, including in the task panel.
    let _fixed = ows_ui::sides::fixed();
    let track = row()
        .id(SharedString::from(format!("progress {place}")))
        .group("progress")
        .relative()
        .flex_1()
        .min_w(px(24.))
        .h(px(26.))
        .tab_index(0)
        .role(Role::Slider)
        .aria_label(SharedString::from(format!("{called} {words}")))
        .pressed(paint.focus_ring)
        .when(enabled, |bar| bar.cursor_pointer())
        .child(bar(share, paint.primary, cx).w_full())
        .child(
            div()
                .absolute()
                .starts_at(gpui::relative(share))
                .ms(px(-5.))
                .size(px(10.))
                .rounded_full()
                .bg(paint.primary)
                .when(active.is_none(), |thumb| {
                    thumb
                        .invisible()
                        .group_hover("progress", |thumb| thumb.visible())
                }),
        )
        .child(listener)
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            if !enabled || event.modifiers.shift || event.modifiers.secondary(cx) {
                return;
            }
            cx.stop_propagation();
            let track = bounds.get();
            mouse.update(cx, |cells, cx| {
                cells.preview = Some(click(Some(track), percent(event.position.x, track)));
                cx.notify();
            });
        })
        .on_key_down(move |event, _, cx| {
            if !enabled {
                return;
            }
            let key = event.keystroke.key.as_str();
            if key == "escape" && keys.update(cx, |cells, cx| cells.cancel_preview(cx)) {
                return cx.stop_propagation();
            }
            let Some(next) = step(key, value.unwrap_or_default().round() as i64) else {
                return;
            };
            cx.stop_propagation();
            keys.update(cx, |cells, cx| {
                if let Some(p) = &mut cells.preview
                    && p.place == place
                {
                    p.value = next;
                } else {
                    cells.preview = Some(begin(None, next));
                }
                cx.notify();
            });
        })
        .on_key_up(move |event, window, cx| {
            if step(&event.keystroke.key, 0).is_some() {
                release.update(cx, |cells, cx| cells.finish(None, window, cx));
            }
        })
        .named(format!("progress {key} {}", item.title));
    (track.into_any_element(), words)
}

#[test]
fn progress_clamps_at_both_edges_and_rounds_to_whole_percentages() {
    let track = Bounds::new(gpui::point(px(20.), px(0.)), gpui::size(px(75.), px(24.)));
    assert_eq!(percent(px(4.), track), 0);
    assert_eq!(percent(px(44.), track), 32);
    assert_eq!(percent(px(99.), track), 100);
    assert_eq!(step("pageup", 95), Some(100));
    assert_eq!(step("home", 95), Some(0));
}
