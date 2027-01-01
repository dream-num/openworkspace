import type { Session } from "@open-workspace/core/api";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { PROJECT_CAPABILITIES, PROJECT_EVENTS } from "@open-workspace/core/projects";
import type { ActiveGoalSummary, ProjectIdentitySnapshot } from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { createElement, useEffect, useSyncExternalStore } from "react";
import type { ComponentType } from "react";
import { currentSession, isCurrentSuiteEnabled, sessionScope, subscribeSession, useSession } from "./account.ts";
import { callCapability } from "./capabilities.ts";
import { liveChannel } from "./live.ts";

/*
 * Shared Client-Core Project access Service (ADR 0122).
 *
 * Single source of truth across Drive, Office, Chat, Mail, Calendar, Meet, and Shell for:
 *   - Whether the signed-in user may initiate Projects (`canInitiateGoal`)
 *   - Which active Projects they participate in and their exact role (`owner`/`decider`/`contributor`/`observer`)
 *   - Whether communication can be added to a project (`mayAddToProject`)
 *
 * Syncs automatically on session changes and over the shared `live` channel whenever goals
 * or the organization's project creation policy change.
 */

export interface ProjectIdentityState {
  loaded: boolean;
  snapshot?: ProjectIdentitySnapshot;
}

const LIVE_EVENT_TYPES = [
  PROJECT_EVENTS.goalCreated,
  PROJECT_EVENTS.goalUpdated,
  PROJECT_EVENTS.goalArchived,
  PROJECT_EVENTS.goalReopened,
  PROJECT_EVENTS.policyUpdated,
];

let state: ProjectIdentityState = { loaded: false };
let activeScope: string | undefined;
let inflight: Promise<ProjectIdentitySnapshot | undefined> | undefined;
let stopLive: (() => void) | undefined;
let initializedSessionWatch = false;
const listeners = new Set<() => void>();
const targets = new Map<string, { type: string; id: string; readers: number }>();

// A service change can end access without changing the signed-in person or organization.
function projectScope(who: Session | null | undefined) {
  return who?.servicesOff?.includes("projects") ? undefined : sessionScope(who);
}

function notify(): void {
  for (const listener of listeners) listener();
}

function ensureSessionWatcher(): void {
  if (initializedSessionWatch) return;
  initializedSessionWatch = true;
  subscribeSession(() => {
    const nextScope = projectScope(currentSession());
    if (nextScope !== activeScope) {
      resetForScope(nextScope);
      if (nextScope) void refreshProjectIdentity();
    }
  });
}

function resetForScope(nextScope: string | undefined): void {
  stopLive?.();
  stopLive = undefined;
  inflight = undefined;
  targets.clear();
  activeScope = nextScope;
  state = { loaded: false };
  notify();
}

function ensureLiveSubscription(scope: string): void {
  if (stopLive || typeof window === "undefined") return;
  void liveChannel()
    .then((channel) => {
      if (activeScope !== scope || stopLive) return;
      stopLive = channel.listen(
        LIVE_EVENT_TYPES,
        () => {
          void refreshProjectIdentity();
        },
        () => {
          void refreshProjectIdentity();
        },
      );
    })
    .catch(() => undefined);
}

export async function refreshProjectIdentity(): Promise<ProjectIdentitySnapshot | undefined> {
  ensureSessionWatcher();
  const who = currentSession();
  const scope = projectScope(who);
  if (!who?.principal?.workspace || !scope) {
    if (activeScope !== undefined || state.snapshot !== undefined) {
      resetForScope(undefined);
    }
    return undefined;
  }
  if (scope !== activeScope) {
    resetForScope(scope);
  }
  if (!isCurrentSuiteEnabled(FEATURE_SUITES.projectsCore)) {
    state = { loaded: true, snapshot: undefined };
    notify();
    return undefined;
  }
  if (inflight) return inflight;

  const expectedScope = scope;
  const bindingTargets = Array.from(targets.values(), ({ type, id }) => ({ type, id }));
  const run = callCapability<ProjectIdentitySnapshot>(
    PROJECT_CAPABILITIES.identityMe,
    bindingTargets.length <= 100 ? { bindingTargets } : {},
  )
    .then((snapshot) => {
      if (activeScope !== expectedScope || inflight !== run) return undefined;
      state = { loaded: true, snapshot };
      ensureLiveSubscription(expectedScope);
      notify();
      return snapshot;
    })
    .catch(() => {
      if (activeScope !== expectedScope || inflight !== run) return undefined;
      state = { ...state, loaded: true };
      notify();
      return undefined;
    })
    .finally(() => {
      if (inflight === run) inflight = undefined;
    });

  inflight = run;
  return run;
}

export function getProjectIdentityState(): ProjectIdentityState {
  ensureSessionWatcher();
  const who = currentSession();
  const scope = projectScope(who);
  if (scope && scope !== activeScope) {
    resetForScope(scope);
    void refreshProjectIdentity();
  } else if (scope && !state.loaded && !inflight && isCurrentSuiteEnabled(FEATURE_SUITES.projectsCore)) {
    void refreshProjectIdentity();
  }
  return state;
}

export function subscribeProjectIdentity(listener: () => void): () => void {
  ensureSessionWatcher();
  listeners.add(listener);
  const unsubSession = subscribeSession(listener);
  return () => {
    listeners.delete(listener);
    unsubSession();
  };
}

