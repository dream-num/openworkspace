//! From the file to what is to be done, step by step, and to where each step keeps what it makes. The numbers of the
//! fields and operators are those of `schema.fbs` of TensorFlow Lite.

use super::{
    Network, Shape, Step, Work,
    file::Table,
    kernels::{Around, Blend, Window},
};
use std::collections::HashMap;

/// The kinds of numbers a file may hold. This one holds halves, and computes with whole ones.
const WHOLE: u8 = 0;
const HALF: u8 = 1;

struct Reader<'a> {
    tensors: Vec<Table<'a>>,
    buffers: Vec<Table<'a>>,
    /// What does not depend on the picture.
    known: HashMap<usize, Vec<f32>>,
}

fn unknown(what: impl std::fmt::Display) -> String {
    format!("the model has {what}, which is not known here")
}

/// A number of half the size as one of the usual size.
fn whole(half: u16) -> f32 {
    let sign = if half >> 15 == 1 { -1. } else { 1. };
    let power = i32::from(half >> 10 & 31);
    let part = f32::from(half & 1023) / 1024.;
    sign * match power {
        0 => part * 2_f32.powi(-14),
        31 if part == 0. => f32::INFINITY,
        31 => f32::NAN,
        _ => (1. + part) * 2_f32.powi(power - 15),
    }
}

