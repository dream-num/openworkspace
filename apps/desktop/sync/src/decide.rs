//! What to do with one entry, from three states: what Drive has, what this computer has, and what both last agreed on.
//! Pure, so that every combination is in the table below the code. How it is done, and in which order, is not here.
//!
//! The rules behind the table: a change is never lost to a change of the other side; a deletion loses to a change; and
//! what one side alone did is done on the other. What only stands for a file whose bytes are in Drive is no file with
//! nothing in it: it is never given, never in conflict, and goes without a trace.

/// The entry on this computer, against what both agreed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Here {
    Gone,
    Same,
    /// Other bytes, or an entry both never agreed on.
    Changed,
    /// Only what stands for it. The bytes are in Drive alone.
    StandIn,
}

/// Where the person wants the bytes of an entry that both sides have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Here, always, or since somebody opened it.
    Bytes,
    /// Where they are. What is new stays in Drive until it is opened.
    AsItIs,
    /// In Drive alone: the space they take here is to be free.
    Space,
}

/// The entry in Drive, against what both agreed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum There {
    /// Not in Drive, in its Trash, or no longer the person's to see.
    Gone,
    /// Still in Drive, outside every folder that is kept on this computer. `true` where its bytes changed.
    Away(bool),
    /// In a folder that is kept here. `true` where its bytes changed, or both never agreed on it.
    Here(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct May {
    /// Put other bytes into the entry in Drive.
    pub edit: bool,
    pub trash: bool,
    /// Put a new entry into its folder in Drive.
    pub add: bool,
    /// The entry in Drive is locked for everyone, for a while.
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// Drive's bytes come here. What is here is what both agreed on, or nothing.
    Take,
    /// The bytes here go to the entry in Drive, whose bytes are the ones both agreed on.
    Give,
    /// The entry here becomes a new one in Drive.
    GiveNew,
    /// Both changed. Drive's bytes come here. Equal bytes are an agreement; otherwise what is here steps aside as a
    /// copy, and Drive's take the place.
    Meet,
    /// What is here cannot go to Drive's entry: it steps aside as a copy, and Drive's bytes come again.
    StepAside,
    /// Moves what is here to the system's trash.
    TrashHere,
    /// Moves the entry in Drive to Drive's trash.
    TrashThere,
    /// Drive's entry is gone and what is here changed: both no longer agree on anything, and what is here is new.
    Release,
    /// Both are gone.
    Forget,
    /// It waits until the entry in Drive is unlocked.
    WaitForLock,
    /// Drive does not take it: it is on this computer alone.
    StaysHere,
    /// What stands for Drive's version comes here. Nothing is here, or what stands for another version.
    StandIn,
    /// What is here gives way to what stands for it.
    Free,
    /// What stands for it here goes. Nobody loses anything by that, so it goes to no trash.
    Drop,
}

/// `agreed` says whether both ever agreed on the entry. Without that, what is there is new.
pub fn decide(agreed: bool, here: Here, there: There, may: May, want: Want) -> Do {
    let comes = || match want {
        Want::Bytes => Do::Take,
        Want::AsItIs | Want::Space => Do::StandIn,
    };
    match (agreed, here, there) {
        (true, Here::StandIn, There::Here(false)) if want != Want::Bytes => Do::Nothing,
        (true, Here::StandIn, There::Here(_)) => comes(),
        (true, Here::StandIn, There::Away(_) | There::Gone) => Do::Drop,
        (false, Here::StandIn, There::Here(_)) => Do::Meet,
        (false, Here::StandIn, There::Away(_) | There::Gone) => Do::StaysHere,

        (true, Here::Same, There::Here(false)) if want == Want::Space => Do::Free,
        (true, Here::Same, There::Here(false)) => Do::Nothing,
        // The newer version comes before its space is freed: what it takes the place of is put by only then.
        (true, Here::Same, There::Here(true)) => Do::Take,
        (true, Here::Same, There::Away(_) | There::Gone) => Do::TrashHere,

        (true, Here::Changed, There::Here(false) | There::Away(false)) if may.locked => {
            Do::WaitForLock
        }
        (true, Here::Changed, There::Here(false) | There::Away(false)) if may.edit => Do::Give,
        (true, Here::Changed, There::Here(false) | There::Away(_)) => Do::StepAside,
        (true, Here::Changed, There::Here(true)) => Do::Meet,
        (true, Here::Changed, There::Gone) => Do::Release,

        (true, Here::Gone, There::Here(false)) if may.trash && !may.locked => Do::TrashThere,
        (true, Here::Gone, There::Here(_)) => comes(),
        (true, Here::Gone, There::Away(_) | There::Gone) => Do::Forget,

        (false, Here::Gone, There::Here(_)) => comes(),
        (false, Here::Gone, There::Away(_) | There::Gone) => Do::Nothing,
        (false, _, There::Here(_)) => Do::Meet,
        (false, _, There::Away(_) | There::Gone) if may.add => Do::GiveNew,
        (false, _, There::Away(_) | There::Gone) => Do::StaysHere,
    }
}

/// Where an entry is and what it is called, when both have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Nothing,
    /// Drive's entry goes where it is here.
    There,
    /// What is here goes where it is in Drive.
    Here,
    /// Both already have it at the same place under the same name.
    Agreed,
}

