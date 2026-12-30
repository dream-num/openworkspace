# 0152 Agent programs on people's own computers

Date: 2026-12-28, with how a program runs settled again on 2026-12-29. Status: accepted.

## Context

Many people have an agent program on their computer that they pay for themselves: Codex, Claude Code, Antigravity and others. They want their assistant in the workspace to answer with it, and to give it work on code and files that only their computer has (COP-08, COP-10, AI-04, AI-06). [Decision 0126](0126-personal-models.md) opened personal model keys. A program is more than a key: it signs in by itself, runs commands and changes files.

## Decision

**The run stays on the server, and the computer only runs the program.** A turn that a program answers is a run like any other, with the same conversation, events, steps, approvals and audit record. The desktop client on that computer takes the turn, runs the program and passes on what it says, does and asks. The workspace's tools run on the server under the run's checks, so the program holds no credential of the workspace. A page or a phone follows the turn as it follows every other.

**An administrator opens it, and it is off by default.** One setting of the organization, `copilot.devices.rule`, says who may connect a program (everyone, groups or departments), which programs (every one the client knows, or chosen ones), what of the workspace a turn may carry, how far a program may go on the computer, whether everybody is asked each time, and whether work may begin elsewhere than at that computer: from the web, a phone or another computer, or handed over by the assistant. The same setting says which versions of the programs may be used.

| What a turn may carry | |
| --- | --- |
| Only what is typed | The person's words and the turns before that were typed under the same rule. No page, file, tool, skill or memory |
| What the person may read | Also what is open, attachments and the workspace's reading tools |
| Reads and changes | As with the organization's model: every tool the person has, each asked first where their rules ask |

What the organization keeps on its own servers (`models.policy.privateData`) goes before the rule: typed text kept there turns programs off, and any other kind but recordings narrows a turn to what is typed. Turning the assistant off or the emergency stop ends it for everybody.

**A person sets it up in Settings on that computer, not in a conversation.** The client finds the programs, the person chooses one, allows what it may do, and a short question tests it. The server keeps the computer's name, the program, its models and what was allowed. It never keeps a path, a credential or a command. A key that is answered once and kept in the system's keychain proves that a call comes from that computer. A web page or a phone may choose the model, rename, make a connection the source of the assistant, take a permission back and remove it. What lets a program do more, changing files, working as in the terminal, being asked less, starting from elsewhere or taking work from the assistant, is allowed with that key, at the computer. A permission that is taken back, there or by the administrator, holds for the turn that runs: the next thing the program asks for is refused.

**There are three ways to use it.** Where the person made a connection the source of their assistant, its turns go to it, and the composer has a button for the model, the effort and the speed the program itself offers. Otherwise the assistant on the organization's model may hand it a piece of work with `copilot.device.ask`, once its person allowed that for the connection. The assistant asks first as before every act that leaves the workspace. It gives the work in words alone. Where only what is typed may leave the workspace it hands over nothing, since its words may come from a file or a mail it read. When the work takes longer than five minutes the assistant goes on, and the person has a notice when it is done. They stop it by saying so, or by taking the permission back.

