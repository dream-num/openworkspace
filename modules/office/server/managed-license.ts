import { hostname } from "node:os";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import { holdsStores, storeRoles } from "@open-workspace/core/cluster";
import type { ClusterRole, ClusterView, NodeLoad } from "@open-workspace/core/cluster";
import type { ConfigDefinition } from "@open-workspace/core/configuration";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { EventDefinition } from "@open-workspace/core/event";
import { agentCall } from "@open-workspace/server-core/agents";
import type { Capability, CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { Config } from "@open-workspace/server-core/config";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import { token } from "@open-workspace/server-core/module";
import type { AutomaticLicenseStatus } from "./automatic-license.ts";
import { collaborationGet } from "./cluster.ts";
import type { CollaborationNodes } from "./cluster.ts";

export const EDITOR_LICENSE = token<() => string>(
  "office.editor-license",
  "the current Univer token for headless editors",
);

export const officeLicenseSetting: ConfigDefinition = {
  key: "exchange.clusterLicense",
  version: 1,
  type: "secret",
  scopes: ["installation"],
  effect: "live",
  label: "Office server license",
  description:
    "The sealed Univer credential pair for this deployment, set by its administrators under Univer Office settings and applied live without downtime.",
};
const installation = { installation: "office-server" };
const modes = ["one", "several", "refused"] as const;
const sources = ["development", "host", "admin", "automatic", "rejected"] as const;
const standings = ["normal", "exceeded", "exceeded-warning", "exceeded-offlineSoon", "exceeded-offline"] as const;
export interface LicensePair {
  license: string;
  licenseKey: string;
}
const licenseStates = ["valid", "expired", "not_configured"] as const;
type LicenseSource = (typeof sources)[number];
interface LoadedLicense {
  pair: LicensePair;
  source: LicenseSource;
  revision: number;
}
interface NodeLicense extends CollaborationNodes {
  licenseStatus: (typeof licenseStates)[number];
  source: LicenseSource;
  revision: number;
}

/** Both credentials and their generation are one sealed value. A concurrent rotation cannot mix generations. */
export async function officeLicense(
  configuration: ConfigurationService,
  host: Config["serverLicense"],
): Promise<LoadedLicense> {
  if (!host.development) return { pair: host, source: "host", revision: 0 };
  const stored = await configuration.stored(officeLicenseSetting.key, "installation", installation);
  if (!stored.set) return { pair: host, source: "development", revision: 0 };
  const value = await configuration.secret(officeLicenseSetting.key, installation);
  try {
    const item = value && (JSON.parse(value) as LicensePair & { revision: number });
    if (
      item &&
      Number.isSafeInteger(item.revision) &&
      item.revision > 0 &&
      typeof item.license === "string" &&
      item.license.trim() &&
      typeof item.licenseKey === "string" &&
      item.licenseKey.trim()
    ) {
      return { pair: { license: item.license, licenseKey: item.licenseKey }, source: "admin", revision: item.revision };
    }
  } catch {
    /* A damaged or unreadable secret leaves Admin reachable to replace it. */
  }
  return { pair: host, source: "rejected", revision: stored.version };
}

/** The ordinary node heartbeat accepts numeric module measures and never carries credential material. */
export function licenseMeasures(report: NodeLicense, roles: readonly ClusterRole[]): Record<string, number> {
  return {
    ...Object.fromEntries(roles.filter((role) => holdsStores([role])).map((role) => [`license.role.${role}`, 1])),
    [`license.mode.${report.mode}`]: 1,
    [`license.source.${report.source}`]: 1,
    [`license.standing.${report.nodesStatus}`]: 1,
    [`license.status.${report.licenseStatus}`]: 1,
    "license.revision": report.revision,
    "license.nodesLimit": report.nodesLimit ?? -1,
  };
}

function readMeasures(load: NodeLoad): NodeLicense | undefined {
  const mode = modes.find((value) => load[`exchange.license.mode.${value}`] === 1);
  const source = sources.find((value) => load[`exchange.license.source.${value}`] === 1);
  const nodesStatus = standings.find((value) => load[`exchange.license.standing.${value}`] === 1);
  const licenseStatus = licenseStates.find((value) => load[`exchange.license.status.${value}`] === 1);
  const limit = load["exchange.license.nodesLimit"],
    revision = load["exchange.license.revision"];
  if (!mode || !source || !nodesStatus || !licenseStatus || limit === undefined || revision === undefined)
    return undefined;
  if (!Number.isSafeInteger(limit) || limit < -1 || !Number.isSafeInteger(revision) || revision < 0) return undefined;
  return { mode, source, nodesStatus, licenseStatus, revision, nodesLimit: limit === -1 ? null : limit };
}
const publicState = {
  type: "object",
  additionalProperties: false,
  required: ["mode", "nodesStatus", "nodesLimit", "licenseStatus", "source", "revision"],
  properties: {
    licenseStatus: { enum: licenseStates },
    mode: { enum: modes },
    nodesStatus: { type: "string" },
    nodesLimit: { type: ["integer", "null"] },
    source: { enum: sources },
    revision: { type: "integer" },
  },
} as const;
const base = { ...collaborationGet, requires: { scopes: ["admin"] } } as const;
const automaticState = {
  type: "object",
  additionalProperties: false,
  required: ["state"],
  properties: {
    state: { enum: ["checking", "ready", "retry"] },
    lastCheckAt: { type: "integer" },
    nextCheckAt: { type: "integer" },
    expiresAt: { type: "integer" },
  },
} as const;
export const licenseCheckRequested = {
  type: "exchange.license.check.requested",
  version: 1,
  resource: "workspace.cluster",
  description: "An administrator requested a check for a free Office license update.",
  data: {
    type: "object",
    additionalProperties: false,
    required: ["state"],
    properties: { state: automaticState.properties.state },
  },
} as const satisfies EventDefinition;
const refresh: CapabilityDefinition = {
  ...base,
  id: "exchange.license.refresh",
  kind: "command",
  effect: "write",
  idempotent: false,
  openWorld: true,
  acts: [{ act: "change", resource: "workspace.cluster" }],
  description:
    "Checks for a free Univer license update now when automatic licensing is active. Keeps a valid grant on failure. Times are Unix milliseconds.",
  output: automaticState,
};
const status: CapabilityDefinition = {
  ...base,
  id: "exchange.license.status",
  description:
    "Reads the Office license generation and the latest SDK report from each enrolled store-holding machine. Includes automatic renewal status and deadlines in Unix milliseconds when enabled. Credentials never appear.",
  output: {
    type: "object",
    additionalProperties: false,
    required: ["revision", "machines"],
    properties: {
      editorSource: { enum: ["host", "admin", "automatic", "development"] },
      expiresAt: { type: "string", description: "Expiry of the active server license reported by the SDK in UTC." },
      automatic: automaticState,
      revision: { type: "integer" },
      machines: {
        type: "array",
        items: {
          type: "object",
          additionalProperties: false,
          required: ["name", "id", "roles", "reachable"],
          properties: {
            name: { type: "string" },
            id: { type: "string" },
            roles: { type: "array", items: { enum: storeRoles } },
            reachable: { type: "boolean" },
            heartbeatAt: { type: "string" },
            partialRoles: { type: "array", items: { enum: storeRoles } },
            running: publicState,
          },
        },
      },
    },
  },
};
const configure: CapabilityDefinition = {
  ...base,
  id: "exchange.license.configure",
  kind: "command",
  effect: "write",
  idempotent: false,
  acts: [{ act: "change", resource: "workspace.cluster" }],
  description:
    "A signed-in deployment administrator verifies and applies a Univer multi-node license pair live across Office servers without downtime. Explicit host credentials still take priority; a node that started with single-node pub/sub refused still needs one restart to attach the bus.",
  input: {
    type: "object",
    required: ["license", "licenseKey", "expectedVersion"],
    additionalProperties: false,
    properties: {
      license: { type: "string", minLength: 1, maxLength: 65536 },
      licenseKey: { type: "string", minLength: 1, maxLength: 65536 },
      expectedVersion: { type: "integer", minimum: 0 },
    },
  },
  output: {
    type: "object",
    required: ["revision", "nodesLimit"],
    additionalProperties: false,
    properties: {
      revision: { type: "integer" },
      nodesLimit: { type: ["integer", "null"] },
      applied: {
        type: "boolean",
        description: "True when the responding Office process applied the new license live without restarting.",
      },
      restartRequired: {
        type: "boolean",
        description: "True when a restart is still needed on this process to enable shared multi-node pub/sub.",
      },
    },
  },
};

export function managedOfficeLicense(options: {
  configuration: ConfigurationService;
  node?: Config["node"];
  roles: readonly ClusterRole[];
  registry?: CapabilityRegistry;
  reportingRoles?(): readonly ClusterRole[];
  expiresAt?(): string | null;
  refresh?(context: ExecutionContext): Promise<AutomaticLicenseStatus | undefined>;
  editorSource?(): Exclude<LicenseSource, "rejected">;
  automatic?(): AutomaticLicenseStatus | undefined;
  running(): NodeLicense;
  check(pair: LicensePair): Promise<number | null>;
  apply?(pair: LicensePair, revision: number): Promise<{ applied: boolean; restartRequired: boolean }>;
}): Capability[] {
  const { configuration, node } = options;
  return [
    {
      definition: status,
      async run(_input, context) {
        const stored = await configuration.stored(officeLicenseSetting.key, "installation", installation);
        const partial = (assigned: readonly ClusterRole[], reported: readonly ClusterRole[]) =>
          assigned.some((role) => holdsStores([role]) && !reported.includes(role)) ? reported : undefined;
        const assigned = (roles: readonly ClusterRole[]) => roles.filter((role) => holdsStores([role]));
        const local = {
          id: node?.node ?? "local",
          name: node?.name ?? hostname(),
          roles: assigned(node?.roles ?? options.roles),
          reachable: true,
          running: options.running(),
          partialRoles: partial(node?.roles ?? options.roles, assigned(options.reportingRoles?.() ?? options.roles)),
        };
        const cluster =
          options.registry &&
          ((await options.registry.execute("workspace.cluster.get", {}, context)) as ClusterView | undefined);
        const others =
          cluster?.nodes.filter(
            (machine) =>
              machine.id !== local.id &&
              holdsStores(machine.roles) &&
              (machine.state === "active" || machine.state === "draining"),
          ) ?? [];
        const automatic = options.automatic?.();
        const editorSource = options.editorSource?.();
        const expiresAt = options.expiresAt?.();
        return {
          revision: stored.version,
          ...(expiresAt && { expiresAt }),
          ...(editorSource && { editorSource }),
          ...(automatic && { automatic }),
          machines: [
            local,
            ...others.map((machine) => ({
              id: machine.id,
              name: machine.name,
              roles: assigned(machine.roles),
              reachable: machine.reachable,
              heartbeatAt: machine.heartbeatAt,
              running: machine.reachable ? readMeasures(machine.load) : undefined,
              partialRoles: partial(
                machine.roles,
                storeRoles.filter((role) => machine.load[`exchange.license.role.${role}`] === 1),
              ),
            })),
          ],
        };
      },
    },
    {
      definition: configure,
      authorizeCaller(context: ExecutionContext) {
        if (
          context.actor.kind !== "person" ||
          agentCall(context) ||
          context.channel === "mcp" ||
          context.channel === "automation" ||
          context.taskId
        ) {
          throw new WorkspaceError("forbidden", "A deployment administrator supplies the Office license in person.");
        }
      },
      async run(input, context) {
        const { expectedVersion, license, licenseKey } = input as {
          license: string;
          licenseKey: string;
          expectedVersion: number;
        };
        const pair = { license: license.trim(), licenseKey: licenseKey.trim() };
        if (!pair.license || !pair.licenseKey)
          throw new WorkspaceError("invalid_input", "Supply both Univer license fields.");
        const nodesLimit = await options.check(pair).catch(() => {
          throw new WorkspaceError(
            "invalid_input",
            "Univer did not accept this license pair. Check both fields and its expiration.",
          );
        });
        if (nodesLimit !== null && nodesLimit <= 1)
          throw new WorkspaceError(
            "precondition_failed",
            "This Univer license permits one node. Supply a license for several nodes.",
          );
        const saved = await configuration.change(
          officeLicenseSetting.key,
          "installation",
          installation,
          {
            expectedVersion,
            actor: context.actor.id,
            value: JSON.stringify({ ...pair, revision: expectedVersion + 1 }),
          },
          context,
        );
        const live = options.apply ? await options.apply(pair, saved.version) : undefined;
        return {
          revision: saved.version,
          nodesLimit,
          ...(live ? { applied: live.applied, restartRequired: live.restartRequired } : {}),
        };
      },
    },
    {
      definition: refresh,
      async run(_input, context) {
        const result = options.automatic?.() && (await options.refresh?.(context));
        if (!result)
          throw new WorkspaceError("precondition_failed", "Automatic Office licensing is inactive on this server.");
        return result;
      },
    },
  ];
}
