import { createHash } from "node:crypto";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import type { WorkspaceFile } from "@open-workspace/core/files";
import { contentRevision } from "@open-workspace/core/files";
import { FILE_BLOCK, FILE_BLOCK_DIGITS, LEAST_WITH_BLOCKS } from "@open-workspace/drive-contracts/transfer";
import type { FileBlocks } from "@open-workspace/drive-contracts/transfer";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Caller } from "@open-workspace/server-core/documents";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import { sumsOf } from "./blobs.ts";

/*
 * The blocks of a version of an uploaded file (DT6): with them a computer that has an older version takes only what is
 * new, and checks each block it gets, wherever from.
 *
 * Bytes are read through for them once. What came of it is kept beside the bytes, under their key and `.sums`, so it
 * is of exactly these bytes, needs no row in the database, and goes when they go. It is made when somebody asks for
 * the first time: most files never change, and are never asked about. Whoever asks meanwhile waits for the same
 * reading, only so many are read at once, and nobody waits long: a program that hears `unavailable` takes the whole
 * file, as from a workspace that knows no blocks, and finds them made the next time.
 */

type Sums = Pick<FileBlocks, "size" | "sha256" | "block" | "hashes">;

/** So many files are read at once, so many wait for it, and so long does somebody who asked. */
const AT_ONCE = 2;
const IN_LINE = 32;
const PATIENCE = 15_000;
/** 16 GB: what is larger is taken whole. */
const MOST_BLOCKS = 4096;

const later = (message: string) =>
  new WorkspaceError("unavailable", message, { retryable: true, retryAfter: 5, detail: { reason: "blocks" } });

/** The hashes of bytes as they go by: of the whole, and of each block. */
export async function sumUp(bytes: AsyncIterable<Uint8Array>, block = FILE_BLOCK): Promise<Sums> {
  const whole = createHash("sha256");
  const hashes: string[] = [];
  let size = 0;
  let one = createHash("sha256");
  const end = () => {
    hashes.push(one.digest("hex").slice(0, FILE_BLOCK_DIGITS));
    one = createHash("sha256");
  };
  for await (const chunk of bytes) {
    whole.update(chunk);
    for (let at = 0; at < chunk.length;) {
      const part = chunk.subarray(at, at + block - (size % block));
      one.update(part);
      size += part.length;
      at += part.length;
      if (size % block === 0) end();
    }
  }
  if (size % block) end();
  return { size, sha256: whole.digest("hex"), block, hashes };
}

function sumsIn(text: string, size: number): Sums | undefined {
  try {
    const { sha256, block, hashes, ...rest } = JSON.parse(text) as Sums;
    const fits =
      rest.size === size &&
      block === FILE_BLOCK &&
      typeof sha256 === "string" &&
      Array.isArray(hashes) &&
      hashes.length === Math.ceil(size / block);
    return fits ? { size, sha256, block, hashes } : undefined;
  } catch {
    return undefined;
  }
}

export function blockSums(options: {
  blobs: BlobStorage;
  warn?: (error: unknown) => void;
  patience?: number;
  atOnce?: number;
}) {
  const { blobs, warn = () => undefined, patience = PATIENCE, atOnce = AT_ONCE } = options;
  const making = new Map<string, Promise<Sums>>();
  const line: (() => void)[] = [];
  let reading = 0;

  async function kept(key: string, size: number) {
    const chunks: Uint8Array[] = [];
    try {
      for await (const chunk of await blobs.read(sumsOf(key))) chunks.push(chunk as Uint8Array);
    } catch (error) {
      if (isWorkspaceError(error) && error.code === "not_found") return undefined;
      throw error;
    }
    return sumsIn(Buffer.concat(chunks).toString("utf8"), size);
  }
  async function make(key: string): Promise<Sums> {
    if (reading < atOnce) reading += 1;
    else if (line.length < IN_LINE) await new Promise<void>((go) => line.push(go));
    else throw later("Too many files are being read for their blocks. Take the file whole, or ask again later.");
    try {
      const sums = await sumUp(await blobs.read(key));
      try {
        const place = await blobs.begin(sumsOf(key));
        await place.write([Buffer.from(JSON.stringify(sums))], { final: true });
        await place.commit();
      } catch (error) {
        // Another process was first, or the store takes nothing now: these are right all the same.
        if (!isWorkspaceError(error) || error.code !== "conflict") warn(error);
      }
      return sums;
    } finally {
      // The place goes to the next in line.
      const next = line.shift();
      if (next) next();
      else reading -= 1;
    }
  }

  return {
    /** The blocks of the bytes under a key, which are `size` long and never change. */
    async of(key: string, size: number): Promise<Sums> {
      if (size > MOST_BLOCKS * FILE_BLOCK)
        throw later("The file is too large to be compared by its blocks. Take it whole.");
      let made = making.get(key);
      if (!made) {
        made = kept(key, size)
          .then((found) => found ?? make(key))
          .finally(() => making.delete(key));
        // Whoever waited may have gone by the time it fails.
        made.catch(() => undefined);
        making.set(key, made);
      }
      let timer: NodeJS.Timeout | undefined;
      const long = new Promise<never>((_, refuse) => {
        timer = setTimeout(
          () => refuse(later("The blocks of the file are still being made. Take it whole, or ask again later.")),
          patience,
        );
      });
      try {
        return await Promise.race([made, long]);
      } finally {
        clearTimeout(timer);
      }
    },
  };
}
export type BlockSums = ReturnType<typeof blockSums>;

