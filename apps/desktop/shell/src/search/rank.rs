//! What comes first: how well a name fits what was typed, and how the lines of all kinds stand together.

use super::{
    line::{Face, Line},
    scope::Scope,
};
use ows_client::CallError;

/// How many lines a group has where everything is looked through, and how many of the best stand above them all.
pub const EACH: usize = 4;
const BEST: usize = 3;

/// How well a name fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// It is what was typed.
    Whole,
    /// It begins with it.
    Start,
    /// Every word that was typed begins one of its words.
    Words,
    /// Every word is somewhere in it.
    Within,
    /// It was found by something else, such as what it says inside.
    Elsewhere,
}

pub fn fit(name: &str, typed: &str) -> Fit {
    let (name, typed) = (name.trim().to_lowercase(), typed.trim().to_lowercase());
    if typed.is_empty() {
        return Fit::Elsewhere;
    }
    if name == typed {
        return Fit::Whole;
    }
    if name.starts_with(&typed) {
        return Fit::Start;
    }
    let begins_a_word = |word: &str| {
        name.match_indices(word).any(|(at, _)| {
            let before = name[..at].chars().next_back();
            before.is_none_or(|letter| !letter.is_alphanumeric())
        })
    };
    let mut words = typed.split_whitespace();
    if words.clone().all(begins_a_word) {
        Fit::Words
    } else if words.all(|word| name.contains(word)) {
        Fit::Within
    } else {
        Fit::Elsewhere
    }
}
/// The same for a line, by any of its names. What is only said about it counts for less than a name.
pub fn fit_of(line: &Line, typed: &str) -> Fit {
    let also = line.also.iter().map(|name| fit(name, typed));
    let about = line
        .about
        .iter()
        .map(|text| fit(text, typed).max(Fit::Words));
    also.chain(about).fold(fit(&line.title, typed), Fit::min)
}

/// The best first. Those that fit equally well stay as the workspace gave them.
pub fn arrange(lines: &mut [Line], typed: &str) {
    lines.sort_by_cached_key(|line| fit_of(line, typed));
}
/// Those of a list that fit what was typed, the best first. All of them where nothing was.
pub fn sift(lines: &[Line], typed: &str) -> Vec<Line> {
    if typed.trim().is_empty() {
        return lines.to_vec();
    }
    let fits = |line: &&Line| fit_of(line, typed) != Fit::Elsewhere;
    let mut found: Vec<_> = lines.iter().filter(fits).cloned().collect();
    arrange(&mut found, typed);
    for line in &mut found {
        tell_why(line, typed);
    }
    found
}
/// Says what a line was found by where neither its name nor its lead does: the person in a conversation.
fn tell_why(line: &mut Line, typed: &str) {
    let seen = [&line.title, &line.lead].map(|text| fit(text, typed));
    if line
        .also
        .iter()
        .any(|name| fit(name, typed) != Fit::Elsewhere)
        || seen.iter().any(|fit| *fit != Fit::Elsewhere)
    {
        return;
    }
    let by = line.about.iter();
    if let Some(by) = by.min_by_key(|text| fit(text, typed)).cloned() {
        let lead = std::mem::take(&mut line.lead).to_string();
        *line = line.clone().lead([lead, by]);
    }
}

/// Whether every word that was typed is somewhere in what a line says: then it is right for these words too, whatever it
/// was found for.
pub fn says(line: &Line, typed: &str) -> bool {
    let all = [&line.title, &line.lead, &line.snippet].map(|text| text.to_lowercase());
    let more = line.also.iter().chain(&line.about);
    let more: Vec<_> = more.map(|text| text.to_lowercase()).collect();
    let typed = typed.to_lowercase();
    let mut words = typed.split_whitespace();
    words.all(|word| all.iter().chain(&more).any(|text| text.contains(word)))
}

/// What stands together under one head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// What was searched for before.
    Words,
    /// Where the person was.
    Places,
    Best,
    Kind(Scope),
    /// Apps, settings and commands of the client.
    Own,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub of: Of,
    pub lines: Vec<Line>,
    /// Why there are none.
    pub problem: Option<CallError>,
}
impl Group {
    pub fn new(of: Of, lines: Vec<Line>) -> Self {
        Self {
            of,
            lines,
            problem: None,
        }
    }
}

/// What the workspace answered for one kind, or why it did not.
pub type Told<'a> = (Scope, Result<&'a [Line], &'a CallError>);

