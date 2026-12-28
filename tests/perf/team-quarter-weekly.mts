import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { directory, months, quiet, weeklyBallot } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

test("compare weekly decisions without competing versions of the same offer", { timeout: 3_600_000 }, async (t) => {
  assert.ok(quiet);
  const { candidate, voteBatch, call } = await teamWorkspace(t, undefined, "votes");
  const model = candidate.model;
  assert.equal(model, process.env.EVAL_REVIEWER);
  await call("models.role.update", { role: "chat", model: candidate });
  const path = directory + "weekly-" + model + "/";
  await mkdir(path, { recursive: true });
  let count = 0;
  for (const round of [1, 2, 3, 4, 5]) {
    for (const month of months) {
      async function evaluate(group: number) {
        const first = (round + month + group) % 2 === 0;
        for (const preview of [first, !first]) {
          const { users, prompt, choices, hash } = weeklyBallot(month, group, preview);
          const file = path + [month, round, group, Number(preview)].join("-") + ".json";
          const cached = await readFile(file, "utf8").catch(() => undefined);
          if (cached) {
            const saved = JSON.parse(cached);
            assert.deepEqual([saved.hash, saved.model, saved.round, saved.preview], [hash, model, round, preview]);
          } else {
            let votes: Record<string, string> | undefined;
            for (let attempt = 1; attempt <= 3 && !votes; attempt++) {
              try {
                votes = await voteBatch(users[0], prompt, choices);
              } catch {
                console.log("Retry weekly", round, month, group, attempt);
              }
            }
            assert.ok(votes);
            await writeFile(file, JSON.stringify({ model, month, round, group, preview, users, hash, votes }));
          }
          count += users.length;
        }
      }
      await Promise.all([0, 1, 2].map(evaluate));
      console.log("Reviewed weekly", model, round, month, count);
    }
  }
  assert.equal(count, 1500);
});
