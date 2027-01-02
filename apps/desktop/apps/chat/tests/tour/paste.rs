//! DAT-12, CHAT-010 and CHAT-151. Use the tour's clipboard, leaving the computer's alone.

use crate::{Sample, open, tours};
use gpui::ClipboardItem;
use ows_chat::HtmlClipboard;
use ows_ui::Language;

tours!(paste);

fn paste(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let root = sample.say(&sample.other, "Send the notes");
    let thread = root["id"].as_str().unwrap();
    let mut tour = open("chat-paste", look, language).unwrap();
    tour.click(&format!("room {}", sample.name));
    tour.wait("message Send the notes");
    tour.click("field");
    tour.write("Before");
    tour.keys("secondary-a");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("Launch notes for review".into()));
        cx.set_global(HtmlClipboard(|| Some(
            "<b>Launch notes</b> <span style='font-style:italic'>for review</span><script>hidden</script>".into()
        )));
    });
    tour.keys("secondary-v secondary-z secondary-shift-z");
    tour.shot("formatted");
    tour.keys("secondary-enter");
    tour.until("formatted text on the server", |_| {
        (sample.last()["text"] == "*Launch notes* _for review_").then_some(())
    });
    tour.click("field");
    tour.write("Agenda: ");
    tour.keys("secondary-v");
    tour.wait("paste-options");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("Another copy".into()));
    });
    tour.click("paste-options");
    tour.wait("paste-plain");
    tour.shot("options");
    tour.click("paste-plain");
    tour.wait_gone("paste-plain");
    tour.click("paste-options");
    tour.click("paste-keep");
    tour.wait("formats");
    tour.click("paste-options");
    tour.click("paste-plain");
    tour.keys("secondary-z secondary-shift-z secondary-enter");
    tour.until("the original plain text in one edit", |_| {
        (sample.last()["text"] == "Agenda: Launch notes for review").then_some(())
    });
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("Launch notes for review".into()));
    });
    tour.click("field");
    tour.keys("secondary-shift-v");
    tour.click("send");
    tour.until("the same words without formatting", |_| {
        (sample.last()["text"] == "Launch notes for review").then_some(())
    });

    // A spreadsheet may also put a picture of the same cells on the clipboard.
    tour.click("field");
    tour.write("Chart");
    tour.keys("secondary-a");
    tour.update(|_, cx| {
        let image =
            gpui::Image::from_bytes(gpui::ImageFormat::Png, include_bytes!("van.png").to_vec());
        let mut item = ClipboardItem::new_string("Launch notes for review".into());
        item.entries
            .extend(ClipboardItem::new_image(&image).entries);
        cx.write_to_clipboard(item);
    });
    tour.keys("secondary-v");
    tour.click("paste-options");
    tour.wait("paste-picture");
    tour.shot("picture-options");
    tour.click("paste-picture");
    tour.wait_gone("paste-picture");
    let remove = tour.first("take-out ").expect("one attached image");
    tour.click(&remove);
    tour.wait_gone(&remove);
    tour.keys("secondary-enter");
    tour.until("the picture left the original selection intact", |_| {
        (sample.last()["text"] == "Chart").then_some(())
    });

    tour.update(|_, cx| {
        cx.set_global(HtmlClipboard(|| None));
        cx.write_to_clipboard(ClipboardItem::new_string(
            "## Changes\r\n- **Ready**\r\n- ~~Beta~~\r\n```ts\r\nx = 2 * 3\r\n```".into(),
        ));
    });
    tour.click("field");
    tour.keys("secondary-v");
    tour.shot("markdown");
    tour.click("send");
    tour.until("Markdown source kept for the page and the desktop", |_| {
        (sample.last()["text"] == "## Changes\n- **Ready**\n- ~~Beta~~\n```ts\nx = 2 * 3\n```")
            .then_some(())
    });
    tour.shot("sent");

    tour.click("field");
    for word in ["__", "done", "_", "_"] {
        tour.write(word);
    }
    tour.keys("secondary-enter");
    tour.until("double markers kept", |_| {
        (sample.last()["text"] == "__done__").then_some(())
    });
    let post = sample.last();

    tour.hover("message done");
    tour.click("button act edit");
    tour.wait("above-field");
    tour.keys("secondary-a secondary-v secondary-enter");
    tour.wait_gone("above-field");
    let edited = sample.message(post["id"].as_str().unwrap());
    assert_eq!(
        edited["text"],
        "## Changes\n- **Ready**\n- ~~Beta~~\n```ts\nx = 2 * 3\n```"
    );

    // Excel can provide a row fragment with no surrounding table. Keep the cells literal.
    tour.click("field");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(
            "# Plan\t\tStatus\r\nItem\t**SKU**\tReady".into(),
        ));
        cx.set_global(HtmlClipboard(|| Some(
            "<tr><td># Plan</td><td></td><td>Status</td></tr><tr><td>Item</td><td>**SKU**</td><td>Ready</td></tr>".into()
        )));
    });
    tour.keys("secondary-v secondary-enter");
    tour.until("sheet cells with Markdown punctuation stay literal", |_| {
        (sample.last()["text"]
            == "| # Plan |  | Status |\n| --- | --- | --- |\n| Item | \\*\\*SKU\\*\\* | Ready |")
            .then_some(())
    });
    tour.click("field");
    tour.keys("secondary-shift-v secondary-enter");
    tour.until("plain paste keeps the tab-separated cells", |_| {
        (sample.last()["text"] == "# Plan\t\tStatus\nItem\t**SKU**\tReady").then_some(())
    });

    // The Markdown bubbles can put the root above the visible part of the timeline.
    tour.scroll("timeline", -900.);
    tour.wait("message Send the notes");
    // Some applications offer only HTML. This must also work in the second composer.
    tour.hover("message Send the notes");
    tour.click("button act thread");
    tour.wait("thread-field");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem { entries: vec![] });
        cx.set_global(HtmlClipboard(|| Some("<u>Approved</u>".into())));
    });
    tour.keys("secondary-v secondary-enter");
    tour.until("formatted reply in the thread", |_| {
        sample
            .replies(thread)
            .iter()
            .any(|reply| reply["text"] == "[u]Approved[/u]")
            .then_some(())
    });
    assert!(!sample.texts().contains(&"[u]Approved[/u]".to_owned()));

    tour.click("thread-field");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("Team 🇨🇳 1️⃣".into()));
        cx.set_global(HtmlClipboard(|| {
            Some("<b>Team</b> <img alt='🇨🇳'> <img alt='1️⃣'>".into())
        }));
    });
    tour.keys("secondary-v secondary-enter");
    tour.until("flag and keycap alt text survive formatting", |_| {
        sample
            .replies(thread)
            .iter()
            .any(|reply| reply["text"] == "*Team* 🇨🇳 1️⃣")
            .then_some(())
    });

    tour.click("thread-field");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("Plan 🇨🇳 🇨🇳  end".into()));
        cx.set_global(HtmlClipboard(|| {
            Some("Plan 🇨🇳 <img alt='🇨🇳'> <img alt='🇨🇳'> end".into())
        }));
    });
    tour.keys("secondary-v secondary-enter");
    tour.until(
        "literal emoji and an image cannot mask an omitted emoji",
        |_| {
            sample
                .replies(thread)
                .iter()
                .any(|reply| reply["text"] == "Plan 🇨🇳 🇨🇳 🇨🇳 end")
                .then_some(())
        },
    );

    // The text fits, but the bold markers would push it past the limit.
    tour.click("thread-field");
    tour.write("A");
    tour.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("x".repeat(4095)));
        cx.set_global(HtmlClipboard(|| {
            Some(format!("<b>{}</b>", "x".repeat(4095)))
        }));
    });
    tour.keys("secondary-v secondary-z secondary-shift-z secondary-enter");
    let expected = format!("A{}", "x".repeat(4095));
    tour.until("undo and redo preserve the whole plain fallback", |_| {
        sample
            .replies(thread)
            .iter()
            .any(|reply| reply["text"] == expected)
            .then_some(())
    });
}
