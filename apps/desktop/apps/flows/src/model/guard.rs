//! A guard worked out here for values that are known: whether the route the server previews is the one a path is taken
//! for. It reads what the server writes into such guards: paths, comparisons, `and`, `or`, `not` and `length`. The
//! server decides in a run; a guard with anything else in it is not read at all.

use super::expression::{Placed, Token, Words, tokens};
use serde_json::{Map, Value};
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub enum Guard {
    /// What stands before the pipe.
    Input,
    Variable(String),
    Is(Value),
    /// One marked with `?` is nothing where the value has no parts.
    Part {
        of: Box<Guard>,
        at: Box<Guard>,
        may_lack: bool,
    },
    Two(&'static str, Box<Guard>, Box<Guard>),
    Minus(Box<Guard>),
    Length,
    Not,
}
/// The guard asked for something a value does not have. The server fails such a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfit;

pub fn read(source: &str) -> Option<Guard> {
    let tokens = tokens(source)?;
    let mut reader = Reader { rest: &tokens };
    let guard = reader.pipe()?;
    reader.rest.is_empty().then_some(guard)
}

struct Reader<'a> {
    rest: &'a [Placed],
}
impl Reader<'_> {
    fn next(&mut self) -> Option<&Token> {
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(&first.token)
    }
    fn takes(&mut self, mark: &'static str) -> bool {
        let is = matches!(self.rest.first(), Some(one) if one.token == Token::Mark(mark));
        if is {
            self.rest = &self.rest[1..];
        }
        is
    }
    fn takes_word(&mut self, word: &str) -> bool {
        let first = self.rest.first();
        let is = matches!(first, Some(Placed { token: Token::Name(name), .. }) if name == word);
        if is {
            self.rest = &self.rest[1..];
        }
        is
    }

    fn pipe(&mut self) -> Option<Guard> {
        let left = self.otherwise()?;
        if !self.takes("|") {
            return Some(left);
        }
        Some(Guard::Two("|", left.into(), self.pipe()?.into()))
    }
    fn otherwise(&mut self) -> Option<Guard> {
        let left = self.any()?;
        if !self.takes("//") {
            return Some(left);
        }
        Some(Guard::Two("//", left.into(), self.otherwise()?.into()))
    }
    fn any(&mut self) -> Option<Guard> {
        let mut left = self.all()?;
        while self.takes_word("or") {
            left = Guard::Two("or", left.into(), self.all()?.into());
        }
        Some(left)
    }
    fn all(&mut self) -> Option<Guard> {
        let mut left = self.compared()?;
        while self.takes_word("and") {
            left = Guard::Two("and", left.into(), self.compared()?.into());
        }
        Some(left)
    }
    fn compared(&mut self) -> Option<Guard> {
        let left = self.single()?;
        let signs = ["==", "!=", "<=", ">=", "<", ">"];
        let Some(sign) = signs.into_iter().find(|sign| self.takes(sign)) else {
            return Some(left);
        };
        Some(Guard::Two(sign, left.into(), self.single()?.into()))
    }
    fn single(&mut self) -> Option<Guard> {
        if self.takes("-") {
            return Some(Guard::Minus(self.single()?.into()));
        }
        let first = self.first()?;
        self.parts(first)
    }
    fn first(&mut self) -> Option<Guard> {
        Some(match self.next()?.clone() {
            Token::Number(number) => Guard::Is(number.parse::<f64>().ok()?.into()),
            Token::Words(words) => Guard::Is(plain(&words)?.into()),
            Token::Variable(name) => Guard::Variable(name),
            Token::Mark("(") => {
                let inner = self.pipe()?;
                self.takes(")").then_some(inner)?
            }
            Token::Mark(".") => match self.rest.first().map(|next| &next.token) {
                Some(Token::Name(_) | Token::Words(_)) => self.named(Guard::Input)?,
                _ => Guard::Input,
            },
            Token::Name(name) => match name.as_str() {
                "true" => Guard::Is(true.into()),
                "false" => Guard::Is(false.into()),
                "null" => Guard::Is(Value::Null),
                "length" => Guard::Length,
                "not" => Guard::Not,
                _ => return None,
            },
            Token::Mark(_) => return None,
        })
    }
    fn named(&mut self, of: Guard) -> Option<Guard> {
        let name = match self.next()? {
            Token::Name(name) => name.clone(),
            Token::Words(words) => plain(words)?,
            _ => return None,
        };
        Some(Guard::Part {
            of: of.into(),
            at: Guard::Is(name.into()).into(),
            may_lack: false,
        })
    }
    /// The fields and places read from a value, one after the other.
    fn parts(&mut self, mut of: Guard) -> Option<Guard> {
        loop {
            if self.takes(".") {
                // Before a bracket the point adds nothing.
                let bracket = self.rest.first().map(|next| &next.token) == Some(&Token::Mark("["));
                if !bracket {
                    of = self.named(of)?;
                }
            } else if self.takes("[") {
                let at = self.pipe()?.into();
                self.takes("]").then_some(())?;
                of = Guard::Part {
                    of: of.into(),
                    at,
                    may_lack: false,
                };
            } else if self.takes("?") {
                if let Guard::Part { may_lack, .. } = &mut of {
                    *may_lack = true;
                }
            } else {
                return Some(of);
            }
        }
    }
}
/// A text without a computation in it.
fn plain(words: &[Words]) -> Option<String> {
    let plain = |words: &Words| match words {
        Words::Plain(words) => Some(words.clone()),
        Words::Inner(_) => None,
    };
    words.iter().map(plain).collect()
}