fn holds(groups: &[Group], line: &Line) -> bool {
    let mut lines = groups.iter().flat_map(|group| &group.lines);
    lines.any(|known| is_same(known, line))
}
/// Whether a line needs none beside it. The line of a person has the way to the conversation with them.
fn is_same(known: &Line, line: &Line) -> bool {
    let of_whom = |line: &Line| match &line.face {
        Face::Person(someone) => Some(someone.id.clone()),
        _ => None,
    };
    let is_way = known.reach.is_some() && line.reach.is_none();
    known.key == line.key || (is_way && of_whom(line).is_some_and(|id| of_whom(known) == Some(id)))
}

/// Everything that is known about what was typed: the names that fit best, whatever they are of, then each kind.
pub fn compose(typed: &str, own: &[Line], told: &[Told]) -> Vec<Group> {
    let named = told
        .iter()
        .filter(|(kind, _)| kind.is_named())
        .filter_map(|(_, lines)| lines.ok())
        .flatten();
    let mut best: Vec<_> = named
        .chain(own)
        .map(|line| (fit_of(line, typed), line))
        .filter(|(fit, _)| *fit <= Fit::Start)
        .collect();
    best.sort_by_key(|(fit, _)| *fit);
    let mut first: Vec<Line> = vec![];
    for (_, line) in best {
        if first.len() < BEST && !first.iter().any(|known| is_same(known, line)) {
            first.push(line.clone());
        }
    }
    let mut groups = vec![Group::new(Of::Best, first)];
    for (kind, answer) in told {
        append(&mut groups, *kind, *answer);
    }
    let rest = own.iter().filter(|line| !holds(&groups, line));
    groups.push(Group::new(Of::Own, rest.take(EACH).cloned().collect()));
    groups.retain(|group| !group.lines.is_empty() || group.problem.is_some());
    groups
}
/// One kind after those that are there already, which stay where they are.
pub fn append(groups: &mut Vec<Group>, kind: Scope, answer: Result<&[Line], &CallError>) {
    let group = match answer {
        Ok(lines) => {
            let new = lines.iter().filter(|line| !holds(groups, line));
            Group::new(Of::Kind(kind), new.take(EACH).cloned().collect())
        }
        Err(error) => Group {
            problem: Some(error.clone()),
            ..Group::new(Of::Kind(kind), vec![])
        },
    };
    if !group.lines.is_empty() || group.problem.is_some() {
        groups.push(group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::line::{Reach, Someone};
    use ows_ui::Route;

    fn line(key: &str, title: &str) -> Line {
        Line::at(key, Face::Star, title.to_owned(), Route::of([key]))
    }
    fn keys(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|line| line.key.as_str()).collect()
    }
    fn heads(groups: &[Group]) -> Vec<(Of, Vec<&str>)> {
        let told = groups.iter().map(|group| (group.of, keys(&group.lines)));
        told.collect()
    }

    #[test]
    fn a_name_fits_better_the_more_of_it_was_typed() {
        assert_eq!(fit("Grace Hopper", "grace hopper"), Fit::Whole);
        assert_eq!(fit("Grace Hopper", " Gra"), Fit::Start);
        assert_eq!(fit("Grace Hopper", "hop gra"), Fit::Words);
        assert_eq!(fit("Migration lead", "gra"), Fit::Within);
        assert_eq!(fit("Ari Feld", "gra"), Fit::Elsewhere);
        assert_eq!(fit("Anything", "  "), Fit::Elsewhere);
        // Chinese has no spaces between its words.
        assert_eq!(
            fit("\u{5b63}\u{5ea6}\u{9884}\u{7b97}", "\u{9884}\u{7b97}"),
            Fit::Within
        );
    }

    #[test]
    fn who_is_called_so_comes_before_who_does_something_like_it() {
        let ari = Line {
            about: vec!["Migration lead".into()],
            ..line("ari", "Ari Feld")
        };
        let mut found = vec![ari, line("grace", "Grace Hopper"), line("ingrad", "Ingrad")];
        arrange(&mut found, "gra");
        assert_eq!(keys(&found), ["grace", "ari", "ingrad"]);
    }

    #[test]
    fn a_name_in_another_language_is_a_name() {
        let calendar = Line {
            also: vec!["Calendar".into()],
            ..line("calendar", "\u{65e5}\u{5386}")
        };
        assert_eq!(fit_of(&calendar, "cal"), Fit::Start);
        let room = Line {
            about: vec!["Grace Hopper".into()],
            ..line("room", "Design")
        };
        assert_eq!(fit_of(&room, "grace"), Fit::Words);
    }

    #[test]
    fn a_room_found_by_a_person_in_it_says_so() {
        let room = |title: &str| {
            let line = line("room", title).lead(["Space".into()]);
            line.about(["Ari Feld".into(), "Grace Hopper".into()])
        };
        let told = |title: &str| sift(&[room(title)], "grace")[0].lead.clone();
        assert_eq!(told("Design"), "Space \u{b7} Grace Hopper");
        assert_eq!(told("Grace and Ari"), "Space");
    }

    #[test]
    fn a_person_stands_there_without_the_conversation_with_them() {
        let grace = |key: &str| Line {
            face: Face::Person(Someone {
                id: "grace".into(),
                ..Default::default()
            }),
            ..line(key, "Grace")
        };
        let people = [grace("person").reach(Reach::default())];
        let rooms = [grace("room"), line("team", "Grace and Ari")];
        let told: [Told; 2] = [(Scope::People, Ok(&people)), (Scope::Rooms, Ok(&rooms))];
        let groups = compose("grace", &[], &told);
        assert_eq!(heads(&groups), [(Of::Best, vec!["person", "team"])]);
        // Where the person was not found, the conversation is.
        let groups = compose("grace", &[], &told[1..]);
        assert_eq!(heads(&groups), [(Of::Best, vec!["room", "team"])]);
    }

    #[test]
    fn a_list_is_looked_through_here() {
        let all = [
            line("a", "Plan the launch"),
            line("b", "Launch"),
            line("c", "Hiring"),
        ];
        assert_eq!(keys(&sift(&all, "launch")), ["b", "a"]);
        assert_eq!(keys(&sift(&all, "")), ["a", "b", "c"]);
    }

    #[test]
    fn what_was_found_for_fewer_letters_may_still_be_right() {
        let found = line("a", "Budget 2026").lead(["Ada".into()]);
        assert!(says(&found, "budg") && says(&found, "ada budget"));
        assert!(!says(&found, "budgets"));
    }

    #[test]
    fn a_name_typed_whole_is_the_first_line() {
        let people = [
            line("gracia", "Grace Hopper-Lee"),
            line("grace", "Grace Hopper"),
        ];
        let rooms = [line("room", "Grace Hopper and friends")];
        let messages = [line("said", "Grace Hopper")];
        let told: [Told; 3] = [
            (Scope::People, Ok(&people)),
            (Scope::Rooms, Ok(&rooms)),
            (Scope::Messages, Ok(&messages)),
        ];
        let groups = compose("grace hopper", &[], &told);
        assert_eq!(
            heads(&groups),
            [
                (Of::Best, vec!["grace", "gracia", "room"]),
                (Of::Kind(Scope::Messages), vec!["said"]),
            ]
        );
    }

    #[test]
    fn a_kind_shows_its_first_and_what_failed_is_named() {
        let files: Vec<_> = (0..9)
            .map(|at| line(&format!("f{at}"), &format!("Q{at} plan")))
            .collect();
        let error = CallError::Offline;
        let own = [line("dark", "Planner")];
        let told: [Told; 2] = [(Scope::Files, Ok(&files)), (Scope::Mail, Err(&error))];
        let groups = compose("plan", &own, &told);
        assert_eq!(
            heads(&groups),
            [
                (Of::Best, vec!["dark"]),
                (Of::Kind(Scope::Files), vec!["f0", "f1", "f2", "f3"]),
                (Of::Kind(Scope::Mail), vec![]),
            ]
        );
        assert_eq!(groups[2].problem, Some(CallError::Offline));
    }

    #[test]
    fn what_comes_late_moves_nothing() {
        let files = [line("f", "Budget")];
        let mut groups = compose("budget", &[], &[(Scope::Files, Ok(&files))]);
        let before = groups.clone();
        let people = [line("p", "Budget Bill"), line("f", "Budget")];
        append(&mut groups, Scope::People, Ok(&people));
        assert_eq!(groups[..before.len()], before[..]);
        assert_eq!(keys(&groups.last().unwrap().lines), ["p"]);
        // Nothing at all is not a head without lines.
        append(&mut groups, Scope::Mail, Ok(&[]));
        assert_eq!(groups.len(), before.len() + 1);
    }
}
