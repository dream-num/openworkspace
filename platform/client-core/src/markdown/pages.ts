/** The server can return a byte range. Local attachments are already Blobs. */
export interface TextSource {
  size: number;
  read(start: number, end: number, signal: AbortSignal): Promise<Blob>;
}

export const READ_SIZE = 64 * 1024;
interface AttachmentPart {
  size?: number;
  offset?: number;
  content: string;
}

/** Reuse the discovery read and retain no later ranges. Reject whole-file replies from incompatible servers. */
export function attachmentText(
  first: AttachmentPart,
  fetchPart: (offset: number, length: number, signal: AbortSignal) => Promise<AttachmentPart>,
): TextSource {
  const { size } = first;
  if (size === undefined || !Number.isSafeInteger(size) || size < 0) throw new Error("Invalid attachment size.");
  function decode(part: AttachmentPart, start: number, length: number) {
    if (part.offset !== start || part.size !== size || part.content.length !== Math.ceil(length / 3) * 4)
      throw new Error("Unexpected attachment range.");
    const binary = atob(part.content);
    if (binary.length !== length) throw new Error("Incomplete attachment range.");
    // Avoid materializing an intermediate array of single-character strings for every range.
    const bytes = new Uint8Array(length);
    for (let i = 0; i < length; i++) bytes[i] = binary.charCodeAt(i);
    return new Blob([bytes]);
  }
  const head = decode(first, 0, Math.min(size, READ_SIZE));
  return {
    size,
    async read(start, end, signal) {
      if (end <= head.size) return head.slice(start, end);
      return decode(await fetchPart(start, end - start, signal), start, end - start);
    },
  };
}

const BLOCK_LIMIT = 32768;
const target = 4096;
export interface Cursor {
  byte: number;
  fence?: { symbol: string; width: number };
  literal: boolean;
  continuation: boolean;
}

export const beginning: Cursor = { byte: 0, literal: false, continuation: false };

export interface Block {
  text: string;
  literal: boolean;
}

/** Index one window only. Keep the last unfinished paragraph for the next read.
 * Offsets refer to the original bytes, even when decoding replaces malformed UTF-8. */
