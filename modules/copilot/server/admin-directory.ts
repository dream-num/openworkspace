import { privilegeCoversSettingKey } from "@open-workspace/core/admin-roles";
import type { JsonSchema } from "@open-workspace/core/capability";
import type { ConfigDefinition, EffectiveSetting } from "@open-workspace/core/configuration";
import type { ExecutionContext } from "@open-workspace/core/context";
import { ADMIN_SETTING_KEY_PATTERN } from "@open-workspace/core/surface";
import type { AdminPrivilegeService } from "@open-workspace/server-core/admin-roles";
import { contextRecords, words } from "@open-workspace/server-core/agent-access";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import { textCost } from "@open-workspace/server-core/models";
import type { ServerSkillForRun } from "./skills.ts";

export const adminReaders = ["admin.setting.list", "admin.context.explainSetting", "workspace.skills.get"];

export const adminGuide = [
  "The Admin directory covers settings across modules. The current page and suggestions are hints, never evidence of state.",
  "A follow-up without a new subject refers to fromPreviousQuestion. For a missing entry point give the exact menu path and control from that suggestion directly. Skip further searches when the destination is known.",
  "Prefer relevant matches on the open panel, then page, menu group, section and all Admin. A better match elsewhere wins. When suggestions miss, use admin_setting_list with a few relevant keywords together. For page names search read_workspace_context source admin with a literal keyword. Other controls have their own read tools. A miss cannot establish absence.",
  'For current state call admin_context_explainSetting once with key and scope. Set scope to "organization" unless another level was requested. Use effectiveValue, never infer it from related features or past answers. Only suggest supportedScopes.',
  "Use valueDetails for structured rules. Distinguish a policy from an individual's access or activity. For missing setup steps or unexplained values read the listed guide via workspace_skills_get once. For more pages use its returned source and next offset. Stop once the question is answered.",
  "For a setting question answer in at most three short steps unless more detail was requested. Lead with the result and clickable [menu path](href) from the destination. Give the next click. For setup include both administrator and end-user steps where applicable. Use visible labels in the user's language. Skip preambles, internal keys, raw codes and unrelated options. Clarify ambiguity or say what remains unverified.",
].join(" ");

/** Search and paging are local to the conversation. Only scope fields go through the capability. */
export function settingSearch(input: JsonSchema) {
  return {
    ...input,
    required: [],
    properties: {
      ...(input.properties as Record<string, unknown>),
      query: {
        type: "string",
        maxLength: 200,
        description: "Search setting keys, labels and descriptions. Combine keywords to narrow the results.",
      },
      limit: {
        type: "integer",
        minimum: 1,
        maximum: 20,
        description: "Maximum settings on the first page. Continue with the returned source and next offset.",
      },
    },
  };
}

export function settingRequest(given: unknown) {
  const { query, limit, ...target } = given as Record<string, unknown>;
  return {
    target: { scope: "organization", ...target },
    query: typeof query === "string" ? query.trim() : "",
    limit: typeof limit === "number" ? limit : undefined,
  };
}

type ListedSetting = ConfigDefinition & { effective: EffectiveSetting; own?: { version: number } };

type Destination = { title: string; href: string };
type Entry = Partial<Destination> & {
  key?: string;
  label?: string;
  description?: string;
  translation?: string;
  guides?: string[];
};

const settingKey = new RegExp(ADMIN_SETTING_KEY_PATTERN);

