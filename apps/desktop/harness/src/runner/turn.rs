//! One turn: claimed from the workspace, done by the program, and told piece by piece until its last word.

use super::{Checked, Line, News, Shared, THREADS, Thread, Why};
use crate::{
    Choice, End, Event, Problem, Program, Reason, Run, Task, Tool, folder_fits, start,
    work::{
        DETAIL, ERROR, MESSAGES, Numbered, PIECE, Said, TITLE, Told, Trouble, Unheard, WAIT, WHOLE,
        Work, WorkAnswer, WorkAsk, cut, pieces,
    },
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

/// Bytes of one exchange. The workspace takes more, but not much.
const BYTES: usize = 1_500_000;
/// Bytes of what a tool is given.
const INPUT: usize = 1_000_000;

// Compare the entire ordered set. The workspace still authorizes and supplies the
// current bytes on every turn, including for a cold start after a failed resume.
fn image_set(work: &Work) -> Option<u64> {
    if work.images.is_empty() {
        return None;
    }
    let mut hash = DefaultHasher::new();
    for image in &work.images {
        image.mime_type.hash(&mut hash);
        image.data.hash(&mut hash);
    }
    Some(hash.finish())
}

// Keep the window tied to the same conversation and reader. The request,
// quotes, excerpts and any private question always travel with the new turn.
fn surroundings(material: &str) -> Option<u64> {
    let data: serde_json::Value = serde_json::from_str(material).ok()?;
    let messages = data.get("around")?.as_array()?;
    if messages.is_empty() {
        return None;
    }
    let mut hash = DefaultHasher::new();
    data.get("place")?.hash(&mut hash);
    data.get("more")?.hash(&mut hash);
    messages.hash(&mut hash);
    Some(hash.finish())
}

impl Shared {
    /// The program of a line, once it was looked at, and as the file it is now.
    fn program(self: &Arc<Self>, line: &Arc<Line>) -> Option<Program> {
        if line.looked.count() == 0 {
            line.looked.wait(0, Duration::from_secs(60));
        }
        let program = line.program.lock().unwrap().clone();
        if program.as_ref().is_some_and(|program| !program.stands()) {
            self.look(std::slice::from_ref(line));
            return line.program.lock().unwrap().clone();
        }
        program
    }

    /// One turn, from its claim to its last word.
    pub(super) fn turn(self: &Arc<Self>, line: &Arc<Line>, task: &str) {
        let claim = WorkAsk {
            id: line.id.clone(),
            key: line.key(),
            task: task.to_owned(),
            ..WorkAsk::default()
        };
        // One that was not reached is named again with the next word that the computer is there.
        let answer = match self.around.desk.work(&claim) {
            Ok(answer) => answer,
            Err(Unheard::Refused | Unheard::Gone) => return self.forget(line),
            Err(_) => return,
        };
        let (Some(work), false) = (&answer.work, answer.over) else {
            return;
        };
        let work = work.clone();
        let (tell, told) = mpsc::channel();
        let held = Arc::new(Held {
            shared: self.clone(),
            line: line.clone(),
            task: task.to_owned(),
            attempt: work.attempt.clone(),
            after: Mutex::new(0),
            contact: Mutex::new(Instant::now()),
            over: AtomicBool::new(false),
            tell,
        });
        held.take(answer);
        let listens = held.clone();
        std::thread::spawn(move || listens.listen());
        let mut talk = Conversation {
            held: held.clone(),
            told,
            out: Outbox::default(),
            names: Names::default(),
            asked: HashSet::new(),
            said: false,
        };
        self.answer(line, &work, &mut talk);
        held.over.store(true, Ordering::Release);
    }

    /// Has the program do it, and tells how it ended.
    fn answer(self: &Arc<Self>, line: &Arc<Line>, work: &Work, talk: &mut Conversation) {
        let mut program = self.program(line);
        // What was found of the other way says nothing of this one, and whether it can be held is known before it is.
        let is_known = |checked: &Checked| {
            checked.terminal == work.terminal
                && (work.terminal || checked.trouble != Some(Trouble::Failed))
        };
        if program.is_some() && !line.kept().checked.as_ref().is_some_and(is_known) {
            *line.terminal.lock().unwrap() = Some(work.terminal);
            self.look(std::slice::from_ref(line));
            program = line.program.lock().unwrap().clone();
        }
        let kept = line.kept().clone();
        let checked = kept.checked.clone().unwrap_or_default();
        let (Some(program), true) = (program, checked.trouble != Some(Trouble::Missing)) else {
            return talk.fail(self.words(line, Why::Problem(Problem::Missing)));
        };
        if !work.terminal && !is_known(&checked) && kept.folder.as_deref().is_none_or(folder_fits) {
            return talk.fail(self.words(line, Why::Problem(Problem::Loose)));
        }
        let changes = work.changes && checked.change && kept.folder.is_some();
        let outside = work.outside && checked.outside;
        let terminal = work.terminal;
        // Only a conversation has a next turn.
        let place = work
            .session
            .as_ref()
            .zip(work.run.as_ref())
            .filter(|_| work.purpose == "conversation");
        let images = image_set(work);
        let surroundings = work.material.as_deref().and_then(surroundings);
        let mut repeated_images = false;
        let mut repeated_surroundings = false;
        let mut thread = place.and_then(|(session, _)| {
            let known = kept
                .threads
                .iter()
                .find(|known| known.session == *session)?;
            let same = known.terminal == terminal
                && (terminal || known.changes == changes && known.outside == outside);
            let goes_on = work.previous.as_ref() == Some(&known.run) && same;
            repeated_images = images.is_some() && images == known.images;
            repeated_surroundings = surroundings.is_some() && surroundings == known.surroundings;
            goes_on.then(|| known.thread.clone())
        });
        loop {
            let task = Task {
                own: super::own(&self.around.place, &line.id),
                folder: kept.folder.clone(),
                instructions: work.instructions.clone(),
                prompt: work.prompt.clone(),
                material: work.material.clone(),
                // Adapters include history only on a cold start. A resume can
                // fail inside the adapter, after the task has been prepared.
                history: work
                    .history
                    .iter()
                    .map(|turn| (turn.prompt.clone(), turn.answer.clone()))
                    .collect(),
                repeated_images: repeated_images && thread.is_some(),
                repeated_surroundings: repeated_surroundings && thread.is_some(),
                images: work
                    .images
                    .iter()
                    .map(|image| (image.mime_type.clone(), image.data.clone()))
                    .collect(),
                choice: Choice {
                    model: work.choice.model.clone(),
                    effort: work.choice.effort.clone(),
                    speed: work.choice.speed.clone(),
                },
                terminal,
                changes,
                commands: changes && checked.command,
                outside,
                thread: thread.clone(),
                keep: place.is_some(),
                tools: work.tools.iter().cloned().map(Tool::from).collect(),
            };
            let limits = self.around.limits;
            let limits = if terminal {
                limits.in_terminal()
            } else {
                limits
            };
            let run = match start(&program, task, limits) {
                Ok(run) => run,
                Err(problem) => {
                    if problem == Problem::Missing {
                        self.turned(line, Some(Trouble::Missing));
                    }
                    return talk.fail(self.words(line, Why::Problem(problem)));
                }
            };
            let Some((end, began)) = talk.follow(run) else {
                // Nobody waits for it any more, or this client closes.
                if self.leaves() {
                    talk.fail(self.words(line, Why::Leaves));
                }
                return;
            };
            // It lost the conversation, so it hears once more what was said.
            if end == End::Failed(Reason::Forgot) && thread.take().is_some() {
                continue;
            }
            match &end {
                End::Done(_) => self.turned(line, None),
                End::Failed(Reason::SignedOut) => self.turned(line, Some(Trouble::SignedOut)),
                End::Failed(Reason::Unfit) => self.turned(line, Some(Trouble::Failed)),
                _ => {}
            }
            if let Some((session, run)) = place {
                let thread = began.filter(|_| matches!(end, End::Done(_)));
                self.remember(
                    line,
                    Thread {
                        session: session.clone(),
                        run: run.clone(),
                        thread: thread.unwrap_or_default(),
                        images,
                        surroundings,
                        changes,
                        outside,
                        terminal,
                    },
                );
            }
            return match end {
                End::Done(answer) => {
                    // What was said is the answer already.
                    let answer = (!talk.said && !answer.is_empty()).then(|| cut(&answer, WHOLE));
                    talk.end("done", answer, None);
                }
                End::Cancelled => talk.end("cancelled", None, None),
                End::Failed(reason) => talk.fail(self.words(line, Why::Reason(reason))),
            };
        }
    }

    fn words(&self, line: &Line, why: Why) -> String {
        cut(&(self.around.words)(line.kind, &why), ERROR)
    }

    /// Keeps the thread of a conversation, or forgets it where the turn left none: the next one begins with what was
    /// said.
    fn remember(&self, line: &Line, thread: Thread) {
        let mut kept = line.kept();
        kept.threads.retain(|known| known.session != thread.session);
        if !thread.thread.is_empty() {
            kept.threads.push(thread);
        }
        let more = kept.threads.len().saturating_sub(THREADS);
        kept.threads.drain(..more);
        let news = kept.clone();
        drop(kept);
        self.tell(News::Kept(news));
    }
}

/// A turn that this computer claimed. Two calls may be on their way at once: one waits for what the workspace has to
/// say, and one tells what the program did.
struct Held {
    shared: Arc<Shared>,
    line: Arc<Line>,
    task: String,
    attempt: String,
    /// The last message of the workspace that was taken.
    after: Mutex<u64>,
    contact: Mutex<Instant>,
    /// The turn ended, or is no longer this computer's.
    over: AtomicBool,
    tell: Sender<Told>,
}

impl Held {
    fn is_over(&self) -> bool {
        self.over.load(Ordering::Acquire) || self.line.over.load(Ordering::Acquire)
    }

    fn exchange(&self, said: &[Numbered<Said>], wait: Option<u64>) -> Result<bool, Unheard> {
        let ask = WorkAsk {
            id: self.line.id.clone(),
            key: self.line.key(),
            task: self.task.clone(),
            attempt: Some(self.attempt.clone()),
            after: Some(*self.after.lock().unwrap()),
            said: said.to_vec(),
            wait,
        };
        let answer = self.shared.around.desk.work(&ask)?;
        Ok(self.take(answer))
    }

    /// Passes on what is new. Answers whether anything was.
    fn take(&self, answer: WorkAnswer) -> bool {
        *self.contact.lock().unwrap() = Instant::now();
        let mut after = self.after.lock().unwrap();
        let before = *after;
        for Numbered { seq, message } in answer.told {
            if seq > *after {
                *after = seq;
                let _ = self.tell.send(message);
            }
        }
        if answer.over {
            self.over.store(true, Ordering::Release);
        }
        *after > before
    }

    /// Waits for the workspace, until the turn is over.
    fn listen(&self) {
        while !self.is_over() && !self.shared.leaves() {
            let began = Instant::now();
            match self.exchange(&[], Some(WAIT)) {
                Ok(true) => {}
                // It waits by itself. One that does not is not asked all the time.
                Ok(false) if began.elapsed() < Duration::from_millis(200) => {
                    std::thread::sleep(Duration::from_millis(200));
                }
                Ok(false) => {}
                Err(Unheard::Offline) => std::thread::sleep(Duration::from_secs(2)),
                Err(_) => self.over.store(true, Ordering::Release),
            }
        }
    }
}

/// What goes on between the program and the workspace in one turn.
struct Conversation {
    held: Arc<Held>,
    told: Receiver<Told>,
    out: Outbox,
    names: Names,
    /// The steps that the program asked about.
    asked: HashSet<String>,
    /// Whether the program said anything that is an answer.
    said: bool,
}

impl Conversation {
    /// Until the program ended: how, and the thread it began or went on with. Nothing when nobody waits for it.
    fn follow(&mut self, run: Run) -> Option<(End, Option<String>)> {
        let pace = self.held.shared.around.pace;
        let mut thread = None;
        loop {
            let mut wait = Duration::from_millis(40);
            while let Some(event) = run.next(wait) {
                match event {
                    Event::Done(end) => return Some((end, thread)),
                    Event::Thread(begun) => thread = Some(begun),
                    event => self.happened(event, &run),
                }
                if self.out.is_full() {
                    break;
                }
                wait = Duration::ZERO;
            }
            while let Ok(told) = self.told.try_recv() {
                self.pass(told, &run);
            }
            let silent = self.held.contact.lock().unwrap().elapsed();
            if self.held.is_over() || self.held.shared.leaves() || silent > pace.lost {
                return None;
            }
            if self.out.is_due(pace.gather) {
                self.send();
            }
        }
    }

    fn happened(&mut self, event: Event, run: &Run) {
        let title = |title: String| match title.trim() {
            "" => "…".to_owned(),
            title => cut(title, TITLE),
        };
        let said = match event {
            Event::Text { message, delta } => {
                self.said = true;
                let message = self.names.of('m', &message);
                Said::Text { message, delta }
            }
            Event::Said { message, text } => {
                self.said |= !text.trim().is_empty();
                let message = self.names.of('m', &message);
                let text = cut(&text, WHOLE);
                Said::Said { message, text }
            }
            Event::Step {
                id,
                act,
                title: said,
                ended,
                detail: more,
            } => Said::Step {
                id: self.names.of('s', &id),
                kind: act,
                title: title(said),
                ended: ended.map(|well| if well { "done" } else { "failed" }),
                detail: more.map(|more| cut(&more, DETAIL)),
            },
            Event::Ask {
                id,
                act,
                title: said,
                detail: more,
                outside,
            } => {
                let title = title(said);
                // A program may ask more than once about one step. A yes is for the question that was read.
                if !self.asked.insert(id.clone()) {
                    self.out.push(Said::Step {
                        id: self.names.of('s', &id),
                        kind: act,
                        title: title.clone(),
                        ended: Some("done"),
                        detail: None,
                    });
                    self.names.forget('s', &id);
                }
                Said::Ask {
                    id: self.names.of('s', &id),
                    kind: act,
                    title,
                    detail: more.map(|more| self.whole(more)),
                    outside,
                }
            }
            Event::Call { id, tool, input } => {
                if input.to_string().len() > INPUT {
                    let text = "This is more than the workspace takes at once. Do it in parts.";
                    return run.result(&id, text.into(), true);
                }
                let id = self.names.of('c', &id);
                Said::Call { id, tool, input }
            }
            Event::Thread(_) | Event::Done(_) => return,
        };
        self.out.push(said);
    }

    /// What a person says yes or no to. Where it is longer than the workspace takes, it begins with how much of it is
    /// missing: nobody is to allow a part and believe that it is all.
    fn whole(&self, detail: String) -> String {
        let length = |text: &str| text.encode_utf16().count();
        if length(&detail) <= DETAIL {
            return detail;
        }
        let Held { shared, line, .. } = &*self.held;
        let says = |missing| shared.words(line, Why::Cut(missing)) + "\n\n";
        let room = DETAIL - length(&says(detail.chars().count())) - 1;
        let [first, rest] = pieces(&detail, room);
        format!("{}{first}\u{2026}", says(rest.chars().count()))
    }

    fn pass(&mut self, told: Told, run: &Run) {
        match told {
            Told::Result { id, text, is_error } => {
                if let Some(id) = self.names.theirs(&id) {
                    run.result(id, text, is_error);
                }
            }
            Told::Answer { id, allow } => {
                if let Some(id) = self.names.theirs(&id) {
                    run.answer(id, allow);
                }
            }
            Told::Steer { text } => run.steer(text),
            Told::Other => {}
        }
    }

    /// Tells what is gathered. What did not arrive is told again as it was, so that nothing comes twice.
    fn send(&mut self) {
        let batch = self.out.batch();
        if batch.is_empty() {
            return;
        }
        match self.held.exchange(batch, None) {
            Ok(_) => self.out.arrived(),
            Err(Unheard::Offline) => self.out.later(),
            Err(Unheard::Wrong) => {
                // The workspace does not take it, so it would not take the rest. Its last word is said once.
                let last = self.out.sending.last();
                if last.is_some_and(|said| matches!(said.message, Said::Done { .. })) {
                    self.held.over.store(true, Ordering::Release);
                    return;
                }
                self.out.clear();
                let line = &self.held.line;
                let why = Why::Reason(Reason::Broke);
                let error = self.held.shared.words(line, why);
                self.end("failed", None, Some(error));
                self.held.over.store(true, Ordering::Release);
            }
            Err(_) => self.held.over.store(true, Ordering::Release),
        }
    }

    fn fail(&mut self, error: String) {
        self.end("failed", None, Some(error));
    }

    /// The last word, after everything else. It is said until it is heard, or until the workspace gave the turn up.
    fn end(&mut self, state: &'static str, answer: Option<String>, error: Option<String>) {
        self.out.push(Said::Done {
            state,
            answer,
            error,
        });
        let shared = self.held.shared.clone();
        while !self.held.is_over() && !self.out.is_empty() {
            if self.out.is_due(Duration::ZERO) {
                self.send();
                // A client that closes has no time to try again.
                if shared.leaves() && !self.out.is_empty() && self.out.tries > 0 {
                    return;
                }
                continue;
            }
            if self.held.contact.lock().unwrap().elapsed() > shared.around.pace.lost {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The program's names of things, which may be long or say something, and the short ones that go out.
#[derive(Default)]
struct Names {
    ours: HashMap<(char, String), String>,
    theirs: HashMap<String, String>,
    count: usize,
}
impl Names {
    fn of(&mut self, kind: char, theirs: &str) -> String {
        if let Some(ours) = self.ours.get(&(kind, theirs.to_owned())) {
            return ours.clone();
        }
        self.count += 1;
        let ours = format!("{kind}{}", self.count);
        self.ours.insert((kind, theirs.to_owned()), ours.clone());
        self.theirs.insert(ours.clone(), theirs.to_owned());
        ours
    }
    /// The next word about it is of another thing, and an answer to the one before finds nothing.
    fn forget(&mut self, kind: char, theirs: &str) {
        if let Some(ours) = self.ours.remove(&(kind, theirs.to_owned())) {
            self.theirs.remove(&ours);
        }
    }
    fn theirs(&self, ours: &str) -> Option<&str> {
        self.theirs.get(ours).map(String::as_str)
    }
}

/// What is still to be told, in its order.
#[derive(Default)]
struct Outbox {
    waiting: VecDeque<Said>,
    /// Since when there is something.
    since: Option<Instant>,
    /// What was numbered and may not have arrived.
    sending: Vec<Numbered<Said>>,
    seq: u64,
    tries: u32,
    after: Option<Instant>,
}

impl Outbox {
    fn push(&mut self, said: Said) {
        self.since.get_or_insert_with(Instant::now);
        let Said::Text { message, mut delta } = said else {
            return self.waiting.push_back(said);
        };
        // It goes on where the last piece ended, and is parted again where both are too long for one.
        if let Some(Said::Text {
            message: last,
            delta: before,
        }) = self.waiting.back()
            && *last == message
        {
            delta = format!("{before}{delta}");
            self.waiting.pop_back();
        }
        let mut rest = delta.as_str();
        while !rest.is_empty() {
            let [piece, after] = pieces(rest, PIECE);
            self.waiting.push_back(Said::Text {
                message: message.clone(),
                delta: piece.into(),
            });
            rest = after;
        }
    }

    fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.sending.is_empty()
    }
    /// More than one exchange takes. The program is not heard further until some of it is told.
    fn is_full(&self) -> bool {
        self.waiting.len() >= 2 * MESSAGES
    }
    fn is_due(&self, gather: Duration) -> bool {
        if let Some(after) = self.after {
            return Instant::now() >= after;
        }
        // Pieces of an answer are gathered. Everything else is waited for, here or there.
        !self.sending.is_empty()
            || self.waiting.len() > 1
            || self
                .waiting
                .iter()
                .any(|said| !matches!(said, Said::Text { .. }))
            || self.since.is_some_and(|since| since.elapsed() >= gather)
    }

    fn batch(&mut self) -> &[Numbered<Said>] {
        if self.sending.is_empty() {
            let mut bytes = 0;
            while let Some(said) = self.waiting.front()
                && self.sending.len() < MESSAGES
            {
                bytes += serde_json::to_string(said).map_or(0, |said| said.len());
                if bytes > BYTES && !self.sending.is_empty() {
                    break;
                }
                let message = self.waiting.pop_front().expect("it was there");
                self.seq += 1;
                self.sending.push(Numbered {
                    seq: self.seq,
                    message,
                });
            }
            self.since = (!self.waiting.is_empty()).then(Instant::now);
        }
        &self.sending
    }
    fn arrived(&mut self) {
        self.sending.clear();
        (self.tries, self.after) = (0, None);
    }
    fn later(&mut self) {
        let wait = [1, 2, 5][self.tries.min(2) as usize];
        self.tries += 1;
        self.after = Some(Instant::now() + Duration::from_secs(wait));
    }
    fn clear(&mut self) {
        self.waiting.clear();
        self.arrived();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surrounding_window_tracks_its_source_and_edits() {
        let mut data =
            serde_json::json!({"place":"room", "more":{"thread":"a"}, "around":[{"text":"first"}]});
        let previous = surroundings(&data.to_string());
        assert!(previous.is_some());
        data["followUp"] = serde_json::json!({"question":"When?"});
        assert_eq!(previous, surroundings(&data.to_string()));
        data["more"]["thread"] = "b".into();
        assert_ne!(previous, surroundings(&data.to_string()));
        data["more"]["thread"] = "a".into();
        data["around"][0]["text"] = "edited".into();
        assert_ne!(previous, surroundings(&data.to_string()));
        assert_eq!(surroundings("{}"), None);
    }

    fn text(message: &str, delta: &str) -> Said {
        Said::Text {
            message: message.into(),
            delta: delta.into(),
        }
    }

    #[test]
    fn pieces_of_a_message_go_together_up_to_what_the_workspace_takes() {
        let mut out = Outbox::default();
        out.push(text("m1", "one "));
        out.push(text("m1", "two"));
        assert!(!out.is_due(Duration::from_secs(9)));
        out.push(text("m2", &"x".repeat(PIECE + 5)));
        assert!(out.is_due(Duration::from_secs(9)));
        let told: Vec<_> = out.batch().to_vec();
        assert_eq!(told[0].message, text("m1", "one two"));
        assert_eq!(told[2].message, text("m2", "xxxxx"));
        assert_eq!(
            told.iter().map(|one| one.seq).collect::<Vec<_>>(),
            [1, 2, 3]
        );

        // What did not arrive is told as it was, and what came since waits behind it.
        out.later();
        out.push(text("m2", "y"));
        assert_eq!(out.batch(), told);
        out.arrived();
        assert_eq!(
            out.batch()[0],
            Numbered {
                seq: 4,
                message: text("m2", "y")
            }
        );
        out.arrived();
        assert!(out.is_empty());
    }

    #[test]
    fn one_exchange_holds_no_more_than_the_workspace_takes() {
        let mut out = Outbox::default();
        for number in 0..MESSAGES + 5 {
            out.push(text(&format!("m{number}"), "a"));
        }
        assert_eq!(out.batch().len(), MESSAGES);
        out.arrived();
        assert_eq!(out.batch().len(), 5);
    }

    #[test]
    fn a_name_of_the_programs_stays_here() {
        let mut names = Names::default();
        let ours = names.of('s', "call_/people/ada");
        assert_eq!(ours, "s1");
        assert_eq!(names.of('s', "call_/people/ada"), ours);
        assert_ne!(names.of('m', "call_/people/ada"), ours);
        assert_eq!(names.theirs("s1"), Some("call_/people/ada"));
        assert_eq!(names.theirs("s9"), None);
    }
}
