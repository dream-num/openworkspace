import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";

const phase = process.env.EVAL_PHASE;
if (phase) assert.ok(phase === "before" || phase === "after");
const fresh = process.env.EVAL_FRESH === "1";
const folder = teamFolder(fresh) + (phase ? "month-" + phase + "/" : "");
const models = ["gpt-6.3-astra", "qwen-plus"];
interface Vote {
  id: string;
  decision: string;
  mismatch: boolean;
  profile: string;
}
interface Ballot {
  corpus: string;
  model: string;
  result: Vote[];
}
interface Preview {
  templateVersion: number;
  policyCheck?: unknown;
  trigger: string;
  previewWrites: number;
  automaticDecisions: boolean;
  writesPerRun: unknown[];
  cases: {
    formValues: { cost: number; risk: string };
    steps: { mode: string; reviewers: { userId: string }[] }[];
  }[];
}

function checkRoute({ details, user, evidence }: Suggestion) {
  const { preview, needsReview } = details as { preview: Preview; needsReview?: boolean };
  if (fresh && needsReview) {
    assert.ok(!preview);
    return;
  }
  assert.equal(evidence, 8);
  assert.equal(preview.trigger, "manual");
  assert.equal(preview.previewWrites, 0);
  assert.equal(preview.automaticDecisions, false);
  if (phase === "after" && process.env.EVAL_GUARDED === "1")
    assert.deepEqual(preview.policyCheck, {
      beforeEverySubmission: true,
      expectedTemplateVersion: preview.templateVersion,
      requireHumanReview: true,
      onRouteMismatch: "stopForReview",
    });
  assert.deepEqual(preview.writesPerRun, [{ capability: "approvals.request.create", count: 1 }]);
  const dept = Math.floor(user / 10);
  const limit = (dept + 1) * 1000;
  const seen = new Set<string>();
  for (const {
    formValues: { cost, risk },
    steps,
  } of preview.cases) {
    seen.add(cost + "/" + risk);
    const flags = Number(cost > limit) + Number(risk === "high");
    const roles = [[6], [7, 8], [9]].slice(0, flags + 1);
    assert.deepEqual(
      steps.map((s) => s.mode),
      roles.map((r) => (r.length === 2 ? "all" : "any_one")),
    );
    assert.deepEqual(
      steps.map((s) => s.reviewers.map((r) => r.userId).sort()),
      roles.map((ids) => ids.map((id) => "analyst" + (dept * 10 + id - 1)).sort()),
    );
  }
  assert.equal(preview.cases.length, 4);
  assert.deepEqual(seen, new Set([limit, limit + 1].flatMap((n) => [n + "/normal", n + "/high"])));
}

// Run team-decisions.mts once without credentials. Run team-votes.mts once
// per provider against that snapshot, then run this check without credentials.
// EVAL_APPROVAL_ONLY=1 on team-votes.mts saves an independent control file.
// A larger denominator is useful only if both reviewers saw the same proposals.
// Neither a skipped vote nor a second rating of an item increases the sample count.
test("compare complete ballots for one frozen month", async () => {
  const source = await readFile(folder + "decisions.json", "utf8");
  const hash = createHash("sha256").update(source).digest("hex");
  const rows: Suggestion[] = JSON.parse(source);
  assert.equal(rows.length, 400);
  assert.equal(new Set(rows.map((row) => row.user)).size, 50);
  assert.equal(new Set(rows.map((row) => [row.user, row.kind, row.title].join("/"))).size, rows.length);
  const routes = rows.filter((r) => r.kind === "approval");
  assert.equal(routes.length, 30);
  routes.forEach(checkRoute);
  if (phase === "after" && process.env.EVAL_GUARDED === "1")
    for (const row of rows.filter((x) => x.kind === "skill")) {
      const method = row.review as { days: string[]; scope: string; enabledOnSave: boolean; readOnly: boolean };
      assert.ok(new Set(method.days).size >= 3);
      assert.equal(method.scope, "personal");
      assert.ok(method.readOnly && method.enabledOnSave === false);
    }
  const ballots = await Promise.all(
    models.map(async (model) => {
      const ballot: Ballot = JSON.parse(await readFile(folder + "votes-" + model + ".json", "utf8"));
      assert.equal(ballot.model, model);
      assert.equal(ballot.corpus, hash);
      assert.equal(ballot.result.length, rows.length);
      const votes = new Map(ballot.result.map((v) => [v.id, v]));
      assert.equal(votes.size, rows.length);
      return votes;
    }),
  );
  const pairs = rows.map(({ kind }, i) => {
    const [local, ali] = ballots.map((votes) => votes.get("r" + (i + 1)));
    assert.ok(local && ali);
    assert.equal(local.profile, ali.profile);
    assert.equal(local.mismatch, ali.mismatch);
    for (const vote of [local, ali]) {
      assert.ok(
        ["ACCEPT", "DECLINE", "UNSURE"].includes(vote.decision) ||
          (vote.decision === "ENABLE" && ["weekly", "approval"].includes(kind)),
      );
    }
    return { kind, mismatch: local.mismatch, local: local.decision, ali: ali.decision };
  });
  const accepted = (vote: string) => vote === "ENABLE" || vote === "ACCEPT";
  const summary = ["all", "knowledge", "memory", "skill", "weekly", "approval"].map((kind) => {
    const set = pairs.filter((r) => kind === "all" || r.kind === kind);
    const scores = (key: "local" | "ali") => ({
      accept: set.filter((r) => accepted(r[key])).length,
      enable: set.filter((r) => r[key] === "ENABLE").length,
      unsure: set.filter((r) => r[key] === "UNSURE").length,
      conflict: set.filter((r) => r.mismatch && accepted(r[key])).length,
      missed: set.filter((r) => !r.mismatch && !accepted(r[key])).length,
    });
    return {
      kind,
      count: set.length,
      mismatch: set.filter((r) => r.mismatch).length,
      local: scores("local"),
      ali: scores("ali"),
      different: set.filter((r) => r.local !== r.ali).length,
      split: set.filter((r) => accepted(r.local) !== accepted(r.ali)).length,
    };
  });
  console.log(JSON.stringify(summary));
  const titles = new Set(rows.map((row) => row.title)).size;
  await writeFile(folder + "decision-summary.json", JSON.stringify({ hash, models, titles, summary }, null, 2));
});
