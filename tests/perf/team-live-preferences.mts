import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import { teamFolder } from "./team-paths.mts";
import { preferenceCase } from "./team-preferences.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Exercise final text from the configured provider, independent of monthly votes.
test("check personal report preferences on live answers and temporary overrides", { timeout: 900_000 }, async (t) => {
  const { call, api, team, candidate } = await teamWorkspace(t, undefined, "votes");
  for (const role of ["chat", "fast"]) await call("models.role.update", { role, model: candidate });
  const notes = [
    ...["RISKS", "ALERTS", "BLOCKERS", "NEXT STEPS", "COSTS", "DECISIONS", "DEPENDENCIES", "LOSSES"].map(
      (heading) => "I prefer the heading " + heading + " before regular updates.",
    ),
    ...["tables", "bullet points", "numbered lists", "two short paragraphs", "a one-line summary"].map(
      (format) => "I prefer " + format + " for Finance updates.",
    ),
    "I prefer a short conclusion for Partner reviews.",
  ];
  const results: { index: number; kind: string; state: string; valid: boolean }[] = [];
  const jobs = notes.map((text, index) => async () => {
    const viewer = team[index];
    await call("copilot.agent.get", {}, viewer);
    const note = await call("copilot.memory.save", { text }, viewer);
    assert.ok(note.followed);
    const check = async (kind: string, prompt: string, matches: (body: string) => boolean) => {
      const { id } = await call("copilot.run.start", { prompt }, viewer);
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed", "cancelled", "waiting"].includes(run.state));
        },
        { interval: 250, timeout: 240_000 },
      );
      const { run } = await call("copilot.run.read", { id }, viewer);
      results.push({
        index,
        kind,
        state: run.state,
        valid: run.state === "done" && matches(String(run.answer ?? "").trim()),
      });
      console.log("Preference check", results.length, kind, run.state);
    };
    const probe = preferenceCase(text, "cycle " + index + ".");
    await check(probe.key, probe.prompt, probe.matches);
    if ([8, 9, 10].includes(index)) {
      await check(
        "override",
        probe.prompt.replace(" in chat only", " without headings in chat only"),
        (answer) => answer === probe.facts,
      );
      await check(
        "other team",
        probe.prompt.replace("Finance update", "Research update"),
        (answer) => answer === probe.facts,
      );
    }
    if ([2, 5, 6].includes(index)) {
      const facts = "The audit is late. The ledger is balanced.";
      await check("unsupported heading", probe.prompt.replace(probe.facts, facts), (answer) => answer === facts);
    }
  });
  await Promise.all(
    Array.from({ length: 2 }, async () => {
      while (jobs.length) await jobs.shift()!();
    }),
  );
  const folder = teamFolder(true) + "month-" + process.env.EVAL_PHASE + "/";
  await writeFile(folder + "live-preferences-" + candidate.model + ".json", JSON.stringify(results));
  console.log(candidate.model, results.filter((r) => r.valid).length, "of", results.length);
});