impl Reader<'_> {
    fn tensor(&self, at: i32) -> Result<(usize, Table<'_>), String> {
        let at = usize::try_from(at).map_err(|_| unknown("an operator without its input"))?;
        let tensor = self
            .tensors
            .get(at)
            .ok_or_else(|| unknown("no such tensor"))?;
        Ok((at, *tensor))
    }
    fn lengths(&self, at: i32) -> Result<Vec<usize>, String> {
        let lengths = self.tensor(at)?.1.numbers(0).into_iter();
        lengths
            .map(|long| usize::try_from(long).map_err(|_| unknown("a size it does not say")))
            .collect()
    }
    fn shape(&self, at: i32) -> Result<Shape, String> {
        match self.lengths(at)?[..] {
            [1, rows, columns, depth] => Ok(Shape {
                rows,
                columns,
                depth,
            }),
            ref other => Err(unknown(format!("a tensor of {other:?}"))),
        }
    }
    fn bytes(&self, at: i32) -> Result<&[u8], String> {
        let buffer = self.tensor(at)?.1.number(2).unwrap_or(0) as usize;
        Ok(self
            .buffers
            .get(buffer)
            .map_or(&[], |buffer| buffer.data(0)))
    }
    fn known(&self, at: i32) -> Result<&[f32], String> {
        let known = self.known.get(&self.tensor(at)?.0);
        known
            .map(Vec::as_slice)
            .ok_or_else(|| unknown("weights that are computed"))
    }

    /// What `DEQUANTIZE` makes: the same numbers, larger.
    fn enlarge(&mut self, from: i32, to: i32) -> Result<(), String> {
        let (kind, made) = (self.tensor(from)?.1.byte(1), self.tensor(to)?);
        if (kind, made.1.byte(1)) != (HALF, WHOLE) {
            return Err(unknown("numbers of another kind"));
        }
        let (halves, _) = self.bytes(from)?.as_chunks::<2>();
        let numbers = halves.iter().map(|half| whole(u16::from_le_bytes(*half)));
        let numbers = numbers.collect();
        let to = made.0;
        self.known.insert(to, numbers);
        Ok(())
    }

    /// Weights and what is added at the end. The weights lie as outputs, rows, columns, inputs.
    fn blend(&self, takes: &[i32], window: Window) -> Result<Blend, String> {
        let &[from, weights, added] = takes else {
            return Err(unknown("a convolution without all of its inputs"));
        };
        let [outputs, rows, columns, inputs] = self.lengths(weights)?[..] else {
            return Err(unknown("weights of another shape"));
        };
        let window = Window {
            rows,
            columns,
            ..window
        };
        if inputs != self.shape(from)?.depth {
            return Err(unknown("a convolution in groups"));
        }
        let (weights, added) = (self.known(weights)?, self.known(added)?);
        if weights.len() != outputs * rows * columns * inputs || added.len() != outputs {
            return Err(unknown("too few weights"));
        }
        Ok(Blend::new(window, weights, added))
    }

    /// The operator `code`, whose options are `asks`, or nothing where its answer is known already.
    fn work(
        &mut self,
        code: (i32, &str),
        operator: Table,
        takes: &[i32],
        made: i32,
    ) -> Result<Option<Work>, String> {
        let asks = operator.table(4);
        let byte = |field| asks.map_or(0, |asks| asks.byte(field));
        let number = |field, usual| asks.and_then(|asks| asks.number(field)).unwrap_or(usual);
        let plain = |field| match byte(field) {
            0 => Ok(()),
            other => Err(unknown(format!("the activation {other} in an operator"))),
        };
        let step = |across, down, stretched: [i32; 2]| match (across, down) {
            (1.., 1..) if across == down && stretched == [1, 1] => Ok(across as usize),
            _ => Err(unknown("a convolution with other steps")),
        };
        let first = *takes
            .first()
            .ok_or_else(|| unknown("an operator without input"))?;
        let second = takes.get(1).copied().unwrap_or(-1);
        let work = match code {
            (0, _) => {
                plain(0)?;
                if self.shape(first)? != self.shape(second)? {
                    return Err(unknown("a sum of different sizes"));
                }
                Work::Add
            }
            (3, _) => {
                plain(3)?;
                let step = step(number(1, 0), number(2, 0), [number(4, 1), number(5, 1)])?;
                let window = Window {
                    step,
                    fills: byte(0) == 0,
                    ..Window::default()
                };
                Work::Blend(self.blend(takes, window)?)
            }
            (4, _) => {
                plain(4)?;
                let step = step(number(1, 0), number(2, 0), [number(5, 1), number(6, 1)])?;
                let &[from, weights, added] = takes else {
                    return Err(unknown("a convolution without all of its inputs"));
                };
                let [1, rows, columns, depth] = self.lengths(weights)?[..] else {
                    return Err(unknown("weights of another shape"));
                };
                if depth != self.shape(from)?.depth {
                    return Err(unknown("more values than it takes"));
                }
                let window = Window {
                    rows,
                    columns,
                    step,
                    fills: byte(0) == 0,
                };
                let (weights, added) = (self.known(weights)?, self.known(added)?);
                if weights.len() != rows * columns * depth || added.len() != depth {
                    return Err(unknown("too few weights"));
                }
                Work::Around(Around::new(window, weights, added))
            }
            (6, _) => {
                self.enlarge(first, made)?;
                return Ok(None);
            }
            (14, _) => Work::Logistic,
            (18, _) => {
                plain(0)?;
                let (by, size) = (self.shape(second)?, self.shape(first)?);
                if (by.rows, by.columns, by.depth) != (1, 1, size.depth) {
                    return Err(unknown("a product of other sizes"));
                }
                Work::Weigh
            }
            (19, _) => Work::Relu,
            (23, _) => {
                let (from, to) = (self.shape(first)?, self.shape(made)?);
                // By the middles of the points, and not by the corners.
                if (byte(2), byte(3)) != (0, 1) || from.depth != to.depth {
                    return Err(unknown("another way to make a picture larger"));
                }
                Work::Enlarge
            }
            (40, _) => {
                let over = self.bytes(second)?.as_chunks::<4>().0;
                let over: Vec<_> = over.iter().map(|axis| i32::from_le_bytes(*axis)).collect();
                if over != [1, 2] {
                    return Err(unknown("a mean of something else than the picture"));
                }
                Work::Mean
            }
            (117, _) => Work::HardSwish,
            (32, "Convolution2DTransposeBias") => {
                // How much the edges fill, and the steps to the right and down.
                let asks = operator.data(5).as_chunks::<4>().0;
                let asks: Vec<_> = asks.iter().map(|it| i32::from_le_bytes(*it)).collect();
                let blend = self.blend(takes, Window::default())?;
                let window = blend.window;
                match asks[..] {
                    [1, across, down] if across == down && across as usize == window.rows => {}
                    _ => return Err(unknown("a transposed convolution whose squares overlap")),
                }
                if window.rows != window.columns || self.shape(made)?.depth != 1 {
                    return Err(unknown("a transposed convolution of another shape"));
                }
                // Its squares lie side by side, so each point of the result has one point it comes from: the places in
                // the square are the outputs of a plain one.
                let alone = Window {
                    rows: 1,
                    columns: 1,
                    step: 1,
                    fills: false,
                };
                let square = window.rows * window.columns;
                let added = vec![self.known(takes[2])?[0]; square];
                let spread = Blend::new(alone, self.known(takes[1])?, &added);
                Work::Spread(spread, window.rows)
            }
            (code, name) => return Err(unknown(format!("the operator {code} {name}"))),
        };
        Ok(Some(work))
    }
}

