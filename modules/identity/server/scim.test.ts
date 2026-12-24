import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import fastify from "fastify";
import { SCIM_CONTENT_TYPE, scimRoutes, scimSchemas } from "@open-workspace/core/scim";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { AccountProvisioning, ScimDirectory } from "@open-workspace/server-core/scim";
import type { AccountsRepository } from "./repository.ts";
import type { ScimRepository, StoredScimToken } from "./scim-repository.ts";
import { scimService } from "./scim.ts";

const tokenId = "0123456789abcdef";
const tokenSecret = "test-secret-1234567890";
const tokenSalt = "test-salt";
const bearerToken = `owscim_${tokenId}_${tokenSecret}`;
const storedToken: StoredScimToken = {
  id: tokenId,
  workspace: "default",
  name: "Route test",
  prefix: "test",
  salt: tokenSalt,
  tokenHash: createHash("sha256").update(`${tokenSalt}:${tokenSecret}`).digest("hex"),
  createdBy: "test",
  createdAt: 0,
};

test("SCIM POST /Users checks protected accounts before upserting members", async (context) => {
  const upserts: Parameters<ScimDirectory["upsertMember"]>[1][] = [];
  const scim = {
    async getToken(id: string) { return id === tokenId ? storedToken : undefined; },
    async touchToken() {},
  } as unknown as ScimRepository;
  const directory = {
    async findMemberByEmail() { return undefined; },
    async upsertMember(
      _context: Parameters<ScimDirectory["upsertMember"]>[0],
      input: Parameters<ScimDirectory["upsertMember"]>[1],
    ) {
      upserts.push(input);
      return {
        userId: input.userId,
        name: "Provisioned User",
        role: input.role ?? "member",
        state: input.state ?? "active",
        joinedAt: 0,
      };
    },
  } as unknown as ScimDirectory;
  const provisioning: AccountProvisioning = {
    async findAccountByEmail() { return undefined; },
    async ensureAccount(_workspace, { email }) {
      const userId = email.startsWith("owner") ? "owner" : email.startsWith("admin") ? "admin" : "member";
      return { userId, email, name: "Provisioned User", created: false };
    },
    async assertNotProtectedAccount(_workspace, userId, options) {
      assert.deepEqual(options, { allowOwner: false, allowMultiOrg: true });
      if (userId === "owner" || userId === "admin") {
        throw new WorkspaceError("forbidden", "Protected account");
      }
    },
    async updateAccount() {},
    async revokeMemberSessions() {},
  };
  const app = fastify();
  context.after(() => app.close());
  scimService({
    page: new URL("https://workspace.example"),
    scim,
    accounts: {} as AccountsRepository,
    provisioning,
    directory: () => directory,
  }).serve(app);
  await app.ready();

  const post = (email: string) => app.inject({
    method: "POST",
    url: scimRoutes.users,
    payload: JSON.stringify({ schemas: [scimSchemas.user], userName: email, displayName: "Provisioned User" }),
    headers: { authorization: `Bearer ${bearerToken}`, "content-type": SCIM_CONTENT_TYPE },
  });

  const owner = await post("owner-login@example.com");
  assert.equal(owner.statusCode, 403, owner.body);
  assert.equal(upserts.length, 0, "an owner must not be demoted");

  const admin = await post("admin-login@example.com");
  assert.equal(admin.statusCode, 403, admin.body);
  assert.equal(upserts.length, 0, "a deployment administrator must not be demoted");

  const member = await post("member@example.com");
  assert.equal(member.statusCode, 201, member.body);
  assert.equal(upserts.length, 1, "an ordinary member can still be provisioned");
  assert.equal(upserts[0].userId, "member");
  assert.equal(upserts[0].role, "member");
});
