import { API } from "./api.ts";
import type { User } from "./api.ts";
import type { CapabilityDefinition } from "./capability.ts";
import type { EventDefinition } from "./event.ts";
import type { WorkspaceSummary } from "./organization.ts";
import { SESSION_RESOURCE } from "./session-control.ts";

/*
 * What the desktop client, the page and the server say to each other before the desktop is signed in (DT1, decision
 * 0139): what an address answers, and the hand-over of a session by a one-time code. Once it holds its session, the
 * desktop calls what every client calls. The rules are in apps/desktop/DESIGN.md.
 */

/** The version of what a desktop client relies on. A client that does not speak it says which side is older. */
export const DESKTOP_PROTOCOL = 1;
/**
 * The address scheme the installed client registers: `open-workspace://connect?server=…&account=…&code=…&open=…`. The
 * client shows the address and the account before it connects, and connects no other account than the one it showed.
 */
export const DESKTOP_SCHEME = "open-workspace";
/**
 * The link that names a workspace and hands over nothing: the client shows its address and a button to sign in there. It
 * is for whoever installed the client and is not signed in on the page.
 */
export const desktopWorkspaceLink = (origin: string) =>
  `${DESKTOP_SCHEME}://workspace?${new URLSearchParams({ server: origin })}`;
/** How the client begins its `User-Agent`, followed by `/` and its version. */
export const DESKTOP_AGENT = "OpenWorkspaceDesktop";
const PROGRAM_HAS_NONE = "Only the desktop client writes such a report, and only its person has read it.";
/** How long a code may wait to be exchanged: as long as an app's authorization code. */
export const DESKTOP_CODE_LIFE = 5 * 60 * 1000;
/** Whether an organization's people may connect the desktop client. */
export const DESKTOP_ACCESS = "identity.desktopAccess";

export const desktopRoutes = {
  /** GET, without signing in: what is at this address, as a `DesktopInfo`. */
  info: `${API}/desktop`,
  /** POST a `DesktopCodeRequest`, by the page for the person who is signed in: answers `{ address }` to open. */
  code: `${API}/desktop/code`,
  /** POST a `DesktopExchange`, by the desktop: starts its session, as a cookie, and answers a `DesktopConnection`. */
  session: `${API}/desktop/session`,
  /** GET a public `DesktopRelease`. No release gives 404, or 204 for the page's optional discovery request. */
  release: `${API}/desktop/release`,
  availableRelease: `${API}/desktop/release?optional=1`,
  /** The signed local viewer and import helpers. Assets are served here even on isolated networks. */
  converter: `${API}/desktop/converter`,
  /** GET, without signing in, followed by `/` and a package's name: the package, or where it is published. */
  packages: `${API}/desktop/packages`,
  /** The page's address where a person answers a computer that asks, and where the client is had. */
  page: "#/desktop",
} as const;

/** Where the project publishes the packages of a version, followed by `/v<version>/<name>`. */
export const DESKTOP_DOWNLOADS = "https://github.com/dream-num/openworkspace/releases/download";
/** What describes a release beside its packages, and its signature's file. */
export const DESKTOP_MANIFEST = "desktop.json";
export const DESKTOP_SIGNATURE = "desktop.json.sig";

/**
 * The client a workspace gives out (DT9). A client takes an update only when the signature over the manifest's exact
 * text is made with the key it was built with, and a package only when it is the one the manifest describes. A server
 * can so offer an update and cannot make one.
 */
export interface DesktopRelease {
  /** A `DesktopManifest` as it was signed, to the byte. */
  manifest: string;
  /** Ed25519 over the manifest's bytes, in base64. Absent where whoever built the packages signed none. */
  signature?: string;
}
export interface DesktopManifest {
  product: "open-workspace-desktop";
  version: string;
  packages: DesktopPackage[];
}
export interface DesktopPackage {
  /** The file's name, which is also its place under `desktopRoutes.packages`. */
  name: string;
  system: DesktopSystem;
  arch: DesktopArch;
  kind: DesktopPackageKind;
  size: number;
  sha256: string;
}
export const desktopArchs = ["aarch64", "x86_64"] as const;
export type DesktopArch = (typeof desktopArchs)[number];
/** A disk image, a Windows installer, a Debian package, and an archive for every other Linux. */
export const desktopPackageKinds = ["dmg", "exe", "deb", "tar.gz"] as const;
export type DesktopPackageKind = (typeof desktopPackageKinds)[number];

