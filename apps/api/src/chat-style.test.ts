import assert from "node:assert/strict";
import { test } from "node:test";
import { toolName } from "@open-workspace/core/capability";
import type { Department } from "@open-workspace/core/departments";
import type { Group } from "@open-workspace/core/organization";
import { startTestPostgres } from "@open-workspace/database/testing/postgres";
import { EVENTS } from "@open-workspace/server-core/events";
import { PLATFORM_API } from "@open-workspace/server-core/module";
import type { ServerModule } from "@open-workspace/server-core/module";
import { installed } from "./server.ts";
import { accountsServer } from "./testing.ts";
import type { Headers } from "./testing.ts";

interface Choice {
  preset: string;
  level: string;
  style: Record<string, string>;
}
interface MessageStyleView extends Choice {
  personal: boolean;
  chosen: boolean;
  inherited: Choice;
}
interface MessageStylePolicyView extends Choice {
  chosen: boolean;
  inherited: Choice;
  personal: { value: boolean; level: string; chosen: boolean; inherited: { value: boolean; level: string } };
}
const messageStylePresets = {
  google: { others: "neutral", own: "accent", side: "end", menu: "above", names: "full" },
  slack: { others: "none", own: "none", side: "start", menu: "row", names: "full" },
  lark: { others: "neutral", own: "accent", side: "start", menu: "beside", names: "compact" },
};

/*
 * The message style (CHAT-175) over HTTP and MCP on both databases: a person's own style, the organization's, a
 * department's and a group's defaults, who may let people choose, and what open clients are told.
 */

