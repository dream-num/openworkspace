//! The picture, what is drawn on it, and the pointer over it.

use super::{
    ACCENT, Annotator, CLICK, Drag, FAINT, Sprite,
    model::{Area, LETTERS, LINE, Mark, Place, Shape, Tool, at},
    render,
};
use crate::{Named, Words};
use gpui::{
    AnyElement, Bounds, Context, CursorStyle, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PinchEvent, Pixels, Point, RenderImage,
    ScrollEvent, Styled, Window, canvas, div, img, point, prelude::*, px, rgb, rgba, size,
};
use gpui_component::{Size, input::Textarea};
use std::sync::Arc;

/// How large the squares are by which something is taken hold of, and how near the pointer has to be.
const HOLD: f32 = 9.;
const NEAR: f32 = 9.;
/// A sprite is no larger than this: what is larger on the screen is drawn as the file has it, and stretched.
const LARGEST: f32 = 4096.;

impl Annotator {
    /// A place of the picture in the stage.
    fn on_stage(&self, place: Place) -> Point<Pixels> {
        let (corner, share, stage) = (self.corner(), self.share(), self.stage.get().origin);
        point(
            corner.x - stage.x + px(place.x * share),
            corner.y - stage.y + px(place.y * share),
        )
    }
    fn box_of(&self, area: Area) -> Bounds<Pixels> {
        let share = self.share();
        Bounds::new(
            self.on_stage(area.near),
            size(px(area.wide() * share), px(area.high() * share)),
        )
    }
    /// How near is near, in points of the picture.
    fn give(&self, on_screen: f32) -> f32 {
        on_screen / self.share()
    }
    fn hold_at(&self, mark: &Mark, place: Place) -> Option<usize> {
        let give = self.give(NEAR);
        let near =
            |hold: &Place| (hold.x - place.x).abs() <= give && (hold.y - place.y).abs() <= give;
        mark.holds().iter().position(near)
    }
    fn crop(&self) -> Option<Area> {
        self.cropping.or(self.history.now().crop)
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if event.button == MouseButton::Middle || self.pans {
            self.drag = Some(Drag::Pan {
                from: event.position,
                was: self.offset,
            });
            return;
        }
        let place = self.place(event.position);
        let wrote = self.writing.is_some();
        self.write_down(cx);
        window.focus(&self.focus, cx);
        if self.tool == Tool::Crop {
            self.press_crop(place);
            return cx.notify();
        }
        let give = self.give(4.);
        // What is chosen is taken hold of with every tool: one puts right at once what one has just drawn.
        if let Some(chosen) = self.chosen {
            let mark = self.history.now().marks[chosen].clone();
            if let Some(hold) = self.hold_at(&mark, place) {
                self.drag = Some(Drag::Hold { hold, was: mark });
                return;
            }
            if mark.touched(place, give) && event.click_count < 2 {
                self.drag = Some(Drag::Move {
                    from: place,
                    was: mark,
                });
                return;
            }
        }
        let touched = self.history.now().touched(place, give);
        let is_text = |at: &usize| matches!(self.history.now().marks[*at].shape, Shape::Text(..));
        let text = touched.filter(is_text);
        match self.tool {
            Tool::Select => {
                self.chosen = touched;
                if let Some(text) = text.filter(|_| event.click_count == 2) {
                    self.write(place, Some(text), window, cx);
                } else if let Some(touched) = touched {
                    let was = self.history.now().marks[touched].clone();
                    self.drag = Some(Drag::Move { from: place, was });
                }
            }
            Tool::Text => match text {
                Some(text) => self.write(place, Some(text), window, cx),
                // The click that ends a text begins no other.
                None if wrote => {}
                None => {
                    // The letters stand where one pointed, not below it.
                    let up = self.width * LETTERS * LINE / 2. / self.share();
                    self.write(at(place.x, place.y - up), None, window, cx);
                }
            },
            Tool::Number => {
                let number = self.history.now().next_number();
                let mark = self.mark(Shape::Number(self.within(place), number));
                self.add(mark);
            }
            _ => {
                self.chosen = None;
                self.drag = Some(Drag::Draw {
                    from: self.within(place),
                });
                self.draw(self.within(place), false);
            }
        }
        cx.notify();
    }
    /// The crop is moved and made larger as a box is.
    fn press_crop(&mut self, place: Place) {
        let mark = |area| self.mark(Shape::Rectangle(area));
        let now = self.history.now().crop.map(mark);
        let hold = now.as_ref().and_then(|now| self.hold_at(now, place));
        self.drag = Some(match now {
            Some(was) if hold.is_some() || was.frame().has(place) => Drag::Crop {
                hold,
                from: place,
                was,
            },
            _ => Drag::Draw {
                from: self.within(place),
            },
        });
    }
    fn add(&mut self, mark: Mark) {
        self.history.change(|now| now.marks.push(mark));
        self.chosen = Some(self.history.now().marks.len() - 1);
    }

