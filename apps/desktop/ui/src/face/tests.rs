//! The frames beside the ones that the page's package draws, which `scripts/desktop-faces.ts` keeps in `films.json`:
//! every shape, every state, and every way from one to the next.

use super::{
    animator::Animator,
    color::{self, Palette},
    eyes::{ARC, Mark, Spot},
    frame::{Drawn, frame},
    motion::{Moment, State},
    shapes::{self, Step},
};
use serde_json::Value;

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}
fn pair(value: &Value) -> (f64, f64) {
    (number(&value[0]), number(&value[1]))
}
fn hex(color: color::Rgb) -> String {
    let parts = color.map(|part| format!("{:02x}", part.clamp(0., 255.).round() as u8));
    format!("#{}", parts.concat())
}

/// What a frame comes to, as the script writes it: the count and the sums of the sections, then everything else whole.
fn shown(drawn: &[Drawn]) -> Vec<Value> {
    let (mut sections, mut sums) = (0u32, [0.; 6]);
    let mut others = vec![];
    for part in drawn {
        match part {
            Drawn::Section(_, matrix) => {
                sections += 1;
                for (sum, value) in sums.iter_mut().zip(matrix.0) {
                    *sum += value * f64::from(sections % 7);
                }
            }
            Drawn::Part((x, y), matrix) => {
                let numbers = [x * 2., y * 2.].into_iter().chain(matrix.0);
                others.push(line("mark", None, numbers));
            }
            Drawn::Eye(mark, matrix) => {
                let (kind, numbers) = match mark {
                    Mark::Pill { corner, size } => {
                        let radius = size.0.min(size.1) / 2.;
                        ("pill", vec![corner.0, corner.1, size.0, size.1, radius])
                    }
                    Mark::Arc(Spot { at, wide, high, .. }) => {
                        let (half, foot) = (wide * ARC.0, at.1 + high * ARC.1);
                        let over = [at.0, at.1 - high * ARC.2];
                        let ends = [at.0 - half, foot, over[0], over[1], at.0 + half, foot];
                        ("arc", [vec![wide * ARC.3], ends.to_vec()].concat())
                    }
                    Mark::Between(_) => {
                        let steps = mark.steps();
                        let points = steps.iter().flat_map(|step| match step {
                            Step::Move(to) => vec![to.0, to.1],
                            Step::Quadratic(over, to) => vec![over.0, over.1, to.0, to.1],
                            _ => vec![],
                        });
                        ("path", points.take(12).collect())
                    }
                };
                let numbers = numbers.into_iter().chain(matrix.0);
                others.push(line("eye", Some((kind, sections)), numbers));
            }
            Drawn::Ribbon {
                around,
                from,
                to,
                colors,
            } => {
                let (first, last) = (around[0], around[around.len() - 1]);
                let ends = [first, last, *from, *to];
                let mut ribbon = vec!["ribbon".into(), sections.into(), around.len().into()];
                ribbon.extend(ends.iter().flat_map(|(x, y)| [(*x).into(), (*y).into()]));
                ribbon.extend(colors.map(|color| Value::from(hex(color))));
                others.push(Value::Array(ribbon));
            }
        }
    }
    let mut all = vec![sections.into()];
    all.extend(sums.map(Value::from));
    all.extend(others);
    all
}
fn line(kind: &str, eye: Option<(&str, u32)>, numbers: impl Iterator<Item = f64>) -> Value {
    let mut line = vec![Value::from(kind)];
    if let Some((mark, after)) = eye {
        line.extend([mark.into(), after.into()]);
    }
    line.extend(numbers.map(Value::from));
    Value::Array(line)
}
/// The same, as far as the script writes numbers out. Two colors may be a step of 255 apart.
fn same(ours: &Value, theirs: &Value) -> bool {
    match (ours, theirs) {
        (Value::Number(_), Value::Number(_)) => (number(ours) - number(theirs)).abs() < 0.0061,
        (Value::Array(ours), Value::Array(theirs)) => {
            let mut both = ours.iter().zip(theirs);
            ours.len() == theirs.len() && both.all(|(ours, theirs)| same(ours, theirs))
        }
        (Value::String(ours), Value::String(theirs)) => {
            let parts = |text: &str| color::read(text);
            match (parts(ours), parts(theirs)) {
                (Some(ours), Some(theirs)) => {
                    let mut both = ours.iter().zip(theirs);
                    both.all(|(ours, theirs)| (ours - theirs).abs() <= 1.)
                }
                _ => ours == theirs,
            }
        }
        _ => ours == theirs,
    }
}

#[test]
fn frames_are_the_pages() {
    let films: Value = serde_json::from_str(include_str!("films.json")).unwrap();
    let mut frames = 0;
    for film in films.as_array().unwrap() {
        let text = |name: &str| film[name].as_str().unwrap();
        let shape = shapes::shape(text("shape")).unwrap();
        let palette = Palette::of(color::read(text("color")).unwrap(), shape.seed);
        let still = film["still"] == true;
        let mut animator = Animator::default();
        for (at, theirs) in film["shown"].as_array().unwrap().iter().enumerate() {
            let turns = film["turns"].as_array().unwrap().iter();
            let turn = turns
                .filter(|turn| turn["from"].as_u64().unwrap() <= at as u64)
                .next_back()
                .unwrap();
            let state = State::of(turn["state"].as_str().unwrap());
            let happy = turn["mood"] == "happy";
            let look = turn.get("look").map(pair);
            let now = at as f64 * number(&film["step"]) / 1000.;
            let step = animator.step(now, (state, happy), look, still);
            let moment = Moment {
                time: 40. + now,
                state,
                happy,
                age: step.age,
                gaze: step.gaze,
                still,
                blend: step.blend,
            };
            let ours = shown(&frame(shape, &moment, number(&film["size"]), &palette));
            let theirs = theirs.as_array().unwrap();
            let place = format!("{} as {state:?}, frame {at}", text("shape"));
            assert_eq!(ours.len(), theirs.len(), "{place}: {ours:?}\n{theirs:?}");
            for (ours, theirs) in ours.iter().zip(theirs) {
                assert!(same(ours, theirs), "{place}: {ours} is {theirs}");
            }
            frames += 1;
        }
    }
    assert!(frames > 200);
}

/// Every shape that an agent may have is there, whole.
#[test]
fn every_shape_is_there() {
    for id in crate::people::SHAPES {
        let shape = shapes::shape(id).unwrap_or_else(|| panic!("no {id}"));
        assert!(
            !shape.parts.is_empty() && !shape.outlines.is_empty(),
            "{id}"
        );
        for outline in &shape.outlines {
            assert!(matches!(outline.steps[0], Step::Move(_)), "{id}");
            assert_eq!(outline.steps.last(), Some(&Step::Close), "{id}");
        }
    }
}
