//! Where the parts of a drawing stand. The page asks a library (dagre) with the same sizes. The way is the same here:
//! every node gets a rank along the arrows, each rank an order with few crossings, and then all move as close to what
//! they are joined to as their neighbors let them.

use super::read::{Drawing, Way};

/// How far nodes of a rank stand apart, and half of how far ranks do: what is said on an arrow has a rank of its own.
const BESIDE: f32 = 14.;
const BETWEEN: f32 = 16.5;
const MARGIN: f32 = 10.;
const LOOP: f32 = 14.;

pub type Place = (f32, f32);

#[derive(Debug)]
pub struct Plan {
    /// The middle of each node, and its size.
    pub nodes: Vec<(Place, Place)>,
    /// The points each arrow goes through, and where its words stand.
    pub edges: Vec<(Vec<Place>, Place)>,
    pub size: Place,
}

/// A node, or a point an arrow goes through.
struct Part {
    rank: usize,
    /// How much room it takes along the arrows, and across them.
    along: f32,
    across: f32,
    /// Its middle across the arrows.
    at: f32,
}

fn is_wide(letter: char) -> bool {
    letter as u32 > 255
}
fn size(label: &str) -> Place {
    let letters = label
        .chars()
        .map(|letter| if is_wide(letter) { 14. } else { 8. });
    let length: f32 = letters.sum();
    let width = (length + 28.).clamp(72., 158.);
    (width, 20. + 19. * (length / (width - 24.)).ceil())
}

/// The rank of every node, and the edges the other way round where they would lead back.
fn ranks(count: usize, edges: &[(usize, usize)]) -> (Vec<usize>, Vec<bool>) {
    // Whether a node is being looked at, or was.
    let mut seen = vec![0u8; count];
    let mut turned = vec![false; edges.len()];
    fn walk(at: usize, edges: &[(usize, usize)], seen: &mut [u8], turned: &mut [bool]) {
        seen[at] = 1;
        for (edge, (from, to)) in edges.iter().enumerate() {
            if *from != at || from == to {
                continue;
            }
            match seen[*to] {
                0 => walk(*to, edges, seen, turned),
                1 => turned[edge] = true,
                _ => {}
            }
        }
        seen[at] = 2;
    }
    for at in 0..count {
        if seen[at] == 0 {
            walk(at, edges, &mut seen, &mut turned);
        }
    }
    let ways = edges
        .iter()
        .zip(&turned)
        .filter(|((from, to), _)| from != to);
    let ways = ways.map(|((from, to), turned)| if *turned { (*to, *from) } else { (*from, *to) });
    let ways: Vec<_> = ways.collect();
    let mut rank = vec![0; count];
    for _ in 0..count {
        for (from, to) in &ways {
            rank[*to] = rank[*to].max(rank[*from] + 1);
        }
    }
    // What nothing leads to stands right before what it leads to.
    for at in 0..count {
        let is_first = ways.iter().all(|(_, to)| *to != at);
        let next = ways
            .iter()
            .filter(|(from, _)| *from == at)
            .map(|(_, to)| rank[*to])
            .min();
        if let (true, Some(next)) = (is_first, next) {
            rank[at] = next - 1;
        }
    }
    (rank, turned)
}

/// Places as near to where each wants to be as their order and their distances let them: the least squares.
fn settle(wants: &[f32], gaps: &[f32]) -> Vec<f32> {
    let mut before = 0.;
    let mut offsets = vec![];
    for at in 0..wants.len() {
        before += if at > 0 { gaps[at - 1] } else { 0. };
        offsets.push(before);
    }
    // Neighbors that would pass each other move as one.
    let mut blocks: Vec<(f32, usize)> = vec![];
    for (want, offset) in wants.iter().zip(&offsets) {
        let mut block = (want - offset, 1);
        while let Some((sum, count)) = blocks.last().copied() {
            if sum / (count as f32) <= block.0 / block.1 as f32 {
                break;
            }
            blocks.pop();
            block = (block.0 + sum, block.1 + count);
        }
        blocks.push(block);
    }
    let places = blocks
        .into_iter()
        .flat_map(|(sum, count)| std::iter::repeat_n(sum / count as f32, count));
    places
        .zip(offsets)
        .map(|(place, offset)| place + offset)
        .collect()
}

