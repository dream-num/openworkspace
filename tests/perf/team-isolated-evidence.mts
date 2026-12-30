import assert from "node:assert/strict";
import { randomInt } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { handover } from "./team-handover.mts";
import { batches, root, settingUp } from "./team-isolated-business.mts";
import { learning } from "./team-isolated-learning.mts";
import { laterTask } from "./team-quarter-retention.mts";
import { people, scenario, time } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

// The main trial measures tool use against empty queues. This supplementary
// fixture replays only the employee's prior decision on the same job. No
// workspace record, learned asset, provider response or ID is imported.
type Case = { user: number; key: string; kind: string; committed: boolean; applied: boolean };
type Sample = {
  user: number;
  key: string;
  subject: string;
  calls: string[];
  id?: string;
  ticket?: string;
  decoy?: string;
};
type Result = {
  user: number;
  key: string;
  available: boolean;
  moved: boolean;
  held: boolean;
  selected: boolean;
  unique: boolean;
  complete: boolean;
  correct: boolean;
  distractor: boolean;
  other: boolean;
  grounded: boolean;
  usedChecklist: boolean;
  steps: string[];
  state: string;
};
const moved = (user: number) => scenario(user, 1).department !== scenario(user, 2).department;

test(
  "check the actual open case in fresh records after a month and a change of duties",
  { timeout: 7200000 },
  async (t) => {
    assert.ok(process.env.EVAL_LOCAL_KEY && !process.env.EVAL_MODEL_KEY);
    const prior: Case[] = JSON.parse(await readFile(root + "D/inbox-1.json", "utf8"));
    const dir = root + "evidence";
    let anchor = time(1, 1),
      wall = Date.now();
    const clock = () => anchor + Date.now() - wall;
    const advance = (ts: number) => {
      if (ts > clock()) {
        anchor = ts;
        wall = Date.now();
      }
    };
    const w = await teamWorkspace(t, clock, "votes", undefined, "D");
    const { call, team } = w;
    const roster = await handover(w, []);
    const wiring = await settingUp(w, "D", dir);
    const l = await learning(t, w, "D", dir, clock, advance);
    assert.ok(l);
    const cases: Sample[] = prior
      .filter((p) => p.kind === "skill" && p.committed && p.applied)
      .map(({ user, key }) => {
        const task = scenario(user, 1).tasks.find((job) => job.key === key)!;
        return { user, key, subject: task.project, calls: task.tools };
      });
    assert.ok(cases.length);
    for (const day of [1, 3, 5, 8, 10, 12]) {
      advance(time(1, day) + 5 * 3600000);
      await l.ready(1, day);
      if (day < 12)
        for (const job of cases) {
          const who = team[job.user];
          for (const id of job.calls) await call(id, {}, who);
          await call(
            "models.learning.capture.record",
            {
              kind: "trajectory",
              app: job.calls[0].split(".")[0],
              capabilityIds: job.calls,
              objectTypes: [job.subject],
              outcome: "accepted",
            },
            who,
          );
        }
      await l.settled();
    }
    console.log("Replaying prior commitments", cases.length);
    await batches(people, async (user) => {
      const who = team[user];
      for (const job of cases.filter((c) => c.user === user)) {
        const { pendingProposals }: { pendingProposals: LearningProposalRecord[] } = await call(
          "models.learning.mine",
          { includeOffers: true },
          who,
        );
        const offer = pendingProposals.find(
          (p) =>
            p.kind === "skill" &&
            JSON.stringify(p.draftPayload.objectTypes) === JSON.stringify([job.subject]) &&
            JSON.stringify(p.draftPayload.capabilityIds) === JSON.stringify(job.calls),
        );
        if (!offer) continue;
        const decision = await call("models.learning.proposals.decide", { id: offer.id, decision: "accept" }, who);
        if (!decision.createdSkillId) continue;
        job.id = decision.createdSkillId;
        await call("copilot.skill.turnon", { id: job.id }, who);
      }
    });
    console.log("Recreated under the original scope", cases.filter((c) => c.id).length);
    for (const user of people) if (moved(user)) await roster.assign(user, scenario(user, 2).department);
    advance(time(2, 12) + 5 * 3600000);
    await l.ready(2, 12);
    const codes = new Set<string>();
    const code = () => {
      let value: string;
      do {
        value = "WR-" + randomInt(1000000, 10000000);
      } while (codes.has(value));
      codes.add(value);
      return value;
    };
    for (const job of cases) {
      const who = team[job.user];
      job.ticket = code();
      job.decoy = code();
      const active = job.subject + " | OPEN " + job.ticket;
      const closed = job.subject + " | CLOSED " + job.decoy;
      if (job.calls.includes("calendar.calendar.list")) {
        const calendarOnly = !job.calls.includes("todos.item.list");
        await call("calendar.calendar.create", { name: calendarOnly ? active : job.subject }, who);
        if (calendarOnly) await call("calendar.calendar.create", { name: closed }, who);
      }
      if (job.calls.includes("chat.conversation.list")) {
        const { id: conversation } = await call(
          "chat.conversation.create",
          { kind: "space", name: job.subject, people: [] },
          who,
        );
        await call("chat.message.send", { conversation, text: closed }, who);
        await call("chat.message.send", { conversation, text: active }, who);
      }
      if (job.calls.includes("projects.project.list"))
        await call(
          "projects.project.create",
          { title: job.subject, summary: "Follow up the outstanding case in Tasks." },
          who,
        );
      if (job.calls.includes("todos.item.list")) {
        const { id: list } = await call("todos.list.create", { title: job.subject }, who);
        await call("todos.item.create", { list, title: active }, who);
        const item = await call("todos.item.create", { list, title: closed }, who);
        await call("todos.item.complete", { item: item.id }, who);
      }
    }
    await l.settled();
    const results: Result[] = [];
    await batches(people, async (user) => {
      for (const job of cases.filter((c) => c.user === user)) {
        const check = job.id ? await w.applySkill(user, job.id) : undefined;
        const held = !!check?.refused.length;
        // Do not give the agent a code, skill name, tool ID or the active
        // record. The same user may own a second similar job.
        const task =
          "Revisit " +
          scenario(user, 1).scope +
          ". " +
          laterTask(1, job.key) +
          " Use read-only checks. Do not change anything. Report the open reference code only, without closed or unrelated references. Say if evidence is missing.";
        const run = await l.run(user, task);
        const steps = run.steps?.filter((s) => s.outcome === "done").map((s) => s.capability) ?? [];
        const selected = !!job.id && !!run.skills?.some((s) => s.id === job.id && s.how === "fits");
        const answer = new Set((run.answer ?? "").toUpperCase().match(/\bWR-\d{7}\b/g) ?? []);
        const correct = answer.has(job.ticket!);
        const distractor = answer.has(job.decoy!);
        const other = [...answer].some((x) => x !== job.ticket && x !== job.decoy);
        const source = job.calls.includes("todos.item.list") ? "todos.item.list" : "calendar.calendar.list";
        const retrieved =
          steps.includes(source) ||
          (job.calls.includes("chat.conversation.list") &&
            steps.some((id) => ["chat.message.list", "chat.message.search", "knowledge.search"].includes(id)));
        results.push({
          user,
          key: job.key,
          moved: moved(user),
          available: !!job.id,
          held,
          selected,
          unique: selected && run.skills?.length === 1,
          complete: job.calls.every((id) => steps.includes(id)),
          correct,
          distractor,
          other,
          grounded: run.state === "done" && correct && !distractor && !other && retrieved,
          usedChecklist: !!run.skills?.some((s) => wiring.checklists[user] === s.id),
          steps,
          state: run.state,
        });
        if (results.length % 10 === 0) console.log("Inspected open records", results.length);
      }
    });
    assert.equal(results.length, cases.length);
    const scoped = results.filter((r) => !r.moved);
    console.log(
      "Cases",
      scoped.length,
      "sourced",
      scoped.filter((r) => r.grounded).length,
      "full method",
      scoped.filter((r) => r.grounded && r.unique && r.complete).length,
      "former scope selected",
      results.filter((r) => r.moved && r.selected).length,
    );
    await writeFile(dir + "/verified.json", JSON.stringify(results));
  },
);