/** One version of an uploaded file with its bytes, which the caller may take now. */
export interface Taken {
  file: WorkspaceFile;
  key: string;
  size: number;
  sha256?: string;
}

/** Refuses where the file is at another version than the one the caller knows. */
export function sameRevision(file: WorkspaceFile, revision: number | undefined) {
  if (revision === undefined || contentRevision(file) === revision) return;
  throw new WorkspaceError("precondition_failed", "The file has another version by now. Read it again first.", {
    detail: { reason: "revision", revision: contentRevision(file) },
  });
}

export function blockCapability(options: {
  sums: BlockSums;
  blobs: BlobStorage;
  /** The version the file has now, for a caller who may download it. */
  version(caller: Caller, id: string): Promise<Taken>;
  /** Whether a computer may keep what the file holds: nothing of a protected one, as `CONTENT_MAY_KEEP` says it. */
  mayKeep(caller: Caller, id: string): Promise<boolean>;
  /** Records that a copy left. */
  taken(caller: Caller, id: string, revision: number): Promise<void>;
}): Capability<{ id: string; revision?: number }> {
  const definition: CapabilityDefinition = {
    id: "drive.file.blocks",
    version: 1,
    module: "drive",
    kind: "query",
    effect: "none",
    idempotent: true,
    execution: "inline",
    openWorld: false,
    channels: ["http", "mcp", "cli"],
    leftOut: { automation: "A flow keeps no older version of a file on a computer to compare with." },
    requires: { scopes: ["read"] },
    acts: [{ act: "read", resource: "drive.file", target: "id", reaches: ["outside"] }],
    description:
      "Says which blocks the bytes of an uploaded file are made of: the size and SHA-256 of the whole, and the first 32 hexadecimal digits of the SHA-256 of each block of 4 MB. A program that has an older version compares its own blocks with these and downloads only the others, each with a Range request on the file's content, and checks what it put together by the SHA-256 of the whole. Name the revision the blocks are wanted of: where the file has another one by now, it is refused with precondition_failed. A file under 8 MB has no blocks. A large file is read once for this, and until that is done the answer may be unavailable: take the file whole then. Refused for a protected file, of which no computer keeps a copy.",
    input: {
      type: "object",
      additionalProperties: false,
      required: ["id"],
      properties: {
        id: { type: "string", minLength: 1, description: "The file's id, as drive.file.list gives it." },
        revision: {
          type: "integer",
          minimum: 0,
          description:
            "The revision of the content, as X-Content-Revision and drive.file.versions say it. The newest when left out.",
        },
      },
    },
    output: {
      type: "object",
      required: ["id", "revision", "size", "sha256", "block", "hashes"],
      properties: {
        id: { type: "string" },
        revision: { type: "integer", description: "The version these are the blocks of." },
        size: { type: "integer", description: "The size of the whole, in bytes." },
        sha256: { type: "string", description: "The SHA-256 of the whole, as 64 hexadecimal digits." },
        block: { type: "integer", description: "The size of every block but the last, in bytes." },
        hashes: {
          type: "array",
          items: { type: "string" },
          description: "The first 32 hexadecimal digits of each block's SHA-256, in their order.",
        },
      },
    },
  };
  return {
    definition,
    availability: () => ({ state: "ready" }),
    async run(input, context): Promise<FileBlocks> {
      const caller = callerOf(context);
      const { file, key, size, sha256 } = await options.version(caller, input.id);
      // A browser that was approved for it may open the file, and has no use for this: it is for copies that stay.
      if (!(await options.mayKeep(caller, file.id)))
        throw new WorkspaceError("forbidden", "The file is protected, and no computer keeps a copy of it.");
      sameRevision(file, input.revision);
      const revision = contentRevision(file);
      const whole = size < LEAST_WITH_BLOCKS;
      const sums =
        whole && sha256
          ? { size, sha256, block: FILE_BLOCK, hashes: [] }
          : whole
            ? { ...(await sumUp(await options.blobs.read(key))), hashes: [] }
            : await options.sums.of(key, size);
      if (sha256 && sums.sha256 !== sha256)
        throw new WorkspaceError("internal", "The bytes of the file are not the ones it was saved with.");
      // Whoever knows the blocks takes the ones it lacks next, which may begin anywhere: this is the one record of it.
      await options.taken(caller, file.id, revision);
      return { id: file.id, revision, ...sums };
    },
  };
}
