import type { Availability, CapabilityDefinition } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { ErrorGuidance } from "@open-workspace/core/errors";
import type { WorkspaceFile } from "@open-workspace/core/files";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { UniverInstanceType } from "@univerjs/core";
import type { ToolKit } from "./kit.ts";

/*
 * What the document tools' definitions share: the kinds of file they work on, the parts of their schemas every tool
 * has, and how a capability of this module is made.
 */

/** The kinds of file the Univer editors make, as the page's apps name them (modules/office/client). */
export const kinds = {
  sheet: UniverInstanceType.UNIVER_SHEET,
  doc: UniverInstanceType.UNIVER_DOC,
  smartdoc: UniverInstanceType.UNIVER_DOC,
  slide: UniverInstanceType.UNIVER_SLIDE,
  base: UniverInstanceType.UNIVER_BASE,
  board: UniverInstanceType.UNIVER_BOARD,
} as const;
export type OfficeKind = keyof typeof kinds;
export const editorKinds = Object.keys(kinds) as OfficeKind[];

/** File kinds supported by generation tools, including previews without a saved target. */
export const generationTargets = {
  sheet: ["sheet"],
  doc: ["doc", "smartdoc"],
  slide: ["slide"],
  image: ["doc", "smartdoc", "slide"],
} as const satisfies Record<string, readonly OfficeKind[]>;

const common = ["kind", "name", "folder"];
export const creationInputs: Record<OfficeKind, readonly string[]> = {
  sheet: [...common, "rows", "decimalPlaces", "brief"],
  doc: [...common, "text", "brief"],
  smartdoc: [...common, "text", "brief"],
  slide: [...common, "slides", "brief"],
  base: [...common, "base"],
  board: common,
};

/** Reject a cross-editor payload before either creating a file or accepting an asynchronous job. */
export function checkCreationInput(input: Record<string, unknown>) {
  const kind = input.kind as OfficeKind;
  if (!Object.hasOwn(creationInputs, kind)) throw new WorkspaceError("invalid_input", "Choose a listed editor kind.");
  const allowed = creationInputs[kind];
  const fields = Object.keys(input).filter((key) => input[key] !== undefined && !allowed.includes(key));
  if (fields.length)
    throw new WorkspaceError("invalid_input", `A ${kind} file cannot start with ${fields.join(", ")}.`, {
      detail: { fields, kind, allowed: { fields: [...allowed] } },
      retryable: false,
      hint:
        kind === "base"
          ? "Keep kind base. Send base.fields and base.records using field names. Omit rows and decimalPlaces."
          : `Keep kind ${kind} and use only ${allowed.join(", ")}. Omit content to create an empty file.`,
    });
  if (input.decimalPlaces !== undefined && (!Array.isArray(input.rows) || !input.rows.length)) {
    throw new WorkspaceError("invalid_input", "A decimal format needs sheet rows.", {
      detail: { fields: ["decimalPlaces", "rows"], kind },
      retryable: false,
      hint: "Provide sheet rows or omit decimalPlaces.",
    });
  }
}

/** What a tool refuses because of what it was given: the caller's to fix, and said so. */
export class ToolInputError extends Error {
  readonly guidance: ErrorGuidance;
  constructor(message: string, guidance: ErrorGuidance = {}) {
    super(message);
    this.guidance = guidance;
  }
}

export const present = (value: string | undefined) => (value?.trim() ? value : undefined);
export const id = {
  type: "string",
  description:
    "Find the file by name with drive.file.lookup and use its id. Confirm the kind and folder if more than one file matches.",
};

const base = {
  version: 1,
  module: "office",
  channels: ["http", "mcp", "cli", "automation"],
  execution: "inline",
  openWorld: false,
} as const;
export const query = {
  ...base,
  kind: "query",
  effect: "none",
  idempotent: true,
  requires: { scopes: ["read"] },
} as const;
export const command = { ...base, kind: "command", effect: "write", requires: { scopes: ["write"] } } as const;

/** Whether the packages that run Univer without a page are installed. A server whose packages predate them still starts. */
function headlessAvailability(): Availability {
  try {
    import.meta.resolve("@univer-cli/headless-univer");
    return { state: "ready" };
  } catch {
    return {
      state: "not_configured",
      reason: "The packages for working on documents are not installed. Run `pnpm install` and start the server again.",
    };
  }
}

/** A capability of this module. What the helpers refuse is the caller's to fix. */
export function capability<Input>(
  definition: CapabilityDefinition,
  run: (input: Input, context: ExecutionContext) => Promise<unknown>,
): Capability {
  return {
    definition,
    availability: headlessAvailability,
    async run(input, context) {
      try {
        return await run(input as Input, context);
      } catch (error) {
        if (error instanceof ToolInputError) throw new WorkspaceError("invalid_input", error.message, error.guidance);
        throw error;
      }
    },
  };
}

/** One declaration for discovery, queue admission and the permission-checked file opened by the worker. */
export function forFiles(kit: Pick<ToolKit, "fileOf">, ...targetKinds: OfficeKind[]) {
  return function fileTool<Input extends { id: string }>(
    definition: CapabilityDefinition,
    run: (input: Input, context: ExecutionContext, file: WorkspaceFile) => Promise<unknown>,
  ): Capability {
    return capability<Input>({ ...definition, targetKinds }, async (input, context) =>
      run(input, context, await kit.fileOf(context, input.id, ...targetKinds)),
    );
  };
}