/**
 * What the Windows installer is called when a workspace gives it out: its name says which workspace that was, so that
 * the client asks for no address. The file stays what was signed. A colon cannot stand in a file's name, so a port
 * follows `_`, and so does `http` where the address has no encryption. `-setup` ends it because `….com.exe` looks like
 * a program in disguise to whoever scans downloads. The client reads it back
 * (apps/desktop/client/src/preset.rs), also after a browser added " (1)", and shows the address before anyone signs in.
 * Undefined where a name cannot hold the address.
 */
export function desktopInstallerName(origin: string): string | undefined {
  if (!URL.canParse(origin)) return undefined;
  const { protocol, hostname, port } = new URL(origin);
  if (!/^[a-z0-9](?:[a-z0-9.-]{0,118}[a-z0-9])?$/.test(hostname) || !/^https?:$/.test(protocol)) return undefined;
  return `Open-Workspace-${hostname}${port && `_${port}`}${protocol === "http:" ? "_http" : ""}-setup.exe`;
}

/** What describes the workspace for one's own computer in a release, and its signature's file (decision 0154). */
export const LOCAL_MANIFEST = "local.json";
export const LOCAL_SIGNATURE = "local.json.sig";
/**
 * A workspace that the client runs on the person's own computer. The project publishes one archive for each system, with
 * everything the server needs, under `DESKTOP_DOWNLOADS`. The client takes the one of its own version, and only with the
 * signature it takes updates with. In the archive are:
 *
 * - `runtime/node`, or `runtime/node.exe`
 * - `start.mjs`, which the client runs with it: `--data <folder> --port <number> --language <tag> --time-zone <zone>`,
 *   and `--accounts` for a new workspace with an administrator. Existing folders retain their authentication mode.
 *   The older `--sample` starts a personal workspace. It listens on 127.0.0.1 alone, writes one `LocalSign` in each line of its
 *   output, and ends when its input closes, so that it never outlives the client.
 */
export interface LocalManifest {
  product: "open-workspace-local";
  version: string;
  packages: LocalPackage[];
}
export interface LocalPackage {
  /** `open-workspace-local-<version>-<system>-<arch>.tar.gz` */
  name: string;
  system: DesktopSystem;
  arch: DesktopArch;
  size: number;
  /** What it takes on the disk once it is unpacked, in bytes. */
  unpacked: number;
  sha256: string;
}
/** What `start.mjs` says while it starts. */
export type LocalSign =
  /** The database is being made, the server starts, or the sample company is put in. */
  | { step: "starting" | "sample" }
  /** setup is the one-use fragment token for the first administrator, only over the private child pipe. */
  | { ready: { address: string; version: string; accounts?: true; setup?: string } }
  /** It could not start and ends. `port`: something else listens there. */
  | { failed: "port" | "data" | "other"; detail?: string };

/** Reads a manifest, or nothing where it is not one: it comes from a file beside the server. */
export function desktopManifest(text: string): DesktopManifest | undefined {
  let value: Partial<DesktopManifest> | undefined;
  try {
    value = JSON.parse(text) as Partial<DesktopManifest>;
  } catch {
    return undefined;
  }
  if (
    value?.product !== "open-workspace-desktop" ||
    typeof value.version !== "string" ||
    !/^[0-9A-Za-z.+-]{1,40}$/.test(value.version) ||
    !Array.isArray(value.packages)
  )
    return undefined;
  const good = value.packages.every(
    (entry) =>
      entry &&
      typeof entry.name === "string" &&
      /^[0-9A-Za-z][0-9A-Za-z._+-]{0,120}$/.test(entry.name) &&
      desktopSystems.includes(entry.system) &&
      desktopArchs.includes(entry.arch) &&
      desktopPackageKinds.includes(entry.kind) &&
      Number.isSafeInteger(entry.size) &&
      entry.size > 0 &&
      typeof entry.sha256 === "string" &&
      /^[0-9a-f]{64}$/.test(entry.sha256),
  );
  return good ? (value as DesktopManifest) : undefined;
}