for (const engine of ["sqlite", "postgres"] as const)
  test(`${engine}: a message style goes from the organization to the person`, { timeout: 180_000 }, async (t) => {
    const pg = engine === "postgres" ? await startTestPostgres() : undefined;
    if (pg) t.after(() => pg.stop());
    const told: { type: string; subject?: string; data: unknown }[] = [];
    const spy: ServerModule = {
      manifest: { id: "chatstylespy", version: "0.0.0", platform: PLATFORM_API, requires: [EVENTS] },
      start(_context, services) {
        const stop = services.get(EVENTS).listen((event) => {
          if (event.type.startsWith("chat.style."))
            told.push({ type: event.type, subject: event.subject, data: event.data });
        });
        return {
          close: () => {
            stop();
          },
        };
      },
    };
    const site = await accountsServer(
      t,
      pg ? { WORKSPACE_DATABASE: "postgres", WORKSPACE_DATABASE_URL: await pg.database() } : {},
      [...installed, spy],
    );
    const ok = async <T>(id: string, input: object, who: Headers) => {
      const answer = await site.capability(id, input, who);
      assert.equal(answer.status, 200, `${id}: ${answer.status} ${JSON.stringify(answer.body)}`);
      return answer.body as T;
    };
    const refused = async (id: string, input: object, who: Headers, status: number) =>
      assert.equal((await site.capability(id, input, who)).status, status, `${id} ${JSON.stringify(input)}`);
    const ada = await site.person("ada", "owner"),
      grace = await site.person("grace", "member"),
      lee = await site.person("lee", "member");
    const mine = (who: Headers) => ok<MessageStyleView>("chat.style.get", {}, who);
    const policy = (input: object) => ok<MessageStylePolicyView>("chat.style.policy.update", input, ada);

    // Nobody chose: the style of the interface pack.
    assert.deepEqual(await mine(grace), {
      preset: "google",
      style: messageStylePresets.google,
      level: "default",
      personal: true,
      chosen: false,
      inherited: { preset: "google", style: messageStylePresets.google, level: "default" },
    });

    // A person's own: a preset, one thing changed on top, and what no longer fits gives way.
    assert.equal((await ok<MessageStyleView>("chat.style.update", { preset: "lark" }, grace)).preset, "lark");
    const custom = await ok<MessageStyleView>("chat.style.update", { side: "end" }, grace);
    assert.deepEqual(
      [custom.preset, custom.level, custom.style],
      ["custom", "person", { ...messageStylePresets.lark, side: "end", menu: "above" }],
    );
    assert.equal((await mine(lee)).preset, "google", "Another person's style stays.");
    await refused("chat.style.update", { side: "end", menu: "beside" }, grace, 400);
    await refused("chat.style.update", { reset: true, preset: "slack" }, grace, 400);
    await refused("chat.style.update", { own: "#ff0000" }, grace, 400);

    // The same through MCP.
    const app = await site.app("style-mcp", grace, "read write");
    const tool = async (id: string, input: object) =>
      JSON.parse(
        (await site.mcp("tools/call", { name: toolName(id), arguments: input }, app.headers)).body.result.content[0]
          .text,
      ) as MessageStyleView;
    assert.equal((await tool("chat.style.update", { preset: "slack" })).preset, "slack");
    assert.deepEqual(await tool("chat.style.get", {}), await mine(grace));

    // The organization's, a department's and a group's, each over the one above.
    const sales = await ok<Department>("organization.department.create", { name: "Sales" }, ada);
    await ok("organization.member.departments.set", { userId: "lee", primaryDepartmentId: sales.id }, ada);
    const group = await ok<Group>("organization.group.save", { name: "Launch" }, ada);
    await ok("organization.group.member.add", { id: group.id, kind: "user", member: "lee" }, ada);
    await refused("chat.style.policy.update", { preset: "lark" }, grace, 403);
    await refused("chat.style.policy.get", {}, grace, 403);
    await refused("chat.style.policy.get", { departmentId: sales.id, groupId: group.id }, ada, 400);
    await refused("chat.style.policy.update", { departmentId: "none", preset: "lark" }, ada, 404);
    assert.deepEqual(await policy({ preset: "lark" }), {
      preset: "lark",
      style: messageStylePresets.lark,
      level: "organization",
      chosen: true,
      inherited: { preset: "google", style: messageStylePresets.google, level: "default" },
      personal: { value: true, level: "default", chosen: false, inherited: { value: true, level: "default" } },
    });
    assert.deepEqual([(await mine(lee)).preset, (await mine(lee)).level], ["lark", "organization"]);
    const department = await policy({ departmentId: sales.id, own: "neutral" });
    assert.deepEqual(
      [department.preset, department.level, department.inherited.preset],
      ["custom", "department", "lark"],
    );
    assert.deepEqual((await mine(lee)).style, { ...messageStylePresets.lark, own: "neutral" });
    await policy({ groupId: group.id, preset: "slack" });
    assert.deepEqual([(await mine(lee)).preset, (await mine(lee)).level], ["slack", "group"]);
    assert.equal((await mine(grace)).inherited.preset, "lark");

    // The organization keeps people from choosing. What Grace chose is kept, not applied, and may still be dropped.
    await policy({ personal: false });
    const held = await mine(grace);
    assert.deepEqual([held.preset, held.personal, held.chosen], ["lark", false, true]);
    await refused("chat.style.update", { preset: "google" }, grace, 403);
    // A group lets its people choose again, over the organization's rule.
    assert.equal((await mine(lee)).personal, false);
    const allowed = await policy({ groupId: group.id, personal: true });
    assert.deepEqual(allowed.personal, {
      value: true,
      level: "group",
      chosen: true,
      inherited: { value: false, level: "organization" },
    });
    assert.equal((await ok<MessageStyleView>("chat.style.update", { preset: "google" }, lee)).level, "person");
    assert.equal((await policy({ groupId: group.id, personal: null, reset: true })).chosen, false);
    assert.deepEqual([(await mine(lee)).personal, (await mine(lee)).inherited.level], [false, "department"]);
    // Allowed again, the kept choices apply; a person goes back to the organization's by a reset.
    await policy({ personal: true });
    assert.equal((await mine(grace)).preset, "slack");
    const back = await ok<MessageStyleView>("chat.style.update", { reset: true }, grace);
    assert.deepEqual([back.preset, back.level, back.chosen], ["lark", "organization", false]);

    // An administrator of a department sets it there and nowhere else.
    const kai = await site.person("kai", "member");
    const role = await ok<{ id: string }>(
      "admin.role.create",
      { name: "Department Chat", privileges: ["chat.policy.manage"] },
      ada,
    );
    await ok(
      "admin.role.assignment.assign",
      {
        roleId: role.id,
        principalKind: "user",
        principalId: "kai",
        scopeKind: "department",
        scopes: [{ departmentId: sales.id, includeDescendants: true }],
      },
      ada,
    );
    assert.equal(
      (
        await ok<MessageStylePolicyView>(
          "chat.style.policy.update",
          { departmentId: sales.id, preset: "google", personal: false },
          kai,
        )
      ).level,
      "department",
    );
    assert.deepEqual([(await mine(lee)).preset, (await mine(lee)).personal], ["google", false]);
    for (const input of [{ preset: "slack" }, { groupId: group.id, preset: "slack" }])
      await refused("chat.style.policy.update", input, kai, 403);

    // Open clients hear of both: a person of their own change, everyone of the organization's, without naming whose.
    assert.ok(told.some((event) => event.type === "chat.style.changed" && event.subject === "grace"));
    assert.ok(
      told.some(
        (event) =>
          event.type === "chat.style.policy.changed" &&
          JSON.stringify(event.data) === JSON.stringify({ level: "group" }),
      ),
    );
  });
