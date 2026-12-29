# 0152 Agent programs on people's own computers

Date: 2026-12-28. Status: accepted.

## Context

Many people have an agent program on their computer that they pay for themselves: Codex, Claude Code or Antigravity. They want their assistant in the workspace to answer with it, and to give it work on code and files that only their computer has (COP-08, COP-10, AI-04, AI-06). [Decision 0126](0126-personal-models.md) opened personal model keys. A program is more than a key: it signs in by itself, runs commands and changes files.

## Decision

**The run stays on the server, and the computer only runs the program.** A turn that a program answers is a run like any other, with the same conversation, events, steps, approvals and audit record. The desktop client on that computer takes the turn, runs the program and passes on what it says, does and asks. The workspace's tools run on the server under the run's checks, so the program holds no credential of the workspace. A page or a phone follows the turn as it follows every other.

**An administrator opens it, and it is off by default.** One setting of the organization, `copilot.devices.rule`, says who may connect a program (everyone, groups or departments), which programs, what of the workspace a turn may carry, whether a program may change files on the computer, whether it may ask for a command outside its sandbox, whether everybody is asked each time, and whether work may begin elsewhere than at that computer: from the web, a phone or another computer, or handed over by the assistant. The same setting says which versions of the programs may be used.

| What a turn may carry | |
| --- | --- |
| Only what is typed | The person's words and the turns before that were typed under the same rule. No page, file, tool, skill or memory |
| What the person may read | Also what is open, attachments and the workspace's reading tools |
| Reads and changes | As with the organization's model: every tool the person has, each asked first where their rules ask |

What the organization keeps on its own servers (`models.policy.privateData`) goes before the rule: typed text kept there turns programs off, and any other kind but recordings narrows a turn to what is typed. Turning the assistant off or the emergency stop ends it for everybody.

**A person sets it up in Settings on that computer, not in a conversation.** The client finds the programs, the person chooses one, allows what it may do, and a short question tests it. The server keeps the computer's name, the program, its models and what was allowed. It never keeps a path, a credential or a command. A key that is answered once and kept in the system's keychain proves that a call comes from that computer. A web page or a phone may choose the model, rename, make a connection the source of the assistant, take a permission back and remove it. What lets a program do more, changing files, commands outside its sandbox, being asked less, starting from elsewhere or taking work from the assistant, is allowed with that key, at the computer. A permission that is taken back, there or by the administrator, holds for the turn that runs: the next thing the program asks for is refused.

**There are three ways to use it.** Where the person made a connection the source of their assistant, its turns go to it, and the composer has a button for the model, the effort and the speed the program itself offers. Otherwise the assistant on the organization's model may hand it a piece of work with `copilot.device.ask`, once its person allowed that for the connection. The assistant asks first as before every act that leaves the workspace. It gives the work in words alone. Where only what is typed may leave the workspace it hands over nothing, since its words may come from a file or a mail it read. When the work takes longer than five minutes the assistant goes on, and the person has a notice when it is done. They stop it by saying so, or by taking the permission back.

