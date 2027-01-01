import type { RunAttachment } from "@open-workspace/copilot-contracts";
import type { CatalogEntry } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { attachmentReadCapability, ocrImageType } from "@open-workspace/core/drive-ai";
import type { PdfReadResult } from "@open-workspace/core/drive-ai";
import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import { contentRevision, isContainer } from "@open-workspace/core/files";
import { words } from "@open-workspace/server-core/agent-access";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Documents } from "@open-workspace/server-core/documents";
import type { OfficeUploadPassages, UploadPassages } from "@open-workspace/server-core/knowledge";
import { excerpts, materialBudget } from "@open-workspace/server-core/models";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import { excerptStart } from "./project-excerpts.ts";
import type { StoredRun } from "./repository.ts";

/*
 * Drive-backed Copilot attachments: the folder uploads go to, on-demand reading, and multimodal vision image loading.
 * Every attachment is a normal Drive file subject to Drive permissions, protection rules (decision 0044), legal holds
 * and V.4 outbound DLP, and stays until its person deletes it.
 */

export const MAX_ATTACHMENTS = 10;
export const MAX_INLINE_IMAGES = 4;
export const MAX_INLINE_IMAGE_BYTES = 10 * 1024 * 1024;

const RASTER_IMAGE_TYPES = new Set(["image/png", "image/jpeg", "image/webp", "image/gif"]);

export interface InlineImagePart {
  type: "image";
  data: string;
  mimeType: string;
}

export interface LoadedAttachmentImages {
  images: InlineImagePart[];
  inlineIds: Set<string>;
  omittedReasons: Map<string, string>;
}

export type AttachmentDocuments = Partial<
  Pick<Documents, "find" | "capabilities" | "entry" | "bytes" | "uploadFolder" | "findUploadFolder" | "rename">
>;

function normalizeMediaType(mediaType?: string): string | undefined {
  const normalized = mediaType?.split(";")[0]?.trim().toLowerCase();
  return normalized || undefined;
}

/** True only for raster image types sent to vision models; explicitly excludes SVG. */
export function isRasterImageType(mediaType?: string): boolean {
  const normalized = normalizeMediaType(mediaType);
  return Boolean(normalized && RASTER_IMAGE_TYPES.has(normalized));
}

export { attachmentReadCapability };

/** Only consult Knowledge for image turns. Drive still checks the live policy on every read. */
export async function ocrAttachments(
  workspace: string,
  files: readonly RunAttachment[],
  inline: ReadonlySet<string>,
  reader?: () => Pick<UploadPassages, "ocrPolicy"> | undefined,
) {
  const images = files.filter((file) => inline.has(file.id) || attachmentReadCapability(file) === "drive.image.read");
  if (!images.length) return;
  const eligible = new Set<string>();
  const candidates = images.filter((file) => !inline.has(file.id));
  if (!candidates.length) return eligible;
  const recognizes = await reader?.()
    ?.ocrPolicy?.(workspace)
    .catch(() => undefined);
  for (const file of candidates) {
    const type = ocrImageType(file.mediaType);
    if (type && recognizes?.(type, file.size ?? 0)) eligible.add(file.id);
  }
  return eligible;
}

/** Keep a deck's text in page order. Decorative shapes and coordinates can exhaust the tool budget before page two. */
function summaryMaterial(capability: string, output: unknown) {
  if (capability === "office.slide.read") {
    const deck = output as { slides: { number: number; elements: { text?: string }[]; notes?: string }[] };
    const slides = deck.slides.map((page) => ({
      number: page.number,
      text: page.elements.map((element) => element.text).filter(Boolean),
      notes: page.notes,
    }));
    return slides.some((page) => page.text.length || page.notes?.trim()) ? { slides } : undefined;
  }
  if (
    capability === "drive.archive.read" &&
    !(output as { entries: { text?: string }[] }).entries.some((entry) => entry.text?.trim())
  )
    return undefined;
  if (capability === "drive.image.read" && !(output as { text: string }).text.trim()) return undefined;
  if (capability === "drive.pdf.read" && !(output as PdfReadResult).pages.some((page) => page.text.trim()))
    return undefined;
  if (typeof output === "string" && !output.trim()) return undefined;
  return output;
}

