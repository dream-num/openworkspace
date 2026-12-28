import assert from "node:assert/strict";
import { test } from "node:test";
import {
  agentApps,
  APPOINTMENT_RULES,
  appointingCapabilities,
  HOST_ACT_RULES,
  MEETING_POLICY_RULES,
  SPACE_ACT_RULES,
  SPACE_POLICY_RULES,
  speakingCapabilities,
} from "@open-workspace/copilot-contracts";
import { translateSettings } from "@open-workspace/core/configuration";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { WorkspaceError } from "@open-workspace/core/errors";
import { memoryConfig } from "@open-workspace/server-core/config/memory";
import { sealedSecrets } from "@open-workspace/server-core/config/secrets";
import { createConfiguration } from "@open-workspace/server-core/config/service";
import { productLocalization } from "@open-workspace/server-core/localization";
import { createPolicy, policySettings } from "./policy.ts";
import settingsTranslations from "./settings.translations.ts";

/* The agent's rules at four levels (decision 0042; WSA-011, WSA-060 to WSA-064): composition, autonomy, explanation. */

const as = (id: string): ExecutionContext => ({
  workspace: "acme",
  role: "member",
  actor: { id, name: id, kind: "person" },
  scopes: ["read", "write"],
  channel: "http",
  requestId: "r",
});
const effects: Record<string, "none" | "write" | "external" | "destructive"> = {
  "office.sheet.read": "none",
  "office.sheet.write": "write",
  "chat.message.send": "write",
  "drive.file.trash": "destructive",
  "modelsfixture.text.summarize": "external",
};

function setup(deployment: Record<string, string | boolean> = {}, groups: Record<string, string[]> = {}) {
  const repository = memoryConfig();
  const configuration = createConfiguration({
    definitions: translateSettings(policySettings, settingsTranslations),
    repository,
    secrets: sealedSecrets(repository, Buffer.alloc(32)),
    deployment: {
      values: new Map(
        Object.entries(deployment).map(([key, value]) => [key, { value, source: "environment" as const }]),
      ),
      unknown: [],
    },
    groupsOf: async (_organization, user) => groups[user] ?? [],
  });
  const change = (
    key: string,
    scope: "organization" | "group" | "user",
    at: { group?: string; user?: string },
    value: unknown,
    lock?: string,
  ) =>
    configuration.change(
      key,
      scope,
      { organization: "acme", ...at },
      { value, expectedVersion: 0, actor: "admin", ...(lock ? { lock } : {}) },
    );
  // Bob's agent works on its own: no request of his says which language he reads.
  const policy = createPolicy(configuration, (capability) => effects[capability], {
    localize: async ({ user }) => ({ ...productLocalization, uiLocale: user === "bob" ? "zh-CN" : "en-US" }),
    groupNames: async (_workspace, ids) =>
      new Map(
        ids
          .filter((id) => id !== "g-gone")
          .map((id) => [id, { ops: "Operations", sales: "Sales", "g-legal": "Legal" }[id] ?? id]),
      ),
  });
  return { policy, change };
}

test("a person's agent has For me until they choose, within what the levels above leave, and a fixed level overrides their choice (WSA-011, WAT-05)", async () => {
  const { policy, change } = setup();
  assert.deepEqual(await policy.autonomy(as("ada")), { value: "forMe", level: "default" });
  const chose = await policy.change(as("ada"), "copilot.agentAutonomy", "forMeAndOthers", 0);
  assert.deepEqual([chose.value, chose.level, chose.own], ["forMeAndOthers", "person", "forMeAndOthers"]);
  // A ceiling the organization sets, without a lock, narrows the choice; a person who chose nothing keeps For me.
  await change("copilot.agentAutonomy", "organization", {}, "forMe");
  assert.deepEqual((await policy.autonomy(as("ada"))).value, "forMe");
  assert.deepEqual(await policy.autonomy(as("bob")), { value: "forMe", level: "organization" });
  // Fixed at Suggest: Ada's own choice is overridden, with why, and only Suggest is left to choose.
  const { policy: fixed, change: fix } = setup();
  await fixed.change(as("ada"), "copilot.agentAutonomy", "forMe", 0);
  await fix("copilot.agentAutonomy", "organization", {}, "suggest", "Pilot: propose everything.");
  const rule = (await fixed.rules(as("ada"))).find((entry) => entry.key === "copilot.agentAutonomy")!;
  assert.deepEqual(
    [rule.value, rule.level, rule.own, rule.overridden, rule.locked],
    ["suggest", "organization", "forMe", true, { level: "organization", reason: "Pilot: propose everything." }],
  );
  assert.deepEqual(
    rule.choices.map((choice) => choice.available),
    [true, false, false],
  );
  await assert.rejects(fixed.change(as("ada"), "copilot.agentAutonomy", "forMe", 1), /Locked by the organization/);
  // Suggest asks before every change and still reads directly.
  assert.equal((await fixed.explain(as("ada"), "office.sheet.write")).decision, "ask");
  assert.equal((await fixed.explain(as("ada"), "office.sheet.read")).decision, "allowed");
});

