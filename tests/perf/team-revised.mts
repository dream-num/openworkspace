import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";

test("replace all skill decisions and retain every other choice for a full new replay", async () => {
  assert.equal(process.env.EVAL_YIELD, "1");
  assert.equal(process.env.EVAL_REVISED, undefined);
  const folder = teamFolder(true) + "month-after/";
  const target = teamFolder(true) + "revised/month-after/";
  const model = process.env.EVAL_REVIEWER;
  assert.ok(model === "gpt-6.3-astra" || model === "qwen-plus");
  const hash = (text: string) => createHash("sha256").update(text).digest("hex");
  const source = await readFile(folder + "decisions.json", "utf8");
  const revision = await readFile(folder + "method-preview.json", "utf8");
  const rows: Suggestion[] = JSON.parse(revision);
  const previous: Suggestion[] = JSON.parse(source);
  const original = JSON.parse(await readFile(folder + "votes-" + model + ".json", "utf8"));
  const corrected = JSON.parse(await readFile(folder + "method-votes-" + model + ".json", "utf8"));
  assert.equal(original.corpus, hash(source));
  assert.equal(corrected.corpus, hash(revision));
  assert.equal(original.model, model);
  assert.equal(corrected.model, model);
  assert.equal(rows.length, 400);
  assert.equal(corrected.result.length, 196);
  const result = rows.map((row, i) => {
    const first = original.result[i];
    assert.equal(first.id, "r" + (i + 1));
    if (row.kind !== "skill") {
      assert.deepEqual(row, previous[i]);
      return first;
    }
    const { application, ...review } = row.review as { application: { mode: string } };
    assert.equal(application.mode, "on_demand_skill");
    assert.deepEqual({ ...row, review }, previous[i]);
    const next = corrected.result.find((v: { id: string }) => v.id === first.id);
    assert.equal(next.profile, first.profile);
    assert.equal(next.mismatch, first.mismatch);
    return next;
  });
  await mkdir(target, { recursive: true });
  await writeFile(target + "decisions.json", revision);
  await writeFile(target + "work.json", await readFile(folder + "work.json"));
  await writeFile(target + "votes-" + model + ".json", JSON.stringify({ corpus: hash(revision), model, result }));
});
