//! Split one range on the worker. An incomplete paragraph starts the next range.
//! Only the byte cursor and any open fence need to survive eviction.

use gpui::SharedString;

pub(super) const READ_SIZE: usize = 64 * 1024;
const LIMIT: usize = 32768;
const TARGET: usize = 4096;

#[derive(Clone, Default)]
pub(super) struct Cursor {
    pub byte: u64,
    fence: Option<(u8, usize)>,
    literal: bool,
    continuation: bool,
}

pub(super) struct Block {
    pub text: SharedString,
    pub literal: bool,
}

pub(super) struct Batch {
    pub blocks: Vec<Block>,
    pub next: Option<Cursor>,
}

fn item(line: &str) -> bool {
    let Some((mark, _)) = line.split_once([' ', '\t']) else {
        return false;
    };
    match mark {
        "-" | "*" | "+" => true,
        "" => false,
        _ if mark.starts_with('#') => mark.len() <= 6 && mark.trim_start_matches('#').is_empty(),
        _ => mark.strip_suffix(['.', ')']).is_some_and(|digits| {
            (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
        }),
    }
}

fn marker(line: &str) -> Option<&str> {
    let content = line.trim_start_matches(' ');
    if line.len() - content.len() > 3 {
        return None;
    }
    let c @ ('\x60' | '~' | '$') = content.chars().next()? else {
        return None;
    };
    let n = content.len() - content.trim_start_matches(c).len();
    (n >= if c == '$' { 2 } else { 3 }).then(|| &content[..n])
}

pub(super) fn split(input: &[u8], markdown: bool, cursor: &Cursor) -> Batch {
    let last = input.len() <= READ_SIZE;
    let bytes = &input[..input.len().min(READ_SIZE)];
    let mut blocks = vec![];
    let (mut at, mut start, mut lines) = (0, 0, 0);
    let mut state = cursor.clone();
    let mut next = cursor.clone();
    let mut push = |start: usize, end: usize, state: &Cursor, next: &mut Cursor| {
        let text = String::from_utf8_lossy(&bytes[start..end]);
        let text = if start == 0 && cursor.byte == 0 {
            text.trim_start_matches('\u{feff}')
        } else {
            &text
        };
        blocks.push(Block {
            text: text.to_owned().into(),
            literal: !markdown || state.literal,
        });
        *next = state.clone();
        next.byte = cursor.byte + end as u64;
    };
    while at < bytes.len() {
        let newline = bytes[at..].iter().position(|b| *b == b'\n');
        let mut end = newline.map_or(bytes.len(), |n| at + n + 1);
        let long = end - at > LIMIT;
        if long {
            end = at + if markdown { LIMIT } else { TARGET };
            let cut = end;
            while cut - end < 3 && bytes[end] & 0xc0 == 0x80 {
                end -= 1;
            }
            if bytes[end - 1] == b'\r' {
                end -= 1;
            }
        } else if !last && newline.is_none() {
            break;
        }
        let line = if markdown {
            String::from_utf8_lossy(&bytes[at..end])
        } else {
            "".into()
        };
        let line = line.trim_end();
        let mark = (!state.continuation).then(|| marker(line)).flatten();
        let fresh = state.fence.is_none() && !state.continuation && (mark.is_some() || item(line));
        if at > start && (long || (fresh && (at - start >= TARGET || lines >= 48))) {
            if long && state.fence.is_some() {
                state.literal = true;
            }
            push(start, at, &state, &mut next);
            start = at;
            lines = 0;
        }
        if let Some(mark) = mark {
            let rest = &line.trim_start()[mark.len()..];
            let symbol = mark.as_bytes()[0];
            if let Some((opening, width)) = state.fence {
                if symbol == opening && mark.len() >= width && rest.is_empty() {
                    state.fence = None;
                }
            } else if symbol != b'$' || !rest.contains('$') {
                state.fence = Some((symbol, mark.len()));
            }
        }
        state.continuation = long;
        lines += 1;
        let boundary = !long && state.fence.is_none() && (line.is_empty() || mark.is_some());
        let oversized = long || end - start >= LIMIT || lines >= 512;
        state.literal |= oversized;
        if oversized || (boundary && (state.literal || end - start >= TARGET || lines >= 48)) {
            push(start, end, &state, &mut next);
            start = end;
            lines = 0;
            if boundary {
                state.literal = false;
                next.literal = false;
            }
        }
        at = end;
    }
    if last && start < bytes.len() {
        push(start, bytes.len(), &state, &mut next);
    }
    Batch {
        blocks,
        next: (!last).then_some(next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_resume_inside_examples_and_keep_utf8_and_crlf() {
        let example = format!(
            "~~~rust\r\n{}\r\n# still code\r\n~~~\r\n",
            "\u{4e2d}".repeat(80000)
        );
        let text = format!("{}{}# End", "- item\n".repeat(4000), example);
        let mut cursor = Cursor::default();
        let mut result = String::new();
        loop {
            let batch = split(&text.as_bytes()[cursor.byte as usize..], true, &cursor);
            for block in batch.blocks {
                if block.text.contains("still code") {
                    assert!(block.literal);
                }
                if block.text.contains("# End") {
                    assert!(!block.literal);
                }
                result.push_str(&block.text);
            }
            let Some(next) = batch.next else {
                break;
            };
            assert!(next.byte > cursor.byte);
            cursor = next;
        }
        assert_eq!(result, text);
    }

    #[test]
    fn a_large_text_line_has_bounded_blocks_and_no_markdown_controls() {
        let text = format!("{}# End", "x".repeat(READ_SIZE * 2));
        let batch = split(text.as_bytes(), false, &Cursor::default());
        assert!(batch.next.is_some());
        assert!(
            batch
                .blocks
                .iter()
                .all(|b| b.literal && b.text.len() <= LIMIT)
        );
    }
}
