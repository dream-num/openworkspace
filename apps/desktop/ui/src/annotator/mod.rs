//! Drawing on a picture before it is sent: a new screenshot, or a picture that is attached or open. It fills
//! the window on a dark ground in both themes, as the page's does, so that the picture is what one sees. What comes out is a
//! new picture. The one that went in is never changed.

mod bar;
pub mod model;
pub mod render;
mod stage;

use crate::{Words, capture::Picture, work};
use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Point, Render, RenderImage, SharedString, Styled, Subscription, Window,
    div, point, prelude::*, px, rgb,
};
use gpui_component::{
    WindowExt,
    input::{Enter, TextareaState},
};
use model::{Area, COLOURS, History, LETTERS, Mark, Place, Shape, Tool, WIDTHS, at};
use std::{cell::Cell, rc::Rc, sync::Arc};

/// The colours of the page's (`annotator.css`), which are the same on every pack and in both themes.
const GROUND: u32 = 0x131314;
const BAR: u32 = 0x1e1f20;
const INK: u32 = 0xe3e3e3;
const FAINT: u32 = 0xc4c7c5;
const LINE: u32 = 0x444746;
const ACCENT: u32 = 0xa8c7fa;
const ON_ACCENT: u32 = 0x062e6f;
const CHOSEN: u32 = 0x004a77;
const ON_CHOSEN: u32 = 0xc2e7ff;

/// A dialog keeps this distance from the window's edges.
const MARGIN: f32 = 16.;
/// What holds the bars only cuts straight, so they round their own corners.
const ROUND: f32 = 12.;
const MOST: f32 = 8.;
/// How far a mark goes with one press of an arrow, in points of the picture, and with Shift.
const PACE: (f32, f32) = (1., 10.);
/// A pointer that went no further than this only clicked.
const CLICK: f32 = 4.;

type Done = Box<dyn FnOnce(Picture, &mut Window, &mut App)>;

