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

export const adminReaders = [
  "chat.pushaudience.inspect",
  "admin.setting.list",
  "admin.context.explainSetting",
  "workspace.skills.get",
];

export const adminGuide = [
  "The Admin directory covers settings across modules. The current page and suggestions are hints, never evidence of state.",
  "Use the latest message to decide what to do. A follow-up without a new subject refers to fromPreviousQuestion. If the user still cannot find it, repeat the clickable destination and identify the section on that page. When only the location is requested and a suggestion supplies the destination, answer immediately with the linked path and next click. No tools, status checks or troubleshooting in that case.",
  "For service account (bot) notifications use chat_pushaudience_inspect with the exact service account name or ID stated by the user. An explicit name always takes precedence over the open page. Use selectedServiceAccountId only for an unnamed reference to the current bot. Verify that the returned name matches the requested account before requesting approval. If ambiguous, ask for clarification and stop without proposing a change. Pass department or user when known. Check active and writable, targetCovered, exclusions and scope. Report before and after counts. With organization=false never infer access outside delegated rules. Only for an explicit change request call chat_pushaudience_adjust with enabled true or false and one target, wait for human approval and inspect again. Do not offer credentials. Group messages require the group owner to open the chat, Manage members, Service account messages. Phone push and private service notifications are separate.",
  "Copy the exact title and href of the best visible destination. Prefer a specific tab over a related policy. For organization setup, point to the service's management page. Allowing members to add personal connections does not add a connection for the organization. Use only supplied links. A guide name is not a URL. Never invent a field name or substitute a related setting. For a location question give just the linked path if the next control is unknown. Only report the current state when asked. If the requested task has no matching visible destination, say you cannot verify an entry for this user. Never link to a different task or speculate about disabled modules. For installation-wide operations such as server licensing, direct organization administrators to the deployment administrator.",
  "Prefer relevant matches on the open panel, then page, menu group, section and all Admin. A better match elsewhere wins. When suggestions miss, use admin_setting_list with a few relevant keywords together. For page names search read_workspace_context source admin with a literal keyword. Other controls have their own read tools. A miss cannot establish absence.",
  'For current state call admin_context_explainSetting once with key and scope. Set scope to "organization" unless another level was requested. Use effectiveValue, never infer it from related features or past answers. Only suggest supportedScopes.',
  "Use valueDetails for structured rules. A setting's scope identifies where it is saved. Its audience can be narrower. A policy is not evidence of individual access or activity. Never delegate work just because a program was mentioned. For missing setup steps or unexplained values read the listed guide via workspace_skills_get once. For more pages use its returned source and next offset. Stop once the question is answered.",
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

type Destination = { title: string; href: string; aliases?: string };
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
      const aliases = typeof row.aliases === "string" && row.aliases.length <= 200 ? row.aliases : undefined;
      pages.push({ ...page, aliases });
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

// These terms ask for directions. A coincidental match in a section name,
// alias or description must not replace the subject of an Admin follow-up.
const navigationWords = words(
  "入口 设置 找不到 看不到 搜不到 哪里 哪儿 在哪 路径 位置 菜单 find where settings menu path",
);

// General tool search discards words shorter than four letters. Registered acronyms
// such as SSO and MCP are precise Admin queries, including next to CJK text.
function adminTerms(text: string, query = false) {
  const terms = words(text);
  if (query) for (const word of navigationWords) terms.delete(word);
  for (const token of text.match(/[a-zA-Z0-9]+/g) ?? []) {
    if (token.length >= 2 && token.length <= 3 && (query || /^[A-Z][A-Z0-9]+$/.test(token)))
      terms.add(token.toLowerCase());
  }
  return terms;
}

/** Common words in the directory carry less weight than terms identifying a small group of settings. */
function rankedEntries<T extends Entry>(rows: T[], prompt: string, previous: string[] = [], selected?: string) {
  const questions = [prompt, ...previous].map((text) => ({ text: text.toLowerCase(), terms: adminTerms(text, true) }));
  const vocabulary = new Set(questions.flatMap(({ terms }) => [...terms]));
  const frequencies = new Map<string, number>();
  const matches = rows.map((row) => {
    const names = adminTerms(
      [row.key?.replace(/([a-z])([A-Z])/g, "$1 $2"), row.label, row.title, row.aliases].join(" "),
    );
    const body = words([row.description, row.translation].join(" "));
    const hits = new Map<string, number>();
    for (const term of [...names, ...body]) {
      if (!vocabulary.has(term)) continue;
      if (!hits.has(term)) frequencies.set(term, (frequencies.get(term) ?? 0) + 1);
      hits.set(term, names.has(term) ? 2 : 1);
    }
    return { row, hits };
  });
  const weight = (count: number) => Math.log(1 + rows.length / count);
  const rare = weight(1);
  return matches.map(({ row, hits }) => {
    const key = row.key?.toLowerCase();
    const [current, ...earlier] = questions.map(({ text, terms }) => {
      let rank = key && text.includes(key) ? 10 * rare : 0;
      let named = false;
      for (const [term, boost] of hits) {
        if (!terms.has(term)) continue;
        rank += boost * weight(frequencies.get(term)!);
        if (boost > 1) named = true;
      }
      return { rank, specific: named || rank >= 2 * rare };
    });
    if (selected && row.key === selected) current.rank += rare;
    return { row, ...current, earlier };
  });
}

// A named destination can answer a request for directions on its own.
// Keep the other suggestions and live readers for state and mixed questions.
function asksForLink(prompt: string) {
  if (!/哪里|哪儿|在哪|入口|路径|链接|\b(?:where|which menu|direct link)\b/iu.test(prompt)) return false;
  return !/当前|现在|核实|查一下|是否|有没有|多少|哪些|状态|生效|了[吗没]|\b(?:current|check|verify|whether|how many|status|enabled|disabled|value)\b/iu.test(
    prompt,
  );
}

function namesDestination(row: Entry, prompt: string) {
  if (row.key || !row.aliases) return false;
  const text = prompt.toLowerCase();
  const aliases = row.aliases.split(/\s+/u);
  return aliases.some((word, index) => {
    if (word.length >= 3 && /\p{Script=Han}/u.test(word)) return text.includes(word);
    if (/^[A-Z][A-Z0-9]{2,}$/.test(word)) return text.match(/[a-z0-9]+/g)?.includes(word.toLowerCase());
    // A single common word such as "model" is not a specific destination.
    return index > 0 && text.includes((aliases[index - 1] + " " + word).toLowerCase());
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
    previous: string[];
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
  // Scan newest first. Several short follow-ups can refer to the same subject. A new
  // specific question supersedes it, while an incidental description match does not.
  let previousTopic: { row: Entry; rank: number } | undefined;
  for (const index of previous.keys()) {
    let best: (typeof ranked)[number] | undefined;
    for (const item of ranked) {
      if (item.earlier[index].rank > (best?.earlier[index].rank ?? 0)) best = item;
    }
    if (!best) continue;
    const { rank, specific } = best.earlier[index];
    if (specific || rank > (previousTopic?.rank ?? 0)) previousTopic = { row: best.row, rank };
    if (specific) break;
  }
  const preview: Entry[] = [];
  let budget = 850;
  const append = (row: Entry) => {
    const item = {
      ...row,
      aliases: undefined,
      translation: undefined,
      description: row.description?.slice(0, 240),
      ...(row === previousTopic?.row && { fromPreviousQuestion: true }),
    };
    const cost = textCost(JSON.stringify(item));
    if (cost > budget) return;
    budget -= cost;
    preview.push(item);
  };
  const best = ranked[0];
  const direct = Boolean(
    best?.specific &&
    best.rank > (ranked[1]?.rank ?? 0) &&
    asksForLink(prompt) &&
    namesDestination(best.row, prompt) &&
    !ranked.slice(1).some(({ row }) => row.href !== best.row.href && namesDestination(row, prompt)),
  );
  if (direct) {
    append(best.row);
  } else if (previousTopic && previousTopic.rank > ranked[0].rank && !ranked[0].specific) {
    append(previousTopic.row);
  } else {
    const other =
      previousTopic && !ranked.slice(0, 4).some((item) => item.rank && item.row === previousTopic.row)
        ? previousTopic.row
        : undefined;
    for (const { row, rank } of ranked) {
      if (!rank || preview.length === (other ? 3 : 4)) break;
      append(row);
    }
    if (other) append(other);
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
    return rankedEntries(exact.length ? exact : entries, query, [prompt])
      .filter(({ rank }) => exact.length || rank > 0)
      .toSorted((a, b) => b.rank - a.rank || b.earlier[0].rank - a.earlier[0].rank)
      .map(({ row }) => {
        const { setting, translation: _translation, ...entry } = row;
        return Object.assign(entry, {
          effective: setting.effective,
          supportedScopes: setting.scopes,
          version: setting.own?.version,
        });
      });
  };
  return {
    current: links.current,
    direct: direct && preview.length === 1,
    preview,
    records: contextRecords(ranked.map(({ row: { aliases: _aliases, ...row } }) => row)),
    explain,
    search,
  };
}
