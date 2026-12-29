//! Money and plain numbers, as the person who is here reads numbers. The workspace counts in ISO 4217 codes; a currency
//! without a sign of its own is written by its code.

use crate::formats::{self, Format};
use gpui::SharedString;

/// The currencies that have no smaller unit.
const WHOLE: [&str; 4] = ["JPY", "KRW", "VND", "CLP"];

/// `$4,200.00`, or `4.200,00 $` in German. Without a currency it is the number alone.
pub fn money(amount: f64, currency: Option<&str>) -> SharedString {
    write(amount, currency, formats::numbers()).into()
}

/// A number with its thousands apart, and at most `places` after the point, without zeros at the end.
pub fn number(value: f64, places: usize) -> String {
    formats::numbers().number(&short(value, places))
}
/// The same as a part of a hundred: `12.5%`, or `12,5 %`.
pub fn percent(value: f64, places: usize) -> String {
    formats::numbers().percent(&short(value, places))
}

/// An amount with at least the places of its currency, and more where `places` says so.
pub fn money_with(amount: f64, code: &str, places: usize) -> String {
    let usual = if WHOLE.contains(&code) { 0 } else { 2 };
    let places = usual.max(places);
    formats::numbers().money(&format!("{amount:.places$}"), code)
}

fn short(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => text,
    }
}

fn write(amount: f64, currency: Option<&str>, format: &Format) -> String {
    match currency.filter(|code| !code.is_empty()) {
        Some(code) => {
            let places = if WHOLE.contains(&code) { 0 } else { 2 };
            format.money(&format!("{amount:.places$}"), code)
        }
        None => format.number(&short(amount, 2)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_as_it_is_read() {
        let english = |amount, code| write(amount, Some(code), formats::of("en-US"));
        assert_eq!(english(4200., "USD"), "$4,200.00");
        assert_eq!(english(-1234567.5, "EUR"), "-\u{20ac}1,234,567.50");
        assert_eq!(english(980., "JPY"), "\u{a5}980");
        assert_eq!(english(12., "CHF"), "CHF\u{a0}12.00");
        let chinese = |amount, code| write(amount, Some(code), formats::of("zh-CN"));
        assert_eq!(chinese(4200., "CNY"), "\u{a5}4,200.00");
        assert_eq!(chinese(4200., "USD"), "US$4,200.00");
        assert_eq!(write(1200.5, None, formats::of("en-US")), "1,200.5");
        assert_eq!(write(1200.5, None, formats::of("de-DE")), "1.200,5");
        assert_eq!(short(3., 2), "3");
    }
}