test("the strictest rule wins across the levels and across a person's groups, and each says where it comes from (WSA-062, WSA-064, WAT-22)", async () => {
  const { policy, change } = setup(
    { "copilot.agentOutsideMail": "forbidden" },
    { ada: ["sales", "projects"], grace: ["projects"] },
  );
  await change("copilot.agentSpeaksChat", "group", { group: "sales" }, "forbidden");
  await change("copilot.agentSpeaksChat", "group", { group: "projects" }, "allowed");
  await change("copilot.agentDestructiveActions", "organization", {}, "ask", "Deleting is always asked.");
  const posting = await policy.explain(as("ada"), "chat.message.send");
  assert.deepEqual(
    [posting.decision, posting.rule.key, posting.rule.level, posting.rule.groups],
    ["forbidden", "copilot.agentSpeaksChat", "group", ["sales"]],
  );
  // Grace is only in Projects: posting is not forbidden for her agent, and For me asks first.
  assert.deepEqual([(await policy.explain(as("grace"), "chat.message.send")).decision], ["ask"]);
  const deleting = await policy.explain(as("ada"), "drive.file.trash");
  assert.deepEqual(
    [deleting.decision, deleting.rule.key, deleting.rule.level, deleting.rule.locked?.reason],
    ["ask", "copilot.agentDestructiveActions", "organization", "Deleting is always asked."],
  );
  // A capability not installed here is explained from what the rules know of it.
  const mail = await policy.explain(as("ada"), "mail.message.send");
  assert.deepEqual(
    [mail.installed, mail.effect, mail.decision, mail.rule.key, mail.rule.level],
    [false, "external", "forbidden", "copilot.agentOutsideMail", "deployment"],
  );
  assert.equal(
    mail.because,
    "The agent may not call it. “Agent mail outside the organization” is “Forbidden”, set by the deployment.",
  );
  // Nothing the person sets loosens a rule above: outside mail is not offered, with why (WAT-23).
  const outside = (await policy.rules(as("ada"))).find((entry) => entry.key === "copilot.agentOutsideMail")!;
  assert.deepEqual(outside.choices, [
    { value: "forbidden", available: true },
    { value: "ask", available: false, reason: "The deployment forbids it." },
    { value: "allowed", available: false, reason: "The deployment forbids it." },
  ]);
  await assert.rejects(policy.change(as("ada"), "copilot.agentSpeaksChat", "allowed", 0), /forbids it|allows at most/);
  await assert.rejects(policy.change(as("ada"), "copilot.notARule", "allowed", 0), /not a rule/);
});

test("rule choices and refusals follow the reader, preserving identifiers and administrator notes (WSA-062, GLB-019)", async () => {
  const { policy, change } = setup({ "copilot.agentOutsideMail": "forbidden" }, { ada: ["ops"] });
  const note = "OpenAI / Microsoft 365 {policy}";
  await change("copilot.agentAppDrive", "group", { group: "ops" }, "read");
  await change("copilot.agentAutonomy", "organization", {}, "suggest", note);
  const english = await policy.rules(as("ada"));
  for (const [uiLocale, blocked, limit, locked] of [
    [
      "en-US",
      "The deployment forbids it.",
      "The group Operations allows at most “Read only”.",
      "Locked by the organization: ",
    ],
    ["zh-CN", "部署禁止此操作。", "Operations 群组最多允许“只读”。", "组织已锁定："],
    [
      "ja-JP",
      "デプロイ環境で禁止されています。",
      "グループ「Operations」で許可される上限は「読み取り専用」です。",
      "組織によりロックされています：",
    ],
  ] as const) {
    const context = { ...as("ada"), localization: { ...productLocalization, uiLocale } };
    const rules = await policy.rules(context);
    const choices = (list: typeof rules) =>
      list.map(({ key, value, choices }) => [key, value, choices.map((option) => [option.value, option.available])]);
    assert.deepEqual(choices(rules), choices(english));
    const reason = (key: string, value: string) =>
      rules.find((rule) => rule.key === key)?.choices.find((choice) => choice.value === value)?.reason;
    assert.equal(reason("copilot.agentOutsideMail", "ask"), blocked);
    assert.equal(reason("copilot.agentAppDrive", "change"), limit);
    assert.equal(reason("copilot.agentAutonomy", "forMe"), locked + note);
    await assert.rejects(policy.change(context, "copilot.agentOutsideMail", "ask", 0), (error: WorkspaceError) => {
      assert.ok(error.message.includes(blocked));
      // The person reads the rule's name; a program reads which rule and value beside it.
      assert.doesNotMatch(error.message, /copilot\./);
      assert.deepEqual(error.toBody().detail, { fields: ["value"], key: "copilot.agentOutsideMail", value: "ask" });
      return true;
    });
  }
});

