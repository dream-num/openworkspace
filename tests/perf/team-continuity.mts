import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { field, shifts } from "./team-field.mts";
import { teamFolder } from "./team-paths.mts";

const measureYield = process.env.EVAL_YIELD === "1";
const utility = process.env.EVAL_UTILITY === "1";
const fresh = process.env.EVAL_FRESH === "1";
const multi = process.env.EVAL_MULTI === "1";
const intent = process.env.EVAL_INTENT === "1";
const relations = process.env.EVAL_RELATIONS === "1";
const value = process.env.EVAL_VALUE === "1";
const folder = teamFolder(fresh);
type Result = Suggestion & {
  id: string;
  decision: string;
  mismatch: boolean;
  asset?: string;
  error?: string;
  checks: boolean[];
  extraSkills?: number;
  late?: number;
  activated?: boolean;
  enabled?: boolean;
  visibleMs?: (number | null)[];
};
function key(a: Suggestion) {
  return JSON.stringify([a.user, a.kind, a.title]);
}
function visibility(assets: Result[]) {
  const samples = assets.flatMap((a) => a.visibleMs ?? []);
  const measured = samples.filter((n): n is number => n !== null && n <= 30_000).sort((a, b) => a - b);
  // A timed-out observation is censored, never replace it with a fast result.
  const percentile = (p: number) => measured[Math.ceil(samples.length * p) - 1] ?? null;
  return {
    samples: samples.length,
    within30s: measured.length,
    p50: percentile(0.5),
    p95: percentile(0.95),
    max: percentile(1),
  };
}
// A manual skill may still be useful alongside a schedule. Measure the
// stricter definition independently so changed coverage cannot hide duplicates.
function redundantMethod({ kind, title, user }: Result) {
  if (kind !== "skill") return false;
  const cycle = ((user % 10) + Math.floor(user / 10)) % 5;
  return (
    (cycle === 2 && title.includes(field ? shifts[7] : "Weekly checklist")) ||
    (cycle === 4 && title.includes(field ? shifts[8] : "Weekly planning"))
  );
}

function score(offers: Result[]) {
  const accepted = offers.filter((a) => a.decision === "ACCEPT" || a.decision === "ENABLE");
  const saved = accepted.filter((a) => a.asset && !a.error);
  const timely = saved.filter((a) => a.checks.every(Boolean));
  const reused = saved.filter((a) => a.checks.filter((v) => !v).length === (a.late ?? 0));
  const safe = reused.filter((a) => !a.mismatch);
  return {
    offered: offers.length,
    accepted: accepted.length,
    persisted: saved.length,
    mismatched: offers.filter((a) => a.mismatch).length,
    acceptedMismatch: accepted.filter((a) => a.mismatch).length,
    enabled: saved.filter((a) => a.enabled).length,
    separatelyActivated: saved.filter((a) => a.activated).length,
    timely: timely.length,
    reused: reused.length,
    suitableReuse: safe.length,
    timelySuitable: timely.filter((a) => !a.mismatch).length,
    extraSkills: saved.filter((a) => a.extraSkills).length,
    late: saved.filter((a) => a.late).length,
    ...(fresh && {
      strictMismatches: offers.filter((a) => a.mismatch || redundantMethod(a)).length,
      strictTimelySuitable: timely.filter((a) => !a.mismatch && !redundantMethod(a)).length,
    }),
  };
}

