//! What the engine says, in the person's words.

use gpui::{App, SharedString};
use ows_sync::{
    folder::Unfit,
    known::What,
    report::{Answer, Keep, Question, State, Status, Weight, Why},
};
use ows_ui::{When, Words, when::size};

pub fn why(why: &Why, cx: &App) -> SharedString {
    let problem = |id: &str, problem: &str| cx.text_with(id, &[("problem", problem.into())]);
    cx.text(match why {
        Why::Protected => "drive.sync.why.protected",
        Why::NoCopies => "drive.sync.why.noCopies",
        Why::TemporaryName => "drive.sync.why.temporaryName",
        Why::NotThereYet => "drive.sync.why.notThereYet",
        Why::Ignored => "drive.sync.why.ignored",
        Why::LeftOut => "drive.sync.why.leftOut",
        Why::OutsidePlaces => "drive.sync.why.outsidePlaces",
        Why::NoRightToAdd => "drive.sync.why.noRightToAdd",
        Why::NoFile => "drive.sync.why.noFile",
        Why::CopyOfLink => "drive.sync.why.copyOfLink",
        Why::CopyOfStandIn => "drive.sync.why.copyOfStandIn",
        Why::Renamed => "drive.sync.why.renamed",
        Why::NoName => "drive.sync.why.noName",
        Why::TooLarge(None) => "drive.sync.why.tooLarge.unknown",
        Why::TooLarge(Some(most)) => {
            let most = size(*most as i64);
            return cx.text_with("drive.sync.why.tooLarge", &[("size", most.into())]);
        }
        Why::PlaceGone => "drive.sync.why.placeGone",
        Why::ChangedAndProtected => "drive.sync.why.changedAndProtected",
        Why::Locked => "drive.sync.why.locked",
        Why::InUse => "drive.sync.why.inUse",
        Why::Interrupted => "drive.sync.why.interrupted",
        Why::StorageFull => "drive.sync.why.storageFull",
        Why::DiskFull => "drive.sync.why.diskFull",
        Why::Denied => "drive.sync.why.denied",
        Why::NameTaken => "drive.sync.why.nameTaken",
        Why::TooLong => "drive.sync.why.tooLong",
        Why::Refused(said) => return problem("drive.sync.why.refused", said),
        Why::System(said) => return problem("drive.sync.why.system", said),
    })
}

pub fn what(what: What, cx: &App) -> SharedString {
    cx.text(match what {
        What::Conflict => "drive.sync.happened.conflict",
        What::CopyOfReadOnly => "drive.sync.happened.copyOfReadOnly",
        What::Replaced => "drive.sync.happened.replaced",
        What::TrashedHere => "drive.sync.happened.trashedHere",
        What::TrashedThere => "drive.sync.happened.trashedThere",
        What::RemovedProtected => "drive.sync.happened.removedProtected",
        What::Recovered => "drive.sync.happened.recovered",
        What::PutBack => "drive.sync.happened.putBack",
        What::PlaceGone => "drive.sync.happened.placeGone",
    })
}

/// What came of an answer to a conflict.
pub fn resolved(keep: Keep, cx: &App) -> SharedString {
    cx.text(match keep {
        Keep::Mine => "drive.sync.conflict.mine.done",
        Keep::Theirs => "drive.sync.conflict.theirs.done",
        Keep::Both => "drive.sync.conflict.both.done",
    })
}

/// Why a folder cannot be the synced one.
pub fn unfit(unfit: &Unfit, cx: &App) -> SharedString {
    match unfit {
        Unfit::NotEmpty => cx.text("drive.sync.begin.notEmpty"),
        Unfit::InCloud(program) => cx.text_with(
            "drive.sync.begin.inCloud",
            &[("program", (*program).into())],
        ),
        Unfit::Here(error) => cx.text_with(
            "drive.sync.begin.failed",
            &[("problem", error.to_string().into())],
        ),
        Unfit::Store(error) => cx.text_with(
            "drive.sync.begin.store",
            &[("problem", error.to_string().into())],
        ),
    }
}