test("why the agent asks or may not is a sentence in its person's language, with the rule's key beside it for programs (WSA-064, GLB-019)", async () => {
  const { policy, change } = setup({}, { ada: ["sales"], grace: ["g-gone"] });
  const reading = (id: string, uiLocale: string): ExecutionContext => ({
    ...as(id),
    localization: { ...productLocalization, uiLocale },
  });
  const say = async (id: string, uiLocale: string, capability: string) => {
    const { decision, rule, because } = await policy.decide(reading(id, uiLocale), {
      id: capability,
      effect: effects[capability],
    });
    return [decision, rule.key, rule.level, because];
  };
  assert.deepEqual(await say("ada", "en-US", "chat.message.send"), [
    "ask",
    "copilot.agentAutonomy",
    "default",
    "The agent asks first. “Agent autonomy” is “For me”, set by the workspace default.",
  ]);
  assert.deepEqual(await say("ada", "zh-CN", "chat.message.send"), [
    "ask",
    "copilot.agentAutonomy",
    "default",
    "智能体会先询问。“智能体自主权限”为“只为我执行”（来源：工作区默认值）。",
  ]);
  assert.deepEqual(await say("ada", "en-US", "drive.file.trash"), [
    "ask",
    "copilot.agentDestructiveActions",
    "default",
    "It cannot be undone. The agent asks first. “Agent actions that cannot be undone” is “Ask first”, set by the workspace default.",
  ]);
  // A group is named as people call it, never by its id, also when it is gone.
  await change("copilot.agentSpeaksChat", "group", { group: "sales" }, "forbidden", "Sales writes its own messages.");
  await change("copilot.agentSpeaksChat", "group", { group: "g-gone" }, "forbidden");
  assert.deepEqual(await say("ada", "en-US", "chat.message.send"), [
    "forbidden",
    "copilot.agentSpeaksChat",
    "group",
    "The agent’s rules forbid this. “Agent speaking in Chat” is “Forbidden”, set by the group Sales and locked. Do not try it again.",
  ]);
  assert.deepEqual(await say("grace", "zh-CN", "chat.message.send"), [
    "forbidden",
    "copilot.agentSpeaksChat",
    "group",
    "智能体的规则禁止此操作。“智能体代发聊天消息的权限”为“禁止”（来源：群组）。请勿重试。",
  ]);
  // Work on its own has no request of its person's: their saved language is looked up.
  assert.match(
    (await policy.explain(as("bob"), "chat.message.send")).because,
    /^智能体会先询问使用者本人。“智能体自主权限”为“只为我执行”/,
  );
});

