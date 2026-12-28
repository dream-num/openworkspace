import assert from "node:assert/strict";
import { test } from "node:test";
import type { WorkspaceError } from "@open-workspace/core/errors";
import { deriveContext } from "@open-workspace/intl/context";
import { changedRefusal, policyRefusal, privilegeRefusal } from "./refusals.ts";

/** Something only a program can read: an id with dots, or a setting's key. */
const internal = /[a-z]\w*\.[a-z]\w*/i;
const reader = (uiLocale: string) => ({
  localization: deriveContext({ uiLocale, formatLocale: uiLocale, timeZone: "UTC" }).context,
});
const [english, chinese] = [reader("en-US"), reader("zh-CN")];

test("a refusal is a sentence in its reader's language, and what a program needs stands beside it", async () => {
  const refusals: [WorkspaceError, WorkspaceError][] = [
    [await privilegeRefusal(english, ["people.manage"]), await privilegeRefusal(chinese, ["people.manage"])],
    [
      await privilegeRefusal(english, ["people.manage"], "department"),
      await privilegeRefusal(chinese, ["people.manage"], "department"),
    ],
    [
      await privilegeRefusal(english, ["people.manage"], "member"),
      await privilegeRefusal(chinese, ["people.manage"], "member"),
    ],
    [await policyRefusal(english, "sites.publicPublishing"), await policyRefusal(chinese, "sites.publicPublishing")],
    [await changedRefusal(english, "sites.project.get", 4), await changedRefusal(chinese, "sites.project.get", 4)],
  ];
  assert.equal(new Set(refusals.map(([error]) => error.message)).size, refusals.length);
  for (const [inEnglish, inChinese] of refusals) {
    assert.doesNotMatch(inEnglish.message, internal);
    assert.doesNotMatch(inChinese.message, internal);
    assert.match(inChinese.message, /[\u4e00-\u9fff]/);
    // Everything but the sentence is the same in every language.
    const { message: _english, ...told } = inEnglish.toBody();
    const { message: _chinese, ...same } = inChinese.toBody();
    assert.deepEqual(told, same);
  }
  const [[privilege], , , [policy], [changed]] = refusals.map((pair) => pair.map((error) => error.toBody()));
  assert.deepEqual(
    [privilege.code, privilege.detail],
    ["forbidden", { resolution: "ask_admin", privileges: ["people.manage"] }],
  );
  assert.deepEqual(
    [policy.code, policy.detail],
    ["forbidden", { resolution: "forbidden_by_policy", rule: "sites.publicPublishing", level: "organization" }],
  );
  assert.deepEqual(
    [changed.code, changed.detail, changed.hintCapabilities],
    ["conflict", { version: 4 }, ["sites.project.get"]],
  );
  assert.equal((await changedRefusal(english, "chat.agent.get")).toBody().detail, undefined);
});
