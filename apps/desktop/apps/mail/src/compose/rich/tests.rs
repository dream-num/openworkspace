use super::*;

fn of_draft(text: &str, html: &str) -> (Rich, bool) {
    Rich::of_draft(text, Some(html), ["Table", "Layout"])
}

fn bold(look: &mut Look) {
    look.bold = true;
}

#[test]
fn typing_goes_on_as_it_looks() {
    let mut rich = Rich::plain("one two");
    rich.set(4..7, bold);
    assert_eq!(rich.follow("one twos", 8, None), Some(7..8));
    assert!(rich.is(&(4..8), |look| look.bold));
    assert!(!rich.is(&(0..8), |look| look.bold));
    rich.follow("one, twos", 4, None);
    assert!(!rich.is(&(3..4), |look| look.bold));
    rich.follow("on", 2, None);
    assert_eq!(rich.marks().count(), 0);
}

#[test]
fn a_link_ends_where_it_ends() {
    let mut rich = Rich::plain("see here");
    rich.set(4..8, |look| look.link = Some("https://a.example/".into()));
    rich.follow("see here now", 12, None);
    assert_eq!(
        rich.html().unwrap(),
        "<div>see <a href=\"https://a.example/\">here</a> now</div>"
    );
}

#[test]
fn lines_become_lists() {
    let mut rich = Rich::plain("a\nb\nc");
    let chosen = rich.turn_lines(0..3, Kind::Bullet);
    assert_eq!(rich.text, "\u{2022} a\n\u{2022} b\nc");
    assert_eq!(&rich.text[chosen.clone()], "a\n\u{2022} b");
    rich.indent(chosen.end..chosen.end, true);
    assert_eq!(
        rich.html().unwrap(),
        "<ul><li>a<ul><li>b</li></ul></li></ul><div>c</div>"
    );
    let end = rich.text.len();
    let all = rich.turn_lines(0..end, Kind::Bullet);
    rich.turn_lines(all, Kind::Plain);
    assert!(!rich.text.contains('\u{2022}'));
}

#[test]
fn a_list_goes_on_until_a_line_is_empty() {
    let mut rich = Rich::plain("1. a\n\n2. b");
    assert_eq!(rich.go_on(5), Some(8));
    assert_eq!(rich.text, "1. a\n2. \n3. b");
    rich.follow("1. a\n2. \n\n3. b", 9, None);
    assert_eq!(rich.go_on(9), Some(5));
    assert_eq!(rich.text, "1. a\n\n3. b");
    assert_eq!(Rich::plain("a\n").go_on(2), None);
}

#[test]
fn numbers_and_quotes_are_written() {
    let rich = Rich::plain("3. c\n4. d\n> said\n> so\n\nend");
    assert!(!rich.is_rich());
    let mut rich = rich;
    let end = rich.text.len();
    rich.set(end - 3..end, bold);
    let html = rich.html().unwrap();
    assert!(html.starts_with("<ol start=\"3\"><li>c</li><li>d</li></ol><blockquote"));
    assert!(html.ends_with(
        "<div>said</div><div>so</div></blockquote><div><br></div><div><b>end</b></div>"
    ));
}

#[test]
fn a_draft_comes_back_as_it_was() {
    let mut rich = Rich::plain(
        "Hello <Grace>,\n\n\nplease see:\n\u{2022} one\n    \u{2022} two\n1. three\n\n> quoted\nBye  now",
    );
    rich.set(0..5, bold);
    rich.set(17..23, |look| look.color = Some(0xcc0000));
    let at = rich.text.find("one").unwrap();
    rich.set(at..at + 3, |look| {
        look.link = Some("https://a.example/?a=1&b=2".into())
    });
    let end = rich.text.len();
    rich.put_picture(end..end, "logo.png", "image/png;base64,AAAA");
    let html = rich.html().unwrap();
    let (back, lost) = of_draft(&rich.text, &html);
    assert!(!lost, "{html}");
    assert_eq!(back.text, rich.text);
    assert_eq!(back.html().unwrap(), html);
    assert_eq!(back.pictures, rich.pictures);
}

