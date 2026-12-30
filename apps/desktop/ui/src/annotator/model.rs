//! What is drawn on a picture, apart from how it looks and how it is handled. Everything is in points of the picture
//! itself, so that it does not matter how large the picture is shown while somebody draws.

/// The colours of the page's annotator (`platform/client-core/src/annotator/model.ts`), and white, which is seen on a
/// dark picture.
pub const COLOURS: [u32; 6] = [0xd93025, 0xf9ab00, 0x188038, 0x1a73e8, 0x202124, 0xffffff];
/// How wide a line is on the screen while it is drawn.
pub const WIDTHS: [f32; 3] = [3., 6., 12.];
/// Letters are so many times as high as a line is wide.
pub const LETTERS: f32 = 6.;
/// A marker is so many times as wide as a line.
pub const MARKER: f32 = 4.;
/// From one line of letters to the next, in parts of their size.
pub const LINE: f32 = 1.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Crop,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Pen,
    Marker,
    Number,
    Text,
    Mosaic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
}
pub fn at(x: f32, y: f32) -> Place {
    Place { x, y }
}
impl Place {
    fn away(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn moved(self, by: Self) -> Self {
        at(self.x + by.x, self.y + by.y)
    }
    /// How far it is from the line between two others.
    fn to_line(self, one: Self, two: Self) -> f32 {
        let (x, y) = (two.x - one.x, two.y - one.y);
        let long = x * x + y * y;
        let part = if long == 0. {
            0.
        } else {
            (((self.x - one.x) * x + (self.y - one.y) * y) / long).clamp(0., 1.)
        };
        self.away(at(one.x + x * part, one.y + y * part))
    }
}

/// A box, whose far corner is not before its near one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub near: Place,
    pub far: Place,
}
impl Area {
    pub fn between(one: Place, two: Place) -> Self {
        Self {
            near: at(one.x.min(two.x), one.y.min(two.y)),
            far: at(one.x.max(two.x), one.y.max(two.y)),
        }
    }
    pub fn wide(&self) -> f32 {
        self.far.x - self.near.x
    }
    pub fn high(&self) -> f32 {
        self.far.y - self.near.y
    }
    pub fn grown(&self, by: f32) -> Self {
        Self {
            near: at(self.near.x - by, self.near.y - by),
            far: at(self.far.x + by, self.far.y + by),
        }
    }
    pub fn has(&self, place: Place) -> bool {
        (self.near.x..=self.far.x).contains(&place.x)
            && (self.near.y..=self.far.y).contains(&place.y)
    }
    /// What two have in common, or nothing.
    pub fn shared(&self, other: &Self) -> Option<Self> {
        let near = at(self.near.x.max(other.near.x), self.near.y.max(other.near.y));
        let far = at(self.far.x.min(other.far.x), self.far.y.min(other.far.y));
        (near.x < far.x && near.y < far.y).then_some(Self { near, far })
    }
    fn moved(self, by: Place) -> Self {
        Self {
            near: self.near.moved(by),
            far: self.far.moved(by),
        }
    }
    /// The eight places it is taken hold of by, from the near corner around it.
    fn holds(&self) -> [Place; 8] {
        let middle = at(
            (self.near.x + self.far.x) / 2.,
            (self.near.y + self.far.y) / 2.,
        );
        [
            self.near,
            at(middle.x, self.near.y),
            at(self.far.x, self.near.y),
            at(self.far.x, middle.y),
            self.far,
            at(middle.x, self.far.y),
            at(self.near.x, self.far.y),
            at(self.near.x, middle.y),
        ]
    }
    /// With one of those places put elsewhere.
    fn held(&self, hold: usize, to: Place) -> Self {
        let (mut near, mut far) = (self.near, self.far);
        match hold {
            0 | 6 | 7 => near.x = to.x,
            2..=4 => far.x = to.x,
            _ => {}
        }
        match hold {
            0..=2 => near.y = to.y,
            4..=6 => far.y = to.y,
            _ => {}
        }
        Self::between(near, far)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Rectangle(Area),
    Ellipse(Area),
    Line(Place, Place),
    Arrow(Place, Place),
    Pen(Vec<Place>),
    Marker(Vec<Place>),
    /// A number in a disc, whose middle this is.
    Number(Place, u32),
    /// Letters from here on, to the right and down, and how wide they are.
    Text(Place, String, f32),
    /// What is under it cannot be made out any more.
    Mosaic(Area),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub colour: u32,
    pub width: f32,
}

impl Mark {
    /// How high its letters are.
    pub fn letters(&self) -> f32 {
        self.width * LETTERS
    }
    /// How far the middle of a number is from its edge.
    pub fn disc(&self) -> f32 {
        self.width * 4.
    }