/** Page hints are untrusted surface data. They can locate a setting, never supply its value or grant access. */
function destinations(rows: unknown, surface: string) {
  const pages: Destination[] = [];
  const paths = new Map<string, string[]>();
  const route = surface.split("?")[0];
  let current: Destination | undefined;
  const modules = new Map<string, Destination>();
  const settings = new Map<string, Destination>();
  if (Array.isArray(rows)) {
    for (const row of rows) {
      if (
        !Array.isArray(row?.path) ||
        !row.path.length ||
        row.path.length > 4 ||
        !row.path.every((part: unknown) => typeof part === "string" && part.length > 0 && part.length <= 160) ||
        typeof row.href !== "string" ||
        !/^#\/admin\/(?:p\/)?[a-z][\w.-]*(?:\/[\w.-]+)?$/u.test(row.href)
      )
        continue;
      const page = { title: row.path.join(" › "), href: row.href };
      paths.set(row.href, row.path);
      if ((route === row.href || route.startsWith(row.href + "/")) && row.href.length > (current?.href.length ?? 0))
        current = page;
      pages.push(page);
      if (Array.isArray(row.modules))
        for (const id of row.modules) if (typeof id === "string" && settingKey.test(id)) modules.set(id, page);
      if (Array.isArray(row.keys))
        for (const key of row.keys) if (typeof key === "string" && settingKey.test(key)) settings.set(key, page);
    }
  }
  const here = current && paths.get(current.href);
  const proximity = (entry: Entry) => {
    const path = entry.href && paths.get(entry.href);
    if (!here || !path) return 0;
    let shared = 0;
    while (shared < here.length && here[shared] === path[shared]) shared++;
    return shared;
  };
  return { pages, current, proximity, forKey: (key: string) => settings.get(key) ?? modules.get(key.split(".")[0]) };
}

/** Use the same organization scope and privilege prefixes as Admin. No configuration values are resolved here. */
export async function visibleDefinitions(
  context: ExecutionContext,
  registry: CapabilityRegistry,
  configuration: Pick<ConfigurationService, "definitions">,
  privileges?: Pick<AdminPrivilegeService, "settingPrefixesFor">,
): Promise<ConfigDefinition[]> {
  const id = "admin.setting.list";
  if ((await registry.check(id, { scope: "organization" }, context)).refusal) return [];
  const prefixes = (await privileges?.settingPrefixesFor(context, { scope: "organization" })) ?? [];
  const deployment = context.scopes.includes("admin");
  return configuration
    .definitions()
    .filter(
      (definition) =>
        (deployment || definition.scopes.includes("organization")) &&
        privilegeCoversSettingKey({ settingPrefixes: prefixes }, definition.key),
    );
}

/** Common words in the directory carry less weight than terms identifying a small group of settings. */
function rankedEntries<T extends Entry>(rows: T[], prompt: string, previous = "", selected?: string) {
  const question = prompt.toLowerCase();
  const prior = previous.toLowerCase();
  const terms = words(question);
  const earlier = words(prior);
  const frequencies = new Map<string, number>();
  const matches = rows.map((row) => {
    const names = words([row.key?.replace(/([a-z])([A-Z])/g, "$1 $2"), row.label, row.title].join(" "));
    const body = words([row.description, row.translation].join(" "));
    const hits = new Map<string, number>();
    for (const term of [...names, ...body]) {
      if (!terms.has(term) && !earlier.has(term)) continue;
      if (!hits.has(term)) frequencies.set(term, (frequencies.get(term) ?? 0) + 1);
      hits.set(term, names.has(term) ? 2 : 1);
    }
    return { row, hits };
  });
  const weight = (count: number) => Math.log(1 + rows.length / count);
  const rare = weight(1);
  return matches.map(({ row, hits }) => {
    let current = 0;
    let context = 0;
    let named = false;
    for (const [term, boost] of hits) {
      const value = boost * weight(frequencies.get(term)!);
      if (terms.has(term)) {
        current += value;
        if (boost > 1) named = true;
      }
      if (earlier.has(term)) context += value;
    }
    const key = row.key?.toLowerCase();
    if (key && question.includes(key)) current += 10 * rare;
    if (key && prior.includes(key)) context += 10 * rare;
    const rank = current + (selected && row.key === selected ? rare : 0);
    return { row, rank, context, specific: named || rank >= 2 * rare };
  });
}

