import assert from "node:assert/strict";
import { test } from "node:test";
import { actions } from "@open-workspace/core/access";
import { accessReviewViaKinds, publicationActions } from "@open-workspace/core/access-review";
import { prebuiltAdminRoles } from "@open-workspace/core/admin-roles";
import { delegatableAdminPrivileges } from "@open-workspace/core/departments";
import {
  groupArchiveVisibilities,
  groupJoinPolicies,
  groupModerationPolicies,
  groupModerationStates,
  groupPostPolicies,
  groupRoles,
  groupSubscriptions,
  groupTopicStatuses,
} from "@open-workspace/core/groups";
import { STARTER_PACKS } from "@open-workspace/core/starter-packs";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import { reviewResources } from "./reviewResources.ts";

test("Each starter pack option has a name and description in both languages", () => {
  for (const component of new Set(STARTER_PACKS.flatMap((pack) => pack.defaultComponents))) {
    const key = `organization.starterPack.component.${component}`;
    for (const catalog of [english, chinese]) {
      assert.ok(Object.hasOwn(catalog, key), key);
      assert.ok(Object.hasOwn(catalog, `${key}.lead`), key);
    }
  }
});

test("Prebuilt administrator roles have translated labels and descriptions", () => {
  for (const role of prebuiltAdminRoles) {
    const key = `organization.admin.role.${role.id.slice("prebuilt:".length)}`;
    for (const part of ["name", "description"]) assert.ok(Object.hasOwn(chinese, `${key}.${part}`), role.id);
  }
});

test("Every optional department responsibility has a localized name", () => {
  for (const privilege of delegatableAdminPrivileges) {
    const key = `organization.adminscopes.priv.${privilege}`;
    for (const catalog of [english, chinese]) assert.ok(Object.hasOwn(catalog, key), key);
  }
});

test("The organization pages' Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // Console pages, role and privilege definitions and the Groups launcher keep their English beside the entry.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^organization\.(admin\.|app\.groups\.(name|description)$)/);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});

test("Groups views, permissions, inbox filters and membership labels exist in both languages", () => {
  const views = ["my_groups", "recent", "all", "favorite", "stars"];
  const categories = {
    "app.filter": [...views, "managed"],
    emptyView: views,
    guide: ["collaboration", "departments", "policy"],
    kind: ["user", "group"],
    role: groupRoles,
    subscription: groupSubscriptions,
    status: [...groupTopicStatuses, "mine", "unassigned"],
    moderation: groupModerationStates,
    joinPolicy: groupJoinPolicies,
    postPolicy: groupPostPolicies,
    archiveVisibility: groupArchiveVisibilities,
    moderationPolicy: groupModerationPolicies,
  };
  for (const [category, values] of Object.entries(categories)) {
    for (const value of values) {
      const id = "organization.groups." + category + "." + value;
      assert.ok(id in english && id in chinese, id);
    }
  }
});

test("Access review labels cover resource types, actions, sources and publications in both languages", () => {
  const categories = {
    type: reviewResources.map((resource) => resource.type),
    action: actions,
    via: accessReviewViaKinds,
    link: publicationActions,
  };
  for (const [category, values] of Object.entries(categories)) {
    for (const value of values) {
      const id = "organization.accessReview." + category + "." + value;
      assert.ok(id in english && id in chinese, id);
    }
  }
});