test("no rule of the agent names its key or a raw value to a person, in either language", async () => {
  for (const [person, locale] of [
    ["ada", "en-US"],
    ["bob", "zh-CN"],
  ] as const) {
    const context = { ...as(person), localization: { ...productLocalization, uiLocale: locale } };
    const capabilities = [
      "office.sheet.read",
      "office.sheet.write",
      "modelsfixture.text.summarize",
      "drive.file.trash",
      "mail.message.send",
      "forms.response.submit",
      ...agentApps.map((app) => `${app}.thing.read`),
      ...Object.keys(speakingCapabilities),
      ...Object.keys(appointingCapabilities),
      ...Object.keys(HOST_ACT_RULES),
      ...Object.keys(SPACE_ACT_RULES),
      "meet.listening.set",
      "chat.agent.mode.set",
    ];
    // One act each rule is asked about, so that the rule decides it once it is stricter than the others.
    const acts = new Map<string, string>();
    for (const capability of capabilities)
      for (const { key } of (await setup().policy.explain(context, capability)).rules)
        if (!acts.has(key)) acts.set(key, capability);
    const said: string[] = [],
      decided = new Set<string>();
    for (const definition of policySettings.filter(({ key }) => acts.has(key))) {
      for (const value of definition.type === "boolean" ? [false, true] : definition.options!) {
        const { policy, change } = setup();
        await change(definition.key, "organization", {}, value, "Pilot").catch(() => undefined);
        const explained = await policy.explain(context, acts.get(definition.key)!);
        decided.add(explained.rule.key);
        said.push(
          explained.because,
          (await policy.decide(context, { id: explained.capability, effect: explained.effect })).because,
        );
      }
    }
    assert.deepEqual(
      [...acts.keys()].filter((key) => !decided.has(key)),
      [],
      "every rule decided something",
    );
    const { policy, change } = setup();
    for (const key of [
      ...Object.values(APPOINTMENT_RULES),
      MEETING_POLICY_RULES.hear,
      MEETING_POLICY_RULES.hearWithGuests,
      SPACE_POLICY_RULES.managedMode,
      SPACE_POLICY_RULES.organizationAgent,
    ]) {
      await change(key, "organization", {}, false);
    }
    for (const role of Object.keys(APPOINTMENT_RULES) as (keyof typeof APPOINTMENT_RULES)[])
      said.push((await policy.appointing("acme", person, role))!.because);
    const hearing = await policy.hearing("acme", person),
      space = await policy.space("acme", person);
    said.push(hearing.because!, hearing.guestsBecause!, space.managedBecause!, space.organizationBecause!);
    for (const sentence of new Set(said)) {
      assert.doesNotMatch(
        sentence,
        /copilot\.|undefined|\{|“(?:suggest|forMe|forMeAndOthers|forbidden|ask|allowed|off|read|change|never|free|true|false)”/,
        sentence,
      );
      if (locale === "zh-CN") assert.doesNotMatch(sentence.replace(/Chat|Mail/g, ""), /[A-Za-z]{3,}/, sentence);
    }
  }
});

test("an app's rule holds for its capabilities and Drive's for the editors' files, and gives the authorization service its limit (WSA-061, WAT-24)", async () => {
  const { policy, change } = setup();
  assert.deepEqual(await policy.appLimit(as("ada"), "drive"), {
    access: "change",
    rule: "copilot.agentAppDrive",
    level: "default",
  });
  assert.deepEqual(await policy.appLimit(as("ada"), "modelsfixture"), { access: "change" });
  await change("copilot.agentAppDrive", "organization", {}, "read");
  assert.deepEqual(await policy.appLimit(as("ada"), "drive"), {
    access: "read",
    rule: "copilot.agentAppDrive",
    level: "organization",
  });
  const writing = await policy.explain(as("ada"), "office.sheet.write");
  assert.deepEqual(
    [writing.decision, writing.rule.key, writing.rule.level],
    ["forbidden", "copilot.agentAppDrive", "organization"],
  );
  assert.equal((await policy.explain(as("ada"), "office.sheet.read")).decision, "allowed");
  assert.equal(await policy.memory(as("ada")), true);
  await change("copilot.agentMemory", "organization", {}, false);
  assert.equal(await policy.memory(as("ada")), false);
});

test("4-level meeting hosting and space managing rules strictly narrow and explain themselves (AGH-030, HAT-16)", async () => {
  const { policy, change } = setup({}, { ada: ["g-legal", "g-eng"], grace: ["g-eng"] });
  // Organization sets remove participant to never and locks it.
  await change(
    "copilot.agentHostRemoveParticipant",
    "organization",
    {},
    "never",
    "Hosts remove participants in person.",
  );
  const removeRule = await policy.delegationMost("acme", "ada", "host", "rtc.participant.remove");
  assert.equal(removeRule?.ruling, "never");
  assert.deepEqual(removeRule?.rule, { key: "copilot.agentHostRemoveParticipant", level: "organization" });
  assert.equal(removeRule?.locked?.reason, "Hosts remove participants in person.");
  // Lower level (person) cannot widen it.
  await assert.rejects(
    policy.change(as("ada"), "copilot.agentHostRemoveParticipant", "ask", 0),
    /Locked|forbids|allows at most/i,
  );
  // copilot.policy.explain names the rule and level.
  const explained = await policy.explain(as("ada"), "rtc.participant.remove");
  assert.equal(explained.decision, "forbidden");
  assert.equal(explained.rule.key, "copilot.agentHostRemoveParticipant");
  assert.equal(explained.rule.level, "organization");
  // Group disables managed mode for g-legal only; Ada is blocked, Grace is still allowed.
  await change("copilot.agentSpaceManagedMode", "group", { group: "g-legal" }, false);
  const adaSpace = await policy.space("acme", "ada");
  const graceSpace = await policy.space("acme", "grace");
  assert.equal(adaSpace.managedMode, false);
  assert.deepEqual(adaSpace.managedModeRule, { key: "copilot.agentSpaceManagedMode", level: "group" });
  assert.equal(graceSpace.managedMode, true);
  // Hearing with guests off at org level affects everyone.
  await change("copilot.agentHearsWithGuests", "organization", {}, false);
  const hearing = await policy.hearing("acme", "grace");
  assert.equal(hearing.allowed, true);
  assert.equal(hearing.withGuests, false);
  assert.equal(hearing.guestsRule?.key, "copilot.agentHearsWithGuests");
});
