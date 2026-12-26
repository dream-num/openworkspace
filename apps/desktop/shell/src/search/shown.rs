//! What is shown: what was found put together in groups, and the groups laid out as the rows of the list.

use super::{
    Search,
    line::{Act, Face, Line},
    rank::{self, Group, Of},
    recent,
    scope::Scope,
};
use gpui::{App, Context};
use ows_ui::{Route, When, Words, Workspace};

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Nothing answers: what is here is what this computer knows.
    Offline,
    /// The head of a group.
    Head(usize),
    Line(usize, usize),
    /// What could not be looked through, under its head.
    Problem(usize),
    Waiting,
    Apps,
    /// What the scope needs before it finds anything, by its text id.
    Hint(&'static str),
    Nothing,
    /// The next lines are being read, or could not be.
    Further,
}

impl Search {
    pub(super) fn add(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.scope != Scope::All {
            return self.arrange(cx);
        }
        let of = Of::Kind(scope);
        let known = self.shown.iter().position(|group| group.of == of);
        if let Some(lines) = self.lines_of(scope, cx) {
            match known {
                // One that failed and was asked again has its place.
                Some(at) if self.shown[at].problem.is_some() => {
                    let mut own = vec![];
                    rank::append(&mut own, scope, lines.as_deref());
                    self.shown.splice(at..=at, own);
                }
                Some(_) => {}
                None => rank::append(&mut self.shown, scope, lines.as_deref()),
            }
        }
        self.lay(cx);
    }

    /// Puts together what is known for what is typed.
    pub(super) fn arrange(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        let kept = std::mem::take(&mut self.shown);
        self.shown = if self.scope != Scope::All {
            self.arrange_one(&typed, kept, cx)
        } else if typed.is_empty() {
            let at = Workspace::at(cx);
            let places = recent::places(&self.recent, &self.known, at.as_ref(), cx.clock());
            let groups = [(Of::Words, self.recent.lines()), (Of::Places, places)];
            let groups = groups.into_iter().filter(|(_, lines)| !lines.is_empty());
            groups.map(|(of, lines)| Group::new(of, lines)).collect()
        } else {
            self.arrange_all(&typed, kept, cx)
        };
        self.lay(cx);
    }
    pub(super) fn arrange_one(&self, typed: &str, mut kept: Vec<Group>, cx: &App) -> Vec<Group> {
        let of = Of::Kind(self.scope);
        if self.wanted(cx).is_empty() {
            return vec![Group::new(Of::Words, self.recent.lines())];
        }
        match self.lines_of(self.scope, cx) {
            Some(Ok(lines)) => vec![Group::new(of, lines)],
            Some(Err(error)) => vec![Group {
                problem: Some(error),
                ..Group::new(of, vec![])
            }],
            None => {
                kept.retain(|group| group.of == of);
                still_right(&mut kept, typed);
                kept
            }
        }
    }
    pub(super) fn arrange_all(&self, typed: &str, mut kept: Vec<Group>, cx: &App) -> Vec<Group> {
        let own = self.own.iter().filter(|line| {
            let fit = rank::fit_of(line, typed);
            fit <= rank::Fit::Words
        });
        let mut own: Vec<_> = own.cloned().collect();
        rank::arrange(&mut own, typed);
        let wanted = self.wanted(cx);
        let told: Vec<_> = if self.settled {
            let told = wanted.iter().copied();
            told.filter_map(|scope| Some((scope, self.lines_of(scope, cx)?)))
                .collect()
        } else {
            // What is known here is there at once.
            let opened = self.known.opened().into_iter().map(|(doc, at)| {
                let line = doc.line(&self.known);
                line.when(cx.short(at))
            });
            let mut lines = rank::sift(&opened.collect::<Vec<_>>(), typed);
            lines.retain(|line| rank::fit_of(line, typed) <= rank::Fit::Words);
            let rooms = self.lines_of(Scope::Rooms, cx);
            let rooms = rooms.filter(|_| wanted.contains(&Scope::Rooms));
            let rooms = rooms.map(|rooms| (Scope::Rooms, rooms));
            let files = wanted.contains(&Scope::Files) && !lines.is_empty();
            let files = files.then_some((Scope::Files, Ok(lines)));
            rooms.into_iter().chain(files).collect()
        };
        let told: Vec<_> = told
            .iter()
            .map(|(scope, lines)| (*scope, lines.as_deref()))
            .collect();
        let mut groups = rank::compose(typed, &own, &told);
        if !self.settled {
            still_right(&mut kept, typed);
            kept.retain(|group| matches!(group.of, Of::Kind(_)));
            for group in kept {
                if let Of::Kind(scope) = group.of
                    && !groups.iter().any(|known| known.of == group.of)
                {
                    rank::append(&mut groups, scope, Ok(&group.lines));
                }
            }
        }
        if let Some(ask) = self.ask_line(typed, cx) {
            match groups.first_mut().filter(|group| group.of == Of::Best) {
                Some(best) => best.lines.push(ask),
                None => groups.insert(0, Group::new(Of::Best, vec![ask])),
            }
        }
        groups
    }
    /// The way to the person's agent with what was typed. It cannot be reached without the workspace.
    pub(super) fn ask_line(&self, typed: &str, cx: &App) -> Option<Line> {
        let name = self.agent.as_ref().filter(|_| !self.is_offline(cx))?;
        let title = cx.text_with(
            "shell.find.ask",
            &[("name", name.as_ref().into()), ("words", typed.into())],
        );
        // The words are put in the field there. The person sends them.
        let route = Route::of(["copilot"])
            .with("new", "1")
            .with("prompt", typed);
        let act = Act::Ask(route);
        Some(Line::new("ask", Face::Star, title, act))
    }

