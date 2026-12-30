import type { DraftUpload } from "@open-workspace/client-core/apps";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import type { FileCheck } from "./api";

/*
 * Bounded concurrency runner and state helpers for the Chat composer's multi-file upload queue (CHAT-042, CHAT-151).
 * Keeps at most MAX_CONCURRENT_UPLOADS uploads (and their thumbnail generation) in flight at once so dropping many
 * files stays responsive, and allows cancelling queued items or retrying failed ones without disturbing typed text.
 */

export const MAX_CONCURRENT_UPLOADS = 2;
export const MAX_ATTACHMENTS = 20;

export type UploadState = "uploading" | "ready" | "failed";

export interface QueuedAttachment {
  /** Stable local identifier for queue tracking, retry, and removal before a Drive id exists. */
  key: string;
  /** Drive file id once uploaded or picked from Drive. */
  id?: string;
  staged?: DraftUpload;
  /** Forwarding from another app is an explicit one-time handoff in this tab. */
  oneTime?: boolean;
  progress?: number;
  name: string;
  state: UploadState;
  /** Original File kept in memory so Retry re-uploads the exact file without re-picking. */
  file?: File;
  /** Drive picks can be native documents with no extension, or uploads with a known media type. */
  drive?: WorkspaceFile;
  /** Optional local thumbnail data URL generated during upload. */
  preview?: string;
  /** Localized or server error text when state === "failed". */
  error?: string;
  /** Only this composer knows the source. Restoring a Drive id must never restore permission to share it. */
  captured?: "screenshot" | "recording" | "clipboard";
}

export type SavedAttachment = Pick<QueuedAttachment, "key" | "name" | "id" | "staged">;

/** Never write a blob, cover or a cached Drive permission to localStorage. */
export function savedAttachments(items: readonly QueuedAttachment[]): SavedAttachment[] {
  return items.filter((item) => !item.oneTime).map(({ key, id, name, staged }) => ({ key, id, name, staged }));
}

export function restoreAttachments(items: SavedAttachment[] | undefined, unavailable: string): QueuedAttachment[] {
  if (!Array.isArray(items)) return [];
  return items.slice(0, MAX_ATTACHMENTS).flatMap<QueuedAttachment>((item) => {
    if (typeof item?.name !== "string" || typeof item.key !== "string") return [];
    const { key, name, staged, id } = item;
    if (
      staged &&
      staged.id &&
      typeof staged.id === "string" &&
      typeof id === "string" &&
      id &&
      staged.fileId === id &&
      staged.expiresAt > Date.now()
    ) {
      return [{ key, name, id, staged, state: "ready" as const }];
    }
    if (!staged && typeof id === "string" && id) return [{ key, id, name, state: "uploading" as const }];
    return [{ key, name, state: "failed" as const, error: unavailable }];
  });
}

export function canSendAttachments(items: readonly QueuedAttachment[]): boolean {
  return !items.some((item) => item.state === "uploading" || item.state === "failed");
}

export function readyAttachmentIds(items: readonly QueuedAttachment[]): string[] {
  return items.flatMap((item) => (item.state === "ready" && item.id ? [item.id] : []));
}

const pictureTypes = new Set(["image/png", "image/jpeg", "image/webp"]);

/** Only pictures still private to this draft can offer view access on Send (CHAT-041, CHAT-042). */
export function freshPicturesOnly(items: readonly QueuedAttachment[]): boolean {
  return (
    items.length > 0 &&
    items.every(
      (item) =>
        item.state === "ready" &&
        item.staged !== undefined &&
        item.staged.fileId === item.id &&
        (item.captured === "screenshot" || item.captured === "clipboard") &&
        pictureTypes.has(item.file?.type ?? ""),
    )
  );
}

/** The send capability shares every attachment. Ask if the check differs from what the composer showed. */
export function fileAccessAction(check: FileCheck, files: string[], viewers?: number) {
  if (check.external) return "ask";
  if (!check.files.some((entry) => entry.cannotOpen.length)) return "send";
  if (!viewers || check.files.length !== files.length) return "ask";
  for (const [index, entry] of check.files.entries()) {
    if (
      entry.file.id !== files[index] ||
      entry.file.state !== "ok" ||
      entry.file.kind !== "upload" ||
      !pictureTypes.has(entry.file.mediaType ?? "") ||
      entry.cannotOpen.length !== viewers ||
      !entry.canShare ||
      !entry.grantable?.includes("viewer")
    )
      return "ask";
  }
  return "share";
}

interface PendingTask {
  key: string;
  run: (signal: AbortSignal) => Promise<void>;
}

export interface UploadRunner {
  enqueue(key: string, run: PendingTask["run"]): void;
  cancel(key: string): void;
  isCancelled(key: string): boolean;
  dispose(): void;
  inFlight(): number;
  queued(): number;
}

export function createUploadRunner(concurrency = MAX_CONCURRENT_UPLOADS): UploadRunner {
  const limit = Math.max(1, concurrency);
  let active = 0;
  let disposed = false;
  const pending: PendingTask[] = [];
  const cancelled = new Set<string>();
  const running = new Map<string, AbortController>();

  function pump() {
    while (!disposed && active < limit && pending.length > 0) {
      const next = pending.shift()!;
      if (cancelled.has(next.key)) continue;
      active += 1;
      const controller = new AbortController();
      running.set(next.key, controller);
      void next
        .run(controller.signal)
        .catch(() => {})
        .finally(() => {
          running.delete(next.key);
          active -= 1;
          pump();
        });
    }
  }

  return {
    enqueue(key, run) {
      if (disposed) return;
      cancelled.delete(key);
      pending.push({ key, run });
      pump();
    },
    cancel(key) {
      cancelled.add(key);
      running.get(key)?.abort();
      for (let index = pending.length - 1; index >= 0; index -= 1) {
        if (pending[index].key === key) pending.splice(index, 1);
      }
    },
    isCancelled(key) {
      return disposed || cancelled.has(key);
    },
    dispose() {
      disposed = true;
      for (const controller of running.values()) controller.abort();
      pending.length = 0;
      cancelled.clear();
    },
    inFlight: () => active,
    queued: () => pending.length,
  };
}
