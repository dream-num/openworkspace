import { createCipheriv, createHmac, randomBytes, randomInt } from "node:crypto";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { contentRevision } from "@open-workspace/core/files";
import type { WorkspaceRole } from "@open-workspace/core/organization";
import { LEAST_NEARBY, NEARBY, NEARBY_COMPUTERS, NEARBY_TICKET_MS } from "@open-workspace/drive-contracts/transfer";
import type { NearbyAnswer, NearbyComputer, NearbyOffer } from "@open-workspace/drive-contracts/transfer";
import type { Presence } from "@open-workspace/server-core/bus";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Caller } from "@open-workspace/server-core/documents";
import type { Memberships } from "@open-workspace/server-core/memberships";
import { networkOf, principalTransport } from "@open-workspace/server-core/transport";
import type { WithTransport } from "@open-workspace/server-core/transport";
import type { FilesAccess } from "./access.ts";
import { sameRevision } from "./blocks.ts";
import type { Taken } from "./blocks.ts";
import { directUpload } from "./uploads.ts";

/*
 * Taking a file from a computer nearby (DT6): colleagues in one office have the same files on their computers, and
 * the way between two of them is faster than the one to the server and costs it nothing. The server stays the judge
 * of every file: it gives a ticket for one version of one file, for a minute and for one other computer, to whoever may
 * download that file now, and only for computers of people who may read it as well. contracts/transfer.ts has what a
 * ticket is made of and what the two computers say to each other. Nothing of a file passes through here.
 *
 * Who is there is no fact of the workspace: it is kept as presence on the bus, runs out by itself, and is lost with it
 * without anybody missing more than the shorter way.
 */

/**
 * Others are told of a computer for this long after it offered itself, and it does so again well before. Each offer is
 * a record in the audit log, so there are about ten in a working day and not a hundred. A computer that went without a word costs
 * whoever asks it less than half a second.
 */
export const NEARBY_PRESENT = 60 * 60 * 1000;
const AGAIN_AFTER = 45 * 60 * 1000;
/** One person's computers in one network, so that nobody fills the list with ones that are not there. */
const MOST_OF_ONE = 8;
/** Of so many people it is asked for one file whether they may read it. */
const MOST_ASKED = 12;

/** What is kept of a computer that is there. */
interface There {
  user: string;
  role?: WorkspaceRole;
  address: string;
  network: string;
  secret: string;
}

const mac = (key: Uint8Array, ...parts: (string | Uint8Array)[]) => {
  const made = createHmac("sha256", key);
  for (const part of parts) made.update(part);
  return made.digest();
};

/** A ticket for the computer that has `secret`, and the key of the one exchange it is for. */
export function ticketFor(
  secret: Uint8Array,
  given: { file: string; revision: number; size: number; sha256: string; expiresAt: number },
  nonce: Uint8Array = randomBytes(12),
) {
  const head = Buffer.alloc(25);
  head.writeUInt8(1, 0);
  head.writeBigUInt64BE(BigInt(given.expiresAt), 1);
  head.writeBigUInt64BE(BigInt(given.revision), 9);
  head.writeBigUInt64BE(BigInt(given.size), 17);
  const cipher = createCipheriv("aes-256-gcm", mac(secret, `${NEARBY} ticket`), nonce);
  cipher.setAAD(Buffer.from(NEARBY));
  const sealed = [
    cipher.update(head),
    cipher.update(Buffer.from(given.sha256, "hex")),
    cipher.update(given.file, "utf8"),
    cipher.final(),
  ];
  return {
    ticket: Buffer.concat([nonce, ...sealed, cipher.getAuthTag()]),
    key: mac(secret, `${NEARBY} exchange`, nonce),
  };
}

/** The four numbers of an address that is only of a network of one's own (RFC 1918), and nothing else. */
export function privateAddress(address: string): number[] | undefined {
  const numbers = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(address)?.slice(1).map(Number);
  if (!numbers || numbers.some((number) => number > 255) || numbers.join(".") !== address) return undefined;
  const [a, b] = numbers;
  return a === 10 || (a === 172 && b >= 16 && b < 32) || (a === 192 && b === 168) ? numbers : undefined;
}

