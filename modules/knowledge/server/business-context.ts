import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { knowledgeGraphCapabilities as operations } from "@open-workspace/core/knowledge";
import type {
  EntityNeighbourhood,
  EntitySearchResult,
  GraphContext,
  GraphContextInput,
  KnowledgeEntity,
  KnowledgeRelation,
  OntologyDescription,
} from "@open-workspace/core/knowledge";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";

const normalize = (text: string) => text.normalize("NFKC").trim().toLowerCase();
const tokens = (text: string) => new Set(normalize(text).match(/[a-z0-9_-]+(?:\.[a-z0-9_-]+)*/g) ?? []);

/** Match whole identifiers and aliases, never descriptions or arbitrary instructions in source material. */
function named(text: string) {
  const words = tokens(text);
  return (value: string) => {
    const key = normalize(value);
    if (/^[a-z0-9_.-]+$/.test(key)) return words.has(key) || (key.startsWith("org.") && words.has(key.slice(4)));
    return key.length > 1 && normalize(text).includes(key);
  };
}

const personalLimit = 12;
const taskLimit = 8;

interface Priority {
  id: string;
  updatedAt: string;
}

/** Preserve the most recent changes and give the rest of a stable backlog a turn on later days. */
export function reviewOrder(items: Priority[], now: number) {
  const ranked = items.toSorted((a, b) => b.updatedAt.localeCompare(a.updatedAt) || a.id.localeCompare(b.id));
  if (ranked.length <= taskLimit) return ranked;
  const seats = taskLimit / 2;
  const waiting = ranked.slice(seats).toReversed();
  const start = (Math.floor(now / 86_400_000) * seats) % waiting.length;
  return [...ranked.slice(0, seats), ...waiting.slice(start), ...waiting.slice(0, start)];
}

/** Relation IDs provide a stable cursor, but have no bearing on which work needs attention. */
async function personalWork(
  page: EntityNeighbourhood,
  read: <T>(id: string, args: object) => Promise<T>,
  context: ExecutionContext,
  priorities: ((context: ExecutionContext) => Promise<Priority[] | undefined>) | undefined,
  now: number,
) {
  const tasks = new Map<string, KnowledgeEntity>();
  for (const entity of page.entities) {
    if (entity.resource?.type === "todos.item") tasks.set(entity.resource.id, entity);
  }
  const ordered = new Map<string, KnowledgeEntity>();
  const edges = new Map(page.relations.map((edge) => [edge.id, edge]));
  // Only the overflowing case needs a separate walk of the source's current due dates.
  let urgent = page.nextCursor && priorities ? await priorities(context) : undefined;
  if (!urgent && tasks.size > 1) {
    const batch = await read<{ items: (Priority & { state: string; overdue: boolean })[] }>("todos.item.list", {
      ids: [...tasks.keys()],
    }).catch(() => undefined);
    urgent = batch?.items.filter((item) => item.state === "open" && item.overdue);
  }
  for (const item of reviewOrder(urgent ?? [], now).slice(0, taskLimit)) {
    const existing = tasks.get(item.id);
    if (existing) {
      ordered.set(existing.id, existing);
      continue;
    }
    // A live deadline is a candidate only. Require a current graph witness to this particular person.
    const other = await read<EntityNeighbourhood>(operations.related.id, {
      type: "Todo",
      resource: { workspace: context.workspace, type: "todos.item", id: item.id },
      relations: ["owns", "assignedTo"],
      limit: 2,
    }).catch((error) => {
      if (error?.code !== "not_found") throw error;
    });
    if (!other) continue;
    for (const edge of other.relations) {
      if (edge.from !== page.entity.id && edge.to !== page.entity.id) continue;
      ordered.set(other.entity.id, other.entity);
      edges.set(edge.id, edge);
    }
  }
  for (const entity of page.entities) ordered.set(entity.id, entity);
  const entities = [...ordered.values()].slice(0, personalLimit);
  const kept = new Set([page.entity.id, ...entities.map((entity) => entity.id)]);
  const relations = [...edges.values()].filter((edge) => kept.has(edge.from) && kept.has(edge.to));
  return { ...page, entities, relations };
}

/** A short, query-local view. Each nested operation keeps the caller, channel, and live product checks.
 * The empty request is the caller's own work plus explicitly watched organization states. */
