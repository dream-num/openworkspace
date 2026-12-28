//! A page the assistant wrote, with only what lies still: its text, its look and controls that work on their own.
//! Everything that could run, fetch or send goes, before it is shown and before it is kept as a site. The rules are
//! those of `modules/copilot/client/preview-document.ts`.

use html5ever::{
    namespace_url, ns, parse_document,
    serialize::{SerializeOpts, serialize},
    tendril::TendrilSink,
};
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};

const LONGEST: usize = 48_000;
const MOST: usize = 1800;
const DEEPEST: usize = 36;
const TAGS: &str = "html head title body style main section article aside header footer nav div span p h1 h2 h3 h4 h5 \
    h6 b strong em i small u s sup sub bdi time mark q blockquote br hr code pre ul ol li dl dt dd table thead tbody \
    tfoot tr th td caption figure figcaption details summary label input output progress meter";
const NAMES: &str = "id class dir lang title style role aria-label aria-hidden open for type checked name value min \
    max step colspan rowspan scope";
const LOOK: &str = "html{font:14px/1.55 system-ui;overflow-wrap:anywhere}*{box-sizing:border-box}\
    body{margin:0;padding:16px}summary,label{cursor:pointer}table{border-collapse:collapse;max-width:100%}\
    @media(max-width:360px){body{padding:10px}main>h1{font-size:clamp(1.4rem,8vw,2rem)}}";
const RULES: &str =
    "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub title: String,
    /// Whether something was taken away that the page would have done or shown.
    pub filtered: bool,
    pub html: String,
}

fn listed(all: &str, name: &str) -> bool {
    all.split_whitespace().any(|one| one == name)
}
fn is_space(node: &Handle) -> bool {
    matches!(&node.data, NodeData::Text { contents } if contents.borrow().trim().is_empty())
}

struct Cleaner {
    count: usize,
    title: String,
    visible: bool,
    filtered: bool,
}
impl Cleaner {
    /// Whether the page can be shown at all.
    fn clean(&mut self, parent: &Handle, depth: usize, in_body: bool, in_style: bool) -> bool {
        if depth > DEEPEST {
            return false;
        }
        let children = std::mem::take(&mut *parent.children.borrow_mut());
        let mut kept = vec![];
        for child in children {
            self.count += 1;
            if self.count > MOST {
                return false;
            }
            match &child.data {
                NodeData::Text { contents } => {
                    if in_style {
                        let fits = tracks(&contents.borrow());
                        // A sheet that ends itself would go on as a page.
                        if fits.to_ascii_lowercase().contains("</style") {
                            return false;
                        }
                        *contents.borrow_mut() = fits.into();
                    }
                    self.visible |= in_body && !is_space(&child);
                    kept.push(child);
                }
                NodeData::Element { name, attrs, .. } => {
                    let tag = &*name.local;
                    let has = |name: &str| attrs.borrow().iter().any(|a| &*a.name.local == name);
                    if tag == "meta" && !has("http-equiv") {
                        continue;
                    }
                    let is_control = || {
                        let attrs = attrs.borrow();
                        let kind = attrs.iter().find(|a| &*a.name.local == "type");
                        kind.is_some_and(|kind| {
                            ["checkbox", "radio", "range"].contains(&&*kind.value)
                        })
                    };
                    if !listed(TAGS, tag)
                        || name.ns != ns!(html)
                        || (tag == "input" && !is_control())
                    {
                        self.filtered = true;
                        continue;
                    }
                    attrs.borrow_mut().retain_mut(|attr| {
                        let name = &*attr.name.local;
                        if tag == "head" || !listed(NAMES, name) || attr.name.ns != ns!() {
                            self.filtered |= name.starts_with("on") || name.starts_with("data-");
                            return false;
                        }
                        if name == "style" {
                            attr.value = tracks(&attr.value).into();
                        }
                        true
                    });
                    if (tag == "title" || tag == "h1") && self.title.is_empty() {
                        let words = child.children.borrow();
                        let words = words.iter().filter_map(|word| match &word.data {
                            NodeData::Text { contents } => Some(contents.borrow().to_string()),
                            _ => None,
                        });
                        let words = words.collect::<String>();
                        self.title = words.trim().chars().take(120).collect();
                    }
                    let is_style = tag == "style";
                    let in_body = tag == "body" || (in_body && !is_style);
                    if !self.clean(&child, depth + 1, in_body, is_style) {
                        return false;
                    }
                    kept.push(child);
                }
                // What a page says of itself is said anew below.
                _ => {}
            }
        }
        *parent.children.borrow_mut() = kept;
        true
    }
}

/// A column that fits the window can still be wider than the room it has.
fn tracks(css: &str) -> String {
    const NAME: &str = "minmax(";
    let (mut said, mut rest) = (String::new(), css);
    while let Some(at) = rest.to_ascii_lowercase().find(NAME) {
        let held = &rest[at + NAME.len()..];
        let whole = held.find(')').and_then(|end| {
            let (least, most) = held[..end].split_once(',')?;
            let (least, most) = (least.trim(), most.trim());
            let number = |text: &str, unit: &str| {
                let count = text
                    .to_ascii_lowercase()
                    .strip_suffix(unit)
                    .map(str::to_owned);
                count.is_some_and(|count| {
                    count.parse::<f32>().is_ok()
                        && count.starts_with(|one: char| one.is_ascii_digit())
                })
            };
            let fixed = ["px", "rem", "em"].iter().any(|unit| number(least, unit));
            (fixed && number(most, "fr"))
                .then(|| (format!("minmax(min(100%, {least}), {most})"), end))
        });
        said += &rest[..at];
        match whole {
            Some((fits, end)) => {
                said += &fits;
                rest = &held[end + 1..];
            }
            None => {
                said += &rest[at..at + NAME.len()];
                rest = held;
            }
        }
    }
    said + rest
}

