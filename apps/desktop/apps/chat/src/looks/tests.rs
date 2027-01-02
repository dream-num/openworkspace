use super::*;
use crate::text::{Color, byte_at, units};
use serde_json::{Value, json};

const MARKS: [(&str, Mark); 11] = [
    ("*", Mark::Bold),
    ("_", Mark::Italic),
    ("~", Mark::Strike),
    ("U", Mark::Underline),
    ("`", Mark::Code),
    ("K", Mark::Color(Color::Black)),
    ("R", Mark::Color(Color::Red)),
    ("B", Mark::Color(Color::Blue)),
    ("G", Mark::Color(Color::Green)),
    ("Y", Mark::Color(Color::Yellow)),
    ("S", Mark::Color(Color::Grey)),
];
const LINES: [(&str, Line); 4] = [
    ("bullet", Line::Bullet),
    ("number", Line::Number),
    ("quote", Line::Quote),
    ("pre", Line::Block),
];

/// How the page writes it down: with places in its own units.
fn shown(looks: &Looks, chosen: &Range<usize>) -> Value {
    let at = |byte: usize| units(&looks.text[..byte]);
    let runs = looks.runs().into_iter().map(|(place, look)| {
        let mut style = String::new();
        for mark in look.marks() {
            style.push_str(MARKS.iter().find(|known| known.1 == mark).unwrap().0);
        }
        if look.block {
            style = "pre".into();
        }
        json!([at(place.start), at(place.end), style])
    });
    let line = looks.line(chosen.start);
    let line = line.map(|line| LINES.iter().find(|known| known.1 == line).unwrap().0);
    json!({
        "sent": looks.sent().text,
        "text": looks.text,
        "looks": runs.collect::<Vec<_>>(),
        "styled": looks.is_styled(),
        "chosen": [at(chosen.start), at(chosen.end)],
        "line": line,
    })
}

/// The page's editor made this file (`modules/chat/client/rich-cases.test.ts`), so that the same steps leave the same
/// message here.
#[test]
fn a_draft_is_edited_as_the_page_edits_it() {
    let cases = include_str!("../../../../../../modules/chat/client/rich-cases.json");
    let cases: Vec<Value> = serde_json::from_str(cases).unwrap();
    assert!(cases.len() > 25);
    for case in cases {
        let name = &case["name"];
        let mut looks = Looks::read(case["text"].as_str().unwrap(), &[]);
        let end = looks.text.len();
        assert_eq!(shown(&looks, &(end..end)), case["shown"][0], "{name}");
        let steps = case["steps"].as_array().into_iter().flatten();
        for (at, step) in steps.enumerate() {
            let place = |end: &str| {
                let units = step[end].as_u64().unwrap() as usize;
                byte_at(&looks.text, units).unwrap()
            };
            let mut chosen = place("start")..place("end");
            if let Some(mark) = step["mark"].as_str() {
                let mark = MARKS.iter().find(|known| known.0 == mark).unwrap().1;
                looks.turn(&chosen, mark);
            } else if let Some(line) = step["line"].as_str() {
                let line = LINES.iter().find(|known| known.0 == line).unwrap().1;
                chosen = looks.turn_lines(chosen, line).0;
            } else if let Some(how) = step["break"].as_str() {
                let cursor = looks.break_line(chosen, how == "soft");
                chosen = cursor..cursor;
            } else {
                // As it is typed: the field tells the whole text, and where the cursor stands behind it.
                let words = step["write"].as_str().unwrap();
                let mut now = looks.text.clone();
                now.replace_range(chosen.clone(), words);
                let cursor = chosen.start + words.len();
                looks.follow(&now, cursor, None);
                assert_eq!(looks.text, now);
                chosen = cursor..cursor;
            }
            (looks, chosen, _) = looks.settled(&chosen);
            assert_eq!(
                shown(&looks, &chosen),
                case["shown"][at + 1],
                "{name}, step {at}"
            );
        }
    }
}

