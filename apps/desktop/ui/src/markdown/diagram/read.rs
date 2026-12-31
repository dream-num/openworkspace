//! Reads a drawing: the part of Mermaid the page knows (`platform/client-core/src/markdown/diagram-data.ts`), flowcharts and mind
//! maps. What goes beyond it stays the code it is. A name is always text.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Down,
    Up,
    Right,
    Left,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub label: String,
    /// Where the way divides.
    pub decision: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub way: Way,
    /// A mind map: its lines lead nowhere, they only belong together.
    pub tree: bool,
}

const LINES: usize = 36;
const NODES: usize = 24;

pub fn read(source: &str) -> Option<Drawing> {
    if source.len() > 5000 {
        return None;
    }
    let lines = source
        .split(['\n', ';'])
        .map(|line| line.trim_end_matches('\r'));
    let mut lines = lines.filter(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with("%%")
    });
    let header = lines.next()?.trim();
    let lines: Vec<_> = lines.collect();
    if lines.len() > LINES {
        return None;
    }
    let drawing = match header {
        "mindmap" => map(&lines)?,
        _ => {
            let (kind, way) = header.split_once(char::is_whitespace)?;
            let way = match way.trim() {
                "LR" => Way::Right,
                "RL" => Way::Left,
                "TD" | "TB" => Way::Down,
                "BT" => Way::Up,
                _ => return None,
            };
            ["flowchart", "graph"].contains(&kind).then_some(())?;
            flow(&lines, way)?
        }
    };
    let short = |node: &Node| node.label.encode_utf16().count() <= 64;
    let fits = drawing.nodes.len() <= NODES
        && (1..=LINES).contains(&drawing.edges.len())
        && drawing.nodes.iter().all(short);
    fits.then_some(drawing)
}

/// `name` without what gives it a shape.
fn bare(name: &str) -> &str {
    let within = |text: &'_ str| {
        let text = text.strip_prefix("root").unwrap_or(text).to_owned();
        [("((", "))"), ("[", "]"), ("(", ")")]
            .iter()
            .find_map(|(open, close)| {
                let held = text.strip_prefix(open)?.strip_suffix(close)?;
                (!held.is_empty()).then_some((text.len(), open.len(), held.len()))
            })
    };
    match within(name) {
        Some((whole, open, held)) => {
            let from = name.len() - whole + open;
            &name[from..from + held]
        }
        None => name,
    }
}
fn unquoted(name: &str) -> String {
    let held = name
        .strip_prefix('"')
        .and_then(|name| name.strip_suffix('"'));
    held.unwrap_or(name).to_owned()
}

fn map(lines: &[&str]) -> Option<Drawing> {
    let (mut nodes, mut edges) = (vec![], vec![]);
    let mut above: Vec<(usize, usize)> = vec![];
    for line in lines {
        let depth = line.chars().count() - line.trim_start().chars().count();
        let at = nodes.len();
        nodes.push(Node {
            label: unquoted(bare(line.trim())),
            decision: false,
        });
        while above.last().is_some_and(|(before, _)| *before >= depth) {
            above.pop();
        }
        match above.last() {
            Some((_, from)) => edges.push(Edge {
                from: *from,
                to: at,
                label: String::new(),
            }),
            // There is one middle.
            None if at > 0 => return None,
            None => {}
        }
        above.push((depth, at));
    }
    (lines.len() >= 2).then_some(Drawing {
        nodes,
        edges,
        way: Way::Right,
        tree: true,
    })
}

fn flow(lines: &[&str], way: Way) -> Option<Drawing> {
    let mut known: Vec<String> = vec![];
    let (mut nodes, mut edges): (Vec<Node>, Vec<Edge>) = (vec![], vec![]);
    for line in lines {
        let mut rest = line.trim();
        // The client owns all colors.
        if rest
            .strip_prefix("style")
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        {
            continue;
        }
        let mut from: Option<(usize, String)> = None;
        while !rest.is_empty() {
            let (id, name, decision, after) = node(rest)?;
            let at = match known.iter().position(|one| one == id) {
                Some(at) => {
                    if let Some(name) = name {
                        nodes[at] = Node {
                            label: unquoted(name),
                            decision,
                        };
                    }
                    at
                }
                None => {
                    known.push(id.to_owned());
                    nodes.push(Node {
                        label: unquoted(name.unwrap_or(id)),
                        decision,
                    });
                    nodes.len() - 1
                }
            };
            if let Some((from, label)) = from.take() {
                edges.push(Edge {
                    from,
                    to: at,
                    label,
                });
            }
            rest = after.trim();
            if rest.is_empty() {
                break;
            }
            let (label, after) = arrow(rest)?;
            rest = after.trim();
            if rest.is_empty() {
                return None;
            }
            from = Some((at, label));
        }
    }
    Some(Drawing {
        nodes,
        edges,
        way,
        tree: false,
    })
}

