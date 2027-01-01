import assert from "node:assert/strict";
import { test } from "node:test";
import { startTestPostgres } from "@open-workspace/database/testing/postgres";
import type { Headers } from "./testing.ts";
import { accountsServer, bearer } from "./testing.ts";

for (const engine of ["sqlite", "postgres"] as const) {
  test(
    engine + ": service push grants are independent, destination-specific and send-only over MCP and HTTP",
    async (t) => {
      const pg = engine === "postgres" ? await startTestPostgres() : undefined;
      if (pg) t.after(() => pg.stop());
      const site = await accountsServer(t, {
        WORKSPACE_TESTING: "1",
        WORKSPACE_MODULES: "organization,authorization,admin,localization,files,drive,chat,notifications",
        WORKSPACE_DATABASE: engine,
        ...(pg ? { WORKSPACE_DATABASE_URL: await pg.database() } : {}),
      });
      const admin = await site.person("ada", "owner");
      const owner = await site.person("bob", "member");
      const manager = await site.person("carol", "member");
      await site.person("guest", "guest");
      const ok = async (id: string, args: object, who: Headers = admin) => {
        const result = await site.capability(id, args, who);
        assert.equal(result.status, 200, id + " " + JSON.stringify(result.body));
        return result.body;
      };
      const { account, credential } = await ok("identity.serviceaccount.create", {
        name: "Release monitor",
        purpose: "Report releases",
        responsible: "ada",
      });
      const token = await site.token({
        grant_type: "client_credentials",
        client_id: account.id,
        client_secret: credential.secret,
      });
      assert.equal(token.status, 200);
      const service = bearer(token.body.access_token);
      const endpoint = "/workspace-api/mcp?toolsets=chat";
      const tools: string[] = [];
      let cursor: string | undefined;
      do {
        const listed = await site.mcp("tools/list", cursor ? { cursor } : {}, service, endpoint);
        assert.equal(listed.status, 200);
        const result = listed.body.result as { tools: { name: string }[]; nextCursor?: string };
        tools.push(...result.tools.map((tool) => tool.name));
        cursor = result.nextCursor;
      } while (cursor);
      assert.deepEqual(
        tools.filter((name) => name.startsWith("chat_push_")),
        ["chat_push_send"],
      );
      const push = async (args: object) => {
        const answer = await site.mcp("tools/call", { name: "chat_push_send", arguments: args }, service, endpoint);
        assert.equal(answer.status, 200);
        assert.ok(answer.body.result, JSON.stringify(answer.body));
        return answer.body.result;
      };
      const conversation = (await ok("chat.conversation.create", { kind: "group", people: ["ada", "carol"] }, owner))
        .id;
      const space = (await ok("chat.conversation.create", { kind: "space", name: "Releases", people: ["bob"] })).id;
      const grant = { conversation, account: account.id, enabled: true };
      const direct = await ok("chat.conversation.create", { kind: "direct", people: ["bob"] });
      assert.equal((await site.capability("chat.push.set", { ...grant, conversation: direct.id }, admin)).status, 404);
      const post = { conversation, text: "Release 12 shipped", idempotencyKey: "release-12" };
      assert.equal((await push(post)).isError, true);
      await ok("chat.member.update", { conversation, user: "carol", role: "manager" }, owner);
      for (const who of [admin, manager, service]) {
        assert.ok([403, 404].includes((await site.capability("chat.push.set", grant, who)).status));
        assert.ok([403, 404].includes((await site.capability("chat.push.list", { conversation }, who)).status));
      }
      await ok("chat.push.set", grant, owner);
      const directory = await ok("chat.pushaudience.list", {});
      assert.deepEqual(
        directory.accounts[0].groups.map((item: { id: string }) => item.id),
        [conversation],
      );
      assert.notEqual(directory.accounts[0].groups[0].name, conversation);
      const reader = await ok("identity.serviceaccount.create", {
        name: "Read only",
        purpose: "Check reports",
        responsible: "ada",
        scopes: ["read"],
      });
      assert.equal(
        (await site.capability("chat.push.set", { ...grant, account: reader.account.id }, owner)).status,
        404,
      );
      assert.deepEqual((await ok("chat.push.list", { conversation }, owner)).accounts, [
        { id: account.id, name: account.name, enabled: true },
      ]);
      const other = await ok("identity.serviceaccount.create", {
        name: "Other monitor",
        purpose: "Report other releases",
        responsible: "ada",
      });
      const otherToken = await site.token({
        grant_type: "client_credentials",
        client_id: other.account.id,
        client_secret: other.credential.secret,
      });
      assert.equal(otherToken.status, 200);
      for (const who of [owner, bearer(otherToken.body.access_token)]) {
        assert.ok(
          [403, 404].includes((await site.capability("chat.push.send", { conversation, text: "Other" }, who)).status),
        );
      }
      const sent = await push(post);
      assert.ok(!sent.isError, JSON.stringify(sent));
      assert.deepEqual((await push(post)).content, sent.content);
      assert.equal((await push({ ...post, text: "Changed" })).isError, true);
      const messages = (await ok("chat.message.list", { conversation }, manager)).messages.filter(
        (entry: { text: string }) => entry.text === post.text,
      );
      assert.equal(messages.length, 1);
      assert.equal(messages[0].sender.id, account.id);
      assert.equal(messages[0].sender.name, account.name);
      assert.equal(messages[0].sender.organizationAgent, true);
      assert.ok([403, 404].includes((await site.capability("chat.message.list", { conversation }, service)).status));
      assert.ok(
        [403, 404].includes(
          (await site.capability("chat.message.send", { conversation, text: "Other" }, service)).status,
        ),
      );
      assert.equal((await push({ user: "bob", text: "Private" })).isError, true);
      await ok("chat.announcement.publisher", { ...grant, conversation: space });
      assert.equal((await push({ conversation: space, text: "Other" })).isError, true);
      await ok("chat.push.set", { ...grant, conversation: space });
      await ok("chat.push.send", { conversation: space, text: "Published" }, service);
      await ok("chat.member.update", { conversation, user: "carol", role: "owner" }, owner);
      assert.ok([403, 404].includes((await site.capability("chat.push.set", grant, owner)).status));
      await ok("chat.push.set", { ...grant, enabled: false }, manager);
      assert.equal((await push({ conversation, text: "Revoked" })).isError, true);
      assert.equal((await push(post)).isError, true);

      const privateGrant = { user: "carol", account: account.id, enabled: true };
      assert.ok([403, 404].includes((await site.capability("chat.push.set", privateGrant, owner)).status));
      assert.equal((await site.capability("chat.push.set", { ...privateGrant, user: "guest" }, admin)).status, 404);
      await ok("chat.push.set", privateGrant);
      const publisher = async (who: Headers = admin, id: string = account.id) => {
        const listed = await ok("chat.pushaudience.list", {}, who);
        const item = listed.accounts.find((entry: { id: string }) => entry.id === id);
        assert.ok(item);
        return item;
      };
      const write = async (patch: object, who: Headers = admin) => {
        const { revision } = await publisher(who);
        return { account: account.id, revision, all: false, users: [], departments: [], excluded: [], ...patch };
      };
      const setScope = async (patch: object, who: Headers = admin) =>
        ok("chat.pushaudience.set", await write(patch, who), who);
      const visible = await publisher();
      assert.deepEqual(visible.audience.users, ["carol"]);
      assert.deepEqual(
        visible.groups.map((room: { id: string }) => room.id),
        [space],
      );
      assert.equal((await site.capability("chat.pushaudience.list", {}, owner)).status, 403);
      assert.ok([403, 404].includes((await site.capability("chat.pushaudience.list", {}, service)).status));
      await site.person("lou", "member");
      await setScope({ users: ["lou"] });
      const state = (state: string) => ok("organization.member.update", { userId: "lou", state });
      await state("suspended");
      await setScope({ users: ["lou", "carol"] });
      await setScope({ users: ["carol"] });
      assert.equal(
        (await site.capability("chat.pushaudience.set", await write({ users: ["lou"] }), admin)).status,
        403,
      );
      await state("active");
      await setScope({ all: true, excluded: ["lou"] });
      await state("suspended");
      await setScope({ all: true, excluded: ["lou", "bob"] });
      await state("active");
      assert.equal((await push({ user: "lou", text: "Still excluded" })).isError, true);
      const stale = await write({ all: true });
      await setScope({ all: true, excluded: ["bob"] });
      assert.equal((await site.capability("chat.pushaudience.set", stale, admin)).status, 409);
      const notify = async (user: string, allowed: boolean) => {
        const response = await push({ user, text: "Shared delivery" });
        assert.equal(!response.isError, allowed, JSON.stringify(response));
      };
      await notify("bob", false);
      await notify("carol", true);
      await notify("guest", false);
      await notify("ada", true);
      assert.equal((await publisher(admin, other.account.id)).audience.all, false);
      const engineering = (await ok("organization.department.create", { name: "Engineering" })).id;
      const frontend = (await ok("organization.department.create", { name: "Frontend", parentId: engineering })).id;
      const finance = (await ok("organization.department.create", { name: "Finance" })).id;
      const move = (userId: string, primaryDepartmentId: string) =>
        ok("organization.member.departments.set", { userId, primaryDepartmentId });
      await move("bob", frontend);
      await move("carol", finance);
      const inspect = (target: object, who = admin) =>
        ok("chat.pushaudience.inspect", { account: account.id, ...target }, who);
      const blocked = await inspect({ department: "Engineering" });
      assert.equal(blocked.excluded, 1);
      assert.equal(blocked.afterGrant, blocked.covered);
      await setScope({ users: ["carol"] });
      const preview = await inspect({ department: "Engineering" });
      assert.equal(preview.targetSize, 1);
      assert.equal(preview.targetCovered, 0);
      assert.equal(preview.afterGrant, preview.covered + 1);
      assert.equal(JSON.stringify(preview).includes("example.com"), false);
      const proposed = { account: account.id, department: engineering, enabled: true };
      assert.notEqual((await site.capability("chat.pushaudience.adjust", proposed, admin)).status, 200);
      assert.equal((await site.capability("chat.pushaudience.inspect", { account: account.id }, manager)).status, 403);
      assert.equal((await inspect({ department: engineering })).targetCovered, 0);
      await setScope({ departments: [engineering] });
      assert.equal((await inspect({ user: "bob" })).targetCovered, 1);
      await notify("bob", true);
      await notify("carol", false);
      await move("bob", finance);
      await notify("bob", false);
      await move("bob", frontend);
      await notify("bob", true);
      await setScope({ users: ["carol"] });
      const role = await ok("admin.role.create", {
        name: "Notify Engineering",
        description: "Scoped chat notification administrators",
        privileges: ["chat.push.manage"],
      });
      await ok("admin.role.assignment.assign", {
        roleId: role.id,
        principalKind: "user",
        principalId: "bob",
        scopeKind: "department",
        scopes: [{ departmentId: engineering, includeDescendants: true }],
      });
      const limited = await ok("chat.pushaudience.list", {}, owner);
      assert.equal(limited.organization, false);
      const scoped = await inspect({ department: engineering }, owner);
      assert.equal(scoped.organization, false);
      assert.equal(scoped.covered, 0);
      assert.equal(scoped.afterGrant, 1);
      for (const target of [{ department: finance }, { user: "carol" }, { user: "unknown" }]) {
        const response = await site.capability("chat.pushaudience.inspect", { account: account.id, ...target }, owner);
        assert.equal(response.status, 400);
      }
      assert.deepEqual(
        limited.people.map((person: { userId: string }) => person.userId),
        ["bob"],
      );
      assert.equal(
        limited.accounts.every((item: { groups: unknown[] }) => !item.groups.length),
        true,
      );
      for (const input of [
        { all: true },
        { departments: [finance] },
        { users: ["carol"] },
        { users: ["ada"] },
        { excluded: ["carol"] },
      ]) {
        assert.equal((await site.capability("chat.pushaudience.set", await write(input, owner), owner)).status, 403);
      }
      assert.equal((await site.capability("identity.serviceaccount.list", {}, owner)).status, 403);
      await setScope({ all: true });
      await setScope({ departments: [engineering] }, owner);
      await setScope({ ...(await publisher()).audience, excluded: ["ada"] });
      assert.deepEqual((await publisher(owner)).audience.departments, [engineering]);
      await setScope({ users: ["carol"] });
      await move("ada", frontend);
      await setScope({ departments: [engineering] }, owner);
      await notify("ada", false);
      assert.deepEqual((await publisher()).delegated.branches, [engineering]);
      await notify("bob", true);
      await notify("carol", true);
      await setScope({ users: ["bob"] }, owner);
      await notify("bob", true);
      // An organization edit must not unbind Bob's delegated grant from his current department.
      await setScope({ users: ["bob", "ada"] });
      await notify("ada", true);
      await notify("carol", false);
      const beforeMove = await write({ users: ["bob"] });
      await move("bob", finance);
      await notify("bob", false);
      assert.equal((await site.capability("chat.pushaudience.set", beforeMove, admin)).status, 409);
      assert.deepEqual((await publisher()).audience.users, ["ada"]);
      await setScope({});
      await ok("admin.role.assignment.assign", {
        roleId: role.id,
        principalKind: "user",
        principalId: "carol",
        scopeKind: "department",
        scopes: [{ departmentId: engineering, includeDescendants: false }],
      });
      await move("bob", frontend);
      await setScope({ departments: [engineering] }, manager);
      await notify("bob", false);
      await setScope({ departments: [engineering], users: ["carol"] });
      assert.deepEqual((await publisher()).delegated.exact, [engineering]);
      await notify("bob", false);
      await move("bob", engineering);
      await notify("bob", true);
      await move("bob", finance);
      await notify("bob", false);
      await setScope({});
      await notify("carol", false);
      await ok("chat.push.set", privateGrant);
      const notice = { user: "carol", text: "Your report is ready", idempotencyKey: "report-7" };
      for (const args of [
        { ...notice, conversation },
        { text: "Missing" },
        { user: "carol", text: " " },
        { user: "bob", text: "Wrong person" },
        { conversation: space, text: "Ping", everyone: true },
      ]) {
        assert.equal((await push(args)).isError, true);
      }
      const accepted = await push(notice);
      assert.ok(!accepted.isError, JSON.stringify(accepted));
      assert.deepEqual((await push(notice)).content, accepted.content);
      const alerts = async (who: typeof admin) =>
        (await ok("notifications.notification.list", {}, who)).notifications.filter(
          (entry: { body?: string }) => entry.body === notice.text,
        );
      assert.equal((await alerts(manager)).length, 1);
      assert.match((await alerts(manager))[0].title, /Release monitor/);
      assert.equal((await alerts(owner)).length, 0);
      await ok("notifications.preference.update", { app: "chat", inApp: false }, manager);
      await ok("chat.push.send", { user: "carol", text: notice.text }, service);
      assert.equal((await alerts(manager)).length, 1);
      await ok("chat.push.set", { ...privateGrant, enabled: false });
      assert.equal((await push({ user: "carol", text: "Revoked" })).isError, true);
      await ok("organization.member.update", { userId: "bob", role: "guest" });
      assert.equal((await push({ conversation: space, text: "A guest joined" })).isError, true);
      await ok("identity.serviceaccount.update", {
        id: account.id,
        expectedVersion: account.version,
        state: "disabled",
      });
      assert.equal(
        (await site.capability("chat.push.send", { conversation: space, text: "Disabled" }, service)).status,
        401,
      );
      await ok("chat.push.set", { ...grant, conversation: space, enabled: false });
    },
  );
}