export interface NearbyOptions {
  presence: Presence;
  access: Pick<FilesAccess, "check" | "isProtected">;
  memberships?: Pick<Memberships, "roles">;
  /** Whether the caller's organization lets files go this way. */
  allowed(caller: Caller): Promise<boolean>;
  /** Why not, in the caller's language. */
  refusal(caller: Caller): Promise<string>;
  version(caller: Caller, id: string): Promise<Taken>;
  taken(caller: Caller, id: string, revision: number): Promise<void>;
  now?: () => number;
}

export function nearbyOf(options: NearbyOptions) {
  const { presence, access, memberships, now = Date.now } = options;

  /** Computers that have half of the address in common are looked for together: an office is seldom larger. */
  const group = (caller: Caller, address: number[]) => `drive.nearby.${caller.workspace}.${address[0]}.${address[1]}`;
  const member = (caller: Caller, computer: string) => `${caller.user}/${computer}`;
  /**
   * The address a computer names is only its word. Two are told of each other where this server also sees them in one
   * network: otherwise a member could draw connections to any private address, and read those of people elsewhere.
   */
  const network = (caller: Caller) =>
    networkOf((caller.context as WithTransport | undefined)?.[principalTransport]?.from);

  function place(address: string, withPort: boolean) {
    const [host, port, ...rest] = address.split(":");
    const numbers = privateAddress(host);
    const fits = withPort
      ? /^\d{4,5}$/.test(port ?? "") && Number(port) >= 1024 && Number(port) <= 65535
      : port === undefined;
    if (!numbers || !fits || rest.length)
      throw new WorkspaceError("invalid_input", "A computer nearby has a private IPv4 address.");
    return numbers;
  }
  /** Only a person's own client: a program with their permission has no synced folder, and a copy it takes is recorded otherwise. */
  async function admit(caller: Caller) {
    if (!directUpload(caller))
      throw new WorkspaceError(
        "forbidden",
        "Only the desktop client of a person who is signed in takes files from computers nearby.",
      );
    if (!(await options.allowed(caller))) throw new WorkspaceError("not_enabled", await options.refusal(caller));
  }
  const present = async (caller: Caller, address: number[]) =>
    (await presence.list(group(caller, address))).map((entry) => ({
      member: entry.member,
      ...(JSON.parse(entry.value) as There),
    }));

  return {
    /** Whether the person can turn it on at all, asked before they are offered to. Nothing begins by it. */
    async get(caller: Caller) {
      return { allowed: directUpload(caller) && (await options.allowed(caller)) };
    },

    /** Says that a computer is there, and answers the secret by which it knows the tickets that are made for it. */
    async offer(caller: Caller, input: { computer: string; address: string }): Promise<NearbyOffer> {
      await admit(caller);
      const at = place(input.address, true);
      const mine = (await present(caller, at)).filter(
        (entry) => entry.user === caller.user && entry.member !== member(caller, input.computer),
      );
      if (mine.length >= MOST_OF_ONE)
        throw new WorkspaceError("rate_limited", "Too many of your computers are here already.", {
          retryable: true,
          retryAfter: AGAIN_AFTER / 1000,
        });
      const secret = randomBytes(32).toString("base64url");
      const there: There = {
        user: caller.user,
        ...(caller.context?.role ? { role: caller.context.role } : {}),
        address: input.address,
        network: network(caller),
        secret,
      };
      await presence.put(group(caller, at), member(caller, input.computer), JSON.stringify(there), NEARBY_PRESENT);
      return { secret, now: now(), expiresAt: now() + NEARBY_PRESENT, againAfter: AGAIN_AFTER };
    },

    /** A computer that goes, or whose person turned it off. Never refused: leaving asks for no permission. */
    async leave(caller: Caller, input: { computer: string; address: string }) {
      await presence.remove(group(caller, place(input.address, true)), member(caller, input.computer));
      return { left: true };
    },

    async ask(
      caller: Caller,
      input: { id: string; revision: number; computer: string; address: string },
    ): Promise<NearbyAnswer> {
      await admit(caller);
      const at = place(input.address, false);
      const { file, size, sha256 } = await options.version(caller, input.id);
      sameRevision(file, input.revision);
      const revision = contentRevision(file);
      const answer: NearbyAnswer = {
        revision,
        size,
        sha256: sha256 ?? "",
        expiresAt: now() + NEARBY_TICKET_MS,
        computers: [],
      };
      // What no computer may keep, as CONTENT_MAY_KEEP says it, goes from none to another either.
      if (!sha256 || size < LEAST_NEARBY || (await access.isProtected(caller.workspace, file.id))) return answer;

      const nearness = (address: string) => (privateAddress(address.split(":")[0])?.[2] === at[2] ? 0 : 1);
      const seen = network(caller);
      const others = (await present(caller, at))
        .filter((entry) => entry.network === seen && entry.member !== member(caller, input.computer))
        .map((entry) => ({
          ...entry,
          rank: [entry.user === caller.user ? 0 : 1, nearness(entry.address), randomInt(1 << 30)],
        }))
        .sort(
          (one, other) => one.rank[0] - other.rank[0] || one.rank[1] - other.rank[1] || one.rank[2] - other.rank[2],
        );
      // Whoever left the organization is told of nothing, however lately they said that they are here.
      const asked = new Map<string, boolean>();
      const roles = await memberships?.roles?.(caller.workspace, [...new Set(others.map((entry) => entry.user))]);
      const mayRead = async ({ user, role }: There) => {
        if (user === caller.user) return true;
        if (roles && !roles.has(user)) return false;
        const context: ExecutionContext = {
          workspace: caller.workspace,
          actor: { id: user, name: user, kind: "person" },
          scopes: ["read"],
          channel: "page",
          requestId: caller.context?.requestId ?? "",
          ...((roles?.get(user) ?? role) ? { role: roles?.get(user) ?? role } : {}),
        };
        return access.check({ workspace: caller.workspace, user, context }, file.id, "read").then(
          () => true,
          () => false,
        );
      };
      const used = new Set<string>();
      for (const other of others) {
        if (answer.computers.length >= NEARBY_COMPUTERS || asked.size >= MOST_ASKED) break;
        // One of each colleague's computers, and all of one's own.
        if (other.user !== caller.user && used.has(other.user)) continue;
        if (!asked.has(other.user)) asked.set(other.user, await mayRead(other));
        if (!asked.get(other.user)) continue;
        used.add(other.user);
        const { ticket, key } = ticketFor(Buffer.from(other.secret, "base64url"), {
          file: file.id,
          revision,
          size,
          sha256,
          expiresAt: answer.expiresAt,
        });
        answer.computers.push({
          address: other.address,
          ticket: ticket.toString("base64url"),
          key: key.toString("base64url"),
        } satisfies NearbyComputer);
      }
      // A ticket is a copy that leaves, as the bytes would be from here.
      if (answer.computers.length) await options.taken(caller, file.id, revision);
      return answer;
    },
  };
}
export type Nearby = ReturnType<typeof nearbyOf>;