/** Tool results in a device turn are serialized. A successful, empty OCR or PDF result proves nothing. */
export function hasReading(capability: string, text: string) {
  if (!/^(drive|office)\..+\.read$/.test(capability) || !text.trim()) return false;
  if (capability === "drive.file.read") return true;
  try {
    return !!summaryMaterial(capability, JSON.parse(text));
  } catch {
    return false;
  }
}

/** A card summary can read only the server-resolved file with the reader for its actual kind. */
export function selectedAttachment(file: RunAttachment) {
  const capability = attachmentReadCapability(file);
  if (!capability) throw new WorkspaceError("unsupported", "This file has no supported text reader.");
  const input = { id: file.id };
  return {
    read: { capability, input },
    omitReadSummary: true,
    material(output: unknown) {
      return summaryMaterial(capability, output);
    },
    allows(entry: CatalogEntry) {
      return entry.id === capability;
    },
    check(id: string, given: Record<string, unknown>): Record<string, unknown> {
      if (id !== capability || given.id !== file.id || Object.keys(given).length !== 1) {
        throw new WorkspaceError("forbidden", "This summary can read only the attached file.");
      }
      return input;
    },
  };
}

export interface AttachmentExcerpt {
  file: string;
  name: string;
  excerpt: string | null;
  truncated: boolean;
}

interface Readers {
  documents?: AttachmentDocuments;
  blobs?: Pick<BlobStorage, "read">;
  registry: CapabilityRegistry;
  officeUploads?(): OfficeUploadPassages | undefined;
}

/** Read the original only through Drive's export grant. Never import it into the person's Drive. */
async function officeText(deps: Readers, context: ExecutionContext, file: RunAttachment) {
  if (file.kind !== "upload" || !deps.documents?.bytes || !deps.blobs) return;
  const office = deps.officeUploads?.();
  const format = office?.format(file.name, file.mediaType);
  if (!office || !format) return;
  const limit = 10 * 1024 * 1024;
  const source = await deps.documents.bytes(callerOf(context), file.id);
  if (!source || (source.size ?? 0) > limit) return;
  const bytes = await readBlobBounded(deps.blobs, source.key, limit);
  if (!bytes) return;
  return (await office.read(bytes, format, file.id)).map((part) => part.text).join("\n");
}

/** Both a mention and a private program turn use the same bounded, read-only evidence.
 * Null distinguishes an unreadable attachment from one that was not supplied. */
export async function attachmentExcerpts(
  deps: Readers,
  context: ExecutionContext,
  files: readonly RunAttachment[],
  inline: ReadonlySet<string>,
  query: string,
  options: { signal?: AbortSignal; did?(id: string): void; program?: boolean },
) {
  const terms = words(query);
  const results: AttachmentExcerpt[] = [];
  let remaining = 16_000;
  for (const file of files) {
    options.signal?.throwIfAborted();
    if (inline.has(file.id)) continue;
    const result: AttachmentExcerpt = { file: file.id, name: file.name, excerpt: null, truncated: false };
    results.push(result);
    const limit = Math.min(4_000, remaining);
    if (!limit) {
      result.truncated = true;
      continue;
    }
    try {
      const capability = attachmentReadCapability(file);
      let text: string | undefined;
      if (capability) {
        // Do not start OCR, expand archives or call external services just because a program sees a room.
        if (options.program && capability !== "drive.file.read" && !capability.startsWith("office.")) continue;
        const selection = selectedAttachment(file);
        const rule = await deps.registry.agentDecision(context, { id: capability, effect: "none" });
        if (rule.decision !== "allowed") continue;
        const output = await deps.registry.execute(capability, selection.read.input, context, options.signal);
        options.did?.(capability);
        const material = selection.material(output);
        text = typeof material === "string" ? material : JSON.stringify(material);
      } else {
        const rule = await deps.registry.agentDecision(context, { id: "drive.file.read", effect: "none" });
        if (rule.decision !== "allowed") continue;
        text = await officeText(deps, context, file);
      }
      if (!text?.trim()) continue;
      const start = excerptStart(text, terms, limit);
      result.excerpt = text.slice(start, start + limit);
      result.truncated = text.length > limit;
      remaining -= result.excerpt.length;
    } catch (error) {
      options.signal?.throwIfAborted();
      if (!isWorkspaceError(error)) throw error;
    }
  }
  // Bound the cost of mixed scripts across files while retaining the file ids
  // and an explicit indication that the model only saw a passage.
  const passages = excerpts(
    results.map((item) => item.excerpt ?? ""),
    query,
    materialBudget / 2,
  );
  for (const [index, item] of results.entries()) {
    if (!item.excerpt || item.excerpt === passages[index]) continue;
    item.excerpt = passages[index];
    item.truncated = true;
  }
  return results;
}

