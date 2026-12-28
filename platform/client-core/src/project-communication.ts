import type { PinnedAnchor } from "@open-workspace/core/anchors";
import { useSyncExternalStore } from "react";
import { mayAddToProject, subscribeProjectIdentity, useProjectIdentity } from "./project-identity.ts";

export const projectCommunicationKinds = ["message", "comment", "mailPart"] as const;

export function isProjectCommunication(
  anchor: PinnedAnchor["anchor"],
): anchor is Extract<PinnedAnchor["anchor"], { kind: (typeof projectCommunicationKinds)[number] }> {
  return projectCommunicationKinds.some((kind) => kind === anchor.kind);
}

/** Chat, Mail and Office can link communication without loading Projects at startup. */
export type ProjectPickerTarget = PinnedAnchor & { taskTitle?: string };
export type ProjectCommunicationPickerHandler = (target: ProjectPickerTarget) => void | Promise<void>;

export function createProjectCommunicationPicker(canCollect: () => boolean) {
  let pickerHandler: ProjectCommunicationPickerHandler | undefined;
  const listeners = new Set<() => void>();

  function notify(): void {
    for (const listener of listeners) listener();
  }

  /**
   * Registers the project communication picker (called by `modules/projects/client`).
   * Avoids spurious notifications when the handler is unchanged; returns a stale-safe disposer.
   */
  function registerProjectCommunicationPicker(handler: ProjectCommunicationPickerHandler | undefined): () => void {
    if (pickerHandler !== handler) {
      pickerHandler = handler;
      notify();
    }
    return () => {
      if (pickerHandler === handler && handler !== undefined) {
        pickerHandler = undefined;
        notify();
      }
    };
  }

  function hasProjectCommunicationPicker(): boolean {
    return pickerHandler !== undefined && canCollect();
  }

  function subscribeProjectCommunicationPicker(listener: () => void): () => void {
    listeners.add(listener);
    const unsubIdentity = subscribeProjectIdentity(listener);
    return () => {
      listeners.delete(listener);
      unsubIdentity();
    };
  }

  /** Opens the project communication picker for `target`. Safely guards async rejections and returns `false` when unregistered or disabled. */
  function openProjectCommunicationPicker(target: ProjectPickerTarget): boolean {
    if (
      !isProjectCommunication(target.anchor) &&
      !(
        target.anchor.kind === "task" &&
        target.resource.type === "todos.item" &&
        target.resource.id === target.anchor.taskId &&
        target.taskTitle
      )
    )
      return false;
    if (!hasProjectCommunicationPicker() || !pickerHandler) return false;
    try {
      void Promise.resolve(pickerHandler(target)).catch(() => undefined);
    } catch {
      return false;
    }
    return true;
  }

  return {
    registerProjectCommunicationPicker,
    hasProjectCommunicationPicker,
    subscribeProjectCommunicationPicker,
    openProjectCommunicationPicker,
  };
}

export const {
  registerProjectCommunicationPicker,
  hasProjectCommunicationPicker,
  subscribeProjectCommunicationPicker,
  openProjectCommunicationPicker,
} = createProjectCommunicationPicker(mayAddToProject);

/** Linking from a space or personal list leaves task access with its original list. */
export function useTaskProjectPicker() {
  const workspace = useProjectIdentity().snapshot?.workspaceId;
  const enabled = useSyncExternalStore(subscribeProjectCommunicationPicker, hasProjectCommunicationPicker);
  if (!workspace || !enabled) return;
  return (task: { id: string; title: string }, listId: string) =>
    openProjectCommunicationPicker({
      resource: { workspace, type: "todos.item", id: task.id },
      anchor: { kind: "task", listId, taskId: task.id },
      taskTitle: task.title,
    });
}