const computer = {
  type: "string",
  pattern: "^[A-Za-z0-9_-]{8,64}$",
  description: "What the client calls this computer. It made it up when it was installed.",
} as const;
const place = (description: string) => ({ type: "string", minLength: 7, maxLength: 21, description }) as const;

export function nearbyCapabilities(nearby: Nearby): Capability[] {
  const onlyThere =
    "It is one half of what two desktop clients in one network say to each other: whoever has no synced folder and no address there can do nothing with the answer. drive.file.read and a file's content give the same bytes.";
  const base = {
    version: 1,
    module: "drive",
    execution: "inline",
    openWorld: false,
    channels: ["http"],
    leftOut: { mcp: onlyThere, cli: onlyThere, automation: onlyThere },
  } as const;
  const command = { ...base, kind: "command", effect: "write", requires: { scopes: ["write"] } } as const;
  const get: CapabilityDefinition = {
    ...base,
    kind: "query",
    effect: "none",
    requires: { scopes: ["read"] },
    id: "drive.nearby.get",
    idempotent: true,
    acts: [{ act: "read", resource: "drive.file" }],
    description:
      "Answers whether the caller's organization lets the desktop client take files from computers nearby (files.nearbyComputers), so that the client offers the switch for it only where it does something.",
    input: { type: "object", additionalProperties: false, properties: {} },
    output: { type: "object", required: ["allowed"], properties: { allowed: { type: "boolean" } } },
  };
  const offer: CapabilityDefinition = {
    ...command,
    id: "drive.nearby.offer",
    idempotent: false,
    oneTimeResult: true,
    acts: [{ act: "read", resource: "drive.file" }],
    description:
      "Says that this computer is in a network where others of the organization may take files from it that they may download anyway, and answers the secret by which it knows their tickets. It holds for an hour, and the client says it again before. Refused with not_enabled where the organization turned it off.",
    input: {
      type: "object",
      additionalProperties: false,
      required: ["computer", "address"],
      properties: {
        computer,
        address: place("Its private IPv4 address and the port it listens at, as 192.168.1.20:50123."),
      },
    },
    output: {
      type: "object",
      required: ["secret", "now", "expiresAt", "againAfter"],
      properties: {
        secret: { type: "string", description: "For this computer alone, as base64url. Another one with every call." },
        now: { type: "number", description: "The server's time in milliseconds since 1970, by which tickets run out." },
        expiresAt: { type: "number", description: "Until when others are told of it." },
        againAfter: { type: "number", description: "When to say it again, in milliseconds from now." },
      },
    },
  };
  const leave: CapabilityDefinition = {
    ...command,
    id: "drive.nearby.leave",
    idempotent: true,
    acts: [{ act: "read", resource: "drive.file" }],
    description:
      "Says that this computer gives no files to others any more: it pauses, goes to another network, or its person turned it off.",
    input: {
      type: "object",
      additionalProperties: false,
      required: ["computer", "address"],
      properties: { computer, address: place("The address it was offered with.") },
    },
    output: { type: "object", required: ["left"], properties: { left: { type: "boolean" } } },
  };
  const ask: CapabilityDefinition = {
    ...base,
    kind: "query",
    effect: "none",
    requires: { scopes: ["read"] },
    id: "drive.nearby.ask",
    idempotent: true,
    acts: [{ act: "read", resource: "drive.file", target: "id", reaches: ["outside"] }],
    description:
      "Answers up to three computers in the caller's network, as the server sees it too, that may have this version of an uploaded file, each with a ticket that it alone can open and a key for the one exchange with it. Only for a file the caller may download now, and only computers of people who may read it. A ticket holds for a minute. The answer has the size and SHA-256 of the file, by which whatever comes is checked. Recorded as a download.",
    input: {
      type: "object",
      additionalProperties: false,
      required: ["id", "revision", "computer", "address"],
      properties: {
        id: { type: "string", minLength: 1, description: "The file's id." },
        revision: {
          type: "integer",
          minimum: 0,
          description:
            "The version that is wanted. Refused with precondition_failed where the file has another one by now.",
        },
        computer,
        address: place("The caller's own private IPv4 address, without a port."),
      },
    },
    output: {
      type: "object",
      required: ["revision", "size", "sha256", "expiresAt", "computers"],
      properties: {
        revision: { type: "integer" },
        size: { type: "integer" },
        sha256: { type: "string" },
        expiresAt: { type: "number", description: "When the tickets run out." },
        computers: {
          type: "array",
          items: {
            type: "object",
            required: ["address", "ticket", "key"],
            properties: {
              address: { type: "string" },
              ticket: { type: "string", description: "For that computer, as base64url." },
              key: { type: "string", description: "For the exchange with it, as base64url." },
            },
          },
        },
      },
    },
  };
  const ready = () => ({ state: "ready" as const });
  return [
    { definition: get, availability: ready, run: (_input, context) => nearby.get(callerOf(context)) },
    {
      definition: offer,
      availability: ready,
      run: (input, context) => nearby.offer(callerOf(context), input as { computer: string; address: string }),
    },
    {
      definition: leave,
      availability: ready,
      run: (input, context) => nearby.leave(callerOf(context), input as { computer: string; address: string }),
    },
    {
      definition: ask,
      availability: ready,
      run: (input, context) =>
        nearby.ask(callerOf(context), input as { id: string; revision: number; computer: string; address: string }),
    },
  ];
}