/// A name, what stands in its shape, whether that is a decision, and what follows.
fn node(text: &str) -> Option<(&str, Option<&str>, bool, &str)> {
    let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-';
    let end = text.find(|letter| !is_name(letter)).unwrap_or(text.len());
    // `a-->b` has no space before its arrow, and a name may have a line in it.
    let end = text[..end].find("--").unwrap_or(end);
    let (id, rest) = text.split_at(end);
    if id.is_empty() {
        return None;
    }
    let close = match rest.chars().next() {
        Some('[') => Some(']'),
        Some('{') => Some('}'),
        Some('(') => Some(')'),
        _ => None,
    };
    let Some(close) = close else {
        let ends = rest.trim_start();
        return (ends.is_empty() || ends.starts_with("--")).then_some((id, None, false, rest));
    };
    let held = &rest[1..];
    let end = held.find(close).filter(|end| *end > 0)?;
    let after = &held[end + 1..];
    let ends = after.trim_start();
    let whole = ends.is_empty() || ends.starts_with("--");
    whole.then_some((id, Some(&held[..end]), close == '}', after))
}

/// What is said on an arrow, and what follows it.
fn arrow(text: &str) -> Option<(String, &str)> {
    let fits = |label: &str| (1..=24).contains(&label.chars().count());
    if let Some(rest) = text.strip_prefix("-->") {
        let rest = rest.trim_start();
        let Some(held) = rest.strip_prefix('|') else {
            return Some((String::new(), rest));
        };
        let (label, rest) = held.split_once('|')?;
        return fits(label).then(|| (label.to_owned(), rest));
    }
    let rest = text.strip_prefix("--")?;
    rest.starts_with(char::is_whitespace).then_some(())?;
    let (label, after) = rest.split_once("-->")?;
    let ends = label.ends_with(char::is_whitespace);
    let label = label.trim();
    (ends && fits(label) && !label.contains('|')).then(|| (label.to_owned(), after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flowchart_is_read_as_the_page_reads_it() {
        let source = "flowchart TD\n  A[Order comes in] --> B{In stock?}\n  B -->|yes| C(Ship it)\n  B -- no --> D[Make it]\n  D-->C\n  style A fill:#f00;\n%% a note";
        let drawing = read(source).unwrap();
        let labels: Vec<_> = drawing.nodes.iter().map(|node| &*node.label).collect();
        assert_eq!(
            labels,
            ["Order comes in", "In stock?", "Ship it", "Make it"]
        );
        assert!(drawing.nodes[1].decision && !drawing.nodes[0].decision);
        assert_eq!((drawing.way, drawing.tree), (Way::Down, false));
        let edges = drawing
            .edges
            .iter()
            .map(|edge| (edge.from, edge.to, &*edge.label));
        let edges: Vec<_> = edges.collect();
        assert_eq!(edges, [(0, 1, ""), (1, 2, "yes"), (1, 3, "no"), (3, 2, "")]);
        // One line can lead through several.
        let chain = read("graph LR; a --> b-1 --> \"c\"");
        assert_eq!(chain, None, "a name stands in brackets");
        let chain = read("graph LR; a --> b-1 --> c[\"The end\"]").unwrap();
        assert_eq!((chain.nodes.len(), chain.edges.len()), (3, 2));
        assert_eq!(chain.nodes[1].label, "b-1");
        assert_eq!(chain.nodes[2].label, "The end");
    }

    #[test]
    fn a_mind_map_is_read_by_how_far_its_lines_stand_in() {
        let map = read("mindmap\n  root((Line 4))\n    Scrap\n      [Hinge]\n    Orders").unwrap();
        let labels: Vec<_> = map.nodes.iter().map(|node| &*node.label).collect();
        assert_eq!(labels, ["Line 4", "Scrap", "Hinge", "Orders"]);
        let edges: Vec<_> = map.edges.iter().map(|edge| (edge.from, edge.to)).collect();
        assert_eq!(edges, [(0, 1), (1, 2), (0, 3)]);
        assert!(map.tree);
        assert_eq!(read("mindmap\n  A\n  B"), None, "it has one middle");
    }

    #[test]
    fn what_goes_beyond_stays_code() {
        for source in [
            "",
            "sequenceDiagram\n  A->>B: hi",
            "flowchart TD",
            "flowchart XX\n a --> b",
            "flowchart TD\n a ==> b",
            "flowchart TD\n a -->",
            "flowchart TD\n a[]-->b",
            "flowchart TD\n subgraph one\n a --> b\n end",
            "flowchart TD\n a",
            "mindmap\n  A",
        ] {
            assert_eq!(read(source), None, "{source}");
        }
        let long = format!("flowchart TD\n a[{}] --> b", "x".repeat(65));
        assert_eq!(read(&long), None);
        let many: String = (0..25)
            .map(|at| format!("n{at} --> n{}\n", at + 1))
            .collect();
        assert_eq!(read(&format!("graph TD\n{many}")), None);
    }
}
