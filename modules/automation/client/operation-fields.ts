import type { FlowDocument } from "@open-workspace/automation-contracts";
import type { UsableOperation } from "@open-workspace/automation-contracts/connectors";
import type { JsonSchema } from "@open-workspace/core/capability";

/** An omitted connection follows the runner. Never copy the editor's personal grant into a flow. */
export function operationInput(item: UsableOperation) {
  return {
    connector: item.connector,
    ...(item.kind === "organization" ? { connection: item.connection } : {}),
    operation: item.operation,
  };
}

export function operationId(input: Record<string, unknown>) {
  return JSON.stringify([input.connector, input.connection, input.operation]);
}

/** The step name is stable for expressions. Its operation may have changed since insertion. */
export function watchedOperation(definition: FlowDocument, name: string) {
  const first = definition.do[0]?.[name];
  const operation = first && "with" in first && first.with?.operation;
  return typeof operation === "string" ? operation : name;
}

/** Index declared fields only. Schemas from a service may be deep and need not be complete. */
export function schemaFields(schema: JsonSchema) {
  const fields: { path: string; required: boolean; type: string; hint: string; options: string[] }[] = [];
  function visit(node: JsonSchema, prefix: string, depth: number) {
    if (!node || typeof node !== "object" || depth > 3 || fields.length >= 100) return;
    if (node.items && !Array.isArray(node.items)) visit(node.items as JsonSchema, prefix + "[]", depth + 1);
    if (!node.properties || typeof node.properties !== "object") return;
    for (const [name, field] of Object.entries(node.properties as Record<string, JsonSchema>)) {
      if (fields.length >= 100) break;
      if (!field || typeof field !== "object") continue;
      const path = prefix ? prefix + "." + name : name;
      const options = Array.isArray(field.enum) ? field.enum : [field.const];
      fields.push({
        path,
        required: Array.isArray(node.required) && node.required.includes(name),
        type: [field.type]
          .flat()
          .filter((value) => typeof value === "string")
          .join(" | "),
        hint: typeof field.description === "string" ? field.description : "",
        options: options.filter((value) => ["string", "number", "boolean"].includes(typeof value)).map(String),
      });
      visit(field, path, depth + 1);
    }
  }
  visit(schema, "", 0);
  return fields;
}

export function fieldTerms(schema: JsonSchema) {
  return schemaFields(schema)
    .flatMap(({ path, options, hint }) => [path, hint, options.join(" ")])
    .join(" ");
}
