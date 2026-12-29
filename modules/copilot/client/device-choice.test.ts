import assert from "node:assert/strict";
import { test } from "node:test";
import { ruledVersion } from "@open-workspace/copilot-contracts";
import type { DeviceAllowance, DeviceVersionRule, DeviceView } from "@open-workspace/copilot-contracts";
import {
  choose,
  chosen,
  isWithin,
  levelOf,
  levelsOf,
  levelWord,
  obstacle,
  rightsOf,
  ruleVersion,
  trouble,
  unruleVersion,
} from "./device-choice.ts";

const models: DeviceView["models"] = [
  {
    id: "large",
    name: "Large",
    efforts: ["low", "medium", "high"],
    effort: "medium",
    speeds: [{ id: "fast", name: "Fast" }],
    preset: true,
  },
  { id: "small", name: "Small", efforts: ["low", "medium"], effort: "low" },
  { id: "plain", name: "Plain" },
];
const allowed: DeviceAllowance = {
  agents: ["codex"],
  reach: "read",
  changes: false,
  outside: false,
  remote: true,
  asks: "outside",
  versions: [],
};
const device = { remote: true, online: true, models, choice: {} } as unknown as DeviceView;

test("a connected program answers with its own defaults until its person chooses", () => {
  assert.deepEqual(chosen(device), { model: models[0], effort: "medium", speed: undefined });
  // A program that did not say what it takes by itself is not said to take the first of its list.
  assert.deepEqual(chosen({ models: models.slice(1), choice: {} }), {});
  assert.deepEqual(chosen({ models: [], choice: { model: "large" } }), {});
  // What the program no longer offers is not sent on as if it did.
  assert.deepEqual(chosen({ models, choice: { model: "gone", effort: "extreme", speed: "gone" } }), {
    model: models[0],
    effort: "medium",
    speed: undefined,
  });
});

test("a change keeps what the new model offers too, and leaves the program's defaults out", () => {
  assert.deepEqual(choose(device, { effort: "high" }), { effort: "high" });
  assert.deepEqual(choose({ models, choice: { effort: "high", speed: "fast" } }, { model: "small" }), {
    model: "small",
  });
  assert.deepEqual(choose({ models, choice: { model: "small", effort: "medium" } }, { model: "large" }), {});
  assert.deepEqual(choose({ models, choice: { model: "small" } }, { model: "plain" }), { model: "plain" });
  assert.deepEqual(choose(device, { speed: "fast" }), { speed: "fast" });
  assert.deepEqual(choose({ models, choice: { speed: "fast", effort: "low" } }, { speed: null }), { effort: "low" });
  assert.deepEqual(choose({ models: [], choice: {} }, { effort: "high" }), {});
});

test("the page says first what is furthest from working", () => {
  assert.equal(obstacle(device, allowed), undefined);
  assert.equal(obstacle({ ...device, online: false }, allowed), "offline");
  assert.equal(obstacle({ ...device, online: false, remote: false }, allowed), "person");
  assert.equal(obstacle({ ...device, remote: false }, { ...allowed, remote: false }), "organization");
  assert.equal(obstacle({ ...device, remote: false, problem: "signed_out" }, allowed), "signed_out");
  // One that has a key instead of a sign-in is not signed out.
  assert.equal(obstacle({ ...device, agent: "deepseek", problem: "signed_out" }, allowed), "no_key");
  assert.equal(obstacle({ ...device, agent: "deepseek", problem: "missing" }, allowed), "missing");
  assert.equal(obstacle({ ...device, problem: "missing", refused: true }, allowed), "refused");
  assert.equal(obstacle(device, undefined), "refused");
  assert.equal(obstacle({ ...device, stopped: true, untested: true, problem: "failed" }, allowed), "stopped");
  // A version nobody tried answers as long as it can be held to reading. One that cannot does not start.
  assert.equal(obstacle({ ...device, untested: true }, allowed), undefined);
  assert.equal(obstacle({ ...device, untested: true, problem: "failed" }, allowed), "untested");
  assert.equal(obstacle({ ...device, untested: true, problem: "signed_out" }, allowed), "signed_out");
  // On its own computer it works without being let start from elsewhere.
  assert.equal(trouble({ ...device, remote: false, online: false }, allowed), undefined);
});

test("what a program may do on its computer is one choice, and each includes the one before it", () => {
  for (const level of ["read", "changes", "outside"] as const) assert.equal(levelOf(rightsOf(level)), level);
  assert.deepEqual(rightsOf("outside"), { changes: true, outside: true });
  assert.ok(isWithin("read", "read") && isWithin("changes", "outside") && !isWithin("outside", "changes"));
});

test("the last choice is the person's own terminal, and the only one of a program that cannot be held to less", () => {
  const rights = { changes: true, outside: true };
  assert.equal(levelWord("outside", { outside: true, asks: "outside" }), "terminal");
  // Where the organization has every step asked for, the program stays in its sandbox.
  assert.equal(levelWord("outside", { outside: true, asks: "always" }), "outside");
  assert.equal(levelWord("changes", { outside: true, asks: "outside" }), "changes");
  assert.deepEqual(levelsOf({ agent: "codex", ...rights }, rights), ["read", "changes", "outside"]);
  assert.deepEqual(levelsOf({ agent: "codex", changes: false, outside: false }, { changes: true, outside: false }), [
    "read",
    "changes",
  ]);
  assert.deepEqual(levelsOf({ agent: "gemini", ...rights }, rights), ["outside"]);
});

test("a new version is allowed with its series, a faulty one stopped alone, and either is taken back", () => {
  const claude: DeviceVersionRule = { agent: "claude", version: "2.2", allow: true };
  const allowedNow = ruleVersion([claude], "codex", "0.190.2-alpha.1", "allow");
  assert.deepEqual(allowedNow, [claude, { agent: "codex", version: "0.190", allow: true }]);
  // Allowed again, there is one word on it and not two.
  assert.deepEqual(ruleVersion(allowedNow, "codex", "0.190.4", "allow"), allowedNow);
  const stopped = ruleVersion(allowedNow, "codex", "0.190.4", "stop");
  assert.deepEqual(
    [ruledVersion(stopped, "codex", "0.190.4"), ruledVersion(stopped, "codex", "0.190.5")],
    [false, true],
  );
  assert.deepEqual(ruleVersion(stopped, "codex", "0.190.4", "stop"), stopped);
  assert.deepEqual(unruleVersion(stopped, "codex", "0.190.4"), allowedNow);
  assert.deepEqual(unruleVersion(allowedNow, "codex", "0.190.4"), [claude]);
  assert.deepEqual(unruleVersion([claude], "codex", "0.190.4"), [claude]);
});
