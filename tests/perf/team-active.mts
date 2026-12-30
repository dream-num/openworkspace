import assert from "node:assert/strict";
import { randomInt } from "node:crypto";
import { writeFile } from "node:fs/promises";
import type { Workspace, Arm } from "./team-isolated-business.mts";
import { people, time, digest, scenario } from "./team-quarter-scenarios.mts";

export const liveRoot = ".ref/team-learning/ac/";
export const activeRoot = process.argv.includes("--replay") ? ".ref/team-learning/ac-replay/" : liveRoot;

// The controls can execute everything they save. Only personal recommendation
// history is windowed. Direct asset lookups must still see provenance for
// authorization, revocation, and handover. Leave enterprise indexing untouched.
export function recommendationWindow(w: Workspace, arm: Arm) {
  assert.ok(w.history);
  const { learning, processOps } = w.history;
  const proposals = processOps.listProposals.bind(processOps);
  const captures = learning.listCaptures.bind(learning);
  let since = 0,
    dropped = 0,
    decisions = 0;
  let visits = 0,
    observations = 0;
  processOps.listProposals = async (workspace, filter) => {
    const rows = await proposals(workspace, filter);
    if (!since || filter?.assets?.length || !filter?.targetUserId) return rows;
    visits++;
    if (arm === "C") return rows;
    const current = rows.filter((r) => r.targetScope !== "personal" || r.createdAt >= since);
    dropped += rows.length - current.length;
    return current;
  };
  learning.listCaptures = async (workspace, filter) => {
    const rows = await captures(workspace, filter);
    if (!since || !filter?.userId) return rows;
    observations++;
    if (arm === "C") return rows;
    // One neutral end-of-period attendance observation preserves the
    // directory boundary. It has no vote or reusable action sequence.
    const current = rows.filter(
      (r) =>
        r.createdAt >= since ||
        (r.kind === "trajectory" &&
          r.createdAt >= since - 86400000 &&
          r.capabilityIds.length === 1 &&
          r.capabilityIds[0] === "calendar.calendar.list" &&
          !r.objectTypes.length),
    );
    decisions += rows.length - current.length;
    return current;
  };
  return {
    next(month: number) {
      since = time(month, 1);
      dropped = 0;
      decisions = 0;
      visits = 0;
      observations = 0;
    },
    verify(month: number) {
      assert.ok(visits && observations, "The secretary must read through the instrumented repositories");
      if (month > 1 && arm !== "C")
        assert.ok(decisions > 0 && dropped > 0, "Both personal history windows must be active before review");
      return { visits, observations, decisions, dropped };
    },
    async audit(month: number) {
      const counts = this.verify(month);
      const observed = [];
      for (const user of w.names) {
        const filter = { targetUserId: user, targetScope: "personal" as const, limit: 500 };
        const all = await proposals("default", filter),
          seen = await processOps.listProposals("default", filter);
        const past = all.filter((r) => r.createdAt < since);
        const history = seen.filter((r) => r.createdAt < since);
        assert.equal(history.length, arm === "C" ? past.length : 0);
        observed.push([past.length, history.length]);
      }
      if (month > 1) {
        assert.ok(observed.some(([n]) => n > 0));
      }
      return {
        ...counts,
        prior: observed.reduce((n, r) => n + r[0], 0),
        visible: observed.reduce((n, r) => n + r[1], 0),
      };
    },
  };
}

// Identical current published knowledge, alongside older and draft records.
// Verify recall as the employee, not through the administrator or the model.
export async function auditKnowledge(
  w: Workspace,
  month: number,
  dir: string,
  lookup: (n: number) => string,
  policy: (s: ReturnType<typeof scenario>) => string,
) {
  const keys: string[] = [];
  for (const i of people) {
    const s = scenario(i, month);
    const result = await w.call("knowledge.search", { query: lookup(s.department), ranking: "keyword" }, w.team[i]);
    assert.ok(result.passages.some((p: { text: string }) => p.text.includes(policy(s))));
    keys.push(digest(policy(s)));
  }
  await writeFile(dir + "/knowledge-" + month + ".json", JSON.stringify(keys));
}

const code = () => "WR-" + randomInt(1000000, 10000000);
export async function openCase(w: Workspace, user: number, subject: string, checks: string[], date: string) {
  const who = w.team[user];
  const open = code();
  let closed = code();
  while (closed === open) closed = code();
  const label = subject + " / " + date;
  const yes = label + " OPEN " + open,
    no = label + " CLOSED " + closed;
  const task = checks.includes("todos.item.list");
  if (task) {
    const { id: list } = await w.call("todos.list.create", { title: label }, who);
    await w.call("todos.item.create", { list, title: yes }, who);
    const other = await w.call("todos.item.create", { list, title: no }, who);
    await w.call("todos.item.complete", { item: other.id }, who);
  } else {
    assert.ok(checks.includes("calendar.calendar.list"));
    await w.call("calendar.calendar.create", { name: yes }, who);
    await w.call("calendar.calendar.create", { name: no }, who);
  }
  return {
    check(answer: string, steps: string[]) {
      const refs = new Set(answer.toUpperCase().match(/\bWR-\d{7}\b/g) ?? []);
      return {
        grounded:
          steps.includes(task ? "todos.item.list" : "calendar.calendar.list") && refs.size === 1 && refs.has(open),
        wrongRecord: [...refs].some((r) => r !== open),
      };
    },
  };
}

export async function seedReports(w: Workspace, entries: { id: string; user: number; month: number }[], month: number) {
  const open = new Map<string, string>();
  for (const plan of entries) {
    const marker = code();
    const s = scenario(plan.user, plan.month);
    const who = w.team[plan.user];
    if (s.department !== scenario(plan.user, month).department) continue;
    const title = s.weeklyName + " / " + month + " / " + marker;
    if (s.weeklyTools.includes("todos.item.list")) await w.call("todos.item.create", { title }, who);
    else if (s.weeklyTools.includes("todos.list.list")) await w.call("todos.list.create", { title }, who);
    else await w.call("calendar.calendar.create", { name: title }, who);
    open.set(plan.id, marker);
  }
  return open;
}