    /// What it was drawn between, without the width of its line.
    pub fn frame(&self) -> Area {
        match &self.shape {
            Shape::Rectangle(area) | Shape::Ellipse(area) | Shape::Mosaic(area) => *area,
            Shape::Line(from, to) | Shape::Arrow(from, to) => Area::between(*from, *to),
            Shape::Pen(all) | Shape::Marker(all) => around(all),
            Shape::Number(middle, _) => Area::between(*middle, *middle).grown(self.disc()),
            Shape::Text(from, text, wide) => {
                let high = text.split('\n').count() as f32 * self.letters() * LINE;
                Area::between(*from, at(from.x + wide, from.y + high))
            }
        }
    }
    /// All of the picture it may cover.
    pub fn covers(&self) -> Area {
        let around = match self.shape {
            Shape::Rectangle(_) | Shape::Ellipse(_) | Shape::Line(..) | Shape::Pen(_) => {
                self.width / 2.
            }
            // Its head is wider than its line.
            Shape::Arrow(..) => self.width * 2.,
            Shape::Marker(_) => self.width * MARKER / 2.,
            // Letters may reach over their place a little.
            Shape::Text(..) => self.letters() / 4.,
            Shape::Number(..) | Shape::Mosaic(_) => 0.,
        };
        self.frame().grown(around + 1.)
    }

    /// Whether somebody who points there, give or take, points at it. A box that is only drawn around something is
    /// touched at its edge.
    pub fn touched(&self, place: Place, give: f32) -> bool {
        let near = self.width / 2. + give;
        match &self.shape {
            Shape::Rectangle(area) => {
                area.grown(near).has(place)
                    && !(area.wide() > near * 2.
                        && area.high() > near * 2.
                        && area.grown(-near).has(place))
            }
            Shape::Ellipse(area) => {
                let middle = at(
                    (area.near.x + area.far.x) / 2.,
                    (area.near.y + area.far.y) / 2.,
                );
                let away = |more: f32| {
                    let (wide, high) = (area.wide() / 2. + more, area.high() / 2. + more);
                    wide > 0.
                        && high > 0.
                        && ((place.x - middle.x) / wide).hypot((place.y - middle.y) / high) <= 1.
                };
                away(near) && !away(-near)
            }
            Shape::Line(from, to) | Shape::Arrow(from, to) => place.to_line(*from, *to) <= near,
            Shape::Pen(all) => along(all, place) <= near,
            Shape::Marker(all) => along(all, place) <= self.width * MARKER / 2. + give,
            Shape::Number(middle, _) => place.away(*middle) <= self.disc() + give,
            Shape::Text(..) | Shape::Mosaic(_) => self.frame().grown(give).has(place),
        }
    }

