import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { copyFile, cp, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { methodEffort } from "../../modules/models/server/method-scope.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";

type Review = { id: string; decision: string; profile: string; mismatch: boolean };

// Reuse only untouched groups. Every skill in an affected person's review
// saw the new context and must use the second ballot, including declines.
test("reconcile a revised preview with unchanged groups for a full independent replay", async () => {
  assert.equal(process.env.EVAL_UTILITY, "1");
  assert.notEqual(process.env.EVAL_BOUND, "1");
  const model = process.env.EVAL_REVIEWER;
  assert.ok(model === "qwen-plus" || model === "gpt-6.3-astra");
  const folder = teamFolder(true);
  const dir = folder + "month-after/";
  const next = folder + "bound/month-after/";
  const before = folder + "bound/month-before/";
  await mkdir(next, { recursive: true });
  await mkdir(before, { recursive: true });
  for (const file of await readdir(folder + "month-before/")) {
    if (file.endsWith(".json")) await copyFile(folder + "month-before/" + file, before + file);
  }
  const source = await readFile(dir + "decisions.json", "utf8");
  const prior = JSON.parse(await readFile(dir + "votes-" + model + ".json", "utf8"));
  const revised = JSON.parse(await readFile(dir + "source-preview-" + model + ".json", "utf8"));
  const hash = (value: string) => createHash("sha256").update(value).digest("hex");
  assert.equal(prior.corpus, hash(source));
  assert.equal(revised.corpus, prior.corpus);
  assert.equal(prior.model, model);
  assert.equal(revised.model, model);
  const rows: Suggestion[] = JSON.parse(source);
  const paired = new Set(rows.filter((row) => row.sources).map((row) => row.user));
  assert.equal(paired.size, 15);
  const affected = rows.flatMap((a, i) => (paired.has(a.user) && a.kind === "skill" ? ["r" + (i + 1)] : []));
  assert.deepEqual(
    revised.result.map((vote: Review) => vote.id),
    affected,
  );
  const result: Review[] = prior.result.map((item: Review) => {
    const update = revised.result.find((entry: Review) => entry.id === item.id);
    if (!update) return item;
    assert.equal(item.profile, update.profile);
    assert.equal(item.mismatch, update.mismatch);
    return update;
  });
  assert.equal(new Set(result.map((v) => v.id)).size, 400);
  for (const row of rows)
    if (row.sources) {
      const review = row.review as { effort: ReturnType<typeof methodEffort>; evidence: { stepsPerUse: number } };
      review.effort = methodEffort(row.details as string[], row.sources.length);
      review.evidence.stepsPerUse = review.effort.distinctActions;
    }
  const body = JSON.stringify(rows, null, 2);
  if (!(await readdir(next)).includes("seed")) {
    await cp(dir + "seed", next + "seed", { recursive: true });
    for (const file of ["available.json", "work.json"]) await copyFile(dir + file, next + file);
    await writeFile(next + "decisions.json", body);
  }
  assert.equal(await readFile(next + "decisions.json", "utf8"), body);
  await copyFile(dir + "live-preferences-" + model + ".json", next + "live-preferences-" + model + ".json");
  await writeFile(next + "votes-" + model + ".json", JSON.stringify({ model, corpus: hash(body), result, affected }));
  console.log("Re-reviewed", affected.length, "of", result.length);
});
