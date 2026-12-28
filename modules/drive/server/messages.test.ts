import assert from "node:assert/strict";
import { test } from "node:test";
import { compareCatalogs } from "@open-workspace/intl/messages";
import { moduleMessages, productLocalization } from "@open-workspace/server-core/localization";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";

test("Drive reports unavailable approval categories in the request language", async () => {
  assert.deepEqual(await compareCatalogs(english, chinese), []);
  const messages = moduleMessages(english, { "zh-CN": chinese });
  const key = "drive.approvals.categoryUnavailable";
  for (const [uiLocale, catalog] of [
    ["en-US", english],
    ["zh-CN", chinese],
  ] as const) {
    const t = await messages({ localization: { ...productLocalization, uiLocale } });
    assert.equal(t(key), catalog[key]);
  }
});
