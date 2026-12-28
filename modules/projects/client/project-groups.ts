import { currentSession } from "@open-workspace/client-core/account";
import { appById, turnedOff } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { translate } from "@open-workspace/client-core/i18n";
import { normalizeGroupSlug } from "@open-workspace/core/groups";
import type { GroupDetail, GroupSpacePlan, GroupSpacePreview, GroupSubscription } from "@open-workspace/core/groups";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { projectApi } from "./project-api";

export const groupType = ["organization", "group"].join(".");
export const conversationType = "chat.conversation";

// The server omits direct participants from the permission-filtered execution group.
export function projectPeople(goal: ProjectRecord) {
  return [...goal.participants, ...(goal.teamMembers ?? [])];
}

export function available(id: "groups" | "chat") {
  const session = currentSession();
  const app = appById(id);
  return Boolean(
    app && session && !turnedOff(app, session.servicesOff) && session.principal?.workspace?.role !== "guest",
  );
}

export function groupCreationAllowed(signal: AbortSignal) {
  return callCapability<{ allowed: boolean }>("organization.group.creation", {}, { signal });
}

export function browseGroups(signal?: AbortSignal) {
  return callCapability<GroupDetail[]>("organization.group.browse", { filter: "all" }, { signal });
}

function normalized(value: string) {
  return value.normalize("NFKC").trim().replace(/\s+/g, " ").toLowerCase();
}

export function duplicateGroup(groups: GroupDetail[], name: string, email?: string) {
  return groups.find(
    (group) =>
      normalized(group.name) === normalized(name) ||
      (email?.trim() && group.email && normalized(group.email) === normalized(email)),
  );
}

// A project reference never grants project access to the group or enrolls anyone in an existing group.
export async function linkGroup(goal: ProjectRecord, id: string, type = groupType) {
  await projectApi.bindResource({
    projectId: goal.id,
    resource: { workspace: goal.workspaceId, type, id },
    bindingRole: "chat_space",
  });
}

export interface GroupOptions {
  name: string;
  chat: boolean;
  mail: boolean;
  email: string;
  subscription: GroupSubscription;
  notify: boolean;
}

export function groupDefaults(goal: ProjectRecord): GroupOptions {
  return {
    name: goal.title.slice(0, 160).trim(),
    chat: available("chat"),
    mail: false,
    email: "",
    subscription: "each",
    notify: false,
  };
}

export class GroupCreatedError extends Error {}

export async function createProjectGroup(
  goal: ProjectRecord,
  options = groupDefaults(goal),
  members: { userId: string }[] = goal.participants,
): Promise<void> {
  const name = options.name.trim();
  const email = options.mail ? options.email.trim() : "";
  // Check visible names again at submit. The directory enforces address uniqueness across the organization.
  if (duplicateGroup(await browseGroups(), name, email)) throw new Error(translate("projects.team.duplicate"));
  const slug = (normalizeGroupSlug(name).slice(0, 48) || "project") + "-" + crypto.randomUUID().slice(0, 8);
  const group = await callCapability<GroupDetail>("organization.group.create", {
    name,
    ...(options.mail ? (email ? { email } : { slug }) : {}),
    initialMembers: members.map((person) => ({ id: person.userId, role: "member" })),
    subscription: options.mail ? options.subscription : "each",
    settings: {
      joinPolicy: "invited_only",
      discoverable: false,
      postPolicy: "members",
      archiveVisibility: "members",
      distributionEnabled: options.mail,
    },
  });
  // Record each successful step. On a later failure leave the created group accessible for repair.
  try {
    await linkGroup(goal, group.id);
    await projectApi.grantShare(goal.id, { kind: "group", id: group.id }, "editor");
  } catch {
    throw new GroupCreatedError(translate("projects.team.linkFailed", undefined, { name: group.name }));
  }
  let roomId: string | undefined;
  if (options.chat) {
    try {
      const plan: GroupSpacePlan = {
        groupId: group.id,
        name: group.name.slice(0, 128),
        mode: "incremental",
        add: true,
        remove: true,
      };
      const preview = await callCapability<GroupSpacePreview>("chat.spacegroup.preview", plan);
      if (preview.removing.length) throw new Error(translate("projects.team.chatFailed"));
      const room = await callCapability<{ conversation: string }>("chat.spacegroup.apply", {
        ...plan,
        token: preview.token,
      });
      await linkGroup(goal, room.conversation, conversationType);
      roomId = room.conversation;
    } catch {
      throw new GroupCreatedError(translate("projects.team.chatFailed"));
    }
  }
  await projectApi.progress({
    projectId: goal.id,
    version: goal.progress?.version ?? 0,
    action: "team",
    teamId: group.id,
    roomId,
  });
  if (options.mail && options.notify) {
    try {
      await callCapability("organization.group.topic.create", {
        groupId: group.id,
        subject: group.name,
        distribute: true,
        body: translate("projects.team.welcome", undefined, { name: group.name }),
      });
    } catch {
      throw new GroupCreatedError(translate("projects.team.notificationFailed"));
    }
  }
}
