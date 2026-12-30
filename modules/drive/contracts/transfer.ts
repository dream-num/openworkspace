/*
 * How a program that keeps files on a computer brings a new version there with as few bytes as it can (DT6;
 * apps/desktop/DESIGN.md): the blocks of a version, and the computers nearby that have it already. The desktop client,
 * `apps/desktop/sync`, is the other half of both, in Rust; `transfer.example.json` holds the two together.
 */

/** The size of a block: what the client compares an upload with, and what Dropbox takes. */
export const FILE_BLOCK = 4 * 1024 * 1024;
/** So many digits of a block's SHA-256 name it. The whole file is compared by all 64 of its own in any case. */
export const FILE_BLOCK_DIGITS = 32;
/** A file with less than two blocks is taken whole: it has none to leave out. */
export const LEAST_WITH_BLOCKS = 2 * FILE_BLOCK;

/** What `drive.file.blocks` answers: one version of an uploaded file, and its blocks. */
export interface FileBlocks {
  id: string;
  /** The version these are the blocks of, as `contentRevision` counts it. */
  revision: number;
  size: number;
  /** The SHA-256 of the whole. */
  sha256: string;
  /** The size of every block but the last. */
  block: number;
  /** The first 32 digits of each block's SHA-256, in their order. Empty for a file with less than two blocks. */
  hashes: string[];
}

/*
 * Computers nearby. A computer that gives says where it is with `drive.nearby.offer` and gets a secret that the
 * server and it alone know. One that wants a file asks `drive.nearby.ask`, and gets for each computer that may have it
 * a ticket, sealed for that one, and a key. No other word goes to the server: the giver opens the ticket with its
 * secret, and derives the same key from it.
 *
 * With `mac` for HMAC-SHA-256, `seal` for AES-256-GCM with `NEARBY` as the additional data and the tag at the end, and
 * every number big-endian:
 *
 *   ticket = nonce (12) | seal(mac(secret, "ows-nearby-1 ticket"), nonce, body)
 *   body   = 1 (1) | expires (8) | revision (8) | size (8) | sha256 (32) | the file's id
 *   key    = mac(secret, "ows-nearby-1 exchange" | nonce)
 *
 * Between the two computers, over TCP:
 *
 *   asker: "OWN1" | length of the ticket (2) | ticket, and then frames sealed with mac(key, "ask")
 *   giver: frames sealed with mac(key, "give")
 *   frame: length (4) | seal(…, 0 (4) | number of the frame (8), content)
 *
 * The asker's frames hold a range, first byte (8) and end (8). The giver answers each with frames that begin with 1 and
 * go on with bytes until the range is full, or with one that is 0 alone: it does not have these bytes, and ends. It
 * says nothing at all where it cannot open the ticket, has seen it before, or it has run out.
 */

/** The protocol's name, which is part of every key. */
export const NEARBY = "ows-nearby-1";
/** How long a ticket holds, from its making to the last range that is asked for with it. */
export const NEARBY_TICKET_MS = 60 * 1000;
/** A smaller file is there as soon as it was asked for. */
export const LEAST_NEARBY = 1024 * 1024;
/** Of so many computers a ticket is given at once. */
export const NEARBY_COMPUTERS = 3;

export interface NearbyOffer {
  /** Known to the server and to this computer alone, as base64url. Another one with every offer. */
  secret: string;
  /** The server's time, by which tickets run out. */
  now: number;
  /** Until when others are told of this computer. */
  expiresAt: number;
  /** When it is to offer itself again, in milliseconds from now. */
  againAfter: number;
}

export interface NearbyComputer {
  /** Its private IPv4 address and port. */
  address: string;
  /** For that computer alone, as base64url. */
  ticket: string;
  /** For this one exchange with it, as base64url. */
  key: string;
}

export interface NearbyAnswer {
  revision: number;
  size: number;
  sha256: string;
  expiresAt: number;
  /** Who may have it. Empty where nobody near does, or the file does not go this way. */
  computers: NearbyComputer[];
}
