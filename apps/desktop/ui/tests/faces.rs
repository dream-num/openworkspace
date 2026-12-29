//! An agent's face moves by itself, and costs nothing where it does not: it rests in a list until the pointer comes, out
//! of sight, and for whoever asked the system for less motion.

use gpui::{
    AnyElement, Context, IntoElement, Modifiers, MouseExitEvent, ParentElement, Pixels, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use ows_ui::{
    parts::{Avatar, small_button},
    people::{Owner, agent},
};
use std::{cell::Cell, rc::Rc, time::Duration};

/// A page with one face at its corner, and how often it was drawn.
struct Page {
    face: fn() -> AnyElement,
    /// How far the face is below the top.
    down: f32,
    drawn: Rc<Cell<usize>>,
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.drawn.set(self.drawn.get() + 1);
        div()
            .size_full()
            .overflow_hidden()
            .child(div().h(px(self.down)).flex_none())
            .child((self.face)())
    }
}
fn page(
    face: fn() -> AnyElement,
    down: f32,
    cx: &mut TestAppContext,
) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        let look = ows_ui::Look::parse("clear:light");
        look.expect("a palette and a mode").apply(cx);
    });
    let drawn = Rc::new(Cell::new(0));
    let count = drawn.clone();
    let (_, cx) = cx.add_window_view(|_, _| Page { face, down, drawn });
    (count, cx)
}
/// How often the page is drawn in the next seconds.
fn in_seconds(seconds: u64, drawn: &Cell<usize>, cx: &mut VisualTestContext) -> usize {
    cx.run_until_parked();
    let before = drawn.get();
    for _ in 0..seconds * 100 {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
    }
    drawn.get() - before
}

fn idle() -> Avatar {
    agent("agent-1", "Mochi", None, "idle", 32.)
}
fn working() -> Avatar {
    agent("agent-1", "Mochi", None, "working", 32.)
}

#[gpui::test]
fn it_moves_thirty_times_a_second_at_most(cx: &mut TestAppContext) {
    let (drawn, cx) = page(|| working().into_any_element(), 0., cx);
    let steps = in_seconds(2, &drawn, cx);
    assert!((50..=61).contains(&steps), "{steps}");
}
#[gpui::test]
fn at_rest_it_moves_only_as_often_as_one_sees(cx: &mut TestAppContext) {
    let (drawn, cx) = page(|| idle().into_any_element(), 0., cx);
    let steps = in_seconds(4, &drawn, cx);
    assert!((40..=80).contains(&steps), "{steps}");
}
#[gpui::test]
fn several_faces_step_together(cx: &mut TestAppContext) {
    fn asks() -> Avatar {
        agent("agent-2", "Pixel", None, "waiting", 40.).owned(Owner::Organization)
    }
    struct Two(Rc<Cell<usize>>);
    impl Render for Two {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div().child(working()).child(asks()).child(idle())
        }
    }
    let (_, cx) = page(|| idle().into_any_element(), 0., cx);
    let drawn = Rc::new(Cell::new(0));
    let count = drawn.clone();
    let _ = cx.update(|window, cx| window.replace_root(cx, |_, _| Two(count)));
    let steps = in_seconds(2, &drawn, cx);
    assert!((50..=61).contains(&steps), "{steps}");
}
#[gpui::test]
fn among_others_it_rests_until_the_pointer_comes(cx: &mut TestAppContext) {
    rests(|| idle().rests().into_any_element(), px(16.), cx);
}
/// As the mark of a secretary under a message: the button around it hears the pointer as well.
#[gpui::test]
fn it_rests_in_a_button(cx: &mut TestAppContext) {
    fn mark() -> AnyElement {
        let button = small_button("mark").child(idle().rests());
        // As wide as the face and its padding, as in the row of marks.
        let row = div().flex().child(button.tooltip("Mochi"));
        row.into_any_element()
    }
    rests(mark, px(16.), cx);
}
/// The agent is the small face at the corner of whoever it works for.
#[gpui::test]
fn it_rests_at_the_corner_of_its_owner(cx: &mut TestAppContext) {
    let face = || {
        let face = idle().owned(Owner::Organization);
        face.rests().into_any_element()
    };
    rests(face, px(26.), cx);
}
fn rests(face: fn() -> AnyElement, at: Pixels, cx: &mut TestAppContext) {
    let (drawn, cx) = page(face, 0., cx);
    assert_eq!(in_seconds(2, &drawn, cx), 0);
    cx.simulate_mouse_move(point(at, at), None, Modifiers::default());
    let steps = in_seconds(2, &drawn, cx);
    assert!((50..=62).contains(&steps), "{steps}");
    // It comes to rest, and then it is quiet again.
    cx.simulate_mouse_move(point(px(300.), px(300.)), None, Modifiers::default());
    in_seconds(1, &drawn, cx);
    assert_eq!(in_seconds(2, &drawn, cx), 0);
    // The pointer can also leave the window from the face, without a move to anywhere else.
    cx.simulate_mouse_move(point(at, at), None, Modifiers::default());
    assert!(in_seconds(1, &drawn, cx) > 0);
    cx.simulate_event(MouseExitEvent {
        position: point(px(-1.), at),
        ..Default::default()
    });
    in_seconds(1, &drawn, cx);
    assert_eq!(in_seconds(2, &drawn, cx), 0);
}
#[gpui::test]
fn at_work_it_moves_among_others_too(cx: &mut TestAppContext) {
    let (drawn, cx) = page(|| working().rests().into_any_element(), 0., cx);
    assert!(in_seconds(1, &drawn, cx) > 20);
}
#[gpui::test]
fn it_holds_still_where_it_should(cx: &mut TestAppContext) {
    let (drawn, cx) = page(|| working().still().into_any_element(), 0., cx);
    cx.simulate_mouse_move(point(px(16.), px(16.)), None, Modifiers::default());
    assert_eq!(in_seconds(1, &drawn, cx), 0);
}
#[gpui::test]
fn it_holds_still_out_of_sight(cx: &mut TestAppContext) {
    let (drawn, cx) = page(|| working().into_any_element(), 5000., cx);
    assert_eq!(in_seconds(1, &drawn, cx), 0);
}
#[gpui::test]
fn it_holds_still_with_less_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (drawn, cx) = page(|| working().into_any_element(), 0., cx);
    assert_eq!(in_seconds(1, &drawn, cx), 0);
}