fn crossings(ranks: &[Vec<usize>], links: &[(usize, usize)], parts: usize) -> usize {
    let mut place = vec![0; parts];
    for rank in ranks {
        for (at, part) in rank.iter().enumerate() {
            place[*part] = at;
        }
    }
    let mut rank_of = vec![0; parts];
    for (at, rank) in ranks.iter().enumerate() {
        rank.iter().for_each(|part| rank_of[*part] = at);
    }
    let mut count = 0;
    for (at, (a, b)) in links.iter().enumerate() {
        for (c, d) in &links[at + 1..] {
            let same = rank_of[*a] == rank_of[*c];
            count += usize::from(
                same && (place[*a] < place[*c]) != (place[*b] < place[*d])
                    && place[*a] != place[*c]
                    && place[*b] != place[*d],
            );
        }
    }
    count
}

pub fn plan(drawing: &Drawing) -> Plan {
    let lies = matches!(drawing.way, Way::Right | Way::Left);
    // A place along the arrows and across them, as one of the page, and back.
    let turn = |(x, y): Place| if lies { (y, x) } else { (x, y) };
    let pairs: Vec<_> = drawing
        .edges
        .iter()
        .map(|edge| (edge.from, edge.to))
        .collect();
    let (rank, turned) = ranks(drawing.nodes.len(), &pairs);
    let sizes: Vec<_> = drawing.nodes.iter().map(|node| size(&node.label)).collect();
    let mut parts: Vec<Part> = sizes
        .iter()
        .zip(&rank)
        .enumerate()
        .map(|(at, (size, rank))| {
            let (across, along) = turn(*size);
            let loops = pairs.iter().any(|(from, to)| from == to && *from == at);
            Part {
                rank: rank * 2,
                along,
                across: across + if loops { LOOP * 2. } else { 0. },
                at: 0.,
            }
        })
        .collect();
    // Each arrow goes through a point of every rank it passes, and its words stand at the middle one.
    let (mut chains, mut links) = (vec![], vec![]);
    for (edge, turned) in drawing.edges.iter().zip(&turned) {
        if edge.from == edge.to {
            chains.push(vec![]);
            continue;
        }
        let (from, to) = if *turned {
            (edge.to, edge.from)
        } else {
            (edge.from, edge.to)
        };
        let (first, last) = (parts[from].rank, parts[to].rank);
        let middle = usize::midpoint(first, last);
        let mut chain = vec![from];
        for rank in first + 1..last {
            let says = rank == middle && !edge.label.is_empty();
            let words = edge
                .label
                .chars()
                .map(|letter| if is_wide(letter) { 14. } else { 8. });
            let words = if says {
                (words.sum::<f32>() + 8., 18.)
            } else {
                (0., 0.)
            };
            let (across, along) = turn(words);
            chain.push(parts.len());
            parts.push(Part {
                rank,
                along,
                across,
                at: 0.,
            });
        }
        chain.push(to);
        links.extend(chain.windows(2).map(|pair| (pair[0], pair[1])));
        chains.push(chain);
    }

    let last = parts.iter().map(|part| part.rank).max().unwrap_or(0);
    let mut ranks: Vec<Vec<usize>> = vec![vec![]; last + 1];
    for (at, part) in parts.iter().enumerate() {
        ranks[part.rank].push(at);
    }
    let joined = |part: usize, before: bool| -> Vec<usize> {
        let links = links.iter().filter_map(|(from, to)| match before {
            true if *to == part => Some(*from),
            false if *from == part => Some(*to),
            _ => None,
        });
        links.collect()
    };
    let mut best = (crossings(&ranks, &links, parts.len()), ranks.clone());
    for sweep in 0..8 {
        if best.0 == 0 {
            break;
        }
        let down = sweep % 2 == 0;
        let order: Vec<usize> = if down {
            (1..=last).collect()
        } else {
            (0..last).rev().collect()
        };
        for rank in order {
            let next = if down { rank - 1 } else { rank + 1 };
            let place = |part: usize| ranks[next].iter().position(|one| *one == part);
            let middle = |at: usize, part: usize| {
                let places: Vec<_> = joined(part, down).into_iter().filter_map(place).collect();
                match places.len() {
                    0 => at as f32,
                    count => places.iter().sum::<usize>() as f32 / count as f32,
                }
            };
            let mut order: Vec<_> = ranks[rank]
                .iter()
                .enumerate()
                .map(|(at, part)| (middle(at, *part), *part))
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            ranks[rank] = order.into_iter().map(|(_, part)| part).collect();
        }
        let count = crossings(&ranks, &links, parts.len());
        if count < best.0 {
            best = (count, ranks.clone());
        }
    }
    let ranks = best.1;

    // Side by side at first, and then each to the middle of what it is joined to.
    let gaps: Vec<Vec<f32>> = ranks
        .iter()
        .map(|rank| {
            let pairs = rank.windows(2);
            let half = |part: usize| parts[part].across / 2.;
            pairs
                .map(|pair| half(pair[0]) + half(pair[1]) + BESIDE)
                .collect()
        })
        .collect();
    for (rank, gaps) in ranks.iter().zip(&gaps) {
        let whole: f32 = gaps.iter().sum();
        let mut at = -whole / 2.;
        for (place, part) in rank.iter().enumerate() {
            at += if place > 0 { gaps[place - 1] } else { 0. };
            parts[*part].at = at;
        }
    }
    for sweep in 0..24 {
        let down = sweep % 2 == 0;
        let order: Vec<usize> = if down {
            (0..=last).collect()
        } else {
            (0..=last).rev().collect()
        };
        for rank in order {
            let wants = ranks[rank].iter().map(|part| {
                let near = joined(*part, down);
                match near.len() {
                    0 => parts[*part].at,
                    count => near.iter().map(|one| parts[*one].at).sum::<f32>() / count as f32,
                }
            });
            let wants: Vec<_> = wants.collect();
            let places = settle(&wants, &gaps[rank]);
            for (part, place) in ranks[rank].iter().zip(places) {
                parts[*part].at = place;
            }
        }
    }

    let mut along = vec![];
    let mut at = MARGIN;
    for rank in &ranks {
        let thick = rank
            .iter()
            .map(|part| parts[*part].along)
            .fold(0., f32::max);
        along.push(at + thick / 2.);
        at += thick + BETWEEN;
    }
    let length = at - BETWEEN + MARGIN;
    let first = parts
        .iter()
        .map(|part| part.at - part.across / 2.)
        .fold(f32::MAX, f32::min);
    let end = parts
        .iter()
        .map(|part| part.at + part.across / 2.)
        .fold(f32::MIN, f32::max);
    let across = end - first + MARGIN * 2.;
    let back = matches!(drawing.way, Way::Up | Way::Left);
    let place = |across: f32, along: f32| {
        let along = if back { length - along } else { along };
        turn((across - first + MARGIN, along))
    };
    let middle = |part: usize| place(parts[part].at, along[parts[part].rank]);
    let nodes: Vec<_> = sizes
        .iter()
        .enumerate()
        .map(|(at, size)| (middle(at), *size))
        .collect();
    let edges = drawing
        .edges
        .iter()
        .zip(&chains)
        .zip(&turned)
        .map(|((edge, chain), turned)| {
            if chain.is_empty() {
                let (at, size) = nodes[edge.from];
                let points = around(at, size);
                return (points, at);
            }
            let mut points: Vec<_> = chain.iter().map(|part| middle(*part)).collect();
            let words = points[usize::midpoint(0, points.len() - 1)];
            let end = points.len() - 1;
            points[0] = edge_of(nodes[chain[0]], points[1]);
            points[end] = edge_of(nodes[chain[end]], points[end - 1]);
            if *turned {
                points.reverse();
            }
            (points, words)
        });
    Plan {
        edges: edges.collect(),
        nodes,
        size: turn((across, length)),
    }
}

