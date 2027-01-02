import { createHash, timingSafeEqual } from "node:crypto";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { readPage } from "@open-workspace/server-core/agent-access";
import { textCost } from "@open-workspace/server-core/models";
import { capability, query, ToolInputError } from "./define.ts";

const manifest = JSON.parse(readFileSync(new URL("../../cli-guides/manifest.json", import.meta.url), "utf8")) as {
  revision: string;
  hashes: Record<string, string>;
};

// Headings select unchanged passages from the CLI release. Never read a directory
// or allow a model-supplied path to resolve outside the pinned manifest.
const sections = {
  core: ["Required reading before editing", "Finish the task"],
  board: ["Start with the task", "Choose an explicit layout plan", "Verify in proportion to the change"],
  sheet: ["Values", "Styles", "Formulas"],
  doc: ["Model essentials", "Inspect and verify"],
  slide: ["Task routing", "Multi-page deck workflow", "SVG is the generation path", "Visual verification"],
  base: ["Core contracts", "Verify"],
  embed: [],
  "cross-unit-formula": [],
} as const;
type Unit = keyof typeof sections;
interface Request {
  unit: Unit;
  resource?: string;
  query?: string;
  offset?: number;
  limit?: number;
  start?: boolean;
}

const guidesRoot = new URL("../../cli-guides/", import.meta.url);
const verifiedGuides = new Map<string, string>();

/** Reads a guide under `root` only when listed in `hashes`, contained within `root`, and matching its SHA-256 digest. */
export async function loadPinnedGuide(root: URL, hashes: Record<string, string>, name: string): Promise<string> {
  if (!Object.hasOwn(hashes, name))
    throw new ToolInputError("Unknown CLI reference. Read the unit SKILL.md for available references.");
  const target = new URL(name, root);
  if (target.protocol !== root.protocol || !target.href.startsWith(root.href)) {
    throw new ToolInputError("Unknown CLI reference. Read the unit SKILL.md for available references.");
  }
  const bytes = await readFile(target);
  const actual = createHash("sha256").update(bytes).digest();
  const digest = hashes[name];
  const expected = /^[0-9a-f]{64}$/i.test(digest) ? Buffer.from(digest, "hex") : Buffer.alloc(0);
  if (expected.length !== actual.length || !timingSafeEqual(actual, expected)) {
    throw new Error(`CLI guide SHA-256 mismatch for ${name}.`);
  }
  return bytes.toString("utf8");
}

async function load(unit: Unit, resource: string) {
  const name = unit + "/" + resource;
  const cached = verifiedGuides.get(name);
  if (cached !== undefined) return cached;
  const text = await loadPinnedGuide(guidesRoot, manifest.hashes, name);
  verifiedGuides.set(name, text);
  return text;
}

function excerpt(source: string, heading?: string) {
  const section = heading
    ? source.split(/^## /m).find((part) => part.startsWith(heading + "\n"))
    : source.replace(/^---\n[\s\S]*?\n---\n/, "");
  if (!section) return "";
  const blocks = section
    .trim()
    .replace(/```[\s\S]*?```/g, "")
    .split(/\n\n+|\n(?=- )/);
  // Keep whole paragraphs. Skip local command examples and reference directories.
  const selected = [];
  for (const block of blocks) {
    if (block.startsWith("```") || block.startsWith("|") || block.startsWith("### ")) break;
    if (textCost([...selected, block].join("\n\n")) > 280) {
      for (const sentence of block.split(/(?<=\.)\s+(?=[A-Z])/)) {
        if (textCost([...selected, sentence].join("\n\n")) > 280) break;
        selected.push(sentence);
      }
      break;
    }
    selected.push(block);
  }
  return selected.length ? (heading ? "## " : "") + selected.join("\n\n") : "";
}

export async function readCliGuide({ unit, resource = "SKILL.md", start, ...page }: Request) {
  if (!Object.hasOwn(sections, unit)) throw new ToolInputError("Unknown CLI skill.");
  const text = await load(unit, resource);
  const source = unit + "/" + resource;
  const meta = { source, revision: manifest.revision };
  if (start) {
    const entry = resource === "SKILL.md" ? text : await load(unit, "SKILL.md");
    // The Workspace applies Markdown directly. Do not send local compiler,
    // worktree or Typst steps as executable instructions for either layout.
    if (unit === "doc" && resource === "references/markdown.md") {
      const authoring = excerpt(text, "Source and native structure");
      const columns = text.match(/^::::columns\{[^\n]*\}[\s\S]*?^::::$/m)?.[0];
      const items = [authoring, columns ?? ""].filter(Boolean);
      return { ...meta, items };
    }
    // The Facade stores option IDs. This adapter resolves the caller's option names itself.
    // Keep the unabridged, versioned CLI pages available through ordinary paged reads.
    if (unit === "base") {
      return {
        ...meta,
        items: [
          "Workspace smart tables use kind base. Create a base with base.fields and base.records. The first field is text. Select fields take option names as strings. In records use values keyed by field name and supply the option name or list of names. The adapter resolves native option IDs.",
          "Read with office.base.read. Verify types, options, exact values, total and record IDs. Follow hasMore using offset. Use office.base.write with the existing record ID to update, omit it only to insert. Use office.base.reshape for fields and options. Only field types listed by the current tool are writable. Never use sheet rows, cell ranges, merged cells, frozen panes or spreadsheet formulas on a base.",
        ],
      };
    }
    const headings = sections[unit];
    const items = headings.length ? headings.map((title) => excerpt(entry, title)) : [excerpt(entry)];
    if (resource !== "SKILL.md") items.push(resource + "\n" + excerpt(text));
    return { ...meta, items: items.filter(Boolean) };
  }
  // Keep adjacent paragraphs together for literal searches across line breaks.
  return { ...meta, ...(await readPage({ [source]: async () => [{ text }] }, { ...page, source })) };
}

export const cliGuide = capability<Request>(
  {
    ...query,
    id: "office.skill.read",
    acts: [{ act: "read", resource: "workspace.skill" }],
    description:
      "Read the installed Univer CLI skill or one linked reference. Search by literal English query, then repeat the same request with offset=next. Omit query to read in order.",
    input: {
      type: "object",
      required: ["unit"],
      additionalProperties: false,
      properties: {
        unit: { type: "string", enum: Object.keys(sections) },
        resource: {
          type: "string",
          description: "SKILL.md (default) or a linked path such as references/flow-state.md.",
        },
        query: { type: "string", maxLength: 160 },
        offset: { type: "integer", minimum: 0 },
        limit: { type: "integer", minimum: 1, maximum: 20 },
        start: { type: "boolean", description: "Initial task and verification excerpts only." },
      },
    },
    output: {
      type: "object",
      properties: {
        source: { type: "string" },
        revision: { type: "string" },
        items: { type: "array", items: { type: "string" } },
        next: { type: "integer" },
      },
    },
  },
  readCliGuide,
);