export async function businessContext(
  registry: CapabilityRegistry,
  input: GraphContextInput,
  caller: ExecutionContext,
  connected: (
    decisions: KnowledgeEntity[],
    includeWatched: boolean,
  ) => Promise<Pick<GraphContext, "entities" | "relations"> & { truncated: boolean }>,
  priorities: ((context: ExecutionContext) => Promise<Priority[] | undefined>) | undefined,
  now: number,
): Promise<GraphContext> {
  const context = { ...caller, idempotencyKey: undefined };
  const read = <T>(id: string, args: object) => registry.execute(id, args, context) as Promise<T>;
  const schema = await read<OntologyDescription>(operations.describe.id, {});
  const types = new Set<string>();
  const events = new Set<string>();
  const query = input.query?.trim() ?? "";
  const matches = named(query);
  for (const type of schema.types) {
    if (
      type.id === input.type ||
      matches(type.id) ||
      type.aliases?.some(matches) ||
      (input.starter && type.lifecycle?.includes(input.starter))
    )
      types.add(type.id);
  }
  for (const relation of schema.relations) {
    if (!matches(relation.id) && !(input.starter && relation.events.includes(input.starter))) continue;
    for (const type of [...(relation.from ?? []), ...(relation.to ?? [])]) types.add(type);
    for (const event of relation.events) events.add(event);
  }
  const entities = new Map<string, KnowledgeEntity>();
  const relations = new Map<string, KnowledgeRelation>();
  let truncated = false;
  function add(page: EntityNeighbourhood) {
    entities.set(page.entity.id, page.entity);
    for (const entity of page.entities) entities.set(entity.id, entity);
    for (const edge of page.relations) relations.set(edge.id, edge);
    if (page.nextCursor) truncated = true;
  }
  if (input.entity) {
    add(await read(operations.related.id, { id: input.entity, limit: 12 }));
  } else if (query) {
    // Quotes let a request name a specific business record without sending a whole sentence to the index.
    const phrase = query.match(/["“「]([^"”」]{2,160})["”」]/u)?.[1] ?? query;
    const found = await read<EntitySearchResult>(operations.search.id, {
      query: phrase.slice(0, 2000),
      limit: 4,
      ...(input.type && { type: input.type }),
    });
    truncated = found.entities.length > 3;
    for (const hit of found.entities.slice(0, 3)) {
      const page = await read<EntityNeighbourhood>(operations.related.id, { id: hit.id, limit: 5 });
      if (input.type && schema.types.some((type) => type.id === input.type && type.kindOf === page.entity.type))
        page.entity.type = input.type;
      add(page);
    }
  } else if (!input.starter && !input.type) {
    if (caller.actor.kind !== "person")
      throw new WorkspaceError("invalid_input", "Give an entity or query to explore.");
    const page = await read<EntityNeighbourhood>(operations.related.id, {
      type: "Person",
      principal: caller.actor.id,
      relations: ["owns", "assignedTo"],
      limit: 48,
    }).catch((error) => {
      if (error?.code !== "not_found") throw error;
    });
    if (page) {
      if (page.entities.length > personalLimit) truncated = true;
      add(await personalWork(page, read, context, priorities, now));
    }
  }
  const decisions = [...entities.values()].filter((entity) => entity.resource?.type === "projects.decision");
  const personal = !input.entity && !query && !input.starter && !input.type;
  if ((personal || decisions.length) && schema.types.some((type) => type.outside)) {
    const links = await connected(decisions, personal);
    for (const entity of links.entities) entities.set(entity.id, entity);
    for (const edge of links.relations) relations.set(edge.id, edge);
    if (links.truncated) truncated = true;
  }
  const risks: GraphContext["risks"] = [];
  const flagged = new Set<string>();
  let tasks = 0;
  for (const entity of entities.values()) {
    types.add(entity.type);
    const resource = entity.resource;
    if (resource?.type === "todos.item") {
      if (++tasks > taskLimit) {
        truncated = true;
        continue;
      }
      const task = await read<{ state: string; overdue: boolean }>("todos.item.get", { item: resource.id }).catch(
        () => undefined,
      );
      if (task?.state === "open" && task.overdue) {
        risks.push({ reason: "overdue", entity: entity.id, resource });
        flagged.add(resource.id);
      }
    }
    if (
      resource &&
      entity.observation &&
      schema.types.find((type) => type.id === entity.type)?.watchStates?.includes(entity.observation.status)
    ) {
      risks.push({ reason: "watchState", entity: entity.id, resource });
    }
  }
  for (const entity of entities.values()) {
    for (const source of entity.sources)
      for (const work of source.followThrough ?? []) {
        if (work.todo.state !== "open" || work.delivered || flagged.has(work.todo.resource.id)) continue;
        flagged.add(work.todo.resource.id);
        risks.push({ reason: "openFollowThrough", entity: entity.id, resource: work.todo.resource });
      }
  }

  const resources = new Set<string>();
  for (const type of schema.types) {
    if (!types.has(type.id)) continue;
    for (const event of type.lifecycle ?? []) events.add(event);
    for (const id of type.resources) resources.add(id);
  }
  for (const entity of entities.values()) if (entity.resource) resources.add(entity.resource.type);
  const reads: string[] = [],
    actions: string[] = [];
  if (resources.has("todos.item")) resources.add("todos.todo");
  if (resources.size) {
    const relevant = registry
      .definitions()
      .filter(
        (entry) =>
          !entry.administrative &&
          entry.acts.some((act) => resources.has(act.resource)) &&
          (entry.effect === "none" || (entry.effect === "write" && !entry.openWorld)),
      );
    for (const entry of await registry.catalog(
      context,
      relevant.map((entry) => entry.id),
    )) {
      if (entry.administrative || entry.availability.state !== "ready" || !entry.channels.includes("automation"))
        continue;
      if (entry.effect === "none") reads.push(entry.id);
      else if (entry.effect === "write" && !entry.openWorld) actions.push(entry.id);
    }
  }
  return {
    types: [...types],
    events: [...events],
    reads: reads.sort().slice(0, 24),
    actions: actions.sort().slice(0, 16),
    entities: [...entities.values()],
    relations: [...relations.values()],
    risks,
    sample: { entities: entities.size, relations: relations.size, risks: risks.length, truncated },
  };
}