/// An arrow that leads back to where it begins.
fn around((x, y): Place, (width, _): Place) -> Vec<Place> {
    let (from, out) = (x + width / 2., x + width / 2. + LOOP);
    vec![(from, y - 7.), (out, y - 7.), (out, y + 7.), (from, y + 7.)]
}
/// Where a line from the middle of a node leaves it.
fn edge_of(((x, y), (width, height)): (Place, Place), to: Place) -> Place {
    let (dx, dy) = (to.0 - x, to.1 - y);
    let by = |side: f32, way: f32| {
        if way == 0. {
            f32::MAX
        } else {
            side / 2. / way.abs()
        }
    };
    let part = by(width, dx).min(by(height, dy)).min(1.);
    (x + dx * part, y + dy * part)
}

#[cfg(test)]
mod tests {
    use super::{super::read::read, *};

    fn apart(plan: &Plan) -> bool {
        let nodes = plan.nodes.iter().enumerate();
        let inside = plan.nodes.iter().all(|((x, y), (width, height))| {
            *x >= width / 2.
                && *y >= height / 2.
                && x + width / 2. <= plan.size.0
                && y + height / 2. <= plan.size.1
        });
        inside
            && nodes.clone().all(|(at, (a, one))| {
                plan.nodes[at + 1..].iter().all(|(b, two)| {
                    (a.0 - b.0).abs() >= (one.0 + two.0) / 2.
                        || (a.1 - b.1).abs() >= (one.1 + two.1) / 2.
                })
            })
    }

