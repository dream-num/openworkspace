import { randomUUID } from "node:crypto";
import { administrationLeftOut } from "@open-workspace/core/capability";
import type { JsonSchema } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { officeTemplateEvents, STARTER_KINDS, TEMPLATE_SCOPES } from "@open-workspace/core/document-management";
import type { LibraryType } from "@open-workspace/core/document-management";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { Events } from "@open-workspace/server-core/events";
import type { LibraryTypeRecord, OfficeRepository } from "./locale/repository.ts";
import { defaultStarters } from "./starter-groups.ts";
import { libraryAccess, publicType, templateConflict } from "./template-access.ts";
import type { LibraryServices } from "./template-access.ts";

const base = {
  module: "office",
  version: 1,
  execution: "inline",
  openWorld: false,
  administrative: true,
  channels: ["http", "cli"],
  leftOut: administrationLeftOut,
} as const;
const write = { ...base, kind: "command", effect: "write", audited: true, requires: { scopes: ["write"] } } as const;
const name = { type: "string", minLength: 1, maxLength: 60, description: "Name displayed in this scope's gallery." };
const position = { type: "integer", minimum: 0, maximum: 9999, description: "Lower positions appear first." };
const starterIds: JsonSchema = {
  type: "array",
  maxItems: 200,
  uniqueItems: true,
  items: { type: "string", minLength: 1, maxLength: 128, pattern: "^[A-Za-z0-9._-]+$" },
  description: "Built-in starter IDs for this editor and audience. An empty array restores their default categories.",
};
const defaultCategory: JsonSchema = {
  type: "string",
  minLength: 1,
  maxLength: 64,
  description:
    "Original catalog group key. Set once on creation. Use the same key as the name to keep localized labels.",
};
const typeSchema: JsonSchema = {
  type: "object",
  required: ["id", "name", "kind", "scope", "archived", "position", "version"],
  properties: {
    id: { type: "string" },
    name,
    kind: { enum: [...STARTER_KINDS] },
    scope: { enum: [...TEMPLATE_SCOPES] },
    departmentId: { type: "string" },
    position,
    starterIds,
    defaultCategory,
    archived: { type: "boolean" },
    version: { type: "integer" },
  },
};

function title(raw: string) {
  if (!raw.trim()) throw new WorkspaceError("invalid_input", "Enter a template type name.");
  return raw.trim();
}

/** The same starter can have a different category in each audience. Check within the write transaction. */
async function checkAssignments(store: OfficeRepository, record: LibraryTypeRecord) {
  if (!record.starterIds?.length && !record.defaultCategory) return;
  const assigned = new Set(record.starterIds);
  const original = new Set(defaultStarters(record.kind, record.defaultCategory));
  if (record.defaultCategory && !original.size)
    throw new WorkspaceError("invalid_input", "Unknown default template category.");
  if (record.starterIds?.some((id) => original.has(id))) return templateConflict();
  for (const other of await store.templateTypes(record.workspace)) {
    if (
      other.id === record.id ||
      other.kind !== record.kind ||
      other.scope !== record.scope ||
      other.departmentId !== record.departmentId
    )
      continue;
    if (other.starterIds?.some((id) => assigned.has(id))) return templateConflict();
    if (record.defaultCategory && record.defaultCategory === other.defaultCategory) return templateConflict();
  }
}

