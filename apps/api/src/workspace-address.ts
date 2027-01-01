import type { WorkspaceAddressSettings } from "@open-workspace/core/api";
import { administrationLeftOut } from "@open-workspace/core/capability";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import { WorkspaceError } from "@open-workspace/core/errors";
import { operationsEvents } from "@open-workspace/core/operations";
import { addressAdministration } from "@open-workspace/server-core/address";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { Config } from "@open-workspace/server-core/config";
import type { Events } from "@open-workspace/server-core/events";
import type { DesktopTeam, TeamSelection } from "./desktop-team.ts";

const fields = {
  version: { type: "integer", minimum: 0 },
  mode: { type: "string", enum: ["manual", "auto"] },
  origin: { type: "string", maxLength: 2048 },
  aliases: { type: "array", items: { type: "string", maxLength: 2048 }, maxItems: 100 },
  trustedProxies: { type: "array", items: { type: "string", maxLength: 128 }, maxItems: 100 },
};
const flag = { type: "boolean" };

export function addressCapabilities(config: Config, events: Events, team?: DesktopTeam): Capability[] {
  const manager = addressAdministration(config);
  function operation(read: boolean): Capability {
    const definition: CapabilityDefinition = {
      id: read ? "workspace.address.get" : "workspace.address.configure",
      module: "workspace",
      version: 1,
      kind: read ? "query" : "command",
      effect: read ? "none" : "write",
      execution: "inline",
      openWorld: false,
      channels: ["http", "cli"],
      leftOut: administrationLeftOut,
      administrative: true,
      idempotent: read,
      requires: { scopes: [read ? "read" : "write"] },
      acts: [{ act: read ? "read" : "edit", resource: "workspace.deployment" }],
      description: read
        ? "Read the current primary workspace address, its source, trusted aliases and proxy settings."
        : "Save the deployment address, exact aliases and trusted proxies for the next startup. Use auto with a confirmed origin to remember a proxy address or omit it to reset detection.",
      input: {
        type: "object",
        additionalProperties: false,
        properties: read
          ? {}
          : {
              ...fields,
              ...(team && {
                team: {
                  type: "object",
                  description: "Open or close this desktop's private HTTPS listener. Send only version and team.",
                  additionalProperties: false,
                  required: ["enabled"],
                  properties: {
                    enabled: flag,
                    ip: { type: "string", maxLength: 15 },
                    port: { type: "integer", minimum: 1024, maximum: 65535 },
                  },
                },
              }),
            },
        required: read ? [] : team ? ["version"] : ["version", "mode", "aliases", "trustedProxies"],
      },
      output: {
        type: "object",
        required: ["version", "mode", "active", "source", "restartNeeded"],
        properties: {
          ...fields,
          active: { type: "string" },
          source: { type: "string" },
          locked: flag,
          aliasesManaged: flag,
          proxiesManaged: flag,
          restartNeeded: flag,
          ...(team && { team: { type: "object" } }),
        },
      },
    };
    return {
      definition,
      retainResult: false,
      run: async (input, context) => {
        if (!context.scopes.includes("admin"))
          throw new WorkspaceError("forbidden", "Only deployment administrators manage workspace addresses.");
        if (read) return { ...manager.status(), ...(team && { team: team.status() }) };
        if (team && input.team) {
          const status = manager.status();
          if (Object.keys(input).length !== 2 || input.version !== status.version)
            throw new WorkspaceError("conflict", "Refresh the workspace address before changing team access.");
          const current = await team.configure(input.team as TeamSelection);
          await events.publish(context, operationsEvents.addressConfigured.type, {
            version: status.version,
            restartNeeded: false,
          });
          return { ...status, team: current };
        }
        if (team && (!input.mode || !input.aliases || !input.trustedProxies))
          throw new WorkspaceError("invalid_input", "Supply the complete workspace address settings.");
        const saved = await manager.save(input as unknown as WorkspaceAddressSettings);
        await events.publish(context, operationsEvents.addressConfigured.type, {
          version: saved.version,
          restartNeeded: saved.restartNeeded,
        });
        return saved;
      },
    };
  }
  return [operation(true), operation(false)];
}
