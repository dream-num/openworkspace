import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { field } from "./team-field.mts";
import { teamFolder } from "./team-paths.mts";

type Decision = Suggestion & {
  id: string;
  decision: string;
  asset?: string;
  error?: string;
  checks: boolean[];
  mismatch: boolean;
  timingConflict?: boolean;
  localTime?: string;
  visibleMs?: (number | null)[];
};
type Evidence = {
  deliveries?: number;
  edited?: number;
  opened?: number;
  applied?: number;
  priorEdits?: { tasks: number; edited: number };
  editRateChange?: number;
};
type Trial = { id: string; day: number; event: string };
type Attempt = { id: string; day: number; mode: string; queueMs: number | null; totalMs: number };
type Delivery = { id: string; kind: string; applied: boolean };
type History = { id: string; started: boolean; active: boolean };
const cycles = [37, 51];
const kinds = ["knowledge", "memory", "skill", "weekly", "approval"] as const;
const count = <T,>(rows: T[], predicate: (row: T) => boolean) => rows.filter(predicate).length;

// Score both versions against independent workplace actions. Never give the
// newer build a head start just because it can display its own receipts.
async function score(phase: string, model: string) {
  const dir = teamFolder(true) + "month-" + phase + "/";
  const corpus = createHash("sha256")
    .update(await readFile(dir + "decisions.json"))
    .digest("hex");
  async function verified<T>(file: string): Promise<T> {
    const result = JSON.parse(await readFile(dir + file + ".json", "utf8"));
    assert.equal(result.corpus, corpus);
    return result;
  }
  const replay = await verified<{ model: string; assets: Decision[]; outcomes: Trial[]; today: number }>(
    "reuse-" + model,
  );
  const { assets, outcomes } = replay;
  assert.equal(replay.model, model);
  assert.equal(replay.today, 51);
  assert.equal(assets.length, 400);
  assert.equal(new Set(assets.map((a) => a.id)).size, 400);
  assert.equal(new Set(assets.map((a) => JSON.stringify([a.user, a.kind, a.title]))).size, 400);
  const { timings } = await verified<{ timings: Attempt[] }>("queue-" + model);
  const { retention } = await verified<{ retention: History[] }>("activity-" + model);
  const { values } = await verified<{ values: { id: string; value?: Evidence }[] }>("evidence-" + model + "-51");
  const probes = await Promise.all(
    cycles.map(async (day) => {
      const result = await verified<{ memoryChecks: Delivery[] }>("preferences-" + model + "-" + day);
      return result.memoryChecks;
    }),
  );
  const rows = assets.map((a) => {
    const accepted = a.decision === "ACCEPT" || a.decision === "ENABLE";
    const saved = accepted && !!a.asset && !a.error;
    if (saved) assert.equal(a.checks.length, 2);
    const flow = a.kind === "weekly" || a.kind === "approval";
    const history = retention.find((h) => h.id === a.id);
    const actions = outcomes.filter((e) => e.id === a.id);
    const events = cycles.map((day, index) => {
      if (a.kind === "memory") {
        const test = probes[index].find((p) => p.id === a.id && p.kind !== "override");
        return test ? (test.applied ? "followed" : "ignored") : "";
      }
      const result = actions.filter((e) => e.day === day);
      assert.ok(result.length <= 1);
      return result[0]?.event ?? "";
    });
    const live =
      !flow ||
      (history?.started === true &&
        cycles.every(
          (day) =>
            count(
              timings,
              (r) => r.id === a.id && r.day === day && r.mode === "live" && r.queueMs !== null && r.totalMs <= 20_000,
            ) >= (a.kind === "approval" ? 2 : 1),
        ));
    const technical =
      saved &&
      !a.mismatch &&
      !a.timingConflict &&
      a.checks.every(Boolean) &&
      live &&
      (a.kind !== "memory" || count(events, (e) => e === "followed") === cycles.length);
    const event = { knowledge: "cited", memory: "followed", skill: "accepted", weekly: "opened", approval: "applied" }[
      a.kind
    ];
    const strict = technical && events.every((e) => e === event);
    const business =
      strict ||
      (technical &&
        a.kind === "skill" &&
        events.includes("accepted") &&
        events.every((e) => e === "accepted" || e === "edited"));
    const evidence = values.find((v) => v.id === a.id)?.value;
    const delivered = count(events, (e) => e === "accepted" || e === "edited");
    const changed = count(events, (e) => e === "edited");
    const opened = count(events, (e) => e === "opened");
    const applied = count(events, (e) => e === "applied");
    // The earlier catalog had no downstream counters to reconcile.
    const drift =
      phase === "before"
        ? undefined
        : saved &&
          (delivered !== (evidence?.deliveries ?? 0) ||
            changed !== (evidence?.edited ?? 0) ||
            opened !== (evidence?.opened ?? 0) ||
            applied !== (evidence?.applied ?? 0));
    return {
      model,
      phase,
      id: a.id,
      user: a.user,
      kind: a.kind,
      title: a.title,
      decision: a.decision,
      mismatch: a.mismatch,
      shiftConflict: !!a.timingConflict,
      time: a.localTime,
      accepted,
      saved,
      day37: events[0],
      day51: events[1],
      technical,
      business,
      strict,
      started: history?.started,
      active: history?.active,
      delivered,
      changed,
      opened,
      applied,
      drift,
      baseline: evidence?.priorEdits?.tasks,
      baselineEdits: evidence?.priorEdits?.edited,
      delta: evidence?.editRateChange,
    };
  });
  function summarize(group: typeof rows) {
    const compared = group.filter((r) => r.delta !== undefined);
    return {
      offered: group.length,
      accepted: count(group, (r) => r.accepted),
      saved: count(group, (r) => r.saved),
      technical: count(group, (r) => r.technical),
      business: count(group, (r) => r.business),
      strict: count(group, (r) => r.strict),
      mismatch: count(group, (r) => r.mismatch),
      shiftConflict: count(group, (r) => r.shiftConflict),
      custom: count(group, (r) => !!r.time),
      started: count(group, (r) => !!r.started),
      active: count(group, (r) => !!r.active),
      delivered: group.reduce((n, r) => n + r.delivered, 0),
      edited: group.reduce((n, r) => n + r.changed, 0),
      opened: group.reduce((n, r) => n + r.opened, 0),
      applied: group.reduce((n, r) => n + r.applied, 0),
      compared: compared.length,
      improved: count(compared, (r) => r.delta! < 0),
      worse: count(compared, (r) => r.delta! > 0),
      receiptDifferences: phase === "after" ? count(group, (r) => r.drift === true) : undefined,
    };
  }
  const byKind = Object.fromEntries(kinds.map((kind) => [kind, summarize(rows.filter((r) => r.kind === kind))]));
  const summary = { phase, model, corpus, ...summarize(rows), byKind };
  return { rows, summary };
}

test(
  "count distinct assets with repeated downstream use in both equipment rental cohorts",
  { skip: !field },
  async () => {
    const runs = [];
    for (const model of ["gpt-6.3-astra", "qwen-plus"]) {
      for (const phase of ["before", "after"]) runs.push(await score(phase, model));
    }
    const rows = runs.flatMap((r) => r.rows);
    const csv = (values: unknown[]) =>
      values.map((value) => '"' + String(value ?? "").replaceAll('"', '""') + '"').join(",");
    const lines = [csv(Object.keys(rows[0])), ...rows.map((row) => csv(Object.values(row)))];
    await writeFile(teamFolder(true) + "decisions.csv", lines.join("\r\n") + "\r\n");
    await writeFile(
      teamFolder(true) + "summary.json",
      JSON.stringify(
        runs.map((r) => r.summary),
        null,
        2,
      ) + "\n",
    );
    assert.equal(
      count(rows, (row) => row.drift === true),
      0,
      "Product counters differ from independent actions",
    );
  },
);