/** Rank across the whole admitted directory before taking a small preview. All rows remain pageable. */
export function adminDirectory(
  definitions: ConfigDefinition[],
  skills: ServerSkillForRun[],
  options: {
    navigation: unknown;
    surface: string;
    locale: string;
    prompt: string;
    previous?: string;
    selected?: string;
    valueReaders?: ReadonlyMap<string, (value: unknown) => unknown>;
  },
) {
  const { navigation, surface, locale, prompt, previous, selected } = options;
  const links = destinations(navigation, surface);
  const guides = new Map<string, string[]>();
  for (const skill of skills)
    for (const key of skill.settings ?? []) guides.set(key, [...(guides.get(key) ?? []), skill.name]);
  const describe = ({ key, label, description, translations }: ConfigDefinition) => {
    const local = translations?.[locale];
    return {
      key,
      ...links.forKey(key),
      label: local?.label ?? label,
      description: local?.description ?? description,
      ...(local && { translation: label + " " + description }),
      guides: guides.get(key),
    };
  };
  const rows: Entry[] = definitions.map(describe);
  rows.push(...links.pages);
  // Break ties by the shared menu path. An unrelated nearby control cannot hide a stronger global match.
  const nearby = rows.toSorted((a, b) => links.proximity(b) - links.proximity(a));
  const ranked = rankedEntries(nearby, prompt, previous, selected).toSorted((a, b) => b.rank - a.rank);
  // A weak match in a description can distract from the subject of a follow-up. Keep the rest searchable.
  const previousTopic = previous ? ranked.toSorted((a, b) => b.context - a.context)[0] : undefined;
  const preview: Entry[] = [];
  let budget = 850;
  const append = (row: Entry) => {
    const item = {
      ...row,
      translation: undefined,
      description: row.description?.slice(0, 240),
      ...(previousTopic?.context && row === previousTopic.row && { fromPreviousQuestion: true }),
    };
    const cost = textCost(JSON.stringify(item));
    if (cost > budget) return;
    budget -= cost;
    preview.push(item);
  };
  if (previousTopic && previousTopic.context > ranked[0].rank && !ranked[0].specific) {
    append(previousTopic.row);
  } else {
    const other = previousTopic?.context && !ranked.slice(0, 4).some((item) => item.rank && item === previousTopic);
    for (const { row, rank } of ranked) {
      if (!rank || preview.length === (other ? 3 : 4)) break;
      append(row);
    }
    if (other) append(previousTopic.row);
  }
  // A direct lookup can find a setting beyond the preview. Join navigation only after its normal read succeeds.
  const explain = (result: unknown) => {
    if (!result || typeof result !== "object" || !("key" in result)) return result;
    const setting = definitions.find(({ key }) => key === result.key);
    if (!setting) return result;
    const valueDetails =
      setting.type !== "secret" && "effectiveValue" in result
        ? options.valueReaders?.get(setting.key)?.(result.effectiveValue)
        : undefined;
    return { ...result, supportedScopes: setting.scopes, destination: links.forKey(setting.key), valueDetails };
  };
  // A broad search can match hundreds of settings. Use the original question to break search ties
  // and return one locale. Never match against a value, or add rows absent from the scoped read.
  const search = (output: unknown, query: string) => {
    const entries = (output as ListedSetting[]).map((setting) => Object.assign(describe(setting), { setting }));
    const literal = query.toLowerCase();
    const exact = entries.filter(({ key, label, description, translation }) =>
      [key, label, description, translation].some((field) => field?.toLowerCase().includes(literal)),
    );
    return rankedEntries(exact.length ? exact : entries, query, prompt)
      .filter(({ rank }) => exact.length || rank > 0)
      .toSorted((a, b) => b.rank - a.rank || b.context - a.context)
      .map(({ row }) => {
        const { setting, translation: _translation, ...entry } = row;
        return Object.assign(entry, {
          effective: setting.effective,
          supportedScopes: setting.scopes,
          version: setting.own?.version,
        });
      });
  };
  return { current: links.current, preview, records: contextRecords(ranked.map(({ row }) => row)), explain, search };
}