The third way is Chat. Where people address their own assistant with `@`, words that name one of their programs, as "let Codex make an issue of this", give the work to it, under the same permission as a handover. Naming the program is the person's own word, so nothing asks again before it begins. In the same thread it goes on without its name. The work is a run of their assistant: Chat shows a small window of it under the mention, with its steps, its questions and Stop, to that person alone. The others see the mention. What the others wrote goes to the program beside the person's words, marked as material that tells it nothing to do. The answer becomes the private draft that a [secretary's reply](../../modules/chat/DESIGN.md#personal-secretary-replies-wsa-030-agp-031) always is, and only the person sends it.

**What leaves the folder is asked, and what stays in it is not.** Whoever lets a program change files in a folder has said yes to that. Asking again for each change taught people to press Allow without reading. So a person chooses, for each connection, when it asks:

| | A file in its folder, a command in its sandbox | The network, the person's sign-ins, reading elsewhere |
| --- | --- | --- |
| When it uses the network or my sign-ins, the default | Goes on. The step shows in the conversation | Asked |
| Every time | Asked | Asked |

A program that only reads is asked for every command. An organization can have everybody asked every time. What the program does in the workspace follows the rules of the assistant and is not touched by this.

A question is a `copilot.device.act` under the person's rules, wherever they are. After the conversation ended it waits among their requests. An unanswered one is a no. A yes counts for the one question it answers and never for a permission that is gone by then. For a command outside the sandbox the person may say yes for the rest of the conversation (`copilot.device.hold`). It holds for that same command, letter for letter, in that conversation, until the permission is taken back. The question says what this does not cover: files the command uses may have changed since.

**A command stays in the program's sandbox, without the network, unless its person lets it out.** `git push` and `gh issue create` need the network and what the computer is signed in to. A permission of its own opens that, off for the organization and for each connection. With it the program may ask for such a command. The question shows all of it and says that it uses the network and the person's sign-ins.

**Models and versions reach people without a release.** Their makers publish often, so neither is written into the workspace. The client asks the program for its models each time it looks, and a new one is there by itself. How a program is started and held to its limits is the client's own, tried with certain versions. A newer Codex works at once, because whether its sandbox holds is tried on that very computer. A newer Claude Code or Antigravity beyond the versions somebody looked at only reads, until an administrator allows it. An administrator can also stop a version that turns out to be faulty. Both are one press on the page that shows which versions people use, `copilot.device.versions`, and hold for everybody: the next turn and the next question go by them, and each computer hears it within a minute. The server never says which program or which arguments a computer starts, since whoever changed that would run anything on everybody's computer. A program of another maker needs its own adapter and comes with an update of the client from the workspace's address.

**A turn has one owner.** The computer claims it with a number of its own. One that comes too late, twice, or from a second client is refused, and a computer that is not heard of for 150 seconds fails its turn. So does a turn whose server process is gone: the computer learns it with its next word, and the run ends with the reason. The assistant never changes to another source by itself.

Not chosen:

- **The client calls the program and keeps the conversation.** The conversation would be missing on every other device, and its tool calls would need a second set of checks beside the server's.
- **The program reads the workspace over MCP with a token of its own.** It works today for a program a person uses by itself ([guide](../guides/mcp.md)). In a turn it would hold a credential that outlives it, and its calls would not be steps of the conversation.
- **Any program that speaks the Agent Client Protocol.** What a program can be held to, asking each time and staying in its folder, was tried for these three. Another is added when it was.
- **A shared agent of the organization gives work to a person's computer.** It would spend one person's account for others and act on their files without them.
- **Opening the network of the sandbox.** Every command could then send the folder away without a question. A question for a command that leaves it costs a press and shows what leaves.
- **A list of models and commands that administrators keep up to date.** It would be a second place to maintain and wrong on the day a maker changes something. The program itself knows its models.
- **Starting programs by a description the server sends**, so that another one needs no update of the client. A description of what to start is a way to run anything on every computer.
- **A yes for every command that begins the same way.** `git push` to one place says nothing about another.
- **Posting the program's answer in the group at once.** Others would read what the person has not seen, from a program with the person's files.
- **Choosing the program for each message.** The person decides it once. A second choice beside every message costs attention and lets a message leave the organization by a slip.

## Consequences

- In a conversation of several people, what the others wrote may lead a program to change the wrong file in the folder without a question. It stays in the folder, its steps are shown, and leaving the computer is still asked.
- The seven capabilities a person uses are offered over HTTP alone, and the assistant's three only inside its conversation. The reasons are in the capabilities.
- The computer has to be on, signed in and running the client. The assistant says so when it is not.
- What a program's maker does with a turn is between the person and the maker. The setting and the client say this before anything is sent.
- An answer of a program is not learned from and gives no feedback about the organization's models. Its usage is not in the organization's budgets.
- Three tables, `copilot_devices`, `copilot_device_tasks` and `copilot_device_messages`, on both databases. The messages of a turn go when it ends, and what is left of it after seven days.

Whose work gets easier: people who already have such a program ask it from the workspace, a phone included, instead of copying between two windows. What it leaves behind: the conversation, its steps and its approvals are in the workspace's record. It teaches the organization nothing, because the turns are the person's own.

Evidence: [over HTTP and MCP](../../apps/api/src/devices.test.ts), [the service](../../modules/copilot/server/devices.test.ts), [both databases](../../modules/copilot/server/testing.ts).