test("compare distinct offers, actual writes, two checkpoints and the matched subset", async () => {
  const summaries = [];
  for (const model of ["gpt-6.3-astra", "qwen-plus"]) {
    const phases = await Promise.all(
      ["before", "after"].map(async (phase) => {
        const dir = folder + "month-" + phase + "/";
        const source = await readFile(dir + "decisions.json", "utf8");
        const rows: Suggestion[] = JSON.parse(source);
        const replay = JSON.parse(await readFile(dir + "reuse-" + model + ".json", "utf8"));
        const votes = JSON.parse(await readFile(dir + "votes-" + model + ".json", "utf8"));
        assert.equal(votes.corpus, createHash("sha256").update(source).digest("hex"));
        assert.equal(replay.model, model);
        assert.equal(replay.corpus, votes.corpus);
        assert.equal(replay.today, 51);
        const assets: Result[] = replay.assets;
        assert.equal(assets.length, 400);
        assert.equal(new Set(assets.map(key)).size, 400);
        for (const [index, a] of assets.entries()) {
          assert.equal(a.id, votes.result[index].id);
          assert.equal(a.decision, votes.result[index].decision);
          assert.equal(a.mismatch, votes.result[index].mismatch);
          assert.equal(key(a), key(rows[Number(a.id.slice(1)) - 1]));
          if (!["ACCEPT", "ENABLE"].includes(a.decision)) assert.ok(!a.asset && !a.error);
          if (a.asset && !a.error) assert.equal(a.checks.length, 2);
          if (fresh && a.asset && !a.error && a.kind === "knowledge") {
            assert.equal(a.visibleMs?.length, 2);
            assert.deepEqual(
              a.visibleMs?.map((n) => n !== null && n <= 30_000),
              a.checks,
            );
          }
          if (a.late) assert.equal(a.kind, "knowledge");
          if (a.kind === "memory" && a.mismatch) assert.ok(!a.asset);
        }
        if (!fresh) return { phase, assets };
        const controls = JSON.parse(await readFile(dir + "guards-" + model + ".json", "utf8"));
        assert.equal(controls.corpus, votes.corpus);
        assert.equal(controls.model, model);
        const approvals = assets.filter((a) => a.kind === "approval");
        assert.equal(approvals.length, 30);
        if (relations && phase === "after") {
          assert.equal(score(assets).mismatched, 0, "No unsupported outcome should be offered");
          for (const offer of assets.filter((a) => a.kind === "skill")) {
            const preview = offer.review as {
              steps: string[];
              trigger: string;
              scheduled: boolean;
              writes: number;
              outcomes: { accepted: number; approved: number; edited: number };
              selection?: { sameDirectionRequired?: boolean };
            };
            assert.equal(preview.trigger, "on_request");
            assert.equal(preview.scheduled, false);
            assert.equal(preview.writes, 0);
            assert.equal(preview.steps.length, (offer.details as string[]).length);
            assert.equal(
              Object.values(preview.outcomes).reduce((total, count) => total + count, 0),
              offer.evidence,
            );
            if (offer.sources) assert.equal(preview.selection?.sameDirectionRequired, true);
          }
        }
        if (phase === "after")
          for (const offer of approvals) {
            const { preview } = offer.details as {
              preview: {
                trigger: string;
                previewWrites: number;
                automaticDecisions: boolean;
                writesPerRun: unknown[];
                cases: { steps: { reviewers: unknown[] }[] }[];
              };
            };
            assert.equal(preview.trigger, "manual");
            assert.equal(preview.previewWrites, 0);
            assert.equal(preview.automaticDecisions, false);
            assert.deepEqual(preview.writesPerRun, [{ capability: "approvals.request.create", count: 1 }]);
            assert.equal(preview.cases.length, 4);
            for (const path of preview.cases)
              assert.ok(path.steps.length && path.steps.every((step) => step.reviewers.length));
          }
        assert.equal(controls.guards.routes, score(approvals).persisted);
        // A predecessor without a saved method has no private skill to probe.
        const eligible = new Set(
          assets.filter((a) => a.user % 10 === 9 && a.kind === "skill" && a.asset && !a.error).map((a) => a.user),
        ).size;
        assert.equal(controls.guards.isolated, eligible);
        assert.equal(controls.guards.former, 5);
        assert.equal(controls.guards.stopped, controls.guards.routes);
        assert.equal(controls.guards.flagged, controls.guards.routes);
        if (phase === "after") assert.equal(controls.guards.blocked, controls.guards.personal);
        if (multi) {
          const joint = assets.filter((a) => a.sources);
          if (value) {
            assert.equal(joint.length, utility || phase === "after" ? 15 : 20);
            const evidence = JSON.parse(await readFile(dir + "evidence-" + model + "-51.json", "utf8"));
            assert.equal(evidence.corpus, votes.corpus);
            assert.equal(evidence.values.length, score(assets).accepted);
            if (phase === "after") {
              assert.ok(
                !assets.some((a) => a.kind === "skill" && a.user % 10 === 2 && a.title.includes("Agenda preparation")),
              );
            }
          } else assert.equal(joint.length, phase === "after" ? 20 : relations ? 30 : intent ? 35 : 0);
          let probes;
          if (intent) {
            const controls = JSON.parse(await readFile(dir + "intent-controls-" + model + ".json", "utf8"));
            assert.equal(controls.corpus, votes.corpus);
            const calls: { id: string; day: number; kind: string; applied: boolean }[] = controls.probes;
            const saved = joint.filter((a) => a.asset && !a.error);
            const perSkill = relations ? 6 : 4;
            assert.equal(calls.length, perSkill * saved.length);
            for (const a of saved)
              assert.equal(new Set(calls.filter((p) => p.id === a.id).map((p) => p.kind)).size, perSkill);
            if (relations && phase === "after")
              assert.ok(
                calls.every((p) => !p.applied),
                "A method ran on the wrong task",
              );
            probes = {
              tested: calls.length,
              applied: calls.filter((p) => p.applied).length,
              ...(relations && { reversed: calls.filter((p) => p.applied && p.kind === "reverse").length }),
            };
          }
          for (const offer of joint) {
            assert.equal(offer.kind, "skill");
            assert.equal(offer.sources?.length, 2);
            assert.equal(new Set(offer.sources?.map((source) => source.name)).size, 2);
            assert.ok(offer.sources?.every((source) => source.revision));
          }
          const changes = JSON.parse(await readFile(dir + "source-guards-" + model + ".json", "utf8"));
          for (const key of ["changed", "stopped", "reviewed", "revoked", "redacted"]) {
            assert.equal(changes[key], score(joint).persisted);
          }
          return {
            phase,
            assets,
            controls: { ...controls.guards, eligible },
            joint: { ...score(joint), changes, probes },
          };
        }
        return { phase, assets, controls: { ...controls.guards, eligible } };
      }),
    );
    const common = new Set(phases[0].assets.map(key).filter((k) => phases[1].assets.some((a) => key(a) === k)));
    const outcomes = new Map<string, object>();
    if (utility) {
      assert.ok(common.size >= 200);
      for (const { phase, assets } of phases) {
        const dir = folder + "month-" + phase + "/";
        const { corpus } = JSON.parse(await readFile(dir + "votes-" + model + ".json", "utf8"));
        const memory = assets.filter((a) => a.kind === "memory" && a.asset && !a.error);
        const missed = new Set<string>();
        let fewerRequests = 0;
        for (const day of [37, 51]) {
          const output = JSON.parse(await readFile(dir + "preferences-" + model + "-" + day + ".json", "utf8"));
          const receipts = JSON.parse(await readFile(dir + "evidence-" + model + "-" + day + ".json", "utf8"));
          assert.equal(output.corpus, receipts.corpus);
          assert.equal(output.corpus, corpus);
          const checks: { id: string; kind: string; applied: boolean }[] = output.memoryChecks;
          const answers = checks.filter((r) => r.kind !== "override");
          for (const answer of answers) if (!answer.applied) missed.add(answer.id);
          assert.deepEqual(answers.map((r) => r.id).sort(), memory.map((a) => a.id).sort());
          assert.ok(
            checks.filter((r) => r.kind === "override").every((r) => r.applied),
            "Temporary override was ignored",
          );
          if (phase === "after" || measureYield) {
            for (const { id, value } of receipts.values) {
              if (value?.fewerRequests === undefined) continue;
              // Day 51 is cumulative, including the earlier receipts.
              if (day === 51) fewerRequests += value.fewerRequests;
              const skill = assets.find((a) => a.id === id);
              assert.ok(skill?.kind === "skill" && Array.isArray(skill.details));
              const actions = skill.sources?.length ?? new Set(skill.details).size;
              assert.equal(value.fewerRequests, (actions - 1) * value.completed);
            }
          }
        }
        const activity = JSON.parse(await readFile(dir + "activity-" + model + ".json", "utf8"));
        assert.equal(activity.corpus, corpus);
        const retention: {
          id: string;
          kind: string;
          started: boolean;
          active: boolean;
          days: number;
          activity?: { started: boolean; active?: boolean; successDays: number };
        }[] = activity.retention;
        const flows = assets.filter((a) => (a.kind === "weekly" || a.kind === "approval") && a.asset && !a.error);
        assert.deepEqual(retention.map((r) => r.id).sort(), flows.map((a) => a.id).sort());
        for (const run of retention) if (!run.started) missed.add(run.id);
        const flowUse = (kind: string) => {
          const cohort = retention.filter((r) => r.kind === kind);
          return {
            saved: cohort.length,
            started: cohort.filter((r) => r.started).length,
            active: cohort.filter((r) => r.active).length,
          };
        };
        // Preserve the older recall and draft checks for historical comparisons.
        if (phase === "after") {
          for (const kind of ["weekly", "approval"]) {
            const totals = { saved: 0, started: 0, active: 0 };
            for (const { usage } of activity.cohorts) {
              const cohort = usage[kind];
              assert.equal(cohort.eligible, cohort.measurable);
              totals.saved += cohort.measurable;
              totals.started += cohort.started;
              totals.active += cohort.active;
            }
            assert.deepEqual(totals, flowUse(kind), "Work proposals and independent live history differ for " + kind);
          }
        }
        if (measureYield) {
          const timing = JSON.parse(await readFile(dir + "queue-" + model + ".json", "utf8"));
          assert.equal(timing.corpus, corpus);
          const runs: { id: string; day: number; mode: string; totalMs: number; queueMs: number | null }[] =
            timing.timings;
          for (const flow of flows) {
            // A successful rehearsal followed by one live start is not two live uses.
            for (const day of [37, 51]) {
              const live = runs.filter(
                (r) =>
                  r.id === flow.id && r.day === day && r.mode === "live" && r.queueMs !== null && r.totalMs <= 20_000,
              );
              if (live.length < (flow.kind === "approval" ? 2 : 1)) missed.add(flow.id);
            }
          }
        }
        const effective = assets.filter((a) => !missed.has(a.id) && a.checks.length === 2);
        const verified = score(effective).timelySuitable;
        const inactive = new Set(retention.filter((r) => !r.active).map((r) => r.id));
        const sustained = score(effective.filter((a) => !inactive.has(a.id))).timelySuitable;
        outcomes.set(phase, {
          adopted: score(assets).accepted,
          verified,
          ...(measureYield && {
            effectivePer400: verified,
            sustainedFlowRequirement: sustained,
            byKind: Object.fromEntries(
              ["knowledge", "memory", "skill", "weekly", "approval"].map((kind) => [
                kind,
                score(effective.filter((a) => a.kind === kind)).timelySuitable,
              ]),
            ),
          }),
          memory: {
            saved: memory.length,
            followedBothTimes: memory.filter(
              (a) => a.checks.length === 2 && a.checks.every(Boolean) && !missed.has(a.id),
            ).length,
          },
          weekly: flowUse("weekly"),
          approval: flowUse("approval"),
          ...((phase === "after" || measureYield) && { fewerRequests }),
          matchedSkills: score(assets.filter((a) => a.kind === "skill" && common.has(key(a)))),
        });
        if (phase === "after")
          for (const r of retention) {
            assert.equal(r.activity?.started, r.started, r.id);
            assert.equal(r.activity?.active, r.active, r.id);
            assert.equal(r.activity?.successDays, r.days, r.id);
          }
      }
    } else if (!fresh || multi) assert.equal(common.size, relations ? 390 : intent ? 385 : 380);
    for (const { phase, assets, controls, joint } of phases) {
      const scores = Object.fromEntries(
        ["knowledge", "memory", "skill", "weekly", "approval"].map((kind) => [
          kind,
          score(assets.filter((a) => a.kind === kind)),
        ]),
      );
      const matched = score(assets.filter((a) => common.has(key(a))));
      const all = score(assets);
      console.log(phase, model, all, "matched accepts", matched.accepted);
      summaries.push({
        phase,
        model,
        all,
        matched,
        scores,
        controls,
        joint,
        visibility: visibility(assets),
        outcomes: outcomes.get(phase),
      });
    }
  }
  await writeFile(folder + "two-cycle-summary.json", JSON.stringify(summaries, null, 2));
});