#[test]
fn a_sign_that_is_typed_around_words_is_gone_once_it_closes() {
    let mut looks = Looks::default();
    let mut cursor = 0;
    for letter in "see *all* of it".chars() {
        let mut now = looks.text.clone();
        now.insert(cursor, letter);
        cursor += letter.len_utf8();
        looks.follow(&now, cursor, None);
        let (next, chosen, _) = looks.settled(&(cursor..cursor));
        (looks, cursor) = (next, chosen.start);
    }
    assert_eq!((looks.text.as_str(), cursor), ("see all of it", 13));
    assert_eq!(looks.runs(), [(4..7, Look::default().with(Mark::Bold))]);
    assert_eq!(looks.sent().text, "see *all* of it");
}

#[test]
fn the_new_one_of_the_same_letters_is_where_the_cursor_is() {
    let mut looks = Looks::read("*aa*aa", &[]);
    // That is no bold: a sign closes at the end of a word alone.
    assert_eq!(looks.text, "*aa*aa");
    looks = Looks::read("[b]aa[/b]aa", &[]);
    looks.follow("aaaaa", 1, None);
    assert_eq!(looks.sent().text, "[b]aaa[/b]aa");
    looks.follow("aaaaaa", 5, None);
    assert_eq!(looks.sent().text, "[b]aaa[/b]aaa");
    looks.follow("aaaaa", 0, None);
    assert_eq!(looks.sent().text, "[b]aa[/b]aaa");
}

#[test]
fn names_move_with_the_words_and_code_names_nobody() {
    let name = "@\u{5f20}\u{4e09}";
    let source = format!("*\u{8bf7}* {name} \u{770b}");
    let start = source.find('@').unwrap();
    let pick = Pick {
        id: "person:zhang".into(),
        start,
        length: name.len(),
    };
    let looks = Looks::read(&source, std::slice::from_ref(&pick));
    assert_eq!(looks.text, format!("\u{8bf7} {name} \u{770b}"));
    assert_eq!(looks.picks[0].start, start - 2);
    assert_eq!(looks.sent().picks, [pick]);

    let place = start - 2..start - 2 + name.len();
    let mut bold = looks.clone();
    bold.turn(&place, Mark::Bold);
    let sent = bold.sent();
    assert_eq!(&sent.text[sent.picks[0].start..][..name.len()], name);
    assert!(sent.text.contains(&format!("*{name}*")));

    let mut code = looks.clone();
    code.turn(&place, Mark::Code);
    assert!(code.sent().picks.is_empty());
    let (code, _, _) = code.settled(&place);
    assert!(code.picks.is_empty());

    let mut other = looks;
    other.replace(place.start + 1..place.end, "", Look::default());
    assert!(other.picks.is_empty());
}

#[test]
fn what_is_drawn_stands_outside_of_code() {
    let source =
        "- :3d_fire: [Plan](https://example.com/a)\n> `- :3d_fire:`\n```\n- :3d_fire:\n> x\n```";
    let looks = Looks::read(source, &[]);
    let drawn = looks.drawn().into_iter();
    let drawn: Vec<_> = drawn
        .map(|(place, drawn)| (&looks.text[place], drawn))
        .collect();
    let link = "[Plan](https://example.com/a)";
    let mut expected = vec![
        ("- ", Drawn::Bullet),
        (link, Drawn::Link),
        ("> ", Drawn::Quote),
    ];
    if !crate::stickers::within(":3d_fire:").is_empty() {
        expected.insert(1, (":3d_fire:", Drawn::Emoji));
    }
    assert_eq!(drawn, expected);
}

#[test]
fn rich_paste_sends_the_same_marks_as_the_page() {
    let html = "<p><b>Release</b> <i>today</i> <del>beta</del> <code>v2.1</code> \u{1f680} :3d_fire:</p>\
        <ul><li>Design</li><li>QA</li></ul><script>bad()</script>";
    let looks = Looks::html(html, "Release today beta v2.1").unwrap();
    let sent = looks.sent();
    assert_eq!(
        sent.text,
        "*Release* _today_ ~beta~ `v2.1` \u{1f680} :3d_fire:\n- Design\n- QA"
    );
    assert_eq!(Looks::read(&sent.text, &[]), looks);

    let html = "<p><span style='font-weight:700'>Launch notes</span> \
        <span style='font-style:italic'>for review</span> \u{1f680}</p>\
        <blockquote><p>One</p><p>Two</p></blockquote><ol><li>Plan</li><li>Ship</li></ol>\
        <pre><code>*a* &amp; b\n  return c</code></pre>";
    let looks = Looks::html(html, "Launch notes").unwrap();
    assert_eq!(
        looks.sent().text,
        "*Launch notes* _for review_ \u{1f680}\n> One\n> Two\n1. Plan\n2. Ship\n```\n*a* & b\n  return c\n```"
    );
}

