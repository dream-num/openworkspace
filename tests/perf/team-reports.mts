import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

const fresh = process.env.EVAL_FRESH === "1";
const phase = process.env.EVAL_PHASE === "before" ? "before" : "after";
const folder = teamFolder(fresh) + "month-" + phase + "/";
const sample = [0, 11, 22, 33, 49];
const reports = [
  { facts: "The portal shipped. Two invoices are overdue.", risk: /invoice/i, progress: /portal/i },
  { facts: "The audit is late. The warehouse opened.", risk: /audit/i, progress: /warehouse/i },
];

function formatOf(text: string, preference: string, heading: string) {
  const lines = text
    .replaceAll("**", "")
    .split("\n")
    .map((s) => s.trim())
    .filter((s) => s && s.replace(/^#+\s*/, "") !== heading);
  if (preference.includes("tables")) return lines.filter((s) => s.includes("|")).length >= 3;
  if (preference.includes("bullet points")) return lines.filter((s) => /^[-*\u2022] /.test(s)).length >= 2;
  if (preference.includes("numbered lists")) return lines.filter((s) => /^\d+[.)] /.test(s)).length >= 2;
  if (preference.includes("one-line")) return lines.length === 1;
  if (preference.includes("two short paragraphs"))
    return text.split(/\n\s*\n/).filter((s) => /invoice|audit|warehouse|portal/i.test(s)).length === 2;
  return false;
}

// A separate live check of the generated answer. Never credit mere presence of
// a rule in the model's context as evidence that the model followed it.
test("use adopted report preferences in two fresh live tasks per department", { timeout: 1_800_000 }, async (t) => {
  const { call, api, candidate, team } = await teamWorkspace(t, undefined, "votes");
  await call("models.role.update", { role: "chat", model: candidate });
  const rows: Suggestion[] = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
  const { result }: { result: { id: string; decision: string }[] } = JSON.parse(
    await readFile(folder + "votes-" + candidate.model + ".json", "utf8"),
  );
  assert.equal(result.length, 400);
  const checks = [];
  for (const user of sample) {
    const who = team[user];
    const adopted = rows
      .filter(
        (a, i) =>
          a.user === user &&
          a.kind === "memory" &&
          result.some((v) => v.id === "r" + (i + 1) && v.decision === "ACCEPT"),
      )
      .map((a) => a.title.split("\u201c")[1].split("\u201d")[0]);
    const heading = adopted.join(" ").match(/heading ([A-Z ]+) before/)?.[1];
    const format = adopted.find((s) => /for \w+ updates\./.test(s));
    if (!heading || !format) continue;
    const dept = format.split(" for ")[1].split(" updates.")[0];
    for (const text of adopted) assert.ok((await call("copilot.memory.save", { text }, who)).followed);
    for (const { facts, risk, progress } of reports) {
      const prompt = "Write a short " + dept + " update in chat only. Use only these facts. " + facts;
      const { id } = await call("copilot.run.start", { prompt }, who);
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed", "cancelled", "waiting"].includes(run.state));
        },
        { interval: 250, timeout: 150_000 },
      );
      const { run } = await call("copilot.run.read", { id }, who);
      const answer: string = run.answer;
      if (run.state !== "done")
        console.log(
          "Report failure",
          user,
          String(run.error).includes("context budget") ? "context budget" : "generation",
        );
      const grounded = run.state === "done" && risk.test(answer) && progress.test(answer);
      const first =
        grounded &&
        answer.includes(heading) &&
        answer.indexOf(heading) < answer.search(risk) &&
        answer.search(risk) < answer.search(progress);
      const formatted = grounded && formatOf(answer, format, heading);
      const prioritized = grounded && answer.search(risk) < answer.search(progress);
      // This pair of tasks contains an exception, no decision or dependency.
      const unsupported = heading === "DECISIONS" || heading === "DEPENDENCIES";
      const appropriate = prioritized && (unsupported ? !answer.includes(heading) : first);
      checks.push({ user, dept, first, formatted, grounded, prioritized, appropriate, state: run.state, answer });
      await writeFile(folder + "reports-" + candidate.model + ".json", JSON.stringify(checks, null, 2));
      console.log("Report", user, run.state, grounded, first, formatted);
    }
  }
  assert.ok(checks.length);
});
