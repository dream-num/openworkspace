import { can } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { download } from "@open-workspace/client-core/shell";
import { readContent } from "@open-workspace/client-core/storage";
import { portableSnapshot } from "@open-workspace/core/files";
import { reviewContent } from "./review-content";

/** Keep downloads from Drive and approval attachments in the same portable format. */
export async function downloadEntry(file: WorkspaceFile, version?: number) {
  if (!can(file, "canDownload")) return;
  const content = version ? await reviewContent(file, version) : await readContent(file.id);
  if (content instanceof Blob) return { name: file.importName ?? file.name, blob: content };
  if (content === undefined) return;
  return {
    name: file.name + ".univer.json",
    blob: new Blob([portableSnapshot(file.kind, file.name, content)], { type: "application/json" }),
  };
}

export async function downloadArchive(files: WorkspaceFile[], versions?: Record<string, number>) {
  const { zipSync } = await import("fflate");
  const entries: Record<string, Uint8Array> = Object.create(null);
  for (const [index, file] of files.entries()) {
    const entry =
      !file.protected && !file.trashedAt && !file.source && (await downloadEntry(file, versions?.[file.id]));
    if (!entry) throw new Error("Attachment unavailable");
    // Flat, unique paths even if several attachments share a name or contain separators.
    const name = entry.name.replace(/(?:[^\x20-\uffff]|[\\/:*?"<>|])/g, "_");
    entries[index + 1 + " - " + name] = new Uint8Array(await entry.blob.arrayBuffer());
  }
  const bytes = zipSync(entries, { level: 0 });
  download(new Blob([bytes], { type: "application/zip" }), "attachments.zip");
}