impl Guard {
    pub fn worked_out(&self, variables: &Map<String, Value>) -> Result<Value, Unfit> {
        self.run(&Value::Null, variables)
    }

    fn run(&self, input: &Value, variables: &Map<String, Value>) -> Result<Value, Unfit> {
        let run = |guard: &Self| guard.run(input, variables);
        Ok(match self {
            Self::Input => input.clone(),
            Self::Variable(name) => variables.get(name).ok_or(Unfit)?.clone(),
            Self::Is(value) => value.clone(),
            Self::Part { of, at, may_lack } => {
                let (of, at) = (run(of)?, run(at)?);
                match part(&of, &at) {
                    Err(Unfit) if *may_lack => Value::Null,
                    part => part?,
                }
            }
            Self::Two(sign, left, right) => {
                let first = run(left)?;
                match *sign {
                    "|" => right.run(&first, variables)?,
                    "//" if holds(&first) => first,
                    "//" => run(right)?,
                    "and" => (holds(&first) && holds(&run(right)?)).into(),
                    "or" => (holds(&first) || holds(&run(right)?)).into(),
                    sign => {
                        let order = compared(&first, &run(right)?);
                        match sign {
                            "==" => order.is_eq(),
                            "!=" => order.is_ne(),
                            "<=" => order.is_le(),
                            ">=" => order.is_ge(),
                            "<" => order.is_lt(),
                            _ => order.is_gt(),
                        }
                        .into()
                    }
                }
            }
            Self::Minus(of) => (-run(of)?.as_f64().ok_or(Unfit)?).into(),
            Self::Length => match input {
                Value::Null => 0.into(),
                Value::Bool(_) => return Err(Unfit),
                Value::Number(number) => number.as_f64().ok_or(Unfit)?.abs().into(),
                // As long as the server has it, which counts the units of UTF-16.
                Value::String(text) => text.encode_utf16().count().into(),
                Value::Array(items) => items.len().into(),
                Value::Object(fields) => fields.len().into(),
            },
            Self::Not => (!holds(input)).into(),
        })
    }
}

