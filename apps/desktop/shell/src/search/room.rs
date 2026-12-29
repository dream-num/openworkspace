//! The field one chooses a conversation in, out of those the person is in: type, and take one with the arrows and
//! Enter, or a click.

use super::{faces::face_of, filters::Picked, known::Kept, line::Line, rank};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, Role,
    Subscription, Window, deferred, div, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState};
use ows_ui::{
    Named, Paints, Sides, When, Words,
    cut::cut,
    parts::{column, input, row},
};

const MOST: usize = 8;
/// Over the search, as the lists of the other fields in a dialog.
const OVER: usize = usize::MAX / 4;

pub struct RoomField {
    input: Entity<InputState>,
    known: Kept,
    at: usize,
    _heard: Subscription,
}
impl EventEmitter<Picked> for RoomField {}
impl Focusable for RoomField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl RoomField {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = cx.text("shell.find.room");
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let _heard = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                this.at = 0;
                cx.notify();
            }
            InputEvent::PressEnter { .. } if !this.input.read(cx).is_composing() => {
                if let Some(line) = this.found(cx).get(this.at) {
                    this.choose(line, window, cx);
                }
            }
            _ => {}
        });
        Self {
            input,
            known: Kept::default(),
            at: 0,
            _heard,
        }
    }
    pub fn know(&mut self, known: Kept, cx: &mut Context<Self>) {
        self.known = known;
        cx.notify();
    }
    fn found(&self, cx: &App) -> Vec<Line> {
        let rooms = self.known.rooms.iter().map(|room| room.line(cx.clock()));
        let typed = self.input.read(cx).value().trim().to_owned();
        let mut found = rank::sift(&rooms.collect::<Vec<_>>(), &typed);
        found.truncate(MOST);
        found
    }
    fn choose(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        let picked = Picked {
            id: line.key.trim_start_matches("room ").to_owned(),
            name: line.title.to_string(),
            email: None,
        };
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.emit(picked);
    }
}

impl Render for RoomField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let found = self.found(cx);
        let count = found.len();
        let rows = found.into_iter().enumerate().map(|(at, line)| {
            let title = line.title.clone();
            row()
                .id(("room", at))
                .role(Role::ListBoxOption)
                .aria_label(title.clone())
                .aria_selected(at == self.at)
                .relative()
                .px(px(10.))
                .py(px(5.))
                .gap(px(10.))
                .cursor_pointer()
                .when(at == self.at, |row| row.bg(paint.surface_container))
                .hover(|row| row.bg(paint.surface_container))
                .child(face_of(&line.face, 28., cx))
                .child(div().flex_1().min_w_0().child(cut(title.clone())))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| this.choose(&line, window, cx)),
                )
                .named(format!("room {title}"))
        });
        let rows: Vec<_> = rows.collect();
        let list = (count > 0).then(|| {
            let list = column()
                .id("rooms")
                .role(Role::ListBox)
                .absolute()
                .top_full()
                .at_start()
                .w_full()
                .max_h(px(300.))
                .overflow_y_scroll()
                .occlude()
                .mt(px(4.))
                .py(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .shadow_lg()
                .children(rows);
            deferred(list).with_priority(OVER)
        });
        div()
            .relative()
            .w_full()
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let by = match event.keystroke.key.as_str() {
                    "down" => 1,
                    "up" => count.saturating_sub(1),
                    _ => return,
                };
                this.at = (this.at + by) % count.max(1);
                cx.notify();
            }))
            .child(input(&self.input, cx))
            .children(list)
    }
}
