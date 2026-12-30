//! A note as Windows wants it written: XML, with names of at most 64 letters. Apart from what speaks to Windows, so that
//! every system tests it.

use super::Note;

pub const OPEN: &str = "open";
pub const READ: &str = "read";
pub const REPLY: &str = "reply";

/// The words of a toast: its two lines, a field with its button, and the button that says it was read.
pub fn written(note: &Note) -> String {
    let mut actions = String::new();
    if let Some(reply) = &note.reply {
        let (hint, send) = (safe(&reply.hint), safe(&reply.send));
        actions += &format!(
            r#"<input id="{REPLY}" type="text" placeHolderContent="{hint}"/><action content="{send}" arguments="{REPLY}" hint-inputId="{REPLY}" activationType="foreground"/>"#
        );
    }
    if let Some(read) = &note.read {
        let read = safe(read);
        actions += &format!(
            r#"<action content="{read}" arguments="{READ}" activationType="foreground"/>"#
        );
    }
    let sound = if note.sounds {
        r#"<audio src="ms-winsoundevent:Notification.IM"/>"#
    } else {
        r#"<audio silent="true"/>"#
    };
    let (title, body) = (safe(&note.title), safe(&note.body));
    format!(
        r#"<toast launch="{OPEN}"><visual><binding template="ToastGeneric"><text hint-maxLines="2">{title}</text><text>{body}</text></binding></visual><actions>{actions}</actions>{sound}</toast>"#
    )
}

/// Words within XML. What XML cannot hold at all, as most control characters, is left out: one of them in a message
/// would refuse the whole toast.
fn safe(words: &str) -> String {
    let mut safe = String::with_capacity(words.len());
    for letter in words.chars() {
        match letter {
            '&' => safe += "&amp;",
            '<' => safe += "&lt;",
            '>' => safe += "&gt;",
            '"' => safe += "&quot;",
            '\'' => safe += "&apos;",
            '\t' | '\n' | '\r' => safe.push(letter),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            _ => safe.push(letter),
        }
    }
    safe
}

/// The name of a note or of a group: itself where it is short enough, and a number made from it otherwise.
pub fn name(id: &str) -> String {
    if id.encode_utf16().count() <= 64 {
        return id.to_owned();
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, id.as_bytes());
    hash.as_ref()[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::Reply;

    #[test]
    fn a_toast_holds_any_words() {
        let note = Note {
            title: "Ada & <Grace>".into(),
            body: "\"it's\" \u{1b}[1mdone\u{0}\n\u{4f60}\u{597d}".into(),
            ..Note::default()
        };
        let toast = written(&note);
        assert!(toast.contains("Ada &amp; &lt;Grace&gt;"), "{toast}");
        assert!(
            toast.contains("&quot;it&apos;s&quot; [1mdone\n\u{4f60}\u{597d}"),
            "{toast}"
        );
        assert!(toast.contains(r#"silent="true""#) && !toast.contains("<input"));
    }

    #[test]
    fn a_toast_is_answered_in_place() {
        let note = Note {
            read: Some("Mark as read".into()),
            reply: Some(Reply {
                label: "Reply".into(),
                hint: "Write a reply".into(),
                send: "Send".into(),
            }),
            sounds: true,
            ..Note::default()
        };
        let toast = written(&note);
        let field = toast.find("<input").expect("a field");
        // Windows wants every field before the buttons.
        assert!(field < toast.find("<action ").expect("a button"), "{toast}");
        assert!(toast.contains(r#"hint-inputId="reply""#), "{toast}");
        assert!(toast.contains(r#"content="Mark as read""#), "{toast}");
        assert!(!toast.contains("silent"), "{toast}");
    }

    #[test]
    fn names_are_short_enough_and_differ() {
        assert_eq!(name("chat one"), "chat one");
        let long = |end: &str| name(&format!("{}{end}", "a".repeat(80)));
        assert_eq!(long("b").len(), 32);
        assert_ne!(long("b"), long("c"));
    }
}
