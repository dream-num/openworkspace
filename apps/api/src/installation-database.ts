import { join } from "node:path";
import { DEFAULT_WORKSPACE } from "@open-workspace/core/context";
import { knowledgeOcrSettings } from "@open-workspace/core/knowledge";
import { openWorkspaceDatabase } from "@open-workspace/database/open";
import type { DatabaseKind } from "@open-workspace/database/open";
import type { Config } from "@open-workspace/server-core/config";
import { loadDeployment } from "@open-workspace/server-core/config/loader";
import { sealedSecrets, secretKey } from "@open-workspace/server-core/config/secrets";
import { createConfiguration } from "@open-workspace/server-core/config/service";
import type { ServerModule } from "@open-workspace/server-core/module";

export function initialOrganizationSettings(config: Config, modules: ServerModule[]) {
  if (!config.localOcr || (config.modules && !config.modules.includes("knowledge"))) return [];
  const knowledge = modules.find((module) => module.manifest.id === "knowledge");
  const mode = knowledge?.manifest.configuration?.find(({ key }) => key === knowledgeOcrSettings.mode);
  if (!mode) return [];
  return [{ key: mode.key, value: "local" }];
}

/** Operator commands can create the first organization before any API process starts.
 * Apply only its initial settings here, before later startup work that can fail independently. */
export async function openInstallationDatabase(
  config: Config,
  options: Omit<Parameters<typeof openWorkspaceDatabase>[1], "onCreate" | "directory" | "url"> = {},
  loaded?: ServerModule[],
) {
  let created = false;
  const database = await openWorkspaceDatabase(config.database as DatabaseKind, {
    directory: config.data,
    url: config.databaseUrl,
    ...options,
    onCreate() {
      created = true;
    },
  });
  if (!created || !config.localOcr) return database;
  try {
    const modules = loaded ?? (await import("./modules.ts")).installed;
    const initial = initialOrganizationSettings(config, modules);
    if (!initial.length) return database;
    const keys = new Set(initial.map(({ key }) => key));
    const definitions = modules
      .flatMap(({ manifest }) => manifest.configuration ?? [])
      .filter(({ key }) => keys.has(key));
    const file = Object.fromEntries(Object.entries(config.deploymentFile ?? {}).filter(([key]) => keys.has(key)));
    const configuration = createConfiguration({
      definitions,
      deployment: loadDeployment(definitions, config.variables, file),
      repository: database.config,
      secrets: sealedSecrets(database.config, () => secretKey(config.secretKey, join(config.data, "secret.key"))),
      initialOrganizationSettings: initial,
    });
    await configuration.initializeOrganization(DEFAULT_WORKSPACE);
    return database;
  } catch (error) {
    await database.close();
    throw error;
  }
}