export function split(bytes: Uint8Array, markdown: boolean, cursor: Cursor, last: boolean) {
  const blocks: Block[] = [];
  const decode = new TextDecoder("utf-8", { ignoreBOM: true });
  let { fence, literal, continuation } = cursor;
  let start = 0;
  let lines = 0;
  let next = cursor;
  function finish(end: number) {
    let text = decode.decode(bytes.subarray(start, end));
    if (!start && !cursor.byte) text = text.replace(/^\uFEFF/, "");
    blocks.push({ text, literal: !markdown || literal });
    next = { byte: cursor.byte + end, fence, literal, continuation };
    start = end;
    lines = 0;
  }
  for (let at = 0; at < bytes.length;) {
    const newline = bytes.indexOf(10, at);
    let end = newline < 0 ? bytes.length : newline + 1;
    // A giant line must not become one enormous layout, or split a character or CRLF.
    const long = end - at > BLOCK_LIMIT;
    if (long) {
      end = at + (markdown ? BLOCK_LIMIT : target);
      const cut = end;
      while (cut - end < 3 && (bytes[end] & 0xc0) === 0x80) end--;
      if (bytes[end - 1] === 13) end--;
    } else if (!last && newline < 0) break;
    const line = markdown ? decode.decode(bytes.subarray(at, end)).trimEnd() : "";
    const marker = !continuation && /^ {0,3}(\x60{3,}|~{3,}|[$]{2,})/.exec(line)?.[1];
    const item = !fence && !continuation && (marker || /^(?:#{1,6}|[-+*]|\d{1,9}[.)])[ \t]/.test(line));
    if (at > start && (long || (item && (at - start >= target || lines >= 48)))) {
      if (long && fence) literal = true;
      finish(at);
    }
    if (marker) {
      if (fence) {
        if (marker[0] === fence.symbol && marker.length >= fence.width && line.trimStart() === marker)
          fence = undefined;
      } else if (!marker.startsWith("$") || !line.slice(line.indexOf(marker) + marker.length).includes("$")) {
        fence = { symbol: marker[0], width: marker.length };
      }
    }
    continuation = long;
    lines++;
    const boundary = !long && !fence && (!line || marker);
    if (long || end - start >= BLOCK_LIMIT || lines >= 512) literal = true;
    if (
      long ||
      end - start >= BLOCK_LIMIT ||
      lines >= 512 ||
      (boundary && (literal || end - start >= target || lines >= 48))
    ) {
      finish(end);
      if (boundary) next.literal = literal = false;
    }
    at = end;
  }
  if (last && start < bytes.length) finish(bytes.length);
  return { blocks, next };
}

/** Keep only the byte cursor of cold windows. Backward scrolling re-reads the same revision. */
export function textReader(source: Blob | TextSource, markdown: boolean) {
  const windows = [{ cursor: beginning, first: 0 }];
  const cache = new Map<number, Block[]>();
  let tail: Uint8Array | undefined;
  let count = 0;
  let done = source.size === 0;
  let characters = 0;
  const offsets: number[] = [];
  function windowOf(row: number) {
    let lo = 0,
      hi = windows.length;
    while (lo + 1 < hi) {
      const mid = (lo + hi) >>> 1;
      if (windows[mid].first <= row) lo = mid;
      else hi = mid;
    }
    return lo;
  }
  return {
    windowOf,
    get count() {
      return count;
    },
    get done() {
      return done;
    },
    get characters() {
      return characters;
    },
    offset(row: number) {
      return offsets[row];
    },
    block(row: number) {
      const index = windowOf(row);
      return cache.get(index)?.[row - windows[index].first];
    },
    async load(row: number, signal: AbortSignal, visible?: { start: number; end: number }) {
      signal.throwIfAborted();
      const index = windowOf(row);
      const { cursor, first } = windows[index];
      const end = Math.min(source.size, cursor.byte + READ_SIZE);
      // Only the growing end owns the unfinished paragraph. A cold read must not consume it.
      const prefix = first === count ? tail : undefined;
      const start = cursor.byte + (prefix?.length ?? 0);
      const blob = source instanceof Blob ? source.slice(start, end) : await source.read(start, end, signal);
      const incoming = new Uint8Array(await blob.arrayBuffer());
      signal.throwIfAborted();
      if (incoming.length !== end - start) throw new Error("Incomplete preview range");
      let bytes = incoming;
      if (prefix) {
        bytes = new Uint8Array(end - cursor.byte);
        bytes.set(prefix);
        bytes.set(incoming, prefix.length);
      }
      const { blocks, next } = split(bytes, markdown, cursor, end === source.size);
      if (next.byte <= cursor.byte) throw new Error("Empty preview range");
      if (first === count) {
        tail = !(source instanceof Blob) && next.byte < end ? bytes.slice(next.byte - cursor.byte) : undefined;
        for (const block of blocks) {
          offsets.push(characters);
          characters += block.text.length;
        }
        count += blocks.length;
        done = next.byte === source.size;
        if (!done) windows.push({ cursor: next, first: count });
      }
      cache.set(index, blocks);
      // A viewport full of short blocks may span several windows. Do not evict a visible row.
      for (const [key, entries] of cache) {
        const from = windows[key].first;
        if (visible && from < visible.end && from + entries.length > visible.start) continue;
        if (Math.abs(key - index) > 1) cache.delete(key);
      }
    },
  };
}

// Browsers cap element height. Compress only distant gaps so one wheel pixel still
// moves one pixel of visible text, even in logs with millions of short lines.
export function scrollFrame(first: number, last: number, total: number) {
  const before = Math.min(first, 4_000_000);
  const after = Math.min(total - last, 4_000_000);
  const origin = first - before;
  function logical(y: number, height: number) {
    if (y < before && before) return (Math.max(0, y) * first) / before;
    const tail = y + origin - last;
    if (tail > 0 && after > height) {
      const ratio = Math.min(1, tail / (after - height));
      return last + ratio * (total - last - height);
    }
    return y + origin;
  }
  return { before, after, origin, logical };
}
