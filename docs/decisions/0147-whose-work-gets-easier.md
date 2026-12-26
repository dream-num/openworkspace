# 0147 A feature says whose work it makes easier

Date: 2026-12-26. Status: proposed. Supersedes [0083](0083-positioning-system-of-record-for-decisions.md), except its boundaries, [0086](0086-agents-decide-within-delegation.md) and [0088](0088-time-in-decisions.md). Supersedes [0089](0089-decision-evidence-anchors-provenance-stances.md) from its point 4 on. Amends section 5 of [0084](0084-phase-1-boundary.md).

## Context

0083 described the product as a system of record for decisions, and 0084 asked every new feature to name the stage of a decision it serves. [0128](0128-project-approvals.md) then retired the register of decisions with its programmatic actions, governance and evidence extraction. Projects use approval requests instead.

The rule and the description stayed behind. Pull requests for buttons, calls or languages still named a stage, which told a reader nothing about the change and suggested that the register was coming back. The sign-in page still introduced the workspace as a record of decisions.

## Decision

1. **Every new feature says whose work it makes easier.** The pull request says in one or two sentences who the feature is for, what they do today and what gets simpler. A feature nobody can say this about waits. A fix, a refactoring or a dependency needs no such sentence.

   For example: "For people who answer invitations on a phone. Today they open the event to answer. Now they answer from the agenda."

2. **Open Workspace is an agentic workspace that an organization runs on its own infrastructure.** Office, files, communication, meetings and automation are in one place, where people and AI agents work with the same context and the same permissions. The README, the documentation and the sign-in page say this.

3. **What stays.** These parts never depended on the register:
   - the boundaries in point 3 of 0083, which leave business records in outside systems and make a model optional;
   - the first two rules in section 5 of 0084, a reason for each new setting and a record for each new standard;
   - [policies in force](0087-policies-in-force.md), without their links to decisions;
   - passage anchors and their mappings to outside standards, points 1 to 3 of 0089;
   - an agent's limits. It acts within what its person delegated ([0069](0069-agent-delegation-and-confirmations.md)) and never confirms its own change.

## Alternatives

- **Keep the stages under other names**, such as plan, do and check. Almost any feature fits one of them, so the answer would still say nothing about its value.
- **Have no rule.** Reviewers would lose the one question that stops a feature nobody asked for.
- **Ask for a measured benefit.** Few changes have a figure before people use them. A sentence can be written, and doubted, on the first day.

## Consequences

- Older decision records keep the stages they named. They describe what was asked at the time.
- Points 5 and 8 of the exit criteria in 0084 asked for measures and a demonstration of decisions. They no longer apply. The other criteria stand.
- Stored records of decisions stay in both databases under their retention rules and legal holds, as 0128 says. No data is moved or removed.
