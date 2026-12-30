// Writes apps/desktop/api/schema: what the desktop client uses of the server's OpenAPI description, one file per
// module, and apps/desktop/api/reads.txt: which of it only reads. The client's build makes its types from these files, so a capability that changes shows itself as a
// changed file here and as an error where the client reads it (apps/desktop/DESIGN.md, "Calls").
//
// `pnpm desktop:api` after adding an id to apps/desktop/api/used/<module>.txt or changing a capability in one;
// `pnpm desktop:api --check` says what is out of date and writes nothing, as `pnpm check` does.
import { glob, mkdtemp, readdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { removeTestDirectory } from "../platform/database/src/testing/directory.ts";

const root = fileURLToPath(new URL("..", import.meta.url));
const api = join(root, "apps/desktop/api");
type Schema = { [key: string]: unknown };
interface Described {
  paths: Record<
    string,
    { post?: { parameters?: { name?: string }[]; requestBody?: Content; responses?: Record<string, Content> } }
  >;
}
interface Content {
  content?: Record<string, { schema?: Schema }>;
}

/** The description of a server that keeps the accounts itself: one that signs people in elsewhere has no capabilities for passwords. */
export async function description(): Promise<Described> {
  const { compose } = await import("../apps/api/src/server.ts");
  const { readConfig } = await import("../platform/server-core/src/config.ts");
  const data = await mkdtemp(join(tmpdir(), "workspace-desktop-api-"));
  try {
    const server = await compose(
      readConfig({
        WORKSPACE_DATA: data,
        WORKSPACE_AUTH: "accounts",
        WORKSPACE_URL: "http://127.0.0.1:4999",
        WORKSPACE_WORKER: "off",
        WORKSPACE_EXCHANGE_UNIT_RUNTIME: "in-process",
      }),
    );
    try {
      const response = await server.app.inject({ method: "GET", url: "/workspace-api/openapi.json" });
      if (response.statusCode !== 200) throw new Error(`The description answered HTTP ${response.statusCode}.`);
      return response.json();
    } finally {
      await server.close();
    }
  } finally {
    removeTestDirectory(data);
  }
}

/** What the types need of a schema: its shape. Words and limits stay with the server, which checks them. */
const KEPT = ["type", "required", "enum", "const", "nullable"];
function shape(schema: Schema | undefined): Schema {
  if (!schema || typeof schema !== "object") return {};
  const out: Schema = {};
  for (const key of KEPT) if (schema[key] !== undefined) out[key] = schema[key];
  // What an enumeration holds is the server's to extend; its type is all the client keeps.
  if (Array.isArray(out.enum)) {
    // One that may also be nothing often says so only by holding null.
    const held = typeof out.enum.find((value) => value !== null);
    out.type ??= out.enum.includes(null) ? [held, "null"] : held;
    delete out.enum;
  }
  if (out.const !== undefined) {
    out.type ??= typeof out.const;
    delete out.const;
  }
  if (schema.properties)
    out.properties = Object.fromEntries(
      Object.entries(schema.properties).map(([name, value]) => [name, shape(value as Schema)]),
    );
  if (schema.items) out.items = shape(schema.items as Schema);
  if (schema.additionalProperties && typeof schema.additionalProperties === "object")
    out.additionalProperties = shape(schema.additionalProperties as Schema);
  for (const key of ["oneOf", "anyOf", "allOf"]) {
    if (Array.isArray(schema[key])) out[key] = (schema[key] as Schema[]).map(shape);
  }
  return out;
}

/**
 * What the client's list of capabilities asks for and this server has not, and with `check` each file that is out of
 * date; without it the files are written.
 */
export async function desktopApi(described: Described, check: boolean): Promise<string[]> {
  const problems: string[] = [];
  const called = new Set<string>();
  for (const file of (await readdir(join(api, "used"))).filter((name) => name.endsWith(".txt")).sort()) {
    const module = file.slice(0, -4);
    const ids = (await readFile(join(api, "used", file), "utf8"))
      .split("\n")
      .map((line) => line.replace(/#.*/, "").trim())
      .filter(Boolean);
    const capabilities = ids.flatMap((id) => {
      const route = described.paths[`/workspace-api/capabilities/${id}`]?.post;
      if (!route || !id.startsWith(`${module}.`) || ids.indexOf(id) !== ids.lastIndexOf(id)) {
        problems.push(
          `apps/desktop/api/used/${file}: ${id} is ${!route ? "no capability of this server" : id.startsWith(`${module}.`) ? "named twice" : "of another module"}`,
        );
        return [];
      }
      called.add(id);
      return [
        {
          id,
          input: shape(route.requestBody?.content?.["application/json"]?.schema),
          output: shape(route.responses?.["200"]?.content?.["application/json"]?.schema),
        },
      ];
    });
    const text = `[\n${capabilities.map((capability) => JSON.stringify(capability)).join(",\n")}\n]\n`;
    const path = join(api, "schema", `${module}.json`);
    if (text === (await readFile(path, "utf8").catch(() => ""))) continue;
    if (check)
      problems.push(`apps/desktop/api/schema/${module}.json is not what the server describes: run pnpm desktop:api`);
    else {
      await writeFile(path, text);
      console.log(`schema/${module}.json: ${capabilities.length} capabilities`);
    }
  }
  for await (const [, source] of sources()) for (const id of namedAlone(source)) called.add(id);
  const reads = [...called].filter((id) => isRead(described, id)).sort();
  for (const line of (await readFile(join(api, "not-kept.txt"), "utf8")).split("\n")) {
    const id = line.replace(/#.*/, "").trim().split(/\s+/)[0];
    if (id && !reads.includes(id))
      problems.push(`apps/desktop/api/not-kept.txt: ${id} is no read that the client uses`);
  }
  const text = `${reads.join("\n")}\n`;
  if (text !== (await readFile(join(api, "reads.txt"), "utf8").catch(() => ""))) {
    if (check) problems.push("apps/desktop/api/reads.txt is not what the server describes: run pnpm desktop:api");
    else {
      await writeFile(join(api, "reads.txt"), text);
      console.log(`reads.txt: ${reads.length} capabilities that only read`);
    }
  }
  return problems;
}

/**
 * Whether a capability only reads. The description gives a command an `Idempotency-Key`, and a query none
 * (`capabilityDocumentation` of protocols/http). The client may keep the answer of a read and show it without a network.
 */
export function isRead(described: Described, id: string): boolean {
  const route = described.paths[`/workspace-api/capabilities/${id}`]?.post;
  return route !== undefined && !(route.parameters ?? []).some((parameter) => parameter.name === "Idempotency-Key");
}

/** Every source of the client, by its path in apps/desktop. */
async function* sources(): AsyncGenerator<[string, string]> {
  for await (const file of glob("**/src/**/*.rs", { cwd: join(root, "apps/desktop"), exclude: ["target"] })) {
    yield [file, await readFile(join(root, "apps/desktop", file), "utf8")];
  }
}
/** The capabilities one source of the client calls by a name of its own, without the generated type. */
function namedAlone(source: string): string[] {
  const ids = [...source.matchAll(/(?:\bconst ID: &'static str = |\bcall_value\(\s*)"([a-z][A-Za-z0-9.]*)"/g)].map(
    ([, id]) => id!,
  );
  return [...new Set(ids)];
}

/**
 * The names in one source of the client that it waits for and no event begins with. A view with such a name compiles,
 * and never reads again when something changed.
 */
export function unheard(source: string, events: readonly string[]): string[] {
  const names = (lists: Iterable<RegExpMatchArray>, name: RegExp) =>
    [...lists].flatMap(([, list]) => [...list!.matchAll(name)].map(([, found]) => found!));
  const named = [
    ...names(source.matchAll(/\bfollow\(\s*&\[([^\]]*)\]/g), /"([a-z.]+)"/g),
    ...names(source.matchAll(/\bevent\.kind(?:\.starts_with\(|\.strip_prefix\(| == )("[^"]*")/g), /"([a-z.]+)"/g),
    // A list that is chosen first, or compared with later. Lists of other things have such names too, without a dot at the end.
    ...names(source.matchAll(/\b(?:let (?:kinds|begins)|const FOLLOWS)\b([^;]*);/g), /"([a-z.]+\.)"/g),
  ];
  return [...new Set(named)].filter((name) => !events.some((event) => event.startsWith(name)));
}
/** Those of them that no server has. */
export function unanswered(source: string, capabilities: ReadonlySet<string>): string[] {
  return namedAlone(source).filter((id) => !capabilities.has(id));
}
export async function desktopFollows(events: readonly string[], described: Described): Promise<string[]> {
  const problems: string[] = [];
  const capabilities = new Set(
    Object.keys(described.paths).map((path) => path.replace("/workspace-api/capabilities/", "")),
  );
  for await (const [file, source] of sources()) {
    for (const name of unheard(source, events)) {
      problems.push(`apps/desktop/${file}: follows ${name}, and no event of this server begins so`);
    }
    for (const id of unanswered(source, capabilities)) {
      problems.push(`apps/desktop/${file}: calls ${id}, and this server has no such capability`);
    }
  }
  return problems.sort();
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const given = process.argv.find((argument) => argument.endsWith(".json"));
  const described: Described = given ? JSON.parse(await readFile(given, "utf8")) : await description();
  const problems = await desktopApi(described, process.argv.includes("--check"));
  for (const problem of problems) console.error(problem);
  process.exit(problems.length ? 1 : 0);
}