    /// Lays the groups out as rows, and leaves the ones that stay where they are.
    pub(super) fn lay(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let signs = |rows: &[Row], groups: &[Group]| -> Vec<String> {
            rows.iter().map(|row| sign(row, groups)).collect()
        };
        let new = signs(&rows, &self.shown);
        let same = self.signs.iter().zip(&new).take_while(|(a, b)| a == b);
        let same = same.count();
        self.list.splice(same..self.signs.len(), new.len() - same);
        (self.rows, self.signs) = (rows, new);
        let is_there = |key: &String| self.lines().any(|(_, line)| line.key == *key);
        if !self.moved || !self.chosen.as_ref().is_some_and(is_there) {
            // The agent is asked where that was chosen, and not because nothing else was found yet.
            let first = self.lines().map(|(_, line)| line);
            let first = first.clone().find(|line| !line.is_ask()).or(first.last());
            self.chosen = first.map(|line| line.key.clone());
            self.way = None;
        }
        cx.notify();
    }
    pub(super) fn rows(&self, cx: &App) -> Vec<Row> {
        let typed = self.typed(cx);
        let waiting = self.is_waiting(cx);
        let mut rows = vec![];
        let offline = self.is_offline(cx);
        if offline {
            rows.push(Row::Offline);
        }
        if let Some(lacks) = self.lacks(cx) {
            rows.push(Row::Hint(lacks));
            return rows;
        }
        if self.scope != Scope::All && self.wanted(cx).is_empty() {
            rows.push(Row::Hint(match self.scope {
                Scope::Messages => "shell.find.hint.messages",
                Scope::Mail => "shell.find.hint.mail",
                _ => "shell.find.hint.contents",
            }));
        }
        let mut lines = 0;
        for (at, group) in self.shown.iter().enumerate() {
            // Without the workspace every kind says the same, which is said once.
            if offline && group.problem.is_some() {
                continue;
            }
            // One kind alone needs no head: the scope says what it is.
            let alone = matches!(group.of, Of::Kind(_)) && self.scope != Scope::All;
            if !alone && !group.lines.iter().all(Line::is_ask) || group.problem.is_some() {
                rows.push(Row::Head(at));
            }
            rows.extend((0..group.lines.len()).map(|line| Row::Line(at, line)));
            if group.problem.is_some() {
                rows.push(Row::Problem(at));
            }
            lines += group.lines.iter().filter(|line| !line.is_ask()).count();
        }
        if self.scope == Scope::All && typed.is_empty() {
            rows.push(Row::Apps);
            return rows;
        }
        let failed = self.shown.iter().any(|group| group.problem.is_some());
        if waiting {
            // As many as fill the place of what is on its way.
            let missing = if lines == 0 { 6 } else { 1 };
            rows.extend(std::iter::repeat_n(Row::Waiting, missing));
        } else if lines == 0 && (!failed || offline) && !self.wanted(cx).is_empty() {
            rows.push(Row::Nothing);
        } else if self.more || self.stuck.is_some() {
            rows.push(Row::Further);
        }
        rows
    }
    /// What is missing before anything can be found here, by its text id.
    pub(super) fn lacks(&self, cx: &App) -> Option<&'static str> {
        if self.scope == Scope::All {
            return None;
        }
        let answer = self.answers.get(&self.asked(self.scope, cx));
        answer?.ready()?.lacks
    }

    /// The lines that can be chosen, with their rows.
    pub(super) fn lines(&self) -> impl Iterator<Item = (usize, &Line)> + Clone {
        let rows = self.rows.iter().enumerate();
        rows.filter_map(|(at, row)| match row {
            Row::Line(group, line) => Some((at, self.shown.get(*group)?.lines.get(*line)?)),
            _ => None,
        })
    }
    pub(super) fn line(&self) -> Option<&Line> {
        let chosen = self.chosen.as_ref()?;
        let mut lines = self.lines().map(|(_, line)| line);
        lines.find(|line| line.key == *chosen)
    }
}

/// Of what was found for other words, leaves what these are in as well.
fn still_right(groups: &mut Vec<Group>, typed: &str) {
    for group in groups.iter_mut() {
        group.problem = None;
        group.lines.retain(|line| rank::says(line, typed));
    }
    groups.retain(|group| !group.lines.is_empty());
}

/// What tells a row from another one. A row that is taller for what it says is another one too.
fn sign(row: &Row, groups: &[Group]) -> String {
    match row {
        Row::Line(group, line) => {
            let line = &groups[*group].lines[*line];
            format!("{} {}", line.key, line.snippet.is_empty())
        }
        Row::Head(group) => format!("head {:?}", groups[*group].of),
        Row::Problem(group) => format!("problem {:?}", groups[*group].of),
        row => format!("{row:?}"),
    }
}