/** Extracts stored turn attachments from `StoredRun.context` (zero-migration JSON storage). */
export function recordAttachments(record: Pick<StoredRun, "context">): RunAttachment[] | undefined {
  const ctx = record.context;
  if (!ctx || typeof ctx !== "object" || !("attachments" in ctx) || !Array.isArray(ctx.attachments)) return undefined;
  return ctx.attachments.length ? ctx.attachments : undefined;
}

/** What the folder of a conversation is called while nothing has been said in it, and so it has no title. */
export const UNTITLED_FOLDER = "New conversation";

/** A conversation as its uploads' folder is named after it: without a title where its first turn is still to come. */
export interface UploadConversation {
  id: string;
  title?: string;
}

/** A title as a folder's name, by the rule Drive names upload folders with (modules/drive/server/sending.ts). */
const asName = (title: string | undefined) =>
  (title ?? "")
    .replace(/(?:[^\x20-\x7e\u0080-\uffff]|[/\\])+/g, " ")
    .replace(/\s+/g, " ")
    .trim();

/**
 * The folder of the caller's Drive where files uploaded for a conversation with Copilot are kept, `Copilot/<its title>`
 * (decision 0093, point 6), found again by the conversation wherever the person moved it and
 * whatever they called it. They are the person's files: Copilot never removes them, also when the conversation goes.
 */
export async function uploadFolderOf(
  documents: AttachmentDocuments | undefined,
  context: ExecutionContext,
  conversation: UploadConversation,
): Promise<string> {
  if (!documents?.uploadFolder) {
    throw new WorkspaceError("unsupported", "Uploading files to Copilot needs Drive, which this server does not run.");
  }
  const { folder } = await documents.uploadFolder(callerOf(context), {
    app: "copilot",
    place: conversation.id,
    appName: "Copilot",
    placeName: asName(conversation.title) || UNTITLED_FOLDER,
  });
  if (conversation.title) await nameFolder(documents, context, folder, conversation.title);
  return folder;
}

/** Calls a folder made before its conversation had a title by that title, and leaves one the person named. */
async function nameFolder(documents: AttachmentDocuments, context: ExecutionContext, folder: string, title: string) {
  const name = asName(title);
  if (!name || (await documents.find?.(callerOf(context), folder))?.name !== UNTITLED_FOLDER) return;
  // A folder that cannot be renamed keeps its files all the same.
  await documents.rename?.(callerOf(context), folder, name).catch(() => undefined);
}

/** Once a first turn gave the conversation its title: the folder its attachments were uploaded to takes it. */
export async function titleUploads(
  documents: AttachmentDocuments | undefined,
  context: ExecutionContext,
  conversation: Required<UploadConversation>,
  fileIds: readonly string[],
): Promise<void> {
  if (!documents?.find || !documents.findUploadFolder) return;
  const folder = await documents.findUploadFolder(callerOf(context), { app: "copilot", place: conversation.id });
  if (!folder) return;
  for (const id of fileIds) {
    const parent = (await documents.find(callerOf(context), id))?.parentId;
    if (parent !== folder) continue;
    await nameFolder(documents, context, folder, conversation.title);
    return;
  }
}

