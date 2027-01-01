import { createHash } from "node:crypto";
import { pushRecipients, pushChangeSchema, pushDirectorySchema } from "@open-workspace/chat-contracts";
import type { PushAudience, PushChange, PushDirectory, PushPublisher } from "@open-workspace/chat-contracts";
import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { administers } from "@open-workspace/core/organization";
import { servicePushResources } from "@open-workspace/core/service-account";
import { grantedAdminPrivilege } from "@open-workspace/server-core/admin-roles";
import type { AdminPrivilegeService } from "@open-workspace/server-core/admin-roles";
import type { Authorization, Placement } from "@open-workspace/server-core/authorization";
import { holdToConfirmed, isInOwnConversation, verifiedConfirmationOf } from "@open-workspace/server-core/capabilities";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { ServiceAccounts } from "@open-workspace/server-core/service-accounts";
import type { ChatRepository } from "./repository.ts";

export const { group, personal } = servicePushResources;
const { scope } = servicePushResources;
const privilege = adminPrivilegeIds.chatPushManage;
const denied = () => new WorkspaceError("forbidden", "Choose recipients within your assigned scope.");
const conflict = () => new WorkspaceError("conflict", "Push permissions changed. Reopen this account and try again.");
const management = (id: string): Placement => ({ owner: "", parents: [], boundary: { id, role: "manager" } });

// All grants name exactly one service account. Keep the original per-recipient resource for individual access.
// Delegated individual grants are bound to the recipient's current primary department.
type Rule = ["organization"] | ["department" | "branch" | "unit" | "exclude", string] | ["member", string, string];
const key = (...rule: Rule) => JSON.stringify(rule);
const everyone = key("organization");
const except = (user: string) => key("exclude", user);

const approvedChange = Symbol("approvedPushChange");
export function confirmedPushChange(context: ExecutionContext) {
  return (
    (context as ExecutionContext & { [approvedChange]?: boolean })[approvedChange] === true &&
    isInOwnConversation(context) &&
    Boolean(verifiedConfirmationOf(context))
  );
}