The third way is Chat. Where people address their own assistant with `@`, words that name one of their programs, as "let Codex make an issue of this", give the work to it, under the same permission as a handover. Naming the program is the person's own word, so nothing asks again before it begins. In the same thread it goes on without its name. The work is a run of their assistant: Chat shows a small window of it under the mention, with its steps, its questions and Stop, to that person alone. The others see the mention. The answer becomes the private draft that a [secretary's reply](../../modules/chat/DESIGN.md#personal-secretary-replies-wsa-030-agp-031) always is, and only the person sends it.

**The person's words are the request, and the program judges what they mean from the conversation around them.** It is given three things, each marked as what it is: the words; what they answer or quote, or the thread they stand in; and what else was said before. Each message has its writer and time, and the person's own earlier ones say so. The program is told to do what somebody proposed there when the words point to it, to do nothing else that is asked for there, and to mention that it was asked. At first everything around the words was marked as something never to act on. "Do it as Lee says" then contradicted the rule it came with.

How much goes along is the assistant's choice where it has a model. It sees the last sixty messages and answers with the numbers of those the program needs, so it can neither change a message nor add one. A thread of up to thirty goes whole. Without a model, or without a usable answer within twelve seconds, the last two hours go, at most thirty messages, and the last five however old they are. Of more than 24,000 characters the oldest messages go first, whole, and what the words point to goes last. A program that needs more reads on in that conversation with the workspace's tool, as the person may. The small window says how many messages went along and leads to each of them. Only their ids are kept.

**A program works as in its person's own terminal.** That is what the administrator's switch opens and what a new connection begins with. The client starts the program that the person has, without arguments that change it: with their settings, their sign-ins, their MCP servers and skills, and what they signed in to elsewhere, as Git and `gh`. Nobody signs in again and nothing is set up twice. The program's own settings decide when it asks. What it asks is shown in the conversation, also on the phone, and answered there.

At first each program was held by the workspace instead: to one folder, without the network, without the person's settings, with a sandbox that was tried before it could be connected. People who tried it said that it was not their program any more. `git push` failed or asked for a yes that their terminal never asked for, their MCP servers were gone, and on a computer whose sandbox was not tight the program could not be connected at all. Other clients that start such programs, as Orca, pass the person's own settings on, and so does this one now. The limits that remain are the ones people know from the program.

**Less than that is a choice.** A person or an administrator who wants less has two levels under it, for programs that can be held: only reading, and changing files in one folder. An administrator who has everybody asked every time gets the held form too, with commands that leave the sandbox asked one by one. Only Codex, Claude Code and Antigravity can be held. The client tries on that computer whether the program keeps to it, once somebody asks for less, and says so where it does not. A program that cannot be held is not offered where the rule asks for less than the terminal.

| | As in the terminal, the default | Held to a folder | Held, everybody asked every time |
| --- | --- | --- | --- |
| Settings, sign-ins, MCP servers and skills | The person's | None of the settings that allow something | The same |
| A file in its folder, a command there | As the program is set | Goes on, or asked every time where the person wants it | Asked |
| The network, `git push`, reading elsewhere | As the program is set | Refused, or asked for reading | Asked |

A program that only reads is asked for every command. What the program does in the workspace follows the rules of the assistant and is not touched by any of this.

**The client knows how each program is found and started, and nothing else about it.** The list is built in: its name, where its makers install it, the words that start it, how a person signs in. Nobody fills in a form for it. The model, the sign-in and every other setting stay in the program, where its person changes them. Codex and Claude Code have a protocol of their own. Antigravity and thirteen more speak the Agent Client Protocol: Gemini CLI, GitHub Copilot, Cursor, OpenCode, Qwen Code, Kimi Code, CodeBuddy, Grok, goose, Droid, Kiro, Kilo Code and DeepSeek Harness. One more of these is a line in that list, and some words of its own where it says less than the others. Settings show the ones that are on this computer and no others. Each answers a short question before it is connected, so a program whose maker changed something is not connected instead of failing later.

A question is a `copilot.device.act` under the person's rules, wherever they are. After the conversation ended it waits among their requests. An unanswered one is a no. A yes counts for the one question it answers and never for a permission that is gone by then. For a command that is not held to the folder the person may say yes for the rest of the conversation (`copilot.device.hold`). It holds for that same command, letter for letter, in the same folder and in that conversation, until the permission is taken back. The question says what this does not cover: files the command uses may have changed since.

**Models and versions reach people without a release.** Their makers publish often, so neither is written into the workspace. The client asks the program for its models each time it looks, and a new one is there by itself. As in the terminal a new version works at once. How a program is held to less is the client's own, tried with certain versions. A newer Codex that is held works at once too, because whether its sandbox holds is tried on that very computer. A newer Claude Code or Antigravity that is held only reads, until an administrator allows it. An administrator can also stop a version that turns out to be faulty. Both are one press on the page that shows which versions people use, `copilot.device.versions`, and hold for everybody: the next turn and the next question go by them, and each computer hears it within a minute. The server never says which program or which arguments a computer starts, since whoever changed that would run anything on everybody's computer. A program that the list does not have comes with an update of the client from the workspace's address.

**A turn has one owner.** The computer claims it with a number of its own. One that comes too late, twice, or from a second client is refused, and a computer that is not heard of for 150 seconds fails its turn. So does a turn whose server process is gone: the computer learns it with its next word, and the run ends with the reason. The assistant never changes to another source by itself.

Not chosen:

- **The client calls the program and keeps the conversation.** The conversation would be missing on every other device, and its tool calls would need a second set of checks beside the server's.
- **The program reads the workspace over MCP with a token of its own.** It works today for a program a person uses by itself ([guide](../guides/mcp.md)). In a turn it would hold a credential that outlives it, and its calls would not be steps of the conversation.
- **Holding every program to a folder, as at first.** It made of each program a lesser one that had to be set up again, and shut out every program and every computer whose sandbox is not tight. Whoever installed the program trusts it already with all of this.
- **Settings of our own for each program**, as a path, arguments, keys and a model. They would be a second place for what the program has, and out of date with its next version.
- **An address or a command that people enter for any other program.** What starts a program on a computer then comes from a form. It waits until somebody needs a program the list does not have.
- **A shared agent of the organization gives work to a person's computer.** It would spend one person's account for others and act on their files without them.
- **Opening the network of the sandbox.** Every command could then send the folder away without a question. A question for a command that leaves it costs a press and shows what leaves.
- **A list of models and commands that administrators keep up to date.** It would be a second place to maintain and wrong on the day a maker changes something. The program itself knows its models.
- **Starting programs by a description the server sends**, so that another one needs no update of the client. A description of what to start is a way to run anything on every computer.
- **A yes for every command that begins the same way.** `git push` to one place says nothing about another.
- **A fixed number of messages for the program.** Twenty were too many beside a clear request and too few in a long discussion, and what was cut off were the latest.
- **A summary of the conversation by the assistant.** It would put words of a model in the place of what people wrote, and nobody could see from what the program worked.
- **Posting the program's answer in the group at once.** Others would read what the person has not seen, from a program with the person's files.
- **Choosing the program for each message.** The person decides it once. A second choice beside every message costs attention and lets a message leave the organization by a slip.

## Consequences

- **A program whose person set it to ask nothing asks nothing here either**, also when work begins from the phone or in Chat. What others wrote in a conversation is kept apart from the person's words, and may still mislead it, since a model judges it. Then nothing stands between that and the person's files and sign-ins. The switch in Admin and the choice in Settings say that the program's own settings decide. Whoever does not want this chooses less for the program, leaves "Who can give it work" off, or has everybody asked every time.
- A program keeps what it notes for itself as after any start in a terminal, such as that Codex trusts a folder it worked in. Gemini CLI is told for each run that the chosen folder is trusted, or it would leave out the workspace's tools. The settings that lie in the project count for it then.
- Without a folder a program begins in an empty one of its own, which stays.
- Twelve programs besides the first three were each started once as their makers ship them. Nine did a small task here. Cursor, Droid and Kiro were seen up to their sign-in and no further. DeepSeek Harness came after them and did one with its person's own key. Its makers call it a preview that will change. Until somebody has used one with their own account, the short question before connecting says whether it works. A maker who changes the words of a program may make its steps less clear until the client follows.
- The seven capabilities a person uses are offered over HTTP alone, and the assistant's three only inside its conversation. The reasons are in the capabilities.
- The computer has to be on, signed in and running the client. The assistant says so when it is not.
- What a program's maker does with a turn is between the person and the maker. The setting and the client say this before anything is sent.
- An answer of a program is not learned from and gives no feedback about the organization's models. Its usage is not in the organization's budgets.
- Three tables, `copilot_devices`, `copilot_device_tasks` and `copilot_device_messages`, on both databases. The messages of a turn go when it ends, and what is left of it after seven days.

Whose work gets easier: people who already have such a program ask it from the workspace, a phone included, instead of copying between two windows. What it leaves behind: the conversation, its steps and its approvals are in the workspace's record. It teaches the organization nothing, because the turns are the person's own.

Evidence: [over HTTP and MCP](../../apps/api/src/devices.test.ts), [the service](../../modules/copilot/server/devices.test.ts), [what goes along from a conversation](../../modules/chat/server/secretary-material.test.ts), [both databases](../../modules/copilot/server/testing.ts).