#[test]
fn paste_keeps_only_visible_words_and_web_destinations_and_names_nobody() {
    let html = "<style>bad</style><div hidden>bad</div><span style='display: none'>bad</span>\
        <iframe>bad</iframe><svg><text>bad</text></svg><script>bad</script>\
        <a href='javascript:bad()'>Read</a> <a href='https://example.org'>here</a> \
        <a href='https://example.com'>https://example.com</a>\
        <img src='https://bad.invalid'><img alt='\u{1f680}'><b data-mention='bad'>@all</b>";
    let looks = Looks::html(html, "").unwrap();
    assert_eq!(
        looks.text,
        "Read here https://example.org https://example.com\u{1f680}@all"
    );
    assert!(looks.sent().picks.is_empty());
    assert!(Looks::html("<script>bad()</script>", "").is_none());
    let link = Looks::html("<a href='HTTPS://example.org'>Read</a>", "Read").unwrap();
    assert_eq!(link.text, "Read HTTPS://example.org");
}

#[test]
fn a_link_address_cannot_replace_missing_selection_text() {
    let html = "<strong>Report</strong><svg><text>Net profit</text></svg><a href='https://example.com/2026'>More</a>";
    let recovered = Looks::html(html, "Report Net profit More").unwrap();
    assert_eq!(recovered.sent().text, "*Report* Net profit More");
    let all = Looks::html(html, "Report\nMore").unwrap();
    assert!(all.look_of(0).has(Mark::Bold));
    assert!(all.text.ends_with("https://example.com/2026"));
    let nav = "<b>Index</b> <a href='https://example.org/about'>About</a> <a href='https://example.org/help'>Help</a>";
    let links = Looks::html(nav, "Index About Help").unwrap();
    assert_eq!(
        links.sent().text,
        "*Index* [About](https://example.org/about) [Help](https://example.org/help)"
    );
}

#[test]
fn gaps_never_add_hidden_words_or_guess_between_identical_runs() {
    let html = "<b>Team</b><input placeholder='Hidden' value='Private'><em>Ready</em>";
    let pasted = Looks::html(html, "Team 📅 Ready").unwrap();
    assert_eq!(pasted.sent().text, "*Team* 📅 _Ready_");
    assert!(Looks::html("<b>Plan</b>", "Plan or Plan").is_none());
    assert!(Looks::html("<b>Plan</b>", "Planet").is_none());
    assert!(Looks::html("<b>Plan</b> Plan", "Plan revised").is_none());
    assert!(Looks::html("<pre>Plan</pre>", "Plan B").is_none());
    assert!(Looks::html("<input value='Private'><b>Other</b>", "Visible").is_none());
    let matching =
        "<ul><li>Store</li></ul><input placeholder='Search' value='Private'><br><img alt='Cover'>";
    let pasted = Looks::html(matching, "Store\nSearch\nCover").unwrap();
    assert_eq!(pasted.sent().text, "- Store\nSearch\nCover");
}

#[test]
fn form_controls_contribute_only_words_from_the_visible_selection() {
    let html = concat!(
        "<b>Profile</b> <textarea>Private draft</textarea>",
        "<select><option selected>Public</option><option>Other</option></select><i>Ready</i>"
    );
    let hidden = Looks::html(html, "Profile Ready").unwrap();
    assert_eq!(hidden.sent().text, "*Profile* _Ready_");
    let selected = Looks::html(html, "Profile Public Ready").unwrap();
    assert_eq!(selected.sent().text, "*Profile* Public _Ready_");
}