pub fn network(file: &[u8]) -> Result<Network, String> {
    if file.get(4..8) != Some(b"TFL3") {
        return Err("this is no model of TensorFlow Lite".into());
    }
    let model = Table::root(file).ok_or("the model is not whole")?;
    let codes = model.tables(1).into_iter().map(|code| {
        // The first is one byte, from the time there were fewer of them.
        let old = i32::from(code.byte(0));
        (old.max(code.number(3).unwrap_or(0)), code.text(1))
    });
    let codes: Vec<_> = codes.collect();
    let graphs = model.tables(2);
    let [graph] = graphs[..] else {
        return Err(unknown("more than one graph"));
    };
    let mut reader = Reader {
        tensors: graph.tables(0),
        buffers: model.tables(4),
        known: HashMap::new(),
    };
    let ends = (graph.numbers(1), graph.numbers(2));
    let (&[takes], &[gives]) = (&ends.0[..], &ends.1[..]) else {
        return Err(unknown("more than one input or output"));
    };
    let mut works = vec![];
    for operator in graph.tables(3) {
        let code = operator.number(0).unwrap_or(0) as usize;
        let code = *codes.get(code).ok_or("the model is not whole")?;
        let (from, to) = (operator.numbers(1), operator.numbers(2));
        let &[made] = &to[..] else {
            return Err(unknown("an operator that makes more than one thing"));
        };
        if let Some(work) = reader.work(code, operator, &from, made)? {
            let two = matches!(work, Work::Add | Work::Weigh);
            let from = [from[0], if two { from[1] } else { from[0] }];
            works.push((work, from, made));
        }
    }
    let gives_shape = reader.shape(gives)?;
    let (takes_shape, mut places) = (reader.shape(takes)?, Places::default());
    let last = |tensor: i32| {
        let uses = |(_, from, _): &(Work, [i32; 2], i32)| from.contains(&tensor);
        if tensor == gives {
            Some(works.len())
        } else {
            works.iter().rposition(uses)
        }
    };
    let mut last_used = HashMap::new();
    for (_, from, made) in &works {
        for tensor in [from[0], from[1], *made] {
            last_used.insert(tensor, last(tensor));
        }
    }
    let first = places.take(takes, takes_shape.long());
    let mut steps = vec![];
    for (at, (work, mut from, made)) in works.into_iter().enumerate() {
        let over = |tensor| last_used[&tensor] == Some(at);
        let same = !matches!(
            work,
            Work::Blend(_) | Work::Around(_) | Work::Spread(..) | Work::Enlarge | Work::Mean
        );
        // A sum is the same either way: what is not needed any more makes room for it.
        if matches!(work, Work::Add) && !over(from[0]) && over(from[1]) {
            from.swap(0, 1);
        }
        let kept = [places.of(from[0])?, places.of(from[1])?];
        let (size, shape) = (reader.shape(from[0])?, reader.shape(made)?);
        if same && size != shape {
            return Err(unknown("an operator that changes a size"));
        }
        let to = if same && over(from[0]) {
            places.hand(from[0], made);
            kept[0]
        } else {
            places.take(made, shape.long())
        };
        for tensor in from {
            if over(tensor) {
                places.free(tensor);
            }
        }
        steps.push(Step {
            work,
            from: kept,
            size,
            to,
            made: shape,
        });
    }
    let end = places.of(gives)?;
    Ok(Network {
        steps,
        places: places.long,
        takes: (first, takes_shape),
        gives: (end, gives_shape),
    })
}

/// Which place holds what. One that is not needed any more is used again, so that all of them stay close to the
/// processor.
#[derive(Default)]
struct Places {
    long: Vec<usize>,
    held: HashMap<i32, usize>,
    free: Vec<usize>,
}
impl Places {
    fn of(&self, tensor: i32) -> Result<usize, String> {
        let place = self.held.get(&tensor).copied();
        place.ok_or_else(|| unknown("something that is used before it is made"))
    }
    fn take(&mut self, tensor: i32, long: usize) -> usize {
        // The one whose size is closest.
        let mut free = self.free.iter().enumerate();
        let closest = free
            .by_ref()
            .min_by_key(|(_, place)| self.long[**place].abs_diff(long));
        let place = match closest.map(|(at, _)| at) {
            Some(at) => self.free.swap_remove(at),
            None => {
                self.long.push(0);
                self.long.len() - 1
            }
        };
        self.long[place] = self.long[place].max(long);
        self.held.insert(tensor, place);
        place
    }
    fn hand(&mut self, from: i32, to: i32) {
        if let Some(place) = self.held.remove(&from) {
            self.held.insert(to, place);
        }
    }
    fn free(&mut self, tensor: i32) {
        self.free.extend(self.held.remove(&tensor));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_become_whole_numbers() {
        let known = [
            (0x0000, 0.),
            (0x3c00, 1.),
            (0xc000, -2.),
            (0x3555, 0.333_251_95),
            (0x7bff, 65504.),
            (0x0001, 5.960_464_5e-8),
            (0x0400, 6.103_515_6e-5),
        ];
        for (half, number) in known {
            assert_eq!(whole(half), number, "{half:04x}");
        }
        assert!(whole(0x7c00).is_infinite() && whole(0x7e00).is_nan());
    }

    #[test]
    fn what_is_no_model_is_refused() {
        assert!(network(b"").is_err());
        assert!(network(&[0; 64]).is_err());
        let model =
            include_bytes!("../../../../../modules/meet/client/call/selfie-landscape.tflite");
        assert!(network(model).is_ok());
        // Wherever it ends early, it is refused, and nothing is read beyond it.
        for long in (8..model.len()).step_by(997) {
            assert!(network(&model[..long]).is_err(), "{long}");
        }
    }
}