export interface DesktopInfo {
  product: "open-workspace";
  /** The server's version, for a message that says which side is older. */
  version: string;
  desktop: number;
  /** Whether people sign in here. Without accounts everyone is the one local person and no code is needed. */
  signIn: boolean;
  /** The WebSocket subprotocols the server speaks. */
  protocols: string[];
}

export interface DesktopCodeRequest {
  /** The account and the organization that were on the screen. An answer that names others connects nothing. */
  account: string;
  workspace: string;
  /** False: the person declined, and the desktop that asked is told so. */
  approve: boolean;
  /** Set when a desktop asked: where it listens on this computer, its state, and the S256 challenge of its secret. */
  desktop?: { port: number; state: string; challenge: string };
  /** The page's address to open in the desktop, as `#/…`. */
  open?: string;
}

export const desktopSystems = ["macos", "windows", "linux"] as const;
export type DesktopSystem = (typeof desktopSystems)[number];

export interface DesktopExchange {
  code: string;
  /** The secret the challenge was made from. Sent when the desktop asked, and only then. */
  verifier?: string;
  client: { version: string; system: DesktopSystem };
}

export interface DesktopConnection {
  user: User;
  workspace?: WorkspaceSummary;
  /** When the session ends by itself. An organization may end it earlier. */
  endsAt: number;
}

/** Why a connection was refused, for a client that says it in its own language. */
export type DesktopRefusal = "code" | "off" | "encryption" | "address" | "session";

export const desktopEvents = {
  connected: {
    type: "identity.desktop.connected",
    version: 1,
    resource: SESSION_RESOURCE,
    description:
      "A member connected the desktop client on a computer: it has a session of theirs, made from the one they were signed in with on the page.",
    data: {
      type: "object",
      additionalProperties: false,
      required: ["user", "system", "version"],
      properties: {
        user: { type: "string", description: "The member's user id." },
        system: {
          type: "string",
          enum: [...desktopSystems],
          description: "The computer's system, as the client named it.",
        },
        version: { type: "string", description: "The client's version." },
      },
    },
  },
  ended: {
    type: "identity.desktop.ended",
    version: 1,
    resource: SESSION_RESOURCE,
    description:
      "A person sent the report of a desktop client that ended unexpectedly on their computer, after reading it.",
    data: {
      type: "object",
      additionalProperties: false,
      required: ["user", "system", "version", "report"],
      properties: {
        user: { type: "string", description: "The user id of the person who sent it." },
        system: { type: "string", enum: [...desktopSystems], description: "The computer's system." },
        version: { type: "string", description: "The client's version." },
        report: {
          type: "string",
          description:
            "What the client wrote when it ended: the reason and the calls that led to it. The person read it before sending.",
        },
      },
    },
  },
} satisfies Record<string, EventDefinition>;

/** The longest report of a client that ended, which holds a reason and some hundred calls. */
export const DESKTOP_REPORT_LENGTH = 16_000;

export const desktopCapabilities = {
  report: {
    id: "identity.desktop.report",
    version: 1,
    module: "identity",
    kind: "command",
    effect: "write",
    idempotent: false,
    execution: "inline",
    openWorld: false,
    requires: { scopes: ["write"] },
    channels: ["http"],
    leftOut: { mcp: PROGRAM_HAS_NONE, cli: PROGRAM_HAS_NONE, automation: PROGRAM_HAS_NONE },
    acts: [{ act: "create", resource: SESSION_RESOURCE }],
    description:
      "Sends the report of a desktop client that ended unexpectedly to the organization's administrators: the server's log keeps it, and the event identity.desktop.ended carries it to a flow or an address that is subscribed. The client asks the person at its next start and shows them the whole report first.",
    input: {
      type: "object",
      additionalProperties: false,
      required: ["system", "version", "report"],
      properties: {
        system: { type: "string", enum: [...desktopSystems], description: "The computer's system." },
        version: { type: "string", pattern: "^[0-9A-Za-z.+-]{1,40}$", description: "The client's version." },
        report: {
          type: "string",
          minLength: 1,
          maxLength: DESKTOP_REPORT_LENGTH,
          description: "The reason and the calls that led to it, without names of files or people.",
        },
      },
    },
    output: { type: "object", additionalProperties: false, required: ["sent"], properties: { sent: { const: true } } },
  },
} satisfies Record<string, CapabilityDefinition>;
