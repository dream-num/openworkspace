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

    if !tour.sees("formats") {
        tour.click("format");
    }
    tour.wait("formats");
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
    tour.click("bold");
    tour.shot("table-bold-draft");
    tour.keys("secondary-enter");
    tour.until("bold stays inside each selected table cell", |_| {
        (sample.last()["text"]
            == "| Stage | Status |\n| --- | --- |\n| **QA** | **All ready** now |")
            .then_some(())
    });
    tour.shot("table-bold");
}