    /// The mark that is drawn, now that the pointer is there. With Shift a box is a square and a line is level,
    /// upright or between both.
    fn draw(&mut self, to: Place, even: bool) {
        let Some(Drag::Draw { from }) = self.drag else {
            return;
        };
        let (x, y) = (to.x - from.x, to.y - from.y);
        let square = || {
            let side = x.abs().max(y.abs());
            at(from.x + side.copysign(x), from.y + side.copysign(y))
        };
        let straight = || {
            let turn = y.atan2(x);
            let eighth = std::f32::consts::FRAC_PI_4;
            let turn = (turn / eighth).round() * eighth;
            let long = x.hypot(y);
            at(from.x + long * turn.cos(), from.y + long * turn.sin())
        };
        let corner = if even { self.within(square()) } else { to };
        let area = Area::between(from, corner);
        let end = if even { straight() } else { to };
        let mut all = match self.live.take().map(|mark| mark.shape) {
            Some(Shape::Pen(all) | Shape::Marker(all)) if !even => all,
            _ => vec![from],
        };
        if all.last() != Some(&end) {
            all.push(end);
        }
        let shape = match self.tool {
            Tool::Crop => {
                self.cropping = Some(area);
                return;
            }
            Tool::Rectangle => Shape::Rectangle(area),
            Tool::Ellipse => Shape::Ellipse(area),
            Tool::Line => Shape::Line(from, end),
            Tool::Arrow => Shape::Arrow(from, end),
            Tool::Mosaic => Shape::Mosaic(area),
            Tool::Pen => Shape::Pen(all),
            Tool::Marker => Shape::Marker(all),
            Tool::Select | Tool::Text | Tool::Number => return,
        };
        self.live = Some(self.mark(shape));
    }

    fn pull(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let place = self.place(event.position);
        match &self.drag {
            Some(Drag::Draw { .. }) => self.draw(self.within(place), event.modifiers.shift),
            Some(Drag::Move { from, was }) => {
                let mut mark = was.clone();
                mark.move_by(at(place.x - from.x, place.y - from.y));
                self.live = Some(mark);
            }
            Some(Drag::Hold { hold, was }) => self.live = Some(was.held(*hold, place)),
            Some(Drag::Crop { hold, from, was }) => {
                let mut mark = was.clone();
                match hold {
                    Some(hold) => mark = mark.held(*hold, self.within(place)),
                    None => {
                        let ((width, height), frame) = (self.size(), was.frame());
                        let by = |by: f32, near: f32, far: f32, most: f32| {
                            by.clamp(-near, (most - far).max(-near))
                        };
                        mark.move_by(at(
                            by(place.x - from.x, frame.near.x, frame.far.x, width),
                            by(place.y - from.y, frame.near.y, frame.far.y, height),
                        ));
                    }
                }
                self.cropping = Some(mark.frame());
            }
            Some(Drag::Pan { from, was }) => self.offset = *was + (event.position - *from),
            None => return,
        }
        cx.notify();
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let (live, crop) = (self.live.take(), self.cropping.take());
        match drag {
            Drag::Draw { .. } if self.tool == Tool::Crop => {
                let least = self.give(CLICK);
                // One click keeps all of the picture.
                let crop = crop.filter(|crop| crop.wide() >= least && crop.high() >= least);
                self.history.change(|now| now.crop = crop);
            }
            Drag::Draw { .. } => {
                if let Some(mark) = live.filter(Mark::is_there) {
                    self.add(mark);
                    // One draws on with these, and does not want them moved.
                    if matches!(self.tool, Tool::Pen | Tool::Marker) {
                        self.chosen = None;
                    }
                }
            }
            Drag::Move { .. } | Drag::Hold { .. } => {
                if let (Some(mark), Some(chosen)) = (live, self.chosen) {
                    self.history.change(|now| now.marks[chosen] = mark);
                    self.measure(chosen, cx);
                }
            }
            Drag::Crop { .. } => {
                if crop.is_some() {
                    self.history.change(|now| now.crop = crop);
                }
            }
            Drag::Pan { .. } => {}
        }
        cx.notify();
    }