#[test]
fn a_draft_from_elsewhere_keeps_what_it_can() {
    let html = "<p>Dear <b>all</b>,</p><ul><li>one</li><li>two</li></ul><p style=\"text-align:center\">Bye</p>";
    let (rich, lost) = of_draft("Dear all,\n\none\ntwo\n\nBye", html);
    assert!(!lost, "{:?}", rich.html());
    assert!(rich.text.contains("\u{2022} two"), "{}", rich.text);
    assert!(rich.html().unwrap().contains("text-align:center"));
    let html = "<h2>Plan</h2><p>Run <code>make</code></p><hr><p>Bye</p>";
    let (mut rich, _) = of_draft("", html);
    assert_eq!(rich.layouts(), 0);
    // The line after a heading is an ordinary one.
    rich.follow(&rich.text.replacen("Plan", "Plan\n", 1), 5, None);
    rich.follow(&rich.text.replacen("Plan\n", "Plan\nSoon", 1), 9, None);
    let html = rich.html().unwrap();
    assert!(html.starts_with("<h2>Plan</h2><div>Soon</div>"), "{html}");
    assert!(html.contains("<code>make</code>") && html.contains("<hr>"));
}

#[test]
fn what_cannot_be_edited_stays_as_it_is() {
    let table = "<table border=\"1\"><tbody><tr><td>a</td><td>b</td></tr></tbody></table>";
    let html = format!("<style>td{{color:red}}</style><p>Look:</p>{table}<p>Bye</p>");
    let (mut rich, lost) = of_draft("Look:\n\na b\n\nBye", &html);
    assert!(!lost);
    assert_eq!(rich.text, "Look:\n[Table]\n\nBye");
    assert_eq!(rich.words(), "Look:\na\tb\n\nBye");
    // The text around it is written on, and nothing of it changes.
    rich.follow("Look here:\n[Table]\n\nBye", 9, None);
    let html = rich.html().unwrap();
    assert_eq!(
        html,
        format!(
            "<style>td{{color:red}}</style><div>Look here:</div>{table}<div><br></div><div>Bye</div>"
        )
    );
    let (again, _) = of_draft(&rich.words(), &html);
    assert_eq!(again.text, rich.text);
    assert_eq!(again.html().unwrap(), html);
    // Words beside it stay in its line.
    let at = rich.text.find("[Table]").unwrap();
    rich.replace(at..at, "see ", Look::default());
    assert!(
        rich.html()
            .unwrap()
            .contains(&format!("<div>see {table}</div>"))
    );
    rich.write_anew("New");
    assert_eq!(rich.text, "New\n[Table]");
    assert_eq!(rich.take_out(0), Some(4));
    assert_eq!((rich.text.as_str(), rich.html()), ("New\n", None));
    assert_eq!(rich.take_out(0), None);
}

#[test]
fn layouts_are_told_from_tables() {
    let boxed = "<div style=\"background:url(x);display:flex\"><p>a</p></div>";
    let html = format!("{boxed}<table><tr><td>1</td><td>2</td></tr></table>{boxed}");
    let (rich, _) = of_draft("", &html);
    assert_eq!(rich.text, "[Layout]\n[Table]\n[Layout 2]");
    let names: Vec<_> = rich.kept().map(|(_, _, kept)| kept.name.as_str()).collect();
    assert_eq!(names, ["Layout", "Table", "Layout 2"]);
}

#[test]
fn a_picture_that_is_held_back_is_lost() {
    let (rich, lost) = of_draft("a", "<p>a <img data-remote=\"0\"></p>");
    assert!(lost);
    assert_eq!((rich.text.as_str(), rich.layouts()), ("a", 0));
}

#[test]
fn nothing_typed_becomes_a_layout() {
    let mut rich = Rich::plain("<b onload=x>\"&");
    rich.set(0..1, bold);
    assert_eq!(
        rich.html().unwrap(),
        "<div><b>&lt;</b>b onload=x&gt;&quot;&amp;</div>"
    );
}