export function pushAudiences(options: {
  accounts?: ServiceAccounts;
  memberships?: Memberships;
  privileges?: AdminPrivilegeService;
  authorization?: Authorization;
  repository: ChatRepository;
}) {
  const { accounts, memberships, privileges, authorization: auth, repository } = options;
  auth?.register({
    type: scope,
    async resolve(_workspace, ids, context) {
      const placements = new Map<string, Placement>();
      const allowed =
        context.actor.kind === "person" &&
        (!context.actor.agent || confirmedPushChange(context)) &&
        !context.delegation &&
        (administers(context.role) || grantedAdminPrivilege(context)?.privilegeId === privilege);
      for (const id of ids) {
        if (allowed) placements.set(id, management(id));
        else if (context.actor.kind === "service") placements.set(id, { owner: "", parents: [] });
      }
      return placements;
    },
  });

  async function recipient(context: ExecutionContext, user: string): Promise<Placement | undefined> {
    if (!auth?.grantCandidates) return;
    const keys = new Set(await auth.grantCandidates(context, scope));
    if (keys.has(except(user))) return;
    const direct = { owner: "", parents: [] };
    if (!keys.size) return direct;
    let match: string | undefined;
    if (keys.has(everyone)) match = everyone;
    else {
      const chain = (await memberships?.departmentChain?.(context.workspace, { user })) ?? [];
      const primary = chain.at(-1);
      if (primary) {
        match = chain.map((id) => key("department", id)).find((id) => keys.has(id));
        if (!match) {
          const delegated = [
            key("member", user, primary),
            key("unit", primary),
            ...chain.map((id) => key("branch", id)),
          ];
          const candidate = delegated.find((id) => keys.has(id));
          if (candidate && (await memberships?.roles?.(context.workspace, [user]))?.get(user) === "member")
            match = candidate;
        }
      }
    }
    if (!match) return direct;
    await auth.check(context, { workspace: context.workspace, type: scope, id: match }, "edit");
    return { ...direct, boundary: { id: user, role: "editor" } };
  }

  async function directory(context: ExecutionContext, review = false) {
    const { workspace, actor } = context;
    if (
      actor.kind !== "person" ||
      (actor.agent && !(review && isInOwnConversation(context))) ||
      context.delegation ||
      context.flowStep ||
      !auth?.grantedTo ||
      !memberships?.listMembersForReview ||
      !memberships.listDepartments ||
      !accounts?.publishers
    )
      throw denied();
    const access = grantedAdminPrivilege(context);
    const organization = administers(context.role);
    if (!organization && (access?.mode !== "department" || access.privilegeId !== privilege)) throw denied();
    const departments = await memberships.listDepartments(workspace);
    const targets = access?.mode === "department" ? access.targets : [];
    const children = new Map(departments.map((d) => [d.id, d.parentId]));
    function subtree(id: string) {
      if (organization) return true;
      let at: string | null | undefined = id;
      while (at) {
        if (targets.some((target) => target.departmentId === at && target.includeDescendants)) return true;
        at = children.get(at);
      }
      return false;
    }
    const units = departments
      .filter((d) => subtree(d.id) || targets.some((target) => target.departmentId === d.id))
      .map(({ id, name, parentId, displayPath }) => ({ id, name, parentId, displayPath, subtree: subtree(id) }));
    const allowed = new Map(units.map((unit) => [unit.id, unit]));
    if (!organization && !allowed.size) throw denied();
    const roster = await memberships.listMembersForReview(workspace);
    const people: PushDirectory["people"] = [];
    for (const person of roster) {
      if (person.state !== "active" || person.role === "guest") continue;
      if (
        !organization &&
        (person.role !== "member" || !person.primaryDepartmentId || !allowed.has(person.primaryDepartmentId))
      )
        continue;
      const { userId, name, email, primaryDepartmentId } = person;
      people.push({
        userId,
        name,
        member: person.role === "member",
        ...(email && { email }),
        ...(primaryDepartmentId && { primaryDepartmentId }),
      });
    }
    const members = new Map(people.map((p) => [p.userId, p]));
    const publishers = await accounts.publishers(workspace);
    return { organization, people, departments: units, allowed, members, publishers };
  }
  type Directory = Awaited<ReturnType<typeof directory>>;
  const departmentKey = (dir: Directory, id: string) =>
    key(dir.organization ? "department" : dir.allowed.get(id)?.subtree ? "branch" : "unit", id);
  type Grant = { type: string; id: string };

  async function grantsFor(context: ExecutionContext, dir: Directory) {
    if (!auth?.grantedTo) throw denied();
    if (dir.organization && !context.actor.agent) {
      const read = auth.grantedTo.bind(auth);
      return (id: string): Promise<Grant[]> => read(context, { kind: "user", id });
    }
    // Scoped administrators may inspect only the targets they can edit. They never see other grants or conversations.
    const targets = new Map<string, Placement>();
    for (const dept of dir.departments) {
      const id = departmentKey(dir, dept.id);
      targets.set(id, management(id));
      if (dir.organization) {
        for (const kind of ["unit", "branch"] as const) {
          const limited = key(kind, dept.id);
          targets.set(limited, management(limited));
        }
      }
    }
    const direct = new Map<string, Placement>();
    if (dir.organization) targets.set(everyone, management(everyone));
    for (const person of dir.people) {
      if (dir.organization) {
        direct.set(person.userId, management(person.userId));
        const exclusion = except(person.userId);
        targets.set(exclusion, management(exclusion));
      }
      if (!person.primaryDepartmentId) continue;
      const id = key("member", person.userId, person.primaryDepartmentId);
      targets.set(id, management(id));
    }
    const byPublisher = new Map<string, Grant[]>();
    for (const [type, placements] of [
      [scope, targets],
      [personal, direct],
    ] as const) {
      if (!placements.size) continue;
      const reachable = await auth.reach(context, type, placements, { listDirectSubjects: true });
      if (reachable.size !== placements.size) throw denied();
      for (const [id, entry] of reachable) {
        if (!entry.directSubjects) throw denied();
        for (const subject of entry.directSubjects) {
          if (subject.kind !== "user") continue;
          const found = byPublisher.get(subject.id) ?? [];
          found.push({ type, id });
          byPublisher.set(subject.id, found);
        }
      }
    }
    return async (id: string) => byPublisher.get(id) ?? [];
  }

  const grantKey = (g: Grant) => JSON.stringify([g.type, g.id]);
  function summarize(grants: Grant[], dir: Directory) {
    const audience: PushAudience = { all: false, users: [], departments: [], excluded: [] };
    const relevant = grants.filter((row) => row.type === personal || row.type === scope);
    const users = new Map<string, Grant[]>();
    const departments = new Map<string, Grant[]>();
    function collect(map: Map<string, Grant[]>, id: string, grant: Grant) {
      const existing = map.get(id);
      if (existing) existing.push(grant);
      else map.set(id, [grant]);
    }
    for (const grant of relevant) {
      if (grant.type === personal) collect(users, grant.id, grant);
      else {
        const [kind, id, anchor] = JSON.parse(grant.id) as Rule;
        if (kind === "organization") audience.all = true;
        else if (kind === "exclude") audience.excluded.push(id);
        else if (kind === "member") {
          const person = dir.members.get(id);
          if (person?.member && person.primaryDepartmentId === anchor) collect(users, id, grant);
        } else if (dir.allowed.has(id)) collect(departments, id, grant);
      }
    }
    audience.users = [...users.keys()];
    audience.departments = [...departments.keys()];
    const delegated: PushPublisher["delegated"] = { exact: [], branches: [] };
    for (const [id, rules] of departments) {
      if (rules.some((r) => r.id === key("department", id))) continue;
      if (rules.some((r) => r.id === key("branch", id))) delegated.branches.push(id);
      else delegated.exact.push(id);
    }
    // A changed roster must not turn a stale, department-bound selection into an unrestricted one.
    const revision = createHash("sha256")
      .update(
        JSON.stringify([relevant.map(grantKey).toSorted(), audience.users.toSorted(), audience.departments.toSorted()]),
      )
      .digest("hex");
    return { audience, delegated, revision, relevant, users, departments };
  }

  async function list(context: ExecutionContext): Promise<PushDirectory> {
    const dir = await directory(context);
    const { organization, departments, people } = dir;
    const read = await grantsFor(context, dir);
    const seeGroups =
      organization &&
      (await privileges?.scopeForPrivileges(context, [adminPrivilegeIds.chatSpacesManage]))?.mode === "organization";
    const result: PushPublisher[] = [];
    const roomNames = new Map<string, string>();
    async function groupName(id: string) {
      const cached = roomNames.get(id);
      if (cached) return cached;
      const room = await repository.conversation(context.workspace, id);
      if (!room || room.deletedAt || (room.kind !== "group" && room.kind !== "space")) return;
      let name = room.name;
      if (!name) {
        const ids = await repository.activeMemberIds(context.workspace, id, true, 3);
        name =
          ids
            .map((user) => dir.members.get(user)?.name)
            .filter(Boolean)
            .join(", ") || id.slice(0, 8);
      }
      roomNames.set(id, name);
      return name;
    }
    for (const account of dir.publishers) {
      const grants = await read(account.id);
      const { revision, audience, delegated } = summarize(grants, dir);
      const groups: PushPublisher["groups"] = [];
      if (seeGroups) {
        for (const grant of grants) {
          if (grant.type !== group) continue;
          const name = await groupName(grant.id);
          if (name) groups.push({ id: grant.id, name });
        }
      }
      const owner = dir.members.get(account.responsible);
      const responsible = owner ? { id: owner.userId, name: owner.name } : undefined;
      result.push({
        id: account.id,
        name: account.name,
        active: account.active,
        writable: account.writable,
        ...(responsible && { responsible }),
        groups,
        delegated,
        revision,
        audience,
      });
    }
    return { organization, canSeeGroups: seeGroups, departments, people, accounts: result };
  }

  async function save(input: PushChange, context: ExecutionContext) {
    if (!auth?.withGrantChanges) throw denied();
    return auth.withGrantChanges(async () => {
      const dir = await directory(context);
      const account = dir.publishers.find((a) => a.id === input.account);
      if (!account) throw denied();
      const read = await grantsFor(context, dir);
      const { relevant, revision, users, departments, audience } = summarize(await read(account.id), dir);
      if (revision !== input.revision) throw conflict();
      if (!dir.organization && (input.all || input.excluded.length)) throw denied();
      // Delegated rules can coexist with all-member delivery. Editing exclusions must preserve them.
      if (
        input.all &&
        (input.users.length || input.departments.length) &&
        (!audience.all ||
          input.users.some((id) => !users.has(id)) ||
          input.departments.some((id) => !departments.has(id)))
      )
        throw denied();
      if (!input.all && !input.departments.length && input.excluded.length) throw denied();
      const wanted: Grant[] = [];
      if (input.all) wanted.push({ type: scope, id: everyone });
      for (const id of input.departments) {
        if (!dir.allowed.has(id)) throw denied();
        const existing = departments.get(id);
        if (existing) wanted.push(...existing);
        else wanted.push({ type: scope, id: departmentKey(dir, id) });
      }
      for (const id of input.users) {
        const person = dir.members.get(id);
        const existing = users.get(id);
        // A suspended member's old rule can be retained or revoked, never newly granted.
        if ((!person || input.excluded.includes(id)) && !existing) throw denied();
        if (existing) wanted.push(...existing);
        else if (dir.organization) wanted.push({ type: personal, id });
        else if (person?.primaryDepartmentId)
          wanted.push({ type: scope, id: key("member", id, person.primaryDepartmentId) });
        else throw denied();
      }
      for (const id of input.excluded) {
        if (!dir.members.has(id) && !audience.excluded.includes(id)) throw denied();
        wanted.push({ type: scope, id: except(id) });
      }
      const index = (items: Grant[]) => new Set(items.map(grantKey));
      const existing = index(relevant);
      const next = index(wanted);
      const subject = { kind: "user" as const, id: account.id };
      const workspace = context.workspace;
      for (const { id, type } of relevant) {
        if (!next.has(JSON.stringify([type, id]))) await auth.revoke(context, { workspace, type, id }, subject);
      }
      for (const { id, type } of wanted) {
        if (existing.has(JSON.stringify([type, id]))) continue;
        if (!account.active || !account.writable) throw denied();
        await auth.grant(context, { workspace, type, id }, subject, "editor");
      }
      return { revision: summarize(wanted, dir).revision };
    });
  }

  const base = {
    module: "chat",
    version: 1,
    execution: "inline",
    openWorld: false,
    idempotent: true,
    administrative: true,
    channels: ["http", "cli"],
    leftOut: {
      mcp: "Audience management is available only through Admin and its approved review flow.",
      automation: "A flow cannot grant itself delivery rights.",
    },
  } as const;
  type Selection = { account: string; department?: string; user?: string };
  type Adjustment = Selection & { enabled: boolean };
  const identifier = { type: "string", minLength: 1, maxLength: 200 };
  const selection = {
    account: {
      ...identifier,
      description:
        "Use the exact account name or ID in the latest request, even when a different account is open. Use the selected ID only for a reference like 'this bot'.",
    },
    department: { ...identifier, description: "Exact department name or ID. Includes authorized descendants." },
    user: { ...identifier, description: "Exact member name or ID. Do not combine with department." },
  };
  const count = { type: "integer", minimum: 0 };
  const flag = { type: "boolean" };
  const output = {
    type: "object",
    properties: {
      account: identifier,
      name: identifier,
      active: flag,
      writable: flag,
      organization: flag,
      covered: count,
      total: count,
      target: identifier,
      targetSize: count,
      targetCovered: count,
      excluded: count,
      ruleEnabled: flag,
      afterGrant: count,
      afterRevoke: count,
      includesDescendants: flag,
      href: identifier,
    },
    required: ["account", "name", "active", "writable", "organization", "covered", "total", "href"],
  };
  function unique<T>(items: T[], value: string, identity: (item: T) => string, label: (item: T) => string) {
    const exact = items.filter((item) => identity(item) === value);
    const matches = exact.length ? exact : items.filter((item) => label(item) === value);
    if (matches.length !== 1)
      throw new WorkspaceError(
        "invalid_input",
        "No unique match within your administrative scope. Check the exact name or use an ID.",
      );
    return matches[0];
  }
  async function review(input: Selection, context: ExecutionContext) {
    if (input.department && input.user) throw denied();
    const dir = await directory(context, true);
    const account = unique(
      dir.publishers,
      input.account,
      (item) => item.id,
      (item) => item.name,
    );
    const dept = input.department
      ? unique(
          dir.departments,
          input.department,
          (item) => item.id,
          (item) => item.name,
        )
      : undefined;
    const member = input.user
      ? unique(
          dir.people,
          input.user,
          (item) => item.userId,
          (item) => item.name,
        )
      : undefined;
    const read = await grantsFor(context, dir);
    const current = summarize(await read(account.id), dir);
    const grant = dept
      ? { type: scope, id: departmentKey(dir, dept.id) }
      : member
        ? dir.organization
          ? { type: personal, id: member.userId }
          : { type: scope, id: key("member", member.userId, member.primaryDepartmentId!) }
        : undefined;
    const target = dept?.displayPath || member?.name;
    const ids = (rules: Grant[]) => {
      const { audience, delegated } = summarize(rules, dir);
      return pushRecipients(dir, audience, delegated)
        .map((person) => person.userId)
        .toSorted();
    };
    const before = ids(current.relevant);
    const without = grant ? current.relevant.filter((item) => grantKey(item) !== grantKey(grant)) : current.relevant;
    const enabled = without.length !== current.relevant.length;
    const added = grant ? ids([...without, grant]) : before;
    const removed = enabled ? ids(without) : before;
    const candidates = dept
      ? pushRecipients(
          dir,
          { all: false, users: [], departments: [dept.id], excluded: [] },
          { exact: [], branches: [] },
        )
      : member
        ? [member]
        : dir.people;
    const covered = new Set(before);
    const excluded = new Set(current.audience.excluded);
    const result = {
      account: account.id,
      name: account.name,
      active: account.active,
      writable: account.writable,
      organization: dir.organization,
      covered: before.length,
      total: dir.people.length,
      href:
        dir.organization &&
        (await privileges?.scopeForPrivileges(context, [adminPrivilegeIds.identityServiceAccountsManage]))?.mode ===
          "organization"
          ? "#/admin/p/identity.serviceaccounts/" + encodeURIComponent(account.id) + "/push"
          : "#/admin/p/chat.publishers/" + encodeURIComponent(account.id),
      excluded: candidates.filter((person) => excluded.has(person.userId)).length,
      ...(target && {
        target,
        targetSize: candidates.length,
        targetCovered: candidates.filter((person) => covered.has(person.userId)).length,
        ruleEnabled: enabled,
        afterGrant: added.length,
        afterRevoke: removed.length,
      }),
      ...(dept && { includesDescendants: dept.subtree }),
    };
    return { result, grant, target, enabled, revision: current.revision, before, added, removed };
  }
  async function change(input: Adjustment, context: ExecutionContext) {
    const { result, grant, target, enabled, revision, before, added, removed } = await review(input, context);
    if (!grant || !target || enabled === input.enabled) throw conflict();
    if (
      input.enabled &&
      (!result.active ||
        !result.writable ||
        result.targetSize === result.targetCovered ||
        added.length === before.length)
    )
      throw denied();
    const after = input.enabled ? added : removed;
    const act = {
      shown: { audience: result.name + " · " + target + " · " + before.length + " → " + after.length },
      bound: {
        workspace: context.workspace,
        account: result.account,
        grant,
        enabled: input.enabled,
        revision,
        coverage: createHash("sha256")
          .update(JSON.stringify([before, after]))
          .digest("hex"),
      },
    };
    return { act, grant, after, account: result.account };
  }

  const inspect: Capability<Selection> = {
    definition: {
      ...base,
      id: "chat.pushaudience.inspect",
      kind: "query",
      effect: "none",
      requires: { scopes: ["read"] },
      acts: [{ act: "read", resource: "chat.pushscope" }],
      description:
        "Check one service account's private notification access, active and write status. Optionally preview one department or member. Counts describe allowed recipients, not actual delivery. If organization is false, only delegated rules are visible. Group posts require separate group owner approval.",
      input: { type: "object", additionalProperties: false, properties: selection, required: ["account"] },
      output,
    },
    run: async (input, context) => (await review(input, context)).result,
  };
  const adjust: Capability<Adjustment> = {
    definition: {
      ...base,
      id: "chat.pushaudience.adjust",
      kind: "command",
      effect: "write",
      requires: { scopes: ["write"] },
      acts: [{ act: "manage_access", resource: "chat.pushscope", target: "account", reaches: ["people"] }],
      description:
        "Request approval to add or remove just one private notification rule for a member OR department. Inspect first. Preserve other rules and exclusions. Returns verified coverage.",
      input: {
        type: "object",
        additionalProperties: false,
        properties: { ...selection, enabled: flag },
        required: ["account", "enabled"],
      },
      output,
    },
    alwaysRequireConfirmation: true,
    confirmation: async (input, context) => (await change(input, context)).act,
    async run(input, context) {
      if (!auth?.withGrantChanges || !isInOwnConversation(context) || !verifiedConfirmationOf(context)) throw denied();
      return auth.withGrantChanges(async () => {
        const { act, grant, after, account } = await change(input, context);
        holdToConfirmed(context, act);
        const resource = { workspace: context.workspace, ...grant };
        const subject = { kind: "user" as const, id: account };
        const approved = Object.assign({ ...context }, { [approvedChange]: true });
        if (input.enabled) await auth.grant(approved, resource, subject, "editor");
        else await auth.revoke(approved, resource, subject);
        const checked = await review(input, context);
        if (checked.enabled !== input.enabled || JSON.stringify(checked.before) !== JSON.stringify(after))
          throw conflict();
        return checked.result;
      });
    },
  };
  const catalog: Capability = {
    definition: {
      ...base,
      id: "chat.pushaudience.list",
      kind: "query",
      effect: "none",
      requires: { scopes: ["read"] },
      acts: [{ act: "read", resource: "chat.pushscope" }],
      description:
        "List each service account's private notification audience within the caller's administrative scope.",
      input: { type: "object", additionalProperties: false, properties: {} },
      output: pushDirectorySchema,
    },
    run: (_, context) => list(context),
  };
  const update: Capability<PushChange> = {
    definition: {
      ...base,
      id: "chat.pushaudience.set",
      kind: "command",
      effect: "write",
      requires: { scopes: ["write"] },
      acts: [{ act: "manage_access", resource: "chat.pushscope", target: "account", reaches: ["people"] }],
      description:
        "Replace one service account's private notification audience within the caller's administrative scope. Use the revision from chat.pushaudience.list.",
      input: pushChangeSchema,
      output: { type: "object", required: ["revision"], properties: { revision: { type: "string" } } },
    },
    run: save,
  };
  return { capabilities: [catalog, update as Capability, inspect as Capability, adjust as Capability], recipient };
}
