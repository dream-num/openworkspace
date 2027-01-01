import { createHash } from "node:crypto";
import { promisify } from "node:util";
import { constants, gzip, gunzip } from "node:zlib";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { attachmentRange, contentRevision } from "@open-workspace/core/files";
import type { AttachmentRange } from "@open-workspace/core/files";
import type { GoalBinding } from "@open-workspace/core/projects";
import { readForConfirmation } from "@open-workspace/server-core/capabilities";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Documents } from "@open-workspace/server-core/documents";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import type { PreservedMaterial, ProjectMaterials } from "./material-repository.ts";

interface MaterialContent {
  fileId: string;
  name: string;
  kind: string;
  revision: string;
  nativeRevision?: number;
  snapshot?: unknown;
  dataBase64?: string;
  mediaType?: string;
}

interface UploadIndex {
  size: number;
  hashes: string[];
}

const compress = promisify(gzip);
const decompress = promisify(gunzip);
const chunkSize = 128 * 1024;
export const MAX_MATERIAL_BYTES = 50 * 1024 * 1024;
const tooLarge = () => new WorkspaceError("invalid_input", "This file exceeds the project material size limit.");
const digest = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const missing = () => new WorkspaceError("not_found", "The requested source revision is unavailable.");

// Hash the original stream as Drive does. Independent gzip frames preserve random access after the source changes.
async function pack(input: AsyncIterable<Uint8Array> | Buffer[], stored: { size?: number; sha256?: string }) {
  const hash = createHash("sha256");
  const chunks: string[] = [];
  const index: UploadIndex = { size: 0, hashes: [] };
  const buffer = Buffer.allocUnsafe(chunkSize);
  let used = 0;
  async function flush() {
    const part = buffer.subarray(0, used);
    index.hashes.push(digest(part));
    chunks.push((await compress(part)).toString("base64"));
    used = 0;
  }
  for await (const bytes of input) {
    index.size += bytes.length;
    if (index.size > MAX_MATERIAL_BYTES) throw tooLarge();
    hash.update(bytes);
    for (let start = 0; start < bytes.length;) {
      const count = Math.min(chunkSize - used, bytes.length - start);
      buffer.set(bytes.subarray(start, start + count), used);
      start += count;
      used += count;
      if (used === chunkSize) await flush();
    }
  }
  if (used) await flush();
  if (stored.size !== undefined && stored.size !== index.size) throw missing();
  if (stored.sha256 && hash.digest("hex") !== stored.sha256) throw missing();
  return { index, chunks };
}

async function encode(body: MaterialContent & { index?: UploadIndex }) {
  const bytes = Buffer.from(JSON.stringify(body));
  return { digest: digest(bytes), payload: (await compress(bytes)).toString("base64") };
}

async function uploadBytes(
  repository: ProjectMaterials,
  row: PreservedMaterial,
  index: UploadIndex,
  range?: AttachmentRange,
) {
  const { size, hashes } = index;
  const start = range?.offset ?? 0;
  const end = Math.min(size, start + (range?.length ?? size));
  if (
    !Number.isSafeInteger(size) ||
    size < 0 ||
    size > MAX_MATERIAL_BYTES ||
    hashes.length !== Math.ceil(size / chunkSize) ||
    start > size
  )
    throw missing();
  const first = Math.floor(start / chunkSize);
  const count = Math.ceil(end / chunkSize) - first;
  if (start === end) return Buffer.alloc(0);
  const chunks = await repository.chunks(row.workspace, row.projectId, row.bindingId, first, count);
  if (chunks.length !== count) throw missing();
  async function verifiedChunk(i: number) {
    const position = first + i;
    const expected = Math.min(chunkSize, size - position * chunkSize);
    // Leave room for zlib to finish a full frame without another output buffer or worker round trip.
    const part = await decompress(Buffer.from(chunks[i], "base64"), {
      chunkSize: Math.max(constants.Z_MIN_CHUNK, expected + 1),
      maxOutputLength: chunkSize,
    });
    if (part.length !== expected || digest(part) !== hashes[position]) throw missing();
    return part;
  }
  if (count === 1) {
    const from = first * chunkSize;
    return (await verifiedChunk(0)).subarray(start - from, end - from);
  }
  const bytes = Buffer.alloc(end - start);
  for (let i = 0; i < count; i++) {
    const from = (first + i) * chunkSize;
    const part = await verifiedChunk(i);
    part.copy(bytes, Math.max(0, from - start), Math.max(0, start - from));
  }
  return bytes;
}

