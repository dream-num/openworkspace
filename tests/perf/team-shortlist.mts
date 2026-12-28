import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import type { Suggestion } from "./team-decisions.mts";

export interface Rank {
  id: string;
  ranking?: { score: number; preference: number; results: number };
}
export const identity = (row: Suggestion) => JSON.stringify([row.user, row.kind, row.title]);
const tie = (row: Suggestion) =>
  createHash("sha256")
    .update(JSON.stringify([row.user, row.title]))
    .digest("hex");

// Allocate exactly the original number of slots for each employee and type.
// Read neither reviewers nor future trials. Tie breaks are fixed before use.
export async function freeze(folder: string, destination: string, corpus: string, rows: Suggestion[], scores: Rank[]) {
  const baseline: Suggestion[] = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
  assert.equal(new Set(baseline.map(identity)).size, 400);
  const keys = new Set(baseline.map(identity));
  const groups = new Map<string, { id: string; score: number; tie: string; sources: boolean; before: boolean }[]>();
  assert.equal(scores.length, rows.length);
  for (const [i, row] of rows.entries()) {
    const id = "r" + (i + 1);
    assert.equal(scores[i].id, id);
    const rank = scores[i].ranking;
    if (row.kind === "skill" || row.kind === "approval" || row.kind === "weekly")
      assert.ok(Number.isFinite(rank?.score), id);
    const key = [row.user, row.kind].join(":");
    const items = groups.get(key) ?? [];
    items.push({ id, score: rank?.score ?? 0, sources: !!row.sources, tie: tie(row), before: keys.has(identity(row)) });
    groups.set(key, items);
  }
  const before: string[] = [],
    after: string[] = [];
  for (const items of groups.values()) {
    const original = items.filter((r) => r.before);
    before.push(...original.map((r) => r.id));
    items.sort(
      (a, b) => b.score - a.score || Number(b.sources) - Number(a.sources) || a.tie.localeCompare(b.tie, "en"),
    );
    after.push(...items.slice(0, original.length).map((r) => r.id));
  }
  for (const ids of [before, after]) assert.equal(new Set(ids).size, 400);
  const ranking = scores.map((item) => ({ id: item.id, ranking: item.ranking }));
  await writeFile(destination + "selection.json", JSON.stringify({ corpus, before, after, ranking }, null, 2));
  console.log("Frozen slots changed", after.filter((id) => !before.includes(id)).length);
}