/// Draws on a picture. `done` is given the new one, unless whoever draws thinks better of it. The button that ends it
/// says `action`.
pub fn annotate(
    picture: Picture,
    action: impl Into<SharedString>,
    done: impl FnOnce(Picture, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let action = action.into();
    // Each dialog stands a little lower than the one it covers.
    let under = if window.has_active_dialog(cx) {
        MARGIN
    } else {
        0.
    };
    let view = cx.new(|cx| Annotator::new(picture, action, Box::new(done), under, cx));
    let focus = view.read(cx).focus.clone();
    crate::said::done(window, cx);
    window.open_dialog(cx, move |dialog, window, _| {
        let whole = crate::frame::inner(window).size;
        dialog
            .p_0()
            .border_0()
            .rounded(px(ROUND))
            .margin_top(px(MARGIN))
            .w(whole.width)
            .max_w(whole.width)
            .h(whole.height)
            .bg(rgb(GROUND))
            .close_button(false)
            .overlay_closable(false)
            // Escape and Enter mean something else while one writes or has chosen a mark.
            .keyboard(false)
            .child(view.clone())
    });
    window.focus(&focus, cx);
}

/// What the pointer is doing while it is held down.
enum Drag {
    /// A new mark, or a new crop, from here on.
    Draw { from: Place },
    /// A mark, as it was, that is moved from here.
    Move { from: Place, was: Mark },
    /// One of its holds.
    Hold { hold: usize, was: Mark },
    /// The crop, as it was, moved or by one of its holds. What it is moved by is a mark in its place.
    Crop {
        hold: Option<usize>,
        from: Place,
        was: Mark,
    },
    /// The picture, by the space bar or the middle button.
    Pan {
        from: Point<Pixels>,
        was: Point<Pixels>,
    },
}

/// Letters that are being written.
struct Writing {
    at: Place,
    field: Entity<TextareaState>,
    colour: u32,
    width: f32,
    /// The mark that is written anew.
    of: Option<usize>,
    _changed: Subscription,
}

/// A mark made into points, for as long as it stays as it is.
struct Sprite {
    /// The mark itself last. A mosaic also depends on those before it.
    of: Vec<Mark>,
    share: f32,
    image: Arc<RenderImage>,
}

pub struct Annotator {
    picture: Picture,
    shown: Arc<RenderImage>,
    action: SharedString,
    done: Option<Done>,
    history: History,
    tool: Tool,
    colour: u32,
    /// How wide a line is on the screen, whatever the zoom: thin stays thin.
    width: f32,
    chosen: Option<usize>,
    /// What is drawn or moved now, in place of what the history has.
    live: Option<Mark>,
    cropping: Option<Area>,
    drag: Option<Drag>,
    writing: Option<Writing>,
    sprites: Vec<Sprite>,
    /// One is all of the picture, as large as the window allows.
    zoom: f32,
    offset: Point<Pixels>,
    /// Where the stage is, known once it was drawn.
    stage: Rc<Cell<Bounds<Pixels>>>,
    /// The finished picture is being made.
    ends: bool,
    pans: bool,
    /// How much of the window's height another dialog takes.
    under: f32,
    focus: FocusHandle,
}

impl Annotator {
    fn new(
        picture: Picture,
        action: SharedString,
        done: Done,
        under: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        // Finding the system's fonts takes a moment, which is better taken now than at the first letter.
        let renderer = cx.svg_renderer();
        drop(work::apart(move || {
            render::width_of("a\u{4f60}", 12., &renderer)
        }));
        cx.on_release(|this, cx| {
            let sprites = this.sprites.drain(..).map(|sprite| sprite.image);
            for image in sprites.chain([this.shown.clone()]) {
                cx.drop_image(image, None);
            }
        })
        .detach();
        Self {
            shown: picture.clone().image(),
            picture,
            action,
            done: Some(done),
            history: History::default(),
            tool: Tool::Rectangle,
            colour: COLOURS[0],
            width: WIDTHS[0],
            chosen: None,
            live: None,
            cropping: None,
            drag: None,
            writing: None,
            sprites: vec![],
            zoom: 1.,
            offset: Point::default(),
            stage: Rc::default(),
            ends: false,
            pans: false,
            under,
            focus: cx.focus_handle(),
        }
    }

    fn size(&self) -> (f32, f32) {
        (self.picture.width as f32, self.picture.height as f32)
    }
    /// How large a point of the picture is on the screen.
    fn share(&self) -> f32 {
        let (stage, (width, height)) = (self.stage.get().size, self.size());
        let room = |side: Pixels| (f32::from(side) - 48.).max(1.);
        let fits = (room(stage.width) / width).min(room(stage.height) / height);
        fits.min(1.) * self.zoom
    }
    /// Where the near corner of the picture is in the window.
    fn corner(&self) -> Point<Pixels> {
        let (stage, (width, height), share) = (self.stage.get(), self.size(), self.share());
        let place = |from: Pixels, room: Pixels, own: f32, offset: Pixels| {
            let own = px(own * share);
            // What is larger than the stage is moved to its edges and no further.
            let most = ((own - room) / 2. + px(24.)).max(px(0.));
            from + (room - own) / 2. + offset.clamp(-most, most)
        };
        point(
            place(stage.origin.x, stage.size.width, width, self.offset.x),
            place(stage.origin.y, stage.size.height, height, self.offset.y),
        )
    }
    fn place(&self, pointer: Point<Pixels>) -> Place {
        let (corner, share) = (self.corner(), self.share());
        at(
            (pointer.x - corner.x) / px(share),
            (pointer.y - corner.y) / px(share),
        )
    }
    /// The nearest place on the picture.
    fn within(&self, place: Place) -> Place {
        let (width, height) = self.size();
        at(place.x.clamp(0., width), place.y.clamp(0., height))
    }
    /// Makes it larger or smaller around a place in the window, which stays where it is.
    fn zoom(&mut self, to: f32, around: Point<Pixels>, cx: &mut Context<Self>) {
        let under = self.place(around);
        self.zoom = to.clamp(1., MOST);
        let moved = {
            let (corner, share) = (self.corner(), self.share());
            point(
                around.x - corner.x - px(under.x * share),
                around.y - corner.y - px(under.y * share),
            )
        };
        self.offset = if self.zoom == 1. {
            Point::default()
        } else {
            self.offset + moved
        };
        cx.notify();
    }
    fn zoom_by(&mut self, by: f32, cx: &mut Context<Self>) {
        let middle = self.stage.get().center();
        self.zoom(self.zoom * by, middle, cx);
    }

    fn mark(&self, shape: Shape) -> Mark {
        Mark {
            shape,
            colour: self.colour,
            width: self.width / self.share(),
        }
    }
    /// What is to be seen of a mark now.
    fn seen(&self, at: usize) -> &Mark {
        let live = self.live.as_ref().filter(|_| self.chosen == Some(at));
        live.unwrap_or(&self.history.now().marks[at])
    }
    fn choose(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.write_down(cx);
        self.tool = tool;
        if tool != Tool::Select {
            self.chosen = None;
        }
        cx.notify();
    }
    /// Changes the look of what is chosen, and of what is drawn from now on.
    fn restyle(&mut self, change: impl Fn(&mut Mark), cx: &mut Context<Self>) {
        if let Some(chosen) = self.chosen {
            self.history.change(|now| change(&mut now.marks[chosen]));
            self.measure(chosen, cx);
        }
        if let Some(writing) = &mut self.writing {
            (writing.colour, writing.width) = (self.colour, self.width);
        }
        cx.notify();
    }
    /// Letters of another size need another width.
    fn measure(&mut self, chosen: usize, cx: &App) {
        let renderer = cx.svg_renderer();
        // It belongs to the step before, and is none of its own.
        self.history.amend(|now| {
            let mark = &mut now.marks[chosen];
            let letters = mark.letters();
            if let Shape::Text(_, text, wide) = &mut mark.shape {
                *wide = render::width_of(text, letters, &renderer);
            }
        });
    }
    fn delete(&mut self, cx: &mut Context<Self>) {
        if let Some(chosen) = self.chosen.take() {
            self.history.change(|now| drop(now.marks.remove(chosen)));
            cx.notify();
        }
    }
    fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        self.writing = None;
        self.chosen = None;
        if back {
            self.history.undo();
        } else {
            self.history.redo();
        }
        cx.notify();
    }

    fn write(&mut self, to: Place, of: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let before = of.map(|of| self.history.now().marks[of].clone());
        let (from, text, colour, width) = match &before {
            Some(
                mark @ Mark {
                    shape: Shape::Text(from, text, _),
                    ..
                },
            ) => (*from, text.clone(), mark.colour, mark.width * self.share()),
            _ => (to, String::new(), self.colour, self.width),
        };
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 12)
                .submit_on_enter(true)
                .default_value(text)
        });
        field.update(cx, |field, cx| field.focus(window, cx));
        self.chosen = None;
        self.writing = Some(Writing {
            at: from,
            _changed: cx.observe(&field, |_, _, cx| cx.notify()),
            field,
            colour,
            width,
            of,
        });
        cx.notify();
    }
    /// Makes what was written a mark.
    fn write_down(&mut self, cx: &mut Context<Self>) {
        let Some(writing) = self.writing.take() else {
            return;
        };
        let text = writing.field.read(cx).value().trim_end().to_owned();
        let width = writing.width / self.share();
        let wide = render::width_of(&text, width * LETTERS, &cx.svg_renderer());
        let mark = Mark {
            shape: Shape::Text(writing.at, text, wide),
            colour: writing.colour,
            width,
        };
        self.history.change(|now| match writing.of {
            Some(of) if mark.is_there() => now.marks[of] = mark,
            Some(of) => drop(now.marks.remove(of)),
            None if mark.is_there() => now.marks.push(mark),
            None => {}
        });
        cx.notify();
    }

    /// Makes the finished picture and hands it over. A large one takes a moment, in which the window goes on.
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.write_down(cx);
        if std::mem::replace(&mut self.ends, true) {
            return;
        }
        let (picture, drawing) = (self.picture.clone(), self.history.now().clone());
        let renderer = cx.svg_renderer();
        let made = work::apart(move || render::finished(&picture, &drawing, &renderer));
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.ends = false;
                if let (Ok(made), Some(done)) = (made, this.done.take()) {
                    window.close_dialog(cx);
                    window.defer(cx, move |window, cx| done(made, window, cx));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    /// Leaves without a new picture. What was drawn is asked for first.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.history.undoes() {
            crate::parts::confirm(
                cx.text("ui.discard.title"),
                cx.text("ui.annotator.discard"),
                cx.text("ui.discard"),
                true,
                |window, cx| window.close_dialog(cx),
                window,
                cx,
            );
        } else {
            window.close_dialog(cx);
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        let main = held.secondary(cx);
        if self.writing.is_some() {
            // The field has every other key, and hands Enter on by itself.
            if key != "escape" {
                return;
            }
            self.writing = None;
            cx.stop_propagation();
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        let pace = if held.shift { PACE.1 } else { PACE.0 };
        match key {
            "z" if main => self.step(!held.shift, cx),
            "y" if main => self.step(false, cx),
            "=" | "+" => self.zoom_by(1.25, cx),
            "-" => self.zoom_by(0.8, cx),
            "0" => self.zoom_by(0., cx),
            "escape" if self.chosen.take().is_some() => cx.notify(),
            "escape" => self.leave(window, cx),
            "enter" => self.finish(window, cx),
            "backspace" | "delete" => self.delete(cx),
            "left" => self.nudge(at(-pace, 0.), cx),
            "right" => self.nudge(at(pace, 0.), cx),
            "up" => self.nudge(at(0., -pace), cx),
            "down" => self.nudge(at(0., pace), cx),
            "space" if !self.pans => {
                self.pans = true;
                cx.notify();
            }
            key if !held.modified() => match bar::TOOLS.iter().find(|tool| tool.key == key) {
                Some(tool) => self.choose(tool.tool, cx),
                None => return,
            },
            _ => return,
        }
        cx.stop_propagation();
    }
    fn nudge(&mut self, by: Place, cx: &mut Context<Self>) {
        if let Some(chosen) = self.chosen {
            self.history.change(|now| now.marks[chosen].move_by(by));
            cx.notify();
        }
    }
}

impl Render for Annotator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let high = crate::frame::inner(window).size.height - px(2. * MARGIN + self.under);
        div()
            .flex()
            .flex_col()
            .w_full()
            .h(high)
            .rounded(px(ROUND))
            .overflow_hidden()
            .bg(rgb(GROUND))
            .text_color(rgb(INK))
            .text_size(px(14.))
            .track_focus(&self.focus)
            .key_context("Annotator")
            .capture_key_down(cx.listener(Self::key))
            // Whatever does not answer it lets the dialog do so, which would close it.
            .on_action(cx.listener(|this, _: &Enter, window, cx| {
                if this.writing.is_some() {
                    this.write_down(cx);
                    window.focus(&this.focus, cx);
                }
            }))
            .on_key_up(cx.listener(|this, event: &gpui::KeyUpEvent, _, cx| {
                if event.keystroke.key == "space" {
                    this.pans = false;
                    cx.notify();
                }
            }))
            .child(self.bar(window, cx))
            .child(self.stage(window, cx))
            .child(self.foot(cx))
    }
}
