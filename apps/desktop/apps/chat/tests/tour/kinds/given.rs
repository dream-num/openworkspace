//! The cards the workspace makes in a conversation: polls, surveys, a huddle, a message that was sent on, and what
//! happened in the space.

use super::{enter, said, still};
use crate::{Sample, ask, tours};
use ows_ui::Language;
use serde_json::json;

tours!(given);

fn given(look: &str, language: Language, mark: &str) {
    let Some(sample) = Sample::new(mark) else {
        return;
    };
    let (ada, grace) = (&sample.me, &sample.other);
    let room = &sample.room;
    let poll = json!({ "conversation": room, "question": "Where shall the stage stand?",
        "options": ["At the window", "In the middle of the hall, so that everybody sees it well", "Outside"] });
    let poll = ask(ada, "chat.poll.create", poll)["poll"]["id"].clone();
    for who in [ada, grace] {
        let vote = json!({ "conversation": room, "poll": poll, "options": [1] });
        ask(who, "chat.poll.vote", vote);
    }
    let several = json!({ "conversation": room, "question": "What do we eat?", "options": ["Soup", "Bread"],
        "multiple": true, "anonymous": true, "closeInMinutes": 90 });
    ask(grace, "chat.poll.create", several);
    let mut tour = enter(&sample, "chat-kind", look, language);
    still(&mut tour, "given-polls");

    let survey = json!({ "conversation": room, "title": "How was the rehearsal?", "description": "Two questions, one minute",
        "questions": [{ "prompt": "The sound", "kind": "choice", "options": ["Good", "Too loud"], "required": true },
            { "prompt": "Anything else", "kind": "text" }] });
    ask(ada, "chat.survey.create", survey);
    let call = json!({ "conversation": room, "huddle": true });
    ask(ada, "chat.call.start", call);
    // A meeting that says when it is, and one that says nothing but where.
    let meeting = json!({ "title": "Walk through the hall", "code": "abc-defg-hij", "agenda": "Lights, sound, chairs",
        "start": "2027-01-15T10:00:00Z", "end": "2027-01-15T10:30:00Z" });
    let input = json!({ "conversation": room, "text": "Shall we?", "meeting": meeting });
    ask(grace, "chat.message.send", input);
    let renamed = json!({ "conversation": room, "description": "The hall and what stands in it" });
    ask(ada, "chat.conversation.update", renamed);
    sample.say(grace, "What is said last");
    said(&mut tour, "What is said last");
    still(&mut tour, "given-survey");
}
