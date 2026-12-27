//! How long ago something was, in one or two words, as the page's bell says it: `5 min. ago`, `yesterday`.

use gpui::SharedString;
use ows_ui::Language;

const STEPS: [(&str, i64); 6] = [
    ("minute", 60),
    ("hour", 3600),
    ("day", 86_400),
    ("week", 604_800),
    ("month", 2_629_800),
    ("year", 31_557_600),
];

/// Both are milliseconds.
pub fn ago(language: Language, at: i64, now: i64) -> SharedString {
    let seconds = (now - at).max(0) / 1000;
    let Some((unit, length)) = STEPS.iter().rfind(|(_, length)| seconds >= *length) else {
        return language.text("notices.ago.now");
    };
    let count = seconds / length;
    let said = language.text_with(&format!("notices.ago.{unit}"), &[("count", count.into())]);
    match language {
        // The browser writes it, and sets no space around the number in Chinese as the page's own texts do.
        Language::Chinese => said.replace(' ', "").into(),
        Language::English => said,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_page_says_it() {
        ows_ui::texts::add(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
        );
        let said = |language, seconds: i64| ago(language, 0, seconds * 1000).to_string();
        let day = 86_400;
        for (seconds, english, chinese) in [
            (-5, "now", "\u{73b0}\u{5728}"),
            (59, "now", "\u{73b0}\u{5728}"),
            (60, "1 min. ago", "1\u{5206}\u{949f}\u{524d}"),
            (3599, "59 min. ago", "59\u{5206}\u{949f}\u{524d}"),
            (2 * 3600, "2 hr. ago", "2\u{5c0f}\u{65f6}\u{524d}"),
            (day, "yesterday", "\u{6628}\u{5929}"),
            (2 * day, "2 days ago", "\u{524d}\u{5929}"),
            (3 * day, "3 days ago", "3\u{5929}\u{524d}"),
            (7 * day, "last wk.", "\u{4e0a}\u{5468}"),
            (15 * day, "2 wk. ago", "2\u{5468}\u{524d}"),
            (31 * day, "last mo.", "\u{4e0a}\u{4e2a}\u{6708}"),
            (62 * day, "2 mo. ago", "2\u{4e2a}\u{6708}\u{524d}"),
            (370 * day, "last yr.", "\u{53bb}\u{5e74}"),
        ] {
            assert_eq!(said(Language::English, seconds), english);
            assert_eq!(said(Language::Chinese, seconds), chinese);
        }
    }
}
