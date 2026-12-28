//! Where the things of a large map stand: each kind on arms of its own around the project, spread evenly, and what
//! belongs to it in small packs at the end of the arm and beside it.

use std::f32::consts::{PI, TAU};

/// What an arm holds, where its name stands, and how many things there are on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub category: &'static str,
    pub at: (f32, f32),
    pub count: usize,
}
/// Where one thing stands, and on which arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: (f32, f32),
    pub arm: usize,
}

/// How many things lie in one pack at most.
const PACK: usize = 48;
/// How far the next pack is turned, so that packs do not look alike.
const TURN: f32 = 2.399_96;

/// Even circles close together around the middle of a circle of one.
fn pack(count: usize) -> Vec<(f32, f32)> {
    if count < 2 {
        return vec![(0., 0.); count];
    }
    let side = (count as f32).sqrt() as i32 + 2;
    let all = (-side..=side).flat_map(|row| (-side..=side).map(move |at| (row, at)));
    let all = all.map(|(row, at)| (at as f32 + row as f32 / 2., row as f32 * 3_f32.sqrt() / 2.));
    let mut all = all.collect::<Vec<_>>();
    // Two and three lie around their middle, more of them around the first.
    let far = |one: &(f32, f32)| (one.0 - 0.01).hypot(one.1 - 0.005);
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    all.truncate(count);
    let middle = all
        .iter()
        .fold((0., 0.), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    let middle = (middle.0 / count as f32, middle.1 / count as f32);
    let all = all.iter().map(|one| (one.0 - middle.0, one.1 - middle.1));
    let all = all.collect::<Vec<_>>();
    let radius = all.iter().map(|one| one.0.hypot(one.1)).fold(0.1, f32::max);
    all.iter()
        .map(|one| (one.0 / radius, one.1 / radius))
        .collect()
}

/// The arms and the place of each thing, by the kinds of the things. The same things always stand the same way.
pub fn radial(kinds: &[&'static str]) -> (Vec<Spot>, Vec<Arm>) {
    struct Type {
        category: &'static str,
        members: Vec<usize>,
        arms: usize,
    }
    let mut types: Vec<Type> = vec![];
    for (at, category) in kinds.iter().copied().enumerate() {
        match types.iter_mut().find(|one| one.category == category) {
            Some(one) => one.members.push(at),
            None => types.push(Type {
                category,
                members: vec![at],
                arms: 1,
            }),
        }
    }
    types.sort_by(|a, b| {
        let count = b.members.len().cmp(&a.members.len());
        count.then(a.category.cmp(b.category))
    });
    // Few kinds would leave most of the circle empty, so the largest get more than one arm.
    for _ in types.len()..kinds.len().min(types.len().max(6)) {
        let load = |one: &Type| one.members.len() as f32 / one.arms as f32;
        let mut largest = 0;
        for at in 1..types.len() {
            if load(&types[at]) > load(&types[largest]) {
                largest = at;
            }
        }
        types[largest].arms += 1;
    }
    let mut branches = vec![];
    for one in &types {
        for arm in 0..one.arms {
            let members = one.members.iter().enumerate();
            let members = members.filter(|(at, _)| at % one.arms == arm);
            let members = members.map(|(_, member)| *member).collect::<Vec<_>>();
            branches.push((arm as f32 / one.arms as f32, one.category, members));
        }
    }
    branches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spots = vec![
        Spot {
            at: (0., 0.),
            arm: 0
        };
        kinds.len()
    ];
    let mut arms = vec![];
    let sector = ((PI / branches.len().max(1) as f32).tan() / (PI / 6.).tan()).clamp(0., 1.);
    // Of one or two arms, each has as much room as it may have.
    let sector = if branches.len() < 3 { 1. } else { sector };
    for (branch, (_, category, members)) in branches.iter().enumerate() {
        let angle = (branch as f32 + 0.5) * TAU / branches.len() as f32;
        let (sin, cos) = angle.sin_cos();
        let count = members.len();
        arms.push(Arm {
            category,
            at: (0.35 * cos, 0.35 * sin),
            count,
        });
        // A pack at the tip and pairs of packs on both sides stay within the kind's own sector.
        let levels = ((count as f32 / 2.).sqrt() as usize).min(4);
        let clusters = 2 * levels + 1;
        let step = 0.6 / levels.max(1) as f32;
        for (at, member) in members.iter().enumerate() {
            let cluster = at % clusters;
            let level = cluster.saturating_sub(1) / 2;
            let side = match cluster {
                0 => 0.,
                odd if odd % 2 == 1 => 1.,
                _ => -1.,
            };
            let depth = (level as f32 + 0.5) / levels.max(1) as f32;
            let center = match (cluster, levels) {
                (0, 0) => 0.78,
                (0, _) => 1.13,
                _ => 0.46 + depth * 0.6,
            };
            let offset = side * sector * (0.09 + depth * 0.23);
            let size = (count - cluster).div_ceil(clusters);
            let rank = at / clusters;
            let (cells, cell) = (size.div_ceil(PACK), rank / PACK);
            let place = pack((size - cell * PACK).min(PACK))[rank % PACK];
            let (turned, across) = ((branch + cluster + cell) as f32 * TURN).sin_cos();
            let dx = place.0 * across - place.1 * turned;
            let dy = place.1 * across + place.0 * turned;
            let radius = (step * 0.45).min(0.13);
            let distance = 2. * (cell as f32 + 0.5 + 0.47 * dy) / cells as f32 - 1.;
            let along = center + radius * dx + side.abs() * distance * 0.085;
            let (toward, room) = if side == 0. {
                (1., 0.14)
            } else {
                (side, 0.085 + depth * 0.13)
            };
            let across = offset + sector * toward * distance * room;
            spots[*member] = Spot {
                at: (along * cos - across * sin, along * sin + across * cos),
                arm: branch,
            };
        }
    }
    (spots, arms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_has_a_place_of_its_own() {
        let known = ["task", "person", "file", "milestone", "chat"];
        for count in [7, 26, 200] {
            let kinds = (0..count).map(|at| known[at * 7 % known.len()]);
            let kinds = kinds.collect::<Vec<_>>();
            let (spots, arms) = radial(&kinds);
            assert_eq!(arms.iter().map(|arm| arm.count).sum::<usize>(), count);
            for (at, one) in spots.iter().enumerate() {
                assert_eq!(arms[one.arm].category, kinds[at]);
                let apart =
                    |other: &Spot| (one.at.0 - other.at.0).hypot(one.at.1 - other.at.1) > 0.004;
                assert!(spots[at + 1..].iter().all(apart), "{count} things");
            }
        }
    }

    #[test]
    fn a_large_kind_gets_more_arms() {
        let kinds = ["person"; 10].into_iter().chain(["chat"]);
        let (_, arms) = radial(&kinds.collect::<Vec<_>>());
        let of = |kind| arms.iter().filter(|arm| arm.category == kind).count();
        assert_eq!((of("person"), of("chat")), (5, 1));
    }
}