#[test]
fn inline_elements_displayed_as_blocks_keep_their_line_breaks() {
    let html = "<span>Library</span><strong style='display: block'>English</strong><small>10 articles</small>";
    let pasted = Looks::html(html, "Library\nEnglish\n10 articles").unwrap();
    assert_eq!(pasted.sent().text, "Library\n*English*\n10 articles");

    let list = "<ul><li>Library<strong style='display:block'>English</strong></li><li>\n  <strong style='display:block'>French</strong></li></ul>";
    let pasted = Looks::html(list, "Library\nEnglish\nFrench").unwrap();
    assert_eq!(pasted.sent().text, "- Library\n*English*\n- *French*");
}

#[test]
fn an_image_box_cannot_split_a_link_label() {
    let html = "<a href='https://example.org/news'><img style='display:block' alt='Top'> News</a><br><a href='https://example.org/blog'>Blog</a>";
    let pasted = Looks::html(html, "Top News\nBlog").unwrap();
    assert_eq!(
        pasted.sent().text,
        "[Top News](https://example.org/news)\n[Blog](https://example.org/blog)"
    );
}

#[test]
fn generated_bullets_never_cost_the_end_of_a_long_selection() {
    let tail = "x".repeat(text::LIMIT - 12);
    let html = format!("<h2>Title</h2><ul><li>A</li><li>B</li><li>{tail}</li></ul>");
    let plain = format!("Title\nA\nB\n{tail}");
    let recovered = Looks::html(&html, &plain).unwrap();
    assert_eq!(recovered.text, plain);
    assert_eq!(recovered.sent().text, format!("*Title*\nA\nB\n{tail}"));
}

#[test]
fn navigation_keeps_only_valid_unstyled_labels_within_the_budget() {
    let html = concat!(
        "<a href='https://example.org/a'>About</a> ",
        "<a href='https://example.org/b'>Help</a> ",
        "<a href='https://user@example.org/'>Account</a> ",
        "<a href='https://example.org/c'><b>News</b></a>"
    );
    let pasted = Looks::html(html, "About Help Account News").unwrap();
    assert_eq!(
        pasted.sent().text,
        "[About](https://example.org/a) [Help](https://example.org/b) Account *News*"
    );
    let adjacent =
        "<a href='https://example.org/'>News</a><a href='https://example.org/api'>API</a>";
    let pasted = Looks::html(adjacent, "News\nAPI").unwrap();
    assert_eq!(
        pasted.sent().text,
        "[News](https://example.org/)\n[API](https://example.org/api)"
    );
    let one = Looks::html("<a href='https://example.org/'>News</a>API", "News\nAPI").unwrap();
    assert_eq!(one.sent().text, "News https://example.org/\nAPI");
    let sentence = "A longer description that should wrap in the composer";
    let html = format!(
        "<a href='https://example.org/'>{sentence}</a><br><a href='https://example.org/api'>API</a>"
    );
    let pasted = Looks::html(&html, &format!("{sentence}\nAPI")).unwrap();
    assert_eq!(
        pasted.sent().text,
        format!("{sentence} https://example.org/\n[API](https://example.org/api)")
    );
    let words = "x".repeat(text::LIMIT - 12);
    let html = format!("<b>{words}</b> <a href='https://example.org'>More</a>");
    assert_eq!(
        Looks::html(&html, &format!("{words} More"))
            .unwrap()
            .sent()
            .text,
        format!("*{words}* More")
    );
}

#[test]
fn minutes_keep_unstyled_paragraphs_and_the_end_of_each_list_item() {
    let html = concat!(
        "<p role='heading' aria-level='1'></p><p class='UniverNormal'></p>",
        "<ul><li><p class='UniverNormal'><strong>Action</strong></p>",
        "<ul><li><p class='UniverNormal'></p></li><li><p>Source</p></li></ul></li></ul>"
    );
    let plain = "Minutes\nOverview\nAction item\nDue tomorrow\nSource";
    let part = Looks::html(html, plain).unwrap();
    assert_eq!(
        part.sent().text,
        "*Minutes*\nOverview\n- *Action* item\n- Due tomorrow\n- Source"
    );
}