export function goalsForResource(type: string, id: string): ActiveGoalSummary[] {
  const normType = type === "file" ? FILE_RESOURCE : type;
  const active = state.snapshot?.activeGoals ?? [];
  return active.filter((g) =>
    g.boundResources.some((b) => (b.type === "file" ? FILE_RESOURCE : b.type) === normType && b.id === id),
  );
}

/**
 * Determines whether "Add to project" controls for selected communication
 * should be displayed for the signed-in caller across workspace apps.
 *
 * - Under `scoped` initiation policy (enterprise strict mode): ONLY users holding an active
 *   `owner`, `decider`, or `contributor` role on at least one active Project see collection buttons.
 * Project creation permission alone never implies an active project.
 */
export function mayAddToProject(): boolean {
  if (!isCurrentSuiteEnabled(FEATURE_SUITES.projectsCore)) return false;
  const who = currentSession();
  if (!who) return false;
  if (!who?.principal?.workspace) return false;
  if (who.principal.workspace.role === "guest") return false;
  const current = getProjectIdentityState();
  return current.snapshot?.hasActiveCollectorIdentity ?? false;
}

export function useProjectIdentity(resource?: { type: string; id: string }) {
  const session = useSession();
  const current = useSyncExternalStore(subscribeProjectIdentity, getProjectIdentityState, getProjectIdentityState);
  const scope = projectScope(session);

  useEffect(() => {
    if (scope && !current.loaded) {
      void refreshProjectIdentity();
    }
  }, [scope, current.loaded]);

  const type = resource?.type,
    id = resource?.id;
  useEffect(() => {
    if (!scope || !type || !id) return;
    const key = JSON.stringify([scope, type, id]);
    const target = targets.get(key) ?? { type, id, readers: 0 };
    targets.set(key, target);
    if (++target.readers === 1) {
      // An identity read already in flight has no editor bindings. Wait for it
      // before requesting the current set of open resources together.
      void Promise.resolve(inflight).then(() => {
        if (scope === activeScope && targets.has(key)) void refreshProjectIdentity();
      });
    }
    return () => {
      if (!--target.readers) targets.delete(key);
    };
  }, [scope, type, id]);

  const activeGoals = current.snapshot?.activeGoals ?? [];
  const resourceGoals = resource
    ? activeGoals.filter((g) =>
        g.boundResources.some(
          (b) =>
            (b.type === "file" ? FILE_RESOURCE : b.type) ===
              (resource.type === "file" ? FILE_RESOURCE : resource.type) && b.id === resource.id,
        ),
      )
    : [];
  return {
    loaded: current.loaded,
    snapshot: current.snapshot,
    canInitiateGoal: current.snapshot?.canInitiateGoal ?? false,
    initiationPolicyMode: current.snapshot?.initiationPolicyMode ?? "everyone",
    activeGoals,
    resourceGoals,
    hasActiveProjectIdentity: activeGoals.length > 0,
    hasActiveCollectorIdentity: current.snapshot?.hasActiveCollectorIdentity ?? false,
    hasActiveDeciderIdentity: current.snapshot?.hasActiveDeciderIdentity ?? false,
    refresh: refreshProjectIdentity,
  };
}

// ---------------------------------------------------------------------------
// Lazy Editor Goal Bar & Attached Decision Chain Slot (keeps entry script light)
// ---------------------------------------------------------------------------

export interface EditorGoalSlotProps {
  fileId: string;
  fileName: string;
  fileKind: string;
  canEdit: boolean;
  compact?: boolean;
}

export type EditorGoalSlotRenderer = ComponentType<EditorGoalSlotProps>;

let editorGoalRenderer: EditorGoalSlotRenderer | undefined;
const slotListeners = new Set<() => void>();

export function registerEditorGoalSlot(renderer: EditorGoalSlotRenderer | undefined): () => void {
  if (editorGoalRenderer !== renderer) {
    editorGoalRenderer = renderer;
    for (const l of slotListeners) l();
  }
  return () => {
    if (editorGoalRenderer === renderer && renderer !== undefined) {
      editorGoalRenderer = undefined;
      for (const l of slotListeners) l();
    }
  };
}

function subscribeEditorSlot(listener: () => void): () => void {
  slotListeners.add(listener);
  return () => {
    slotListeners.delete(listener);
  };
}

function getEditorSlot(): EditorGoalSlotRenderer | undefined {
  return editorGoalRenderer;
}

export function EditorGoalSlot(props: EditorGoalSlotProps) {
  const Renderer = useSyncExternalStore(subscribeEditorSlot, getEditorSlot, getEditorSlot);
  if (!Renderer) return null;
  return createElement(Renderer, props);
}

// The task panel is shared by Tasks and Calendar. Only the installed Projects client provides its discussion.
export type TaskDiscussionProps = { projectId: string; taskId: string };
let taskDiscussion: ComponentType<TaskDiscussionProps> | undefined;

export function registerTaskDiscussion(renderer: ComponentType<TaskDiscussionProps>) {
  taskDiscussion = renderer;
  for (const listener of slotListeners) listener();
  return () => {
    if (taskDiscussion !== renderer) return;
    taskDiscussion = undefined;
    for (const listener of slotListeners) listener();
  };
}

export function TaskDiscussionSlot(props: TaskDiscussionProps) {
  const Renderer = useSyncExternalStore(
    subscribeEditorSlot,
    () => taskDiscussion,
    () => undefined,
  );
  if (!Renderer || !isCurrentSuiteEnabled(FEATURE_SUITES.projectsCore)) return null;
  return createElement(Renderer, props);
}
