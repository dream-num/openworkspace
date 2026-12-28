import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import test from "node:test";
import { assetValue } from "../../modules/copilot/server/asset-value.ts";
import type { Observation } from "../../modules/copilot/server/asset-value.ts";
import { field } from "./team-field.mts";
import { teamFolder } from "./team-paths.mts";

interface Receipt {
  id: string;
  value?: {
    edited?: number;
    deliveries?: number;
    priorEdits?: { tasks: number; edited: number };
    action: string;
  };
}

test(
  "recheck automatic holds against delivered drafts, including compulsory shift signatures",
  { skip: !field },
  async () => {
    const folder = teamFolder(true) + "month-after/";
    const results = [];
    for (const model of ["gpt-6.3-astra", "qwen-plus"]) {
      const read = async (name: string) => JSON.parse(await readFile(folder + name + ".json", "utf8"));
      const evidence = await read("evidence-" + model + "-51");
      const { assets, outcomes, corpus } = await read("reuse-" + model);
      assert.equal(evidence.corpus, corpus);
      const counts = {
        model,
        signatures: 0,
        heldInRun: 0,
        heldOnReview: 0,
        otherTasks: 0,
        otherEdits: 0,
        earlierTasks: 0,
        earlierEdits: 0,
      };
      for (const row of evidence.values as Receipt[]) {
        const asset = assets.find((a: { id: string }) => a.id === row.id);
        const before = row.value?.priorEdits;
        if (!before || asset.kind !== "skill") continue;
        const target = { id: asset.asset, kind: "skill" as const };
        const day = 86_400_000;
        // Re-evaluate the exact edit history, keeping simulated sends and vote
        // outcomes fixed. This pass does not call the reviewer or a tool again.
        const deliveries: Observation[] = [];
        for (const { id, event, day: date } of outcomes) {
          if (id !== row.id) continue;
          assert.ok(event === "accepted" || event === "edited");
          deliveries.push({
            ...target,
            revision: 1,
            output: id + "/" + date,
            at: date * day,
            result: "completed",
            delivery: event === "edited" ? "edited" : "unchanged",
          });
        }
        const decision = assetValue(target, "1", deliveries, 51 * day, false, before);
        assert.equal(decision?.edited, row.value?.edited);
        assert.equal(decision?.deliveries, row.value?.deliveries);
        assert.equal(decision?.corrected, 0);
        assert.equal(decision?.action, "keep");
        if (asset.user % 10 === 6) {
          counts.signatures++;
          assert.equal(decision?.edited, 2);
          if (row.value?.action === "update") counts.heldInRun++;
          if (decision?.action !== "keep") counts.heldOnReview++;
        } else {
          counts.otherTasks += deliveries.length;
          counts.otherEdits += decision?.edited ?? 0;
          counts.earlierTasks += before.tasks;
          counts.earlierEdits += before.edited;
        }
      }
      assert.ok(counts.signatures > 0);
      results.push(counts);
    }
    await writeFile(teamFolder(true) + "edit-review.json", JSON.stringify(results, null, 2) + "\n");
  },
);
