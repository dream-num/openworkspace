import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { directory, months, people, request, scenario } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

test("repeat a blind quarterly ballot with matched weekly alternatives", { timeout: 10_800_000 }, async (t) => {
  const { voteBatch, candidate, call } = await teamWorkspace(t, undefined, "votes");
  await call("models.role.update", { role: "chat", model: candidate });
  const model = candidate.model;
  assert.equal(model, process.env.EVAL_REVIEWER);
  await mkdir(directory + model, { recursive: true });
  for (const round of [1, 2, 3, 4, 5, 6]) {
    for (const month of months) {
      const queue = people.filter((user) => round !== 6 || user % 10 === month);
      const failures: number[] = [];
      let done = 0;
      async function worker() {
        while (queue.length) {
          const user = queue.shift()!;
          const { prompt, choices, hash } = request(scenario(user, month));
          const file = directory + model + "/" + [month, round, user].join("-") + ".json";
          const cached = await readFile(file, "utf8").catch(() => undefined);
          if (cached) {
            const data = JSON.parse(cached);
            assert.equal(data.hash, hash);
            assert.equal(data.model, model);
          } else {
            let votes: Record<string, string> | undefined;
            for (let i = 0; i < 3 && !votes; i++) {
              try {
                votes = await voteBatch(user, prompt, choices);
              } catch {
                console.log("Retrying ballot", month, round, user, i + 1);
              }
            }
            if (!votes) {
              failures.push(user);
              continue;
            }
            await writeFile(file, JSON.stringify({ month, round, user, model, hash, votes }));
          }
          done++;
          if (done % 5 === 0) console.log("Reviewed", model, round, month, done);
        }
      }
      await Promise.all([worker(), worker(), worker()]);
      assert.deepEqual(failures, []);
    }
  }
});
