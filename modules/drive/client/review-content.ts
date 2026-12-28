import { kindById } from "@open-workspace/client-core/apps";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { can } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { readContent, readUpload } from "@open-workspace/client-core/storage";
import type { FileVersionsAndApprovals } from "@open-workspace/core/drive-approvals";
import { documentVersionRoute } from "@open-workspace/core/navigation";

export function reviewPath(file: WorkspaceFile, version: number) {
  return "#" + documentVersionRoute(file.id, version);
}

/** A preview and its archive entry must refer to the same revision, even if the live file changes. */
export async function reviewContent(file: WorkspaceFile, version?: number, signal?: AbortSignal) {
  if (file.protected || file.source || file.trashedAt) return;
  const { id } = file;
  if (file.kind === "upload") return readUpload(id, version);
  const read = () => readContent(id);
  if (["sheet", "doc", "smartdoc", "slide", "base", "board", "pdf"].includes(file.kind)) {
    const inlineParts = can(file, "canExport") && !file.watermark;
    try {
      // A live edit can precede the first Drive mirror. Preview the exact
      // native revision and keep submitted requests on their original pin.
      const provider = !version && signal ? await kindById(file.kind)?.revisions?.() : undefined;
      const nativeRevision = provider && signal ? await provider.current(id, signal) : undefined;
      if (!version && !nativeRevision) return read();
      const pin = version ? { docVersion: version } : { nativeRevision };
      const value = await callCapability<{
        fileId: string;
        versionNumber?: number;
        nativeRevision: number;
        snapshot: unknown;
      }>("office.version.snapshot", { id, ...pin, inlineParts }, { signal });
      if (value.fileId !== id || (version ? value.versionNumber !== version : value.nativeRevision !== nativeRevision))
        return;
      return value.snapshot;
    } catch (error) {
      // A deployment without the collaboration module still has a versioned Drive content row.
      if (!(error instanceof CapabilityRefusal) || error.code !== "unavailable") throw error;
    }
  }

  if (!version) return read();
  // Non-collaborative editors only retain the current body.
  // Check on both sides of the read, so a concurrent replacement cannot be mistaken for the pin.
  const current = async () => {
    const result = await callCapability<FileVersionsAndApprovals>("drive.file.versions", { id }, { signal });
    return result.fileId === id && result.currentVersion === version;
  };
  if (!(await current())) return;
  const body = await read();
  return (await current()) ? body : undefined;
}