/**
 * Validates and resolves Drive file ids attached to a Copilot turn.
 * Rejects missing/trashed files (`not_found`), folders (`invalid_input`), unreadable files (`forbidden`),
 * and protected files (`forbidden`, decision 0044 — protected files never reach models).
 */
export async function resolveTurnAttachments(
  deps: { documents?: Partial<Pick<Documents, "find" | "capabilities">> },
  context: ExecutionContext,
  fileIds: readonly string[],
): Promise<{ attachments: RunAttachment[]; fileIds: string[]; revisions: number[] }> {
  if (!Array.isArray(fileIds)) {
    throw new WorkspaceError("invalid_input", "Attachments must be an array of Drive file ids.");
  }
  if (!fileIds.length) return { attachments: [], fileIds: [], revisions: [] };
  if (fileIds.length > MAX_ATTACHMENTS) {
    throw new WorkspaceError("invalid_input", `Attach at most ${MAX_ATTACHMENTS} files per message.`);
  }
  const uniqueIds: string[] = [];
  const seen = new Set<string>();
  for (const raw of fileIds) {
    if (typeof raw !== "string" || !raw.trim()) {
      throw new WorkspaceError("invalid_input", "Each attachment must be a non-empty Drive file id.");
    }
    const id = raw.trim();
    if (seen.has(id)) {
      throw new WorkspaceError("invalid_input", "Attach each file at most once per message.");
    }
    seen.add(id);
    uniqueIds.push(id);
  }
  if (!deps.documents?.find || !deps.documents?.capabilities) {
    throw new WorkspaceError("unsupported", "Attachments need Drive, which this server does not run.");
  }

  const caller = callerOf(context);
  const attachments: RunAttachment[] = [];
  const revisions: number[] = [];
  for (const id of uniqueIds) {
    const file = await deps.documents.find(caller, id);
    if (!file || file.trashedAt !== undefined) {
      throw new WorkspaceError("not_found", `Attached file ${id} was not found or is in Trash.`);
    }
    if (isContainer(file.kind)) {
      throw new WorkspaceError(
        "invalid_input",
        `"${file.name}" is a folder and cannot be attached. Attach individual files instead.`,
      );
    }
    if (file.protected === true) {
      throw new WorkspaceError(
        "forbidden",
        `"${file.name}" is protected: its content opens only in an approved browser and cannot be attached to Copilot or sent to a model.`,
        { detail: { protected: true } },
      );
    }
    const caps = await deps.documents.capabilities(caller, id);
    if (!caps || !caps.canRead) {
      throw new WorkspaceError("forbidden", `You do not have permission to read "${file.name}".`);
    }
    if (file.kind === "upload" && !caps.canDownload) {
      throw new WorkspaceError("forbidden", "The upload cannot be copied to the assistant.");
    }
    revisions.push(contentRevision(file));
    attachments.push({
      id: file.id,
      name: file.name,
      kind: file.kind,
      ...(file.mediaType ? { mediaType: file.mediaType } : {}),
      ...(file.size !== undefined ? { size: file.size } : {}),
      state: "ok",
    });
  }
  return { attachments, fileIds: uniqueIds, revisions };
}

/**
 * Refreshes attachment availability states (`ok`, `trashed`, `deleted`, `restricted`) when reading historical turns.
 * Never fails the read if Drive lookup encounters an error.
 */
export async function enrichRunAttachments(
  documents: Partial<Pick<Documents, "find" | "entry">> | undefined,
  context: ExecutionContext,
  attachments: readonly RunAttachment[],
): Promise<RunAttachment[]> {
  if (!attachments.length || !documents?.find) return attachments.map((att) => ({ ...att }));
  const caller = callerOf(context);
  return Promise.all(
    attachments.map(async (att): Promise<RunAttachment> => {
      try {
        const file = await documents.find!(caller, att.id);
        if (file) {
          if (file.protected === true) return { ...att, name: file.name, state: "restricted" };
          return { ...att, name: file.name, state: "ok" };
        }
        if (documents.entry) {
          const entry = await documents.entry(context.workspace, att.id);
          if (!entry) return { ...att, state: "deleted" };
          if (entry.inTrash || entry.trashedAt !== undefined) return { ...att, state: "trashed" };
          return { ...att, state: "restricted" };
        }
        return { ...att, state: "deleted" };
      } catch {
        return { ...att };
      }
    }),
  );
}

