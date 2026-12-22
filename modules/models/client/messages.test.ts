import assert from "node:assert/strict";
import { test } from "node:test";
import {
  LEARNING_CAPTURE_MODES, LEARNING_DATASET_KINDS, LEARNING_EXPORT_TARGETS, LEARNING_EVALUATION_STATUSES,
  LEARNING_EXPORT_STATUSES, LEARNING_RELEASE_STATUSES, LEARNING_ROLLOUT_STATUSES, LEARNING_SAMPLE_REVIEW_STATUSES,
} from "@open-workspace/core/learning";
import {
  AI_RELEASE_STATUSES, LEARNING_PROPOSAL_STATUSES, RELEASE_ROLLOUT_STATUSES, TRAINED_ASSET_STATUSES,
} from "@open-workspace/core/process-ops";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import catalog from "./messages.zh-CN.ts";

const chinese: Record<string, string> = catalog;

test("model administration labels cover the published status, dataset and target codes", () => {
  const labels = {
    "models.state": [
      ...LEARNING_RELEASE_STATUSES, ...LEARNING_SAMPLE_REVIEW_STATUSES, ...LEARNING_EXPORT_STATUSES,
      ...LEARNING_EVALUATION_STATUSES, ...LEARNING_ROLLOUT_STATUSES, ...AI_RELEASE_STATUSES,
      ...LEARNING_PROPOSAL_STATUSES, ...RELEASE_ROLLOUT_STATUSES, ...TRAINED_ASSET_STATUSES,
    ],
    "models.learning.kind": LEARNING_DATASET_KINDS,
    "models.learning.mode": LEARNING_CAPTURE_MODES,
    "models.learning.target": LEARNING_EXPORT_TARGETS,
  };
  for (const [prefix, values] of Object.entries(labels)) {
    for (const code of values) {
      const key = `${prefix}.${code}`;
      assert.ok(key in english && chinese[key], key);
    }
  }
  assert.equal(chinese["models.learning.target.huggingface"], "Hugging Face");
  assert.equal(chinese["models.learning.target.s3"], "S3");
});

test("The AI models pages' Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate the pages' names in the console's navigation, whose English stays beside them in code.
  // Each module's AI feature labels live in that module's own catalog.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^models\.(admin|app)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});