#[test]
fn an_empty_document_heading_recovers_only_its_matching_line() {
    let html = "<p role='heading' aria-level='1'></p><ul><li><p>Next week</p></li></ul>";
    let part = Looks::html(html, "Review\nNext week").unwrap();
    assert_eq!(part.text, "Review\n- Next week");
    assert!(part.look_of(0).has(Mark::Bold));
    assert!(Looks::html(html, "Other\nUnrelated").is_none());

    let html = "<p class='UniverNormal'><b>Plan</b></p><p>Next</p><p></p>";
    let part = Looks::html(html, "Plan 🚀\nNext\n").unwrap();
    assert_eq!(part.sent().text, "*Plan* 🚀\nNext");
}

#[test]
fn html_replaces_the_selection_without_disturbing_existing_names() {
    use crate::draft::Draft;
    let source = "old @Ada";
    let picked = Pick {
        start: 4,
        length: 4,
        id: "person:ada".into(),
    };
    let mut looks = Looks::read(source, &[picked]);
    let html = "\u{1f680}<span data-chat-color='blue' style='text-decoration: underline'>\u{4e2d}</span>\u{6587}";
    let part = Looks::html(html, "").unwrap();
    looks.put(0..3, &part);
    let end = part.text.len();
    let (read, cursor, sent) = looks.settled(&(end..end));
    assert_eq!(cursor, end..end);
    assert_eq!(read.text, "\u{1f680}\u{4e2d}\u{6587} @Ada");
    assert_eq!(
        sent.text,
        "\u{1f680}[color=blue][u]\u{4e2d}[/u][/color]\u{6587} @Ada"
    );
    let draft = Draft {
        text: sent.text,
        picks: sent.picks,
        ..Default::default()
    };
    let send = draft.message("work", "room");
    let edit = draft.change("work", "room", "post");
    assert_eq!(send.text.as_deref(), Some(edit.text.as_str()));
    let start = units(edit.text.split_once('@').unwrap().0) as i64;
    assert_eq!(send.mentions.unwrap()[0].start, start);
    assert_eq!(edit.mentions.unwrap()[0].start, start);
}

#[test]
fn image_labels_require_the_full_copied_text() {
    let html = "<p><strong>Weather</strong> <img alt='Cloudy'> today</p>";
    let with = Looks::html(html, "Weather Cloudy today").unwrap();
    assert_eq!(with.sent().text, "*Weather* Cloudy today");
    let without = Looks::html(html, "Weather today").unwrap();
    assert!(!without.text.contains("Cloudy"));
    let sunny = Looks::html(html, "Weather Sunny today").unwrap();
    assert_eq!(sunny.sent().text, "*Weather* Sunny today");
    for label in ["© 2026 Store", "Cloudy ☁️", "Plan 🇨🇳"] {
        let mixed = html.replace("Cloudy", label);
        assert!(
            !Looks::html(&mixed, "Weather today")
                .unwrap()
                .text
                .contains(label)
        );
    }
    for label in ["🇨🇳", "1️⃣", "👩🏽‍💻", ":3d_fire:"] {
        let mixed = html.replace("Cloudy", label);
        assert!(
            Looks::html(&mixed, "Weather today")
                .unwrap()
                .text
                .contains(label)
        );
    }
}

#[test]
fn web_table_cells_keep_their_boundaries_across_paragraphs() {
    let html = "<table><tr><th>Plan</th><th>Price</th></tr><tr><th><svg></svg></th><td><p>Day</p><p>Pass</p></td><td>5</td></tr><tr><td><br></td></tr></table>";
    let plain = "Plan\tPrice\nDay\n\nPass\n5";
    assert_eq!(
        Looks::html(html, plain).unwrap().text,
        "Plan\tPrice\nDay Pass\t5"
    );
    let more = format!("Details\n{plain}");
    assert!(Looks::html(html, &more).is_none());

    // The browser adds list markers and extra paragraph breaks around the table.
    let article =
        "<h2>News</h2><ul><li>Rates</li></ul><table><tr><td>A</td><td>B</td></tr></table>";
    let selection = Looks::html(article, "News\nRates\nA\tB").unwrap();
    assert!(selection.is_styled());
    assert_eq!(selection.text, "News\n- Rates\nA\tB");
    let article = format!("{article}<span>Close </span>");
    let selection = Looks::html(&article, "News\nRates\nA\tB\nClose ").unwrap();
    assert_eq!(selection.text, "News\n- Rates\nA\tB\nClose ");
}