fn element(of: &Handle, name: &str) -> Option<Handle> {
    let children = of.children.borrow();
    let found = children.iter().find(
        |child| matches!(&child.data, NodeData::Element { name: tag, .. } if &*tag.local == name),
    );
    found.cloned()
}

/// Reads the page without a browser or a network. Nothing where it is no page, or too much of one.
pub fn clean(source: &str) -> Option<Page> {
    if source.trim().is_empty() || source.encode_utf16().count() > LONGEST {
        return None;
    }
    let parsed = parse_document(RcDom::default(), Default::default()).one(source);
    let mut cleaner = Cleaner {
        count: 0,
        title: String::new(),
        visible: false,
        filtered: false,
    };
    if !cleaner.clean(&parsed.document, 0, false, false) || !cleaner.visible {
        return None;
    }
    let root = element(&parsed.document, "html")?;
    element(&root, "head")?;
    let mut said = vec![];
    let whole: SerializableHandle = parsed.document.clone().into();
    serialize(&mut said, &whole, SerializeOpts::default()).ok()?;
    let said = String::from_utf8(said).ok()?;
    // The rules stand before anything of the page's own.
    let rules = format!(
        "<head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{RULES}\"><style>{LOOK}</style>"
    );
    let html = format!("<!doctype html>{}", said.replacen("<head>", &rules, 1));
    Some(Page {
        title: cleaner.title,
        filtered: cleaner.filtered,
        html,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_its_text_its_look_and_its_controls() {
        let source = "<!doctype html><html lang=\"en\"><head><title> Shift plan </title><style>main{display:grid;\
            grid-template-columns:repeat(auto-fit,minmax(240px, 1fr))}</style></head><body><main class=\"a\">\
            <h1>Shifts</h1><details><summary>Monday</summary>Ada</details><input type=\"checkbox\" checked>\
            </main></body></html>";
        let page = clean(source).unwrap();
        assert_eq!((&*page.title, page.filtered), ("Shift plan", false));
        assert!(
            page.html
                .starts_with("<!doctype html><html lang=\"en\"><head><meta charset=")
        );
        let kept = [
            "minmax(min(100%, 240px), 1fr)",
            "<main class=\"a\">",
            "<summary>Monday</summary>",
            "<input type=\"checkbox\" checked=\"\">",
        ];
        for part in kept {
            assert!(page.html.contains(part), "{part} in {}", page.html);
        }
        let rules = page.html.find("Content-Security-Policy").unwrap();
        assert!(rules < page.html.find("Shift plan").unwrap());
        // A page without a frame of its own gets one.
        assert!(
            clean("<h1>Hello</h1>")
                .unwrap()
                .html
                .contains("<body><h1>Hello</h1></body>")
        );
    }

    #[test]
    fn nothing_of_it_runs_fetches_or_leads_away() {
        let source = "<html><head><meta http-equiv=\"refresh\" content=\"0;url=https://x.example\">\
            <script>fetch('/workspace-api/session')</script><link rel=stylesheet href=//x.example/a.css>\
            <base href=\"https://x.example\"></head><body onload=\"go()\"><h1 onclick=go()>Hi</h1>\
            <img src=x onerror=go()><a href=\"javascript:go()\">there</a><iframe src=/files></iframe>\
            <form action=/x><input name=a><button>Go</button></form><svg><script>go()</script></svg>\
            <template><script>go()</script></template><object data=x></object></body></html>";
        let page = clean(source).unwrap();
        assert!(page.filtered);
        let lower = page.html.to_lowercase();
        for part in [
            "<script",
            "onload",
            "onclick",
            "onerror",
            "<img",
            "<a ",
            "<iframe",
            "<form",
            "<svg",
            "<link",
            "<base",
            "refresh",
            "javascript:",
            "x.example",
            "<template",
            "<object",
            "<button",
            "go()",
        ] {
            assert!(!lower.contains(part), "{part} in {lower}");
        }
        assert!(lower.contains("<h1>hi</h1>"));
    }

    #[test]
    fn what_is_no_page_is_not_shown() {
        assert_eq!(clean("  "), None);
        assert_eq!(clean("<style>a{}</style>"), None);
        assert_eq!(clean("<script>go()</script>"), None);
        assert_eq!(clean(&"x".repeat(LONGEST + 1)), None);
        assert_eq!(clean(&"<div>".repeat(40)), None);
        assert_eq!(clean(&"<p>a</p>".repeat(1000)), None);
    }

    #[test]
    fn columns_are_never_wider_than_the_page() {
        assert_eq!(
            tracks("a{b:MINMAX( 20rem ,2fr)}"),
            "a{b:minmax(min(100%, 20rem), 2fr)}"
        );
        for same in [
            "minmax(0, 1fr)",
            "minmax(10px, auto)",
            "minmax(",
            "minmax(min(1px,2px), 1fr)",
        ] {
            assert_eq!(tracks(same), same);
        }
    }
}
