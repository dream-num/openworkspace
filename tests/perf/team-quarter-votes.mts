import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import { retentionBallot } from "./team-quarter-retention.mts";
import { adaptive, directory, employee, months, people, request, scenario } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

test("repeat a blind quarterly ballot with matched weekly alternatives", { timeout: 10_800_000 }, async (t) => {
  const { voteBatch, candidate, call } = await teamWorkspace(t, undefined, "votes");
  await call("models.role.update", { role: "chat", model: candidate });
  const model = candidate.model;
  assert.equal(model, process.env.EVAL_REVIEWER);
  const retention = adaptive && process.argv.includes("--retention");
  const folder = directory + (retention ? "return-" : employee ? "employee-" : "") + model;
  await mkdir(folder, { recursive: true });
  for (const round of retention ? [1, 2, 3, 4, 5] : [1, 2, 3, 4, 5, 6]) {
    for (const month of retention ? [3] : months) {
      const queue = people.filter((user) => round !== 6 || user % 10 === month);
      const failures: number[] = [];
      let done = 0;
      async function worker() {
        while (queue.length) {
          const user = queue.shift()!;
          const { prompt, choices, hash } = retention ? retentionBallot(user) : request(scenario(user, month));
          const file = folder + "/" + [month, round, user].join("-") + ".json";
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
              } catch (error) {
                const code = error && typeof error === "object" && "code" in error ? String(error.code) : "";
                console.log(
                  "Retrying ballot",
                  month,
                  round,
                  user,
                  i + 1,
                  /^[a-zA-Z_]{1,30}$/.test(code) ? code : "unavailable",
                );
                if (i < 2) await new Promise((resolve) => setTimeout(resolve, 2000 * (i + 1)));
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
