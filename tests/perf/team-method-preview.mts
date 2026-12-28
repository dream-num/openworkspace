import assert from "node:assert/strict";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Keep every first-pass decision. A clarification experiment changes only
// the server's description of when a method runs and re-rates all skills.
test("isolate the on-demand explanation on the same private skill offers", { timeout: 300_000 }, async (t) => {
  assert.equal(process.env.EVAL_YIELD, "1");
  const folder = teamFolder(true) + "month-after/";
  const data = await mkdtemp(join(tmpdir(), "workspace-method-preview-"));
  t.after(() => removeTestDirectory(data));
  await cp(folder + "seed", data, { recursive: true });
  const { start } = JSON.parse(await readFile(folder + "work.json", "utf8"));
  const origin = Date.now();
  const clock = () => start + 29 * 86_400_000 + 3_600_000 + Date.now() - origin;
  const { call, team } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
  const rows: Suggestion[] = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
  let changed = 0;
  for (const [user, person] of team.entries()) {
    const skills = rows.filter((r) => r.user === user && r.kind === "skill");
    if (!skills.length) continue;
    const { proposals } = await call("models.learning.proposals.list", { status: "proposed" }, person);
    for (const skill of skills) {
      const match = proposals.find((p: { title: string }) => p.title === skill.title);
      const { application, ...original } = match.draftPayload.methodPreview;
      assert.equal(application.mode, "on_demand_skill");
      assert.deepEqual(original, skill.review);
      skill.review = match.draftPayload.methodPreview;
      changed++;
    }
  }
  assert.equal(changed, 196);
  await writeFile(folder + "method-preview.json", JSON.stringify(rows));
});