/// `equal` says whether both have it at the same place under the same name now. Where both moved it to different
/// places, Drive's stands: other people see that one, and nothing is lost by it.
pub fn shift(moved_here: bool, moved_there: bool, equal: bool, may: bool) -> Shift {
    match (moved_here, moved_there) {
        (false, false) => Shift::Nothing,
        _ if equal => Shift::Agreed,
        (true, false) if may => Shift::There,
        _ => Shift::Here,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: May = May {
        edit: true,
        trash: true,
        add: true,
        locked: false,
    };
    const NONE: May = May {
        edit: false,
        trash: false,
        add: false,
        locked: false,
    };
    const LOCKED: May = May {
        locked: true,
        ..ALL
    };

    /// Every combination: what the person may do everything with, what they may only read, and what is locked.
    #[test]
    fn every_combination_has_its_answer() {
        use Do::*;
        use Here::{Changed, Gone, Same, StandIn as Stands};
        let away = There::Away;
        let there = There::Here;
        let table = [
            // agreed, here, there, all rights, only reading, locked
            (true, Same, there(false), Nothing, Nothing, Nothing),
            (true, Same, there(true), Take, Take, Take),
            (true, Same, away(false), TrashHere, TrashHere, TrashHere),
            (true, Same, away(true), TrashHere, TrashHere, TrashHere),
            (true, Same, There::Gone, TrashHere, TrashHere, TrashHere),
            (true, Changed, there(false), Give, StepAside, WaitForLock),
            (true, Changed, there(true), Meet, Meet, Meet),
            (true, Changed, away(false), Give, StepAside, WaitForLock),
            (true, Changed, away(true), StepAside, StepAside, StepAside),
            (true, Changed, There::Gone, Release, Release, Release),
            (true, Gone, there(false), TrashThere, Take, Take),
            (true, Gone, there(true), Take, Take, Take),
            (true, Gone, away(false), Forget, Forget, Forget),
            (true, Gone, away(true), Forget, Forget, Forget),
            (true, Gone, There::Gone, Forget, Forget, Forget),
            // What both never agreed on is new on the side that has it.
            (false, Gone, there(true), Take, Take, Take),
            (false, Gone, there(false), Take, Take, Take),
            (false, Gone, away(true), Nothing, Nothing, Nothing),
            (false, Gone, away(false), Nothing, Nothing, Nothing),
            (false, Gone, There::Gone, Nothing, Nothing, Nothing),
            (false, Changed, there(true), Meet, Meet, Meet),
            (false, Changed, there(false), Meet, Meet, Meet),
            (false, Changed, away(true), GiveNew, StaysHere, GiveNew),
            (false, Changed, away(false), GiveNew, StaysHere, GiveNew),
            (false, Changed, There::Gone, GiveNew, StaysHere, GiveNew),
            (false, Same, there(true), Meet, Meet, Meet),
            (false, Same, there(false), Meet, Meet, Meet),
            (false, Same, away(true), GiveNew, StaysHere, GiveNew),
            (false, Same, away(false), GiveNew, StaysHere, GiveNew),
            (false, Same, There::Gone, GiveNew, StaysHere, GiveNew),
            // What only stands for a file. The person wants its bytes here.
            (true, Stands, there(false), Take, Take, Take),
            (true, Stands, there(true), Take, Take, Take),
            (true, Stands, away(false), Drop, Drop, Drop),
            (true, Stands, away(true), Drop, Drop, Drop),
            (true, Stands, There::Gone, Drop, Drop, Drop),
            (false, Stands, there(true), Meet, Meet, Meet),
            (false, Stands, there(false), Meet, Meet, Meet),
            (false, Stands, away(true), StaysHere, StaysHere, StaysHere),
            (false, Stands, away(false), StaysHere, StaysHere, StaysHere),
            (false, Stands, There::Gone, StaysHere, StaysHere, StaysHere),
        ];
        // Where the bytes are wanted only when they are opened, and where their space is to be free. Everything else is
        // as above.
        let other = [
            // agreed, here, there, what else is done above, as it is, free
            (true, Same, there(false), Nothing, Nothing, Free),
            (true, Gone, there(false), Take, StandIn, StandIn),
            (true, Gone, there(true), Take, StandIn, StandIn),
            (false, Gone, there(true), Take, StandIn, StandIn),
            (false, Gone, there(false), Take, StandIn, StandIn),
            (true, Stands, there(false), Take, Nothing, Nothing),
            (true, Stands, there(true), Take, StandIn, StandIn),
        ];
        // Two of whether they agreed, four states here and five there.
        assert_eq!(table.len(), 2 * 4 * 5);
        for (at, (agreed, here, there, all, reading, locked)) in table.into_iter().enumerate() {
            let twin = |row: &(bool, Here, There, Do, Do, Do)| {
                (row.0, row.1, row.2) == (agreed, here, there)
            };
            assert_eq!(table.iter().filter(|row| twin(row)).count(), 1, "row {at}");
            for (may, expected) in [(ALL, all), (NONE, reading), (LOCKED, locked)] {
                let done = |want| decide(agreed, here, there, may, want);
                assert_eq!(
                    done(Want::Bytes),
                    expected,
                    "{agreed} {here:?} {there:?} {may:?}"
                );
                let another = other
                    .iter()
                    .find(|row| (row.0, row.1, row.2, row.3) == (agreed, here, there, expected));
                let (as_it_is, space) = another.map_or((expected, expected), |row| (row.4, row.5));
                assert_eq!(
                    (done(Want::AsItIs), done(Want::Space)),
                    (as_it_is, space),
                    "{agreed} {here:?} {there:?} {may:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_that_changed_is_thrown_away() {
        for there in [
            There::Gone,
            There::Away(false),
            There::Away(true),
            There::Here(false),
            There::Here(true),
        ] {
            for rights in 0..16 {
                let bit = |at: u32| rights >> at & 1 == 1;
                let may = May {
                    edit: bit(0),
                    trash: bit(1),
                    add: bit(2),
                    locked: bit(3),
                };
                let wants = [Want::Bytes, Want::AsItIs, Want::Space];
                for (agreed, want) in wants
                    .iter()
                    .flat_map(|want| [(true, *want), (false, *want)])
                {
                    let done = decide(agreed, Here::Changed, there, may, want);
                    // `Take` would write over it, and trash would hide it.
                    assert!(
                        !matches!(
                            done,
                            Do::Take
                                | Do::TrashHere
                                | Do::Forget
                                | Do::StandIn
                                | Do::Free
                                | Do::Drop
                        ),
                        "{done:?}"
                    );
                    // What only stands for a file is no work of anybody's, and its bytes are in no hand here.
                    let stands = decide(agreed, Here::StandIn, there, may, want);
                    assert!(
                        !matches!(
                            stands,
                            Do::Give | Do::GiveNew | Do::StepAside | Do::Release | Do::Free
                        ),
                        "{stands:?}"
                    );
                    // Nor is the file in Drive removed because of it.
                    assert_ne!(stands, Do::TrashThere);
                    // Bytes in Drive that nobody here has seen are not written over.
                    if matches!(there, There::Here(true) | There::Away(true)) {
                        assert_ne!(done, Do::Give);
                    }
                    let gone = decide(agreed, Here::Gone, there, may, want);
                    if there != There::Here(false) {
                        assert_ne!(gone, Do::TrashThere);
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_follows_the_side_that_made_it() {
        for (here, there, equal, may, expected) in [
            (false, false, true, true, Shift::Nothing),
            (false, false, false, true, Shift::Nothing),
            (true, false, false, true, Shift::There),
            (true, false, false, false, Shift::Here),
            (false, true, false, true, Shift::Here),
            (false, true, false, false, Shift::Here),
            (true, true, true, true, Shift::Agreed),
            (true, true, true, false, Shift::Agreed),
            (true, true, false, true, Shift::Here),
            (true, true, false, false, Shift::Here),
            // Here it already has the name that Drive got: a start after a break in between.
            (false, true, true, true, Shift::Agreed),
            (true, false, true, true, Shift::Agreed),
        ] {
            assert_eq!(shift(here, there, equal, may), expected);
        }
    }
}
