import { randomUUID } from "node:crypto";
import { UNREACHABLE_MS } from "@open-workspace/core/cluster";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { SharedLeases } from "@open-workspace/server-core/cluster/repository";
import { entryOf, presetModels } from "./catalog.ts";
import type { FoundModel } from "./providers/index.ts";
import type { ModelConnection, ModelEntry, ModelsRepository } from "./repository.ts";

/** Finish a catalog after probing. A preset alone does not prove this account can use the model. */
export function completeCatalog(
  connection: string,
  preset: string,
  entries: ModelEntry[],
  known = new Map<string, ModelEntry>(),
) {
  const changes = new Map(entries.map((entry) => [entry.model, entry]));
  for (const model of presetModels(preset)) {
    if (!known.has(model.id) && !changes.has(model.id)) {
      changes.set(model.id, { ...entryOf(connection, model), presetOnly: true });
    }
  }
  return [...changes.values()];
}

/** Keep absent entries and local edits. A provider may reduce or increase its own context window. */
export async function syncCatalog(
  store: ModelsRepository,
  connection: ModelConnection,
  listed: FoundModel[],
  lengths: Map<string, number | undefined>,
) {
  const { id } = connection;
  const known = new Map((await store.models(id)).map((model) => [model.model, model]));
  const entries = listed.map((model) => {
    const previous = known.get(model.id);
    const edited = previous?.contextLength !== lengths.get(model.id);
    const pinned = previous?.contextLength !== undefined && !previous.providerContext;
    return entryOf(id, edited || pinned ? { ...model, contextLength: undefined } : model, previous);
  });
  for (const entry of completeCatalog(id, connection.preset, entries, known)) {
    await store.putModel(entry);
    known.set(entry.model, entry);
  }
  return known.size;
}

/** Startup reads only the local catalog. Recheck under the repository lock alongside other replicas. */
export async function introducePresets(repository: ModelsRepository) {
  await repository.atomically(async (store) => {
    for (const { id, preset } of await store.connections()) {
      if (!presetModels(preset).length) continue;
      const known = new Map((await store.models(id)).map((model) => [model.model, model]));
      for (const entry of completeCatalog(id, preset, [], known)) await store.putModel(entry);
    }
  });
}

const conflict = () => new WorkspaceError("conflict", "A model list refresh is already in progress.");

/** Test and refresh use the same per-connection lease. Never hold a database transaction across provider I/O. */
export function catalogRefreshes(leases?: SharedLeases) {
  const active = new Set<string>();
  return async function refresh<T>(connection: ModelConnection, run: (check: () => Promise<void>) => Promise<T>) {
    const name = "models.catalog:" + connection.id;
    if (active.has(name)) throw conflict();
    active.add(name);
    try {
      if (!leases) return await run(async () => {});
      const holder = randomUUID();
      const at = await leases.now();
      const lease = await leases.takeLease(name, holder, at, at + connection.limits.timeoutMs + UNREACHABLE_MS);
      if (lease.holder !== holder) throw conflict();
      try {
        return await run(async () => {
          if ((await leases.now()) >= lease.expiresAt || (await leases.lease(name))?.holder !== holder)
            throw conflict();
        });
      } finally {
        await leases.releaseLease(name, holder);
      }
    } finally {
      active.delete(name);
    }
  };
}
