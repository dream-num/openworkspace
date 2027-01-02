//! DAT-12 and CHAT-010. Type at the keyboard so each line and mark has an unfinished state.

use crate::{Sample, open, tours};
use ows_ui::Language;

tours!(markdown);

fn markdown(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let mut tour = open("chat-markdown", look, language).unwrap();
    tour.click(&format!("room {}", sample.name));
    for (name, source) in [
        ("heading", "## Release\n**Ready** and *review*"),
        ("unlabelled", "```\n- literal\n> not a quote\n```"),
        ("table", "| Stage | Count |\n| :--- | ---: |\n| QA | 12 |"),
        (
            "code",
            "```ts\nconst text = '**literal**';\n\n// # Code\n```",
        ),
    ] {
        tour.click("field");
        for (index, line) in source.lines().enumerate() {
            if index > 0 {
                tour.keys("enter");
            }
            tour.write(line);
        }
        tour.shot(&format!("{name}-draft"));
        tour.keys("secondary-enter");
        tour.until("the Markdown source reached the conversation", |_| {
            (sample.last()["text"] == source).then_some(())
        });
        tour.shot(name);
    }
    tour.click("field");
    tour.write("## Review");
    tour.keys("enter");
    tour.write("Ready");
    tour.keys("shift-left shift-left shift-left shift-left shift-left secondary-b secondary-enter");
    tour.until("bold in Markdown uses two stars", |_| {
        (sample.last()["text"] == "## Review\n**Ready**").then_some(())
    });

    if tour.sees("formats") {
        tour.click("format");
    }
    tour.click("field");
    tour.write("| Tool | Status |\n| --- | --- |\n| useC++here | Ready |");
    tour.click("format");
    tour.click("cell 1 0");
    tour.keys("home right right right shift-right shift-right shift-right secondary-b");
    tour.shot("punctuation-bold");
    tour.keys("secondary-enter");
    tour.until("only the selection is bold in the saved table", |_| {
        (sample.last()["text"] == "| Tool | Status |\n| --- | --- |\n| use**C++**here | Ready |")
            .then_some(())
    });

    if tour.sees("formats") {
        tour.click("format");
    }
    tour.wait_gone("formats");
    tour.click("field");
    tour.write("| Stage | Status |");
    tour.keys("enter");
    tour.write("| --- | --- |");
    tour.keys("enter");
    tour.write("| QA | All ready now |");
    tour.keys("left left left left left left");
    for _ in "QA | All ready".chars() {
        tour.keys("shift-left");
    }
    tour.keys("secondary-b");
    tour.wait("cell 1 1");
    tour.shot("table-bold-draft");
    tour.click("format");
    tour.wait_gone("cell 1 1");
    tour.shot("table-plain");
    tour.click("format");
    tour.wait("cell 1 1");
    tour.keys("secondary-enter");
    tour.until("bold stays inside each selected table cell", |_| {
        (sample.last()["text"]
            == "| Stage | Status |\n| --- | --- |\n| **QA** | **All ready** now |")
            .then_some(())
    });
    tour.shot("table-bold");
    tour.click("format");
    tour.click("field");
    let wide = format!(
        "|{}\n|{}\n|{}",
        " A |".repeat(20),
        " --- |".repeat(20),
        " 1 |".repeat(20),
    );
    tour.write(&wide);
    tour.click("format");
    let before = tour.wait("cell 0 0").size.width;
    let start = tour.wait("resize column 0").center();
    tour.drag_between(
        start,
        start + gpui::point(gpui::px(80.), gpui::px(0.)),
        |_| {},
    );
    tour.shot("table-wider");
    let resized = tour.wait("cell 0 0").size.width;
    assert!(resized > before + gpui::px(60.));
    assert!(tour.wait("cell 0 1").size.width < before + gpui::px(4.));
    tour.click("cell 0 0");
    tour.keys("up");
    tour.write("Overview");
    tour.keys("enter enter");
    tour.write("Before the table");
    tour.wait("block 0");
    tour.wait("block 1");
    tour.shot("table-after-insert");
    assert_eq!(tour.wait("cell 0 0").size.width, resized);
    tour.keys("shift-home backspace backspace backspace");
    tour.wait_gone("block 1");
    tour.shot("table-after-delete");
    assert_eq!(tour.wait("cell 0 0").size.width, resized);
    tour.keys("secondary-enter");
    tour.until("dragging changes no cell text", |_| {
        (sample.last()["text"] == format!("Overview\n\n{wide}")).then_some(())
    });
    tour.click("expand-table");
    tour.wait("table-preview");
    tour.shot("table-preview");
    tour.keys("escape");
    tour.wait_gone("table-preview");
    for (heading, confirm) in [("项目验收", "click"), ("研发进度", "enter")] {
        // The dialog may have been opened without a focused field. Do not
        // wait for the grid or click it before typing the first characters.
        tour.update(|window, cx| window.blur(cx));
        tour.click("table");
        tour.wait("table-rows");
        if confirm == "click" {
            tour.click("confirm");
        } else {
            tour.keys("enter");
        }
        tour.write(heading);
        tour.keys("tab");
        // Clicking the active cell below its text should also restore focus.
        tour.update(|window, cx| window.blur(cx));
        let cell = tour.wait("cell 0 1");
        tour.click_at(gpui::point(cell.center().x, cell.bottom() - gpui::px(2.)));
        tour.write("Status");
        tour.click("delete table 0");
        tour.wait_gone("cell 0 0");
        tour.keys("secondary-z");
        tour.wait("cell 0 0");
        tour.keys("secondary-enter");
        let expected =
            format!("| {heading} | Status |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |");
        tour.until("undo and send keep the first two headers", |_| {
            (sample.last()["text"] == expected).then_some(())
        });
    }
    tour.click("table");
    tour.wait("table-rows");
    tour.click("table-columns");
    tour.keys("secondary-a");
    tour.write("4");
    tour.click("confirm");
    tour.wait("cell 2 3");
    tour.click("cell 0 0");
    tour.write("Stage");
    tour.keys("tab");
    tour.write("Status");
    tour.shot("sized");
    tour.click("format");
    tour.wait_gone("cell 2 3");
    tour.keys("secondary-a");
    tour.write("New version");
    tour.click("format");
    tour.keys("secondary-enter");
    tour.until("new plain text takes precedence over the old table", |_| {
        (sample.last()["text"] == "New version").then_some(())
    });
    for (name, source) in [
        (
            "table",
            "| Stage | Status |\n| --- | --- |\n| QA | Ready |\n",
        ),
        ("code", "```ts\nconst n = 2;"),
    ] {
        if tour.sees("formats") {
            tour.click("format");
        }
        tour.click("field");
        tour.write(source);
        tour.click("format");
        if name == "table" {
            tour.click("cell 1 1");
        }
        tour.keys("down down");
        tour.write("After");
        tour.shot(&format!("{name}-after"));
        tour.keys("up");
        if name == "table" {
            tour.keys("up");
        }
        tour.keys("up up");
        tour.write("Before");
        tour.shot(&format!("{name}-before"));
        tour.keys("secondary-enter");
        let block = if name == "table" {
            source.trim_end().to_owned()
        } else {
            format!("{source}\n```")
        };
        tour.until("both paragraphs stay outside the block", |_| {
            (sample.last()["text"] == format!("Before\n\n{block}\n\nAfter")).then_some(())
        });

        if tour.sees("formats") {
            tour.click("format");
        }
        let draft = format!("**Ready**\n\n{block}\n\n_Keep_");
        tour.click("field");
        tour.write(&draft);
        tour.click("format");
        let delete = tour.first(&format!("delete {name} ")).unwrap();
        let select = tour.first(&format!("select {name} ")).unwrap();
        tour.click(&select);
        tour.keys("secondary-c");
        let copied = tour.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        let plain = if name == "table" {
            "Stage\tStatus\nQA\tReady"
        } else {
            "const n = 2;"
        };
        assert_eq!(copied.as_deref(), Some(plain));
        tour.keys(if name == "table" {
            "backspace"
        } else {
            "delete"
        });
        tour.wait_gone(&delete);
        tour.keys("secondary-z");
        tour.wait(&delete);
        if name == "code" {
            tour.click("block 1");
            tour.keys("secondary-a backspace");
            tour.wait_gone(&delete);
            tour.keys("secondary-z");
            tour.wait(&delete);
        }
        tour.click(&delete);
        tour.wait_gone(&delete);
        tour.shot(&format!("{name}-deleted"));
        tour.keys("secondary-z");
        tour.wait(&delete);
        tour.shot(&format!("{name}-restored"));
        tour.keys("secondary-enter");
        tour.until("undo restores the block and its neighbours", |_| {
            (sample.last()["text"] == draft).then_some(())
        });
    }
}