async function readBlobBounded(
  blobs: Pick<BlobStorage, "read">,
  key: string,
  maxBytes: number,
): Promise<Buffer | undefined> {
  const stream = await blobs.read(key);
  const chunks: Buffer[] = [];
  let total = 0;
  for await (const chunk of stream) {
    const buf = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk as Uint8Array);
    total += buf.length;
    if (total > maxBytes) {
      stream.destroy();
      return undefined;
    }
    chunks.push(buf);
  }
  return Buffer.concat(chunks, total);
}

/**
 * Loads raster image attachments (`image/png`, `image/jpeg`, `image/webp`, `image/gif`; never `image/svg+xml`)
 * as base64 inline image parts when the active chat model accepts image input.
 */
export async function loadAttachmentImages(
  deps: {
    documents?: Partial<Pick<Documents, "bytes">>;
    blobs?: Pick<BlobStorage, "read">;
  },
  context: ExecutionContext,
  attachments: readonly RunAttachment[],
  supportsImages: boolean,
): Promise<LoadedAttachmentImages> {
  const images: InlineImagePart[] = [];
  const inlineIds = new Set<string>();
  const omittedReasons = new Map<string, string>();
  const caller = callerOf(context);

  for (const att of attachments) {
    if (att.kind !== "upload" || !isRasterImageType(att.mediaType)) continue;
    if (!supportsImages) {
      omittedReasons.set(
        att.id,
        "The active chat model does not accept image input; this image could not be viewed directly.",
      );
      continue;
    }
    if (images.length >= MAX_INLINE_IMAGES) {
      omittedReasons.set(att.id, `At most ${MAX_INLINE_IMAGES} images can be sent directly in one turn.`);
      continue;
    }
    if (att.size !== undefined && att.size > MAX_INLINE_IMAGE_BYTES) {
      omittedReasons.set(
        att.id,
        `Image exceeds the ${Math.floor(MAX_INLINE_IMAGE_BYTES / (1024 * 1024))} MB inline image limit.`,
      );
      continue;
    }
    if (!deps.documents?.bytes || !deps.blobs) {
      omittedReasons.set(att.id, "Image storage is unavailable on this server.");
      continue;
    }
    const bytesInfo = await deps.documents.bytes(caller, att.id).catch(() => undefined);
    if (!bytesInfo) {
      omittedReasons.set(att.id, "Image bytes are unavailable or export is not permitted.");
      continue;
    }
    const resolvedType = normalizeMediaType(bytesInfo.type);
    if (!resolvedType || !RASTER_IMAGE_TYPES.has(resolvedType)) {
      omittedReasons.set(att.id, `Media type ${bytesInfo.type} is not a supported raster image format.`);
      continue;
    }
    if (bytesInfo.size !== undefined && bytesInfo.size > MAX_INLINE_IMAGE_BYTES) {
      omittedReasons.set(
        att.id,
        `Image exceeds the ${Math.floor(MAX_INLINE_IMAGE_BYTES / (1024 * 1024))} MB inline image limit.`,
      );
      continue;
    }
    const buf = await readBlobBounded(deps.blobs, bytesInfo.key, MAX_INLINE_IMAGE_BYTES).catch(() => undefined);
    if (!buf) {
      omittedReasons.set(
        att.id,
        `Image exceeds the ${Math.floor(MAX_INLINE_IMAGE_BYTES / (1024 * 1024))} MB inline image limit or could not be read.`,
      );
      continue;
    }
    images.push({ type: "image", data: buf.toString("base64"), mimeType: resolvedType });
    inlineIds.add(att.id);
  }

  return { images, inlineIds, omittedReasons };
}
