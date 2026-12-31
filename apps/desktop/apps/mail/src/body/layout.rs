//! The subset of a sender's layout that fits in the conversation. Dimensions bound space,
//! never clip the words, and cannot put one part of a letter over another.

use super::{Align, Handle, Rules, attribute, css};

pub(super) fn designed(node: &Handle, tag: &str, rules: &Rules) -> bool {
    match tag {
        "table" => {
            rules.get("max-width").is_some()
                || attribute(node, "role")
                    .is_some_and(|role| role.eq_ignore_ascii_case("presentation"))
                || attribute(node, "cellpadding").as_deref() == Some("0")
                    && (rules.get("width").is_some() || attribute(node, "width").is_some())
        }
        "div" | "section" => rules.get("max-width").is_some() && rules.get("margin").is_some(),
        "a" => {
            rules.background().is_some()
                && matches!(rules.get("display"), Some("block" | "inline-block"))
        }
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Pixels(f32),
    Fraction(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Panel {
    pub across: bool,
    pub inline: bool,
    pub button: bool,
    pub center: bool,
    pub width: Option<Width>,
    pub limit: Option<f32>,
    pub padding: [f32; 4],
    pub margin: [f32; 4],
    pub ground: Option<u32>,
    pub border: Option<u32>,
    pub radius: [f32; 4],
    pub vertical: Align,
    pub divider: Option<u32>,
}

fn width(value: &str) -> Option<Width> {
    if let Some(percent) = value.strip_suffix('%') {
        let part = percent.parse::<f32>().ok()? / 100.;
        return part
            .is_finite()
            .then(|| Width::Fraction(part.clamp(0.01, 1.)));
    }
    Some(Width::Pixels(css::length(value)?.clamp(1., 1200.)))
}

fn edges(rules: &Rules, name: &str) -> [f32; 4] {
    let measure = |side: &str| css::length(side).unwrap_or_default().clamp(0., 80.);
    let all: Vec<_> = rules
        .get(name)
        .unwrap_or_default()
        .split_whitespace()
        .map(measure)
        .collect();
    let mut sides = match all.as_slice() {
        [all] => [*all; 4],
        [y, x] => [*y, *x, *y, *x],
        [t, x, b] => [*t, *x, *b, *x],
        [t, r, b, l] => [*t, *r, *b, *l],
        _ => [0.; 4],
    };
    for (at, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
        if let Some(value) = rules.get(&format!("{name}-{side}")) {
            sides[at] = measure(value);
        }
    }
    sides
}

impl Panel {
    pub(super) fn of(node: &Handle, tag: &str, rules: &Rules) -> Self {
        let center = rules
            .get("margin")
            .is_some_and(|value| value.split_whitespace().nth(1) == Some("auto"))
            || rules.get("margin-left") == Some("auto")
                && rules.get("margin-right") == Some("auto")
            || tag == "table"
                && attribute(node, "align")
                    .is_some_and(|value| value.eq_ignore_ascii_case("center"));
        let valign = attribute(node, "valign");
        let vertical = rules.get("vertical-align").or(valign.as_deref());
        let border = rules
            .get("border")
            .filter(|value| value.contains("solid") && !value.starts_with('0'));
        let width = rules
            .get("width")
            .and_then(width)
            .or_else(|| width(&attribute(node, "width")?));
        let radius = |name| {
            rules
                .get(name)
                .or_else(|| rules.get("border-radius"))
                .and_then(css::length)
                .unwrap_or_default()
                .clamp(0., 40.)
        };
        let divider = if rules.get("border-bottom-style") == Some("solid") {
            rules.get("border-bottom-color").and_then(css::color)
        } else {
            None
        };
        Self {
            button: false,
            inline: matches!(tag, "div" | "section")
                && rules.get("display") == Some("inline-block"),
            across: tag == "tr"
                || rules.get("display") == Some("flex")
                    && rules.get("flex-direction") != Some("column"),
            center,
            width,
            limit: rules
                .get("max-width")
                .and_then(css::length)
                .map(|size| size.clamp(1., 1200.)),
            padding: edges(rules, "padding"),
            margin: edges(rules, "margin"),
            ground: rules.background(),
            radius: [
                radius("border-top-left-radius"),
                radius("border-top-right-radius"),
                radius("border-bottom-right-radius"),
                radius("border-bottom-left-radius"),
            ],
            divider,
            border: border.and_then(|line| line.split_whitespace().find_map(css::color)),
            vertical: match vertical {
                Some("bottom") => Align::End,
                Some("middle") => Align::Center,
                _ => Align::Start,
            },
        }
    }
}
