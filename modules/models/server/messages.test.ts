import assert from "node:assert/strict";
import { test } from "node:test";
import { deriveContext } from "@open-workspace/intl/context";
import { compareCatalogs } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import { guardrailMeasures } from "./process-ops.ts";
import { refusalMessages } from "./refusals.ts";

test("server messages have matching Chinese translations and ICU arguments (GLB-021)", async () => {
  assert.deepEqual(await compareCatalogs(english, chinese), []);
});

test("the notice of a rollout taken back has a word for each measure, its value and its limit", async () => {
  const writers = await Promise.all(
    ["en-US", "zh-CN", "de-DE"].map((locale) =>
      refusalMessages({
        localization: deriveContext({ uiLocale: locale, formatLocale: locale, timeZone: "UTC" }).context,
      }),
    ),
  );
  for (const t of writers) {
    const written = Object.entries(guardrailMeasures).map(([measure, kind]) => {
      const text = t(`models.release.guardrail.breach.${kind}`, {
        measure,
        value: 0.255,
        limit: 0.2,
        scope: "rollout",
        process: "",
      });
      assert.ok(!text.includes(measure), text);
      return text;
    });
    assert.equal(new Set(written).size, written.length);
  }
  const [english, chinese, german] = writers.map((t) =>
    t("models.release.guardrail.breach.share", {
      measure: "firstPassYield",
      value: 0.6249,
      limit: 0.7,
      scope: "process",
      process: "Expense review",
    }),
  );
  assert.equal(english, "First-pass yield \u00b7 Expense review: 62.5% (limit 70%)");
  assert.equal(chinese, "\u4e00\u6b21\u901a\u8fc7\u7387 \u00b7 Expense review\uff1a62.5%\uff08\u9650\u503c 70%\uff09");
  assert.equal(german, "Erstdurchlaufquote \u00b7 Expense review: 62,5\u00a0% (Grenzwert 70\u00a0%)");
});