    pub fn move_by(&mut self, by: Place) {
        match &mut self.shape {
            Shape::Rectangle(area) | Shape::Ellipse(area) | Shape::Mosaic(area) => {
                *area = area.moved(by)
            }
            Shape::Line(from, to) | Shape::Arrow(from, to) => {
                (*from, *to) = (from.moved(by), to.moved(by))
            }
            Shape::Pen(all) | Shape::Marker(all) => {
                all.iter_mut().for_each(|place| *place = place.moved(by))
            }
            Shape::Number(at, _) | Shape::Text(at, ..) => *at = at.moved(by),
        }
    }
    /// The places it is taken hold of by, to make it larger or smaller.
    pub fn holds(&self) -> Vec<Place> {
        match &self.shape {
            Shape::Line(from, to) | Shape::Arrow(from, to) => vec![*from, *to],
            Shape::Number(..) | Shape::Text(..) => {
                // Both keep their proportions: a corner is enough.
                vec![self.frame().far]
            }
            _ => self.frame().holds().into(),
        }
    }
    /// The same with one of those places put elsewhere. `self` is as it was when it was taken hold of.
    pub fn held(&self, hold: usize, to: Place) -> Self {
        let mut mark = self.clone();
        let frame = self.frame();
        match &mut mark.shape {
            Shape::Rectangle(area) | Shape::Ellipse(area) | Shape::Mosaic(area) => {
                *area = frame.held(hold, to)
            }
            Shape::Line(from, end) | Shape::Arrow(from, end) => {
                *(if hold == 0 { from } else { end }) = to
            }
            Shape::Pen(all) | Shape::Marker(all) => {
                let new = frame.held(hold, to);
                let part =
                    |at: f32, near: f32, long: f32| if long > 0. { (at - near) / long } else { 0. };
                for place in all {
                    let across = part(place.x, frame.near.x, frame.wide());
                    let down = part(place.y, frame.near.y, frame.high());
                    *place = at(
                        new.near.x + across * new.wide(),
                        new.near.y + down * new.high(),
                    );
                }
            }
            Shape::Number(middle, _) => {
                let away = (to.x - middle.x).max(to.y - middle.y);
                mark.width = (away / 4.).max(1.);
            }
            Shape::Text(from, _, wide) => {
                let share =
                    ((to.y - from.y) / frame.high()).max((to.x - from.x) / frame.wide().max(1.));
                let share = share.max(1. / self.width.max(1.));
                *wide *= share;
                mark.width *= share;
            }
        }
        mark
    }
    /// Whether it is large enough to be seen at all.
    pub fn is_there(&self) -> bool {
        match &self.shape {
            Shape::Rectangle(area) | Shape::Ellipse(area) => {
                area.wide().max(area.high()) >= self.width
            }
            Shape::Mosaic(area) => area.wide() >= 1. && area.high() >= 1.,
            Shape::Line(from, to) => from.away(*to) >= 1.,
            // An arrow shorter than its head has no direction.
            Shape::Arrow(from, to) => from.away(*to) >= self.width * 2.,
            Shape::Pen(all) | Shape::Marker(all) => !all.is_empty(),
            Shape::Number(..) => true,
            Shape::Text(_, text, _) => !text.trim().is_empty(),
        }
    }
}
fn around(all: &[Place]) -> Area {
    let first = all.first().copied().unwrap_or_default();
    let grown = |area: Area, place: &Place| Area {
        near: at(area.near.x.min(place.x), area.near.y.min(place.y)),
        far: at(area.far.x.max(place.x), area.far.y.max(place.y)),
    };
    all.iter().fold(Area::between(first, first), grown)
}
fn along(all: &[Place], place: Place) -> f32 {
    if let [only] = all {
        return only.away(place);
    }
    let lines = all.windows(2).map(|two| place.to_line(two[0], two[1]));
    lines.fold(f32::MAX, f32::min)
}

/// All that was drawn, the later over the earlier, and what is kept of the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub marks: Vec<Mark>,
    pub crop: Option<Area>,
}
impl Drawing {
    /// The topmost mark at a place.
    pub fn touched(&self, place: Place, give: f32) -> Option<usize> {
        self.marks
            .iter()
            .rposition(|mark| mark.touched(place, give))
    }
    /// The number after the highest one there is.
    pub fn next_number(&self) -> u32 {
        let numbers = self.marks.iter().filter_map(|mark| match mark.shape {
            Shape::Number(_, number) => Some(number),
            _ => None,
        });
        numbers.max().unwrap_or(0) + 1
    }
}