    /// The marks as points, for the size they have now. Only what changed is made again.
    fn sprites(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(Arc<RenderImage>, Area)> {
        let renderer = cx.svg_renderer();
        let whole = {
            let (width, height) = self.size();
            Area::between(at(0., 0.), at(width, height))
        };
        let share = (self.share() * window.scale_factor()).min(1.);
        let hidden = self.writing.as_ref().and_then(|writing| writing.of);
        let marks = (0..self.history.now().marks.len()).filter(|at| Some(*at) != hidden);
        let mut marks: Vec<Mark> = marks.map(|at| self.seen(at).clone()).collect();
        if matches!(self.drag, Some(Drag::Draw { .. })) {
            marks.extend(self.live.clone());
        }
        let (mut before, mut all) = (std::mem::take(&mut self.sprites), vec![]);
        for (at, mark) in marks.iter().enumerate() {
            let mosaic = match mark.shape {
                Shape::Mosaic(area) => Some(area),
                _ => None,
            };
            let covers = mosaic.unwrap_or_else(|| mark.covers()).shared(&whole);
            let Some(area) = covers.filter(|_| mark.is_there()) else {
                continue;
            };
            let share = if mosaic.is_some() {
                1.
            } else {
                share.min(LARGEST / area.wide().max(area.high()))
            };
            let under = marks[..at]
                .iter()
                .filter(|mark| mosaic.is_some_and(|area| mark.covers().shared(&area).is_some()));
            let of: Vec<Mark> = under.chain([mark]).cloned().collect();
            let same = |sprite: &Sprite| sprite.share == share && sprite.of == of;
            if let Some(at) = before.iter().position(same) {
                let sprite = before.swap_remove(at);
                all.push((sprite.image.clone(), area));
                self.sprites.push(sprite);
                continue;
            }
            let side = |long: f32| ((long * share).ceil() as u32).max(1);
            let image = match mosaic {
                Some(area) => Some(
                    render::mosaic(&self.picture, &of[..of.len() - 1], area, &renderer).image(),
                ),
                None => render::sprite(
                    mark,
                    area,
                    (side(area.wide()), side(area.high())),
                    &renderer,
                ),
            };
            if let Some(image) = image.and_then(|image| render::edged(&image)) {
                all.push((image.clone(), area));
                self.sprites.push(Sprite { of, share, image });
            }
        }
        for sprite in before {
            cx.drop_image(sprite.image, Some(window));
        }
        all
    }

    fn cursor(&self, window: &Window) -> CursorStyle {
        if self.pans || matches!(self.drag, Some(Drag::Pan { .. })) {
            return CursorStyle::OpenHand;
        }
        let place = self.place(window.mouse_position());
        let give = self.give(4.);
        let over_chosen = self.chosen.is_some_and(|chosen| {
            let mark = self.seen(chosen);
            self.hold_at(mark, place).is_some() || mark.touched(place, give)
        });
        match self.tool {
            _ if over_chosen => CursorStyle::PointingHand,
            Tool::Select if self.history.now().touched(place, give).is_some() => {
                CursorStyle::PointingHand
            }
            Tool::Select => CursorStyle::Arrow,
            Tool::Text => CursorStyle::IBeam,
            _ => CursorStyle::Crosshair,
        }
    }

    pub(super) fn stage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let sprites = self.sprites(window, cx);
        let (width, height) = self.size();
        let laid = |image: Arc<RenderImage>, area: Area| {
            let at = self.box_of(area);
            img(image)
                .absolute()
                .left(at.origin.x)
                .top(at.origin.y)
                .w(at.size.width)
                .h(at.size.height)
        };
        let whole = Area::between(at(0., 0.), at(width, height));
        let known = self.stage.get().size.width > px(0.);
        let (stage, view) = (self.stage.clone(), cx.entity());
        let measured = canvas(
            move |bounds, _, cx| {
                // The first time nobody knew how large it is.
                if stage.replace(bounds) != bounds {
                    cx.defer(move |cx| view.update(cx, |_, cx| cx.notify()));
                }
            },
            |_, _, _, _| {},
        );
        let mut all = div()
            .id("annotator-stage")
            .relative()
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_hidden()
            .cursor(self.cursor(window))
            .child(measured.absolute().inset_0().size_full())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::press))
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                // The pointer's shape depends on what is under it.
                if this.drag.is_none() {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                cx.stop_propagation();
                let by = event.delta.pixel_delta(window.line_height());
                if event.modifiers.secondary(cx) {
                    let by = (f32::from(by.y) / 200.).exp();
                    this.zoom(this.zoom * by, event.position, cx);
                } else if this.zoom > 1. {
                    this.offset += by;
                    cx.notify();
                }
            }))
            .on_pinch(cx.listener(|this, event: &PinchEvent, _, cx| {
                this.zoom(this.zoom * (1. + event.delta), event.position, cx);
            }));
        if known {
            // The outermost points are only there for the edges, and are not seen.
            let sprites = sprites.into_iter().map(|(image, area)| {
                let (at, own) = (self.box_of(area), image.size(0));
                let point = size(
                    at.size.width / (own.width.0 - 2) as f32,
                    at.size.height / (own.height.0 - 2) as f32,
                );
                let whole = img(image)
                    .absolute()
                    .left(-point.width)
                    .top(-point.height)
                    .w(at.size.width + point.width * 2.)
                    .h(at.size.height + point.height * 2.);
                div()
                    .absolute()
                    .left(at.origin.x)
                    .top(at.origin.y)
                    .w(at.size.width)
                    .h(at.size.height)
                    .overflow_hidden()
                    .child(whole)
            });
            all = all.child(laid(self.shown.clone(), whole)).children(sprites);
            all = all.children(self.dimmed()).children(self.frames());
            all = all.children(self.field(cx));
        }
        all.children(self.hears(cx))
            .named("annotator-stage")
            .into_any_element()
    }

    /// Hears the pointer wherever it goes while something is held.
    fn hears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.drag.as_ref()?;
        let this = cx.entity();
        let heard = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moving = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moving.update(cx, |this, cx| this.pull(event, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        this.update(cx, Self::let_go);
                    }
                });
            },
        );
        Some(heard.absolute().inset_0().size_full().into_any_element())
    }

    /// What a crop leaves out is half as bright, and what it keeps has a white edge.
    fn dimmed(&self) -> Vec<AnyElement> {
        let Some(crop) = self.crop() else {
            return vec![];
        };
        let (width, height) = self.size();
        let part = |x: f32, y: f32, far_x: f32, far_y: f32| {
            let at = self.box_of(Area::between(at(x, y), at(far_x, far_y)));
            div()
                .absolute()
                .left(at.origin.x)
                .top(at.origin.y)
                .w(at.size.width)
                .h(at.size.height)
        };
        let Area { near, far } = crop;
        let dim = [
            part(0., 0., width, near.y),
            part(0., far.y, width, height),
            part(0., near.y, near.x, far.y),
            part(far.x, near.y, width, far.y),
        ];
        let dim = dim.into_iter().map(|part| part.bg(rgba(0x00000080)));
        let edge = part(near.x, near.y, far.x, far.y)
            .border_1()
            .border_color(rgb(0xffffff));
        dim.chain([edge])
            .map(IntoElement::into_any_element)
            .collect()
    }

    /// The squares by which what is chosen is taken hold of.
    fn frames(&self) -> Vec<AnyElement> {
        let crop = self.crop().filter(|_| self.tool == Tool::Crop);
        let crop = crop.map(|area| self.mark(Shape::Rectangle(area)));
        let chosen = self.chosen.map(|chosen| self.seen(chosen).clone());
        let Some(mark) = crop.clone().or(chosen) else {
            return vec![];
        };
        let hold = |place: Place| {
            let at = self.on_stage(place);
            div()
                .absolute()
                .left(at.x - px(HOLD / 2.))
                .top(at.y - px(HOLD / 2.))
                .size(px(HOLD))
                .rounded(px(2.))
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(rgb(0x1a73e8))
        };
        let around = matches!(
            mark.shape,
            Shape::Text(..) | Shape::Mosaic(_) | Shape::Pen(_) | Shape::Marker(_)
        );
        let edge = (crop.is_none() && around).then(|| {
            let at = self.box_of(mark.frame());
            div()
                .absolute()
                .left(at.origin.x)
                .top(at.origin.y)
                .w(at.size.width)
                .h(at.size.height)
                .border_1()
                .border_dashed()
                .border_color(rgb(ACCENT))
        });
        let holds = mark.holds().into_iter().map(hold);
        edge.into_iter()
            .chain(holds)
            .map(IntoElement::into_any_element)
            .collect()
    }

    /// The field in which letters are written, where they will stand and as large as they will be.
    fn field(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let writing = self.writing.as_ref()?;
        let at = self.on_stage(writing.at);
        let letters = writing.width * LETTERS;
        let room = self.stage.get().size.width - at.x;
        let field = Textarea::new(&writing.field)
            .appearance(false)
            .aria_label(cx.text("ui.annotator.write"));
        let field = field
            .p_0()
            .text_color(rgb(writing.colour))
            .text_size(px(letters))
            .line_height(px(letters * LINE))
            .font_weight(FontWeight::MEDIUM);
        // The library's field has a margin inside, and the frame a line.
        let (left, top) = (Size::Medium.input_px(), Size::Medium.input_py());
        Some(
            div()
                .absolute()
                .left(at.x - left - px(1.))
                .top(at.y - top - px(1.))
                .w((room - px(8.)).clamp(px(120.), px(560.)))
                .rounded(px(4.))
                .border_1()
                .border_dashed()
                .border_color(rgb(FAINT))
                .occlude()
                .child(field)
                .named("annotator-text")
                .into_any_element(),
        )
    }
}