fn holds(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

fn part(of: &Value, at: &Value) -> Result<Value, Unfit> {
    let part = match (of, at) {
        (Value::Null, _) => None,
        (Value::Object(fields), Value::String(name)) => fields.get(name),
        (Value::Array(items), Value::Number(at)) => {
            let at = at.as_f64().ok_or(Unfit)?.trunc();
            // A place below nothing is counted from the end.
            let at = if at < 0. { items.len() as f64 + at } else { at };
            (at >= 0.).then(|| items.get(at as usize)).flatten()
        }
        _ => return Err(Unfit),
    };
    Ok(part.cloned().unwrap_or_default())
}

/// How two values stand to each other, of which those of one kind come before all of the next.
pub fn compared(left: &Value, right: &Value) -> Ordering {
    let kind = |value: &Value| match value {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Array(_) => 4,
        Value::Object(_) => 5,
    };
    let units = |one: &str, other: &str| one.encode_utf16().cmp(other.encode_utf16());
    match (left, right) {
        (Value::Bool(left), Value::Bool(right)) => left.cmp(right),
        (Value::Number(left), Value::Number(right)) => left
            .as_f64()
            .partial_cmp(&right.as_f64())
            .unwrap_or(Ordering::Equal),
        (Value::String(left), Value::String(right)) => units(left, right),
        (Value::Array(left), Value::Array(right)) => {
            let both = left.iter().zip(right);
            let mut each = both.map(|(left, right)| compared(left, right));
            each.find(|order| order.is_ne())
                .unwrap_or_else(|| left.len().cmp(&right.len()))
        }
        (Value::Object(_), Value::Object(_)) => {
            let written = |value: &Value| {
                let mut value = value.clone();
                value.sort_all_objects();
                value.to_string()
            };
            units(&written(left), &written(right))
        }
        _ => kind(left).cmp(&kind(right)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(source: &str) -> Result<Value, Unfit> {
        let context = json!({ "route": {
            "templateVersion": 2,
            "blockingErrors": [],
            "steps": [{ "mode": "all", "target": { "kind": "users" }, "approvers": [{}, {}] }],
        } });
        let input = json!({ "values": { "cost": 1000, "risk": "new and urgent" } });
        let variables = json!({ "context": context, "workflow": { "input": input } });
        let Value::Object(variables) = variables else {
            unreachable!()
        };
        read(source).expect(source).worked_out(&variables)
    }

    #[test]
    fn a_guard_is_worked_out_as_the_server_does() {
        for (source, value) in [
            ("$context.route.templateVersion == 2", json!(true)),
            ("($context.route.blockingErrors | length) == 0", json!(true)),
            ("$workflow.input.values.cost <= 1000", json!(true)),
            ("$workflow.input.values.cost > 1000", json!(false)),
            (
                "$workflow.input.values.risk == \"new and urgent\"",
                json!(true),
            ),
            ("$context.route.steps[0].mode == \"all\"", json!(true)),
            ("$context.route.steps[-1].target.kind", json!("users")),
            // What a value does not say is nothing, and nothing is not true.
            (
                "$context.route.steps[0].autoPassCandidate != true",
                json!(true),
            ),
            ("$context.route.steps[4].mode == null", json!(true)),
            (
                "($context.route.steps[0].approvers | length) > 0",
                json!(true),
            ),
            ("$context.route.steps | length == 1", json!(true)),
            ("$context[\"route\"].\"templateVersion\"", json!(2)),
            ("$context.route.other // \"none\"", json!("none")),
            ("$context.route.steps[0].mode.more? == null", json!(true)),
            ("(\"\\u6d4b\\u8bd5\" | length) == -(-2)", json!(true)),
            // The first that decides is enough: what follows is not asked.
            ("false and $nobody", json!(false)),
            ("true or $nobody", json!(true)),
            ("(false | not) and null < false and 9 < \"1\"", json!(true)),
        ] {
            assert_eq!(of(source), Ok(value), "{source}");
        }
    }

    #[test]
    fn a_guard_that_does_not_fit_fails_and_one_with_more_in_it_is_not_read() {
        for source in [
            "$nobody == 1",
            "$context.route.templateVersion.more",
            "$context.route[0]",
            "(true | length) == 1",
            "-\"text\" == 1",
        ] {
            assert_eq!(of(source), Err(Unfit), "{source}");
        }
        for source in [
            "",
            "1 +",
            "1 + 1",
            "(1",
            "$a.",
            "$a[",
            "$a[]",
            "map(.a)",
            "{a: 1}",
            "if true then 1 end",
            "[1] == null",
            "\"\\(1)\"",
            "1e5",
            "1 2",
        ] {
            assert_eq!(read(source), None, "{source}");
        }
    }
}
