import { WorkspaceError } from "@open-workspace/core/errors";
import type {
  AppliedStarterPack, DemoShareAction, DemoShareStatus, StarterPackAppliedResources, StarterPackId,
} from "@open-workspace/core/starter-packs";
import type { OrganizationRepository } from "./repository.ts";

interface PrivateResources extends StarterPackAppliedResources {
  sharing?: { choices: Record<string, "hidden" | "minimized"> };
}

export function shareStatus(entry: AppliedStarterPack, user: string): DemoShareStatus | undefined {
  if (entry.status !== "applied" || !entry.resources.team?.spaceId || !entry.resources.team.memberIds.length) return;
  const sharing = (entry.resources as PrivateResources).sharing;
  return { prompt: sharing?.choices["user:" + user] ?? "first" };
}

export function preserveSharing(entry: AppliedStarterPack, current?: AppliedStarterPack): AppliedStarterPack {
  const sharing = (current?.resources as PrivateResources | undefined)?.sharing;
  if (!sharing || entry.status !== "applied" || !entry.resources.team?.spaceId
      || current?.resources.team?.spaceId !== entry.resources.team.spaceId) return entry;
  const resources: PrivateResources = { ...entry.resources, sharing: { choices: sharing.choices } };
  return { ...entry, resources };
}

export function demoSharing(repository: OrganizationRepository) {
  return {
    async manage(workspace: string, user: string, packId: StarterPackId, spaceId: string, action: DemoShareAction) {
      return repository.atomically(async store => {
        const entry = await store.starterPack(workspace, packId);
        if (!entry || !shareStatus(entry, user) || entry.resources.team?.spaceId !== spaceId) {
          throw new WorkspaceError("not_found", "The sample team is no longer installed.");
        }
        const resources: PrivateResources = entry.resources;
        const choices = resources.sharing?.choices ?? {};
        choices["user:" + user] = action === "hide" ? "hidden" : "minimized";
        resources.sharing = { choices };
        await store.putStarterPack(entry);
        return {};
      });
    },
  };
}