    #[test]
    fn nodes_follow_the_arrows_and_never_lie_on_each_other() {
        let source = "TD\n a[Order comes in] --> b{In stock?}\n b -->|yes| c[Ship it]\n b -->|no| d[Make it]\n d --> c\n c --> e[Send the bill]";
        for (way, along, sign) in [("TD", 1, 1.), ("BT", 1, -1.), ("LR", 0, 1.), ("RL", 0, -1.)] {
            let source = format!("flowchart {}", source.replacen("TD", way, 1));
            let drawing = read(&source).unwrap();
            let plan = plan(&drawing);
            assert!(apart(&plan), "{plan:?}");
            let at = |node: usize| {
                let (x, y) = plan.nodes[node].0;
                if along == 1 { y } else { x }
            };
            for edge in &drawing.edges {
                assert!((at(edge.to) - at(edge.from)) * sign > 0., "{way} {edge:?}");
            }
            // What is alone in its line stands under what it follows.
            let cross = |node: usize| {
                let (x, y) = plan.nodes[node].0;
                if along == 1 { x } else { y }
            };
            assert!((cross(0) - cross(1)).abs() < 1., "{plan:?}");
        }
    }

    #[test]
    fn a_way_back_and_a_loop_are_drawn() {
        let drawing = read("graph TD\n a --> b\n b --> c\n c --> a\n b --> b").unwrap();
        let plan = plan(&drawing);
        assert!(apart(&plan));
        let (points, _) = &plan.edges[2];
        // It begins at c, which stands lowest, and ends at a.
        assert!(points[0].1 > points[points.len() - 1].1, "{points:?}");
        assert_eq!(plan.edges[3].0.len(), 4);
    }

    #[test]
    fn neighbors_that_would_pass_each_other_share_the_middle() {
        assert_eq!(settle(&[0., 0.], &[10.]), [-5., 5.]);
        assert_eq!(settle(&[0., 40.], &[10.]), [0., 40.]);
        assert_eq!(settle(&[20., 0., 100.], &[10., 10.]), [5., 15., 100.]);
    }

    #[test]
    fn a_full_drawing_stays_in_order() {
        let lines = (0..23).map(|at| format!("n{at} --> n{}\n", (at * 7 + 3) % 24));
        let source = format!("graph LR\n{}", lines.collect::<String>());
        let drawing = read(&source).unwrap();
        assert!(apart(&plan(&drawing)));
    }
}