/// What was drawn, step by step.
#[derive(Default)]
pub struct History {
    now: Drawing,
    past: Vec<Drawing>,
    future: Vec<Drawing>,
}
impl History {
    pub fn now(&self) -> &Drawing {
        &self.now
    }
    /// Does a step, which is one to undo if it changed anything.
    pub fn change(&mut self, change: impl FnOnce(&mut Drawing)) {
        let before = self.now.clone();
        change(&mut self.now);
        if self.now != before {
            self.past.push(before);
            self.future.clear();
        }
    }
    /// Puts the last step right, which stays one step.
    pub fn amend(&mut self, change: impl FnOnce(&mut Drawing)) {
        change(&mut self.now);
    }
    pub fn undoes(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn redoes(&self) -> bool {
        !self.future.is_empty()
    }
    pub fn undo(&mut self) {
        if let Some(before) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.now, before));
        }
    }
    pub fn redo(&mut self) {
        if let Some(after) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.now, after));
        }
    }
}

/// How large the blocks of a mosaic are in a picture of this size: larger than the letters on a screen.
pub fn block(width: u32, height: u32) -> u32 {
    ((width.max(height) as f32 / 96.).round() as u32).max(12)
}
/// A crop in whole points of the picture, within it.
pub fn whole(area: Area, (width, height): (u32, u32)) -> ((u32, u32), (u32, u32)) {
    let side = |near: f32, far: f32, most: u32| {
        let near = (near.round().max(0.) as u32).min(most.saturating_sub(1));
        let far = (far.round().max(0.) as u32).clamp(near + 1, most.max(1));
        (near, far - near)
    };
    let (x, wide) = side(area.near.x, area.far.x, width);
    let (y, high) = side(area.near.y, area.far.y, height);
    ((x, y), (wide, high))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(shape: Shape) -> Mark {
        Mark {
            shape,
            colour: COLOURS[0],
            width: 4.,
        }
    }
    fn area(x: f32, y: f32, far_x: f32, far_y: f32) -> Area {
        Area::between(at(x, y), at(far_x, far_y))
    }

    #[test]
    fn a_box_is_touched_at_its_edge_and_a_mosaic_anywhere() {
        let box_ = mark(Shape::Rectangle(area(10., 10., 110., 60.)));
        assert!(box_.touched(at(10., 30.), 2.));
        assert!(box_.touched(at(60., 63.), 2.));
        assert!(!box_.touched(at(60., 35.), 2.));
        assert!(!box_.touched(at(60., 70.), 2.));
        let round = mark(Shape::Ellipse(area(10., 10., 110., 60.)));
        assert!(round.touched(at(10., 35.), 2.));
        assert!(
            !round.touched(at(12., 12.), 2.),
            "a corner is outside of it"
        );
        assert!(!round.touched(at(60., 35.), 2.));
        assert!(mark(Shape::Mosaic(area(10., 10., 110., 60.))).touched(at(60., 35.), 0.));
    }

    #[test]
    fn a_line_is_touched_along_it_and_a_dot_at_it() {
        let line = mark(Shape::Arrow(at(0., 0.), at(100., 100.)));
        assert!(line.touched(at(50., 52.), 2.));
        assert!(!line.touched(at(50., 60.), 2.));
        assert!(!line.touched(at(110., 110.), 2.), "it ends");
        let pen = mark(Shape::Pen(vec![at(0., 0.), at(50., 0.), at(50., 50.)]));
        assert!(pen.touched(at(51., 30.), 0.));
        assert!(!pen.touched(at(20., 20.), 2.));
        assert!(mark(Shape::Pen(vec![at(5., 5.)])).touched(at(6., 6.), 0.));
    }

    #[test]
    fn a_mark_is_moved_and_made_larger() {
        let mut box_ = mark(Shape::Rectangle(area(10., 10., 30., 30.)));
        box_.move_by(at(5., -5.));
        assert_eq!(box_.frame(), area(15., 5., 35., 25.));
        assert_eq!(box_.held(4, at(55., 45.)).frame(), area(15., 5., 55., 45.));
        assert_eq!(
            box_.held(3, at(55., 99.)).frame(),
            area(15., 5., 55., 25.),
            "only its side"
        );
        // Drawn over its own corner it is turned around, not lost.
        assert_eq!(box_.held(0, at(45., 35.)).frame(), area(35., 25., 45., 35.));

        let pen = mark(Shape::Pen(vec![at(0., 0.), at(10., 10.), at(20., 0.)]));
        let Shape::Pen(all) = pen.held(4, at(40., 20.)).shape else {
            unreachable!()
        };
        assert_eq!(all, [at(0., 0.), at(20., 20.), at(40., 0.)]);
        let straight = mark(Shape::Pen(vec![at(0., 5.), at(10., 5.)]));
        let higher = straight.held(4, at(20., 9.)).frame();
        assert!(
            higher.near.y.is_finite(),
            "a level line has no height to divide by"
        );

        let line = mark(Shape::Line(at(0., 0.), at(10., 0.)));
        assert_eq!(
            line.held(1, at(3., 4.)).shape,
            Shape::Line(at(0., 0.), at(3., 4.))
        );

        let text = mark(Shape::Text(at(0., 0.), "Two\nlines".into(), 100.));
        assert_eq!(text.frame(), area(0., 0., 100., 60.));
        let larger = text.held(0, at(200., 30.));
        assert_eq!(
            (larger.width, larger.frame()),
            (8., area(0., 0., 200., 120.))
        );
        assert!(text.held(0, at(-50., -50.)).width >= 1.);
    }

    #[test]
    fn what_is_too_small_is_not_there() {
        assert!(!mark(Shape::Arrow(at(0., 0.), at(7., 0.))).is_there());
        assert!(mark(Shape::Arrow(at(0., 0.), at(8., 0.))).is_there());
        assert!(!mark(Shape::Text(at(0., 0.), " \n".into(), 10.)).is_there());
        assert!(!mark(Shape::Mosaic(area(4., 4., 4., 90.))).is_there());
        assert!(!mark(Shape::Rectangle(area(4., 4., 5., 5.))).is_there());
    }

    #[test]
    fn steps_go_back_and_forth() {
        let mut history = History::default();
        history.change(|now| now.marks.push(mark(Shape::Number(at(1., 1.), 1))));
        history.change(|now| now.marks.push(mark(Shape::Number(at(2., 2.), 2))));
        history.change(|_| {});
        assert_eq!(history.now().next_number(), 3);
        history.undo();
        assert_eq!(
            history.now().marks.len(),
            1,
            "what changed nothing is no step"
        );
        assert!(history.redoes());
        history.redo();
        assert_eq!(history.now().marks.len(), 2);
        history.undo();
        history.change(|now| now.crop = Some(area(0., 0., 5., 5.)));
        assert!(!history.redoes(), "another way was taken");
        history.undo();
        history.undo();
        assert_eq!(
            (history.undoes(), history.now()),
            (false, &Drawing::default())
        );
        history.undo();
    }

    #[test]
    fn a_crop_lies_within_the_picture() {
        assert_eq!(
            whole(area(-5., 2.4, 20.6, 900.), (100, 50)),
            ((0, 2), (21, 48))
        );
        assert_eq!(
            whole(area(99.9, 49.9, 120., 120.), (100, 50)),
            ((99, 49), (1, 1))
        );
        assert_eq!(block(1000, 400), 12);
        assert_eq!(block(3840, 2160), 40);
    }

    #[test]
    fn the_topmost_mark_is_touched() {
        let drawing = Drawing {
            marks: vec![
                mark(Shape::Mosaic(area(0., 0., 50., 50.))),
                mark(Shape::Number(at(20., 20.), 1)),
            ],
            crop: None,
        };
        assert_eq!(drawing.touched(at(20., 20.), 0.), Some(1));
        assert_eq!(drawing.touched(at(45., 45.), 0.), Some(0));
        assert_eq!(drawing.touched(at(80., 45.), 0.), None);
    }
}