export function typeCapabilities(services: LibraryServices & { events?: Events }): Capability[] {
  function changed(
    context: ExecutionContext,
    type: LibraryType,
    action: "created" | "updated" | "retired" | "restored",
  ) {
    const { id, kind, version, scope, departmentId } = type;
    return services.events?.publish(
      context,
      officeTemplateEvents.typeChanged.type,
      {
        id,
        kind,
        version,
        scope,
        action,
        ...(departmentId ? { departmentId } : {}),
      },
      { subject: id },
    );
  }

  return [
    {
      definition: {
        ...base,
        id: "office.template.type.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "office.template" }],
        description: "Lists editable types, including retired ones, and the audiences this administrator can manage.",
        input: { type: "object", properties: {}, additionalProperties: false },
        output: {
          type: "object",
          required: ["organization", "deployment", "departments", "types"],
          properties: {
            organization: { type: "boolean" },
            deployment: { type: "boolean" },
            departments: {
              type: "array",
              items: {
                type: "object",
                required: ["id", "name"],
                properties: { id: { type: "string" }, name: { type: "string" } },
              },
            },
            types: { type: "array", items: typeSchema },
          },
        },
      },
      run: async (_: unknown, context: ExecutionContext) => (await libraryAccess(services, context, true)).settings(),
    } as Capability,
    {
      definition: {
        ...write,
        id: "office.template.type.create",
        idempotent: false,
        acts: [{ act: "create", resource: "office.template" }],
        description: "Creates a template type for one editor and one audience. The audience and editor are permanent.",
        input: {
          type: "object",
          required: ["name", "kind", "scope"],
          additionalProperties: false,
          properties: {
            name,
            position,
            starterIds,
            defaultCategory,
            kind: { enum: [...STARTER_KINDS], description: "Target editor." },
            archived: { type: "boolean", description: "Retire an unmodified default category in one operation." },
            scope: { enum: [...TEMPLATE_SCOPES], description: "Who can see published templates." },
            departmentId: { type: "string", minLength: 1, description: "Required only for a department type." },
          },
        },
        output: typeSchema,
      },
      run: async (
        input: Omit<LibraryType, "id" | "version" | "archived" | "position"> & {
          archived?: boolean;
          position?: number;
        },
        context: ExecutionContext,
      ) => {
        if ((input.scope === "department") !== !!input.departmentId)
          throw new WorkspaceError("invalid_input", "Only department types need a department.");
        const access = await libraryAccess(services, context, true);
        if (!access.manages(input))
          throw new WorkspaceError("forbidden", "You cannot manage templates for that audience.");
        const record = {
          id: randomUUID(),
          workspace: context.workspace,
          name: title(input.name),
          kind: input.kind,
          scope: input.scope,
          ...(input.departmentId ? { departmentId: input.departmentId } : {}),
          archived: input.archived ?? false,
          position: input.position ?? 100,
          version: 1,
          ...(input.defaultCategory ? { defaultCategory: input.defaultCategory } : {}),
          ...(input.starterIds?.length ? { starterIds: input.starterIds } : {}),
        };
        await services.repository.atomically(async (store) => {
          await checkAssignments(store, record);
          await store.createTemplateType(record);
        });
        await changed(context, record, "created");
        return publicType(record);
      },
    } as Capability,
    {
      definition: {
        ...write,
        id: "office.template.type.update",
        idempotent: true,
        acts: [{ act: "edit", resource: "office.template", target: "id" }],
        description:
          "Renames, orders, retires or restores a template type. Retiring hides all its templates without deleting their versions or changing existing copies.",
        input: {
          type: "object",
          required: ["id", "expectedVersion"],
          additionalProperties: false,
          properties: {
            name,
            position,
            starterIds,
            id: { type: "string", minLength: 1, description: "Type id." },
            expectedVersion: { type: "integer", minimum: 1, description: "Last version read." },
            archived: { type: "boolean", description: "Hide or restore the type and its published templates." },
          },
        },
        output: typeSchema,
      },
      run: async (
        input: {
          id: string;
          expectedVersion: number;
          name?: string;
          position?: number;
          starterIds?: string[];
          archived?: boolean;
        },
        context: ExecutionContext,
      ) => {
        const access = await libraryAccess(services, context, true);
        const current = access.writable(input.id)!;
        if (current.version !== input.expectedVersion) return templateConflict();
        const next = {
          ...current,
          name: title(input.name ?? current.name),
          position: input.position ?? current.position,
          archived: input.archived ?? current.archived,
          version: current.version + 1,
        };
        if (input.starterIds) {
          if (input.starterIds.length) next.starterIds = input.starterIds;
          else delete next.starterIds;
        }
        await services.repository.atomically(async (store) => {
          await checkAssignments(store, next);
          if (!(await store.updateTemplateType(next, current.version))) return templateConflict();
        });
        await changed(
          context,
          next,
          current.archived === next.archived ? "updated" : next.archived ? "retired" : "restored",
        );
        return publicType(next);
      },
    } as Capability,
  ];
}
