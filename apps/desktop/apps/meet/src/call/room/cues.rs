//! What a call sounds like beside its voices: who comes and goes, a hand, somebody at the door, a message, a recording.
//! The rules are the page's, `modules/meet/client/call/sound-effects.ts` and its `Room.tsx`. The room sounds and not a
//! view of it, so that a call in a window of its own is heard once.

use super::{super::panels::Chat, Room, Stand};
use gpui::{Context, Task, WeakEntity};
use ows_ui::{
    Workspace,
    voice::cues::{self, Cue, play},
    workspace::News,
};

/// In a larger call nobody is told who comes and goes.
const CALM: usize = 10;

/// What of a participant can be heard.
#[derive(Clone, Debug, Default, PartialEq)]
struct Person {
    id: String,
    admission: String,
    hand: bool,
}
impl Person {
    fn is(&self, admission: &str) -> bool {
        self.admission == admission
    }
}
/// Who hears the call for the others, and whether they write notes of it.
type Ears = Vec<(String, bool)>;

/// What was there when it was looked last. Nothing sounds for what is there at first.
#[derive(Default)]
pub(super) struct Sounds {
    /// The call the person is in.
    call: Option<String>,
    people: Option<Vec<Person>>,
    ears: Option<Ears>,
    records: Option<bool>,
    ringback: Option<Task<()>>,
    /// Where the person reads what is written, while they do.
    chat: Option<WeakEntity<Chat>>,
}

/// What changed among the people of the call.
fn changed(before: &[Person], now: &[Person], you: &str, hosts: bool) -> Vec<Cue> {
    let known = |id: &str| before.iter().find(|person| person.id == id);
    let within = |all: &[Person]| all.iter().filter(|it| it.is("admitted")).count();
    let mut cues = vec![];
    if within(before).max(within(now)) <= CALM {
        let comes = |of: &[Person], to: &[Person]| {
            let others = to.iter().filter(|it| it.is("admitted") && it.id != you);
            others
                .map(|it| of.iter().any(|was| was.id == it.id && was.is("admitted")))
                .any(|was| !was)
        };
        if comes(before, now) {
            cues.push(Cue::PeerJoin);
        }
        if comes(now, before) {
            cues.push(Cue::PeerLeave);
        }
    }
    let raises = |it: &Person| it.is("admitted") && it.id != you && it.hand;
    if (now.iter()).any(|it| raises(it) && !known(&it.id).is_some_and(|was| was.hand)) {
        cues.push(Cue::Hand);
    }
    let waits = |it: &Person| it.is("waiting");
    if hosts && (now.iter()).any(|it| waits(it) && !known(&it.id).is_some_and(waits)) {
        cues.push(Cue::Knock);
    }
    cues
}
/// Whether the call still rings somebody while the person is alone in it.
fn rings_back(
    is_meeting: bool,
    people: &[Person],
    mut invited: impl Iterator<Item = bool>,
) -> bool {
    let within = people.iter().filter(|it| it.is("admitted")).count();
    !is_meeting && within == 1 && invited.any(|offered| offered)
}
/// Somebody began to hear the call or to write notes of it, or does no more.
fn listens(before: &Ears, now: &Ears) -> Option<Cue> {
    let known = |all: &Ears, id: &str| all.iter().find(|(one, _)| one == id).cloned();
    let begins = now.iter().any(|(id, notes)| {
        let before = known(before, id);
        before.is_none_or(|(_, noted)| *notes && !noted)
    });
    let ends = before.iter().any(|(id, _)| known(now, id).is_none());
    match (begins, ends) {
        (true, _) => Some(Cue::RecordStart),
        (_, true) => Some(Cue::RecordStop),
        _ => None,
    }
}

impl Room {
    /// Follows what is written in the call, and everything the room itself knows.
    pub(super) fn sound(cx: &mut Context<Self>) {
        cx.observe_self(Self::sounds).detach();
        let hub = Workspace::hub(cx);
        cx.subscribe(&hub, |room, _, news, cx| {
            let News::Event(event) = news else { return };
            let is_here = event.subject.is_some() && event.subject == room.sounds.call;
            let reads = room.sounds.chat.as_ref();
            let reads = reads.is_some_and(|chat| chat.upgrade().is_some());
            let is_own = event.actor == Workspace::of(cx).me.user.id;
            if event.kind == "meet.message.posted" && is_here && !reads && !is_own {
                play(Cue::Chat, cx);
            }
        })
        .detach();
    }

    fn sounds(&mut self, cx: &mut Context<Self>) {
        let call = (self.stand == Stand::In).then(|| self.id().map(str::to_owned));
        let call = call.flatten();
        if call != self.sounds.call {
            play(
                if call.is_some() {
                    Cue::Join
                } else {
                    Cue::Leave
                },
                cx,
            );
            (self.sounds.people, self.sounds.records) = (None, None);
            self.sounds.call = call;
        }
        let Some(roster) = &self.roster else { return };
        let people = roster.participants.iter().map(|person| Person {
            id: person.id.clone(),
            admission: person.admission.clone(),
            hand: person.hand.is_some(),
        });
        let people: Vec<_> = people.collect();
        let ears = roster.call.listening.iter().flatten();
        let ears: Ears = ears
            .map(|ear| (ear.participant.clone(), ear.notes))
            .collect();
        let is_in = self.sounds.call.is_some();
        let invited = roster.invitations.iter().map(|it| it.state == "offered");
        let rings = is_in && rings_back(self.is_meeting(), &people, invited);
        let mut heard = match &self.sounds.people {
            Some(before) if is_in => changed(before, &people, self.you(), self.hosts()),
            _ => vec![],
        };
        let before = self.sounds.ears.as_ref();
        heard.extend(before.and_then(|before| listens(before, &ears)));
        self.sounds.people = is_in.then_some(people);
        self.sounds.ears = Some(ears);
        match (rings, &self.sounds.ringback) {
            (true, None) => self.sounds.ringback = Some(cues::ring(Cue::Ringback, cx)),
            (false, Some(_)) => self.sounds.ringback = None,
            _ => {}
        }
        for cue in heard {
            play(cue, cx);
        }
    }

