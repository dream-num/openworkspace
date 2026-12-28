import assert from "node:assert/strict";
import { cp, mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { classifyDelivery } from "../../platform/core/src/learning.ts";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

type Score = { score: number; preference: number; results: number };
const rank = (p: LearningProposalRecord) => p.draftPayload.recommendation as Score;

// Keep this intervention out of the blind month. Advance a separate copy
// of the same fixture, with real choices and real chat deliveries.
test("owner feedback changes future ordering only after comparable work", async (t) => {
  assert.equal(process.env.EVAL_SELECTION, "1");
  const folder = teamFolder(true) + "month-after/";
  const data = await mkdtemp(join(tmpdir(), "workspace-feedback-"));
  t.after(() => removeTestDirectory(data));
  await cp(folder + "seed", data, { recursive: true });
  const { start, rooms } = JSON.parse(await readFile(folder + "work.json", "utf8"));
  const origin = Date.now();
  let day = 30;
  const clock = () => start + (day - 1) * 86_400_000 + 3_600_000 + Date.now() - origin;
  const { team, api, call, replay, names } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
  const list = async (user: number) => {
    const { proposals }: { proposals: LearningProposalRecord[] } = await call(
      "models.learning.proposals.list",
      { status: "proposed" },
      team[user],
    );
    const skills = proposals.filter((p) => p.kind === "skill");
    assert.ok(skills.every((p, i) => !i || rank(skills[i - 1]).score >= rank(p).score));
    return skills.filter((p) => p.draftPayload.app === "todos");
  };
  const spoof = await api.capability(
    "models.learning.capture.record",
    {
      kind: "ai_outcome",
      app: "models",
      capabilityIds: ["models.learning.proposals.decide"],
      objectTypes: ["proposal-signal:fake"],
      outcome: "accepted",
      audience: "private",
    },
    team[0],
  );
  assert.ok(spoof.status >= 400 && spoof.status < 500);
  // This fixture has two corrected manual routines and one weekly routine.
  // Give the scheduled worker a clean manual peer with the same ordered steps.
  const related = "Warehouse exception check";
  const steps = ["todos.list.list", "chat.conversation.list", "todos.item.list"];
  for (day of [30, 31, 32]) {
    for (const user of [0, 14]) {
      for (const step of steps) await call(step, {}, team[user]);
      await call(
        "models.learning.capture.record",
        { kind: "trajectory", app: "todos", capabilityIds: steps, objectTypes: [related], outcome: "accepted" },
        team[user],
      );
    }
  }
  day = 33;
  const isRelated = (p: LearningProposalRecord) => p.title.includes(related);
  for (const i of [0, 14]) {
    await t.waitFor(async () => assert.ok((await list(i)).some(isRelated)), { interval: 500, timeout: 90000 });
  }
  const original = await list(0);
  const peers = await list(14);
  const controlled = (p: LearningProposalRecord) => !isRelated(p) && p.draftPayload.recurringDay === undefined;
  assert.equal(peers.filter(controlled).length, 2);
  for (const p of peers.filter(controlled))
    await call("models.learning.proposals.decide", { id: p.id, decision: "decline" }, team[14]);
  const rejected = await list(14);
  assert.ok(rank(rejected.find(isRelated)!).preference < 0);
  for (const other of rejected.filter((p) => !isRelated(p))) assert.equal(rank(other).preference, 0);
  assert.deepEqual((await list(0)).map(rank), original.map(rank));
  const method = original.find((p) => controlled(p) && (p.draftPayload.capabilityIds as string[]).length === 3)!;
  const accept = async (id: string) =>
    (await call("models.learning.proposals.decide", { id, decision: "accept" }, team[0])).createdSkillId;
  const saved = await accept(method.id);
  assert.ok((await list(0)).every((p) => rank(p).preference === 0));
  await accept(original.find((p) => controlled(p) && p.id !== method.id)!.id);
  await call("copilot.skill.turnon", { id: saved }, team[0]);
  const remaining = await list(0);
  const candidate = remaining.find(isRelated)!;
  assert.ok(rank(candidate).preference > 0 && rank(candidate).results === 0);
  const interaction = {
    kind: "ai_outcome",
    app: "chat",
    audience: "private",
    sourceResourceType: "copilot.run",
    sourceResourceId: "invalid",
    outcome: "edited",
    objectTypes: ["draft_sent:format"],
  };
  for (const change of [
    { outcome: "accepted" },
    { objectTypes: ["draft_sent:invalid"] },
    { objectTypes: ["draft_sent:format", "draft_sent:business"] },
    { audience: "org_wide" },
    { app: "automation" },
  ]) {
    const response = await api.capability("models.learning.capture.record", { ...interaction, ...change }, team[0]);
    assert.ok(response.status >= 400 && response.status < 500);
  }
  for (const iteration of [1, 2, 3, 4]) {
    day = 33 + iteration;
    const prompt = method.title.replace(/^Skill for /, "").split(" workflow")[0] + " for batch " + day + "-0.";
    const text = "Shift " + day + ". Confirm the next handover with the depot.";
    await replay!("gpt-4.1", [
      ...(method.draftPayload.capabilityIds as string[]).map((id) => ({
        promptIncludes: prompt,
        toolCalls: [{ name: id.replaceAll(".", "_"), arguments: {} }],
      })),
      { promptIncludes: prompt, text },
    ]);
    const { id } = await call("copilot.run.start", { prompt }, team[0]);
    await t.waitFor(async () => assert.equal((await api.database.copilot.run("default", id))?.state, "done"), {
      interval: 100,
      timeout: 30_000,
    });
    const { run } = await call("copilot.run.read", { id }, team[0]);
    assert.ok(run.skills.some((s: { id: string; how: string }) => s.id === saved && s.how === "fits"));
    const sent =
      iteration === 1
        ? text.replace(". ", ".\n")
        : iteration === 2
          ? text + "\n" + names[0]
          : text.replace(String(day), String(day + 1));
    const change = classifyDelivery(run.answer, sent, names[0]);
    assert.equal(change, iteration === 1 ? "format" : iteration === 2 ? "signature" : "business");
    await call("chat.message.send", { conversation: rooms[0], text: sent }, team[0]);
    await call(
      "models.learning.capture.record",
      {
        kind: "ai_outcome",
        app: "chat",
        audience: "private",
        sourceResourceType: "copilot.run",
        sourceResourceId: id,
        objectTypes: ["draft_sent:" + change],
        outcome: "edited",
      },
      team[0],
    );
    const next = await list(0);
    for (const p of next.filter((p) => p.draftPayload.recurringDay !== undefined))
      assert.deepEqual([rank(p).preference, rank(p).results], [0, 0]);
    const retained = next.find((p) => p.id === candidate.id);
    assert.ok(retained);
    console.log("Owner adjustment", day, rank(retained).preference, rank(retained).results);
    if (iteration === 2) assert.ok(rank(retained).results > 0);
    else if (iteration === 4) assert.ok(rank(retained).results < 0);
    else assert.equal(rank(retained).results, 0);
  }
  await call("models.learning.optout.set", { structureOptOut: true }, team[0]);
  assert.deepEqual(await list(0), []);
});