/// An icon, how things stand, and what that means where it is not plain.
pub fn stands(status: &Status, cx: &App) -> (&'static str, SharedString, Option<SharedString>) {
    let said = |icon, id: &str| {
        let lead = cx.language().text_if(&format!("{id}.lead"));
        (icon, cx.text(id), lead)
    };
    match &status.state {
        State::Looking => said("refresh", "drive.sync.state.looking"),
        State::Working => {
            let left = [("count", status.waiting.into())];
            (
                "refresh",
                cx.text_with("drive.sync.state.working", &left),
                None,
            )
        }
        State::Even => {
            let not = status.troubles.iter();
            let not = not.filter(|trouble| trouble.why.weight() != Weight::Told);
            match not.count() {
                0 => said("cloud_done", "drive.sync.state.even"),
                not => {
                    let text = cx.text_with("drive.sync.state.even.but", &[("count", not.into())]);
                    ("warning", text, None)
                }
            }
        }
        State::Paused => match status.paused_until {
            None => said("pause", "drive.sync.state.paused"),
            Some(until) => {
                let given = [("time", cx.clock().short(until).into())];
                let lead = cx.text_with("drive.sync.state.paused.until", &given);
                ("pause", cx.text("drive.sync.state.paused"), Some(lead))
            }
        },
        State::Offline => said("cloud_off", "drive.sync.state.offline"),
        State::SignedOut => said("lock", "drive.sync.state.signedOut"),
        State::Asking(_) => said("help", "drive.sync.state.asking"),
        State::Stuck(problem) => {
            let problem = SharedString::from(problem.clone());
            ("error", cx.text("drive.sync.state.stuck"), Some(problem))
        }
        State::Broken => said("error", "drive.sync.state.stuck"),
    }
}

/// What the engine asks: a title, what it means, some of the files, how many more, and the answers with their words.
pub struct Asked<'a> {
    pub title: SharedString,
    pub lead: SharedString,
    pub some: &'a [String],
    pub more: usize,
    pub answers: Vec<(Answer, SharedString)>,
}

pub fn asked<'a>(question: &'a Question, cx: &App) -> Asked<'a> {
    let many = |id: &str, files: &usize, some: &'a [String], answers: [(Answer, &str); 2]| Asked {
        title: cx.text_with(id, &[("count", (*files).into())]),
        lead: cx.text(&format!("{id}.lead")),
        some,
        more: files.saturating_sub(some.len()),
        answers: answers.map(|(answer, id)| (answer, cx.text(id))).into(),
    };
    match question {
        Question::ManyGoneHere { files, some } => many(
            "drive.sync.question.goneHere",
            files,
            some,
            [
                (Answer::Back, "drive.sync.answer.bringBack"),
                (Answer::Go, "drive.sync.answer.toTrash"),
            ],
        ),
        Question::LinkHere { path, files } => {
            let given = [("name", path.into()), ("count", (*files).into())];
            Asked {
                title: cx.text_with("drive.sync.question.linkHere", &given),
                lead: cx.text_with("drive.sync.question.linkHere.lead", &given),
                some: &[],
                more: 0,
                answers: vec![
                    (Answer::Back, cx.text("drive.sync.answer.bringBack")),
                    (Answer::Go, cx.text("drive.sync.answer.toTrash")),
                ],
            }
        }
        Question::ManyGoneThere { files, some } => many(
            "drive.sync.question.goneThere",
            files,
            some,
            [
                (Answer::Back, "drive.sync.answer.keep"),
                (Answer::Go, "drive.sync.answer.toTrashHere"),
            ],
        ),
        Question::PlaceGoneHere { name, .. } => Asked {
            title: cx.text_with("drive.sync.question.placeGone", &[("name", name.into())]),
            lead: cx.text("drive.sync.question.placeGone.lead"),
            some: &[],
            more: 0,
            answers: vec![
                (Answer::Back, cx.text("drive.sync.answer.bringOneBack")),
                (Answer::Go, cx.text("drive.sync.answer.stopKeeping")),
            ],
        },
        Question::FolderGone => Asked {
            title: cx.text("drive.sync.question.folderGone"),
            lead: cx.text("drive.sync.question.folderGone.lead"),
            some: &[],
            more: 0,
            answers: vec![(Answer::Back, cx.text("drive.sync.answer.anew"))],
        },
    }
}