    /// Whether the call is recorded, as its panel reads it.
    pub fn records(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.sounds.call.is_none() {
            return;
        }
        let before = self.sounds.records.replace(on);
        if before.is_some_and(|before| before != on) {
            play(
                if on {
                    Cue::RecordStart
                } else {
                    Cue::RecordStop
                },
                cx,
            );
        }
    }
    /// The person sees what is written there, or does no more.
    pub fn reads(&mut self, chat: WeakEntity<Chat>, open: bool) {
        if open {
            self.sounds.chat = Some(chat);
        } else if self.sounds.chat.as_ref() == Some(&chat) {
            self.sounds.chat = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, admission: &str) -> Person {
        Person {
            id: id.into(),
            admission: admission.into(),
            hand: false,
        }
    }
    fn within(ids: &[&str]) -> Vec<Person> {
        ids.iter().map(|id| person(id, "admitted")).collect()
    }
    fn heard(before: &[Person], now: &[Person]) -> Vec<Cue> {
        changed(before, now, "you", false)
    }

    #[test]
    fn others_come_and_go_and_the_person_does_not() {
        let (alone, two) = (within(&["you"]), within(&["you", "ada"]));
        assert_eq!(heard(&alone, &two), [Cue::PeerJoin]);
        assert_eq!(heard(&two, &alone), [Cue::PeerLeave]);
        assert_eq!(heard(&two, &two), []);
        assert_eq!(heard(&within(&["ada"]), &two), []);
        // One goes as another comes.
        let other = within(&["you", "grace"]);
        assert_eq!(heard(&two, &other), [Cue::PeerJoin, Cue::PeerLeave]);
        // Whoever waited and is let in comes too.
        let mut waits = alone.clone();
        waits.push(person("ada", "waiting"));
        assert_eq!(heard(&waits, &two), [Cue::PeerJoin]);
    }

    #[test]
    fn a_large_call_stays_calm() {
        let ids: Vec<_> = (0..11).map(|at| format!("p{at}")).collect();
        let ids: Vec<_> = ids.iter().map(String::as_str).collect();
        let (ten, eleven) = (within(&ids[..10]), within(&ids));
        assert_eq!(heard(&ten[..9], &ten), [Cue::PeerJoin]);
        assert_eq!(heard(&ten, &eleven), []);
        assert_eq!(heard(&eleven, &ten), []);
        // A hand is heard there as well.
        let mut raised = eleven.clone();
        raised[3].hand = true;
        assert_eq!(heard(&eleven, &raised), [Cue::Hand]);
    }

    #[test]
    fn a_hand_of_another_is_heard_once() {
        let two = within(&["you", "ada"]);
        let mut raised = two.clone();
        raised[1].hand = true;
        assert_eq!(heard(&two, &raised), [Cue::Hand]);
        assert_eq!(heard(&raised, &raised), []);
        assert_eq!(heard(&raised, &two), []);
        let mut own = two.clone();
        own[0].hand = true;
        assert_eq!(heard(&two, &own), []);
    }

    #[test]
    fn a_knock_is_for_whoever_can_open() {
        let alone = within(&["you"]);
        let mut waits = alone.clone();
        waits.push(person("ada", "waiting"));
        assert_eq!(changed(&alone, &waits, "you", true), [Cue::Knock]);
        assert_eq!(changed(&alone, &waits, "you", false), []);
        assert_eq!(changed(&waits, &waits, "you", true), []);
    }

    #[test]
    fn a_call_rings_back_while_the_person_is_alone_in_it() {
        let (alone, two) = (within(&["you"]), within(&["you", "ada"]));
        let offered = || [false, true].into_iter();
        assert!(rings_back(false, &alone, offered()));
        assert!(!rings_back(true, &alone, offered()));
        assert!(!rings_back(false, &two, offered()));
        assert!(!rings_back(false, &alone, [false].into_iter()));
    }

    #[test]
    fn an_agent_that_listens_is_heard_to_begin_and_to_end() {
        let none = vec![];
        let hears = vec![("agent".to_owned(), false)];
        let notes = vec![("agent".to_owned(), true)];
        assert_eq!(listens(&none, &hears), Some(Cue::RecordStart));
        assert_eq!(listens(&hears, &notes), Some(Cue::RecordStart));
        assert_eq!(listens(&notes, &hears), None);
        assert_eq!(listens(&notes, &none), Some(Cue::RecordStop));
        assert_eq!(listens(&notes, &notes), None);
    }
}
