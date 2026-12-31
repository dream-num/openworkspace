import { existsSync, globSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { displayNames } from "../platform/client-core/src/i18n/display-names.ts";
import { interfaceLanguages } from "../platform/core/src/localization.ts";
import { nounParams } from "../platform/intl/src/messages.ts";

/*
 * The desktop client's texts in every language (decision 0155). The client brings English and Chinese along, and its
 * first window in all of them; the rest of a language comes from the workspace once somebody is signed in, as
 * `/desktop-texts/<language>.json`.
 *
 * Most of what the client says the page says too, in the same words, and the page is translated. So a text of the
 * client takes the page's translation where both say the same in English and in Chinese: together these two tell a verb
 * from a state and one "Open" from another. What the client alone says is translated in `apps/desktop/texts`.
 *
 * Thousands of texts the client takes from the page's catalogs when it is built, as a crate's `page.json` says, and so
 * does this. What a step of a flow is called and asks for is a file of its own, `<language>.names.json`, which the client
 * reads once somebody opens Flows.
 */

export type Texts = Record<string, string>;
/**
 * What a client reads: each text with the English it was translated from, which has to be the client's own. The English
 * is empty where the client has none, for the server says it, as what a step does.
 */
export type DesktopTexts = Record<string, [english: string, text: string]>;

/** The languages a client asks the workspace for. English and Chinese are in the client. */
export const desktopLanguages = interfaceLanguages
  .map(({ tag }) => tag)
  .filter((tag) => tag !== "en-US" && tag !== "zh-CN");

/** The files a language has: all that the client says, and the names in a flow. */
export const desktopParts = ["", "names"] as const;
export type DesktopPart = (typeof desktopParts)[number];

const CLIENT = "apps/desktop";
/** Where the first window's texts are: they are in the client in every language, for nobody is signed in there. */
export const FIRST_WINDOW = `${CLIENT}/app/texts`;
export const OWN = `${CLIENT}/texts`;
/** The settings say this of a workspace on the person's computer, and the first window while it puts one there. */
const WHILE_PUTTING = "shell.local.";
/** macOS shows these menus even before there is a workspace to supply translations. */
const SIGNED_OUT_MENU = ["shell.menu.services", "shell.menu.hide", "shell.menu.hideOthers", "shell.menu.showAll"];

/** The page's modules whose texts a part of the client shows, where they are not of the same name (`ui/src/wording.rs`). */
const related: Record<string, string[]> = {
  shell: ["localization", "identity", "notifications", "organization"],
  notices: ["notifications", "identity"],
  security: ["identity"],
  groups: ["organization"],
  todos: ["calendar"],
  files: ["drive"],
  agents: ["copilot"],
  knowledge: ["copilot"],
};

const require = createRequire(import.meta.url);
const json = (file: string): Texts => JSON.parse(readFileSync(file, "utf8"));
const flat = (text: string) => text.replace(/\s+/g, " ").trim();
const first = (id: string) => id.split(".", 1)[0];
const last = (id: string) => id.slice(id.lastIndexOf(".") + 1).toLowerCase();

/** The client's own catalogs in one of the two languages it brings along, by the folder each is in. */
export function clientTexts(root: string, language: "en" | "zh-CN") {
  const folders = globSync(`${CLIENT}/{app,shell,ui,web,apps/*}/texts/${language}.json`, { cwd: root }).sort();
  return Object.assign({}, ...folders.map((file) => json(join(root, file)))) as Texts;
}

/** The ids of what the first window says. */
export function firstWindowTexts(root: string, english = clientTexts(root, "en")): Set<string> {
  const own = Object.keys(json(join(root, FIRST_WINDOW, "en.json")));
  return new Set([...own, ...SIGNED_OUT_MENU, ...Object.keys(english).filter((id) => id.startsWith(WHILE_PUTTING))]);
}

/** Reads a catalog of the page. */
const catalogs =
  (root: string) =>
  (file: string): Texts =>
    existsSync(join(root, file)) ? (require(join(root, file)).default ?? {}) : {};

/** Everything the page and the server say, by message id, in every language. */
function pageTexts(root: string) {
  // A few ids are in a module's server too, where they say something else. The page's come last and hold.
  const sources = [
    "platform/server-core/src",
    ...globSync("modules/*/server", { cwd: root }).sort(),
    "platform/client-core/src/i18n",
    ...globSync("modules/*/client", { cwd: root }).sort(),
    ...globSync("modules/*/client/{menus,actions,inputs,events}", { cwd: root }).sort(),
    "platform/client-core/src/i18n/actions",
  ];
  const read = catalogs(root);
  const languages = new Map<string, Texts>();
  for (const { tag } of interfaceLanguages) {
    const texts: Texts = {};
    for (const source of sources) {
      const files =
        tag === "en-US"
          ? [`${source}/messages.ts`]
          : tag === "zh-CN"
            ? [`${source}/messages.zh-CN.ts`, `${source}/zh-CN.ts`]
            : [`${source}/locales/${tag}.ts`];
      for (const file of files) Object.assign(texts, read(file));
    }
    languages.set(tag, texts);
  }
  return languages;
}

/** ICU writes an apostrophe twice and sets signs apart with a single one. The client writes a text as it is read. */
export function plain(text: string) {
  return /'[{}#|<]/.test(text) ? undefined : text.replaceAll("''", "'");
}

/** The names a message is given values by. */
export function values(text: string): string {
  const names = new Set<string>();
  const read = (message: string) => {
    for (let at = message.indexOf("{"); at >= 0; at = message.indexOf("{", at)) {
      const end = closing(message, at);
      if (end < 0) return;
      const [name, , cases] = split(message.slice(at + 1, end));
      names.add(name);
      if (cases) for (const [, words] of casesOf(cases)) read(words);
      at = end + 1;
    }
  };
  read(text);
  return [...names].sort().join(" ");
}
export function closing(text: string, from: number) {
  let depth = 0;
  for (let at = from; at < text.length; at++) {
    if (text[at] === "{") depth++;
    else if (text[at] === "}" && --depth === 0) return at;
  }
  return -1;
}
/** `count, plural, one {…}` as its three parts. */
export function split(argument: string): [string, string | undefined, string | undefined] {
  const [name, kind, ...cases] = argument.split(",");
  return [name.trim(), kind?.trim(), cases.length ? cases.join(",").trim() : undefined];
}
export function casesOf(text: string): [string, string][] {
  const cases: [string, string][] = [];
  for (let at = 0; ;) {
    const open = text.indexOf("{", at);
    const end = open < 0 ? -1 : closing(text, open);
    if (end < 0) return cases;
    cases.push([text.slice(at, open).trim(), text.slice(open + 1, end)]);
    at = end + 1;
  }
}

/**
 * Regions and languages have the names that the browser gives them on the page, from Unicode CLDR: `Japon` for the text
 * `contacts.region.JP` in French.
 */
export function named(language: string, id: string): string | undefined {
  const [, kind, code] = /^(contacts\.region|shell\.regionName|chat\.language)\.([\w-]+)$/.exec(id) ?? [];
  if (!kind) return undefined;
  const names = (type: "region" | "language") => displayNames(language, type);
  if (kind === "contacts.region") return names("region").of(code);
  if (kind === "chat.language") return names("language").of(code);
  // A region that several languages write another way is named by the language, as the page does.
  const region = new Intl.Locale(code).region!;
  const several = interfaceLanguages.some(({ tag }) => tag !== code && new Intl.Locale(tag).region === region);
  return several ? names("language").of(code) : names("region").of(region);
}

/** A text that the client has from the page. `ows_page::taken` reads the same `page.json` when the client is built. */
interface Taken {
  part: DesktopPart;
  /** The page's text it is made of. */
  page: string;
  english: string;
  /** What it says by the page's texts in a language. */
  said(texts: Texts): string | undefined;
}
interface PageFile {
  [part: string]: {
    catalogs: string[];
    families?: [begins: string, own: string][];
    without?: string[];
    texts?: Record<string, string>;
    names?: Record<string, [english: string, catalog: string, id: string]>;
  };
}

function takenTexts(root: string): Map<string, Taken> {
  const read = catalogs(root);
  const taken = new Map<string, Taken>();
  const take = (part: DesktopPart, own: string, page: string, english: string) =>
    taken.set(own, { part, page, english: english.replaceAll("''", "'"), said: (texts) => plain(texts[page] ?? "") });
  for (const file of globSync(`${CLIENT}/{shell,apps/*}/page.json`, { cwd: root }).sort()) {
    const { kinds, ...parts } = JSON.parse(readFileSync(join(root, file), "utf8")) as PageFile & { kinds?: Kinds };
    for (const [name, { catalogs, families = [], without = [], texts = {}, names = {} }] of Object.entries(parts)) {
      const part = name === "names" ? name : "";
      for (const folder of catalogs) {
        const english = read(`${folder}/messages.ts`);
        const chinese = { ...read(`${folder}/messages.zh-CN.ts`), ...read(`${folder}/zh-CN.ts`) };
        for (const id of Object.keys({ ...english, ...chinese })) {
          const family = families.find(([begins]) => id.startsWith(begins));
          const own = texts[id] ?? (family && family[1] + id.slice(family[0].length));
          if (own && !without.some((begins) => own.startsWith(begins))) take(part, own, id, english[id] ?? "");
        }
      }
      for (const [own, [english, , id]] of Object.entries(names)) take(part, own, id, english);
    }
    if (kinds) for (const [own, text] of ofKinds(root, kinds)) taken.set(own, text);
  }
  return taken;
}

type Kinds = Record<string, [own: string, form: "one" | "many"]>;
/**
 * What the page says of a kind of file, with the name of the kind in it, and the names of the templates, as
 * `apps/office/build.rs` makes them. The page has their English in its code.
 */
function ofKinds(root: string, kinds: Kinds): [string, Taken][] {
  const source = (file: string) => readFileSync(join(root, "modules/office/client", file), "utf8");
  const own = (text: string, name: string) => {
    const found = new RegExp(`\\b${name}: ("(?:[^"\\\\]|\\\\.)*")`).exec(text);
    if (!found) throw new Error(`no ${name} in ${text.slice(0, 80)}`);
    return JSON.parse(found[1]) as string;
  };
  const english = pageEnglish(root);
  const all: [string, Taken][] = [];
  const add = (id: string, page: string, said: Taken["said"]) =>
    all.push([id, { part: "", page, english: said(english) ?? "", said }]);

  const manifest = source("manifest.tsx");
  for (const kind of ["doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"]) {
    const of = manifest.slice(manifest.indexOf(`\n  ${kind}: {`));
    const words = { name: `office.app.${kind}.name` };
    for (const what of ["label", "plural", "title"]) Object.assign(words, { [what]: `office.kind.${kind}.${what}` });
    const { name, label, plural, title } = words as Record<string, string>;
    for (const [what, id] of Object.entries(words)) english[id] = own(of, what);
    add(`office.${kind}.name`, name, (texts) => texts[name]);
    add(`office.${kind}.untitled`, title, (texts) => texts[title]);
    for (const [page, [id, form]] of Object.entries(kinds))
      add(`office.${kind}.${id}`, page, (texts) => {
        const noun = texts[form === "one" ? label : plural];
        const values = Object.entries(nounParams(noun ?? ""));
        return noun && values.reduce((text, [name, word]) => text.replaceAll(`{${name}}`, word), texts[page]);
      });
  }
  const templates = source("templates.ts");
  const starters = templates.slice(templates.indexOf("officeStarters: Template[] = ["));
  for (const starter of starters
    .slice(0, starters.indexOf("\n];"))
    .split(/\{\s*id: /)
    .slice(1)) {
    const [id, kind] = [JSON.parse(/^"[^"]*"/.exec(starter)![0]), own(starter, "kind")];
    for (const [what, name] of [
      ["name", "template"],
      ["subtitle", "subtitle"],
    ]) {
      const page = `office.template.${kind}.${id}.${what}`;
      english[page] = own(starter, what);
      add(`office.${kind}.${name}.${id}`, page, (texts) => texts[page]);
    }
  }
  return all;
}
const pageEnglish = (root: string): Texts => ({ ...catalogs(root)("platform/client-core/src/i18n/messages.ts") });

export interface Desktop {
  /** The client's texts in the two languages it brings along, those it takes from the page included. */
  english: Texts;
  chinese: Texts;
  /** The page's text that says the same, by the client's id. */
  same: Map<string, string>;
  /** The texts that have to be translated for the client. */
  own: string[];
  /** Those of the first window, which are in the client in every language. */
  first: string[];
  /** A client text in a language, or nothing where it is not translated. */
  text(language: string, id: string): string | undefined;
  /** The page's own texts, for the check of what the client could say as the page does. */
  page: Map<string, Texts>;
  /** What the workspace hands out for a language, in one of its files. */
  pack(language: string, part?: DesktopPart): DesktopTexts;
}

/** Puts the client's texts together from the page's catalogs and the client's own. */
export function desktopTexts(root = fileURLToPath(new URL("..", import.meta.url))): Desktop {
  const english = clientTexts(root, "en");
  const chinese = clientTexts(root, "zh-CN");
  const taken = takenTexts(root);
  // What the client says itself stands before the page's.
  for (const id of Object.keys(english)) taken.delete(id);
  const page = pageTexts(root);
  const [pageEnglish, pageChinese] = [page.get("en-US")!, page.get("zh-CN")!];
  const translated = (id: string) => desktopLanguages.every((tag) => page.get(tag)![id]);

  const both = new Map<string, string[]>();
  const spoken = new Map<string, string[]>();
  const add = (to: Map<string, string[]>, words: string, id: string) => {
    const known = to.get(words);
    if (known) known.push(id);
    else to.set(words, [id]);
  };
  const key = (one: string, other: string) => `${flat(one)}\n${flat(other)}`;
  for (const id of Object.keys(pageEnglish).sort()) {
    const [one, other] = [plain(pageEnglish[id]), plain(pageChinese[id] ?? "")];
    if (!one || !translated(id)) continue;
    add(spoken, flat(one), id);
    if (other) add(both, key(one, other), id);
  }

  const same = new Map<string, string>();
  for (const id of Object.keys(english)) {
    // A label that the page declares in its code, as a template's name, has its English there and no other catalog.
    const declared = !(id in pageEnglish) && pageChinese[id] === chinese[id] && translated(id);
    // The Chinese of the client is its own in places: it says \u4f60 where the page says \u60a8. A text of the same id says
    // the same all the same, and so does a sentence, which one English has for one thing.
    const words = flat(english[id]);
    const alike = () => {
      const all = spoken.get(words);
      return all?.includes(id) ? [id] : words.split(" ").length >= 4 ? all : undefined;
    };
    const known = declared ? [id] : (both.get(key(english[id], chinese[id])) ?? alike());
    if (!known) continue;
    // Of several that say the same, the one of the same place, then of the same module, then of what every app shares.
    const places = [first(id), ...(related[first(id)] ?? []), "workspace"];
    const near = (page: string) => {
      const at = places.indexOf(first(page));
      return (page === id ? -2 : 0) + (at < 0 ? places.length : at) + (last(page) === last(id) ? 0 : 0.5);
    };
    same.set(
      id,
      known.reduce((best, page) => (near(page) < near(best) ? page : best)),
    );
  }

  const firstWindow = firstWindowTexts(root, english);
  const own = Object.keys(english)
    .filter((id) => !same.has(id) && !firstWindow.has(id) && !named("en-US", id))
    .sort();
  const kept = new Map<string, Texts>();
  const written = (file: string) => {
    const path = join(root, file);
    if (!kept.has(file)) kept.set(file, existsSync(path) ? json(path) : {});
    return kept.get(file)!;
  };
  const text = (language: string, id: string) => {
    const fromPage = taken.get(id);
    if (fromPage) return fromPage.said(page.get(language)!) || undefined;
    if (firstWindow.has(id)) return written(`${FIRST_WINDOW}/${language}.json`)[id];
    const name = named(language, id);
    if (name) return name;
    const from = same.get(id);
    return from ? plain(page.get(language)![from]) : written(`${OWN}/${language}.json`)[id];
  };
  for (const [id, one] of taken) {
    english[id] = one.english;
    chinese[id] = one.said(pageChinese)?.replaceAll("\u60a8", "\u4f60") ?? "";
    same.set(id, one.page);
  }
  // A text of the page that the client has under several ids stands beside itself, so that it takes no room twice when
  // the file is packed.
  const place = (id: string) => `${same.get(id) ?? id}\n${id}`;
  const order = Object.keys(english)
    .map((id) => [place(id), id])
    .sort(([one], [other]) => (one < other ? -1 : 1))
    .map(([, id]) => id);
  const pack = (language: string, part: DesktopPart = "") => {
    const texts: DesktopTexts = {};
    for (const id of order) {
      if ((taken.get(id)?.part ?? "") !== part) continue;
      const said = text(language, id);
      if (said && (!english[id] || values(said) === values(english[id]))) texts[id] = [english[id], said];
    }
    return texts;
  };
  return { english, chinese, page, same, own, first: [...firstWindow].sort(), text, pack };
}