export function projectMaterials(options: {
  repository: ProjectMaterials;
  documents(): Documents | undefined;
  registry(): CapabilityRegistry | undefined;
  blobs(): BlobStorage | undefined;
}) {
  const { repository } = options;

  async function preserve(context: ExecutionContext, binding: GoalBinding) {
    const { resource, pinnedNativeRevision: nativeRevision, pinnedRevision } = binding;
    if (resource.type !== "drive.file" || !pinnedRevision) return;
    const documents = options.documents();
    const registry = options.registry();
    const blobs = options.blobs();
    if (!documents || !registry || !blobs) throw new WorkspaceError("not_enabled", "The file provider is unavailable.");
    if (!(await registry.grantAllows(context, resource, "export"))) throw missing();
    const caller = callerOf(context);
    const file = await documents.find(caller, resource.id);
    if (
      !file ||
      file.protected ||
      file.watermark ||
      !(await documents.allowed(caller, file.id, "read")) ||
      !(await documents.allowed(caller, file.id, "export"))
    )
      throw missing();
    let chunks: string[] | undefined;
    const body: MaterialContent & { index?: UploadIndex } = {
      fileId: file.id,
      name: file.name,
      kind: file.kind,
      revision: pinnedRevision,
    };
    if (nativeRevision !== undefined) {
      const value = (await readForConfirmation(
        registry,
        "office.version.snapshot",
        { id: file.id, nativeRevision, inlineParts: true },
        context,
      )) as {
        fileId: string;
        kind: string;
        nativeRevision: number;
        currentRevision: number;
        snapshot?: unknown;
      };
      if (
        value.fileId !== file.id ||
        value.kind !== file.kind ||
        value.nativeRevision !== nativeRevision ||
        value.currentRevision < nativeRevision ||
        !value.snapshot
      )
        throw missing();
      body.nativeRevision = nativeRevision;
      body.snapshot = value.snapshot;
    } else {
      if (String(contentRevision(file)) !== pinnedRevision) throw missing();
      const stored = await documents.bytes?.(caller, file.id);
      if (stored) {
        if ((stored.size ?? 0) > MAX_MATERIAL_BYTES) throw tooLarge();
        const upload = await pack(await blobs.read(stored.key), stored);
        body.mediaType = stored.type;
        body.index = upload.index;
        chunks = upload.chunks;
      } else {
        const data = await documents.read(caller, file.id);
        if (data.snapshot === undefined || String(data.revision) !== pinnedRevision) throw missing();
        body.snapshot = data.snapshot;
      }
      const confirmed = await documents.find(caller, file.id);
      if (!confirmed || String(contentRevision(confirmed)) !== pinnedRevision) throw missing();
    }
    const entry = await documents.entry(context.workspace, file.id);
    if (!entry) throw missing();
    await repository.insert(
      {
        sourceOwner: entry.owner,
        sourceDrive: entry.sharedDriveId ?? entry.driveId,
        workspace: context.workspace,
        projectId: binding.projectId,
        bindingId: binding.id,
        fileId: file.id,
        revision: pinnedRevision,
        ...(await encode(body)),
      },
      chunks,
    );
  }

  // The caller passes a binding obtained from the live, permission-filtered project, never a client object.
  async function read(context: ExecutionContext, binding: GoalBinding, request: Partial<AttachmentRange> = {}) {
    const range = attachmentRange(request);
    const registry = options.registry();
    if (!(await registry?.grantAllows(context, binding.resource, "export"))) throw missing();
    const row = await repository.find(context.workspace, binding.projectId, binding.id);
    if (
      !row ||
      binding.resource.type !== "drive.file" ||
      row.fileId !== binding.resource.id ||
      row.revision !== binding.pinnedRevision
    )
      throw missing();
    const documents = options.documents();
    const caller = callerOf(context);
    const file = await documents?.find(caller, row.fileId);
    if (
      !documents ||
      !file ||
      file.protected ||
      file.watermark ||
      !(await documents.allowed(caller, file.id, "read")) ||
      !(await documents.allowed(caller, file.id, "export"))
    )
      throw missing();
    if (binding.pinnedNativeRevision !== undefined) {
      const check = await registry?.check(
        "office.version.snapshot",
        { id: file.id, nativeRevision: binding.pinnedNativeRevision, inlineParts: true },
        context,
      );
      if (!check || check.refusal) throw missing();
    } else if (file.kind === "upload" && !(await documents.bytes?.(caller, file.id))) throw missing();
    const bytes = await decompress(Buffer.from(row.payload, "base64"));
    if (digest(bytes) !== row.digest) throw missing();
    const { index, ...body } = JSON.parse(bytes.toString("utf8")) as MaterialContent & { index?: UploadIndex };
    if (
      body.fileId !== row.fileId ||
      body.kind !== file.kind ||
      body.revision !== row.revision ||
      body.nativeRevision !== binding.pinnedNativeRevision
    )
      throw missing();
    if (index) {
      const data = await uploadBytes(repository, row, index, range);
      return { ...body, dataBase64: data.toString("base64"), ...(range && { offset: range.offset, size: index.size }) };
    }
    if (range && body.dataBase64 !== undefined) {
      // Older uploads share one gzip frame with their metadata. Verify before repacking, once, under the old digest.
      const { dataBase64, ...metadata } = body;
      const data = Buffer.from(dataBase64, "base64");
      if (range.offset > data.length) throw missing();
      if (data.length > chunkSize) {
        const upload = await pack([data], {});
        const next = await encode({ ...metadata, index: upload.index });
        await repository.repack({ ...row, ...next }, row.digest, upload.chunks);
      }
      return {
        ...metadata,
        offset: range.offset,
        size: data.length,
        dataBase64: data.subarray(range.offset, range.offset + range.length).toString("base64"),
      };
    }
    return body;
  }

  return {
    preserve,
    read,
    async retentionTarget(context: ExecutionContext, binding: GoalBinding) {
      const row = await repository.find(context.workspace, binding.projectId, binding.id);
      if (!row || row.fileId !== binding.resource.id) return;
      return {
        app: "drive" as const,
        resourceId: row.fileId,
        containerId: row.sourceDrive ?? undefined,
        userId: row.sourceOwner,
      };
    },
    savedIds: (workspace: string, projectId: string) => repository.savedIds(workspace, projectId),
    release: (context: ExecutionContext, binding: GoalBinding) =>
      repository.release(context.workspace, binding.projectId, binding.id),
  };
}