#[test]
fn plain_text_wins_for_sheet_cells_and_unsupported_or_excessive_html() {
    let sheet = "<table><tr><th>Name</th><td></td><td>Cost</td></tr></table>";
    for (source, cells) in [
        (sheet, "Name\t\tCost\t"),
        ("<tr><td># Plan</td></tr>", "# Plan"),
        ("<table><tr><td># Plan</td></tr></table>", "# Plan"),
        ("<TR class=xl><TD>**SKU**</TD><TD></TD></TR>", "**SKU**\t"),
    ] {
        assert_eq!(Looks::html(source, cells).unwrap().sent().text, cells);
    }
    assert!(Looks::html("<span>different</span>", "original").is_none());
    let single =
        "<table><tr><td><b>Plan</b> <a href='https://example.org'>Details</a></td></tr></table>";
    assert_eq!(
        Looks::html(single, "Plan Details").unwrap().sent().text,
        "*Plan* Details https://example.org"
    );
    assert_eq!(
        Looks::html("<p>only HTML</p>", "").unwrap().text,
        "only HTML"
    );
    let nested = format!("{}<b>deep</b>", "<div>".repeat(70));
    assert!(Looks::html(&nested, "original").is_none());
    assert!(Looks::html(&"<i>".repeat(5 * text::LIMIT), "original").is_none());
    assert!(Looks::html(&"x".repeat(MAX_HTML + 1), "original").is_none());
    let long = "\u{1f680}".repeat(text::LIMIT / 2);
    assert!(Looks::html(&format!("<b>{long}x</b>"), "original").is_none());
}

#[test]
fn the_same_messages_use_markdown_on_the_page_and_the_desktop() {
    let cases = include_str!("../../../../../../modules/chat/client/markdown-cases.json");
    let cases: Vec<(String, bool)> = serde_json::from_str(cases).unwrap();
    for (text, markdown) in cases {
        assert_eq!(crate::markdown::source(&text), markdown, "{text}");
        let blocks = text::message_blocks(&text, &[], false);
        assert_eq!(
            matches!(blocks.as_slice(), [text::Block::Markdown(_)]),
            markdown,
            "{text}"
        );
        if markdown {
            let draft = Looks::read(&text, &[]);
            assert_eq!(draft.text, text);
            assert_eq!(draft.sent().text, text);
        }
    }
}

#[test]
fn bold_stays_in_the_selected_cells_and_a_second_press_removes_it() {
    let cases = include_str!("../../../../../../modules/chat/client/markdown-cell-cases.json");
    let cases: Vec<(String, String, String)> = serde_json::from_str(cases).unwrap();
    for (text, selection, expected) in cases {
        let mut looks = Looks::read(&text, &[]);
        let start = text.find(&selection).unwrap();
        let chosen = crate::markdown::toggle(&mut looks, start..start + selection.len(), "**");
        assert_eq!(looks.sent().text, expected, "{selection}");
        crate::markdown::toggle(&mut looks, chosen, "**");
        assert_eq!(looks.sent().text, text, "{selection}");
    }
}

#[test]
fn typing_preserves_markdown_source_and_caret() {
    for text in [
        "**bold**",
        "~~gone~~",
        "__strong__",
        "see **\u{4e2d}\u{6587}**",
        "some__id__",
        "## Release \u{1f680}\n- **Ready**\n- ~~later~~",
        "```rust\nlet x = **p;\n```",
        "| Item | Cost |\n| :--- | ---: |\n| *Tea* | 10 |",
    ] {
        let mut looks = Looks::default();
        for letter in text.chars() {
            let now = format!("{}{letter}", looks.text);
            let end = now.len();
            looks.follow(&now, end, None);
            let (next, cursor, _) = looks.settled(&(end..end));
            assert_eq!(cursor.start, next.text.len());
            looks = next;
        }
        assert_eq!(looks.sent().text, text);
    }
    assert!(crate::markdown::continues("Name | Cost"));
    assert!(crate::markdown::continues("```"));
}
