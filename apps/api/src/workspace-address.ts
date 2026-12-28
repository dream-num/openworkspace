import type { WorkspaceAddressSettings } from "@open-workspace/core/api";
import { administrationLeftOut } from "@open-workspace/core/capability";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import { WorkspaceError } from "@open-workspace/core/errors";
import { operationsEvents } from "@open-workspace/core/operations";
import { addressAdministration } from "@open-workspace/server-core/address";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { Config } from "@open-workspace/server-core/config";
import type { Events } from "@open-workspace/server-core/events";

const fields = {
  version: { type: "integer", minimum: 0 },
  mode: { type: "string", enum: ["manual", "auto"] },
  origin: { type: "string", maxLength: 2048 },
  aliases: { type: "array", items: { type: "string", maxLength: 2048 }, maxItems: 100 },
  trustedProxies: { type: "array", items: { type: "string", maxLength: 128 }, maxItems: 100 },
};
const flag = { type: "boolean" };

export function addressCapabilities(config: Config, events: Events): Capability[] {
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
        properties: read ? {} : fields,
        required: read ? [] : ["version", "mode", "aliases", "trustedProxies"],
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
        },
      },
    };
    return {
      definition,
      retainResult: false,
      run: async (input, context) => {
        if (!context.scopes.includes("admin"))
          throw new WorkspaceError("forbidden", "Only deployment administrators manage workspace addresses.");
        if (read) return manager.status();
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
