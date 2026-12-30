# 0153 What a mentioned assistant does is in sight

Date: 2026-12-28. Status: accepted.

## Context

In Chat a person mentions their own assistant and it prepares a reply that only they see ([personal secretary replies](../../modules/chat/DESIGN.md#personal-secretary-replies-wsa-030-agp-031), WSA-030, AGP-031). Its face and an OK hand stood under the message as soon as it was sent, whether or not anything had begun. The draft came up to a minute later. Meanwhile nobody could tell work from a fault. A program on the person's computer already shows its steps in a small window and leaves a conversation in the assistant's history ([decision 0152](0152-agents-on-own-computers.md)). A draft by the organization's model did neither.

## Decision

**A message says where its assistant stands.** `ChatMessage.secretary` is `asked`, `working` or `done`. The worker that takes the request sets `working`, and `done` when it has ended, failed or been stopped. The face and the OK hand come with `working`. Beside them three dots move until it is `done`. Everyone who reads the message reads this state, and nothing of what the assistant does. A message from before this has no state and keeps its two signs.

**The draft is a turn of the person's assistant.** Chat still does the work: it reads the conversation, calls the model and checks what may leave. Around it Copilot keeps an ordinary run through the port `ASSISTANT_TURNS`. So its person reads the words as they come, stops it, reads why it failed, and finds it later in the assistant's history, in the same way as every other turn. Each mention is a conversation of its own there. A thread goes on in the one it began. Where an organization keeps the assistant from holding conversations, the draft comes without one.

**What it does is opened from the dots, by its person alone.** The draft's window is folded until its person selects the dots, because most drafts are there within seconds. It opens by itself for a question or a failure. It folds when the draft arrives, which takes its place, and a small check brings it back. A program's window stands open as before, because it can ask to change files at any moment.

**Whoever speaks for a person shows that person.** A message an assistant sends has its owner's picture with the assistant's face at the corner, on the page and in the desktop client, from 24 pixels on. Smaller places show the face alone.

Not chosen:

- **Working out the state from the queue.** A task's row is gone or renewed when the queue wants it, and a reader would need the queue of another service to draw a message.
- **A table of its own for what was asked where.** The run already carries its place in `context`. An index on the provider of a run finds it.
- **A new event for the state.** What changed is how the message is answered to, and readers already read it again on `chat.reaction.changed`.
- **One conversation in the history for each group.** Requests that have nothing to do with each other would share their context, and one could not be deleted without the rest.
- **Showing the others the steps or the words.** They may come from what only the person can read.

## Consequences

- The history of an assistant now also holds what it prepared in Chat, whether it was sent or not. It is private to its person and deleted like any other conversation.
- A poll, a survey and a card come from the model as data. Until they are made, the window shows the steps without the words.
- A turn whose server process ended says so to its person, and the task that is tried again begins a new one.
- `copilot.device.work.list` answers with both kinds of work. An own turn has no `deviceName`.
- Two migrations, a column `chat_messages.secretary` and an index on `copilot_runs`, on both databases.

Whose work gets easier: people who ask their assistant in a group see at once that it is at work and on what, instead of asking a second time. What it leaves behind: how each reply came about is a conversation of the person's assistant, with its steps. It stays theirs, and nothing is learned from it for others.

Evidence: [over HTTP and MCP](../../apps/api/src/devices.test.ts), [the runs](../../modules/copilot/server/__tests__/runs.spec.ts), [Chat on both databases](../../modules/chat/server/testing.ts), [on the page](../../tests/chat-secretary.spec.ts).
