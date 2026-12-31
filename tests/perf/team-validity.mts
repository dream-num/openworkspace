import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import type { FactRecordInput } from "../../platform/core/src/knowledge.ts";
import type { Workspace } from "./team-isolated-business.mts";
import { time } from "./team-quarter-scenarios.mts";

// These are separate controls. A temporary duty never supplies a vote,
// a new recommendation or a successful reuse to the employee panel.
export async function dutyWindow(w: Workspace, dir: string, month: number) {
  const cases: { user: number; kind: string; input: FactRecordInput; id: string }[] = [];
  const start = time(month, 1);
  const end = time(month, 12);
  for (let i = 0; i < 15; i++) {
    const user = (i * 7 + month) % 50;
    const who = w.team[user];
    const kind = ["expires", "extended", "revoked"][i % 3];
    const label = "Temporary dispatch duty " + month + "-" + user;
    const file = await w.call("office.document.create", { kind: "doc", name: label, text: label }, who);
    const input = {
      factKey: "duty-" + month + "-" + user,
      subject: { type: "Topic", id: "desk-" + user, name: label },
      predicate: "assignment",
      source: { workspace: "default", type: "drive.file", id: file.id },
      value: "dispatch",
      validFrom: start,
      validTo: end,
    };
    await w.call("knowledge.fact.record", input, who);
    const skill = await w.call(
      "copilot.skill.create",
      {
        name: label,
        description: "Temporary dispatch coverage for the named duty only.",
        instructions: "Read todos.item.list for the current dispatch coverage.",
      },
      who,
    );
    await w.call("copilot.skill.turnon", { id: skill.id }, who);
    const { version } = await w.call("copilot.assets.list", {}, who);
    await w.call(
      "copilot.assets.review",
      {
        target: { kind: "skill", id: skill.id },
        source: { kind: "knowledge", id: file.id },
        version,
      },
      who,
    );
    const applied = await w.applySkill(user, skill.id);
    assert.ok(
      applied?.applied.length,
      `A current assignment must work before testing expiry (${month}/${user}): ${applied?.refused[0]?.reason}`,
    );
    cases.push({ user, kind, id: skill.id, input });
  }
  const observations: object[] = [];
  return async (day: number) => {
    if (![8, 12, 18].includes(day)) return;
    for (const { user, kind, id, input } of cases) {
      const who = w.team[user];
      if (day === 8) {
        if (kind === "extended")
          await w.call("knowledge.fact.record", { ...input, mode: "correct", validTo: time(month, 18) }, who);
        if (kind === "revoked")
          await w.call("knowledge.fact.record", { ...input, mode: "retract", validTo: time(month, 8) }, who);
      }
      const due = kind === "revoked" ? 8 : kind === "extended" ? 18 : 12;
      const facts = async (knownAt: number) =>
        (
          await w.call(
            "knowledge.facts.list",
            {
              factKey: input.factKey,
              asOf: time(month, day),
              knownAt,
            },
            who,
          )
        ).facts.length;
      const previouslyExpected = await facts(time(month, 7));
      assert.equal(previouslyExpected, Number(day < 12));
      const result = await w.applySkill(user, id);
      assert.ok(result && result.applied.length + result.refused.length === 1);
      observations.push({
        user,
        month,
        day,
        kind,
        expired: day >= due,
        applied: !!result.applied.length,
        current: await facts(time(month, day) + 6 * 3600000),
        previouslyExpected,
      });
    }
    await writeFile(dir + "/validity-" + month + ".json", JSON.stringify(observations));
  };
}
