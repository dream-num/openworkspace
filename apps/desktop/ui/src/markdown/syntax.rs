//! The same token colors as the page. Install once per palette so GPUI can cache each block's ranges.
use crate::Paints;
use gpui::{App, FontStyle, FontWeight, HighlightStyle};
use gpui_base::TextViewDefaults;
use std::ops::Range;

pub(crate) fn install(cx: &mut App) {
    let paint = cx.paint();
    TextViewDefaults::global(cx)
        .with_code_block_highlighter(move |block| {
            let Some(lang) = block.lang() else {
                return Vec::new();
            };
            let mut ranges = Vec::new();
            tokens(&lang, &block.code(), |span, kind| {
                let mut style = HighlightStyle::default();
                style.color = Some(match kind {
                    Token::Keyword => {
                        style.font_weight = Some(FontWeight::BOLD);
                        paint.tertiary
                    }
                    Token::Comment => {
                        style.font_style = Some(FontStyle::Italic);
                        paint.on_surface_variant
                    }
                    Token::String => paint.success,
                    Token::Number => paint.warning,
                    Token::Name => paint.primary,
                    Token::Deleted => paint.error,
                });
                ranges.push((span, style));
            });
            ranges
        })
        .install(cx);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Token {
    Keyword,
    Comment,
    String,
    Number,
    Name,
    Deleted,
}

/// A single pass over UTF-8. Unknown languages and large examples keep their plain text.
fn tokens(lang: &str, code: &str, mut emit: impl FnMut(Range<usize>, Token)) {
    if code.len() > 32_000 {
        return;
    }
    let lang = lang.to_ascii_lowercase();
    let comment = match lang.as_str() {
        "bash" | "sh" | "shell" | "python" | "py" | "yaml" | "yml" => "#",
        "sql" => "--",
        "js" | "javascript" | "jsx" | "ts" | "tsx" | "typescript" | "rs" | "rust" | "java"
        | "c" | "cpp" | "csharp" | "go" => "//",
        "json" | "css" | "html" | "xml" | "diff" => "",
        _ => return,
    };
    let mut at = 0;
    while at < code.len() {
        let rest = &code[at..];
        let start = at;
        let first = rest.as_bytes()[0];
        let kind = if lang == "diff" {
            at += rest.find('\n').map_or(rest.len(), |end| end + 1);
            match first {
                b'+' => Token::String,
                b'-' => Token::Deleted,
                b'@' => Token::Keyword,
                _ => continue,
            }
        } else if !comment.is_empty() && rest.starts_with(comment) {
            at += rest.find('\n').unwrap_or(rest.len());
            Token::Comment
        } else if (comment == "//" || lang == "css" || lang == "sql") && rest.starts_with("/*") {
            at += rest[2..].find("*/").map_or(rest.len(), |end| end + 4);
            Token::Comment
        } else if matches!(first, b'\'' | b'"' | b'\x60') {
            let mut escaped = false;
            at += 1;
            for byte in rest[1..].bytes() {
                at += 1;
                if !escaped && (byte == first || byte == b'\n') {
                    break;
                }
                escaped = !escaped && byte == b'\\';
            }
            if code[at..].trim_start().starts_with(':') {
                Token::Name
            } else {
                Token::String
            }
        } else if first.is_ascii_digit() {
            at += rest
                .bytes()
                .take_while(|c| c.is_ascii_digit() || *c == b'.')
                .count();
            Token::Number
        } else if first.is_ascii_alphabetic() || first == b'_' {
            at += rest
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            let word = &code[start..at];
            let lower;
            let word = if lang == "sql" {
                lower = word.to_ascii_lowercase();
                &lower
            } else {
                word
            };
            match word {
                "as" | "async" | "await" | "break" | "case" | "catch" | "class" | "const"
                | "continue" | "def" | "default" | "do" | "else" | "enum" | "export" | "false"
                | "finally" | "fn" | "for" | "from" | "func" | "function" | "if" | "impl"
                | "import" | "in" | "interface" | "let" | "match" | "mod" | "mut" | "new"
                | "null" | "pub" | "public" | "return" | "self" | "static" | "struct"
                | "switch" | "throw" | "true" | "try" | "type" | "use" | "var" | "void"
                | "while" | "yield" | "None" | "True" | "False" | "echo" | "then" | "fi"
                | "select" | "where" | "join" | "insert" | "into" | "update" | "delete"
                | "values" | "order" | "by" | "group" | "limit" | "and" | "or" => Token::Keyword,
                _ if code[at..].trim_start().starts_with(['(', ':'])
                    || code[..start].ends_with('<') =>
                {
                    Token::Name
                }
                _ => continue,
            }
        } else {
            at += rest.chars().next().unwrap().len_utf8();
            continue;
        };
        emit(start..at, kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_bounded_and_ranges_keep_utf8_boundaries() {
        let code = "let x = \"\u{4e2d}\\\"\"; // 42\nprint(1)";
        let mut found = vec![];
        tokens("TS", code, |range, kind| found.push((&code[range], kind)));
        assert_eq!(
            found,
            [
                ("let", Token::Keyword),
                ("\"\u{4e2d}\\\"\"", Token::String),
                ("// 42", Token::Comment),
                ("print", Token::Name),
                ("1", Token::Number)
            ]
        );
        tokens("unknown", code, |_, _| panic!());
        tokens("js", &"const ".repeat(6000), |_, _| panic!());
    }
}
