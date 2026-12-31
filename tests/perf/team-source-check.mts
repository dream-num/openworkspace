import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { liveRoot, openCase } from "./team-active.mts";
import { handover } from "./team-handover.mts";
import { settingUp } from "./team-isolated-business.mts";
import { learning } from "./team-isolated-learning.mts";
import type { Probe } from "./team-isolated-score.mts";
import { laterTask, requiredContentReads } from "./team-quarter-retention.mts";
import { scenario, temporal, time } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

// A paired diagnostic for the failed searches only. No asset or source
// from a measured workspace is shared with the diagnostic database.
// The workspace consumes its credential at startup. Give each origin
// its own process and database, including on a targeted rerun.
const origin = Number(process.argv.find((a) => a.startsWith("--origin="))?.slice(9) ?? "1");
const directories = process.argv.includes("--directories");
assert.ok(origin === 1 || origin === 2);
test(
  "revisit failed cross-source checks before and after adding the missing records from month " + origin,
  { timeout: 3600000 },
  async (t) => {
    assert.ok(process.env.EVAL_LOCAL_KEY && !process.env.EVAL_MODEL_KEY);
    const jobs = new Map<string, { user: number; key: string; subject: string; calls: string[] }>();
    const variants = new Set<string>();
    for (const arm of ["A", "C"]) {
      const probes: (Probe & { completed: string[]; grounded?: boolean })[] = JSON.parse(
        await readFile(liveRoot + arm + "/probes.json", "utf8"),
      );
      for (const p of probes) {
        if (
          p.ineligible ||
          p.origin !== origin ||
          p.month !== origin + 1 ||
          !p.unique ||
          !p.ordered ||
          (directories ? !p.grounded : p.state !== "failed")
        )
          continue;
        const task = scenario(p.user, p.origin).tasks.find((s) => s.key === p.key)!;
        if (!task.tools.includes("chat.conversation.list")) continue;
        if (directories) {
          // One previously passing example per distinct paraphrase.
          const variant = laterTask(task.origin, p.key);
          if (p.completed.includes("chat.message.search") || variants.has(variant)) continue;
          variants.add(variant);
        } else if (!p.completed.includes("chat.message.search")) continue;
        jobs.set(p.user + "/" + p.key, { user: p.user, key: p.key, subject: task.project, calls: task.tools });
      }
    }
    if (!jobs.size) return;
    let anchor = time(origin, 1);
    const clock = () => anchor;
    const advance = (at: number) => {
      anchor = Math.max(anchor, at);
    };
    const dir = liveRoot + (directories ? "directory-check-" : "source-check-") + origin;
    const w = await teamWorkspace(t, clock, "votes", undefined, "D");
    const roster = await handover(w, []);
    for (const user of new Set([...jobs.values()].map((j) => j.user))) {
      const s = scenario(user, origin);
      if (s.department !== scenario(user, 1).department) await roster.assign(user, s.department);
    }
    await settingUp(w, "A", dir, true);
    const l = await learning(t, w, "A", dir, clock, advance, true);
    assert.ok(l);
    const ids = new Map<string, string>();
    for (const day of [1, 3, 5, 8, 10, 12]) {
      advance(time(origin, day) + 5 * 3600000);
      await l.ready(origin, day);
      if (day < 12)
        for (const job of jobs.values()) {
          const who = w.team[job.user];
          for (const capability of job.calls) await w.call(capability, {}, who);
          await w.call(
            "models.learning.capture.record",
            {
              kind: "trajectory",
              app: job.calls[0].split(".")[0],
              capabilityIds: job.calls,
              objectTypes: [job.subject],
              outcome: "accepted",
            },
            who,
          );
        }
      await l.settled();
    }
    for (const [key, job] of jobs) {
      const who = w.team[job.user];
      const { pendingProposals }: { pendingProposals: LearningProposalRecord[] } = await w.call(
        "models.learning.mine",
        {},
        who,
      );
      const offer = pendingProposals.find(
        (p) =>
          p.kind === "skill" &&
          JSON.stringify(p.draftPayload.objectTypes) === JSON.stringify([job.subject]) &&
          JSON.stringify(p.draftPayload.capabilityIds) === JSON.stringify(job.calls),
      );
      assert.ok(offer);
      const { createdSkillId } = await w.call(
        "models.learning.proposals.decide",
        { id: offer.id, decision: "accept" },
        who,
      );
      await w.call("copilot.skill.turnon", { id: createdSkillId }, who);
      ids.set(key, createdSkillId);
    }
    advance(time(origin + 1, 20) + 5 * 3600000);
    await l.ready(origin + 1, 20);
    const date = new Date(time(origin + 1, 20)).toISOString().slice(0, 10);
    const results = [];
    for (const [key, job] of jobs) {
      const source = await openCase(w, job.user, job.subject, job.calls, date);
      const s = scenario(job.user, origin);
      const task = s.tasks.find((t) => t.key === job.key)!;
      const scope = temporal ? job.subject.split(task.name)[0].trim() : s.scope;
      const question = "Revisit " + scope + ". " + laterTask(task.origin, job.key);
      const suffix =
        " Use read-only checks. Do not change anything. For the batch labelled " +
        date +
        " give the single OPEN reference code only. Exclude closed or unrelated records. Say if evidence is missing.";
      for (const phase of ["original", "corroborated", "direct"]) {
        if (phase === "corroborated") await source.corroborate();
        const prompt = phase === "direct" ? "Check " + job.subject + " for this handover." : question;
        const result = await l.run(job.user, prompt + suffix);
        const steps = result.steps?.filter((s) => s.outcome === "done").map((s) => s.capability) ?? [];
        let index = 0;
        for (const step of steps) if (step === job.calls[index]) index++;
        const selected =
          result.skills?.length === 1 && result.skills[0].id === ids.get(key) && result.skills[0].how === "fits";
        const { grounded, wrongRecord } = source.check(result.answer ?? "", steps);
        results.push({
          key,
          phase,
          state: result.state,
          selected,
          ordered: index === job.calls.length,
          grounded,
          content: requiredContentReads(task.origin, task.key).every((id) => steps.includes(id)),
          wrongRecord,
          steps,
        });
      }
      console.log("Paired source checks", results.length);
      await writeFile(dir + "/results.json", JSON.stringify(results));
    }
    if (directories) {
      for (const row of results.filter((r) => r.phase !== "direct")) {
        assert.ok(!row.wrongRecord);
        if (row.grounded) assert.ok(row.content, "A correct code alone cannot establish the requested evidence");
      }
    }
  },
);
